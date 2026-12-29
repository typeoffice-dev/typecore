//! Edit mode's state and the intents it hands back: which elements are selected, whose words
//! are being edited, and what a press, a drag or a key asks the owner of the document to do.
//!
//! The canvas changes nothing of the document. Every change is an [`Intent`] the caller turns into
//! an edit through the session, and the page it draws next is the one the session built.
//! Every answer is read off the drawing ([`Answers`]): the element a press lands on by its
//! outline under the hit rule (`crate::hit`), the handles from its edit geometry
//! (`crate::handle`), the caret, the selection and the composition from the body of its words
//! (`typecore_text::editing`).
//!
//! Two levels of element, as PowerPoint selects them: a press on a member of a group selects
//! the group, and a press on a member of a group already selected (or holding a selected
//! member) selects the member. ⌘A and a drag rectangle take the elements drawn on the page
//! itself (an [`ElementBox`] whose `top` is its own key), as PowerPoint's rectangle takes whole
//! shapes. Tab and ⇧Tab walk the order the elements are drawn in, as PowerPoint's Tab walks its
//! stacking order: a group, then its members at any depth, a group inside it passed over.
//!
//! Words are entered by a press on one of their drawn characters, or by Enter on the one
//! element selected when it draws words, or by typing over it, which writes after its last
//! character (a shape stating no words draws an empty body in edit mode); a press elsewhere in them places the caret, a drag
//! selects, and Escape leaves them with the element selected. A table's words are its cells':
//! a press anywhere in a cell enters that cell, whether the table is selected or not and whether
//! a character is drawn there or not (PowerPoint 16.114, measured), a press in another cell of
//! the table being edited moves the caret there and reports the cell entered, and Enter on a
//! selected table enters its first cell. A drag from one cell into another chooses the cells
//! between them in place of words ([`Cells`]). The table itself is taken by Escape out of a
//! cell, or by a press on its frame once it is selected ([`Answers::table_spot`]).
//!
//! Locks are kept (typeslides-editor interactions.md, 「원칙」): an element locked against
//! selection is passed over by Tab, ⌘A and a drag rectangle (and by a press, `crate::hit`), one
//! locked against moving stays where it is when the selection is dragged or nudged, and the
//! words of one locked against text editing, or holding content kept as written, are not
//! entered.
//!
//! Where the page is laid out ([`Answers::layout`]), a drag of a layout item or over a layout
//! container is a drop in the layout (`crate::place`): the place among the container's
//! children or the grid cell the layout answers, the item taken out to a free place past
//! [`crate::LEAVE_REACH`] outside its container, and ⌘ held to place free over a container.
//! An arrow key trades a layout item with its neighbour along the flow. A layout is selected
//! alone, by its name tag, by a press in it where no element is and by Escape from what it
//! holds ([`EditState::press_layout`]); a drag inside its frame then moves it whole, its handles
//! size it, and the bands of its gaps and the handles of its padding change those
//! ([`Intent::Gap`], [`Intent::Padding`]). Flipping, inserting, cropping a picture and editing an
//! element's points are started by the caller's commands ([`EditState::flip`],
//! [`EditState::start_insert`], [`EditState::start_crop`], [`EditState::start_points`]). A draw
//! armed, a place asked for, crop mode and point editing are one at a time: each starts by ending
//! the others.

use std::collections::{BTreeMap, VecDeque};
use std::slice;

use egui::{Event, ImeEvent, Key, Modifiers};
use typecore_draw::{ImageData, NodeKey, Point, Rect};
use typecore_layout::Axis;
use typecore_model::element::{ElementKind, Locks};
use typecore_model::geometry::EditPath;
use typecore_render::boxes::ElementBox;
use typecore_render::boxes::edit::{CellRange, ElementFrame, TableLine, TableSpot};
use typecore_render::boxes::shape_edit::CropRect;
use typecore_text::editing::TextSpan;

use crate::group_frame::FrameHold;
use crate::handle::{End, Handle, Side};
use crate::hit::{Answers, Target};
use crate::place::{Place, holds};

/// The degrees ⌥← and ⌥→ turn an element by.
const TURN_STEP: f64 = 15.0;

/// What ⇧→ and ⇧↑ multiply the width and the height by, and ⇧← and ⇧↓ divide them by: PowerPoint
/// 16.114 grew a shape 120 pt wide to 132 pt about its centre per press, at any zoom and with no
/// speeding up while the key is held.
pub const SCALE_STEP: f64 = 1.1;
use crate::view_lines::Guide;
use cells::fitted;
pub use cells::{Cells, Whole};
pub use context::Asked;
pub use crop::{CropPart, Cropped, Cropping};
pub use crossing::{Joining, Leaving};
pub use drag::{Drag, Dragged, Still};
pub use drawing::{Drawing, PATH_CLOSES, PathTool, Screen};
pub use grid::Grid;
pub use measure::Measure;

/// How near a drawing guide, in screen points, a press takes it.
pub const GUIDE_REACH: f64 = 4.0;
pub(crate) use linked::is_over;
pub use linked::{ChangedText, LinkKind, LinkedText, PressedText};
pub use nudge::Nudge;
pub use points::{PointEdit, PointPart, Points, takes_points};
pub(crate) use sizing::handled_box;
pub use sizing::{NewSize, Stop};
pub use smart::{OVERHANG as SMART_OVERHANG, REACH as SMART_REACH, SmartLine};
pub use spacing::{Edge, NewGap, NewPadding};
pub(crate) use spacing::{gap_limit, gap_to, padding_to};
pub use spans::NewSpan;
pub use stand_in::StandIn;
use taken_back::{Selected, TakenBack, Waiting};
pub use tracks::{NewTracks, TrackChange};
pub use typecore_compose::{Composer, Composition, Ended, Ending, Steps, Trigger, trigger_of};
pub use words::Words;

mod cells;
mod context;
mod crop;
mod crossing;
mod drag;
mod drawing;
mod grid;
mod layouts;
mod linked;
mod measure;
mod nudge;
mod pointer;
mod points;
mod read;
mod sizing;
mod smart;
mod spacing;
mod spans;
mod stand_in;
mod taken_back;
mod tracks;
mod wire;
mod words;
mod words_only;

/// How near a connection site, in screen points, a dragged connector end attaches to it.
pub const SITE_REACH: f64 = 8.0;

/// What edit mode asks the owner of the deck to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    /// The elements now selected, in the order they were selected; empty for none.
    Select(Vec<NodeKey>),
    /// Move the drawing guide `index` of [`EditState::guides`] to `at` slide px from the slide's
    /// top (a horizontal guide) or its left.
    MoveGuide { index: usize, at: f64 },
    /// The words now being edited, or none.
    Text(Option<Editing>),
    /// The places now chosen in the grid of the one table selected, or none once the table
    /// alone is selected again. Cells whose words are entered, or whose table is no longer the
    /// one element selected, are chosen no more without it.
    Cells(Option<CellRange>),
    /// Move the elements by `(dx, dy)` slide px, all in one edit.
    Move {
        keys: Vec<NodeKey>,
        dx: f64,
        dy: f64,
    },
    /// Give the element the frame `frame`, stated in its parent's space as its `a:xfrm` is, or
    /// the layout, which the page draws no element for, the frame `frame` on the page.
    Resize { key: NodeKey, frame: ElementFrame },
    /// Give each element its frame, stated as [`Intent::Resize`] states one, all in one edit: a
    /// handle of one of several elements selected, dragged.
    ResizeAll {
        frames: Vec<(NodeKey, ElementFrame)>,
    },
    /// Let the item of a layout, or the layout, be as long again along the axes its handle `side`
    /// changes as its layout and its contents make it: a double press on the handle.
    Refit { key: NodeKey, side: Side },
    /// Let the item of a grid cover `columns` columns and `rows` rows from its first cell on.
    Span {
        key: NodeKey,
        columns: usize,
        rows: usize,
    },
    /// Keep `gap` page px between the items of the layout along `axis`, or both ways where it
    /// names none.
    Gap {
        layout: NodeKey,
        axis: Option<Axis>,
        gap: f64,
    },
    /// Keep `padding` page px inside `edge` of the layout, or inside all four where it names
    /// none.
    Padding {
        layout: NodeKey,
        edge: Option<Edge>,
        padding: f64,
    },
    /// Change the columns (`axis` across) or the rows (down) of the grid.
    Tracks {
        layout: NodeKey,
        axis: Axis,
        change: TrackChange,
    },
    /// Turn the element to `rotation` degrees clockwise.
    Rotate { key: NodeKey, rotation: f64 },
    /// Turn the elements `by` degrees clockwise, each about its own centre (⌥← and ⌥→, and
    /// the rotation handle of one of several elements selected).
    Turn { keys: Vec<NodeKey>, by: f64 },
    /// Multiply the width of each element by `x` and its height by `y`, each about its own
    /// centre (⇧ and an arrow key).
    Scale { keys: Vec<NodeKey>, x: f64, y: f64 },
    /// Copy the elements, each copy standing `(dx, dy)` slide px from its source: a move drag
    /// released with ⌥ or ⌃ held.
    Copy {
        keys: Vec<NodeKey>,
        dx: f64,
        dy: f64,
    },
    /// Give the element's geometry these adjust values.
    Adjust {
        key: NodeKey,
        values: BTreeMap<String, f64>,
    },
    /// Give the warp the element's words are bent by these adjust values.
    Warp {
        key: NodeKey,
        values: BTreeMap<String, f64>,
    },
    /// Give the element the custom geometry `path`, its points as they were left, and the frame
    /// `frame` that bounds it, stated in its parent's space as its `a:xfrm` is; the path is
    /// stated in EMU in that frame's box.
    Points {
        key: NodeKey,
        frame: ElementFrame,
        path: EditPath,
    },
    /// Move the connector's end `end` to `to`.
    Connect { key: NodeKey, end: End, to: Attach },
    /// Replace the characters `range` of the element's words, or of its table cell `cell`
    /// (row, grid column), with `text`: a `\n` in it starts a paragraph, a `\u{b}` breaks the
    /// line. `steps` is there for text an input method composed, with the texts the
    /// composition showed on its way: the steps of the history the edit is ([`Steps`]). Typed
    /// text and keys have none and follow the rules of a typed run.
    Replace {
        key: NodeKey,
        cell: Option<(usize, usize)>,
        range: TextSpan,
        text: String,
        steps: Option<Steps>,
    },
    /// Put a row under the cell `below` (row, grid column) of the table and the caret into its
    /// first cell: Tab in the table's last cell.
    AddRow {
        table: NodeKey,
        below: (usize, usize),
    },
    /// Move the line `line` of the grid of the table to `to` px from the edge its first row or
    /// its first column is at: a line between two rows or two columns, or an edge of the table.
    MoveLine {
        table: NodeKey,
        line: TableLine,
        to: f64,
    },
    /// Make the grid column `column` of the table `width` px wide: the room the words of its
    /// cells take with none of their lines broken.
    FitColumn {
        table: NodeKey,
        column: usize,
        width: f64,
    },
    /// Mirror the elements, each across its own centre.
    Flip { keys: Vec<NodeKey>, flip: Flip },
    /// Put the elements into a layout container at `to`, in the order the selection holds
    /// them: a drop in a layout, or an arrow key that swaps a layout item with its neighbour.
    Place { keys: Vec<NodeKey>, to: Place },
    /// Take the elements out of their layout and place them free on the slide, each moved by
    /// `(dx, dy)` slide px from where it is drawn.
    Free {
        keys: Vec<NodeKey>,
        dx: f64,
        dy: f64,
    },
    /// Insert what the caller is dragging in ([`EditState::start_insert`]): into a layout
    /// container at `to`, or free with its top left at the slide point `at` where `to` is none.
    Insert { at: (f64, f64), to: Option<Place> },
    /// Draw what the caller armed ([`EditState::start_draw`]) over the box from the slide point
    /// `from` to the slide point `to` (its corners in either order, ⇧ held making it square),
    /// or at `from` in its own default size where `to` is none: a press released where it was.
    Draw {
        from: (f64, f64),
        to: Option<(f64, f64)>,
    },
    /// A plain press on the run `range` of text the document computes, let go where it was, in
    /// the element's words or in those of its table cell `cell` (row, grid column): what the
    /// owner opens the run's own values with.
    PressComputed {
        key: NodeKey,
        cell: Option<(usize, usize)>,
        range: TextSpan,
    },
    /// Draw the line the caller armed ([`EditState::start_line`]) from one place to another, or
    /// from the slide point pressed in its own default size where `to` is none: a press released
    /// where it was.
    DrawLine { from: Attach, to: Option<Attach> },
    /// Insert the path drawn with the tool armed ([`EditState::start_path`]): stated in EMU in the
    /// box of `frame`.
    DrawPath { frame: ElementFrame, path: EditPath },
    /// The place of the picture the caller asked for ([`EditState::start_pick`]): fractions of
    /// the whole picture's width and height from its top left.
    Pick { key: NodeKey, at: (f64, f64) },
    /// Give the picture the frame `frame`, stated in its parent's space as its `a:xfrm` is, and
    /// the crop `src`: what a drag of crop mode left ([`EditState::start_crop`]). The owner
    /// answers each with [`EditState::settle_crop`].
    Crop {
        key: NodeKey,
        frame: ElementFrame,
        src: CropRect,
    },
    /// A double press on the run `range` of text the words edited receive from a document
    /// variable or a data read: what the owner opens the run's value with.
    OpenLinked {
        key: NodeKey,
        cell: Option<(usize, usize)>,
        range: TextSpan,
    },
}

impl Intent {
    /// Takes `next`, asked after it by a key held down, into itself when it does more of the
    /// same to the same elements: one edit moves, sizes or turns them the whole way. Whether it
    /// did.
    pub(crate) fn runs_on(&mut self, next: &Intent) -> bool {
        match (self, next) {
            (
                Intent::Move { keys, dx, dy },
                Intent::Move {
                    keys: on,
                    dx: x,
                    dy: y,
                },
            ) if keys == on => {
                *dx += x;
                *dy += y;
                true
            }
            (
                Intent::Scale { keys, x, y },
                Intent::Scale {
                    keys: on,
                    x: wide,
                    y: high,
                },
            ) if keys == on => {
                *x *= wide;
                *y *= high;
                true
            }
            (Intent::Turn { keys, by }, Intent::Turn { keys: on, by: more }) if keys == on => {
                *by += more;
                true
            }
            _ => false,
        }
    }
}

/// How far, in screen points, a press of a draw armed may move and still be a click, which
/// draws in the default size.
pub const DRAW_CLICK: f64 = 3.0;

/// Which way a flip mirrors an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flip {
    /// Left for right, across the vertical line through its centre (`flipH`).
    Horizontal,
    /// Top for bottom, across the horizontal line through its centre (`flipV`).
    Vertical,
}

/// The words being edited: the element's, or those of its table cell `cell` (row, grid
/// column).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Editing {
    pub key: NodeKey,
    pub cell: Option<(usize, usize)>,
}

/// Where a connector's dragged end is left.
#[derive(Clone, Debug, PartialEq)]
pub enum Attach {
    /// On the connection site `index` of the element `key`.
    Site { key: NodeKey, index: usize },
    /// Free, at this slide point.
    Point { x: f64, y: f64 },
}

/// Edit mode's state: the elements selected, the words being edited, the drag in progress,
/// and the edits of words asked for whose build has not come back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditState {
    /// The elements selected, in the order they were selected, or the one layout selected
    /// alone ([`EditState::press_layout`]).
    pub selected: Vec<NodeKey>,
    /// The words being edited: always those of one of `selected`.
    pub editing: Option<Words>,
    /// The cells chosen of the one table selected, read by [`EditState::cells_chosen`]: they are
    /// chosen no more once words are edited or anything else is selected.
    pub cells: Option<Cells>,
    /// The points being edited of the one element selected ([`EditState::start_points`]).
    pub points: Option<Points>,
    pub drag: Option<Drag>,
    /// The edits of words asked for and not settled.
    pub unsettled: UnsettledEdits,
    /// How far the next arrow press moves the selection.
    pub nudge: Nudge,
    /// The linked text of the slide shown, which its owner names after each build: the caret
    /// steps over each run as one piece and the overlay marks it.
    pub linked: Vec<LinkedText>,
    /// Whether the input method is asked by the next frame to end what it composes: the owner
    /// kept the letters composed so far for later, and what is composed on is not theirs.
    pub end_composition: bool,
    /// The runs of the slide shown a build changed with no edit of their words, which their owner
    /// names after that build and takes away once they were outlined long enough.
    pub changed: Vec<ChangedText>,
    /// Whether the marks of linked and changed text are left undrawn (「연결된 글자 표시」 off),
    /// which its owner names. The caret, a press and a deletion treat the runs the same.
    pub unmarked: bool,
    /// The run of text the document computes the press in progress is on, which its release hands
    /// back ([`Intent::PressComputed`]).
    pub pressed: Option<PressedText>,
    /// The place of a table's grid the last press landed on, of a cell over several the one of
    /// them under the pointer: where the cells a drag chooses begin.
    pub pressed_place: Option<(usize, usize)>,
    /// The slide point under the pointer, as the slide was last drawn; none while it is elsewhere
    /// or drags. The linked text under it shows its label.
    pub pointer: Option<(f64, f64)>,
    /// Whether a draw is armed: the next press starts drawing what the caller inserts
    /// ([`EditState::start_draw`]) instead of selecting.
    pub armed: bool,
    /// The preset of the connector the draw armed draws ([`EditState::start_line`]), its ends on
    /// the connection sites near them; none for a draw of a box.
    pub line: Option<String>,
    /// The path being drawn, while a tool drawing one is armed ([`EditState::start_path`]).
    pub drawing: Option<Drawing>,
    /// The picture a place is asked of ([`EditState::start_pick`]): the next press answers it
    /// instead of selecting, while that picture alone is selected.
    pub picking: Option<NodeKey>,
    /// The pictures crop mode was started on ([`EditState::start_crop`]), the one it is on last:
    /// each is kept past the mode's end until the build holds what it left.
    pub cropping: Vec<Cropping>,
    /// Whether the canvas takes the keyboard at its next draw: a mode Escape ends (a draw
    /// armed, a place asked for, crop mode, point editing) was started by a press outside the
    /// canvas, which took the keyboard from it.
    pub takes_keys: bool,
    /// What the owner asked for outside a pointer or a key ([`EditState::ask`]), answered at
    /// the next draw.
    pub asked: Option<Asked>,
    /// A picture drawn from other pixels than its build's ([`EditState::retouch`]).
    pub retouched: Option<Retouched>,
    /// Elements another drawing stands in for ([`EditState::draw_instead`]).
    pub stand_in: Option<StandIn>,
    /// The elements of the slide shown that stand locked, which its owner names after each
    /// build: text typed over one of them selected writes nothing, as PowerPoint 16.114 writes
    /// nothing typed over a shape it locked (measured).
    pub locked: Vec<NodeKey>,
    /// The grid moves, resizes and arrow presses snap to while the deck's view properties turn
    /// snapping on, which its owner names ([`Grid`]); none while snapping is off.
    pub grid: Option<Grid>,
    /// The unit the lengths of layouts, their items, gaps and paddings are dragged in, which its
    /// owner names; none leaves them where the pointer is.
    pub measure: Option<Measure>,
    /// The drawing guides drawn over the slide, which its owner names: a press on one where no
    /// element is drags it.
    pub guides: Vec<Guide>,
    /// Screen points a slide px, as the slide was last drawn.
    pub scale: f64,
    /// Whether a move is pulled onto the edges and middles of the other elements and of the
    /// slide (「스마트 가이드」), which its owner names.
    pub smart: bool,
    /// The slide's size in slide px, as it was last drawn.
    pub size: (f64, f64),
    /// A drop released while the page's layout was of another build than the one drawn
    /// (`Answers::layout_waits`): the drag is kept and the release taken again once the layout
    /// of the build drawn is given ([`EditState::release_held`]).
    pub held_release: Option<HeldRelease>,
}

/// A release of the pointer kept for the layout of the build drawn: where, at what scale and
/// with which modifiers held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldRelease {
    pub at: (f64, f64),
    pub scale: f64,
    pub modifiers: Modifiers,
}

/// A picture drawn from other pixels than its build's while the owner edits its corrections:
/// the element and the pixels each of its pictures is drawn from, scaled to the picture's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Retouched {
    pub key: NodeKey,
    pub image: ImageData,
}

/// Every [`Intent::Replace`] asked for and not settled ([`EditState::settle`]), oldest first.
/// The first is handed out once `sent`; each later one waits until the one before it settles,
/// so its range is a place of the words the owner's build holds by then. The canvas draws them
/// all over the slide until they settle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnsettledEdits {
    queue: VecDeque<Waiting>,
    /// Whether the oldest of `queue` has been handed out.
    sent: bool,
}

/// The most edits of words that wait for the ones before them to settle: past it a typed
/// letter, a key or a commit asks for nothing and is not drawn. An owner that settles every
/// edit it is handed never has more than the few typed while one is being built.
pub const UNSETTLED_LIMIT: usize = 256;

/// An edit of words asked for and not settled: what [`Intent::Replace`] asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsettled {
    pub key: NodeKey,
    pub cell: Option<(usize, usize)>,
    pub range: TextSpan,
    pub text: String,
    pub steps: Option<Steps>,
}

/// How the owner of the deck answered an edit it was handed: the oldest [`Intent::Replace`]
/// ([`EditState::settle`]) or an [`Intent::Crop`] ([`EditState::settle_crop`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled {
    /// The edit is made and the build holding it is the one the canvas is now given.
    Built,
    /// The edit was refused: nothing was written.
    Refused,
}

impl EditState {
    /// Draws the pictures of the element `key` from `image` until [`EditState::end_retouch`]:
    /// what the owner shows while a picture's corrections are dragged, and after it lets one
    /// go until the build holds the picture computed. Only the box the element reaches is drawn
    /// again; nothing is asked of the deck's owner.
    pub fn retouch(&mut self, key: NodeKey, image: ImageData) {
        self.retouched = Some(Retouched { key, image });
    }

    /// Draws the element's pictures from the build again; whether a retouch was shown.
    pub fn end_retouch(&mut self) -> bool {
        self.retouched.take().is_some()
    }

    /// Settles the oldest edit of words handed out, as the owner of the deck answered it, and
    /// hands back the next one waiting, if any. The owner calls this once for every
    /// [`Intent::Replace`] it is handed, in the order handed: with [`Settled::Built`] in the
    /// frame whose drawing holds the edit's build (before the canvas is shown, so its words
    /// are not drawn twice), or with [`Settled::Refused`] when it refused the edit. A refused
    /// edit is no longer drawn: what was selected before it is selected again, and the edits
    /// typed after it, the caret and the selection go back to where they stand without it.
    pub fn settle(&mut self, settled: Settled) -> Option<Intent> {
        if self.unsettled.sent
            && let Some(done) = self.unsettled.queue.pop_front()
        {
            self.unsettled.sent = false;
            if settled == Settled::Refused {
                self.refused(&done);
            } else if let Some(words) = &mut self.editing
                && words.bare
                && words.key == done.edit.key
            {
                // The build holds the edit: the shape states its words now.
                words.bare = false;
            }
        }
        self.next_edit()
    }

    /// The oldest edit of words not handed out yet, as the intent that asks for it, once no
    /// edit handed out waits to settle. The canvas hands it out in its output too, so an owner
    /// that settles between frames needs no call of this.
    pub fn next_edit(&mut self) -> Option<Intent> {
        if self.unsettled.sent {
            return None;
        }
        let head = &self.unsettled.queue.front()?.edit;
        self.unsettled.sent = true;
        Some(Intent::Replace {
            key: head.key.clone(),
            cell: head.cell,
            range: head.range,
            text: head.text.clone(),
            steps: head.steps.clone(),
        })
    }

    /// Gives each element the state names the key `renamed` answers for it, and leaves the ones it
    /// answers none for: what the owner does once a build that names a page's elements by other
    /// keys drew the same elements in the same places, so the selection, the words being edited,
    /// the edits waiting to settle and a drag go on with them.
    pub fn rename(&mut self, renamed: impl Fn(&NodeKey) -> Option<NodeKey>) {
        let rename = |key: &mut NodeKey| {
            if let Some(to) = renamed(key) {
                *key = to;
            }
        };
        self.selected.iter_mut().for_each(rename);
        self.locked.iter_mut().for_each(rename);
        if let Some(words) = &mut self.editing {
            rename(&mut words.key);
        }
        if let Some(cells) = &mut self.cells {
            rename(&mut cells.table);
        }
        for waiting in &mut self.unsettled.queue {
            rename(&mut waiting.edit.key);
        }
        for text in &mut self.linked {
            rename(&mut text.key);
        }
        for text in &mut self.changed {
            rename(&mut text.key);
        }
        if let Some(text) = &mut self.pressed {
            rename(&mut text.key);
        }
        if let Some(picture) = &mut self.retouched {
            rename(&mut picture.key);
        }
        if let Some(key) = &mut self.picking {
            rename(key);
        }
        for picture in &mut self.cropping {
            rename(&mut picture.key);
        }
        if let Some(points) = &mut self.points {
            rename(&mut points.key);
        }
        match &mut self.drag {
            Some(Drag::Move { keys, still, .. }) => {
                keys.iter_mut().for_each(rename);
                match still {
                    Still::Nothing | Still::Presses(None) => {}
                    Still::TakesOut(key) => rename(key),
                    Still::Presses(Some(target)) => {
                        rename(&mut target.key);
                        rename(&mut target.top);
                    }
                }
            }
            Some(Drag::Marquee { kept, .. }) => kept.iter_mut().for_each(rename),
            Some(
                Drag::Resize { key, .. }
                | Drag::Span { key, .. }
                | Drag::Rotate { key, .. }
                | Drag::Adjust { key, .. }
                | Drag::Warp { key, .. }
                | Drag::End { key, .. }
                | Drag::Crop { key, .. }
                | Drag::Gap { layout: key, .. }
                | Drag::Padding { layout: key, .. }
                | Drag::Border { layout: key, .. }
                | Drag::GridLine { table: key, .. },
            ) => rename(key),
            Some(
                Drag::Words
                | Drag::Computed { .. }
                | Drag::Points { .. }
                | Drag::Cells { .. }
                | Drag::Spot(_)
                | Drag::Insert
                | Drag::Draw { .. }
                | Drag::Line { .. }
                | Drag::Guide { .. },
            )
            | None => {}
        }
    }

    /// Whether every edit of words asked for has settled and nothing is composing: the owner
    /// applies an undo, a redo or an agent's edit only then, after
    /// [`EditState::interrupt`], so it lands after the typed words it follows.
    #[must_use]
    pub fn settled(&self) -> bool {
        self.unsettled.queue.is_empty()
            && self
                .editing
                .as_ref()
                .is_none_or(|w| w.composition.is_none())
    }

    /// The edits of words asked for and not settled, oldest first: what the canvas draws over
    /// the slide's drawing until they settle.
    pub fn unsettled(&self) -> impl Iterator<Item = &Unsettled> {
        self.unsettled.queue.iter().map(|waiting| &waiting.edit)
    }

    /// The elements the person holds at this moment, each once: those a drag moves, sizes,
    /// turns, adjusts or crops, or moves a point, a gap or a line of, the one an input method
    /// composes in, and those whose edits of words are not settled. An element that is only
    /// selected is not held.
    #[must_use]
    pub fn in_hand(&self) -> Vec<NodeKey> {
        let dragged: &[NodeKey] = match &self.drag {
            Some(Drag::Move { keys, .. }) => keys,
            Some(
                Drag::Resize { key, .. }
                | Drag::Span { key, .. }
                | Drag::Rotate { key, .. }
                | Drag::Adjust { key, .. }
                | Drag::Warp { key, .. }
                | Drag::End { key, .. }
                | Drag::Crop { key, .. }
                | Drag::Gap { layout: key, .. }
                | Drag::Padding { layout: key, .. }
                | Drag::Border { layout: key, .. }
                | Drag::GridLine { table: key, .. },
            ) => slice::from_ref(key),
            Some(Drag::Points { .. }) => {
                let points = self.points.as_ref();
                points.map_or(&[], |points| slice::from_ref(&points.key))
            }
            Some(
                Drag::Marquee { .. }
                | Drag::Words
                | Drag::Computed { .. }
                | Drag::Cells { .. }
                | Drag::Spot(_)
                | Drag::Insert
                | Drag::Draw { .. }
                | Drag::Line { .. }
                | Drag::Guide { .. },
            )
            | None => &[],
        };
        let composed = self
            .editing
            .as_ref()
            .filter(|words| words.composition.is_some())
            .map(|words| &words.key);
        let mut held: Vec<NodeKey> = Vec::new();
        for key in dragged
            .iter()
            .chain(composed)
            .chain(self.unsettled().map(|edit| &edit.key))
        {
            if !held.contains(key) {
                held.push(key.clone());
            }
        }
        held
    }

    /// Ends a composition the owner ends from outside the input method (an undo, a redo, an
    /// agent's edit) the way `trigger` ends it ([`Words::end`]), and hands back the edit to make
    /// before its own, when one can be handed out now.
    pub fn interrupt(&mut self, trigger: Trigger) -> Option<Intent> {
        let ended = self.editing.as_mut().and_then(|w| w.end(trigger));
        self.queued(ended.into_iter().collect()).into_iter().next()
    }

    /// The deletion an input method asked for around the caret that nothing followed in its
    /// frame, as the edit it then is ([`Words::event`]): the canvas asks once it has read the
    /// frame's events, and an owner that hands events over itself asks after the last of a
    /// frame.
    pub fn settle_around(&mut self) -> Vec<Intent> {
        let alone = self.editing.as_mut().and_then(Words::settle_around);
        self.queued(alone.into_iter().collect())
    }

    /// `intents` with each [`Intent::Replace`] taken into the edits waiting to settle, and
    /// handed back in its place only when it is the next to hand out.
    pub(crate) fn queued(&mut self, intents: Vec<Intent>) -> Vec<Intent> {
        let words = self.editing.as_mut();
        let mut before = words
            .map(Words::take_before)
            .unwrap_or_default()
            .into_iter();
        let mut dropped: Option<Selected> = None;
        let mut out = Vec::with_capacity(intents.len());
        for intent in intents {
            match intent {
                Intent::Replace {
                    key,
                    cell,
                    range,
                    text,
                    steps,
                } => {
                    let words = self.editing.as_ref();
                    let before = words
                        .filter(|w| w.key == key && w.cell == cell)
                        .and_then(|_| before.find(|(replaced, _)| *replaced == range))
                        .map(|(_, selected)| selected);
                    if self.unsettled.queue.len() >= UNSETTLED_LIMIT {
                        dropped = dropped.or(before);
                        continue;
                    }
                    let edit = Unsettled {
                        key,
                        cell,
                        range,
                        text,
                        steps,
                    };
                    self.unsettled.queue.push_back(Waiting { edit, before });
                    out.extend(self.next_edit());
                }
                other => out.push(other),
            }
        }
        // The edits past the limit are not made: what was selected before the first of them is.
        if let (Some(words), Some(selected)) = (&mut self.editing, dropped) {
            words.select_again(selected);
        }
        out
    }

    /// What the canvas holds of the edits after `done`, a refused edit, put back to where they
    /// stand without it: the waiting edits of the same words, and the caret and selection.
    fn refused(&mut self, done: &Waiting) {
        let same = |key: &NodeKey, cell: Option<(usize, usize)>| {
            key == &done.edit.key && cell == done.edit.cell
        };
        let mut back = TakenBack::new(done);
        for waiting in &mut self.unsettled.queue {
            if same(&waiting.edit.key, waiting.edit.cell) {
                back.put_back(waiting);
            }
        }
        if let Some(words) = self.editing.as_mut().filter(|w| same(&w.key, w.cell)) {
            words.select_again(back.selected(words.selected()));
        }
    }

    /// A press at the slide point `at`, with `modifiers` held. `target` is the element the
    /// press landed on (`Answers::target`) and `handle` the handle of the one element selected
    /// under the point.
    ///
    /// A press inside the words being edited places the caret there (⇧ extends the selection)
    /// and starts selecting; on text the document computes it leaves the caret where it is, and
    /// enters no words, and its release hands the run back ([`Intent::PressComputed`]). Any
    /// other press leaves them first. A press on a handle starts
    /// dragging it. A ⇧ or ⌘ press on an element adds it to the selection or takes it out; on
    /// nothing it starts a rectangle that adds to the selection. A plain press on one of an
    /// element's drawn characters, or anywhere in a cell of a table, selects the element and
    /// enters its words with the caret there; on a selected element it starts moving every
    /// selected element; on another element it selects that one alone and starts moving it; on
    /// nothing it clears the selection and starts a rectangle. The element a press takes is the
    /// group a member is drawn in, until that group or one of its members is selected. A plain
    /// press on nothing inside a layout's frame selects the layout in place of clearing the
    /// selection. A plain press inside the frame of the layout selected starts moving it, and
    /// does what it does elsewhere only once it is released where it was
    /// ([`EditState::released`]).
    ///
    /// In a table a ⇧ press on another cell than the one the caret is in chooses the cells
    /// between them, and so does a drag that reaches another cell ([`EditState::drag_text`]). A
    /// plain press beside a table, selected or not, chooses the row or the column there, and one
    /// at the start of a cell selects all of its words ([`Answers::table_spot`], read at the
    /// scale the page is drawn at, [`EditState::scale`]).
    pub fn press(
        &mut self,
        slide: &dyn Answers,
        target: Option<Target>,
        at: (f64, f64),
        handle: Option<Handle>,
        modifiers: Modifiers,
    ) -> Vec<Intent> {
        let chosen = self.cells_chosen().is_some();
        self.pressed = None;
        let table = target.as_ref().and_then(|t| slide.element(&t.key));
        self.pressed_place = table.and_then(|e| e.place_near(point(at)));
        let mut out = self.press_at(slide, target, at, handle, modifiers);
        let told = |i: &Intent| matches!(i, Intent::Select(_) | Intent::Text(Some(_)));
        if chosen && self.cells.is_none() && !out.iter().any(told) {
            out.push(Intent::Cells(None));
        }
        self.queued(out)
    }

    /// The press at the slide point `at` that [`EditState::press`] took was the `clicks`-th of a
    /// multiple click: in the words edited the second selects the word under it and any further
    /// one the paragraph, and the second on a line of a table's columns asks the column in front
    /// of it to fit its words.
    pub fn press_again(
        &mut self,
        slide: &dyn Answers,
        at: (f64, f64),
        clicks: u32,
    ) -> Option<Intent> {
        match &self.drag {
            Some(Drag::Words) => {
                self.read_word(slide, at, clicks);
                None
            }
            Some(Drag::GridLine {
                table,
                line: TableLine::Column { line, .. },
                ..
            }) if clicks == 2 => {
                let fitted = fitted(slide, table, *line);
                self.drag = None;
                fitted
            }
            _ => None,
        }
    }

    /// [`EditState::press`], every intent handed back as it is asked for.
    fn press_at(
        &mut self,
        slide: &dyn Answers,
        target: Option<Target>,
        at: (f64, f64),
        handle: Option<Handle>,
        modifiers: Modifiers,
    ) -> Vec<Intent> {
        let mut out = Vec::new();
        // A place asked for is answered by the next press wherever it lands, and the selection
        // stays: on the picture with the place, elsewhere with none (PowerPoint 16.114's
        // 「투명한 색 설정」, measured).
        let asked = self.picks();
        if let Some(key) = self.picking.take().filter(|_| asked) {
            let place = slide.element(&key).and_then(|e| e.picture_place(point(at)));
            out.extend(place.map(|at| Intent::Pick { key, at }));
            return out;
        }
        // In crop mode a press on the picture or on one of its handles drags the crop; any other
        // ends the mode and is taken as outside it (PowerPoint 16.114, measured).
        if self.crops() {
            if let Some(drag) = self.crop_press(slide, at, handle) {
                self.drag = Some(drag);
                return out;
            }
            self.stop_crop();
        }
        // While points are edited a press on the path is theirs, whatever else is under it; one
        // beside it ends the mode and goes on as any other press.
        if self.points_press(at) {
            return out;
        }
        // ⇧ and ⌘ change nothing of a press on a table's line; any other spot takes a plain
        // press alone.
        let plain = !modifiers.shift && !modifiers.command;
        let free = handle.is_none() && !self.armed;
        let spot = free.then(|| self.table_spot(slide, at, self.scale));
        let mut target = target;
        match spot.flatten() {
            Some((table, TableSpot::Frame)) => {
                target = Some(Target {
                    key: table.clone(),
                    top: table,
                    glyph: false,
                    cell: None,
                });
            }
            Some((table, TableSpot::Line(line))) => return self.press_line(&table, line, at),
            Some((table, spot)) if plain => return self.press_spot(slide, &table, spot),
            _ => {}
        }
        // A press on a drawing guide, where no element and no handle is, drags the guide.
        if target.is_none()
            && handle.is_none()
            && !self.armed
            && let Some(index) = self.guide_at(at)
        {
            self.drag = Some(Drag::Guide { index, from: at });
            return out;
        }
        // A draw armed takes the press wherever it lands: the words being edited are left and
        // the selection kept until the drawn element replaces it.
        if self.armed {
            out.extend(self.leave_words());
            self.drag = Some(match self.line {
                Some(_) => Drag::Line { from: at },
                None => Drag::Draw { from: at },
            });
            return out;
        }
        if modifiers.shift
            && handle.is_none()
            && let Some(extended) = target.as_ref().and_then(|t| self.press_extends(slide, t))
        {
            return extended;
        }
        self.cells = None;
        // A table being edited keeps its handles, which take the press before its words.
        if handle.is_none()
            && let Some(words) = &mut self.editing
            && inside_element(slide, &words.key, at)
        {
            // Another cell of the table being edited takes the caret.
            let cell = match &target {
                Some(t) if t.key == words.key && t.cell.is_some() => t.cell,
                _ => words.cell,
            };
            if let Some(body) = slide.body(&words.key, cell) {
                // The words are drawn with their composition, so the place hit is a place
                // of the words once it is committed.
                let pos = body.hit(point(at));
                out.extend(words.end(Trigger::Click));
                if !modifiers.shift
                    && cell == words.cell
                    && let Some(run) =
                        linked::computed_at(&self.linked, slide, &words.key, cell, at)
                {
                    self.pressed = (!modifiers.command).then(|| PressedText {
                        key: words.key.clone(),
                        cell,
                        range: run,
                    });
                    self.drag = Some(Drag::Computed { run });
                    return out;
                }
                if cell == words.cell {
                    // A click inside linked text puts the caret at its nearer edge.
                    let spans = linked::spans_of(&self.linked, &words.key, cell, Some(body.body()));
                    words.place(linked::out_of(&spans, pos, None), modifiers.shift);
                } else {
                    *words = Words::at(words.key.clone(), cell, pos);
                    out.push(Intent::Text(Some(words.editing())));
                }
                self.drag = Some(Drag::Words);
            }
            return out;
        }
        out.extend(self.leave_words());
        if let ([key], Some(handle)) = (self.selected.as_slice(), handle) {
            let key = key.clone();
            self.drag = gripped(key, handle, at);
            return out;
        }
        if !(modifiers.shift || modifiers.command)
            && let Some(drag) = self.layout_dragged(slide, target.as_ref(), at)
        {
            self.drag = Some(drag);
            return out;
        }
        out.extend(self.pressed_on(slide, target, at, modifiers));
        out
    }

    /// What a press takes where no handle, no words being edited and no layout to move are: the
    /// element `target`, or a rectangle.
    fn pressed_on(
        &mut self,
        slide: &dyn Answers,
        target: Option<Target>,
        at: (f64, f64),
        modifiers: Modifiers,
    ) -> Vec<Intent> {
        let mut out = Vec::new();
        let toggle = modifiers.shift || modifiers.command;
        let before = self.selected.clone();
        let hit = target.map(|t| self.level(slide.boxes(), t));
        match (hit, toggle) {
            // ⌘ or ⇧ on an element already selected: a drag moves the whole selection with it,
            // and only a release without a move takes it out of the selection (PowerPoint
            // 16.114, A and B selected: a ⌘ or ⇧ drag of A moved both and kept both selected; a
            // ⌘ or ⇧ click on A left B alone selected).
            (Some((key, ..)), true) => match self.selected.contains(&key) {
                true => {
                    self.drag = Some(Drag::Move {
                        keys: movable(slide, &self.selected),
                        from: at,
                        still: Still::TakesOut(key),
                    });
                }
                false => {
                    self.selected = self.elements_only(slide);
                    join(slide.boxes(), &mut self.selected, key);
                    self.drag = Some(Drag::Move {
                        keys: movable(slide, &self.selected),
                        from: at,
                        still: Still::Nothing,
                    });
                }
            },
            (None, true) => {
                self.drag = Some(Drag::Marquee {
                    from: at,
                    kept: self.selected.clone(),
                });
            }
            (Some((key, glyph, cell)), false) => {
                // A cell of a table is entered by a press anywhere in it; text the document
                // computes takes no caret.
                let computed = linked::computed_at(&self.linked, slide, &key, cell, at);
                let enters = (glyph || cell.is_some()) && computed.is_none();
                self.pressed = computed.map(|range| PressedText {
                    key: key.clone(),
                    cell,
                    range,
                });
                match slide
                    .body(&key, cell)
                    .filter(|_| enters && writable(slide, &key))
                {
                    Some(body) => {
                        self.selected = vec![key.clone()];
                        self.editing = Some(Words::at(key, cell, body.hit(point(at))));
                        self.drag = Some(Drag::Words);
                    }
                    None => {
                        if !self.selected.contains(&key) {
                            self.selected = vec![key];
                        }
                        self.drag = Some(Drag::Move {
                            keys: movable(slide, &self.selected),
                            from: at,
                            still: Still::Nothing,
                        });
                    }
                }
            }
            (None, false) => {
                self.selected = self.layout_under(slide, at);
                self.drag = Some(Drag::Marquee {
                    from: at,
                    kept: Vec::new(),
                });
            }
        }
        if self.selected != before {
            out.push(Intent::Select(self.selected.clone()));
        }
        if let Some(words) = &self.editing {
            out.push(Intent::Text(Some(words.editing())));
        }
        out
    }

    /// A press at the page point `at` on the handle `handle` of `key`, one of several elements
    /// selected: the drag it starts changes all of them ([`Intent::ResizeAll`],
    /// [`Intent::Turn`]).
    pub(crate) fn press_one(
        &mut self,
        key: NodeKey,
        handle: Handle,
        at: (f64, f64),
    ) -> Vec<Intent> {
        self.pressed = None;
        self.cells = None;
        let out = self.leave_words();
        self.drag = gripped(key, handle, at);
        self.queued(out)
    }

    /// The group every selected element is a member of, drawn on the page itself; `None` for no
    /// selection, for one that holds an element of the page itself or members of two groups, and
    /// for a group locked against selection.
    pub(crate) fn members_group(&self, slide: &dyn Answers) -> Option<NodeKey> {
        let boxes = slide.boxes();
        let top = top_of(boxes, self.selected.first()?)?;
        let members = self
            .selected
            .iter()
            .all(|k| k != top && top_of(boxes, k) == Some(top));
        let group = slide
            .element(top)
            .is_some_and(|g| g.kind == ElementKind::Group && !g.locks.no_select);
        (members && group).then(|| top.clone())
    }

    /// A press at the page point `at` on `hold` of the frame of the group the selected members
    /// are drawn in ([`crate::GroupFrame`]): the group is selected in their place and dragged.
    pub(crate) fn press_frame(
        &mut self,
        slide: &dyn Answers,
        group: NodeKey,
        hold: FrameHold,
        at: (f64, f64),
    ) -> Vec<Intent> {
        self.pressed = None;
        self.cells = None;
        let mut out = self.leave_words();
        out.extend(self.select(vec![group.clone()]));
        self.drag = match hold {
            FrameHold::Handle(handle) => gripped(group, handle, at),
            FrameHold::Line => Some(Drag::Move {
                keys: movable(slide, &self.selected),
                from: at,
                still: Still::Nothing,
            }),
        };
        self.queued(out)
    }

    /// The flip of the selected elements, as the command that mirrors them asks it; `None`
    /// when none may be flipped. PowerPoint 16.114 offers neither flip while every selected
    /// shape is locked against rotation (`noRot`, the one lock that takes flipping away), and
    /// flips them all, the locked ones included, once one selected shape is not. Elements
    /// holding content kept as written are only moved and resized, so they are left out.
    #[must_use]
    pub fn flip(&self, slide: &dyn Answers, flip: Flip) -> Option<Intent> {
        let keys: Vec<NodeKey> = self
            .selected
            .iter()
            .filter(|k| !slide.seen_through(k))
            .filter(|k| slide.element(k).is_none_or(|e| !e.preserved))
            .cloned()
            .collect();
        let free = keys.iter().any(|k| !locks(slide, k).no_rot);
        free.then_some(Intent::Flip { keys, flip })
    }

    /// Starts dragging in something the caller inserts, such as a shape or a component from a
    /// gallery: until it is released over the slide ([`EditState::release`], handing back
    /// [`Intent::Insert`]) or Escape is pressed, the canvas shows where it would go.
    pub fn start_insert(&mut self) {
        self.drag = Some(Drag::Insert);
    }

    /// Arms a draw of something the caller inserts, such as a shape of the gallery or a text
    /// box: the next press on the slide starts it, a drag sizes it and its release hands back
    /// [`Intent::Draw`]. Escape, or [`EditState::stop_draw`], disarms it.
    pub fn start_draw(&mut self) {
        self.picking = None;
        self.stop_crop();
        self.end_points();
        self.armed = true;
        self.line = None;
        self.drawing = None;
        self.takes_keys = true;
    }

    /// Arms a draw of a connector of the preset `preset`, as [`EditState::start_draw`] arms one of a
    /// box: a press starts it
    /// and its release hands back [`Intent::DrawLine`], each end on the connection site near it.
    /// The sites of the element under the pointer are drawn.
    pub fn start_line(&mut self, preset: &str) {
        self.start_draw();
        self.line = Some(preset.to_string());
    }

    /// Disarms a draw armed and drops one in progress.
    pub fn stop_draw(&mut self) {
        self.armed = false;
        self.drawing = None;
        if matches!(self.drag, Some(Drag::Draw { .. } | Drag::Line { .. })) {
            self.drag = None;
        }
    }

    /// Asks for a place of the picture selected: the next press on it hands back
    /// [`Intent::Pick`] and selects nothing. A press elsewhere, Escape or another selection
    /// ends the question. Asks nothing unless one element is selected.
    pub fn start_pick(&mut self) {
        self.stop_draw();
        self.stop_crop();
        self.end_points();
        self.picking = match self.selected.as_slice() {
            [key] => Some(key.clone()),
            _ => None,
        };
        self.takes_keys |= self.picking.is_some();
    }

    /// Whether the next press answers the place asked for ([`EditState::start_pick`]).
    #[must_use]
    pub fn picks(&self) -> bool {
        self.picking.is_some() && self.selected.iter().eq(&self.picking)
    }

    /// The element a press on `t` takes, whether the press is on its drawn characters and the
    /// table cell it is in: the outermost group a member is drawn in, unless that group or one
    /// of its members is selected.
    fn level(&self, boxes: &[ElementBox], t: Target) -> (NodeKey, bool, Option<(usize, usize)>) {
        if t.key == t.top {
            return (t.key, t.glyph, t.cell);
        }
        let inside = self
            .selected
            .iter()
            .any(|k| k == &t.top || top_of(boxes, k) == Some(&t.top));
        match inside {
            true => (t.key, t.glyph, t.cell),
            false => (t.top, false, None),
        }
    }

    /// One event while the canvas has the keyboard. `holds_text` answers whether an element
    /// draws words.
    ///
    /// Inside words, Escape leaves them and keeps the element selected; every other event is
    /// the words' ([`Words`]). In a table's cell Tab and an arrow key past the end of its words
    /// go to another cell, and while cells are chosen the keys take them further or enter one
    /// (`cells`). Outside words: an arrow key nudges the selected elements by one
    /// screen point at the scale the slide is drawn at, further while it is held ([`Nudge`]),
    /// and with the grid on on to the next line from there ([`Grid`]; a
    /// layout item selected alone trades places with its neighbour along the flow instead,
    /// [`crate::PageLayout::step`]), ⇧ and an arrow key size the selected elements a step about
    /// their centres ([`SCALE_STEP`]), ⌥← and ⌥→ turn them 15 degrees each about its own centre,
    /// Tab and ⇧Tab select the next and the previous element in drawing order (wrapping), a
    /// group before its members and no group inside it (`tab_stop`), ⌘A selects every element
    /// drawn on the slide, Enter enters the words of the one element selected, all of them
    /// selected ([`EditState::entered`]), text typed or composed is written at their end
    /// ([`EditState::typed_into`]), and Escape drops the drag in progress, or with none selects
    /// the innermost layout that holds everything selected, or clears the selection where none
    /// does.
    pub fn event(
        &mut self,
        event: &Event,
        slide: &dyn Answers,
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Vec<Intent> {
        if self.drawing.is_some() {
            return self.path_event(event).into_iter().collect();
        }
        let out = self.took(event, slide, holds_text);
        self.queued(out)
    }

    /// The words Enter enters: those of the one element selected when it draws words, or is a
    /// shape that states none, and they may be edited, all of them selected, so what is typed or
    /// composed next stands in their place (measured in PowerPoint 16.114 on a shape, a
    /// group's member and a table). A table's words are its cells': its first cell's, and while cells of it
    /// are chosen those of the first of them.
    pub fn entered(
        &self,
        slide: &dyn Answers,
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Option<Words> {
        let [key] = self.selected.as_slice() else {
            return None;
        };
        // A shape of the slide that records no words states none: its words are the empty
        // body its first letter starts.
        let bare = !holds_text(key)
            && slide
                .element(key)
                .is_some_and(|e| e.kind == ElementKind::Shape && e.own_part);
        if !(holds_text(key) || bare) || !writable(slide, key) {
            return None;
        }
        let cell = self
            .cells_chosen()
            .and_then(|c| slide.element(key)?.first_in(&c.range))
            .or_else(|| {
                let cells = &slide.element(key)?.cells;
                cells.first().map(|c| (c.row, c.column))
            });
        let (start, end) = slide
            .body(key, cell)
            .map(|b| (b.body().start(), b.body().end()))
            .unwrap_or_default();
        let mut words = Words::at(key.clone(), cell, end);
        words.anchor = start;
        words.bare = bare;
        Some(words)
    }

    /// The words text typed or composed outside words is written into: those [`EditState::entered`]
    /// answers, unless the element stands locked ([`EditState::locked`]) or its points are edited.
    /// The caret stands at their end with nothing selected; over cells chosen they stay selected,
    /// so the text stands in place of the words of the first of them.
    pub fn typed_into(
        &self,
        slide: &dyn Answers,
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Option<Words> {
        let mut words = self
            .entered(slide, holds_text)
            .filter(|w| self.points.is_none() && !self.locked.contains(&w.key))?;
        if self.cells_chosen().is_none() {
            words.anchor = words.cursor.pos;
        }
        Some(words)
    }

    /// [`EditState::event`], every intent handed back as it is asked for.
    fn took(
        &mut self,
        event: &Event,
        slide: &dyn Answers,
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Vec<Intent> {
        if self.points.is_some() && !self.points_event(event) {
            return Vec::new();
        }
        // Text typed, or composed, with one element selected and no words entered goes after
        // that element's words, as PowerPoint 16.114 writes a letter typed over a selected
        // shape, with or without words, a group's member or a placeholder after its last
        // character, and over a table after its first cell's; over cells chosen it stands in
        // place of the words of the first of them (measured; over a group, a picture, a
        // connector, several elements or a locked shape it writes nothing). The words are
        // entered by the edit itself: the owner is handed the one replace, and a composition
        // asks for nothing until it is committed.
        if self.editing.is_none()
            && starts_words(event)
            && let Some(words) = self.typed_into(slide, &holds_text)
        {
            self.editing = Some(words);
            self.cells = None;
        }
        if let Some(out) = self
            .cells_key(event, slide)
            .or_else(|| self.cell_key(event, slide))
        {
            return out;
        }
        if let Some(words) = &mut self.editing {
            if let Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            } = event
            {
                let mut out: Vec<Intent> = words.settle_around().into_iter().collect();
                out.extend(words.end(Trigger::Escape));
                self.editing = None;
                out.push(Intent::Text(None));
                return out;
            }
            return self.in_words(event, slide);
        }
        self.event_outside(event, slide, holds_text)
            .into_iter()
            .collect()
    }

    /// What `event` does in the words edited, as they are now drawn; nothing where they are drawn
    /// no more.
    fn in_words(&mut self, event: &Event, slide: &dyn Answers) -> Vec<Intent> {
        let Some(words) = &mut self.editing else {
            return Vec::new();
        };
        let body = slide.body(&words.key, words.cell);
        if body.is_none() && !words.bare {
            return Vec::new();
        }
        let spans = linked::spans_of(
            &self.linked,
            &words.key,
            words.cell,
            body.as_ref().map(|b| b.body()),
        );
        words.event(event, body.as_ref(), &spans)
    }

    fn event_outside(
        &mut self,
        event: &Event,
        slide: &dyn Answers,
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Option<Intent> {
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            return None;
        };
        let boxes = slide.boxes();
        match key {
            Key::Escape => {
                self.stop_crop();
                let dragging = self.drag.take().is_some();
                // Escape ends what the next press was asked for, and drops a drag, before it
                // leaves the selection.
                let asked = self.armed || self.picks();
                self.armed = false;
                self.picking = None;
                if asked {
                    return None;
                }
                if dragging {
                    return None;
                }
                let above = self.layout_above(slide);
                self.select(above)
            }
            Key::Tab => {
                let from = self
                    .selected
                    .last()
                    .and_then(|key| boxes.iter().position(|b| &b.key == key));
                let next = next_stop(slide, from, modifiers.shift)?;
                self.select(vec![next.key.clone()])
            }
            Key::A if modifiers.command => self.select(
                top_level(boxes)
                    .filter(|b| selectable(slide, b))
                    .map(|b| b.key.clone())
                    .collect(),
            ),
            Key::Enter => {
                let words = self.entered(slide, &holds_text)?;
                let editing = words.editing();
                self.editing = Some(words);
                Some(Intent::Text(Some(editing)))
            }
            // ⌥← and ⌥→ turn the selected elements a step, each about its own centre (15 degrees:
            // PowerPoint 16.114 turned two shapes 15 degrees clockwise on ⌥→ and back on ⌥←, and left one locked against rotation
            // where it was).
            Key::ArrowLeft | Key::ArrowRight if modifiers.alt => {
                let keys = turnable(slide, &self.selected);
                if keys.is_empty() {
                    return None;
                }
                let by = if *key == Key::ArrowRight {
                    TURN_STEP
                } else {
                    -TURN_STEP
                };
                Some(Intent::Turn { keys, by })
            }
            // ⇧ and an arrow key size the selected elements a step about their centres; with ⌘,
            // ⌥ or ⌃ held as well the chord is another command's.
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown
                if modifiers.shift && !modifiers.command && !modifiers.alt && !modifiers.ctrl =>
            {
                let keys = resizable(slide, &self.selected);
                if keys.is_empty() {
                    return None;
                }
                // An item of a grid covers one more or one fewer of its cells.
                if let [item] = keys.as_slice() {
                    if slide.item_waits(item) {
                        return None;
                    }
                    if slide.layout().is_some_and(|l| l.spans(item)) {
                        let axis = match key {
                            Key::ArrowLeft | Key::ArrowRight => Axis::Row,
                            _ => Axis::Column,
                        };
                        let more = matches!(key, Key::ArrowRight | Key::ArrowDown);
                        return Self::span_step(slide, item, axis, more);
                    }
                }
                let (x, y) = match key {
                    Key::ArrowRight => (SCALE_STEP, 1.0),
                    Key::ArrowLeft => (1.0 / SCALE_STEP, 1.0),
                    Key::ArrowUp => (1.0, SCALE_STEP),
                    _ => (1.0, 1.0 / SCALE_STEP),
                };
                Some(Intent::Scale { keys, x, y })
            }
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                let (sx, sy) = match key {
                    Key::ArrowLeft => (-1.0, 0.0),
                    Key::ArrowRight => (1.0, 0.0),
                    Key::ArrowUp => (0.0, -1.0),
                    _ => (0.0, 1.0),
                };
                // A layout item, an element or a layout in another, trades places with the
                // sibling before or after it along its container's flow, rather than moving;
                // while only a layout of another build is given the step waits for nothing and
                // is not taken as a move.
                if let [key] = self.selected.as_slice()
                    && !locks(slide, key).no_move
                {
                    if slide.item_waits(key) {
                        return None;
                    }
                    if let Some(layout) = slide.layout()
                        && layout.container_of(key).is_some()
                    {
                        let axis = if sx != 0.0 { Axis::Row } else { Axis::Column };
                        let to = layout.step(key, axis, sx + sy > 0.0)?;
                        return Some(Intent::Place {
                            keys: vec![key.clone()],
                            to,
                        });
                    }
                }
                let keys = movable(slide, &self.selected);
                if keys.is_empty() {
                    return None;
                }
                // Off the grid a press moves one screen point and further while held; on it,
                // the leading edge goes that far and on to the next line.
                let step = self.nudge.step();
                let (dx, dy) = match (self.grid, grid::bounds_of(slide, &keys)) {
                    (Some(g), Some(bounds)) => g.nudged(self.nudge.placed(bounds), sx, sy, step),
                    _ => (sx * step, sy * step),
                };
                self.nudge.moved((dx, dy));
                Some(Intent::Move { keys, dx, dy })
            }
            _ => None,
        }
    }

    /// The guide within [`GUIDE_REACH`] screen points of the slide point `at`, the nearest.
    fn guide_at(&self, at: (f64, f64)) -> Option<usize> {
        let reach = GUIDE_REACH / self.scale.max(f64::EPSILON);
        self.guides
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let d = match g.horizontal {
                    true => (at.1 - g.at).abs(),
                    false => (at.0 - g.at).abs(),
                };
                (i, d)
            })
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Selects `keys`, handing back the intent when that changes the selection.
    fn select(&mut self, keys: Vec<NodeKey>) -> Option<Intent> {
        if keys == self.selected {
            return None;
        }
        self.selected = keys;
        Some(Intent::Select(self.selected.clone()))
    }
}

/// Whether the slide point `at` lies in the element `key`: inside its box as it is turned on
/// the slide, inside one of a table's cells as they are drawn (a row is as high as its words
/// need, whatever height the table states), or inside the box it is drawn in where it has no
/// edit geometry.
fn inside_element(slide: &dyn Answers, key: &NodeKey, at: (f64, f64)) -> bool {
    match slide.element(key) {
        Some(e) if !e.cells.is_empty() => e.cell_at(point(at)).is_some(),
        Some(e) => e.to_box(point(at)).is_some_and(|p| {
            p.x >= 0.0 && p.x <= e.frame.width && p.y >= 0.0 && p.y <= e.frame.height
        }),
        None => box_of(slide.boxes(), key).is_some_and(|r| holds(r, at)),
    }
}

/// Whether Tab and ⌘A may take the element `b`: it draws something, is the page's own
/// (a master's or a layout's shape drawn on the page takes no press, PowerPoint 16.114) and is
/// not locked against selection.
fn selectable(slide: &dyn Answers, b: &ElementBox) -> bool {
    b.rect.is_some()
        && !locks(slide, &b.key).no_select
        && slide.element(&b.key).is_none_or(|e| e.own_part)
}

/// Whether Tab stops at the element `b`: at every element ⌘A takes, and at the members of a
/// group of the page at any depth, the groups inside it passed over for their members
/// (PowerPoint 16.114). The members of a group locked against selection are locked with it, as
/// they are to a press.
fn tab_stop(slide: &dyn Answers, b: &ElementBox) -> bool {
    selectable(slide, b)
        && (b.key == b.top
            || slide
                .element(&b.key)
                .is_some_and(|e| e.kind != ElementKind::Group)
                && slide
                    .element(&b.top)
                    .is_some_and(|g| g.kind == ElementKind::Group && !g.locks.no_select))
}

/// The element Tab takes after the box `from` of the page, or ⇧Tab before it for `back`; with
/// no `from`, the first stop or the last. Past the last stop comes the first. Before the first
/// comes the last element drawn on the page itself, a group as a whole (PowerPoint 16.114).
fn next_stop(slide: &dyn Answers, from: Option<usize>, back: bool) -> Option<&ElementBox> {
    let boxes = slide.boxes();
    let stop = |b: &&ElementBox| tab_stop(slide, b);
    match (from, back) {
        (None, false) => boxes.iter().find(stop),
        (None, true) => boxes.iter().rev().find(stop),
        (Some(at), false) => boxes[at + 1..].iter().chain(&boxes[..=at]).find(stop),
        (Some(at), true) => boxes[..at]
            .iter()
            .rev()
            .find(stop)
            .or_else(|| top_level(boxes).filter(|b| selectable(slide, b)).last()),
    }
}

/// Adds the element `key` to those `selected`. A member of another group than `key`'s, or of any
/// group when `key` is drawn on the page itself, gives its place to its group: PowerPoint 16.114
/// keeps members selected beside members of their own group alone, whether a press or a
/// rectangle adds to them.
fn join(boxes: &[ElementBox], selected: &mut Vec<NodeKey>, key: NodeKey) {
    let top = top_of(boxes, &key);
    let on_page = top == Some(&key);
    let mut joined: Vec<NodeKey> = Vec::with_capacity(selected.len() + 1);
    for k in selected.iter().chain([&key]) {
        let kept = match top_of(boxes, k) {
            Some(own) if k != &key && (on_page || Some(own) != top) => own,
            _ => k,
        };
        if !joined.contains(kept) {
            joined.push(kept.clone());
        }
    }
    *selected = joined;
}

/// The drag a press at `at` on the handle `handle` of the element `key` starts; none on a handle
/// drawn in crop mode alone, which takes its presses itself ([`EditState::start_crop`]).
fn gripped(key: NodeKey, handle: Handle, at: (f64, f64)) -> Option<Drag> {
    Some(match handle {
        Handle::Resize(side) => Drag::Resize {
            key,
            side,
            from: at,
        },
        Handle::Span => Drag::Span { key, from: at },
        Handle::Rotate => Drag::Rotate { key, from: at },
        Handle::Adjust(index) => Drag::Adjust {
            key,
            index,
            from: at,
        },
        Handle::Warp(index) => Drag::Warp {
            key,
            index,
            from: at,
        },
        Handle::End(end) => Drag::End { key, end, from: at },
        Handle::Crop(_) | Handle::Picture(_) => return None,
    })
}

/// The locks of the element `key`; none for an element without edit geometry.
pub(crate) fn locks(slide: &dyn Answers, key: &NodeKey) -> Locks {
    slide.element(key).map(|e| e.locks).unwrap_or_default()
}

/// What of `keys` a drag or a nudge moves: the elements not locked against moving, and a layout
/// whose frame is a person's to change.
fn movable(slide: &dyn Answers, keys: &[NodeKey]) -> Vec<NodeKey> {
    keys.iter()
        .filter(|k| match slide.seen_through(k) {
            true => slide.frame_is_free(k),
            false => !locks(slide, k).no_move,
        })
        .cloned()
        .collect()
}

/// The elements of `keys` a turn takes: those with edit geometry that are not locked against
/// rotation, hold no content kept as written and are no graphic frame (a table, a chart, a
/// SmartArt diagram), which PowerPoint never turns. A connector turns by its own lock.
fn turnable(slide: &dyn Answers, keys: &[NodeKey]) -> Vec<NodeKey> {
    keys.iter()
        .filter(|k| {
            slide
                .element(k)
                .is_some_and(|e| !e.locks.no_rot && !e.preserved && e.kind != ElementKind::Frame)
        })
        .cloned()
        .collect()
}

/// What of `keys` a step of size takes: the elements with edit geometry not locked against
/// resizing, and a layout whose frame is a person's to change.
fn resizable(slide: &dyn Answers, keys: &[NodeKey]) -> Vec<NodeKey> {
    keys.iter()
        .filter(|k| match slide.seen_through(k) {
            true => slide.frame_is_free(k),
            false => slide.element(k).is_some_and(|e| !e.locks.no_resize),
        })
        .cloned()
        .collect()
}

/// Whether the words of the element `key` may be edited: it is not locked against text
/// editing and holds no content kept as written.
fn writable(slide: &dyn Answers, key: &NodeKey) -> bool {
    slide
        .element(key)
        .is_none_or(|e| !e.locks.no_text_edit && !e.preserved)
}

/// Whether `event` writes into the words of the element selected when none are entered: text
/// typed, or an input method's composition or commit that is not empty.
fn starts_words(event: &Event) -> bool {
    match event {
        Event::Text(text) => !text.is_empty(),
        Event::Ime(ImeEvent::Preedit { text, .. } | ImeEvent::Commit(text)) => !text.is_empty(),
        _ => false,
    }
}

pub(crate) fn point(at: (f64, f64)) -> Point {
    Point::new(at.0, at.1)
}

/// The box of the element `key`.
pub(crate) fn box_of(boxes: &[ElementBox], key: &NodeKey) -> Option<Rect> {
    boxes.iter().find(|b| &b.key == key).and_then(|b| b.rect)
}

/// The outermost group the element `key` is drawn in, its own key on the slide's own tree.
pub(crate) fn top_of<'b>(boxes: &'b [ElementBox], key: &NodeKey) -> Option<&'b NodeKey> {
    boxes.iter().find(|b| &b.key == key).map(|b| &b.top)
}

/// The elements drawn on the slide itself, in drawing order.
pub(crate) fn top_level(boxes: &[ElementBox]) -> impl Iterator<Item = &ElementBox> {
    boxes.iter().filter(|b| b.key == b.top)
}

/// The rectangle with corners `a` and `b`.
pub(crate) fn spanned(a: (f64, f64), b: (f64, f64)) -> Rect {
    Rect::new(
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs(),
    )
}

/// Whether `r` lies wholly inside `area`.
pub(crate) fn inside(r: Rect, area: Rect) -> bool {
    r.x >= area.x && r.y >= area.y && r.right() <= area.right() && r.bottom() <= area.bottom()
}

#[cfg(test)]
mod tests;
