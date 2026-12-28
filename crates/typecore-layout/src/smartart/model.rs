//! The data model as the layout definition walks it: the points of `dgm:dataModel`, the
//! hierarchy its `parOf` connections make, and the axes of ECMA-376 Part 1 §21.4.7
//! (`ST_AxisType`) and element types (`ST_ElementType`) over it.
//!
//! A point's children are the connections from it in `srcOrd` order, each contributing
//! its parent transition, its destination and its sibling transition, so that
//! `followSib` from a node with `ptType="sibTrans"` reaches the transition after it and
//! `precedSib` with `ptType="parTrans"` the one before it.

use std::collections::{HashMap, VecDeque};

use typecore_model::schema::{a, dgm};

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

/// What a paragraph drawn takes beside its text, in bytes, however short it is.
const PARAGRAPH_BYTES: usize = 1024;

/// One point of the data model.
#[derive(Debug, Clone)]
pub struct Point<'a> {
    pub id: String,
    pub kind: Kind,
    pub text: Vec<Words>,
    /// What a node showing it takes: the bytes of its text, and [`PARAGRAPH_BYTES`] for each
    /// of its paragraphs.
    pub text_bytes: usize,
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
    /// Each point's place in `order`; `None` for a point the doc point does not reach.
    rank: Vec<Option<usize>>,
    /// Each point's place among its parent's children.
    place: Vec<usize>,
    /// How deep each point is below the doc point.
    depth: Vec<i64>,
    /// How many node levels lie under each point.
    below: Vec<i64>,
    /// The last sibling transition among each point's children.
    last_transition: Vec<Option<usize>>,
    /// The first node among each point's children.
    first_node: Vec<Option<usize>>,
    /// The nearest node before each point among its parent's children, and the nearest after
    /// it.
    beside: Vec<(Option<usize>, Option<usize>)>,
    /// The presentation point of each point and layout node name.
    presented: HashMap<(&'a str, &'a str), usize>,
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
            .map(|p| {
                let text = words(p.t.as_deref());
                Point {
                    id: p.model_id.clone().unwrap_or_default(),
                    kind: kind_of(p.type_.as_ref()),
                    text_bytes: text.iter().map(|w| PARAGRAPH_BYTES + w.text.len()).sum(),
                    text,
                    set: p.pr_set.as_deref(),
                }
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
        // The hierarchy is a tree hung from the doc point, built breadth first: a point takes
        // the first connection that reaches it, so a second parent or a connection back up
        // the tree is refused and every walk over it ends.
        let mut children = vec![Vec::new(); points.len()];
        let mut parent = vec![None; points.len()];
        let mut placed = vec![false; points.len()];
        placed[doc] = true;
        let mut queue = VecDeque::from([doc]);
        while let Some(src) = queue.pop_front() {
            links[src].sort_by_key(|(ord, _, _)| *ord);
            for (_, dest, c) in links[src].iter() {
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
                    if std::mem::replace(&mut placed[at], true) {
                        continue;
                    }
                    children[src].push(at);
                    parent[at] = Some(src);
                    queue.push_back(at);
                }
            }
        }
        let mut order = Vec::new();
        let mut stack = vec![doc];
        while let Some(at) = stack.pop() {
            order.push(at);
            for c in children[at].iter().rev() {
                stack.push(*c);
            }
        }
        let mut rank = vec![None; points.len()];
        for (i, at) in order.iter().enumerate() {
            rank[*at] = Some(i);
        }
        let node = |at: usize| matches!(points[at].kind, Kind::Node | Kind::Asst);
        let mut place = vec![0; points.len()];
        let mut depth = vec![0; points.len()];
        let mut last_transition = vec![None; points.len()];
        let mut first_node = vec![None; points.len()];
        let mut beside = vec![(None, None); points.len()];
        for at in &order {
            let mut before = None;
            for (i, c) in children[*at].iter().enumerate() {
                place[*c] = i;
                depth[*c] = depth[*at] + i64::from(node(*c));
                if points[*c].kind == Kind::SibTrans {
                    last_transition[*at] = Some(*c);
                }
                beside[*c].0 = before;
                if node(*c) {
                    before = Some(*c);
                    first_node[*at].get_or_insert(*c);
                }
            }
            let mut after = None;
            for c in children[*at].iter().rev() {
                beside[*c].1 = after;
                if node(*c) {
                    after = Some(*c);
                }
            }
        }
        let mut below = vec![0; points.len()];
        for at in order.iter().rev() {
            if let Some(up) = parent[*at]
                && node(*at)
            {
                below[up] = below[up].max(below[*at] + 1);
            }
        }
        let mut presented = HashMap::new();
        for (i, p) in points.iter().enumerate() {
            if p.kind == Kind::Pres
                && let Some(set) = p.set
                && let (Some(of), Some(name)) =
                    (set.pres_assoc_id.as_deref(), set.pres_name.as_deref())
            {
                presented.entry((of, name)).or_insert(i);
            }
        }
        Some(Model {
            points,
            doc,
            children,
            parent,
            order,
            rank,
            place,
            depth,
            below,
            last_transition,
            first_node,
            beside,
            presented,
        })
    }

    pub fn kind(&self, at: usize) -> Kind {
        self.points[at].kind
    }

    pub fn parent(&self, at: usize) -> Option<usize> {
        self.parent[at]
    }

    /// The points the transition `at` joins: a parent transition its parent and the point after
    /// it, a sibling transition the node before it and the node after that one, the first of all
    /// after the last.
    pub fn joined(&self, at: usize) -> Option<(usize, usize)> {
        let parent = self.parent(at)?;
        match self.kind(at) {
            Kind::ParTrans => {
                let after = self.children[parent].get(self.place[at] + 1)?;
                Some((parent, *after))
            }
            Kind::SibTrans => {
                let (before, after) = self.beside[at];
                Some((before?, after.or(self.first_node[parent])?))
            }
            _ => None,
        }
    }

    /// How deep `at` is below the doc point (the doc point is 0).
    pub fn depth(&self, at: usize) -> i64 {
        self.depth[at]
    }

    /// The deepest level of nodes under `at`, counted from `at`.
    pub fn max_depth(&self, at: usize) -> i64 {
        self.below[at]
    }

    /// Whether `at` is the last sibling transition of its parent.
    pub fn last_transition(&self, at: usize) -> bool {
        self.parent(at)
            .is_some_and(|p| self.last_transition[p] == Some(at))
    }

    /// The points under `at` in document order.
    fn descendants(&self, at: usize, out: &mut Vec<usize>) {
        let mut stack: Vec<usize> = self.children[at].iter().rev().copied().collect();
        while let Some(p) = stack.pop() {
            out.push(p);
            stack.extend(self.children[p].iter().rev());
        }
    }

    /// The points one step along `axis` from `at`, in document order.
    pub fn axis(&self, at: usize, axis: &dgm::AxisType) -> Vec<usize> {
        use dgm::AxisType as X;
        match axis {
            X::None => Vec::new(),
            X::SelfValue => vec![at],
            X::Ch => self.children[at].clone(),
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
                let i = self.place[at];
                if *axis == X::FollowSib {
                    list[i + 1..].to_vec()
                } else {
                    list[..i].to_vec()
                }
            }
            X::Follow | X::Preced => {
                let Some(i) = self.rank[at] else {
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
        self.presented
            .get(&(self.points[at].id.as_str(), name))
            .copied()
    }
}
