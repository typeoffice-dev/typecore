//! The data model as the layout definition walks it: the points of `dgm:dataModel`, the
//! hierarchy its `parOf` connections make, and the axes of ECMA-376 Part 1 §21.4.7
//! (`ST_AxisType`) and element types (`ST_ElementType`) over it.
//!
//! A point's children are the connections from it in `srcOrd` order, each contributing
//! its parent transition, its destination and its sibling transition, so that
//! `followSib` from a node with `ptType="sibTrans"` reaches the transition after it and
//! `precedSib` with `ptType="parTrans"` the one before it.

use std::collections::HashMap;

use slideglance_model::schema::{a, dgm};

/// What a point is (`ST_PtType`), presentation points included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Doc,
    Node,
    Asst,
    ParTrans,
    SibTrans,
    Pres,
}

/// One paragraph of a point's text: its words and the size a run states, in hundredths of
/// a point, when one does.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Words {
    pub text: String,
    pub size: Option<u32>,
}

/// One point of the data model.
#[derive(Debug, Clone)]
pub struct Point<'a> {
    pub id: String,
    pub kind: Kind,
    pub text: Vec<Words>,
    pub set: Option<&'a dgm::ElemPropSet>,
}

/// The data model with its hierarchy.
#[derive(Debug, Clone)]
pub struct Model<'a> {
    pub points: Vec<Point<'a>>,
    /// The point every walk starts from (`type="doc"`).
    pub doc: usize,
    /// Each point's child sequence: parent transition, node, sibling transition, per
    /// connection in `srcOrd` order.
    children: Vec<Vec<usize>>,
    parent: Vec<Option<usize>>,
    /// Points in document order (pre-order from the doc point).
    order: Vec<usize>,
}

fn kind_of(t: Option<&dgm::PtType>) -> Kind {
    match t {
        None | Some(dgm::PtType::Node) | Some(dgm::PtType::Unknown(_)) => Kind::Node,
        Some(dgm::PtType::Asst) => Kind::Asst,
        Some(dgm::PtType::Doc) => Kind::Doc,
        Some(dgm::PtType::Pres) => Kind::Pres,
        Some(dgm::PtType::ParTrans) => Kind::ParTrans,
        Some(dgm::PtType::SibTrans) => Kind::SibTrans,
    }
}

/// A text body's paragraphs, each its runs' words and the first size a run states.
pub fn words(body: Option<&a::TextBody>) -> Vec<Words> {
    let Some(body) = body else {
        return Vec::new();
    };
    body.p
        .iter()
        .map(|p| {
            let mut out = Words::default();
            for c in &p.choice {
                match c {
                    a::TextParagraphChoiceChoice::R(r) => {
                        if let Some(t) = &r.t {
                            out.text.push_str(t);
                        }
                        if out.size.is_none() {
                            out.size = r
                                .r_pr
                                .as_deref()
                                .and_then(|p| p.sz)
                                .map(|s| s.0.max(0) as u32);
                        }
                    }
                    a::TextParagraphChoiceChoice::Fld(f) => {
                        if let Some(t) = &f.t {
                            out.text.push_str(t);
                        }
                    }
                    a::TextParagraphChoiceChoice::Br(_) => out.text.push('\n'),
                    a::TextParagraphChoiceChoice::M(_) => {}
                }
            }
            out
        })
        .collect()
}

impl<'a> Model<'a> {
    /// The model of `data`, or `None` when it has no doc point.
    pub fn new(data: &'a dgm::DataModelRoot) -> Option<Self> {
        let pts = data
            .pt_lst
            .as_deref()
            .map(|l| l.pt.as_slice())
            .unwrap_or_default();
        let cxns = data
            .cxn_lst
            .as_deref()
            .map(|l| l.cxn.as_slice())
            .unwrap_or_default();
        let points: Vec<Point<'a>> = pts
            .iter()
            .map(|p| Point {
                id: p.model_id.clone().unwrap_or_default(),
                kind: kind_of(p.type_.as_ref()),
                text: words(p.t.as_deref()),
                set: p.pr_set.as_deref(),
            })
            .collect();
        let index: HashMap<&str, usize> = points
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.as_str(), i))
            .collect();
        let doc = points.iter().position(|p| p.kind == Kind::Doc)?;
        let mut links: Vec<Vec<(i64, usize, &dgm::Cxn)>> = vec![Vec::new(); points.len()];
        for c in cxns {
            if !matches!(c.type_, None | Some(dgm::CxnType::ParOf)) {
                continue;
            }
            let (Some(src), Some(dest)) = (
                c.src_id.as_deref().and_then(|s| index.get(s)),
                c.dest_id.as_deref().and_then(|s| index.get(s)),
            ) else {
                continue;
            };
            links[*src].push((c.src_ord.unwrap_or_default(), *dest, c));
        }
        let mut children = vec![Vec::new(); points.len()];
        let mut parent = vec![None; points.len()];
        for (src, list) in links.iter_mut().enumerate() {
            list.sort_by_key(|(ord, _, _)| *ord);
            for (_, dest, c) in list.iter() {
                let lookup =
                    |id: &Option<String>| id.as_deref().and_then(|s| index.get(s)).copied();
                for at in [
                    lookup(&c.par_trans_id),
                    Some(*dest),
                    lookup(&c.sib_trans_id),
                ]
                .into_iter()
                .flatten()
                {
                    children[src].push(at);
                    parent[at] = Some(src);
                }
            }
        }
        let mut order = Vec::new();
        let mut stack = vec![doc];
        let mut seen = vec![false; points.len()];
        while let Some(at) = stack.pop() {
            if std::mem::replace(&mut seen[at], true) {
                continue;
            }
            order.push(at);
            for c in children[at].iter().rev() {
                stack.push(*c);
            }
        }
        Some(Model {
            points,
            doc,
            children,
            parent,
            order,
        })
    }

    pub fn kind(&self, at: usize) -> Kind {
        self.points[at].kind
    }

    pub fn parent(&self, at: usize) -> Option<usize> {
        self.parent[at]
    }

    /// The node children of `at`, transitions left out.
    pub fn node_children(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
        self.children[at]
            .iter()
            .copied()
            .filter(|c| matches!(self.kind(*c), Kind::Node | Kind::Asst))
    }

    /// How deep `at` is below the doc point (the doc point is 0).
    pub fn depth(&self, at: usize) -> i64 {
        let mut d = 0;
        let mut p = at;
        while let Some(up) = self.parent(p) {
            if matches!(self.kind(p), Kind::Node | Kind::Asst) {
                d += 1;
            }
            p = up;
        }
        d
    }

    /// The deepest level of nodes under `at`, counted from `at`.
    pub fn max_depth(&self, at: usize) -> i64 {
        self.node_children(at)
            .map(|c| 1 + self.max_depth(c))
            .max()
            .unwrap_or(0)
    }

    /// Whether `at` is the last sibling transition of its parent.
    pub fn last_transition(&self, at: usize) -> bool {
        if self.kind(at) != Kind::SibTrans {
            return false;
        }
        self.parent(at).is_some_and(|p| {
            self.children[p]
                .iter()
                .rev()
                .find(|c| self.kind(**c) == Kind::SibTrans)
                == Some(&at)
        })
    }

    fn descendants(&self, at: usize, out: &mut Vec<usize>) {
        for c in &self.children[at] {
            out.push(*c);
            self.descendants(*c, out);
        }
    }

    /// The points one step along `axis` from `at`, in document order.
    pub fn axis(&self, at: usize, axis: &dgm::AxisType, ch_max: Option<usize>) -> Vec<usize> {
        use dgm::AxisType as X;
        match axis {
            X::None => Vec::new(),
            X::SelfValue => vec![at],
            X::Ch => {
                let mut out = Vec::new();
                let mut nodes = 0;
                for c in &self.children[at] {
                    if matches!(self.kind(*c), Kind::Node | Kind::Asst) {
                        nodes += 1;
                    }
                    if ch_max.is_some_and(|m| nodes > m) {
                        break;
                    }
                    out.push(*c);
                }
                out
            }
            X::Des => {
                let mut out = Vec::new();
                self.descendants(at, &mut out);
                out
            }
            X::DesOrSelf => {
                let mut out = vec![at];
                self.descendants(at, &mut out);
                out
            }
            X::Par => self.parent(at).into_iter().collect(),
            X::Ancst | X::AncstOrSelf => {
                let mut out = Vec::new();
                if *axis == X::AncstOrSelf {
                    out.push(at);
                }
                let mut p = at;
                while let Some(up) = self.parent(p) {
                    out.push(up);
                    p = up;
                }
                out.reverse();
                out
            }
            X::FollowSib | X::PrecedSib => {
                let Some(p) = self.parent(at) else {
                    return Vec::new();
                };
                let list = &self.children[p];
                let Some(i) = list.iter().position(|c| *c == at) else {
                    return Vec::new();
                };
                if *axis == X::FollowSib {
                    list[i + 1..].to_vec()
                } else {
                    list[..i].to_vec()
                }
            }
            X::Follow | X::Preced => {
                let Some(i) = self.order.iter().position(|c| *c == at) else {
                    return Vec::new();
                };
                if *axis == X::Follow {
                    self.order[i + 1..].to_vec()
                } else {
                    self.order[..i].to_vec()
                }
            }
            X::Root => vec![self.doc],
            X::Unknown(_) => Vec::new(),
        }
    }

    /// Whether `at` is of the element type `t`.
    pub fn is(&self, at: usize, t: &dgm::ElementType) -> bool {
        use dgm::ElementType as E;
        let k = self.kind(at);
        match t {
            E::All => true,
            E::Doc => k == Kind::Doc,
            E::Node => matches!(k, Kind::Node | Kind::Asst),
            E::Norm | E::NonAsst => k == Kind::Node,
            E::NonNorm | E::Asst => k == Kind::Asst,
            E::ParTrans => k == Kind::ParTrans,
            E::SibTrans => k == Kind::SibTrans,
            E::Pres => k == Kind::Pres,
            E::Unknown(_) => false,
        }
    }

    /// The presentation point PowerPoint made for `at` under the layout node `name`, when
    /// the data model carries one.
    pub fn pres_point(&self, at: usize, name: &str) -> Option<usize> {
        let id = self.points[at].id.as_str();
        self.points.iter().position(|p| {
            p.kind == Kind::Pres
                && p.set.is_some_and(|s| {
                    s.pres_assoc_id.as_deref() == Some(id) && s.pres_name.as_deref() == Some(name)
                })
        })
    }
}
