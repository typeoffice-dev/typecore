//! A drag in edit mode: what it does, what it would leave where the pointer is, and the edit
//! it hands back on release. A drag adds the pointer's movement to the answers read off the
//! drawing (`crate::handle`) and the page's layout (`crate::place`), and draws and builds
//! nothing until it is released.

use std::slice;

use egui::Modifiers;
use typecore_draw::{Affine, NodeKey, Point, Rect};
use typecore_layout::Axis;
use typecore_model::geometry::{EditPath, NodeRef, routed_family};
use typecore_render::boxes::edit::{
    ElementFrame, ElementGeometry, OutlinePart, TableLine, TableSpot,
};
use typecore_text::editing::{TextPos, TextSpan};

use super::crop::{CropPart, Cropped};
use super::grid::{bounds_of, snaps_frame};
use super::layouts::is_press;
use super::sizing::NewSize;
use super::smart::{SmartLine, aligned};
use super::spacing::{Edge, NewGap, NewPadding};
use super::spans::NewSpan;
use super::tracks::NewTracks;
use super::wire::{self, attach, line_end, standing};
use super::{
    DRAW_CLICK, EditState, End, HeldRelease, Intent, PointPart, Side, inside, join, linked, locks,
    point, spanned, top_level, turnable,
};
use crate::drag_tip::DragTip;
use crate::handle::{
    Handle, Sizing, adjusted, end_point, factors, keeps_aspect, pulled, reframed, resized, rotated,
    sized, warped,
};
use crate::hit::{Answers, Target};
use crate::place::{Carried, Drop, LEAVE_REACH};

/// What a drag in progress does. Every place is a slide point, where the press was.
#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    /// Moves the elements, or the one layout. `still` is what a release where the press was
    /// does.
    Move {
        keys: Vec<NodeKey>,
        from: (f64, f64),
        still: Still,
    },
    /// Resizes the element or the layout by a side or a corner of its box, and the elements
    /// selected with it by the same factors.
    Resize {
        key: NodeKey,
        side: Side,
        from: (f64, f64),
    },
    /// Draws the item of a grid over more or fewer of its cells by its corner.
    Span { key: NodeKey, from: (f64, f64) },
    /// Turns the element by its rotation handle, and the elements selected with it by the same
    /// angle.
    Rotate { key: NodeKey, from: (f64, f64) },
    /// Drags the element's adjust handle `index`.
    Adjust {
        key: NodeKey,
        index: usize,
        from: (f64, f64),
    },
    /// Drags the handle `index` of the warp the element's words are bent by.
    Warp {
        key: NodeKey,
        index: usize,
        from: (f64, f64),
    },
    /// Drags a part of the path whose points are edited ([`EditState::points`]).
    Points { part: PointPart, from: (f64, f64) },
    /// Drags the connector's end `end`.
    End {
        key: NodeKey,
        end: End,
        from: (f64, f64),
    },
    /// Draws a rectangle; on release the elements drawn on the slide that lie wholly inside
    /// it are selected, after `kept` (the selection a ⇧ or ⌘ press kept).
    Marquee {
        from: (f64, f64),
        kept: Vec<NodeKey>,
    },
    /// Selects words from the caret's place at the press to the pointer.
    Words,
    /// A press on `run`, characters of the words being edited the document computes: the caret
    /// stays where it was until the pointer leaves the run, which then selects from it.
    Computed { run: TextSpan },
    /// Chooses cells of a table from the one the press was in to the one under the pointer
    /// ([`EditState::drag_text`]). `caret` is where the press put the caret in the words of its
    /// cell, which the drag selects from again once it is back in it; none for a press that
    /// chose the cells itself.
    Cells { caret: Option<TextPos> },
    /// Goes on from the spot of a table the press was on ([`EditState::drag_text`]): over its
    /// rows or its columns up to the pointer, or from the cell whose words the press selected to
    /// the one under the pointer.
    Spot(TableSpot),
    /// Moves the line `line` of the grid of the table `table`.
    GridLine {
        table: NodeKey,
        line: TableLine,
        from: (f64, f64),
    },
    /// Carries in something the caller inserts ([`EditState::start_insert`]).
    Insert,
    /// Draws something the caller armed ([`EditState::start_draw`]) from the press.
    Draw { from: (f64, f64) },
    /// Draws a line the caller armed ([`EditState::start_line`]) from the press.
    Line { from: (f64, f64) },
    /// Moves the drawing guide `index` of [`EditState::guides`].
    Guide { index: usize, from: (f64, f64) },
    /// Crops the picture by `part` of it, which stood as `start` at the press.
    Crop {
        key: NodeKey,
        part: CropPart,
        from: (f64, f64),
        start: Cropped,
    },
    /// Changes the gaps along `axis` of the layout, by the band of one.
    Gap {
        layout: NodeKey,
        axis: Axis,
        from: (f64, f64),
    },
    /// Changes the padding inside `edge` of the layout, or inside all four edges with ⌥ held.
    Padding {
        layout: NodeKey,
        edge: Edge,
        from: (f64, f64),
    },
    /// Moves the border after the `border`th column or row of the grid.
    Border {
        layout: NodeKey,
        axis: Axis,
        border: usize,
        from: (f64, f64),
    },
}

/// What a release does where the press of a move was.
#[derive(Clone, Debug, PartialEq)]
pub enum Still {
    /// Nothing more: the press selected what the drag would have moved.
    Nothing,
    /// Takes this element out of the selection: a ⌘ or ⇧ press found it selected already, and
    /// the drag would have moved it with the others.
    TakesOut(NodeKey),
    /// Makes the press on what is under it: the press was inside the layout selected, which a
    /// drag moves whole.
    Presses(Option<Target>),
}

/// What a drag in progress would leave at the slide point the pointer is at.
#[derive(Clone, Debug, PartialEq)]
pub enum Dragged {
    /// Each element a move, a resize or a turn would change, with the map from where it is
    /// drawn on the slide to where it would be drawn.
    Maps(Vec<(NodeKey, Affine)>),
    /// Where the element's adjust handle `handle`, its geometry's or its text warp's, would
    /// stand, its value held in its range, and what the values it would set draw: the outline
    /// of the geometry (`ElementGeometry::outline_with`), or the paths the words are bent onto
    /// (`ElementGeometry::warp_outline_with`).
    Adjust {
        key: NodeKey,
        handle: Handle,
        at: Point,
        outline: Vec<OutlinePart>,
    },
    /// The path whose points are edited as it would be left, stated as the one shown is
    /// (`Points::path`), and the vertex the drag would leave selected.
    Points { path: EditPath, node: NodeRef },
    /// The connector's end left alone, where the dragged end would stand (on a connection
    /// site when one is near), and the connection sites of the element under the pointer.
    End {
        key: NodeKey,
        fixed: Point,
        to: Point,
        /// Whether the dragged end stands on a connection site.
        glued: bool,
        /// The path the connector would take.
        path: Vec<Point>,
        sites: Vec<Point>,
    },
    /// The rectangle being drawn.
    Marquee(Rect),
    /// The box an armed draw would draw over.
    Draw(Rect),
    /// A line armed ([`EditState::start_line`]): the path of the one being drawn, each end on a
    /// connection site when one is near, empty before the press; and the connection sites of the
    /// element under the pointer.
    Line { path: Vec<Point>, sites: Vec<Point> },
    /// The size a layout or an item of one would have.
    Size(Box<NewSize>),
    /// The cells an item of a grid would cover.
    Span(NewSpan),
    /// The gaps a layout would keep.
    Gap(NewGap),
    /// The padding a layout would keep.
    Padding(NewPadding),
    /// The two columns or rows a grid would have beside a border.
    Tracks(NewTracks),
    /// The line of a table being moved, from one edge of the table to the other.
    GridLine([Point; 2]),
    /// A drop in a layout container: the elements carried, each with the map from where it is
    /// drawn to under the pointer (none for something being inserted), and where the drop
    /// would put them.
    Place {
        maps: Vec<(NodeKey, Affine)>,
        drop: Box<Drop>,
    },
}

/// Where a move of layout items or free elements would leave them.
enum Moved {
    /// Free on the slide, as they are.
    Plain,
    /// In a layout container.
    Into(Box<Drop>),
    /// Out of their layout, free on the slide.
    Out,
    /// Where they are: the layout places them, and takes no drop where the pointer is.
    Nowhere,
}

impl EditState {
    /// While words are being selected by a drag, puts the caret at the place under the slide
    /// point `at`, the nearer edge of linked text or a field it falls inside.
    pub fn drag_words(&mut self, slide: &dyn Answers, at: (f64, f64)) {
        let computed = match self.drag {
            Some(Drag::Words) => None,
            Some(Drag::Computed { run }) => Some(run),
            _ => return,
        };
        if let Some(words) = &mut self.editing
            && let Some(body) = slide.body(&words.key, words.cell)
        {
            let pos = body.hit(point(at));
            if let Some(run) = computed {
                let Some(start) = linked::dragged_out(run, pos) else {
                    return;
                };
                words.place(start, false);
                self.drag = Some(Drag::Words);
            }
            let spans = linked::spans_of(&self.linked, &words.key, words.cell, Some(body.body()));
            words.place(linked::out_of(&spans, pos, None), true);
        }
    }

    /// What the drag in progress would leave at the slide point `at`, the slide shown at
    /// `scale` screen points a slide px; `snap` (⇧) turns by whole steps of 15 degrees.
    #[must_use]
    pub fn dragged(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
        snap: bool,
    ) -> Option<Dragged> {
        let modifiers = Modifiers {
            shift: snap,
            ..Modifiers::NONE
        };
        self.dragged_with(slide, at, scale, modifiers)
    }

    /// [`EditState::dragged`] with the modifiers held: ⇧ turns by whole steps of 15 degrees,
    /// and ⌘ places what is moved or inserted free over a layout container.
    #[must_use]
    pub fn dragged_with(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
        modifiers: Modifiers,
    ) -> Option<Dragged> {
        let snap = modifiers.shift;
        let Some(drag) = &self.drag else {
            let line = self.armed && self.line.is_some();
            return line.then(|| Dragged::Line {
                path: Vec::new(),
                sites: attach(slide, None, at, scale).sites,
            });
        };
        match drag {
            Drag::Move {
                from,
                still: Still::Presses(_),
                ..
            } if is_press(*from, at, scale) => None,
            Drag::Move { keys, from, .. } => {
                let into = moved(slide, keys, *from, at, scale, modifiers.command);
                let (dx, dy) = (at.0 - from.0, at.1 - from.1);
                let (dx, dy) = match into {
                    Moved::Into(_) | Moved::Nowhere => (dx, dy),
                    Moved::Plain | Moved::Out => {
                        self.on_grid(slide, keys, *from, (dx, dy), modifiers)
                    }
                };
                let by = Affine::translate(dx, dy);
                let maps = keys
                    .iter()
                    .filter(|k| bounds_of(slide, slice::from_ref(k)).is_some())
                    .map(|k| (k.clone(), by))
                    .collect();
                Some(match into {
                    Moved::Into(drop) => Dragged::Place { maps, drop },
                    Moved::Plain | Moved::Out | Moved::Nowhere => Dragged::Maps(maps),
                })
            }
            Drag::Insert => {
                let drop = (!modifiers.command)
                    .then(|| slide.layout()?.drop_at(at, &INSERTED))
                    .flatten()?;
                Some(Dragged::Place {
                    maps: Vec::new(),
                    drop: Box::new(drop),
                })
            }
            Drag::Resize { key, side, from } => {
                let pull = Pull::new(*from, at, scale, modifiers);
                if let Some(size) = self.new_size(slide, key, *side, pull, snap) {
                    return Some(Dragged::Size(Box::new(size)));
                }
                let frames = self.resized_together(slide, key, *side, pull)?;
                Some(Dragged::Maps(maps_to(slide, &frames)))
            }
            Drag::Span { key, from } => {
                // Where it was pressed it covers what it covers.
                (!is_press(*from, at, scale))
                    .then(|| self.new_span(slide, key, at))
                    .flatten()
                    .map(Dragged::Span)
            }
            Drag::Gap { layout, axis, from } => self
                .new_gap(slide, (layout, *axis), *from, at, snap)
                .map(Dragged::Gap),
            Drag::Padding { layout, edge, from } => self
                .new_padding(slide, (layout, *edge), *from, at, (modifiers.alt, snap))
                .map(Dragged::Padding),
            Drag::Border {
                layout,
                axis,
                border,
                from,
            } => (!is_press(*from, at, scale))
                .then(|| {
                    let border = (layout, *axis, *border);
                    self.new_tracks(slide, border, *from, at, (scale, snap))
                })
                .flatten()
                .map(Dragged::Tracks),
            Drag::Rotate { key, from } => {
                let e = slide.element(key)?;
                let by = rotated(e, point(*from), point(at), snap)? - e.frame.rotation;
                let turned = |k: NodeKey| {
                    let f = slide.element(&k)?.frame;
                    let rotation = f.rotation + by;
                    Some((k, ElementFrame { rotation, ..f }))
                };
                let keys = turnable(slide, self.held_with(key));
                let frames: Vec<_> = keys.into_iter().filter_map(turned).collect();
                Some(Dragged::Maps(maps_to(slide, &frames)))
            }
            Drag::Adjust { key, index, .. } => {
                let e = slide.element(key)?;
                let (at, values) = adjusted(e, *index, point(at))?;
                Some(Dragged::Adjust {
                    key: key.clone(),
                    handle: Handle::Adjust(*index),
                    at,
                    outline: e.outline_with(&values),
                })
            }
            Drag::Warp { key, index, .. } => {
                let e = slide.element(key)?;
                let (at, values) = warped(e, *index, point(at))?;
                Some(Dragged::Adjust {
                    key: key.clone(),
                    handle: Handle::Warp(*index),
                    at,
                    outline: e.warp_outline_with(&values),
                })
            }
            Drag::Points { part, from } => {
                let points = self.points.as_ref()?;
                let (path, node) = points.dragged(*part, point(*from), point(at))?;
                Some(Dragged::Points { path, node })
            }
            Drag::End { key, end, .. } => {
                let e = slide.element(key)?;
                let to = attach(slide, Some(key), at, scale);
                let preset = e.definition.as_ref().map_or("", |d| d.name.as_str());
                let (fixed, path) = match end {
                    End::Start => {
                        let fixed = end_point(e, End::End);
                        let stays = standing(slide, e, 1, fixed);
                        (fixed, wire::path(preset, &to, &stays))
                    }
                    End::End => {
                        let fixed = end_point(e, End::Start);
                        let stays = standing(slide, e, 0, fixed);
                        (fixed, wire::path(preset, &stays, &to))
                    }
                };
                Some(Dragged::End {
                    key: key.clone(),
                    fixed,
                    to: to.at,
                    glued: to.glued.is_some(),
                    path,
                    sites: to.sites,
                })
            }
            Drag::Line { from } => {
                let start = attach(slide, None, *from, scale);
                let end = line_end(slide, start.at, at, scale, modifiers.shift);
                Some(Dragged::Line {
                    path: wire::path(self.line.as_deref().unwrap_or(""), &start, &end),
                    sites: end.sites,
                })
            }
            Drag::Marquee { from, .. } => Some(Dragged::Marquee(spanned(*from, at))),
            Drag::Draw { from } => Some(Dragged::Draw(spanned(
                *from,
                drawn_corner(*from, at, modifiers.shift),
            ))),
            Drag::GridLine { table, line, from } => {
                let moved = at != *from;
                let through = moved.then(|| slide.element(table)?.line_through(*line, point(at)));
                through.flatten().map(Dragged::GridLine)
            }
            // What a drag in crop mode leaves is drawn as the picture itself.
            Drag::Words
            | Drag::Computed { .. }
            | Drag::Cells { .. }
            | Drag::Spot(_)
            | Drag::Guide { .. }
            | Drag::Crop { .. } => None,
        }
    }

    /// The drop released while the layout was of another build, taken again now: handed back
    /// as its edit once `slide` gives the layout of the build drawn, kept while it does not.
    pub fn release_held(&mut self, slide: &dyn Answers) -> Option<Intent> {
        let held = self.held_release?;
        if slide.layout_waits() {
            return None;
        }
        self.release_with(slide, held.at, held.scale, held.modifiers)
    }

    /// The pointer was released at the slide point `at`: a drag that went anywhere is handed
    /// back as its edit, and a rectangle selects what lies wholly inside it.
    pub fn release(
        &mut self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
        snap: bool,
    ) -> Option<Intent> {
        let modifiers = Modifiers {
            shift: snap,
            ..Modifiers::NONE
        };
        self.release_with(slide, at, scale, modifiers)
    }

    /// [`EditState::release`] with the modifiers held, as [`EditState::dragged_with`] reads
    /// them. A move of layout items or over a layout container is handed back as a drop in
    /// the layout ([`Intent::Place`]) or out of it ([`Intent::Free`]); a move of free elements
    /// with ⌥ or ⌃ held, as a copy ([`Intent::Copy`]); something inserted, as
    /// [`Intent::Insert`]; a press on computed text that went nowhere, as that run
    /// ([`Intent::PressComputed`]).
    pub fn release_with(
        &mut self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
        modifiers: Modifiers,
    ) -> Option<Intent> {
        let snap = modifiers.shift;
        // A release that reads the layout waits for the layout of the build drawn: a layout of
        // another build may stand its containers and items at other places.
        let reads = match &self.drag {
            Some(
                Drag::Move { .. }
                | Drag::Insert
                | Drag::Span { .. }
                | Drag::Gap { .. }
                | Drag::Padding { .. }
                | Drag::Border { .. },
            ) => true,
            Some(Drag::Resize { key, .. }) => slide.item_waits(key) || slide.seen_through(key),
            _ => false,
        };
        if slide.layout_waits() && reads {
            self.held_release = Some(HeldRelease {
                at,
                scale,
                modifiers,
            });
            return None;
        }
        self.held_release = None;
        let pressed = self.pressed.take();
        let pressed = move || {
            pressed.map(|p| Intent::PressComputed {
                key: p.key,
                cell: p.cell,
                range: p.range,
            })
        };
        if matches!(self.drag, Some(Drag::Crop { .. })) {
            return self.release_crop(slide, at, modifiers);
        }
        match self.drag.take()? {
            Drag::Move { keys, from, still } => {
                let (dx, dy) = (at.0 - from.0, at.1 - from.1);
                if dx == 0.0 && dy == 0.0 {
                    let Still::TakesOut(key) = still else {
                        return pressed();
                    };
                    self.selected.retain(|k| *k != key);
                    return Some(Intent::Select(self.selected.clone()));
                }
                if keys.is_empty() {
                    return None;
                }
                let copy = copies(modifiers);
                let into = moved(slide, &keys, from, at, scale, modifiers.command);
                let (dx, dy) = match into {
                    Moved::Into(_) | Moved::Nowhere => (dx, dy),
                    Moved::Plain | Moved::Out => {
                        self.on_grid(slide, &keys, from, (dx, dy), modifiers)
                    }
                };
                if !matches!(into, Moved::Into(_)) && dx == 0.0 && dy == 0.0 {
                    return None;
                }
                Some(match into {
                    Moved::Nowhere => return None,
                    Moved::Into(drop) if drop.is_held() => return None,
                    Moved::Plain if copy => Intent::Copy { keys, dx, dy },
                    Moved::Plain => Intent::Move { keys, dx, dy },
                    Moved::Into(drop) => Intent::Place {
                        keys,
                        to: drop.place,
                    },
                    Moved::Out => Intent::Free { keys, dx, dy },
                })
            }
            Drag::Insert => {
                let to = (!modifiers.command)
                    .then(|| slide.layout()?.drop_at(at, &INSERTED))
                    .flatten()
                    .filter(|drop| !drop.is_held())
                    .map(|d| d.place);
                Some(Intent::Insert { at, to })
            }
            Drag::Resize { key, side, from } => {
                let pull = Pull::new(from, at, scale, modifiers);
                if let Some(size) = self.new_size(slide, &key, side, pull, snap) {
                    return size.asked();
                }
                let mut frames = self.resized_together(slide, &key, side, pull)?;
                frames.retain(|(k, f)| slide.element(k).is_some_and(|e| e.frame != *f));
                match frames.len() {
                    0 => None,
                    1 => frames
                        .pop()
                        .map(|(key, frame)| Intent::Resize { key, frame }),
                    _ => Some(Intent::ResizeAll { frames }),
                }
            }
            Drag::Span { key, from } => (!is_press(from, at, scale))
                .then(|| self.new_span(slide, &key, at))
                .flatten()?
                .asked(),
            Drag::Gap { layout, axis, from } => self
                .new_gap(slide, (&layout, axis), from, at, snap)?
                .asked(),
            Drag::Padding { layout, edge, from } => {
                let held = (modifiers.alt, snap);
                self.new_padding(slide, (&layout, edge), from, at, held)?
                    .asked()
            }
            Drag::Border {
                layout,
                axis,
                border,
                from,
            } => (!is_press(from, at, scale))
                .then(|| {
                    let border = (&layout, axis, border);
                    self.new_tracks(slide, border, from, at, (scale, snap))
                })
                .flatten()?
                .asked(),
            Drag::Rotate { key, from } => {
                let e = slide.element(&key)?;
                let rotation = rotated(e, point(from), point(at), snap)?;
                let by = rotation - e.frame.rotation;
                let keys = turnable(slide, self.held_with(&key));
                match keys.len() {
                    _ if by == 0.0 => None,
                    0 | 1 => Some(Intent::Rotate { key, rotation }),
                    _ => Some(Intent::Turn { keys, by }),
                }
            }
            Drag::Adjust { key, index, from } => {
                if at == from {
                    return None;
                }
                let (_, values) = adjusted(slide.element(&key)?, index, point(at))?;
                Some(Intent::Adjust { key, values })
            }
            Drag::Warp { key, index, from } => {
                if at == from {
                    return None;
                }
                let (_, values) = warped(slide.element(&key)?, index, point(at))?;
                Some(Intent::Warp { key, values })
            }
            Drag::Points { part, from } => self.points_released(part, from, at),
            Drag::End { key, end, from } => {
                if at == from {
                    return None;
                }
                let to = attach(slide, Some(&key), at, scale).attach();
                Some(Intent::Connect { key, end, to })
            }
            Drag::Marquee { from, kept } => {
                let area = spanned(from, at);
                if area.width == 0.0 && area.height == 0.0 {
                    return None;
                }
                let mut selected = kept;
                for b in top_level(slide.boxes()).filter(|b| !locks(slide, &b.key).no_select) {
                    // An element is inside by its turned box, as PowerPoint's rectangle takes
                    // shapes; one without edit geometry by the box it is drawn in.
                    let rect = match slide.element(&b.key) {
                        Some(e) => Rect::covering(e.corners()),
                        None => b.rect,
                    };
                    if let Some(r) = rect
                        && inside(r, area)
                        && !selected.contains(&b.key)
                    {
                        join(slide.boxes(), &mut selected, b.key.clone());
                    }
                }
                // A layout kept selected gives way to the elements added to it.
                if selected.len() > 1 {
                    selected.retain(|k| !slide.seen_through(k));
                }
                self.select(selected)
            }
            Drag::GridLine { table, line, from } => {
                if at == from {
                    return self.clicked_line(slide, &table, line, at);
                }
                let to = slide.element(&table)?.line_place(line, point(at))?;
                Some(Intent::MoveLine { table, line, to })
            }
            Drag::Words | Drag::Cells { .. } | Drag::Spot(_) | Drag::Crop { .. } => None,
            Drag::Computed { .. } => pressed(),
            Drag::Guide { index, from } => {
                let guide = self.guides.get(index)?;
                let (at, was) = match guide.horizontal {
                    true => (at.1, from.1),
                    false => (at.0, from.0),
                };
                (at != was).then_some(Intent::MoveGuide { index, at })
            }
            Drag::Line { from } => {
                self.armed = false;
                let far = libm::hypot(at.0 - from.0, at.1 - from.1) * scale;
                let start = attach(slide, None, from, scale);
                let end = line_end(slide, start.at, at, scale, modifiers.shift);
                Some(Intent::DrawLine {
                    from: start.attach(),
                    to: (far >= DRAW_CLICK).then(|| end.attach()),
                })
            }
            Drag::Draw { from } => {
                self.armed = false;
                let far = libm::hypot(at.0 - from.0, at.1 - from.1) * scale;
                Some(Intent::Draw {
                    from,
                    to: (far >= DRAW_CLICK).then(|| drawn_corner(from, at, modifiers.shift)),
                })
            }
        }
    }
}

impl EditState {
    /// The distance a move of `by` turns into on the grid: the top-left corner of the element
    /// the press took, pressed at `from`, on the nearest grid point, the others carried as far
    /// (PowerPoint 16.114 put the pressed shape on the grid and the other shape selected off it,
    /// measured). A copy (⌥ or ⌃) lands where the pointer put it, as PowerPoint 16.114 put the
    /// copy off the grid with snapping on (measured).
    fn on_grid(
        &self,
        slide: &dyn Answers,
        keys: &[NodeKey],
        from: (f64, f64),
        by: (f64, f64),
        modifiers: Modifiers,
    ) -> (f64, f64) {
        let (pulled, _) = self.pulled(slide, keys, by);
        let Some(g) = self.grid.filter(|_| !copies(modifiers)) else {
            return (pulled.0.unwrap_or(by.0), pulled.1.unwrap_or(by.1));
        };
        let pressed = keys
            .iter()
            .filter_map(|k| bounds_of(slide, slice::from_ref(k)))
            .find(|b| {
                from.0 >= b.x && from.0 <= b.right() && from.1 >= b.y && from.1 <= b.bottom()
            });
        let snapped = pressed
            .or_else(|| bounds_of(slide, keys))
            .map_or(by, |b| g.moved(b, by));
        (pulled.0.unwrap_or(snapped.0), pulled.1.unwrap_or(snapped.1))
    }

    /// The smart guides' pull on a move of `keys` by `by`: on each axis the distance moved
    /// when an edge or the middle of the moved box comes within reach of another's, and the
    /// lines drawn. Nothing while smart guides are off.
    fn pulled(
        &self,
        slide: &dyn Answers,
        keys: &[NodeKey],
        by: (f64, f64),
    ) -> ((Option<f64>, Option<f64>), Vec<SmartLine>) {
        match bounds_of(slide, keys) {
            Some(b) => self.pulled_box(slide, keys, b, by),
            None => ((None, None), Vec::new()),
        }
    }

    /// [`EditState::pulled`] of the box `b` that moves with `keys`.
    pub(super) fn pulled_box(
        &self,
        slide: &dyn Answers,
        keys: &[NodeKey],
        b: Rect,
        by: (f64, f64),
    ) -> ((Option<f64>, Option<f64>), Vec<SmartLine>) {
        if !self.smart {
            return ((None, None), Vec::new());
        }
        let at = Rect::new(b.x + by.0, b.y + by.1, b.width, b.height);
        let ((dx, dy), lines) = aligned(at, &others(slide, keys), self.size, self.scale);
        // An axis a line is drawn on is held by the guide, the grid left to the other.
        let x = lines.iter().any(|l| !l.horizontal).then_some(by.0 + dx);
        let y = lines.iter().any(|l| l.horizontal).then_some(by.1 + dy);
        ((x, y), lines)
    }

    /// The tip the drag in progress shows with the pointer at the slide point `at`: the pressed
    /// element's place for a move (the first moved when the press was on none), the frame's
    /// size for a resize, the angle for a turn, the length of a straight line being drawn and the
    /// width and height between the ends of any other connector, the slide shown at `scale`
    /// screen points a slide px; none for any other drag.
    #[must_use]
    pub fn drag_tip(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
        modifiers: Modifiers,
    ) -> Option<DragTip> {
        match self.drag.as_ref()? {
            Drag::Move { keys, .. } if placed_layout(slide, keys) => None,
            Drag::Move { keys, from, .. } => {
                let by = (at.0 - from.0, at.1 - from.1);
                let by = self.on_grid(slide, keys, *from, by, modifiers);
                let pressed = keys.iter().find(|k| {
                    bounds_of(slide, slice::from_ref(*k)).is_some_and(|b| {
                        from.0 >= b.x
                            && from.0 <= b.right()
                            && from.1 >= b.y
                            && from.1 <= b.bottom()
                    })
                });
                let stands = pressed
                    .and_then(|k| slide.element(k))
                    .or_else(|| keys.iter().find_map(|k| slide.element(k)))
                    .map(|e| (e.frame.x, e.frame.y));
                // A layout stands on the page where its frame is seen.
                let (left, top) = stands.or_else(|| bounds_of(slide, keys).map(|b| (b.x, b.y)))?;
                Some(DragTip::Position {
                    left: left + by.0,
                    top: top + by.1,
                })
            }
            Drag::Resize { key, side, from } => {
                let e = slide.element(key)?;
                let pull = Pull::new(*from, at, self.scale, modifiers);
                let frame = self.resized_on_grid(e, *side, pull)?;
                Some(DragTip::Size {
                    width: frame.width,
                    height: frame.height,
                })
            }
            Drag::Rotate { key, from } => {
                let e = slide.element(key)?;
                Some(DragTip::Angle(rotated(
                    e,
                    point(*from),
                    point(at),
                    modifiers.shift,
                )?))
            }
            Drag::Line { from } => {
                let start = attach(slide, None, *from, scale).at;
                let end = line_end(slide, start, at, scale, modifiers.shift).at;
                let bent = self
                    .line
                    .as_deref()
                    .is_some_and(|preset| routed_family(preset).is_some());
                Some(match bent {
                    true => between(start, end),
                    false => DragTip::Length(libm::hypot(end.x - start.x, end.y - start.y)),
                })
            }
            Drag::End { key, end, .. } => {
                let fixed = end_point(
                    slide.element(key)?,
                    match end {
                        End::Start => End::End,
                        End::End => End::Start,
                    },
                );
                Some(between(fixed, attach(slide, Some(key), at, scale).at))
            }
            _ => None,
        }
    }

    /// The smart guides drawn while the move in progress is dragged to the slide point `at`, or
    /// a picture is moved under its frame; none for any other drag, a copy, or while smart
    /// guides are off.
    #[must_use]
    pub fn smart_lines(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        modifiers: Modifiers,
    ) -> Vec<SmartLine> {
        match self.drag.as_ref() {
            Some(Drag::Move { keys, .. }) if placed_layout(slide, keys) => Vec::new(),
            Some(Drag::Move { keys, from, .. }) => {
                let by = (at.0 - from.0, at.1 - from.1);
                let by = self.on_grid(slide, keys, *from, by, modifiers);
                // The box landed on its nearest stops already, so nothing pulls it further.
                bounds_of(slide, keys)
                    .map_or_else(Vec::new, |b| self.pulled_box(slide, keys, b, by).1)
            }
            Some(Drag::Crop {
                key,
                part: CropPart::Place,
                ..
            }) => self.crop_lines(slide, key),
            _ => Vec::new(),
        }
    }

    /// The elements a drag of a handle of `key` changes: every element selected with it.
    pub(super) fn held_with<'a>(&'a self, key: &'a NodeKey) -> &'a [NodeKey] {
        match self.selected.contains(key) {
            true => &self.selected,
            false => slice::from_ref(key),
        }
    }

    /// The frames the elements selected take when the side `side` of `key` is dragged by
    /// `pull`: its own, and for each of the others its size multiplied by the same
    /// factors ([`sized`]). An element locked against resizing keeps its frame and is left out.
    fn resized_together(
        &self,
        slide: &dyn Answers,
        key: &NodeKey,
        side: Side,
        pull: Pull,
    ) -> Option<Vec<(NodeKey, ElementFrame)>> {
        let e = slide.element(key)?;
        let frame = self.resized_on_grid(e, side, pull)?;
        // The others take what the pointer asks for, not what this element's proportions make
        // of it.
        let by = match keeps_aspect(e, side, pull.sizing) {
            _ if pull.rests => (1.0, 1.0),
            true => pulled(e, side, pull.to, pull.sizing)?,
            false => factors(e, &frame),
        };
        let other = |k: &NodeKey| {
            let o = slide.element(k).filter(|o| !o.locks.no_resize)?;
            Some((k.clone(), sized(o, side, by, pull.sizing)))
        };
        let frames = self.held_with(key).iter().filter_map(|k| match k == key {
            true => Some((k.clone(), frame)),
            false => other(k),
        });
        Some(frames.collect())
    }

    /// The frame a drag of `e`'s handle `side` by `pull` leaves, its
    /// dragged edges on the grid when the frame stands unturned in the slide's own space and
    /// keeps neither its proportions nor its centre (an element in a group, a turned one, a
    /// corner that keeps its aspect and a box sized about its centre take the pointer as it is).
    fn resized_on_grid(&self, e: &ElementGeometry, side: Side, pull: Pull) -> Option<ElementFrame> {
        if pull.rests {
            return Some(e.frame);
        }
        let frame = resized(e, side, pull.to, pull.sizing)?;
        let kept = pull.sizing.about_centre || keeps_aspect(e, side, pull.sizing);
        match self.grid {
            Some(g) if !kept && snaps_frame(&e.to_page, frame.rotation) => {
                let r = g.resized(side, Rect::new(frame.x, frame.y, frame.width, frame.height));
                Some(ElementFrame {
                    x: r.x,
                    y: r.y,
                    width: r.width.max(0.0),
                    height: r.height.max(0.0),
                    ..frame
                })
            }
            _ => Some(frame),
        }
    }
}

/// A drag of a side or a corner of a box.
#[derive(Clone, Copy)]
pub(super) struct Pull {
    /// The page point the dragged edge goes to: where the pointer is.
    pub(super) to: Point,
    /// The pointer moved no farther than a click may, which leaves the box as it is: without it
    /// a press that only shakes would take the edge from where it stands to the pointer
    /// (PowerPoint 16.114).
    pub(super) rests: bool,
    sizing: Sizing,
}

impl Pull {
    /// The drag from the press at `from` to `at`, the page drawn at `scale` screen points a page
    /// px: ⇧ keeps a corner's proportions and ⌃ sizes about the centre (PowerPoint 16.114).
    fn new(from: (f64, f64), at: (f64, f64), scale: f64, modifiers: Modifiers) -> Self {
        let far = (at.0 - from.0).abs().max((at.1 - from.1).abs());
        Self {
            to: point(at),
            rests: far * scale <= DRAW_CLICK,
            sizing: Sizing {
                keeps_aspect: modifiers.shift,
                about_centre: modifiers.ctrl,
            },
        }
    }
}

/// The maps from where the elements are drawn to where the frames would draw them.
fn maps_to(slide: &dyn Answers, frames: &[(NodeKey, ElementFrame)]) -> Vec<(NodeKey, Affine)> {
    let map = |(k, f): &(NodeKey, ElementFrame)| Some((k.clone(), reframed(slide.element(k)?, f)?));
    frames.iter().filter_map(map).collect()
}

/// The boxes of the elements a move of `keys` is lined up with: those of the page's own that it
/// does not carry, neither itself nor inside a layout it moves.
fn others(slide: &dyn Answers, keys: &[NodeKey]) -> Vec<Rect> {
    let layout = slide.layout();
    let carried = |key: &NodeKey| {
        keys.contains(key)
            || layout.is_some_and(|l| l.around(key, None).iter().any(|a| keys.contains(*a)))
    };
    top_level(slide.boxes())
        .filter(|o| !carried(&o.key))
        .filter_map(|o| bounds_of(slide, slice::from_ref(&o.key)))
        .collect()
}

/// Whether a drag with `modifiers` held copies what it moves: ⌥, or ⌃ where it is not the
/// command key (PowerPoint 16.114 left the source and put a copy at the drop with either held,
/// and moved with ⌘ held).
fn copies(modifiers: Modifiers) -> bool {
    modifiers.alt || (modifiers.ctrl && !modifiers.command)
}

/// The tip of a connector between `a` and `b`.
fn between(a: Point, b: Point) -> DragTip {
    DragTip::Size {
        width: (b.x - a.x).abs(),
        height: (b.y - a.y).abs(),
    }
}

/// The corner opposite `from` a draw dragged to `at` gives: `at` itself, or with `square` (⇧)
/// the corner of the square on the longer side, towards `at`.
fn drawn_corner(from: (f64, f64), at: (f64, f64), square: bool) -> (f64, f64) {
    if !square {
        return at;
    }
    let (dx, dy) = (at.0 - from.0, at.1 - from.1);
    let side = dx.abs().max(dy.abs());
    (from.0 + side.copysign(dx), from.1 + side.copysign(dy))
}

/// Whether `keys` is one layout that another places: a drag moves it among the items of that one
/// alone.
fn placed_layout(slide: &dyn Answers, keys: &[NodeKey]) -> bool {
    match keys {
        [key] => {
            slide.seen_through(key) && slide.layout().is_none_or(|l| l.container_of(key).is_some())
        }
        _ => false,
    }
}

/// Where a drag from `pressed` of the layout `key`, which the page draws no element for, to `at`
/// would leave it: among the other items of the layout that places it, or free where it stands
/// free.
fn layout_moved(slide: &dyn Answers, key: &NodeKey, pressed: (f64, f64), at: (f64, f64)) -> Moved {
    let Some(layout) = slide.layout() else {
        return Moved::Nowhere;
    };
    let Some(container) = layout.container_of(key) else {
        return Moved::Plain;
    };
    let items: Vec<&_> = layout.plan(key).into_iter().collect();
    let carried = Carried {
        items: &items,
        new: 0,
        pressed: Some(pressed),
    };
    match layout.drop_in(container, at, &carried) {
        Some(drop) => Moved::Into(Box::new(drop)),
        None => Moved::Nowhere,
    }
}

/// What a drag that inserts something brings.
const INSERTED: Carried<'_> = Carried {
    items: &[],
    new: 1,
    pressed: None,
};

/// Where a drag of the elements `keys` from `pressed` to `at` would leave them, the slide shown
/// at `scale` screen points a slide px; `free` (⌘) keeps them off any layout container. A
/// layout container under the point takes them; failing that, a layout item goes back into
/// its own container within [`LEAVE_REACH`] of the area a drop goes into it within
/// ([`crate::PageLayout::drop_area`]: the items of a container over the whole slide) and is taken
/// out past it, and a free element stays free.
fn moved(
    slide: &dyn Answers,
    keys: &[NodeKey],
    pressed: (f64, f64),
    at: (f64, f64),
    scale: f64,
    free: bool,
) -> Moved {
    if let [key] = keys
        && slide.seen_through(key)
    {
        return layout_moved(slide, key, pressed, at);
    }
    let Some(layout) = slide.layout() else {
        return Moved::Plain;
    };
    let item = keys.iter().find_map(|k| Some((k, layout.container_of(k)?)));
    if free {
        return match item {
            Some(_) => Moved::Out,
            None => Moved::Plain,
        };
    }
    let items: Vec<&_> = keys.iter().filter_map(|k| layout.plan(k)).collect();
    let carried = Carried {
        items: &items,
        new: keys.len() - items.len(),
        pressed: Some(pressed),
    };
    if let Some(drop) = layout.drop_at(at, &carried) {
        return Moved::Into(Box::new(drop));
    }
    let Some((_, container)) = item else {
        return Moved::Plain;
    };
    let reach = if scale > 0.0 {
        LEAVE_REACH / scale
    } else {
        0.0
    };
    let near = layout.drop_area(container).is_some_and(|r| {
        at.0 >= r.x - reach
            && at.0 <= r.right() + reach
            && at.1 >= r.y - reach
            && at.1 <= r.bottom() + reach
    });
    match near
        .then(|| layout.drop_in(container, at, &carried))
        .flatten()
    {
        Some(drop) => Moved::Into(Box::new(drop)),
        None => Moved::Out,
    }
}
