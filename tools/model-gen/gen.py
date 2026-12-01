"""Generates the schema-bound model types of one or more schema families from the Open XML SDK
schema descriptions under testing/schemas/open-xml-sdk.

Usage: python3 tools/model-gen/gen.py <sdk-dir> <ecma-376-dir> <out-dir> [<schema-dir>...] --config=<file>

The caller's configuration (a JSON object, see `caller_config`) names under `xsd` the ECMA-376
schema files whose types are also generated from the XSDs where the SDK descriptions leave them
out; `tools/model-gen/typecore-model.json` is typecore-model's. Each `<schema-dir>`'s family
modules (a file declaring `pub const PREFIXES`) name the namespace prefixes the output models;
without one, every selected namespace is modelled.

The output is generated once and then owned and edited by hand (see
docs/design/model.md); rerun only to start a namespace that is not yet modelled.
Every complex type of every modelled namespace becomes a struct in the module of
its namespace prefix; the XSDs are read only to give ECMA-376 attributes their
unit types. A construct the generator does not translate stops it with an error.

A namespace module longer than MAX_FILE_LINES is written as a directory module (`<prefix>/mod.rs`
and the types cut in order into files named after their first type), so no generated file passes
the repository's 500-line limit; the types keep their paths `schema::<prefix>::<Type>`.
"""
import collections
import glob
import json
import os
import re
import sys

KEYWORDS = {"type", "ref", "in", "mod", "fn", "use", "match", "loop", "box", "impl", "move", "self", "struct",
            "enum", "where", "dyn", "for", "as", "if", "else", "const", "static", "crate", "super", "trait", "let",
            "mut", "pub", "return", "true", "false", "while", "break", "continue", "unsafe", "extern", "async",
            "await", "abstract", "final", "override", "macro", "typeof", "virtual", "yield", "priv", "do",
            "become", "try", "gen", "unknown"}
UNBOUNDED = 10**9
CORRECTIONS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "sdk-corrections.json")
# Namespaces the Open XML SDK does not describe, one file each in its description form, written
# from the Microsoft document that publishes their schema (each file's `Source` names the sections).
SUPPLEMENTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "testing", "schemas", "ms-pptx")
XS = "{http://www.w3.org/2001/XMLSchema}"


class Stop(Exception):
    pass


def snake(name):
    s = re.sub(r"(?<=[a-z0-9])([A-Z])", r"_\1", name)
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", s).lower()
    s = re.sub(r"[^a-z0-9_]", "_", s).strip("_")
    if not s or s[0].isdigit():
        s = "v" + s
    return s + "_" if s in KEYWORDS else s


RESERVED_TYPES = {"Box", "Option", "Vec", "String", "Result", "Self", "Some", "None", "Ok", "Err", "Default", "Clone"}


def camel(name):
    parts = re.split(r"[^A-Za-z0-9]+", name)
    s = "".join(p[:1].upper() + p[1:] for p in parts if p)
    if not s or s[0].isdigit():
        s = "V" + s
    return s + "Value" if s in ("Self",) else s


def load(path):
    with open(path, encoding="utf-8-sig") as f:
        return json.load(f)


def caller_config(argv):
    """The caller's configuration, the JSON object `--config=<file>` names; empty without one.
    Its keys: `generator`, how a generated file's header names the generator (default
    `tools/model-gen`, the folder's path inside its own repository); `xsd`, the ECMA-376 schema
    files `gen.py` also generates from; `roots`, the document root table `roots.py` writes;
    `other_families`, what becomes of the namespaces the descriptions hold that no `<schema-dir>`
    models (see `Gen.target`): `"drop"` (the default) leaves their elements out, `"extension"`
    keeps them known without generating them."""
    paths = [a.partition("=")[2] for a in argv if a.startswith("--config=")]
    if len(paths) > 1:
        sys.exit("model-gen: give one --config")
    return load(paths[0]) if paths else {}


def generated_by(config, script):
    """The generator as a generated file's header names it."""
    return f"{config.get('generator', 'tools/model-gen')}/{script}"


def family_prefixes(schema_dir):
    """{family: prefixes} from the family modules of a schema folder (each `<family>.rs` that
    declares `pub const PREFIXES`)."""
    out = {}
    for path in sorted(glob.glob(os.path.join(schema_dir, "*.rs"))):
        text = open(path, encoding="utf-8").read()
        found = re.search(r"pub const PREFIXES: &\[&str\] = &\[(.*?)\];", text, re.S)
        if found:
            family = os.path.splitext(os.path.basename(path))[0]
            out[family] = set(re.findall(r'"([^"]+)"', found.group(1)))
    return out


class Sdk:
    """The selected schema descriptions, indexed by type and by enum class. `prefixes`, when
    given, limits the modelled namespaces to those; the descriptions of the others stay
    readable but are not modelled."""

    def __init__(self, directory, prefixes=None):
        self.selection = load(os.path.join(directory, "selection.json"))
        self.prefix_uri = {n["Prefix"]: n["Uri"] for n in load(os.path.join(directory, "namespaces.json")) if n["Prefix"]}
        self.entries = collections.defaultdict(list)
        self.by_class = {}
        self.enums = collections.defaultdict(list)
        self.modelled = set()
        for f in sorted(self.selection):
            doc = load(os.path.join(directory, f))
            self.modelled.add(self.selection[f]["prefix"])
            for e in doc.get("Enums", []):
                self.enums[e["Name"]].append(e)
            for t in doc.get("Types", []):
                ct, _, elem = t["Name"].partition("/")
                self.entries[ct].append(t)
                self.by_class[t["ClassName"]] = t
        for doc in supplements():
            self.supplement(doc)
        self.correct(load(CORRECTIONS))
        # Every namespace the descriptions hold, modelled or not.
        self.described = set(self.modelled)
        if prefixes is not None:
            self.modelled &= set(prefixes)

    def supplement(self, doc):
        """Adds a supplementary description: its namespace, types and enums as a selected
        file's, and each `Placements` entry's element as an option of the choice holding
        `Choice` in `Type`'s particle and among `Type`'s children."""
        self.prefix_uri[doc["Prefix"]] = doc["TargetNamespace"]
        self.modelled.add(doc["Prefix"])
        for e in doc.get("Enums", []):
            self.enums[e["Name"]].append(e)
        for t in doc.get("Types", []):
            self.entries[t["Name"].partition("/")[0]].append(t)
            self.by_class[t["ClassName"]] = t
        for pl in doc.get("Placements", []):
            host = [t for t in self.entries.get(pl["Type"].partition("/")[0], []) if t["Name"] == pl["Type"]]
            choice = next((c for t in host for c in choices_holding(t.get("Particle"), pl["Choice"])), None)
            if choice is None:
                raise Stop(f"supplement {doc['Prefix']}: {pl['Type']} has no choice holding {pl['Choice']}")
            choice["Items"].append({"Name": pl["Add"]})
            for t in host:
                t.setdefault("Children", []).append({"Name": pl["Add"]})

    def correct(self, corrections):
        """Applies `sdk-corrections.json`, where the descriptions differ from the document
        that publishes the schema: an attribute's type (`corrected`, a token type the
        descriptions leave as a string) or its qualified name (`corrected_qname`), and a
        child's element and type (`child` → `corrected_child`). An entry whose attribute or
        child the descriptions no longer state as it says stops the run, so a correction
        never outlives its cause."""
        for c in corrections:
            if "child" in c:
                hosts = self.entries.get(c["type"], [])
                found = [t for t in hosts if any(ch["Name"] == c["child"] for ch in t.get("Children", []))]
                if not found:
                    raise Stop(f"sdk-corrections.json: {c['type']} has no child {c['child']}")
                for t in found:
                    for ch in t.get("Children", []):
                        if ch["Name"] == c["child"]:
                            ch["Name"] = c["corrected_child"]
                    rename_items(t.get("Particle"), c["child"], c["corrected_child"])
                # The wrong declaration goes with its last reference, so no extension takes
                # its children as its own.
                ct, _, _ = c["child"].partition("/")
                if not any(ch["Name"] == c["child"] for ts in self.entries.values() for t in ts
                           for ch in t.get("Children", [])):
                    self.entries[ct] = [t for t in self.entries[ct] if t["Name"] != c["child"]]
                    # A type left with no entry is no longer described at all.
                    if not self.entries[ct]:
                        del self.entries[ct]
                continue
            attrs = [a for t in self.entries.get(c["type"], []) for a in t.get("Attributes", [])
                     if a["QName"] == c["attribute"]]
            if not attrs or any(a.get("Type") != c["sdk_type"] for a in attrs):
                raise Stop(f"sdk-corrections.json: {c['type']}@{c['attribute']} is not {c['sdk_type']}")
            for a in attrs:
                if "corrected" in c:
                    a["Type"] = c["corrected"]
                if "corrected_qname" in c:
                    a["QName"] = c["corrected_qname"]

    def definition(self, ct):
        """A type's attributes and particle, merged from every entry the SDK keeps for it.

        The SDK splits a type: an abstract entry (`ct/`) or a base class can carry the
        attributes while only the concrete entries (`ct/element`) carry the particle,
        so neither alone describes the type.
        """
        entries = list(self.entries.get(ct, []))
        if not entries:
            return None
        related = list(entries)
        for t in entries:
            base = self.by_class.get(t.get("BaseClass", ""))
            if base is not None and base not in related:
                related.append(base)
        ordered = [t for t in related if t["Name"].endswith("/")] + [t for t in related if not t["Name"].endswith("/")]
        merged = {"Name": ct + "/", "Attributes": [], "Particle": None}
        seen = set()
        for t in ordered:
            for a in t.get("Attributes", []):
                if a["QName"] not in seen:
                    seen.add(a["QName"])
                    merged["Attributes"].append(a)
            if merged["Particle"] is None and t.get("Particle"):
                merged["Particle"] = t["Particle"]
            for flag in ("IsLeafText", "IsLeafElement"):
                if t.get(flag):
                    merged[flag] = True
            if "Validators" in t and "Validators" not in merged:
                merged["Validators"] = t["Validators"]
        return merged


class XsdUnits:
    """Attribute unit types for ECMA-376 complex types, read from the XSDs."""

    UNIT_PATTERNS = [
        (re.compile(r"Coordinate|LineWidth|TextMargin|TextIndent|PositiveCoordinate"), "units::Emu"),
        (re.compile(r"Angle"), "units::Angle"),
        (re.compile(r"Percent"), "units::Percent"),
        (re.compile(r"^ST_TextFontSize$"), "units::FontSize"),
    ]

    def __init__(self, directory, prefix_of):
        from lxml import etree
        self.attr_type = {}
        for path in glob.glob(os.path.join(directory, "*.xsd")):
            root = etree.parse(path).getroot()
            tns = root.get("targetNamespace")
            prefix = prefix_of.get(tns)
            if prefix is None:
                continue
            groups = {g.get("name"): g for g in root.findall(XS + "attributeGroup")}
            for ct in root.findall(XS + "complexType"):
                key = f"{prefix}:{ct.get('name')}"
                for a in ct.iter(XS + "attribute"):
                    if a.get("name") and a.get("type"):
                        self.attr_type[(key, a.get("name"))] = a.get("type").split(":")[-1]
                for ag in ct.iter(XS + "attributeGroup"):
                    g = groups.get((ag.get("ref") or "").split(":")[-1])
                    if g is not None:
                        for a in g.iter(XS + "attribute"):
                            if a.get("name") and a.get("type"):
                                self.attr_type[(key, a.get("name"))] = a.get("type").split(":")[-1]

    def unit(self, ct, attr):
        st = self.attr_type.get((ct, attr))
        if st is None:
            return None
        for pattern, unit in self.UNIT_PATTERNS:
            if pattern.search(st):
                return unit
        return None


class XsdDefs:
    """ECMA-376 complex types in the Open XML SDK's description form, and every
    enumeration's tokens, so the generator can fill what the SDK descriptions leave out. The
    namespaces of the schema files `scope` names are the ones generated from the XSDs."""

    INTEGER = {"int", "long", "short", "byte", "integer", "nonNegativeInteger", "positiveInteger", "unsignedInt",
               "unsignedShort", "unsignedByte", "negativeInteger", "nonPositiveInteger"}
    MEASURE = {"ST_Percentage", "ST_UniversalMeasure", "ST_PositivePercentage", "ST_FixedPercentage",
               "ST_PositiveFixedPercentage", "ST_TwipsMeasure", "ST_PositiveUniversalMeasure"}

    def __init__(self, directory, prefix_of, scope=()):
        from lxml import etree
        self.prefix_of = prefix_of
        self.complex, self.simple, self.groups, self.agroups, self.elements = {}, {}, {}, {}, {}
        self.qualified_attrs = set()
        self.in_scope = set()
        # Every namespace an ECMA-376 schema file defines: a main namespace, never an extension's.
        self.main = set()
        for path in sorted(glob.glob(os.path.join(directory, "*.xsd"))):
            root = etree.parse(path).getroot()
            tns = root.get("targetNamespace")
            if tns not in prefix_of:
                continue
            p = prefix_of[tns]
            self.main.add(p)
            if root.get("attributeFormDefault") == "qualified":
                self.qualified_attrs.add(p)
            if os.path.basename(path) in scope:
                self.in_scope.add(p)
            for c in root:
                name = c.get("name")
                if name is None:
                    continue
                key = f"{p}:{name}"
                table = {XS + "complexType": self.complex, XS + "simpleType": self.simple, XS + "group": self.groups,
                         XS + "attributeGroup": self.agroups, XS + "element": self.elements}.get(c.tag)
                if table is not None:
                    table[key] = c

    def key(self, node, value):
        p, _, local = value.rpartition(":")
        uri = node.nsmap.get(p or None)
        if uri == "http://www.w3.org/2001/XMLSchema":
            return f"xsd:{local}"
        return f"{self.prefix_of.get(uri, '?')}:{local}"

    def tokens(self, st):
        node = self.simple.get(st)
        if node is None:
            return []
        return [e.get("value") for e in node.iter(XS + "enumeration")]

    def value_kind(self, st, depth=0):
        """The SDK-style value type of a simple type: an enum marker, or a base kind."""
        if st.startswith("xsd:"):
            local = st[4:]
            if local == "boolean":
                return "BooleanValue"
            if local in self.INTEGER:
                return "Int64Value"
            if local == "unsignedLong":
                return "UInt64Value"
            if local in ("double", "float", "decimal"):
                return "DoubleValue"
            return "StringValue"
        if st.split(":")[1] in self.MEASURE:
            return "Int64Value"
        node = self.simple.get(st)
        if node is None or depth > 8:
            return "StringValue"
        if self.tokens(st) and node.find(XS + "restriction") is not None:
            return f"XsdEnum<{st}>"
        if depth == 0 and self.compound(st) is not None:
            return f"XsdUnion<{st}>" if self.compound(st)[0] == "union" else f"XsdList<{st}>"
        r = node.find(XS + "restriction")
        if r is not None:
            return self.value_kind(self.key(r, r.get("base")), depth + 1)
        u = node.find(XS + "union")
        if u is not None:
            kinds = {self.value_kind(self.key(u, m), depth + 1) for m in (u.get("memberTypes") or "").split()}
            if kinds and kinds <= {"Int64Value", "StringValue"} and "Int64Value" in kinds:
                return "Int64Value"
        return "StringValue"

    def is_enum(self, st):
        node = self.simple.get(st)
        return node is not None and bool(self.tokens(st)) and node.find(XS + "restriction") is not None

    def members(self, st, depth=0):
        """The member types of a union, nested unions flattened, in schema order."""
        node = self.simple.get(st)
        u = node.find(XS + "union") if node is not None else None
        if u is None or depth > 8:
            return [st]
        out = []
        for m in (u.get("memberTypes") or "").split():
            out += self.members(self.key(u, m), depth + 1)
        return out

    def compound(self, st):
        """("union", members) for a union with an enumeration among its members, ("list",
        item) for a list of an enumeration's tokens, else None."""
        node = self.simple.get(st)
        if node is None:
            return None
        if node.find(XS + "union") is not None:
            members = self.members(st)
            return ("union", members) if any(self.is_enum(m) for m in members) else None
        lst = node.find(XS + "list")
        if lst is not None and lst.get("itemType"):
            item = self.key(lst, lst.get("itemType"))
            return ("list", item) if self.is_enum(item) else None
        return None

    def definition(self, ct):
        node = self.complex.get(ct)
        if node is None:
            return None
        prefix = ct.split(":")[0]
        out = {"Name": ct + "/", "Attributes": [], "Particle": None}
        self.collect(node, prefix, out)
        return out

    def collect(self, node, prefix, out):
        for c in node:
            tag = c.tag
            if tag == XS + "attribute":
                if c.get("ref"):
                    q = c.get("ref")
                    ref_prefix = self.key(c, q).split(":")[0]
                    qname = f"{ref_prefix}:{q.split(':')[-1]}"
                    t = "StringValue"
                else:
                    qname = (f"{prefix}:" if prefix in self.qualified_attrs or c.get("form") == "qualified" else ":") + c.get("name")
                    t = self.value_kind(self.key(c, c.get("type"))) if c.get("type") else "StringValue"
                v = [{"Name": "RequiredValidator"}] if c.get("use") == "required" else []
                out["Attributes"].append({"QName": qname, "Type": t, "Validators": v})
            elif tag == XS + "attributeGroup" and c.get("ref"):
                g = self.agroups.get(self.key(c, c.get("ref")))
                if g is not None:
                    self.collect(g, prefix, out)
            elif tag in (XS + "sequence", XS + "choice", XS + "group", XS + "all"):
                out["Particle"] = self.particle(c)
            elif tag in (XS + "complexContent", XS + "simpleContent"):
                for ext in c:
                    if ext.tag not in (XS + "extension", XS + "restriction"):
                        continue
                    base = self.key(ext, ext.get("base"))
                    if tag == XS + "simpleContent":
                        out["IsLeafText"] = True
                    elif base in self.complex:
                        self.collect(self.complex[base], prefix, out)
                    before = out["Particle"]
                    self.collect(ext, prefix, out)
                    if before is not None and out["Particle"] is not before:
                        out["Particle"] = {"Kind": "Sequence", "Items": [before, out["Particle"]]}

    def occurs(self, c):
        lo = int(c.get("minOccurs", "1"))
        hi = c.get("maxOccurs", "1")
        o = {"Min": lo}
        if hi != "unbounded":
            o["Max"] = int(hi)
        return [o]

    def particle(self, c):
        tag = c.tag
        if tag == XS + "element":
            if c.get("ref"):
                key = self.key(c, c.get("ref"))
                decl = self.elements.get(key)
                ty = self.key(decl, decl.get("type")) if decl is not None and decl.get("type") else "xsd:string"
                elem = key
            else:
                tns = c.getroottree().getroot().get("targetNamespace")
                elem = f"{self.prefix_of[tns]}:{c.get('name')}"
                ty = self.key(c, c.get("type")) if c.get("type") else "xsd:string"
            if not ty.startswith("xsd:") and ty not in self.complex:
                kind = self.value_kind(ty)
                ty = {"BooleanValue": "xsd:boolean", "Int64Value": "xsd:long", "DoubleValue": "xsd:double"}.get(kind, "xsd:string")
            return {"Name": f"{ty}/{elem}", "Occurs": self.occurs(c)}
        if tag == XS + "group":
            g = self.groups.get(self.key(c, c.get("ref")))
            inner = [self.particle(x) for x in g if x.tag in (XS + "sequence", XS + "choice")] if g is not None else []
            return {"Kind": "Group", "Name": c.get("ref"), "Occurs": self.occurs(c), "Items": inner}
        if tag == XS + "any":
            return {"Kind": "Any", "Occurs": self.occurs(c)}
        kind = {XS + "sequence": "Sequence", XS + "choice": "Choice", XS + "all": "Sequence"}[tag]
        items = [self.particle(x) for x in c if x.tag in (XS + "element", XS + "group", XS + "sequence", XS + "choice", XS + "any")]
        return {"Kind": kind, "Occurs": self.occurs(c), "Items": items}


def supplements():
    """Every supplementary description in `SUPPLEMENTS`, by file name."""
    return [load(path) for path in sorted(glob.glob(os.path.join(SUPPLEMENTS, "*.json")))]


def rename_items(p, name, new):
    """Renames every item of particle `p` named `name` to `new`."""
    if not p:
        return
    if p.get("Name") == name and "Kind" not in p:
        p["Name"] = new
    for i in p.get("Items", []):
        rename_items(i, name, new)


def choices_holding(p, name):
    """The choice particles in `p` that hold an item named `name` directly."""
    if not p or "Kind" not in p:
        return []
    found = [p] if p["Kind"] == "Choice" and any(i.get("Name") == name for i in p.get("Items", [])) else []
    for i in p.get("Items", []):
        found += choices_holding(i, name)
    return found


def has_any(p):
    if p is None or "Kind" not in p:
        return False
    return p["Kind"] == "Any" or any(has_any(i) for i in p.get("Items", []))


def with_types(p, sdk_items):
    """The particle with each element typed as the SDK types it, where the SDK has it."""
    if "Kind" not in p:
        elem = p["Name"].split("/", 1)[1]
        return dict(p, Name=sdk_items.get(elem, p["Name"]))
    return dict(p, Items=[with_types(i, sdk_items) for i in p.get("Items", [])])


def leaf_names(p):
    if p is None:
        return set()
    if "Kind" not in p:
        return {p["Name"].split("/", 1)[1]}
    out = set()
    for i in p.get("Items", []):
        out |= leaf_names(i)
    return out


def leaves_of(p):
    if p is None:
        return []
    if "Kind" not in p:
        return [p]
    out = []
    for i in p.get("Items", []):
        out.extend(leaves_of(i))
    return out


class Gen:
    def __init__(self, sdk, units, xsd, other_families="drop"):
        if other_families not in ("drop", "extension"):
            raise Stop(f"other_families: {other_families!r} is neither \"drop\" nor \"extension\"")
        self.sdk, self.units, self.xsd = sdk, units, xsd
        # The namespaces whose elements the output places: the modelled ones, and with
        # `other_families` "extension" every namespace the descriptions hold.
        self.extension = other_families == "extension"
        self.known = sdk.described if self.extension else set(sdk.modelled)
        self.structs = {}      # ct -> (module, name, ct, fields, text)
        self.enums = {}        # (module, name) -> variants
        self.tokens = {}       # st -> (module, name, tokens)
        self.unions = {}       # key -> (module, name, st, [(kind, variant, rust)], list)
        self.names = collections.defaultdict(set)
        self.order = collections.defaultdict(list)
        # The types the SDK gives the `ext` items of an extension list.
        self.ext_items = set()
        for ct in sdk.entries:
            if ct.split(":", 1)[1].endswith("ExtensionList"):
                d = sdk.definition(ct)
                for leaf in leaves_of(d.get("Particle") if d else None):
                    if leaf["Name"].split("/")[-1].split(":")[-1] == "ext":
                        self.ext_items.add(leaf["Name"].split("/")[0])

    def module(self, prefix):
        return snake(prefix)

    def claim(self, module, base):
        if base in RESERVED_TYPES:
            base += "Element"
        name, i = base, 2
        while name in self.names[module]:
            name, i = f"{base}{i}", i + 1
        self.names[module].add(name)
        return name

    def type_ref(self, module, target_module, name):
        return name if module == target_module else f"{target_module}::{name}"

    # values -------------------------------------------------------------------------------------

    def value_type(self, module, attr_type, attr=None, owner=None):
        base = attr_type.split("<")[0]
        if base == "XsdUnion":
            return self.xsd_union(module, attr_type[attr_type.index("<") + 1:-1])
        if base == "XsdList":
            return self.xsd_list(module, attr_type[attr_type.index("<") + 1:-1])
        if attr is not None and base == "StringValue":
            union = [v for v in attr.get("Validators", []) if "UnionId" in v]
            if any(v.get("Name") == "EnumValidator" for v in union):
                return self.sdk_union(module, owner, attr, union)
        if attr_type.startswith("ListValue<EnumValue<"):
            cls = attr_type[len("ListValue<EnumValue<"):-2].split(".")[-1]
            item = self.token_enum(module, cls)
            if item != "String":
                return self.sdk_list(module, owner, attr, item)
        if base == "BooleanValue" or base == "TrueFalseValue" or base == "OnOffValue" or base == "TrueFalseBlankValue":
            return "bool"
        # An integer is a plain integer unless the XSD gives the attribute a unit (below).
        if base in ("Int32Value", "Int64Value", "IntegerValue", "Int16Value", "ByteValue", "SByteValue", "UInt16Value", "UInt32Value"):
            return "i64"
        if base == "UInt64Value":
            return "u64"
        if base in ("DoubleValue", "SingleValue", "DecimalValue"):
            return "units::XsdDouble"
        if base == "EnumValue":
            cls = attr_type[attr_type.index("<") + 1:-1].split(".")[-1]
            return self.token_enum(module, cls)
        if base == "XsdEnum":
            return self.xsd_token_enum(module, attr_type[attr_type.index("<") + 1:-1])
        return "String"

    PRIMITIVE = {"BooleanValue": "units::XsdBoolean", "Int64Value": "i64", "UInt64Value": "u64",
                 "DoubleValue": "units::XsdDouble", "StringValue": "String"}
    VARIANT = {"i64": "Integer", "u64": "Unsigned", "units::XsdDouble": "Double", "units::XsdBoolean": "Boolean",
               "String": "String", "units::Measure": "Measure"}

    def union_type(self, module, key, name, st, members, is_list):
        """Records a union (or list) value type: `members` are (kind, rust) in schema order."""
        if key not in self.unions:
            name = self.claim(module, name)
            seen, out = set(), []
            for kind, rust in members:
                variant = rust.rsplit("::", 1)[-1] if kind == "token" else self.VARIANT[rust]
                if variant in seen:
                    continue
                seen.add(variant)
                out.append((kind, variant, rust))
            self.unions[key] = (module, name, st, out, is_list)
            self.order[module].append(("union", key))
        m, name = self.unions[key][0], self.unions[key][1]
        return m, name

    def xsd_member(self, module, st):
        if self.xsd.is_enum(st):
            return ("token", self.xsd_token_enum(module, st))
        if st.split(":")[1] in self.xsd.MEASURE:
            return ("value", "units::Measure")
        return ("value", self.PRIMITIVE.get(self.xsd.value_kind(st), "String"))

    def xsd_union(self, module, st):
        prefix, local = st.split(":", 1)
        m = self.module(prefix)
        members = [self.xsd_member(m, x) for x in self.xsd.members(st)]
        m, name = self.union_type(m, st, camel(local.removeprefix("ST_")), st, members, False)
        return self.type_ref(module, m, name)

    def xsd_list(self, module, st):
        prefix, local = st.split(":", 1)
        m = self.module(prefix)
        item = self.xsd.compound(st)[1]
        m, name = self.union_type(m, st, camel(local.removeprefix("ST_")), st, [("token", self.xsd_token_enum(m, item))], True)
        return self.type_ref(module, m, name)

    def sdk_union(self, module, owner, attr, validators):
        """A union an extension attribute's validators describe (the SDK names no union type)."""
        members = []
        for v in validators:
            t = v.get("Type", "")
            if v["Name"] == "EnumValidator":
                entry = next((e for es in self.sdk.enums.values() for e in es if e["Type"] == t), None)
                if entry is not None:
                    members.append(("token", self.token_enum_entry(module, entry)))
                elif self.xsd.is_enum(t):
                    members.append(("token", self.xsd_token_enum(module, t)))
            elif v["Name"] == "NumberValidator":
                members.append(("value", self.PRIMITIVE.get(self.xsd.value_kind(t), "String") if t else "String"))
            elif v["Name"] == "StringValidator":
                members.append(("value", "String"))
        local = attr["QName"].split(":")[-1]
        key = f"{owner}@{local}"
        m, name = self.union_type(module, key, camel(owner.split(":", 1)[1].removeprefix("CT_")) + camel(local), key, members, False)
        return self.type_ref(module, m, name)

    def sdk_list(self, module, owner, attr, item):
        local = attr["QName"].split(":")[-1]
        key = f"{owner}@{local}"
        m, name = self.union_type(module, key, camel(owner.split(":", 1)[1].removeprefix("CT_")) + camel(local), key, [("token", item)], True)
        return self.type_ref(module, m, name)

    def xsd_token_enum(self, module, st):
        if st not in self.tokens:
            prefix, local = st.split(":", 1)
            m = self.module(prefix)
            name = self.claim(m, camel(local.removeprefix("ST_")))
            self.tokens[st] = (m, name, self.xsd.tokens(st))
            self.order[m].append(("token", st))
        m, name, _ = self.tokens[st]
        return self.type_ref(module, m, name)

    def token_enum(self, module, cls):
        """The token enum an SDK attribute's `EnumValue<...Class>` names; a class name two
        namespaces share resolves to the one in the attribute's own namespace."""
        candidates = self.sdk.enums.get(cls, [])
        if not candidates:
            return "String"
        own = [e for e in candidates if self.module(e["Type"].split(":")[0]) == module]
        return self.token_enum_entry(module, (own or candidates)[0])

    def token_enum_entry(self, module, e):
        st = e["Type"]
        if st in self.tokens:
            m, name, _ = self.tokens[st]
            return self.type_ref(module, m, name)
        prefix, local = st.split(":", 1)
        m = self.module(prefix)
        name = self.claim(m, camel(local.removeprefix("ST_")))
        values = self.xsd.tokens(st) + [f["Value"] for f in e.get("Facets", []) if f["Value"] not in self.xsd.tokens(st)]
        self.tokens[st] = (m, name, values)
        self.order[m].append(("token", st))
        return self.type_ref(module, m, name)

    def leaf_value(self, entry):
        for v in entry.get("Validators", []):
            t = v.get("Type", "")
            if t in ("xsd:int", "xsd:long", "xsd:unsignedInt", "xsd:short", "xsd:unsignedShort", "xsd:byte", "xsd:unsignedByte", "xsd:integer"):
                return "i64"
            if t in ("xsd:double", "xsd:float", "xsd:decimal"):
                return "units::XsdDouble"
            if t == "xsd:boolean":
                return "bool"
        return "String"

    # complex types ------------------------------------------------------------------------------

    def complex(self, ct):
        """The Rust type of a complex type, generating it when first seen."""
        if ct in self.structs:
            m, name = self.structs[ct][0], self.structs[ct][1]
            return m, name
        d = self.merged(ct)
        if d is None:
            return None
        prefix = ct.split(":")[0]
        m = self.module(prefix)
        name = self.claim(m, camel(ct.split(":", 1)[1].removeprefix("CT_")))
        self.structs[ct] = (m, name, ct, None, False)
        self.order[m].append(("struct", ct))
        fields, used = [], set()
        for a in d.get("Attributes", []):
            qn = a["QName"]
            xml = qn[1:] if qn.startswith(":") else qn
            local = xml.split(":")[-1]
            vt = self.value_type(m, a.get("Type", "StringValue"), a, ct)
            unit = self.units.unit(ct, local) if not qn.startswith(":") or True else None
            if unit and vt in ("i64",):
                vt = unit
            required = any(v.get("Name") == "RequiredValidator" for v in a.get("Validators", []))
            fields.append(dict(kind="attr", name=self.field(xml if ":" in xml else local, used), xml=xml, rust=f"Option<{vt}>", required=required))
        if ct in self.ext_items and not any(f["xml"] == "uri" for f in fields):
            # Required unless the type also types an element that is not an `ext`.
            only_ext = all(t["Name"].split("/")[-1].split(":")[-1] in ("", "ext") for t in self.sdk.entries[ct])
            fields.append(dict(kind="attr", name=self.field("uri", used), xml="uri", rust="Option<String>", required=only_ext,
                               doc="The XSD requires `uri` on every `ext`; the Open XML SDK leaves it out of this type."))
        text = bool(d.get("IsLeafText"))
        if text:
            fields.append(dict(kind="text", name=self.field("text", used)))
        particle = d.get("Particle")
        if particle and has_any(particle):
            extra = self.open_content(ct, d)
            if extra:
                particle = {"Kind": "Sequence", "Items": [particle, {"Kind": "Choice", "Name": "content", "Occurs": [{"Min": 0}], "Items": extra}]}
        if particle:
            self.flatten(particle, ct, m, fields, used, 1, 1, None)
        fields.append(dict(kind="unknown", name="unknown"))
        self.structs[ct] = (m, name, ct, fields, text)
        return m, name

    def merged(self, ct):
        """The SDK description of a type, completed from the XSD: attributes the SDK
        leaves out, enumerations as XSD tokens, and the XSD particle where the SDK's
        lacks an XSD element (the SDK-only elements kept as a choice after it)."""
        sdk = self.sdk.definition(ct)
        xsd = self.xsd.definition(ct)
        if sdk is None:
            return xsd
        if xsd is None:
            return sdk
        out = dict(sdk)
        attrs = []
        xsd_attrs = {a["QName"]: a for a in xsd["Attributes"]}
        for a in sdk.get("Attributes", []):
            x = xsd_attrs.get(a["QName"])
            if x is not None and x["Type"].startswith(("XsdEnum<", "XsdUnion<", "XsdList<")):
                a = dict(a, Type=x["Type"])
            attrs.append(a)
        have = {a["QName"] for a in attrs}
        attrs += [a for q, a in xsd_attrs.items() if q not in have]
        out["Attributes"] = attrs
        sp, xp = sdk.get("Particle"), xsd.get("Particle")
        if xp is not None and not leaf_names(xp) <= leaf_names(sp):
            sdk_items = {l["Name"].split("/", 1)[1]: l["Name"] for l in leaves_of(sp)}
            xp = with_types(xp, sdk_items)
            extra = [l for l in leaves_of(sp) if l["Name"].split("/", 1)[1] not in leaf_names(xp)]
            out["Particle"] = xp if not extra else {"Kind": "Sequence", "Items": [xp, {"Kind": "Choice", "Occurs": [{"Min": 0}], "Items": extra}]}
        if xsd.get("IsLeafText"):
            out["IsLeafText"] = True
        return out

    def open_content(self, ct, d):
        """The elements an `Any` in a type's particle stands for: the SDK's child list of
        the type, or, for a generic extension (`ext` of any namespace), every child any
        SDK extension type lists."""
        names = []
        for t in self.sdk.entries.get(ct, []):
            names += [c["Name"] for c in t.get("Children", [])]
        if not names and any(t["Name"].split("/")[-1].split(":")[-1] == "ext" for t in self.sdk.entries.get(ct, [])) or ct.endswith(("CT_Extension", "CT_OfficeArtExtension")):
            for key, entries in self.sdk.entries.items():
                for t in entries:
                    if t["Name"].split("/")[-1].split(":")[-1] == "ext":
                        names += [c["Name"] for c in t.get("Children", [])]
            # An extension namespace's elements may stand in any generic extension: the
            # SDK's per-owner lists do not name every one (a16:colId, a16:rowId).
            for key, entries in sorted(self.sdk.entries.items()):
                for t in entries:
                    ct_key, _, elem = t["Name"].partition("/")
                    if elem and elem.split(":")[0] in self.known and elem.split(":")[0] not in self.xsd.main and not ct_key.startswith("xsd:"):
                        names.append(t["Name"])
        declared = leaf_names(d.get("Particle"))
        # Where one element name has several types of its own namespace (`cs:title` is a
        # chart style's `cs:CT_StyleEntry` and an orphan `cs:CT_TitleProps`), an extension
        # holds the declaration no particle places: the others stand in their own parents.
        # Where every type of a name is such an orphan (`c16:filteredLitCache` is three
        # types no particle places), the extension holds each, told apart by the children
        # their types declare.
        placed = self.placed_items()
        first, orphans = {}, {}
        for n in names:
            ct, _, elem = n.partition("/")
            orphan = n not in placed and ct.split(":")[0] == elem.split(":")[0]
            if elem not in first or (orphan and first[elem] in placed):
                first[elem] = n
            orphans.setdefault(elem, []).append(n if orphan else None)
        out, seen = [], set()
        for n in names:
            elem = n.split("/", 1)[1]
            if elem in declared or elem.split(":")[0] not in self.known:
                continue
            every = orphans[elem]
            if None not in every and len(set(every)) > 1:
                if n not in seen:
                    seen.add(n)
                    out.append({"Name": n})
                continue
            if elem in seen:
                continue
            seen.add(elem)
            out.append({"Name": first[elem]})
        return out

    def placed_items(self):
        """Every SDK element declaration (`ct/elem`) some type's particle places."""
        if not hasattr(self, "_placed"):
            self._placed = set()
            for entries in self.sdk.entries.values():
                for t in entries:
                    self._placed.update(l["Name"] for l in leaves_of(t.get("Particle")))
        return self._placed

    def field(self, xml, used):
        base = snake(xml.replace(":", "_") if xml.startswith(("r:", "xml:")) else xml.split(":")[-1])
        n, i = base, 2
        while n in used:
            n, i = f"{base}_{i}", i + 1
        used.add(n)
        return n

    def occurs(self, p, mn, mx):
        occ = p.get("Occurs")
        if not occ:
            return mn, mx
        o = occ[0]
        lo = o.get("Min", 0)
        hi = o.get("Max", UNBOUNDED)
        return mn * lo, min(UNBOUNDED, mx * hi)

    def leaves(self, p):
        """Every element a particle can produce, through nested groups and choices."""
        if "Kind" not in p:
            return [p["Name"]]
        out = []
        for i in p.get("Items", []):
            out.extend(self.leaves(i))
        return out

    def target(self, module, item):
        """How an element declaration (`ct/elem`) is held: `(how, rust, elem)`, where `how` is
        "simple", "complex" or "extension"; None when its type has no description. An element whose
        type belongs to a namespace that is known but not modelled is an "extension": the product
        that models that namespace reads it, so the output holds it as a `ProductElement`."""
        ct, _, elem = item.partition("/")
        if ct.startswith("xsd:"):
            entries = self.sdk.entries.get(ct, [])
            leaf = next((e for e in entries if e["Name"] == item), None)
            if leaf is not None:
                return ("simple", self.leaf_value(leaf), elem)
            return ("simple", {"xsd:boolean": "bool", "xsd:long": "i64", "xsd:double": "units::XsdDouble"}.get(ct, "String"), elem)
        d = self.merged(ct)
        if d is None:
            return None
        if self.extension and ct.split(":")[0] not in self.sdk.modelled:
            return ("extension", "ProductElement", elem)
        if d.get("IsLeafText") and not d.get("Attributes"):
            entry = next((e for e in self.sdk.entries[ct] if e["Name"] == item), d)
            return ("simple", self.leaf_value(entry), elem)
        m, name = self.complex(ct)
        return ("complex", self.type_ref(module, m, name), elem)

    def flatten(self, p, owner, module, fields, used, mn, mx, group):
        kind = p.get("Kind")
        if kind is None:
            lo, hi = self.occurs(p, mn, mx)
            t = self.target(module, p["Name"])
            if t is None:
                return
            how, rust, elem = t
            if how == "extension":
                raise Stop(f"{owner}: child {elem} of a namespace that is not modelled")
            if any(f.get("xml") == elem and f["kind"] == "child" for f in fields):
                f = next(f for f in fields if f.get("xml") == elem and f["kind"] == "child")
                f["rust"] = re.sub(r"^Option<(?:Box<)?(.*?)>?>$", r"Vec<\1>", f["rust"])
                return
            # An optional child element is boxed so a struct's size follows its own
            # field count, never the size of the tree under it.
            if hi > 1:
                ty = f"Vec<{rust}>"
            elif how == "simple":
                ty = f"Option<{rust}>"
            else:
                ty = f"Option<Box<{rust}>>"
            fields.append(dict(kind="child", name=self.field(elem, used), xml=elem, rust=ty, simple=how == "simple", required=lo >= 1))
            return
        lo, hi = self.occurs(p, mn, mx)
        items = p.get("Items", [])
        name = p.get("Name") or group
        if kind == "Any":
            return
        if kind == "Group":
            for i in items:
                self.flatten(i, owner, module, fields, used, lo, hi, name or group)
            return
        if kind == "Sequence":
            if hi > 1 and len(self.leaves(p)) > 1:
                self.choice_field(self.leaves(p), owner, module, fields, used, 0, hi, name)
                return
            for i in items:
                self.flatten(i, owner, module, fields, used, lo, hi, group)
            return
        if kind == "Choice":
            simple_branches = all("Kind" not in i or i.get("Kind") in ("Choice", "Group") and all("Kind" not in j or j.get("Kind") == "Choice" for j in i.get("Items", [])) for i in items)
            leaves = self.leaves(p)
            if simple_branches or hi > 1:
                self.choice_field(leaves, owner, module, fields, used, lo, hi, name)
            else:
                for i in items:
                    self.flatten(i, owner, module, fields, used, 0, hi, group)
            return
        raise Stop(f"{owner}: particle kind {kind}")

    def choice_field(self, leaves, owner, module, fields, used, lo, hi, group):
        variants, vused = [], set()
        seen_elems = set()
        for leaf in leaves:
            t = self.target(module, leaf)
            if t is None:
                continue
            how, rust, elem = t
            # An extension holds no type of its own; its element's type tells it apart.
            ty = leaf.partition("/")[0] if how == "extension" else rust
            if (elem, ty) in seen_elems:
                continue
            # A name several types share (`open_content`) names its later variants by type.
            shared = any(e == elem for e, _ in seen_elems)
            seen_elems.add((elem, ty))
            by_type = camel(ty.split(":", 1)[1].removeprefix("CT_")) if how == "extension" else camel(rust.split("::")[-1])
            vname = by_type if shared else camel(elem.split(":")[1])
            base, i = vname, 2
            while vname in vused:
                vname, i = f"{base}{i}", i + 1
            vused.add(vname)
            variants.append((vname, f"Box<{rust}>" if how == "complex" else rust, elem, how))
        if not variants:
            return
        owner_name = self.structs[owner][1]
        base = snake(group.split(":")[-1].removeprefix("EG_").removeprefix("AG_")) if group else "choice"
        fname = self.field(base, used)
        ename = self.claim(module, owner_name + camel(fname) + "Choice")
        self.enums[(module, ename)] = variants
        self.order[module].append(("enum", ename))
        card = "Vec" if hi > 1 else "Option"
        fields.append(dict(kind="choice", name=fname, rust=f"{card}<{ename}>", required=lo >= 1))

    # output -------------------------------------------------------------------------------------

    def render(self, out_dir):
        os.makedirs(out_dir, exist_ok=True)
        modules = sorted(self.order)
        for m in modules:
            lines = [f"//! Schema-bound types of the `{m}` namespace.", "",
                     "#![allow(clippy::large_enum_variant, clippy::enum_variant_names)]", "",
                     "#[allow(unused_imports)]", "use super::{" + ", ".join(x for x in modules if x != m) + "};" if len(modules) > 1 else "",
                     "#[allow(unused_imports)]", "use typecore_ooxml::value as units;",
                     ""]
            has_types = any(kind in ("struct", "enum") for kind, _ in self.order[m])
            if has_types:
                lines[-1:] = ["use typecore_ooxml::Unknown;", "use typecore_ooxml_derive::Ooxml;", ""]
            if any(how == "extension" for kind, key in self.order[m] if kind == "enum" for *_, how in self.enums[(m, key)]):
                lines[-1:] = [PRODUCT_ELEMENT, ""]
            structs = []
            for kind, key in self.order[m]:
                if kind == "struct":
                    _, name, ct, fields, _ = self.structs[key]
                    structs.append(name)
                    lines.append("#[derive(Debug, Clone, Default, PartialEq, Ooxml)]")
                    lines.append(f'#[ooxml(ct = "{ct}")]')
                    lines.append(f"pub struct {name} {{")
                    for f in fields:
                        req = ", required" if f.get("required") else ""
                        if f.get("doc"):
                            lines.append(f"    /// {f['doc']}")
                        if f["kind"] == "attr":
                            lines.append(f'    #[ooxml(attr = "{f["xml"]}"{req})]')
                        elif f["kind"] == "child":
                            lines.append(f'    #[ooxml(child = "{f["xml"]}"{", simple" if f["simple"] else ""}{req})]')
                        elif f["kind"] == "choice":
                            lines.append(f"    #[ooxml(choice{req})]")
                        elif f["kind"] == "text":
                            lines.append("    #[ooxml(text)]")
                            lines.append(f"    pub {f['name']}: Option<String>,")
                            continue
                        else:
                            lines.append("    #[ooxml(unknown)]")
                            lines.append("    pub unknown: Unknown,")
                            continue
                        lines.append(f"    pub {f['name']}: {f['rust']},")
                    lines.append("}")
                    lines.append("")
                elif kind == "enum":
                    lines.append("#[derive(Debug, Clone, PartialEq, Ooxml)]")
                    lines.append("#[ooxml(choice)]")
                    lines.append(f"pub enum {key} {{")
                    for vname, rust, elem, how in self.enums[(m, key)]:
                        flag = {"simple": ", simple", "extension": ", extension"}.get(how, "")
                        lines.append(f'    #[ooxml(child = "{elem}"{flag})]')
                        lines.append(f"    {vname}({rust}),")
                    lines.append("}")
                    lines.append("")
                elif kind == "union":
                    _, name, st, members, is_list = self.unions[key]
                    if is_list:
                        lines.append(f'typecore_ooxml::token_list!({name}, "{st}", {members[0][2]});')
                    else:
                        arms = ", ".join(f"{k} {v}({r})" for k, v, r in members)
                        lines.append(f'typecore_ooxml::union_value!({name}, "{st}", {{ {arms} }});')
                    lines.append("")
                else:
                    _, name, toks = self.tokens[key]
                    used, arms = set(), []
                    for t in toks:
                        v = camel(t) or "Empty"
                        base, i = v, 2
                        while v in used:
                            v, i = f"{base}{i}", i + 1
                        used.add(v)
                        arms.append(f'{v} => "{t}"')
                    if arms:
                        lines.append(f'typecore_ooxml::token_enum!({name}, "{key}", {{ {", ".join(arms)} }});')
                        lines.append("")
            tokens = [self.tokens[k][1] for kind, k in self.order[m] if kind == "token" and self.tokens[k][2]]
            lines.append("/// Every struct's binding table in this namespace.")
            lines.append("pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {")
            if structs:
                lines.append("    use typecore_ooxml::Bound;")
            lines.append("    vec![" + ", ".join(f"{n}::binding()" for n in structs) + "]")
            lines.append("}")
            lines.append("")
            lines.append("/// Every token enum's binding table in this namespace.")
            lines.append("pub fn token_bindings() -> Vec<typecore_ooxml::TokenBinding> {")
            lines.append("    vec![" + ", ".join(f"{n}::BINDING" for n in tokens) + "]")
            lines.append("}")
            unions = [self.unions[k][1] for kind, k in self.order[m] if kind == "union"]
            lines.append("")
            lines.append("/// Every union and list value type's binding table in this namespace.")
            lines.append("pub fn union_bindings() -> Vec<typecore_ooxml::UnionBinding> {")
            lines.append("    vec![" + ", ".join(f"{n}::BINDING" for n in unions) + "]")
            lines.append("}")
            write_module(out_dir, m, [l for l in lines if l is not None])
        mod = ["//! Schema-bound types of every modelled namespace, one module per namespace prefix.", ""]
        mod += [f"pub mod {m};" for m in modules]
        mod += ["", "/// The namespace prefixes these modules model.",
                "pub const MODELLED_PREFIXES: &[&str] = &[" + ", ".join(f'"{p}"' for p in sorted(self.sdk.modelled)) + "];", "",
                "/// Every struct's binding table.", "pub fn bindings() -> Vec<typecore_ooxml::TypeBinding> {",
                "    let mut out = Vec::new();"] + [f"    out.extend({m}::bindings());" for m in modules] + ["    out", "}", "",
                "/// Every token enum's binding table.", "pub fn token_bindings() -> Vec<typecore_ooxml::TokenBinding> {",
                "    let mut out = Vec::new();"] + [f"    out.extend({m}::token_bindings());" for m in modules] + ["    out", "}", "",
                "/// Every union and list value type's binding table.", "pub fn union_bindings() -> Vec<typecore_ooxml::UnionBinding> {",
                "    let mut out = Vec::new();"] + [f"    out.extend({m}::union_bindings());" for m in modules] + ["    out", "}", ""]
        with open(os.path.join(out_dir, "mod.rs"), "w") as f:
            f.write("\n".join(mod))


MAX_FILE_LINES = 470
PRODUCT_ELEMENT = "use typecore_ooxml::ProductElement;"


def write_module(out_dir, module, lines):
    """Writes a namespace module; one over MAX_FILE_LINES becomes a directory module.

    The directory form keeps the header and the binding functions in `mod.rs` and cuts the types, in
    order, into files of at most MAX_FILE_LINES lines, each named after its first type and
    re-exported from `mod.rs`, so every type keeps its path `schema::<prefix>::<Type>`.
    """
    if len(lines) <= MAX_FILE_LINES + 30:
        with open(os.path.join(out_dir, f"{module}.rs"), "w") as f:
            f.write("\n".join(lines) + "\n")
        return
    first = next(i for i, l in enumerate(lines) if l.startswith(("#[derive", "typecore_ooxml::")))
    last = lines.index("/// Every struct's binding table in this namespace.")
    blocks, block = [], []
    for l in lines[first:last]:
        block.append(l)
        if l == "":
            blocks.append(block)
            block = []
    blocks.append(block) if block else None
    chunks, cur = [], []
    for b in blocks:
        if cur and sum(map(len, cur)) + len(b) > MAX_FILE_LINES:
            chunks.append(cur)
            cur = []
        cur.append(b)
    chunks.append(cur)
    taken, names, mods = set(), [], []
    for ch in chunks:
        types = [t for b in ch for t in re.findall(r"^(?:pub (?:struct|enum) |typecore_ooxml::(?:token_enum|union_value|token_list)!\()(\w+)", "\n".join(b), re.M)]
        base = snake(types[0])
        while base in KEYWORDS or base == module or base in taken or base in modules_of(lines):
            base += "_types"
        taken.add(base)
        doc = f"Schema types `{types[0]}` to `{types[-1]}`." if len(types) > 1 else f"The schema type `{types[0]}`."
        body = [l for b in ch for l in b]
        while body and body[-1] == "":
            body.pop()
        os.makedirs(os.path.join(out_dir, module), exist_ok=True)
        with open(os.path.join(out_dir, module, f"{base}.rs"), "w") as f:
            imports = ["use super::*;"] + ([PRODUCT_ELEMENT] if any("ProductElement" in l for l in body) else [])
            f.write("\n".join([f"//! {doc}", ""] + imports + [""] + body) + "\n")
        mods.append(base)
    # The chunk files that hold a product's element import it themselves.
    head = [l for l in lines[:first] if l != PRODUCT_ELEMENT]
    while head and head[-1] == "":
        head.pop()
    out = head + [""] + [f"mod {m};" for m in mods] + [""] + [f"pub use {m}::*;" for m in mods] + [""] + lines[last:]
    os.makedirs(os.path.join(out_dir, module), exist_ok=True)
    with open(os.path.join(out_dir, module, "mod.rs"), "w") as f:
        f.write("\n".join(out) + "\n")


def modules_of(lines):
    """The sibling namespace modules a module imports; a chunk file may not take one of their names."""
    return {w for l in lines if l.startswith("use super::{") for w in re.findall(r"\w+", l)[2:]}


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    config = caller_config(sys.argv[1:])
    if len(args) < 3 or "xsd" not in config:
        sys.exit("usage: gen.py <sdk-dir> <ecma-376-dir> <out-dir> [<schema-dir>...] --config=<file with `xsd`>")
    sdk_dir, ecma_dir, out_dir, *schema_dirs = args
    prefixes = None
    if schema_dirs:
        prefixes = set().union(*(p for d in schema_dirs for p in family_prefixes(d).values()))
        if not prefixes:
            sys.exit(f"model-gen: {', '.join(schema_dirs)} declare no schema family (`pub const PREFIXES`)")
    sdk = Sdk(sdk_dir, prefixes)
    prefix_of = {u: p for p, u in sdk.prefix_uri.items()}
    xsd = XsdDefs(ecma_dir, prefix_of, set(config["xsd"]))
    try:
        gen = Gen(sdk, XsdUnits(ecma_dir, prefix_of), xsd, config.get("other_families", "drop"))
        for ct in sorted(sdk.entries):
            prefix = ct.split(":")[0]
            if prefix in sdk.modelled and ct.split(":", 1)[1].startswith("CT_"):
                gen.complex(ct)
        for ct in sorted(xsd.complex):
            if ct.split(":")[0] in xsd.in_scope:
                gen.complex(ct)
        for st in sorted(xsd.simple):
            if st.split(":")[0] in xsd.in_scope and xsd.tokens(st):
                gen.xsd_token_enum(st.split(":")[0], st)
        for cls, enums in sorted(sdk.enums.items()):
            for e in enums:
                prefix = e["Type"].split(":")[0]
                if prefix in sdk.modelled:
                    gen.token_enum_entry(gen.module(prefix), e)
    except Stop as e:
        sys.exit(f"model-gen: {e}")
    gen.render(out_dir)
    lines = sum(1 for f in glob.glob(os.path.join(out_dir, "**", "*.rs"), recursive=True) for _ in open(f))
    print(f"{len(gen.structs)} structs · {len(gen.enums)} choice enums · {len(gen.tokens)} token enums · "
          f"{len(gen.unions)} union and list types · {len(gen.order)} modules · {lines} lines")


if __name__ == "__main__":
    main()
