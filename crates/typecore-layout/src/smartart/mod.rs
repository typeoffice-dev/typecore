//! SmartArt: the drawing of a diagram laid out from its definitions (`docs/design/model.md`,
//! SmartArt).
//!
//! The engine reads a diagram's data model (`dgm:dataModel`) and layout definition
//! (`dgm:layoutDef`), as ECMA-376 Part 1 §21.4 defines them and PowerPoint for macOS lays
//! them out (measured in PowerPoint 16.114, `testing/powerpoint-probes/smartart-algorithms`):
//!
//! - [`tree`] walks the definition over the data model into a tree of layout nodes;
//! - [`engine`] evaluates their constraints and rules and drives each node's algorithm,
//!   shrinking children that overflow with the shared search ([`search`]);
//! - the algorithms are `snake`, `lin`, `hierChild` and `hierRoot` ([`place`]), `cycle`,
//!   `composite`, `pyra`, `conn` (routed last), `sp` (keeps room, draws nothing) and `tx`
//!   (the text a node shows, sized by the caller's measurement).
//!
//! The quick style and the colors are applied where the drawing is written
//! (`typeslides-registry`). Lengths are EMU from the graphic frame's top left; a shape's
//! box is truncated to whole EMU, as PowerPoint writes it.

mod composite;
mod conn;
mod cycle;
mod engine;
mod lin;
mod model;
mod place;
mod pyra;
mod tree;
mod tx;

pub use conn::PathCmd;
pub use model::{Words, words};
pub use tx::{Align, Anchor, Paragraph, Text, TextFit, TextNeed};

use std::collections::{BTreeMap, HashMap, HashSet};

use typecore_model::schema::{a, dgm};

use crate::Frame;

/// The entries of a list moved on by one put before them that cost as much as touching one node.
const MOVED: usize = 64;

/// One shape of the drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    /// The data point the shape stands for: the presentation point PowerPoint made for it
    /// when the data model has one, otherwise the point itself.
    pub model_id: String,
    /// The layout node that drew it (`presName`).
    pub name: String,
    pub style_label: Option<String>,
    /// Its place among the shapes of its style label, and how many there are.
    pub style_index: usize,
    pub style_count: usize,
    /// The preset geometry (`ST_ShapeType`).
    pub preset: String,
    /// Adjust values by the preset's names, in 1/100000.
    pub adjust: Vec<(String, i64)>,
    pub frame: Frame,
    /// Degrees, clockwise.
    pub rotation: f64,
    pub flip_h: bool,
    pub flip_v: bool,
    /// False for a shape that only carries text: no fill and no line.
    pub geometry: bool,
    /// A one-dimensional connector, drawn as a line with these arrowheads at its start and
    /// its end.
    pub line: Option<(bool, bool)>,
    /// A custom geometry's path, in EMU from the box's top left; `preset` is then empty.
    pub path: Option<Vec<PathCmd>>,
    /// The fill and line the layout definition states for the shape, over its style
    /// label's.
    pub sp_pr: Option<Box<a::ShapeProperties>>,
    /// The rectangle the text is laid out in (`dsp:txXfrm`), before the insets.
    pub text_frame: Frame,
    /// How far the text turns past its shape, in degrees, clockwise (`dsp:txXfrm@rot`).
    pub text_turn: f64,
    pub text: Option<Text>,
}

/// What the layout of a diagram tells its caller besides the shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// The diagram's rules spent its work budget: they stopped stepping and the text sizes
    /// and boxes they were lowering stay where they were when the budget ran out.
    RuleWorkSpent,
}

/// A laid-out diagram: its shapes, and what its layout noted.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    pub shapes: Vec<Shape>,
    pub notes: Vec<Note>,
    /// What the layout spent of its work budget, in nodes touched.
    pub work: usize,
}

/// A box before it is truncated to whole EMU.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    pub x: f64,
    pub y: f64,
    pub cx: f64,
    pub cy: f64,
}

impl Rect {
    pub(crate) fn frame(self) -> Frame {
        let whole = |v: f64| v.trunc() as i64;
        Frame {
            x: whole(self.x),
            y: whole(self.y),
            cx: whole(self.cx),
            cy: whole(self.cy),
        }
    }
}

/// The shared scale search: the largest
/// scale in [0, 1] the last fitting probe of a bisection reaches. Scale 0 fits; the first
/// probe is 1/2 and each probe moves by half the step before it, up after a fit and down
/// after a failure. It probes ten times, and once more for every failure before the first
/// fit, at most eight more: 1/1024 of the range when 1/2 fits, 1/8192 when the first fit
/// is 1/16. The caller tries the whole size (1) before searching. Measured in PowerPoint
/// 16.114: with nine or eleven probes, or none added for a failure, flows, snakes, connectors
/// and text nodes of the probe readings lay out away from PowerPoint's; the bound of eight
/// added probes is not reached by any reading.
pub fn search(mut fits: impl FnMut(f64) -> bool) -> f64 {
    let mut p = 0.0;
    let mut last = 0.0;
    let mut fitted = true;
    let mut step = 0.5;
    let mut probes = 10;
    let mut extra = 0;
    let mut found = false;
    let mut i = 0;
    while i < probes {
        p = if fitted { p + step } else { p - step };
        step /= 2.0;
        fitted = fits(p);
        if fitted {
            last = p;
            found = true;
        } else if !found && extra < 8 {
            extra += 1;
            probes += 1;
        }
        i += 1;
    }
    last
}

/// The search a height rule makes between the height a node holds (`1`) and the height the
/// rule names (`0`): a bisection of five probes from the middle, the last fitting probe
/// kept. A rule `h` of 1.5 times leaves the least growth of 1/32 of the way to it
/// (measurement, built-in `process1`: 937022 grows to 980944, 3/64 of the node's height
/// and 3/32 of the way to 1.5 times it).
pub fn search_height(mut fits: impl FnMut(f64) -> bool) -> f64 {
    let mut p = 0.0;
    let mut last = 0.0;
    let mut fitted = true;
    let mut step = 0.5;
    for _ in 0..5 {
        p = if fitted { p + step } else { p - step };
        step /= 2.0;
        fitted = fits(p);
        if fitted {
            last = p;
        }
    }
    last
}

/// Lays out the diagram of `data` by the layout definition `layout` in a frame `width` by
/// `height` EMU. `fits` measures a node's paragraphs in a text rectangle: whether they fit
/// and the height their lines take; each group of nodes sharing a text size takes the
/// largest whole point at which every node's fit, and a node its rule lets grow is as tall
/// as its text. `None` when the data model has no document point or the definition no root.
/// A diagram whose rules spend the work they are given reports it in [`Layout::notes`].
pub fn lay_out(
    data: &dgm::DataModelRoot,
    layout: &dgm::DiagramDefinition,
    width: f64,
    height: f64,
    fits: &mut dyn FnMut(&TextFit<'_>) -> TextNeed,
) -> Option<Layout> {
    let model = model::Model::new(data)?;
    let tree = tree::build(&model, layout)?;
    if width <= 0.0 || height <= 0.0 {
        return Some(Layout::default());
    }
    let mut e = engine::Engine::new(&tree, &model, fits);
    e.lay_out(0, width, height);
    if e.given_up() {
        return None;
    }
    let mut routed = vec![conn::Routed::default(); tree.nodes.len()];
    conn::route(&mut e, &mut routed);
    let mut order: Vec<usize> = Vec::new();
    preorder(&tree, 0, &mut order);
    let merged = merges(&tree, &e);
    if e.given_up() {
        return None;
    }
    let carried: HashSet<usize> = merged.values().copied().collect();
    // The first text node with a shape of its own of each point.
    let mut shaped_text: HashMap<usize, usize> = HashMap::new();
    for (m, node) in tree.nodes.iter().enumerate() {
        if node.kind() == Some(dgm::AlgorithmType::Tx)
            && node.shape.as_ref().is_some_and(|d| d.preset.is_some())
        {
            shaped_text.entry(node.point).or_insert(m);
        }
    }
    let mut texts = tx::texts(&e, &merged.values().copied().collect());
    if e.given_up() {
        return None;
    }
    let mut shapes: Vec<(i64, usize, Option<Shape>, bool)> = Vec::new();
    for (rank, n) in order.into_iter().enumerate() {
        let node = &tree.nodes[n];
        let s = &e.st[n];
        // A node that draws nothing still holds its place in the order `zOrderOff` moves
        // shapes by (built-in `bullettimeline`: the two shapes of the divider, each moved back
        // one place, stay in order because the divider's own node stands before them).
        let z_off = node.shape.as_ref().map_or(0, |d| d.z_order_off);
        if s.w <= 0.0 && s.h <= 0.0 {
            shapes.push((z_off, rank, None, true));
            continue;
        }
        // The words of a text node merged into another's shape keep their own place and
        // `zOrderOff` in the order shapes are moved by (built-in `cycle4`, `bprocess3`).
        if carried.contains(&n) {
            shapes.push((z_off, rank, None, true));
            continue;
        }
        let def = node.shape.clone().unwrap_or_default();
        let carrier = merged.get(&n).copied();
        let text = match carrier {
            Some(t) => texts.remove(&t),
            None => texts.remove(&n),
        };
        let has_words = text
            .as_ref()
            .is_some_and(|t| t.paragraphs.iter().any(|p| !p.text.is_empty()));
        let r = &routed[n];
        let line = r.line.then_some((r.head, r.tail));
        let (preset_name, geometry) = match (&def.preset, &r.path) {
            _ if r.preset.is_some() => (r.preset.clone().unwrap_or_default(), true),
            (_, Some(_)) => (String::new(), true),
            // A connector shape drawn in two dimensions is an arrow (measurement
            // `conn-lin-2D`); with its geometry hidden it draws only its words (`process1`:
            // the arrows' empty `connectorText` is not drawn).
            (None, None) if def.conn && !def.hide_geom => ("rightArrow".to_string(), true),
            (Some(p), None) if !def.hide_geom => (p.clone(), true),
            // A text node that hides its geometry draws its text frame while it shows a
            // point, words or not (`numberedtitlecardlist`: the number box of a transition).
            (Some(p), None)
                if has_words
                    || node.kind() == Some(dgm::AlgorithmType::Tx) && !node.shown.is_empty() =>
            {
                (p.clone(), false)
            }
            (None, None) if has_words => ("rect".to_string(), false),
            _ => {
                shapes.push((z_off, rank, None, node.children.is_empty()));
                continue;
            }
        };
        let (x, y) = e.origin(n);
        // A shape the definition turns a quarter turn keeps the box its constraints give as
        // what it covers: its own box is that one turned about the centre (`target1`: the
        // callout line `rot="90"`).
        // An arrow a flow turns a quarter is written the same way (`process2`: the arrows
        // between rows).
        let turned = node.kind() == Some(dgm::AlgorithmType::Conn)
            && line.is_none()
            && (s.rot.rem_euclid(180.0) - 90.0).abs() < 1e-9;
        let rect = if (def.rot.rem_euclid(180.0) - 90.0).abs() < 1e-9 || turned {
            Rect {
                x: x + (s.w - s.h) / 2.0,
                y: y + (s.h - s.w) / 2.0,
                cx: s.h,
                cy: s.w,
            }
        } else {
            Rect {
                x,
                y,
                cx: s.w,
                cy: s.h,
            }
        };
        let frame = rect.frame();
        let guides = tx::adjusts(&e, n, &preset_name);
        let point = node.point;
        let model_id = model
            .pres_point(point, &node.name)
            .map(|p| model.points[p].id.clone())
            .unwrap_or_else(|| model.points[point].id.clone());
        // A text node that draws no geometry lays its text out in its own box on the shape
        // it is merged into.
        // A connector that shows a point another text node shows too keeps its text where
        // that node's text stands (built-in `numbereddotshorizontal`: the line between two
        // numbered circles carries the circle's empty text rectangle).
        let sharer = (node.kind() == Some(dgm::AlgorithmType::Conn) && carrier.is_none())
            .then(|| shaped_text.get(&node.point).copied())
            .flatten();
        let text_frame = match carrier {
            _ if sharer.is_some() => {
                let t = sharer.unwrap_or(n);
                let preset = tree.nodes[t]
                    .shape
                    .as_ref()
                    .and_then(|d| d.preset.clone())
                    .unwrap_or_default();
                let (tx_, ty_) = e.origin(t);
                let own = Rect {
                    x: tx_,
                    y: ty_,
                    cx: e.st[t].w,
                    cy: e.st[t].h,
                }
                .frame();
                tx::text_frame(&preset, own, &tx::adjusts(&e, t, &preset))
            }
            // Text that turns with a shape (`grav`, `none`) lays out in the text rectangle of
            // the shape it is merged into, in the shape's own frame (built-in
            // `opposingideas`: the label of a quarter-turned arrow).
            Some(t) if !tx::upright_text(&e, t) && def.rot.rem_euclid(180.0) != 0.0 => {
                turned_frame(
                    tx::text_frame(&preset_name, frame, &guides),
                    frame,
                    s.rot + s.turn + def.rot,
                )
            }
            // A connector's words sit in its shape's text rectangle (`process2`: the arrow's).
            Some(t) if node.kind() != Some(dgm::AlgorithmType::Conn) || preset_name.is_empty() => {
                let (tx_, ty_) = e.origin(t);
                let own = Rect {
                    x: tx_,
                    y: ty_,
                    cx: e.st[t].w,
                    cy: e.st[t].h,
                }
                .frame();
                match &tree.nodes[t].shape.as_ref().and_then(|d| d.preset.clone()) {
                    Some(p) if !tx::under_pyra(&e, t) => {
                        tx::text_frame(p, own, &tx::adjusts(&e, t, p))
                    }
                    _ => own,
                }
            }
            // Text stays upright only with `autoTxRot="upr"`, the default; `grav` and
            // `none` turn it with the shape (built-in `pieprocess`: a heading turned a
            // quarter turn back writes its text rectangle along the shape).
            _ if tx::upright_text(&e, carrier.unwrap_or(n)) => {
                upright(&preset_name, rect, frame, &guides, s.rot + s.turn + def.rot)
            }
            _ => tx::text_frame(&preset_name, frame, &guides),
        };
        let rotation = s.rot + s.turn + def.rot;
        let words = carrier.or(sharer).unwrap_or(n);
        let shape = Shape {
            model_id,
            name: node.name.clone(),
            style_label: node
                .style_lbl
                .clone()
                .or_else(|| Some(default_label(&e, n))),
            style_index: 0,
            style_count: 0,
            adjust: guides
                .iter()
                .map(|(name, v)| (name.clone(), *v as i64))
                .collect(),
            preset: preset_name,
            frame,
            rotation,
            flip_h: false,
            flip_v: false,
            geometry,
            line,
            path: r.path.clone(),
            sp_pr: def.sp_pr.clone().map(Box::new),
            text_frame,
            text_turn: tx::text_turn(&e, words, rotation),
            text: if line.is_some() && carrier.is_none() {
                None
            } else if text.is_none() && node.kind() == Some(dgm::AlgorithmType::Conn) {
                Some(tx::empty_text())
            } else {
                text
            },
        };
        shapes.push((def.z_order_off, rank, Some(shape), true));
    }
    // A layout node's `zOrderOff` moves its shape: a backward move places the shape that many
    // places before the end of the shapes made so far, counting the leaf nodes that draw nothing
    // and the words merged into a shape but not the nodes that only hold children (built-in
    // `cycle4`: four boxes moved back two and four places end as 3, 4, 2, 1; `vlist6`, `plist2`).
    // A forward move counts every node of the tree from the shape's place in document order
    // (built-in `snapshotpicturelist`, `vlist5`, `hlist7`).
    let mut order: Vec<(i64, Option<Shape>, bool)> =
        shapes.into_iter().map(|(z, _, s, c)| (z, s, c)).collect();
    let mut ids: Vec<usize> = Vec::new();
    for (i, (z, _, counted)) in order.iter().enumerate() {
        if !counted {
            continue;
        }
        let to = (ids.len() as i64)
            .saturating_add((*z).min(0))
            .clamp(0, ids.len() as i64) as usize;
        e.weigh((ids.len() - to) / MOVED);
        if e.given_up() {
            return None;
        }
        ids.insert(to, i);
    }
    // Forward moves count every node of the tree: the nodes that hold no shape stay where
    // document order puts them while the shapes keep the order the backward moves gave.
    let mut all: Vec<usize> = (0..order.len()).collect();
    let mut sequence = ids.iter();
    for slot in all.iter_mut().filter(|i| order[**i].2) {
        if let Some(i) = sequence.next() {
            *slot = *i;
        }
    }
    for (i, (z, _, counted)) in order.iter().enumerate() {
        if !counted || *z <= 0 {
            continue;
        }
        e.scan(all.len());
        if e.given_up() {
            return None;
        }
        let Some(at) = all.iter().position(|k| *k == i) else {
            continue;
        };
        all.remove(at);
        let to = (at as i64).saturating_add(*z).clamp(0, all.len() as i64) as usize;
        all.insert(to, i);
    }
    let ids = all;
    let mut slots: Vec<Option<Shape>> = order.drain(..).map(|(_, s, _)| s).collect();
    let mut shapes: Vec<Shape> = ids.into_iter().filter_map(|i| slots[i].take()).collect();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for s in &mut shapes {
        if let Some(l) = &s.style_label {
            let c = counts.entry(l.clone()).or_default();
            s.style_index = *c;
            *c += 1;
        }
    }
    for s in &mut shapes {
        if let Some(l) = &s.style_label {
            s.style_count = counts[l];
        }
    }
    let notes = if e.cut() {
        vec![Note::RuleWorkSpent]
    } else {
        Vec::new()
    };
    Some(Layout {
        shapes,
        notes,
        work: e.work(),
    })
}

/// `text`, a shape's text rectangle in the shape's own frame `frame`, with its centre carried
/// round the shape's centre by the shape's turn of `degrees`: the dimensions stay those of the
/// unturned rectangle and the centre is where the turned rectangle's is (built-in
/// `opposingideas`: a quarter-turned arrow's text rectangle sits off its centre along the
/// arrow).
fn turned_frame(text: Frame, frame: Frame, degrees: f64) -> Frame {
    let centre = |f: Frame| {
        (
            f.x as f64 + f.cx as f64 / 2.0,
            f.y as f64 + f.cy as f64 / 2.0,
        )
    };
    let (fc, tc) = (centre(frame), centre(text));
    let (dx, dy) = (tc.0 - fc.0, tc.1 - fc.1);
    let r = degrees.to_radians();
    let (sin, cos) = (libm::sin(r), libm::cos(r));
    let (nx, ny) = (fc.0 + dx * cos - dy * sin, fc.1 + dx * sin + dy * cos);
    Frame {
        x: (nx - text.cx as f64 / 2.0).floor() as i64,
        y: (ny - text.cy as f64 / 2.0).floor() as i64,
        cx: text.cx,
        cy: text.cy,
    }
}

/// The style label a layout node that names none draws with: by the point it stands on, a
/// node at depth `d` takes `node{d}`, an assistant `asst{d}`, a parent transition
/// `parChTrans1D{d}` or `parChTrans2D{d}` and a sibling transition `sibTrans1D1` or
/// `sibTrans2D1` by its connector's dimension (measurement, built-in layouts: unlabelled
/// shapes of first-level points take `node1`'s colours, those of second- and third-level
/// points and the parent connectors are written black as a label the colour definition
/// lacks, and unlabelled arrows take `sibTrans2D1`'s; ECMA-376 Part 1 §21.4.4 lists the
/// labels).
fn default_label(e: &engine::Engine<'_, '_, '_, '_>, n: usize) -> String {
    use model::Kind;
    use typecore_model::schema::dgm::ParameterId as P;
    let point = e.tree.nodes[n].point;
    let dim = || {
        let one = place::param(e, n, P::Dim, "2D") == "1D";
        if one { "1D" } else { "2D" }
    };
    match e.model.kind(point) {
        Kind::Node => format!("node{}", e.model.depth(point).clamp(1, 4)),
        Kind::Asst => format!("asst{}", e.model.depth(point).clamp(1, 4)),
        Kind::ParTrans => {
            let child = e.model.depth(point) + 1;
            format!("parChTrans{}{}", dim(), child.clamp(1, 4))
        }
        Kind::SibTrans => format!("sibTrans{}1", dim()),
        Kind::Doc | Kind::Pres => "node1".to_string(),
    }
}

/// The text rectangle of a shape at `rect` (written `frame`), as PowerPoint writes it.
/// Turned a whole number of quarter turns, it is the rectangle in the shape's own box
/// turned with the shape about the box's centre (built-in `chevron2`, `hlist6`: a chevron
/// turned a quarter turn writes its text rectangle across, centred where the turned
/// rectangle stands).
fn upright(
    preset_name: &str,
    rect: Rect,
    frame: Frame,
    guides: &BTreeMap<String, f64>,
    degrees: f64,
) -> Frame {
    let turns = (degrees / 90.0).round();
    if (degrees - turns * 90.0).abs() > 1e-9 || turns.rem_euclid(4.0) == 0.0 {
        return tx::text_frame(preset_name, frame, guides);
    }
    let text = tx::text_rect(preset_name, rect, guides);
    let (cx, cy) = (rect.x + rect.cx / 2.0, rect.y + rect.cy / 2.0);
    let (tx, ty) = (text.x + text.cx / 2.0 - cx, text.y + text.cy / 2.0 - cy);
    // Clockwise in slide space, y down.
    let (rx, ry, swap) = match turns.rem_euclid(4.0) as i64 {
        1 => (-ty, tx, true),
        2 => (-tx, -ty, false),
        _ => (ty, -tx, true),
    };
    let (w, h) = if swap {
        (text.cy, text.cx)
    } else {
        (text.cx, text.cy)
    };
    Rect {
        x: cx + rx - w / 2.0,
        y: cy + ry - h / 2.0,
        cx: w,
        cy: h,
    }
    .frame()
}

/// The text nodes whose text a geometry node carries, by the geometry node: a text node
/// that draws no geometry (`hideGeom`, or no shape type) merges into the sibling it moves
/// with, or into one that draws a shape, shows the same points and has no text of its own (measurement
/// `testing/powerpoint-probes/smartart-algorithms`, `pyra-acct`).
fn merges(tree: &tree::Tree, e: &engine::Engine<'_, '_, '_, '_>) -> BTreeMap<usize, usize> {
    use typecore_model::schema::dgm::AlgorithmType as A;
    let mut out = BTreeMap::new();
    for (t, node) in tree.nodes.iter().enumerate() {
        if node.kind() != Some(A::Tx) || node.shown.is_empty() {
            continue;
        }
        let draws = node
            .shape
            .as_ref()
            .is_some_and(|s| s.preset.is_some() && !s.hide_geom);
        if draws {
            continue;
        }
        let Some(parent) = node.parent else { continue };
        // The node it moves with (`moveWith`, `numberedtitlelist`: the text of a point and its
        // children on the rectangle showing the point), else the one showing the same points.
        // Searched among the parent's descendants in document order (built-in
        // `blockdescendinglist`: a turned text node carries its words onto the picture
        // block its sibling holds).
        let mut under = Vec::new();
        preorder(tree, parent, &mut under);
        let compared = node.move_with.as_deref().map_or(1, engine::name_cost);
        e.charge(under.len().saturating_mul(compared));
        if e.given_up() {
            break;
        }
        // Showing the same points is told from many of them only where as many are shown.
        let same_points = |n: &tree::LNode| {
            n.shown.len() == node.shown.len() && {
                e.charge(n.shown.len());
                let points = |n: &tree::LNode| n.shown.iter().map(|(p, _)| *p).collect::<Vec<_>>();
                !e.given_up() && points(n) == points(node)
            }
        };
        let target = under.into_iter().find(|g| {
            // The node holding the text is the connector's own child: the connector's shape
            // carries its text (built-in `bprocess3`: `connectorText` under a bent line).
            if *g == parent && !tree.nodes[parent].shape.as_ref().is_some_and(|s| s.conn) {
                return false;
            }
            let n = &tree.nodes[*g];
            let shows = match &node.move_with {
                Some(name) => n.point == node.point && n.name == *name,
                None => n.kind() != Some(A::Tx) && same_points(n),
            };
            *g != t
                && shows
                && n.shape
                    .as_ref()
                    .is_some_and(|s| (s.preset.is_some() || s.conn) && !s.hide_geom)
                && !out.contains_key(g)
                && (e.st[*g].w > 0.0 || e.st[*g].h > 0.0)
        });
        if let Some(g) = target {
            out.insert(g, t);
        }
    }
    out
}

fn preorder(tree: &tree::Tree, n: usize, out: &mut Vec<usize>) {
    out.push(n);
    for c in &tree.nodes[n].children {
        preorder(tree, *c, out);
    }
}

#[cfg(test)]
mod bounds_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_keeps_its_last_fitting_probe() {
        // `list-tall-3`: the largest scale that fits is 6/7; PowerPoint keeps 7016/8192,
        // the tenth probe after 1/2 fitted.
        let limit = 6_000_000.0 / 7_000_000.0;
        assert_eq!(search(|m| m <= limit) * 8192.0, 7016.0);
        // `lin-7`: 1/2, 1/4 and 1/8 fail, three probes more: 963/8192.
        let limit = 963.5 / 8192.0;
        assert_eq!(search(|m| m <= limit) * 8192.0, 963.0);
        // Everything fits: ten probes up to 1023/1024.
        assert_eq!(search(|_| true), 1023.0 / 1024.0);
        assert_eq!(search(|_| false), 0.0);
    }
}
