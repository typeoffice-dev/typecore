//! Comparing the parts of two packages.

use super::*;

/// A difference between two packages, keyed by part name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartDifference {
    pub part: String,
    pub detail: String,
}

/// `e` with the element children of every element put in name order, children of one
/// name keeping their order among themselves; an element holding text keeps its children
/// as they are. Two trees equal in this form differ at most in the order of siblings of
/// different names.
pub fn in_name_order(e: &Element) -> Element {
    let mut children: Vec<Node> = e
        .children
        .iter()
        .map(|c| match c {
            Node::Element(x) => Node::Element(in_name_order(x)),
            Node::Text(t) => Node::Text(t.clone()),
        })
        .collect();
    if children.iter().all(|c| matches!(c, Node::Element(_))) {
        children.sort_by(|x, y| match (x, y) {
            (Node::Element(x), Node::Element(y)) => x.name.cmp(&y.name),
            _ => std::cmp::Ordering::Equal,
        });
    }
    Element {
        name: e.name.clone(),
        attributes: e.attributes.clone(),
        children,
    }
}

/// Compares two packages part by part.
pub fn diff_packages(a: &[u8], b: &[u8]) -> Result<Vec<PartDifference>, Error> {
    diff_packages_with(a, b, None)
}

/// Compares two packages part by part with every XML part put [`in_name_order`] first:
/// the differences left are those that are not only the order of differently named
/// siblings.
pub fn diff_packages_in_name_order(a: &[u8], b: &[u8]) -> Result<Vec<PartDifference>, Error> {
    diff_packages_with(a, b, Some(in_name_order))
}

/// How two packages compare.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Comparison {
    /// Nothing differs.
    Same,
    /// Only the order of differently named siblings differs.
    ChildOrderOnly,
    /// Something else differs: the differences found with every part's children
    /// [`in_name_order`], so a reordering neither hides nor multiplies them.
    Different(Vec<PartDifference>),
}

/// Compares two packages and says whether they are the same, differ only in the order of
/// differently named siblings, or differ otherwise.
pub fn compare_packages(a: &[u8], b: &[u8]) -> Result<Comparison, Error> {
    if diff_packages(a, b)?.is_empty() {
        return Ok(Comparison::Same);
    }
    let rest = diff_packages_in_name_order(a, b)?;
    Ok(if rest.is_empty() {
        Comparison::ChildOrderOnly
    } else {
        Comparison::Different(rest)
    })
}

fn diff_packages_with(
    a: &[u8],
    b: &[u8],
    normalize: Option<fn(&Element) -> Element>,
) -> Result<Vec<PartDifference>, Error> {
    let pa = read_package(a)?;
    let pb = read_package(b)?;
    let mut out = Vec::new();
    let names: BTreeSet<&String> = pa.keys().chain(pb.keys()).collect();
    for name in names {
        if name.ends_with(".rels") {
            continue;
        }
        let (x, y) = match (pa.get(name), pb.get(name)) {
            (Some(x), Some(y)) => (x, y),
            (x, _) => {
                let side = if x.is_some() {
                    "only in the first package"
                } else {
                    "only in the second package"
                };
                out.push(PartDifference {
                    part: name.clone(),
                    detail: side.into(),
                });
                continue;
            }
        };
        if is_xml(name) {
            let ta = relationships_of(&pa, name).and_then(|r| {
                parse_part(x, Some(&r), referrer_relationships(&pa, name, x)?.as_ref())
            });
            let tb = relationships_of(&pb, name).and_then(|r| {
                parse_part(y, Some(&r), referrer_relationships(&pb, name, y)?.as_ref())
            });
            match (ta, tb) {
                (Ok(ta), Ok(tb)) => {
                    let (ta, tb) = match normalize {
                        Some(f) => (f(&ta), f(&tb)),
                        None => (ta, tb),
                    };
                    let d = if name == "[Content_Types].xml" {
                        diff_content_types(&ta, &tb)
                    } else {
                        diff(&ta, &tb)
                    };
                    out.extend(d.into_iter().map(|d| PartDifference {
                        part: name.clone(),
                        detail: d.to_string(),
                    }));
                }
                // A part that is not well-formed XML on either side compares by its bytes.
                (ta, tb) if x != y => out.push(PartDifference {
                    part: name.clone(),
                    detail: format!(
                        "not comparable as XML ({}; {}) and the bytes differ",
                        ta.err()
                            .map_or("first parses".into(), |e| format!("first: {e}")),
                        tb.err()
                            .map_or("second parses".into(), |e| format!("second: {e}"))
                    ),
                }),
                _ => {}
            }
        } else if x != y {
            out.push(PartDifference {
                part: name.clone(),
                detail: "bytes differ".into(),
            });
        }
    }
    Ok(out)
}

fn is_xml(name: &str) -> bool {
    name.ends_with(".xml") || name.ends_with(".vml")
}

fn read_package(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, Error> {
    let mut zip =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| Error::Zip(e.to_string()))?;
    let mut parts = BTreeMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| Error::Zip(e.to_string()))?;
        if f.is_dir() {
            continue;
        }
        let mut data = Vec::new();
        f.read_to_end(&mut data)?;
        let name = f
            .name()
            .map_err(|e| Error::Zip(e.to_string()))?
            .into_owned();
        parts.insert(name, data);
    }
    Ok(parts)
}

fn relationships_of(parts: &BTreeMap<String, Vec<u8>>, part: &str) -> Result<Relationships, Error> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let rels_name = if dir.is_empty() {
        format!("_rels/{file}.rels")
    } else {
        format!("{dir}/_rels/{file}.rels")
    };
    let mut out = Relationships::new();
    let Some(bytes) = parts.get(&rels_name) else {
        return Ok(out);
    };
    let root = parse(bytes, None)?;
    for child in &root.children {
        let Node::Element(r) = child else { continue };
        let get = |k: &str| {
            r.attributes
                .get(&Name {
                    ns: String::new(),
                    local: k.into(),
                })
                .cloned()
                .unwrap_or_default()
        };
        let external = get("TargetMode") == "External";
        let target = if external {
            get("Target")
        } else {
            resolve(dir, &get("Target"))
        };
        out.insert(get("Id"), (get("Type"), target));
    }
    Ok(out)
}

/// The relationships of the part that relates `part` as a diagram's data part, when `part`
/// names one of them in a `dsp:dataModelExt`.
fn referrer_relationships(
    parts: &BTreeMap<String, Vec<u8>>,
    part: &str,
    xml: &[u8],
) -> Result<Option<Relationships>, Error> {
    if !xml.windows(12).any(|w| w == b"dataModelExt") {
        return Ok(None);
    }
    for rels_name in parts.keys().filter(|n| n.ends_with(".rels")) {
        let Some((dir, file)) = rels_name
            .rsplit_once("/_rels/")
            .or_else(|| rels_name.strip_prefix("_rels/").map(|file| ("", file)))
        else {
            continue;
        };
        let source = match dir {
            "" => file.trim_end_matches(".rels").to_string(),
            dir => format!("{dir}/{}", file.trim_end_matches(".rels")),
        };
        let rels = relationships_of(parts, &source)?;
        if rels
            .values()
            .any(|(ty, target)| ty == DIAGRAM_DATA_REL && target == part)
        {
            return Ok(Some(rels));
        }
    }
    Ok(None)
}

pub(super) fn resolve(dir: &str, target: &str) -> String {
    let mut segs: Vec<&str> = if target.starts_with('/') {
        Vec::new()
    } else {
        dir.split('/').filter(|s| !s.is_empty()).collect()
    };
    for s in target.trim_start_matches('/').split('/') {
        match s {
            ".." => {
                segs.pop();
            }
            "." | "" => {}
            s => segs.push(s),
        }
    }
    segs.join("/")
}

fn diff_content_types(a: &Element, b: &Element) -> Vec<Difference> {
    let set = |e: &Element| -> BTreeSet<String> {
        e.children
            .iter()
            .filter_map(|c| match c {
                Node::Element(x) => Some(format!("{}{:?}", x.name.local, x.attributes)),
                Node::Text(_) => None,
            })
            .collect()
    };
    let (sa, sb) = (set(a), set(b));
    sa.symmetric_difference(&sb)
        .map(|d| Difference {
            path: "/Types".into(),
            detail: format!("entry only on one side: {d}"),
        })
        .collect()
}
