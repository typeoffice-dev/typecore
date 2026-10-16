"""Generates slideglance-model's simple-type facet table: the range, length and pattern every
modelled attribute's simple type allows, which model validation checks an authored value against.

Usage: python3 tools/model-gen/facets.py <sdk-dir> <ecma-376-dir> <model-schema-dir> <out.rs> [--check]

The Open XML SDK's validators give an attribute's facets where the SDK describes the attribute;
they follow what PowerPoint writes where the published transitional schema does not (the XSD
types `a:CT_TextBulletSizePercent@val` as a percent string only, PowerPoint and the SDK as an
integer from 25000 to 400000). The ECMA-376 schemas give the facets of the attributes the SDK
leaves out. Only attributes the model binds (`#[ooxml(attr = ...)]` under a struct's
`#[ooxml(ct = ...)]`) get a row. An attribute whose value type takes every lexical form
(a string without facets, a union with such a member) or only a token enum's tokens (which the
type already refuses) gets none.

`--check` compares the output with the committed file and exits 1 when they differ.
"""
import glob
import math
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gen import XS, Sdk, XsdDefs  # noqa: E402

# Bounds the built-in integer types imply, by SDK value class and by XSD type.
SDK_INTEGERS = {"Int32Value": (-2**31, 2**31 - 1), "Int64Value": (-2**63, 2**63 - 1), "UInt32Value": (0, 2**32 - 1),
                "UInt16Value": (0, 2**16 - 1), "Int16Value": (-2**15, 2**15 - 1), "ByteValue": (0, 255),
                "SByteValue": (-128, 127), "IntegerValue": (None, None)}
SDK_DECIMALS = {"DoubleValue", "SingleValue", "DecimalValue"}
XSD_INTEGERS = {"int": (-2**31, 2**31 - 1), "long": (-2**63, 2**63 - 1), "short": (-2**15, 2**15 - 1),
                "byte": (-128, 127), "unsignedInt": (0, 2**32 - 1), "unsignedShort": (0, 2**16 - 1),
                "unsignedByte": (0, 255), "unsignedLong": (0, 2**64 - 1), "integer": (None, None),
                "nonNegativeInteger": (0, None), "positiveInteger": (1, None), "negativeInteger": (None, -1),
                "nonPositiveInteger": (None, 0)}
XSD_DECIMALS = {"double", "float", "decimal"}


class Member:
    """One form a value may take: a kind (`integer`, `decimal`, `hex`, `text`, `tokens`) with
    its bounds, lengths, patterns and tokens."""

    def __init__(self, kind, lo=None, hi=None, tokens=None):
        self.kind = kind
        self.lo, self.hi = lo, hi            # (value, inclusive) or None
        self.min_len = self.max_len = None
        self.patterns = []
        self.tokens = tokens or []

    def copy(self):
        m = Member(self.kind, self.lo, self.hi, list(self.tokens))
        m.min_len, m.max_len, m.patterns = self.min_len, self.max_len, list(self.patterns)
        return m

    def has_facets(self):
        """Whether the member limits its kind's values: a bound, a length, a pattern or tokens."""
        return (self.lo is not None or self.hi is not None or self.min_len is not None
                or self.max_len is not None or bool(self.patterns) or self.kind == "tokens")

    def free(self):
        """Whether the member takes every lexical form."""
        return self.kind == "text" and not self.has_facets()

    def tighten_lo(self, value, inclusive):
        if self.lo is None or value > self.lo[0] or (value == self.lo[0] and not inclusive):
            self.lo = (value, inclusive)

    def tighten_hi(self, value, inclusive):
        if self.hi is None or value < self.hi[0] or (value == self.hi[0] and not inclusive):
            self.hi = (value, inclusive)


def number(text):
    return int(text) if re.fullmatch(r"-?[0-9]+", text) else float(text)


def integer_member(lo, hi):
    m = Member("integer")
    if lo is not None:
        m.lo = (lo, True)
    if hi is not None:
        m.hi = (hi, True)
    return m


# The Open XML SDK -------------------------------------------------------------------------------

def sdk_member(value_class, validators):
    """The member an SDK attribute's own type and its non-union validators describe."""
    base = value_class.split("<")[0]
    if base in SDK_INTEGERS:
        m = integer_member(*SDK_INTEGERS[base])
    elif base in SDK_DECIMALS:
        m = Member("decimal")
    elif base == "HexBinaryValue":
        m = Member("hex")
    elif base == "StringValue":
        m = Member("text")
    else:
        return None
    for v in validators:
        apply_sdk(m, v)
    return m


def apply_sdk(m, v):
    for a in v.get("Arguments") or []:
        name, value = a.get("Name"), a.get("Value")
        if name == "MinInclusive":
            m.tighten_lo(number(value), True)
        elif name == "MaxInclusive":
            m.tighten_hi(number(value), True)
        elif name == "MinExclusive":
            m.tighten_lo(number(value), False)
        elif name == "MaxExclusive":
            m.tighten_hi(number(value), False)
        elif name == "Length":
            m.min_len = m.max_len = int(value)
        elif name == "MinLength":
            m.min_len = int(value)
        elif name == "MaxLength":
            m.max_len = int(value)
        elif name == "Pattern":
            m.patterns.append(value)


def sdk_union_member(v, xsd):
    """One member of an SDK union: a validator with a `UnionId`. None when it takes every
    lexical form."""
    name, ty = v.get("Name"), v.get("Type") or ""
    if name == "NumberValidator":
        local = ty.split(":")[-1]
        if ty.startswith("xsd:") and local in XSD_INTEGERS:
            m = integer_member(*XSD_INTEGERS[local])
        elif ty.startswith("xsd:") and local in XSD_DECIMALS:
            m = Member("decimal")
        elif ty == "xsd:boolean":
            m = Member("tokens", tokens=["true", "false", "1", "0"])
        else:
            # A restricted integer type (`a:ST_Coordinate`): its bounds come as arguments.
            m = integer_member(None, None)
        apply_sdk(m, v)
        return m
    if name == "StringValidator":
        m = Member("text")
        apply_sdk(m, v)
        return None if m.free() else m
    if name == "EnumValidator":
        tokens = xsd.tokens(ty)
        return Member("tokens", tokens=tokens) if tokens else None
    return None


def sdk_facets(attr, xsd):
    """The members an SDK attribute takes, or None when it takes every lexical form."""
    validators = [v for v in attr.get("Validators", []) if v.get("Name") in ("NumberValidator", "StringValidator")]
    plain = [v for v in validators if "UnionId" not in v]
    union = [v for v in attr.get("Validators", []) if "UnionId" in v]
    if union:
        # The SDK numbers the unions an attribute's type nests; each validator is one member.
        members = []
        for v in union:
            m = sdk_union_member(v, xsd)
            if m is None:
                return None
            members.append(m)
        return members
    m = sdk_member(attr.get("Type", "StringValue"), plain)
    return [m] if m is not None else None


# ECMA-376 ---------------------------------------------------------------------------------------

def xsd_members(xsd, st, node=None, depth=0):
    """The members a simple type takes (by key, or an inline `node`), or None when it takes
    every lexical form."""
    if depth > 12:
        return None
    if node is None:
        if st.startswith("xsd:"):
            local = st[4:]
            if local in XSD_INTEGERS:
                return [integer_member(*XSD_INTEGERS[local])]
            if local in XSD_DECIMALS:
                return [Member("decimal")]
            if local == "hexBinary":
                return [Member("hex")]
            if local == "boolean":
                return [Member("tokens", tokens=["true", "false", "1", "0"])]
            return [Member("text")]
        node = xsd.simple.get(st)
        if node is None:
            return None
    r = node.find(XS + "restriction")
    if r is not None:
        inner = r.find(XS + "simpleType")
        base = xsd_members(xsd, None if inner is not None else xsd.key(r, r.get("base")), inner, depth + 1)
        if base is None:
            base = [Member("text")]
        tokens = [e.get("value") for e in r.findall(XS + "enumeration")]
        out = []
        for b in base:
            m = b.copy()
            if tokens:
                m = Member("tokens", tokens=tokens)
            for f in r:
                value = f.get("value")
                tag = f.tag[len(XS):]
                if tag == "minInclusive":
                    m.tighten_lo(number(value), True)
                elif tag == "maxInclusive":
                    m.tighten_hi(number(value), True)
                elif tag == "minExclusive":
                    m.tighten_lo(number(value), False)
                elif tag == "maxExclusive":
                    m.tighten_hi(number(value), False)
                elif tag == "length":
                    m.min_len = m.max_len = int(value)
                elif tag == "minLength":
                    m.min_len = int(value)
                elif tag == "maxLength":
                    m.max_len = int(value)
                elif tag == "pattern":
                    m.patterns.append(value)
            out.append(m)
        return out
    u = node.find(XS + "union")
    if u is not None:
        out = []
        for name in (u.get("memberTypes") or "").split():
            ms = xsd_members(xsd, xsd.key(u, name), None, depth + 1)
            if ms is None or any(m.free() for m in ms):
                return None
            out += ms
        for inner in u.findall(XS + "simpleType"):
            ms = xsd_members(xsd, None, inner, depth + 1)
            if ms is None or any(m.free() for m in ms):
                return None
            out += ms
        return out
    # A list takes items separated by spaces; its items are not checked one by one.
    return None


def xsd_attributes(xsd, node, prefix, out):
    """(qname, members) of every attribute a complex type declares, through its attribute
    groups and its extension or restriction base."""
    for c in node:
        tag = c.tag
        if tag == XS + "attribute" and c.get("name"):
            qualified = prefix in xsd.qualified_attrs or c.get("form") == "qualified"
            qname = (f"{prefix}:" if qualified else "") + c.get("name")
            inner = c.find(XS + "simpleType")
            if c.get("type"):
                out[qname] = xsd_members(xsd, xsd.key(c, c.get("type")))
            elif inner is not None:
                out[qname] = xsd_members(xsd, None, inner)
        elif tag == XS + "attributeGroup" and c.get("ref"):
            g = xsd.agroups.get(xsd.key(c, c.get("ref")))
            if g is not None:
                xsd_attributes(xsd, g, prefix, out)
        elif tag in (XS + "complexContent", XS + "simpleContent"):
            for ext in c:
                if ext.tag in (XS + "extension", XS + "restriction"):
                    base = xsd.key(ext, ext.get("base"))
                    if base in xsd.complex:
                        xsd_attributes(xsd, xsd.complex[base], prefix, out)
                    xsd_attributes(xsd, ext, prefix, out)


# The model's bindings and the output ------------------------------------------------------------

def bound_attributes(schema_dir):
    """(ct, attribute) for every attribute the model's schema structs bind."""
    out = set()
    for path in glob.glob(os.path.join(schema_dir, "**", "*.rs"), recursive=True):
        text = open(path, encoding="utf-8").read()
        for block in re.split(r'(?=#\[ooxml\(ct = ")', text)[1:]:
            ct = re.match(r'#\[ooxml\(ct = "([^"]+)"\)\]', block).group(1)
            body = block.split("\n}\n", 1)[0]
            for attr in re.findall(r'#\[ooxml\(attr = "([^"]+)"', body):
                out.add((ct, attr))
    return out


def rust_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def bound(b, kind):
    if b is None:
        return "None"
    value, inclusive = b
    if kind == "integer":
        return f"Some({int(value)})"
    v = float(value)
    return f"Some(Bound {{ value: {v!r}, inclusive: {'true' if inclusive else 'false'} }})"


def integer_bounds(m):
    """An integer member's bounds as inclusive integers."""
    lo = hi = None
    if m.lo is not None:
        v, inclusive = m.lo
        lo = math.floor(v) + 1 if not inclusive or not float(v).is_integer() else int(v)
    if m.hi is not None:
        v, inclusive = m.hi
        hi = math.ceil(v) - 1 if not inclusive or not float(v).is_integer() else int(v)
    return lo, hi


def render_member(m, patterns):
    pattern_ids = []
    for p in m.patterns:
        if p not in patterns:
            patterns.append(p)
        pattern_ids.append(str(patterns.index(p)))
    if m.kind == "integer":
        lo, hi = integer_bounds(m)
        kind = f"Kind::Integer {{ min: {'None' if lo is None else f'Some({lo})'}, max: {'None' if hi is None else f'Some({hi})'} }}"
    elif m.kind == "decimal":
        kind = f"Kind::Decimal {{ min: {bound(m.lo, 'decimal')}, max: {bound(m.hi, 'decimal')} }}"
    elif m.kind == "hex":
        kind = "Kind::Hex"
    elif m.kind == "tokens":
        kind = "Kind::Tokens(&[" + ", ".join(rust_str(t) for t in m.tokens) + "])"
    else:
        kind = "Kind::Text"
    lengths = f"min_length: {'None' if m.min_len is None else f'Some({m.min_len})'}, " \
              f"max_length: {'None' if m.max_len is None else f'Some({m.max_len})'}"
    return f"Member {{ kind: {kind}, {lengths}, patterns: &[{', '.join(pattern_ids)}] }}"


def render(rows):
    patterns = []
    body = []
    for (ct, attr), members in rows:
        rendered = ", ".join(render_member(m, patterns) for m in members)
        body.append(f"    Facets {{ ct: {rust_str(ct)}, attr: {rust_str(attr)}, any_of: &[{rendered}] }},")
    out = ["// Generated by tools/model-gen/facets.py from the Open XML SDK schema descriptions and the",
           "// ECMA-376 schemas. Do not edit; rerun the generator.",
           "",
           "use super::{Bound, Facets, Kind, Member};",
           "",
           "/// The XSD patterns the rows name, by index; each matches a whole value.",
           "pub(super) const PATTERNS: &[&str] = &[",
           *[f"    {rust_str(p)}," for p in patterns],
           "];",
           "",
           "/// The facets of every bound attribute that has any, sorted by type and attribute.",
           "#[rustfmt::skip]",
           "pub(super) const FACETS: &[Facets] = &["]
    out += body
    out.append("];")
    # Bound is used only when a decimal row has a bound.
    text = "\n".join(out) + "\n"
    if "Bound {" not in "\n".join(body):
        text = text.replace("use super::{Bound, Facets, Kind, Member};", "use super::{Facets, Kind, Member};")
    return text


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    check = "--check" in sys.argv[1:]
    sdk_dir, ecma_dir, schema_dir, out_path = args
    sdk = Sdk(sdk_dir)
    prefix_of = {u: p for p, u in sdk.prefix_uri.items()}
    xsd = XsdDefs(ecma_dir, prefix_of)
    bound_attrs = bound_attributes(schema_dir)

    facets = {}
    described = set()
    for ct in sorted(sdk.entries):
        d = sdk.definition(ct)
        for a in d.get("Attributes", []):
            q = a["QName"]
            key = (ct, q[1:] if q.startswith(":") else q)
            described.add(key)
            facets[key] = sdk_facets(a, xsd)
    for ct, node in sorted(xsd.complex.items()):
        attrs = {}
        xsd_attributes(xsd, node, ct.split(":")[0], attrs)
        for q, members in attrs.items():
            key = (ct, q)
            if key not in described:
                facets[key] = members

    rows = []
    for key in sorted(bound_attrs):
        members = facets.get(key)
        if not members or any(m.free() for m in members) or not any(m.has_facets() for m in members):
            continue
        if all(m.kind == "tokens" for m in members):
            continue
        rows.append((key, members))
    text = render(rows)
    if check:
        current = open(out_path, encoding="utf-8").read() if os.path.exists(out_path) else ""
        if current != text:
            sys.exit(f"facets: {out_path} is not current; rerun tools/model-gen/facets.py")
        print(f"facets: {len(rows)} rows, current")
        return
    with open(out_path, "w", encoding="utf-8") as f:
        f.write(text)
    print(f"facets: {len(rows)} rows")


if __name__ == "__main__":
    main()
