"""Generates the simple-type facet tables: the range, length and pattern every modelled
attribute's simple type allows, which model validation checks an authored value against.

Usage: python3 tools/model-gen/facets.py <sdk-dir> <ecma-376-dir> <schema-dir>=<out-dir>... [--check]

Each schema folder is paired with the facets folder of its crate (typecore-model's DrawingML
family, slideglance-model's PresentationML family). A schema folder's family modules (a file
declaring `pub const PREFIXES`) name the namespace prefixes of each family; every row goes to the
table of the family its type's prefix belongs to, written as `<out-dir>/<family>.rs` in the
folder paired with that family's schema folder, with the patterns its rows name.

The Open XML SDK's validators give an attribute's facets where the SDK describes the attribute;
they follow what PowerPoint writes where the published transitional schema does not (the XSD
types `a:CT_TextBulletSizePercent@val` as a percent string only, PowerPoint and the SDK as an
integer from 25000 to 400000). The ECMA-376 schemas give the facets of the attributes the SDK
leaves out. Only attributes the model binds (`#[ooxml(attr = ...)]` under a struct's
`#[ooxml(ct = ...)]`) get a row. An attribute whose value type takes every lexical form
(a string without facets, a union with such a member) or only a token enum's tokens (which the
type already refuses) gets none. An attribute whose type is a list (`xsd:list`, the SDK's
`ListValue`) gets a row in the list table, whose members are the forms of one item; its tokens
are kept, since a list field's Rust type is a string that refuses nothing.

A simple child element the SDK describes by a type it does not define (`cx:ST_AxisId`, read
by a `NumberValidator` with no arguments) takes the base [`SDK_ONLY_TYPES`] gives that type; a
new such type stops the generator until it is added there. A child element its owner does not
declare (an extension's choice of every global element) takes the facets of the global
element of that name.

`--check` compares the output with the committed files and exits 1 when they differ.
"""
import glob
import math
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gen import XS, Sdk, XsdDefs, leaves_of  # noqa: E402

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
SHARED_TYPES = "http://schemas.openxmlformats.org/officeDocument/2006/sharedTypes"
# Simple types the SDK names in a validator but neither its descriptions nor the ECMA-376
# schemas define, by the XSD type each restricts with no further facet.
SDK_ONLY_TYPES = {
    # [MS-ODRAWXML] 5.22: `<xsd:simpleType name="ST_AxisId"><xsd:restriction
    # base="xsd:unsignedInt"/></xsd:simpleType>`.
    "cx:ST_AxisId": "xsd:unsignedInt",
    # The Open XML SDK's `LineSketchSeed` (`ask:seed`) reads its text as a `UInt32Value` and
    # validates it as one.
    "ask:ST_LineSketchSeed": "xsd:unsignedInt",
}
SDK_BOOLEAN = ["true", "false", "1", "0"]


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


def sdk_list_item(attr):
    """The members one item of an SDK list attribute (`ListValue<UInt32Value>`) takes, its
    validators applying to each item; None when an item takes every lexical form or is an
    enum's token, whose tokens the XSD gives."""
    inner = attr.get("Type", "")[len("ListValue<"):-1]
    plain = [v for v in attr.get("Validators", []) if v.get("Name") == "NumberValidator" and "UnionId" not in v]
    if inner == "BooleanValue":
        return [Member("tokens", tokens=list(SDK_BOOLEAN))]
    m = sdk_member(inner, plain)
    return None if m is None or m.free() else [m]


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
    # A list takes items separated by spaces; `xsd_list_item` gives an item's members.
    return None


def xsd_list_item(xsd, st, node=None, depth=0):
    """The members one item of a list simple type takes (by key, or an inline `node`), or
    None when the type is not a list or an item takes every lexical form."""
    if depth > 12 or (node is None and (st is None or st.startswith("xsd:"))):
        return None
    if node is None:
        node = xsd.simple.get(st)
        if node is None:
            return None
    lst = node.find(XS + "list")
    if lst is None:
        r = node.find(XS + "restriction")
        # A restriction of a list type is that list (its facets count items, which no
        # modelled type states).
        if r is not None and r.get("base") and not r.findall(XS + "enumeration"):
            return xsd_list_item(xsd, xsd.key(r, r.get("base")), None, depth + 1)
        return None
    inner = lst.find(XS + "simpleType")
    if inner is not None:
        ms = xsd_members(xsd, None, inner)
    else:
        ms = xsd_members(xsd, xsd.key(lst, lst.get("itemType")))
    if ms is None or any(m.free() for m in ms):
        return None
    return ms


def xsd_attributes(xsd, node, prefix, out, lists=None):
    """(qname, members) of every attribute a complex type declares, through its attribute
    groups and its extension or restriction base; `lists` gets (qname, item members) of
    those whose type is a list."""
    lists = {} if lists is None else lists
    for c in node:
        tag = c.tag
        if tag == XS + "attribute" and c.get("name"):
            qualified = prefix in xsd.qualified_attrs or c.get("form") == "qualified"
            qname = (f"{prefix}:" if qualified else "") + c.get("name")
            inner = c.find(XS + "simpleType")
            if c.get("type"):
                out[qname] = xsd_members(xsd, xsd.key(c, c.get("type")))
                lists[qname] = xsd_list_item(xsd, xsd.key(c, c.get("type")))
            elif inner is not None:
                out[qname] = xsd_members(xsd, None, inner)
                lists[qname] = xsd_list_item(xsd, None, inner)
        elif tag == XS + "attributeGroup" and c.get("ref"):
            g = xsd.agroups.get(xsd.key(c, c.get("ref")))
            if g is not None:
                xsd_attributes(xsd, g, prefix, out, lists)
        elif tag in (XS + "complexContent", XS + "simpleContent"):
            for ext in c:
                if ext.tag in (XS + "extension", XS + "restriction"):
                    base = xsd.key(ext, ext.get("base"))
                    if base in xsd.complex:
                        xsd_attributes(xsd, xsd.complex[base], prefix, out, lists)
                    xsd_attributes(xsd, ext, prefix, out, lists)


# The model's bindings and the output ------------------------------------------------------------

def schema_files(schema_dirs):
    """(schema_dir, path) of every Rust file under the schema folders."""
    for schema_dir in schema_dirs:
        for path in glob.glob(os.path.join(schema_dir, "**", "*.rs"), recursive=True):
            yield schema_dir, path


def bound_attributes(schema_dirs):
    """(ct, attribute) for every attribute the model's schema structs bind."""
    out = set()
    for _, path in schema_files(schema_dirs):
        text = open(path, encoding="utf-8").read()
        for block in re.split(r'(?=#\[ooxml\(ct = ")', text)[1:]:
            ct = re.match(r'#\[ooxml\(ct = "([^"]+)"\)\]', block).group(1)
            body = block.split("\n}\n", 1)[0]
            for attr in re.findall(r'#\[ooxml\(attr = "([^"]+)"', body):
                out.add((ct, attr))
    return out


def bound_children(schema_dirs):
    """(ct, child) for every simple child element the model's schema structs bind: a field
    `#[ooxml(child = ..., simple)]`, or such a variant of a choice enum a struct's choice field
    holds."""
    out = set()
    for schema_dir, path in schema_files(schema_dirs):
        rel = os.path.relpath(path, schema_dir)
        module = rel.split(os.sep)[0].removesuffix(".rs")
        text = open(path, encoding="utf-8").read()
        for block in re.split(r'(?=#\[ooxml\(ct = ")', text)[1:]:
            ct = re.match(r'#\[ooxml\(ct = "([^"]+)"\)\]', block).group(1)
            body = block.split("\n}\n", 1)[0]
            for child in re.findall(r'#\[ooxml\(child = "([^"]+)", simple', body):
                out.add((ct, child))
            for enum in re.findall(r'#\[ooxml\(choice[^\]]*\]\s*pub \w+: (?:Option<|Vec<)(?:Box<)?(\w+)', body):
                choice_owner.setdefault((module, enum), set()).add(ct)
    for schema_dir, path in schema_files(schema_dirs):
        rel = os.path.relpath(path, schema_dir)
        module = rel.split(os.sep)[0].removesuffix(".rs")
        text = open(path, encoding="utf-8").read()
        for name, body in re.findall(r'pub enum (\w+) \{(.*?)\n\}', text, re.S):
            for ct in choice_owner.get((module, name), ()):
                for child in re.findall(r'#\[ooxml\(child = "([^"]+)", simple', body):
                    out.add((ct, child))
    return out


choice_owner = {}


def xsd_element_type(xsd, node, qname, depth=0):
    """The type key of the element `qname` a complex type's particle declares, through its
    groups and its extension base."""
    if node is None or depth > 8:
        return None
    for c in node.iter():
        if c.tag == XS + "element":
            if c.get("ref"):
                key = xsd.key(c, c.get("ref"))
                if key == qname:
                    decl = xsd.elements.get(key)
                    if decl is not None and decl.get("type"):
                        return xsd.key(decl, decl.get("type"))
                    return None
            elif c.get("name"):
                tns = c.getroottree().getroot().get("targetNamespace")
                if f"{xsd.prefix_of.get(tns, '?')}:{c.get('name')}" == qname:
                    return xsd.key(c, c.get("type")) if c.get("type") else "xsd:string"
        elif c.tag == XS + "group" and c.get("ref"):
            found = xsd_element_type(xsd, xsd.groups.get(xsd.key(c, c.get("ref"))), qname, depth + 1)
            if found:
                return found
        elif c.tag in (XS + "extension", XS + "restriction") and c.get("base"):
            base = xsd.complex.get(xsd.key(c, c.get("base")))
            if base is not None:
                found = xsd_element_type(xsd, base, qname, depth + 1)
                if found:
                    return found
    return None


def child_facets(sdk, xsd, ct, child):
    """The members a simple child element's value takes, or None when it takes every
    lexical form: as the SDK's validators for the element's type state it, else as the XSD
    declares the element's type."""
    d = sdk.definition(ct)
    names = [leaf["Name"] for leaf in leaves_of(d.get("Particle") if d else None)
             if leaf["Name"].partition("/")[2] == child]
    if not names and xsd_element_type(xsd, xsd.complex.get(ct), child) is None:
        names = global_leaves(sdk, child)
    for name in names:
        ty = name.partition("/")[0]
        entry = next((t for t in sdk.entries.get(ty, []) if t["Name"] == name), {})
        validators = [v for v in entry.get("Validators", []) if v.get("Name") in ("NumberValidator", "StringValidator")]
        base = xsd_members(xsd, ty) if ty.startswith("xsd:") else None
        for v in validators:
            vt = v.get("Type") or ""
            if base is None and vt.startswith("xsd:"):
                base = xsd_members(xsd, vt)
            elif base is None and vt and vt not in xsd.simple and not v.get("Arguments"):
                if vt not in SDK_ONLY_TYPES:
                    sys.exit(f"facets: {ct}/{child} is validated as {vt}, which no schema defines; "
                             f"add its base to SDK_ONLY_TYPES")
                base = xsd_members(xsd, SDK_ONLY_TYPES[vt])
        if base is None and any(v["Name"] == "StringValidator" for v in validators):
            base = [Member("text")]
        if base is not None:
            for m in base:
                for v in validators:
                    apply_sdk(m, v)
            if not any(m.free() for m in base):
                return base
        break
    ty = xsd_element_type(xsd, xsd.complex.get(ct), child)
    if ty is not None and (ty.startswith("xsd:") or ty in xsd.simple):
        return xsd_members(xsd, ty)
    return None


def global_leaves(sdk, child):
    """The SDK's simple-element entries (`ask:ST_LineSketchSeed/ask:seed`) for the global
    element `child`, when they all name one type; an element its owner's particle does not
    declare (an extension's choice) is that element wherever it stands."""
    names = {t["Name"] for entries in sdk.entries.values() for t in entries
             if t.get("IsLeafText") and t["Name"].partition("/")[2] == child}
    return sorted(names) if len({n.partition("/")[0] for n in names}) == 1 else []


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


def families(pairs):
    """{family: (prefixes, out_dir)} from each schema folder's family modules."""
    out = {}
    for schema_dir, out_dir in pairs:
        for path in sorted(glob.glob(os.path.join(schema_dir, "*.rs"))):
            text = open(path, encoding="utf-8").read()
            found = re.search(r"pub const PREFIXES: &\[&str\] = &\[(.*?)\];", text, re.S)
            if found:
                family = os.path.splitext(os.path.basename(path))[0]
                out[family] = (set(re.findall(r'"([^"]+)"', found.group(1))), out_dir)
    return out


def family_of(ct, prefixes_of):
    prefix = ct.split(":")[0]
    owners = [f for f, (prefixes, _) in prefixes_of.items() if prefix in prefixes]
    if len(owners) != 1:
        sys.exit(f"facets: {ct} belongs to {len(owners)} schema families; list {prefix} in one family's PREFIXES")
    return owners[0]


def render_member(m, patterns):
    pattern_ids = []
    for p in m.patterns:
        if p not in patterns:
            patterns.append(p)
        pattern_ids.append(f"&P{patterns.index(p)}")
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


def render_rows(rows, patterns):
    body = []
    for (ct, attr), members in rows:
        rendered = ", ".join(render_member(m, patterns) for m in members)
        body.append(f"        Facets {{ ct: {rust_str(ct)}, attr: {rust_str(attr)}, any_of: &[{rendered}] }},")
    return body


def render(family, rows, list_rows, child_rows):
    patterns = []
    attrs = render_rows(rows, patterns)
    lists = render_rows(list_rows, patterns)
    children = render_rows(child_rows, patterns)
    names = ["Bound", "FacetTable", "Facets", "Kind", "Member", "Pattern"]
    body = "\n".join(attrs + lists + children)
    if "Bound {" not in body:
        names.remove("Bound")
    if not patterns:
        names.remove("Pattern")
    if "Member {" not in body:
        names = [n for n in names if n not in ("Kind", "Member")]
    if not (attrs or lists or children):
        names.remove("Facets")
    out = ["// Generated by tools/model-gen/facets.py from the Open XML SDK schema descriptions and the",
           "// ECMA-376 schemas. Do not edit; rerun the generator.",
           "",
           f"use super::{{{', '.join(names)}}};",
           ""]
    if patterns:
        out.append("// The XSD patterns the rows name; each matches a whole value.")
        for i, p in enumerate(patterns):
            out += ["#[rustfmt::skip]", f"static P{i}: Pattern = Pattern::new({rust_str(p)});"]
        out.append("")
    out += [f"/// The facets of the {family} family's bound attributes, of one item of its bound list",
            "/// attributes, and of its bound simple child elements (whose `attr` holds the element's",
            "/// qualified name), each sorted by type and name.",
            "#[rustfmt::skip]",
            "pub(super) static TABLE: FacetTable = FacetTable {",
            "    attributes: &["]
    out += attrs
    out += ["    ],", "    lists: &["]
    out += lists
    out += ["    ],", "    children: &["]
    out += children
    out += ["    ],", "};"]
    return "\n".join(out) + "\n"


def keep(members):
    """Whether a row is worth checking: some member limits its values, none takes everything,
    and not all are tokens a token enum already refuses."""
    if not members or any(m.free() for m in members) or not any(m.has_facets() for m in members):
        return False
    return not all(m.kind == "tokens" for m in members)


def keep_list(members):
    """Whether a list row is worth checking: an item has a form that limits it and none
    that takes everything. Tokens count, since a list field holds its value as a string."""
    return bool(members) and not any(m.free() for m in members) and any(m.has_facets() for m in members)


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    check = "--check" in sys.argv[1:]
    sdk_dir, ecma_dir, *pair_args = args
    pairs = []
    for arg in pair_args:
        schema_dir, sep, out_dir = arg.partition("=")
        if not sep:
            sys.exit(f"facets: {arg} is not <schema-dir>=<out-dir>")
        pairs.append((schema_dir, out_dir))
    schema_dirs = [schema_dir for schema_dir, _ in pairs]
    prefixes_of = families(pairs)
    if not prefixes_of:
        sys.exit(f"facets: {', '.join(schema_dirs)} declare no schema family (`pub const PREFIXES`)")
    sdk = Sdk(sdk_dir)
    prefix_of = {u: p for p, u in sdk.prefix_uri.items()}
    # The shared simple types (`s:ST_Guid`) the ECMA-376 schemas name.
    prefix_of.setdefault(SHARED_TYPES, "s")
    xsd = XsdDefs(ecma_dir, prefix_of)
    bound_attrs = bound_attributes(schema_dirs)

    facets = {}
    list_items = {}
    described = set()
    enum_lists = set()
    for ct in sorted(sdk.entries):
        d = sdk.definition(ct)
        for a in d.get("Attributes", []):
            q = a["QName"]
            key = (ct, q[1:] if q.startswith(":") else q)
            described.add(key)
            if a.get("Type", "").startswith("ListValue<"):
                list_items[key] = sdk_list_item(a)
                if a["Type"].startswith("ListValue<EnumValue<"):
                    enum_lists.add(key)
            else:
                facets[key] = sdk_facets(a, xsd)
    for ct, node in sorted(xsd.complex.items()):
        attrs, lists = {}, {}
        xsd_attributes(xsd, node, ct.split(":")[0], attrs, lists)
        for q, members in attrs.items():
            key = (ct, q)
            if key not in described:
                facets[key] = members
            # The SDK names a list of enum tokens by its .NET enum; the XSD gives the tokens.
            if lists.get(q) is not None and (key not in described or key in enum_lists):
                list_items[key] = lists[q]

    rows = [(key, facets[key]) for key in sorted(bound_attrs) if keep(facets.get(key))]
    list_rows = [(key, list_items[key]) for key in sorted(bound_attrs) if keep_list(list_items.get(key))]
    child_rows = []
    for ct, child in sorted(bound_children(schema_dirs)):
        members = child_facets(sdk, xsd, ct, child)
        if keep(members):
            child_rows.append(((ct, child), members))
    split = {f: ([], [], []) for f in prefixes_of}
    for i, table in enumerate((rows, list_rows, child_rows)):
        for row in table:
            split[family_of(row[0][0], prefixes_of)][i].append(row)
    counts = f"{len(rows)} attribute rows, {len(list_rows)} list rows, {len(child_rows)} child rows"
    for family, (attrs, lists, children) in split.items():
        out_path = os.path.join(prefixes_of[family][1], f"{family}.rs")
        text = render(family, attrs, lists, children)
        if check:
            current = open(out_path, encoding="utf-8").read() if os.path.exists(out_path) else ""
            if current != text:
                sys.exit(f"facets: {out_path} is not current; rerun tools/model-gen/facets.py")
            continue
        with open(out_path, "w", encoding="utf-8") as f:
            f.write(text)
    print(f"facets: {counts} in {len(split)} families" + (", current" if check else ""))


if __name__ == "__main__":
    main()
