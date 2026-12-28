//! The algorithms that place a node's children once at their current sizes: `snake`,
//! `lin`, `hierChild` and `hierRoot`. The driver ([`super::engine`]) calls them while it
//! searches for the scale the children fit at; `cycle`, `composite` and `pyra` run their
//! own searches in their modules, and `tx`, `sp` and `conn` place no children.

use typecore_model::schema::{
    dgm::AlgorithmType as A, dgm::ConstraintType as C, dgm::ParameterId as P,
};

use super::engine::{EPS, Engine, NAME_BYTES};
use super::model::Kind;

/// The pairs of boxes compared that cost as much as touching one node.
const PAIRS: usize = 8;

/// A parameter of `n`'s algorithm, or `default` (the value PowerPoint takes for a parameter
/// the definition leaves out).
pub(crate) fn param<'e>(
    e: &'e Engine<'_, '_, '_, '_>,
    n: usize,
    id: P,
    default: &'e str,
) -> &'e str {
    let written = e.tree.nodes[n].alg.as_ref().and_then(|a| a.param(id));
    e.weigh(written.map_or(0, |v| v.len() / NAME_BYTES));
    written.unwrap_or(default)
}

pub(crate) fn number(e: &Engine<'_, '_, '_, '_>, n: usize, id: P, default: f64) -> f64 {
    let alg = e.tree.nodes[n].alg.as_ref();
    let written = alg.and_then(|a| a.param(id.clone()));
    e.weigh(written.map_or(0, |v| v.len() / NAME_BYTES));
    alg.and_then(|a| a.number(id)).unwrap_or(default)
}

/// Places the children of `n` in its box `w` by `h`; false when the algorithm cannot.
pub(crate) fn place(e: &mut Engine<'_, '_, '_, '_>, n: usize, w: f64, h: f64) -> bool {
    match e.kind(n) {
        Some(A::Snake) => snake(e, n, w, h),
        Some(A::Lin) => super::lin::place(e, n),
        Some(A::HierChild) => hier_child(e, n),
        Some(A::HierRoot) => hier_root(e, n),
        Some(A::Cycle) => super::cycle::place_current(e, n, w, h),
        Some(A::Composite) => super::composite::place(e, n, w, h),
        Some(A::Pyra) => super::pyra::place(e, n, w, h),
        _ => true,
    }
}

/// The axes the shared search scales for `n`: both, except a `lin` whose `fallback` is
/// `1D`, which scales its flow axis only.
pub(crate) fn scalable(e: &Engine<'_, '_, '_, '_>, n: usize) -> (bool, bool) {
    if e.kind(n) != Some(A::Lin) {
        return (true, true);
    }
    let two = param(e, n, P::Fallback, "1D") == "2D";
    if super::lin::horizontal(e, n) {
        (true, two)
    } else {
        (two, true)
    }
}

/// Whether child `c` is a space node (`alg type="sp"`), which keeps room in a line but
/// is no node of it.
fn is_space(e: &Engine<'_, '_, '_, '_>, c: usize) -> bool {
    e.kind(c) == Some(A::Sp)
}

/// `snake`: lines of nodes along `flowDir`, broken by `bkpt`,
/// stacked across with `sp` between them, aligned by `off`, run back on odd lines by
/// `contDir`, and mirrored by `grDir`.
fn snake(e: &mut Engine<'_, '_, '_, '_>, n: usize, w: f64, h: f64) -> bool {
    let row = param(e, n, P::FlowDir, "row") != "col";
    let rev = param(e, n, P::ContDir, "sameDir") != "sameDir";
    let gr = param(e, n, P::GrDir, "tL").to_string();
    let bkpt = param(e, n, P::Bkpt, "endCnv").to_string();
    let fixed_count = number(e, n, P::BkPtFixedVal, 2.0).max(1.0) as usize;
    let off = param(e, n, P::Off, "off") == "off";
    let align = if row {
        match param(e, n, P::NodeVertAlign, "mid") {
            "t" => 0,
            "b" => 2,
            _ => 1,
        }
    } else {
        match param(e, n, P::NodeHorzAlign, "ctr") {
            "l" => 0,
            "r" => 2,
            _ => 1,
        }
    };
    let sp = e.space(n, C::Sp);
    let beg = e.space(n, C::BegPad);
    let end = e.space(n, C::EndPad);
    let align_off = e.values(n).get(&C::AlignOff).copied().unwrap_or(0.0);
    let (flow_room, _cross_room) = if row { (w, h) } else { (h, w) };
    let children: Vec<usize> = e.tree.nodes[n]
        .children
        .iter()
        .copied()
        .filter(|c| e.kind(*c) != Some(A::Conn))
        .collect();
    let len = |e: &Engine<'_, '_, '_, '_>, c: usize| {
        if row { e.st[c].w } else { e.st[c].h }
    };
    let across = |e: &Engine<'_, '_, '_, '_>, c: usize| {
        if row { e.st[c].h } else { e.st[c].w }
    };
    let nodes = children.iter().filter(|c| !is_space(e, **c)).count();
    let per_line = match bkpt.as_str() {
        "bal" => (nodes as f64).sqrt().ceil().max(1.0) as usize,
        "fixed" => fixed_count,
        _ => usize::MAX,
    };
    // The staircase step `off="off"` moves each line on by.
    let first_step = {
        let mut it = children.iter();
        let a = it.next().map(|c| len(e, *c)).unwrap_or(0.0);
        let b = children
            .get(1)
            .filter(|c| is_space(e, **c))
            .map(|c| len(e, *c))
            .unwrap_or(0.0);
        a + b
    };
    let stair = |line: usize| {
        if off && align_off > 0.0 {
            line as f64 * align_off * first_step
        } else {
            0.0
        }
    };
    // Lines: each a list of (child, flow position).
    let mut lines: Vec<Vec<(usize, f64)>> = Vec::new();
    let mut line: Vec<(usize, f64)> = Vec::new();
    let mut pos = beg + stair(0);
    let mut pending: Option<usize> = None;
    let mut count = 0;
    let mut dropped = Vec::new();
    for &c in &children {
        if is_space(e, c) {
            if let Some(p) = pending.replace(c) {
                dropped.push(p);
            }
            continue;
        }
        // Nodes with no space node between them keep `sp` apart along the line as across
        // it (measurement `choose-5`).
        let gap = pending.map(|p| len(e, p)).unwrap_or(sp);
        let room = flow_room - end;
        // `bal` and `fixed` break by count alone: a line too long for the room fails the
        // probe and the search shrinks the nodes (measurement `snake-bal`).
        let by_count = per_line != usize::MAX;
        if by_count && !line.is_empty() && count < per_line && pos + gap + len(e, c) > room + EPS {
            return false;
        }
        let fits = line.is_empty()
            || (count < per_line && (by_count || pos + gap + len(e, c) <= room + EPS));
        if !fits {
            if let Some(p) = pending.take() {
                dropped.push(p);
            }
            lines.push(std::mem::take(&mut line));
            pos = beg + stair(lines.len());
            count = 0;
        } else if !line.is_empty() {
            match pending.take() {
                Some(p) => {
                    line.push((p, pos));
                    pos += len(e, p);
                }
                None => pos += sp,
            }
        } else if let Some(p) = pending.take() {
            dropped.push(p);
        }
        if line.is_empty() && pos + len(e, c) > flow_room - end + EPS {
            return false;
        }
        line.push((c, pos));
        pos += len(e, c);
        count += 1;
    }
    if let Some(p) = pending.take() {
        dropped.push(p);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    for d in dropped {
        e.st[d].w = 0.0;
        e.st[d].h = 0.0;
    }
    // Cross sizes and positions.
    let mut cross_at = 0.0;
    let mut placed: Vec<(usize, f64, f64)> = Vec::new();
    let line_lengths: Vec<f64> = lines
        .iter()
        .map(|l| {
            let s = l.first().map(|x| x.1).unwrap_or(0.0);
            let last = l.last().map(|x| x.1 + len(e, x.0)).unwrap_or(0.0);
            last - s
        })
        .collect();
    let widest = line_lengths.iter().copied().fold(0.0, f64::max);
    for (i, l) in lines.iter().enumerate() {
        let size = l
            .iter()
            .filter(|(c, _)| !is_space(e, *c))
            .map(|(c, _)| across(e, *c))
            .fold(0.0, f64::max);
        if i > 0 {
            cross_at += sp;
        }
        let start = l.first().map(|x| x.1).unwrap_or(0.0);
        let shift = if off {
            0.0
        } else {
            (widest - line_lengths[i]) / 2.0
        };
        for (c, p) in l {
            let mut f = p - start + shift + if off { start } else { beg };
            if rev && i % 2 == 1 {
                // A line run back is mirrored in the extent of the lines (measurement
                // `snake-bL-rev`).
                let total = if off {
                    beg + widest
                } else {
                    widest + 2.0 * beg
                };
                f = total - f - len(e, *c) + if off { beg } else { 0.0 };
            }
            let a = match align {
                0 => 0.0,
                2 => size - across(e, *c),
                _ => (size - across(e, *c)) / 2.0,
            };
            placed.push((*c, f, cross_at + a));
        }
        cross_at += size;
    }
    let total_flow = placed
        .iter()
        .map(|(c, f, _)| f + len(e, *c))
        .fold(0.0, f64::max);
    for (c, f, a) in placed {
        let (cw, ch) = (e.st[c].w, e.st[c].h);
        let (mut x, mut y) = if row { (f, a) } else { (a, f) };
        let flip_flow = matches!(gr.as_str(), "tR" | "bR");
        let flip_cross = matches!(gr.as_str(), "bL" | "bR");
        let (flip_x, flip_y) = if row {
            (flip_flow, flip_cross)
        } else {
            (flip_cross, flip_flow)
        };
        let (tw, th) = if row {
            (total_flow, cross_at)
        } else {
            (cross_at, total_flow)
        };
        if flip_x {
            x = tw - x - cw;
        }
        if flip_y {
            y = th - y - ch;
        }
        e.st[c].x = x;
        e.st[c].y = y;
    }
    true
}

/// The boxes a placed child's subtree draws, from the child's top left.
fn outline(
    e: &Engine<'_, '_, '_, '_>,
    c: usize,
    dx: f64,
    dy: f64,
    out: &mut Vec<(f64, f64, f64, f64)>,
) {
    let s = &e.st[c];
    let (x, y) = (dx + s.x, dy + s.y);
    let node = &e.tree.nodes[c];
    let draws = node.shape.as_ref().is_some_and(|sh| sh.preset.is_some());
    if node.children.is_empty() || draws || !e.auto_sized(c) {
        if s.w > 0.0 || s.h > 0.0 {
            out.push((x, y, x + s.w, y + s.h));
        }
        if !e.auto_sized(c) {
            return;
        }
    }
    for g in &node.children {
        if e.kind(*g) == Some(A::Conn) {
            continue;
        }
        outline(e, *g, x, y, out);
    }
}

fn counted(e: &Engine<'_, '_, '_, '_>, n: usize) -> Vec<usize> {
    e.tree.nodes[n]
        .children
        .iter()
        .copied()
        .filter(|c| e.kind(*c) != Some(A::Conn) && !is_space(e, *c))
        .collect()
}

/// `hierChild`: the child subtrees in one line along `linDir`,
/// each packed `sibSp` from the outlines already placed, or in two columns when
/// `secLinDir` turns the line across (the hanging branch styles).
fn hier_child(e: &mut Engine<'_, '_, '_, '_>, n: usize) -> bool {
    let lin = param(e, n, P::LinDir, "fromL").to_string();
    let sec = param(e, n, P::SecLinDir, "none").to_string();
    let ch_align = param(e, n, P::ChAlign, "l").to_string();
    let sec_align = param(e, n, P::SecChAlign, "none").to_string();
    let sib = e.space(n, C::SibSp);
    let sec_sib = e.space(n, C::SecSibSp);
    let horizontal = matches!(lin.as_str(), "fromL" | "fromR");
    let children = counted(e, n);
    e.st[n].offset = 0.0;
    let two = if horizontal {
        matches!(sec.as_str(), "fromT" | "fromB")
    } else {
        matches!(sec.as_str(), "fromL" | "fromR")
    };
    if two {
        // Two columns (the hanging branches): the second column takes (n - 1) / 2 of the
        // last children and the first the rest, rows `secSibSp` apart and columns `sibSp`
        // apart (measurement `hier-small-hang`, `hier-deep-hang`: two children both hang
        // in the first column, three put the last in the second).
        let half = children.len() - children.len().saturating_sub(1) / 2;
        let (first, second) = children.split_at(half);
        let left = first.iter().map(|c| e.st[*c].w).fold(0.0, f64::max);
        let mut y = 0.0;
        for row in 0..half {
            let pair: Vec<usize> = [first.get(row), second.get(row)]
                .into_iter()
                .flatten()
                .copied()
                .collect();
            let tall = pair.iter().map(|c| e.st[*c].h).fold(0.0, f64::max);
            for (k, c) in pair.iter().enumerate() {
                let cw = e.st[*c].w;
                let x = if k == 0 {
                    if ch_align == "r" || sec_align == "r" {
                        left - cw
                    } else {
                        0.0
                    }
                } else {
                    left + sib
                };
                e.st[*c].x = x;
                e.st[*c].y = y;
            }
            y += tall + sec_sib;
        }
        e.st[n].offset = 0.0;
        e.st[n].ch_centre = None;
        return true;
    }
    let reversed = matches!(lin.as_str(), "fromR" | "fromB");
    let first = children.first().copied();
    let (fw, fh) = first.map(|c| (e.st[c].w, e.st[c].h)).unwrap_or((0.0, 0.0));
    let mut placed: Vec<(f64, f64, f64, f64)> = Vec::new();
    for (i, c) in children.iter().enumerate() {
        if e.given_up() {
            return true;
        }
        let (cw, ch) = (e.st[*c].w, e.st[*c].h);
        let cross = if horizontal {
            if ch_align == "b" { fh - ch } else { 0.0 }
        } else if ch_align == "r" {
            fw - cw
        } else {
            0.0
        };
        let mut boxes = Vec::new();
        outline(e, *c, -e.st[*c].x, -e.st[*c].y, &mut boxes);
        if boxes.is_empty() {
            boxes.push((0.0, 0.0, cw, ch));
        }
        let mut at = 0.0;
        if i > 0 {
            // The shift that keeps every facing pair of boxes `sibSp` apart.
            let mut need = f64::MIN;
            e.weigh(boxes.len().saturating_mul(placed.len()) / PAIRS);
            for b in &boxes {
                let (b0, b1, bc0, bc1) = if horizontal {
                    (b.0, b.2, b.1 + cross, b.3 + cross)
                } else {
                    (b.1, b.3, b.0 + cross, b.2 + cross)
                };
                for a in &placed {
                    let (a0, a1, ac0, ac1) = if horizontal {
                        (a.0, a.2, a.1, a.3)
                    } else {
                        (a.1, a.3, a.0, a.2)
                    };
                    if bc0 < ac1 - EPS && ac0 < bc1 - EPS {
                        need = need.max(if reversed {
                            a0 - b1 - sib
                        } else {
                            a1 - b0 + sib
                        });
                    }
                }
            }
            if need == f64::MIN {
                // No facing boxes: after the running extent.
                let ext = placed
                    .iter()
                    .map(|a| if horizontal { a.2 } else { a.3 })
                    .fold(0.0, f64::max);
                let ext_min = placed
                    .iter()
                    .map(|a| if horizontal { a.0 } else { a.1 })
                    .fold(0.0, f64::min);
                need = if reversed {
                    ext_min - sib - cw.max(0.0)
                } else {
                    ext + sib
                };
            }
            at = need;
        } else if reversed {
            at = -(if horizontal { cw } else { ch });
        }
        let (x, y) = if horizontal { (at, cross) } else { (cross, at) };
        e.st[*c].x = x;
        e.st[*c].y = y;
        for b in boxes {
            placed.push((b.0 + x, b.1 + y, b.2 + x, b.3 + y));
        }
    }
    // Where a parent centred on its children (`tCtrCh`) meets this line: halfway between
    // the first and the last child's own node (measurement `hier-deep-tCtrCh`).
    let centre_of = |e: &Engine<'_, '_, '_, '_>, c: usize| {
        let root = if e.kind(c) == Some(A::HierRoot) {
            counted(e, c).first().copied()
        } else {
            None
        };
        let (x, y, w, h) = match root {
            Some(r) => (
                e.st[c].x + e.st[r].x,
                e.st[c].y + e.st[r].y,
                e.st[r].w,
                e.st[r].h,
            ),
            None => (e.st[c].x, e.st[c].y, e.st[c].w, e.st[c].h),
        };
        if horizontal { x + w / 2.0 } else { y + h / 2.0 }
    };
    e.st[n].ch_centre = match (children.first(), children.last()) {
        (Some(a), Some(b)) => Some((centre_of(e, *a) + centre_of(e, *b)) / 2.0),
        _ => None,
    };
    true
}

/// Whether the first data node under `n` is an assistant.
fn assistant_group(e: &Engine<'_, '_, '_, '_>, n: usize) -> bool {
    first_point(e, n).is_some_and(|p| e.model.kind(p) == Kind::Asst)
}

fn first_point(e: &Engine<'_, '_, '_, '_>, n: usize) -> Option<usize> {
    let node = &e.tree.nodes[n];
    for c in &node.children {
        e.weigh(1);
        if e.given_up() {
            return None;
        }
        let p = e.tree.nodes[*c].point;
        if matches!(e.model.kind(p), Kind::Node | Kind::Asst) {
            return Some(p);
        }
        if let Some(found) = first_point(e, *c) {
            return Some(found);
        }
    }
    None
}

/// `hierRoot`: the root node, the assistants' group and the
/// children's group, placed by `hierAlign` with `sp` between them.
fn hier_root(e: &mut Engine<'_, '_, '_, '_>, n: usize) -> bool {
    let align = param(e, n, P::HierAlign, "tCtrCh").to_string();
    let sp = e.space(n, C::Sp);
    let align_off = e.values(n).get(&C::AlignOff).copied().unwrap_or(0.0);
    let children = counted(e, n);
    let Some((&root, rest)) = children.split_first() else {
        return true;
    };
    let mut asst = None;
    let mut group = None;
    for c in rest {
        if asst.is_none() && assistant_group(e, *c) {
            asst = Some(*c);
        } else if group.is_none() {
            group = Some(*c);
        } else {
            e.st[*c].w = 0.0;
            e.st[*c].h = 0.0;
        }
    }
    e.st[root].x = 0.0;
    e.st[root].y = 0.0;
    let (rw, rh) = (e.st[root].w, e.st[root].h);
    let offset = |e: &Engine<'_, '_, '_, '_>, g: usize, along_w: bool| {
        let o = e.st[g].offset;
        if o != 0.0 {
            o
        } else if along_w {
            e.st[g].w / 2.0
        } else {
            e.st[g].h / 2.0
        }
    };
    let side = align.chars().next().unwrap_or('t');
    let rule = &align[1..];
    let vertical_stack = matches!(side, 't' | 'b');
    let (asst_w, asst_h) = asst.map(|a| (e.st[a].w, e.st[a].h)).unwrap_or((0.0, 0.0));
    if let Some(a) = asst {
        let (x, y) = match side {
            't' => (rw / 2.0 - offset(e, a, true), rh + sp),
            'b' => (rw / 2.0 - offset(e, a, true), -asst_h - sp),
            'l' => (rw + sp, rh / 2.0 - offset(e, a, false)),
            _ => (-asst_w - sp, rh / 2.0 - offset(e, a, false)),
        };
        e.st[a].x = x;
        e.st[a].y = y;
    }
    if let Some(g) = group {
        let (gw, gh) = (e.st[g].w, e.st[g].h);
        let extra = |len: f64| if asst.is_some() { len + sp } else { 0.0 };
        let (rl, gl) = if vertical_stack { (rw, gw) } else { (rh, gh) };
        let along = match rule {
            "L" | "T" => rl * align_off,
            "R" | "B" => rl - gl - align_off * rl,
            "CtrCh" => {
                rl / 2.0
                    - e.st[g]
                        .ch_centre
                        .unwrap_or_else(|| offset(e, g, vertical_stack))
            }
            _ => rl / 2.0 - offset(e, g, vertical_stack),
        };
        let (x, y) = match side {
            't' => (along, rh + sp + extra(asst_h)),
            'b' => (along, -gh - sp - extra(asst_h)),
            'l' => (rw + sp + extra(asst_w), along),
            _ => (-gw - sp - extra(asst_w), along),
        };
        e.st[g].x = x;
        e.st[g].y = y;
    }
    // Where this subtree's parent connector meets it: the root's centre.
    e.st[n].offset = 0.0;
    true
}
