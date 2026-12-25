//! The widget: a page placed in the space it is given, its picture, the boxes a caller
//! highlights, and in edit mode the selection, its handles, the caret and what a drag would
//! do, with pointer and key input turned into [`Intent`]s. Both modes draw the same picture.
//! View mode reports the element whose box is under the pointer; edit mode draws the page
//! with its edit geometry and takes presses by each element's outline under the hit rule
//! (`crate::hit`).

use std::mem;
use std::sync::Arc;

use egui::accesskit::{Action, Rect as NodeBounds};
use egui::epaint::Vertex;
use egui::output::IMEOutput;
use egui::{
    Color32, Context, Event, EventFilter, IMEPurpose, Id, ImeEvent, Key, KeyboardShortcut, Mesh,
    Modifiers, PointerButton, Popup, Pos2, Rect, Response, Role, Sense, Shadow, Shape, Stroke,
    StrokeKind, TextureId, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use typecore_draw::{Affine, NodeKey, Point, Rect as PageRect};
use typecore_raster::ImageCache;

use crate::ahead::Source;
use crate::composed::{ComposeWork, ComposedPage, Unbuilt, composition_range, wanted};
use crate::crop_marks::CropMarks;
use crate::drag_tip::{self, DragWords, Dragging, TipLabels};
use crate::drawn::PageStore;
use crate::drawn::{Ahead, picture_scale, pixels};
use crate::edit::{
    Asked, Drag, Dragged, EditState, Intent, Trigger, Words, box_of, handled_box, top_level,
};
use crate::error::CanvasError;
use crate::group_frame::{FrameHold, GroupFrame};
use crate::handle::{End, Handle, Side, frame_corners, handles, on_item, picture_handles};
use crate::highlight::{Highlight, MarkSlot};
use crate::hit::{Answers, Laid};
use crate::layout_marks::{self, LayoutLabels, LayoutMark, LayoutsShown, Marked};
use crate::layout_preview::{self, LayoutPreview, PreviewMarks};
use crate::linked_marks::{self, ChangedMark, LinkedMark};
use crate::more_marks;
use crate::owner_keys::{KeysAsked, OwnerKey, OwnerKeys};
use crate::page::{DrawnFor, Need, PageDrawer, PageDrawing};
use crate::place::{Held, Mark, PageLayout};
use crate::pointed::{Pointed, lands};
use crate::pointer_icon::{self, Under};
use crate::presses::Presses;
use crate::room_marks::{self, RoomPressed};
use crate::scene::{Prepared, Scene};
use crate::spacing_marks;
use crate::style::{HandleShape, OverlayStyle};
use crate::surface::Surface;
use crate::track_marks::{self, Headed, TrackMarks, TrackPressed};
use crate::transform::{Arrangement, PageTransform, Zoom};
use crate::unshown::{self, UnshownMark};
use crate::view_lines::{self, ViewLines};
use typecore_registry::part::PartChanges;

/// What the canvas does with input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Draws the slide and reports the element under the pointer; changes nothing.
    View,
    /// Also selects, moves, resizes, turns and adjusts elements and edits their words,
    /// handing back [`Intent`]s.
    Edit,
    /// Also selects one element at a time and the words it draws, to copy them, handing back
    /// [`Intent::Select`] and [`Intent::Text`] only: edit mode's selection without its
    /// changes (`crate::edit::read`). The slide shown is drawn with its edit geometry from the
    /// first press on it.
    Read,
    /// Edits the words of the page's bodies alone, handing back [`Intent::Replace`] and
    /// [`Intent::Text`] only: a press on a body enters its words, with no element selected,
    /// no handle drawn and nothing moved, resized or deleted (`crate::edit::words_only`). For
    /// a page that shows one body of words to type into.
    Words,
}

impl Mode {
    /// Whether the canvas edits words in this mode, drawing the page with its edit geometry
    /// and the words being edited with their edits not built yet.
    #[must_use]
    pub fn edits(self) -> bool {
        matches!(self, Mode::Edit | Mode::Words)
    }
}

/// How far from a handle, in screen points, a press still takes it.
pub const HANDLE_REACH: f32 = 6.0;

/// The square a handle is placed with, before the style's size is given to it
/// ([`Overlay::with_handle_size`]).
pub(crate) const HANDLE_SIZE: Vec2 = Vec2::new(7.0, 7.0);

/// The log target of the lines that record a key, a text or an input method event reaching
/// the words being typed into, and each turn of the canvas's ask for the input method.
pub const TEXT_ENTRY_LOG: &str = "text-entry";

/// How far under the items a drag takes out of a layout what is said of it stands, in screen
/// points.
const LEAVING_BELOW: f32 = 6.0;

/// ⌘+ (and ⌘=, the same key without ⇧), ⌘− and ⌘0: the next zoom step larger, smaller, and
/// the slide fitted to the space.
const ZOOM_IN: [KeyboardShortcut; 2] = [
    KeyboardShortcut::new(Modifiers::COMMAND, Key::Plus),
    KeyboardShortcut::new(Modifiers::COMMAND, Key::Equals),
];
const ZOOM_OUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Minus);
const ZOOM_FIT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Num0);

/// What the canvas keeps between frames: the zoom and how far a zoomed slide is scrolled,
/// edit mode's state, the boxes the caller highlights and the slides drawn. A product keeps it
/// inside its own state, beside what its own panes and shows keep (`crate::PageState`).
pub struct PageState<C: PageStore> {
    pub zoom: Zoom,
    /// How far a slide larger than its space is scrolled, in screen points from its top left.
    pub pan: Vec2,
    pub edit: EditState,
    /// Boxes on the slide to mark: what a search found, an element a comment points at.
    pub highlights: Vec<Highlight>,
    /// How edit mode's overlay is drawn, or that it is not drawn.
    pub overlay_style: OverlayStyle,
    /// The gridlines and drawing guides edit mode draws over the slide, which the owner names.
    pub view_lines: ViewLines,
    /// The words of the tip a move, a resize or a turn shows beside the pointer, which the
    /// owner names; no tip without them.
    pub tip_labels: Option<TipLabels>,
    /// The words of the layouts' name tags, which the owner names; the layouts' frames are
    /// drawn without tags and gaps where it names none.
    pub layout_labels: Option<LayoutLabels>,
    /// Whether edit mode draws the frame and the name tag of every layout of the page, whatever
    /// is selected or under the pointer.
    pub every_layout: bool,
    /// The head of a grid's column or row whose offers the owner shows, which stands out.
    pub track_open: Option<TrackPressed>,
    /// The layout under the pointer when the last frame was drawn, kept while the pointer is on
    /// a name tag or on the mark of a layout short of room that frame drew.
    layout_hover: Option<NodeKey>,
    /// The mark of a layout short of room the primary button is held on.
    room_held: Option<RoomPressed>,
    /// The layout whose button for one more item is held down.
    more_held: Option<NodeKey>,
    /// The button that adds a track to a grid, held down.
    add_held: Option<Headed>,
    pub(crate) cache: C,
    /// The slide shown drawn with the edits of words not built yet.
    composed: ComposedPage<C::Drawing>,
    /// What tells a double press in edit mode and in read mode ([`PageState::press_counts`]).
    presses: Presses,
    /// Where the input method's candidates were last placed while words are edited.
    ime_rect: Option<Rect>,
    /// The page a modal window took the keyboard from: a list draws several pages with one state.
    keyboard_covered: Option<Id>,
}

impl<C: PageStore> Default for PageState<C> {
    fn default() -> Self {
        PageState {
            zoom: Zoom::default(),
            pan: Vec2::default(),
            edit: EditState::default(),
            highlights: Vec::new(),
            overlay_style: OverlayStyle::default(),
            view_lines: ViewLines::default(),
            tip_labels: None,
            layout_labels: None,
            every_layout: false,
            track_open: None,
            add_held: None,
            layout_hover: None,
            room_held: None,
            more_held: None,
            cache: C::default(),
            composed: ComposedPage::default(),
            presses: Presses::default(),
            ime_rect: None,
            keyboard_covered: None,
        }
    }
}

impl<C: PageStore> PageState<C> {
    /// Drops what the canvas keeps of the pages a build changed, or of every page.
    pub fn invalidate(&mut self, changes: &PartChanges) {
        self.cache.invalidate(changes);
    }

    /// Lets go of the pictures larger than a slide list's, which the normal view draws again
    /// at its own size. Pictures of the page `keep` stay, to stand in for its picture at the
    /// size now drawn.
    pub fn release_larger(&mut self, keep: &str) {
        self.cache.release_larger_than(LIST_PICTURE_BYTES, keep);
    }

    /// The click count the system gave each primary press of the coming frame, in the order
    /// pressed: 1 for a press, 2 for the second of a double click, 3 for a triple click. The
    /// system counts by the events' own times, so a double click is told however late its
    /// frame is drawn; a press it gives no count for is told by the frames' times. The counts
    /// replace those of an earlier frame the canvas did not read (a press on another screen),
    /// so a count is only ever paired with a press of its own frame.
    pub fn press_counts(&mut self, counts: impl IntoIterator<Item = u32>) {
        self.presses.given(counts);
    }

    /// What drawing the edits of words not built yet has cost since the canvas was made: the
    /// elements drawn again alone and the boxes of the picture rastered again.
    #[must_use]
    pub fn compose_work(&self) -> ComposeWork {
        self.composed.work()
    }

    /// The page shown drawn with the edits of words not built yet, as the last frame drew it:
    /// what the owner reads of the words as the person sees them (the letters typed and not
    /// built among them); none while no such edit waits.
    #[must_use]
    pub fn composed(&self) -> Option<&Arc<C::Drawing>> {
        self.composed.made()
    }

    /// [`PageState::composed`] over `drawn`, the page's own drawing; `None` when it was drawn over
    /// another. A host that gives a page of one column the room it takes
    /// ([`PageDrawer::compose_page`]) reads the page's size from it while edits wait.
    #[must_use]
    pub fn composed_over(&self, drawn: &Arc<C::Drawing>) -> Option<&Arc<C::Drawing>> {
        self.composed.made_over(drawn)
    }

    /// The drawings and pictures kept.
    #[must_use]
    pub fn cache(&self) -> &C {
        &self.cache
    }

    /// Decodes every picture from now on into `images`, which the app's other windows share
    /// ([`crate::PageCache::share_images`]).
    pub fn share_images(&mut self, images: Arc<ImageCache>) {
        self.cache.share_images(images);
    }

    /// The drawings and pictures kept, for a caller that draws slides of its own (a slide
    /// list) through the same bound.
    pub fn cache_mut(&mut self) -> &mut C {
        &mut self.cache
    }
}

/// The bytes of the largest picture of a slide list (a preview about 400 pixels wide): pictures
/// larger than this are a view's own, drawn for its size.
const LIST_PICTURE_BYTES: usize = 1 << 20;

/// What one frame of the canvas did.
pub struct CanvasOutput {
    pub response: Response,
    /// What edit mode asks the owner of the deck to do, in the order it was asked.
    pub intents: Vec<Intent>,
    /// Whether an arrow key asked for one of them: a layout item another place in its layout's
    /// order, where the key moves any other element.
    pub stepped: bool,
    /// The mark of a layout short of room pressed this frame ([`crate::room_marks`]), whose ways
    /// to make room the owner offers.
    pub room: Option<RoomPressed>,
    /// The layout whose button for one more item was pressed this frame ([`crate::more_marks`]),
    /// which the owner writes after the last one.
    pub more: Option<NodeKey>,
    /// The head of a grid's column or row pressed this frame ([`crate::track_marks`]), whose
    /// offers the owner shows.
    pub track: Option<TrackPressed>,
    /// The element under the pointer: in view mode the one whose box is smallest around it,
    /// in edit mode the one the hit rule picks.
    pub hovered: Option<NodeKey>,
    /// Where the slide stood, when it was drawn.
    pub transform: Option<PageTransform>,
    /// The rectangle the page is drawn in on the screen, when it was drawn.
    pub page: Option<Rect>,
    /// What edit mode drew over the slide.
    pub overlay: Overlay,
    /// Why the slide could not be drawn.
    pub error: Option<CanvasError>,
    /// Whether the slide's picture is still being drawn and nothing of it was shown
    /// ([`Canvas::ahead`]); the host may mark the place.
    pub waiting: bool,
    /// Whether the picture shown stands in for the one being drawn: a picture of the slide at
    /// another size, stretched until the one asked for lands.
    pub standing: bool,
    /// Whether the whole slide lies within its space, none of it scrolled out of sight.
    pub fits: bool,
    /// The place for the caller's marks over the slide, when it was drawn: above the slide and
    /// its highlights, under the selection and its handles.
    pub marks: Option<MarkSlot>,
    /// The key of the words being edited left to the page's owner ([`Canvas::owner_keys`]).
    pub owner_key: Option<OwnerKey>,
}

/// A piece of the slide's picture drawn where a drag would leave the element it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ghost {
    /// Where its corners are drawn, in screen points, from the piece's top left clockwise.
    pub corners: [Pos2; 4],
    /// The part of the slide's picture it shows, from 0 to 1 across and down the slide.
    pub uv: Rect,
}

/// What stands in the cells a drop would take, in screen points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CellsHeld {
    /// Another item, which the drop gives these cells in their place.
    Trades(Rect),
    /// Other items, so that nothing can be dropped there.
    Taken,
}

/// The shapes edit mode draws over the slide, in screen points. A box is drawn as its four
/// corners, from its top left clockwise as it stands unturned, so a turned element's box turns
/// with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    /// The selected elements' boxes, or the boxes a drag would leave them with.
    pub outlines: Vec<[Pos2; 4]>,
    /// The box of the element whose words are being edited.
    pub editing: Option<[Pos2; 4]>,
    /// The handles of the one element selected, or of the one layout, each with the square it is
    /// drawn in.
    pub handles: Vec<(Handle, Rect)>,
    /// Whether they are a layout's the page draws no element for.
    pub layout_handles: bool,
    /// The handles of each of several elements selected: a drag of one changes all of them
    /// (PowerPoint 16.114). A shape's adjust handles show while it is selected alone.
    pub several: Vec<(NodeKey, Handle, Rect)>,
    /// The frame of the one group selected, or of the group whose members alone are.
    pub group: Option<GroupFrame>,
    /// The box a drag would leave a layout or an item of one with, and whether something holds
    /// it back from going as far as the pointer.
    pub sized: Option<([Pos2; 4], bool)>,
    /// The moved, stretched or turned pictures of the elements a drag would change: each
    /// element's pixels of the slide's picture as last drawn, cut by the box it is drawn in.
    pub ghosts: Vec<Ghost>,
    /// The rectangle a drag is drawing.
    pub marquee: Option<Rect>,
    /// The box an armed draw is sizing: the outline of the element it draws.
    pub drawn: Option<Rect>,
    /// The boxes of the elements drawn wholly outside the slide, where its picture shows
    /// nothing of them.
    pub off_slide: Vec<Rect>,
    /// The caret, across its line's strip, while nothing is selected in the words.
    pub caret: Option<[Pos2; 2]>,
    /// The boxes the selected words cover, one a line and a run of one direction.
    pub selection: Vec<[Pos2; 4]>,
    /// The boxes of the cells chosen of the one table selected.
    pub chosen: Vec<[Pos2; 4]>,
    /// The underline of an input method's composition, one segment a line and a run; true for
    /// the clause being converted.
    pub composition: Vec<([Pos2; 2], bool)>,
    /// The caret of the words being edited, drawn or not (a selection hides it): where an
    /// input method places its candidates.
    pub ime_caret: Option<[Pos2; 2]>,
    /// The path of a connector being drawn, or of one whose end is dragged; empty without one.
    pub connector: Vec<Pos2>,
    /// Which ends of the selected connector are glued to a connection site, the start first.
    pub glued: [bool; 2],
    /// The connection sites of the element under a dragged connector end.
    pub sites: Vec<Pos2>,
    /// The frame of the layout container a drop would go into.
    pub container: Option<Rect>,
    /// The insertion line where a drop among the container's children would go; none where
    /// they stand as they are after it.
    pub insertion: Option<[Pos2; 2]>,
    /// Where the items of a layout stand that a drag moves: their boxes, which the layout
    /// keeps until the drop.
    pub origins: Vec<[Pos2; 4]>,
    /// The grid cells a drop would take.
    pub cells: Vec<Rect>,
    /// Whether another item stands there, which the drop trades cells with or which keeps
    /// anything from being dropped.
    pub cells_held: Option<CellsHeld>,
    /// The cells among them other items hold, which an item drawn over them cannot cover.
    pub cells_met: Vec<Rect>,
    /// The outline an adjust drag would leave, path by path, and whether each path closes.
    pub adjusted: Vec<(Vec<Pos2>, bool)>,
    /// The marks of the slide's linked text.
    pub linked: Vec<LinkedMark>,
    /// The marks of the runs a build changed with no edit of their words.
    pub changed: Vec<ChangedMark>,
    /// The frames of the layouts around what is selected and what is under the pointer.
    pub layouts: Vec<LayoutMark>,
    /// What a command would make of the page, while the owner shows it.
    pub preview: Option<PreviewMarks>,
    /// The edge and the crop handles of the picture being cropped.
    pub crop: Option<CropMarks>,
    /// What the mark under the pointer says more of, of a layout short of room or of the tracks
    /// of a grid: the box it is drawn in and its lines.
    pub mark_note: Option<(Rect, Vec<String>)>,
}

/// The place of `end` in a pair, the start first.
fn end_place(end: End) -> usize {
    match end {
        End::Start => 0,
        End::End => 1,
    }
}

/// `color` drawn with the opacity `alpha`.
fn see_through(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

impl Overlay {
    /// What edit mode draws for `edit` on a slide of `size` read through `slide`, placed by
    /// `t`; `dragged` is what a drag in progress would leave.
    #[must_use]
    pub fn of(
        edit: &EditState,
        slide: &dyn Answers,
        t: &PageTransform,
        size: (f64, f64),
        dragged: Option<&Dragged>,
    ) -> Self {
        let boxes = slide.boxes();
        let bounds = PageRect::new(0.0, 0.0, size.0, size.1);
        let screen = |p: Point| t.to_screen(p.x, p.y);
        let mut overlay = Overlay {
            off_slide: top_level(boxes)
                .filter_map(|b| b.rect)
                .filter(|r| intersection(*r, bounds).is_none())
                .map(|r| t.rect_to_screen(r))
                .collect(),
            ..Overlay::default()
        };
        let maps: &[(NodeKey, Affine)] = match dragged {
            Some(Dragged::Maps(maps)) => maps,
            Some(Dragged::Marquee(r)) => {
                overlay.marquee = Some(t.rect_to_screen(*r));
                &[]
            }
            Some(Dragged::Draw(r)) => {
                overlay.drawn = Some(t.rect_to_screen(*r));
                &[]
            }
            Some(Dragged::End { path, sites, .. }) => {
                overlay.connector = path.iter().map(|p| screen(*p)).collect();
                overlay.sites = sites.iter().map(|p| screen(*p)).collect();
                &[]
            }
            Some(Dragged::Line { path, sites }) => {
                overlay.connector = path.iter().map(|p| screen(*p)).collect();
                overlay.sites = sites.iter().map(|p| screen(*p)).collect();
                &[]
            }
            Some(Dragged::Place { maps, drop }) => {
                overlay.container = Some(t.rect_to_screen(drop.container));
                match &drop.mark {
                    Mark::Line(_) if drop.stays => {}
                    Mark::Line([a, b]) => overlay.insertion = Some([screen(*a), screen(*b)]),
                    Mark::Cells(mark) => {
                        let on_screen = |r: &PageRect| t.rect_to_screen(*r);
                        overlay.cells = mark.areas.iter().map(on_screen).collect();
                        overlay.cells_held = match &mark.held {
                            Held::Open => None,
                            Held::Trades { back, .. } => Some(CellsHeld::Trades(on_screen(back))),
                            Held::Taken => Some(CellsHeld::Taken),
                        };
                    }
                }
                maps
            }
            Some(Dragged::Adjust { outline, .. }) => {
                overlay.adjusted = outline
                    .iter()
                    .map(|part| {
                        (
                            part.points.iter().map(|p| screen(*p)).collect(),
                            part.closed,
                        )
                    })
                    .collect();
                &[]
            }
            Some(Dragged::Size(size)) => {
                overlay.sized = Some((size.outline.map(screen), size.stop.is_some()));
                &[]
            }
            Some(Dragged::Span(span)) => {
                overlay.cells = vec![t.rect_to_screen(span.area)];
                if span.by_cell {
                    overlay.cells_met = span.meets.iter().map(|r| t.rect_to_screen(*r)).collect();
                }
                &[]
            }
            // The marks of the layout draw its spacing as the drag would leave it.
            Some(Dragged::Gap(_) | Dragged::Padding(_) | Dragged::Tracks(_)) | None => &[],
        };
        let map_of = |key: &NodeKey| {
            maps.iter()
                .find(|(k, _)| k == key)
                .map_or(Affine::IDENTITY, |(_, m)| *m)
        };
        // Crop mode draws the picture's edge and its handles in place of the selected box's.
        let cropped = edit.crop_element(slide);
        overlay.crop = cropped.as_ref().map(|e| CropMarks::of(e, t));
        // A box being sized is drawn as it would be alone: its contents are laid out anew then.
        if overlay.sized.is_none() && cropped.is_none() {
            overlay.outlines = edit
                .selected
                .iter()
                .filter_map(|key| {
                    let m = map_of(key);
                    Some(quad(slide, key, f64::from(t.scale))?.map(|p| screen(m.apply(p))))
                })
                .collect();
        }
        // Beside a picture being cropped the frame of its group takes no press: one outside the
        // picture ends crop mode.
        overlay.group = match cropped {
            Some(_) => None,
            None => GroupFrame::of(edit, slide, t),
        };
        let words = edit.editing.as_ref();
        // A cell's words are framed by the cell, a shape's by the shape.
        overlay.editing = words.and_then(|w| match w.cell {
            Some((row, column)) => {
                let e = slide.element(&w.key)?;
                let cell = e
                    .cells
                    .iter()
                    .find(|c| (c.row, c.column) == (row, column))?;
                Some(e.cell_corners(cell).map(screen))
            }
            None => Some(quad(slide, &w.key, f64::from(t.scale))?.map(screen)),
        });
        if let Some(chosen) = edit.cells_chosen()
            && let Some(e) = slide.element(&chosen.table)
        {
            overlay.chosen = e
                .cells_in(&chosen.range)
                .map(|cell| e.cell_corners(cell).map(screen))
                .collect();
        }
        let square = |p: Point| Rect::from_center_size(screen(p), HANDLE_SIZE);
        if let ([key], None, None) = (edit.selected.as_slice(), words, dragged)
            && slide.seen_through(key)
            && let Some(b) = handled_box(slide, key)
        {
            overlay.layout_handles = true;
            let spans = slide.layout().is_some_and(|l| l.spans(key));
            overlay.handles = b
                .handles(Side::ALL)
                .map(|(h, p)| (on_item(h, spans), square(p)))
                .collect();
        }
        // A shape whose words are edited shows none; a table keeps its own around the cell.
        if let Some(e) = &cropped {
            overlay.handles = picture_handles(e)
                .into_iter()
                .map(|(h, p)| (h, square(p)))
                .collect();
        } else if let ([key], None) = (edit.selected.as_slice(), overlay.sized)
            && let Some(e) = slide
                .element(key)
                .filter(|e| words.is_none() || !e.cells.is_empty())
        {
            let m = map_of(key);
            let scale = f64::from(t.scale);
            overlay.glued = e.glue.map(|glue| glue.is_some());
            if let (Some(Drag::End { end, .. }), Some(Dragged::End { glued, .. })) =
                (&edit.drag, dragged)
            {
                overlay.glued[end_place(*end)] = *glued;
            }
            let spans = slide.layout().is_some_and(|l| l.spans(key));
            overlay.handles = handles(e, scale)
                .into_iter()
                .map(|(h, p)| {
                    let p = match (h, dragged) {
                        (Handle::Adjust(i), Some(Dragged::Adjust { index, at, .. }))
                            if i == *index =>
                        {
                            *at
                        }
                        (Handle::End(end), Some(Dragged::End { to, .. }))
                            if matches!(&edit.drag, Some(Drag::End { end: e, .. }) if *e == end) =>
                        {
                            *to
                        }
                        _ => m.apply(p),
                    };
                    (on_item(h, spans), square(p))
                })
                .collect();
        }
        if edit.selected.len() > 1 && words.is_none() {
            let scale = f64::from(t.scale);
            overlay.several = edit
                .selected
                .iter()
                .filter_map(|key| Some((key, slide.element(key)?)))
                .flat_map(|(key, e)| {
                    let m = map_of(key);
                    handles(e, scale)
                        .into_iter()
                        .filter(|(h, _)| !matches!(h, Handle::Adjust(_)))
                        .map(move |(h, p)| (key.clone(), h, m.apply(p)))
                })
                .map(|(key, h, p)| (key, h, square(p)))
                .collect();
        }
        overlay.ghosts = maps
            .iter()
            .filter_map(|(key, m)| {
                // The picture of a layout is all the slide's picture shows in its frame.
                let drawn = box_of(boxes, key).or_else(|| slide.layout()?.shown_frame(key))?;
                ghost(drawn, *m, bounds, t)
            })
            .collect();
        if let (Some(Drag::Move { .. }), Some(layout)) = (&edit.drag, slide.layout()) {
            overlay.origins = maps
                .iter()
                .filter(|(key, _)| layout.container_of(key).is_some())
                .filter_map(|(key, _)| Some(quad(slide, key, f64::from(t.scale))?.map(screen)))
                .collect();
        }
        overlay.linked = linked_marks::marks(edit, slide, &screen);
        overlay.changed = linked_marks::changed(edit, slide, &screen);
        if let Some(w) = words
            && let Some(body) = slide.body(&w.key, w.cell)
        {
            let selected = w.selection();
            match &w.composition {
                // The words are drawn with the composition in place of the selection: it is
                // underlined, its clause being converted more thickly, the caret stands after
                // it, and the input method's candidates go to the clause or, without one, to
                // the caret.
                Some(c) => {
                    let (range, active) =
                        composition_range(selected.start, &c.text, c.active.as_ref());
                    overlay.composition = body
                        .composition_marks(range, active)
                        .iter()
                        .map(|m| ([screen(m.from), screen(m.to)], m.active))
                        .collect();
                    overlay.caret = body
                        .caret(range.end)
                        .map(|c| [screen(c.from), screen(c.to)]);
                    overlay.ime_caret = body
                        .caret(active.map_or(range.end, |a| a.start))
                        .map(|c| [screen(c.from), screen(c.to)]);
                }
                None => {
                    overlay.selection = body
                        .selection_rects(selected)
                        .iter()
                        .map(|r| r.quad.corners.map(screen))
                        .collect();
                    if selected.is_empty() {
                        overlay.caret = body
                            .caret(w.cursor.pos)
                            .map(|c| [screen(c.from), screen(c.to)]);
                    }
                    overlay.ime_caret = body
                        .caret(w.cursor.pos)
                        .map(|c| [screen(c.from), screen(c.to)]);
                }
            }
        }
        overlay
    }

    /// The handle under the screen point `p`; a crop handle before the whole picture's under
    /// it.
    #[must_use]
    pub fn handle_at(&self, p: Pos2) -> Option<Handle> {
        let grip = self.crop.as_ref().and_then(|c| c.grip_at(p));
        if let Some(side) = grip {
            return Some(Handle::Crop(side));
        }
        self.handles
            .iter()
            .find(|(_, r)| r.expand(HANDLE_REACH - r.width() / 2.0).contains(p))
            .map(|(h, _)| *h)
    }

    /// The handle under the screen point `p` of one of several elements selected, and that
    /// element.
    #[must_use]
    pub fn handle_of_several(&self, p: Pos2) -> Option<(NodeKey, Handle)> {
        self.several
            .iter()
            .find(|(_, _, r)| r.expand(HANDLE_REACH - r.width() / 2.0).contains(p))
            .map(|(key, h, _)| (key.clone(), *h))
    }

    /// What a press at the screen point `p` takes of what is drawn, before anything of the page
    /// under it: a handle of what is selected, an element's own before those of its group's
    /// frame; then the tag of a layout and the mark of what it has no room for, the spacing of
    /// the layout selected and the line of the group's frame. The handles of a layout the page
    /// draws no element for come after the tags.
    pub(crate) fn pressed_at(&self, p: Pos2) -> Option<Under> {
        let handle = self.handle_at(p).map(Under::Handle).or_else(|| {
            let (key, handle) = self.handle_of_several(p)?;
            Some(Under::One(key, handle))
        });
        let frame = self
            .group
            .as_ref()
            .and_then(|g| Some((g.key.clone(), g.hold_at(p)?)))
            .map(|(key, hold)| Under::Frame(key, hold));
        let (grip, line) = match frame {
            Some(Under::Frame(_, FrameHold::Line)) => (None, frame),
            grip => (grip, None),
        };
        let over = || Marked::over(&self.layouts, p).map(Under::Mark);
        let spacing = || Marked::spacing(&self.layouts, p).map(Under::Mark);
        match self.layout_handles {
            true => over().or(handle).or_else(spacing),
            false => handle.or(grip).or_else(over).or_else(spacing).or(line),
        }
    }

    /// The overlay with every handle `size` screen points across, about the same centre.
    #[must_use]
    pub fn with_handle_size(mut self, size: f32) -> Self {
        let group = self.group.iter_mut().flat_map(|g| &mut g.handles);
        let several = self.several.iter_mut().map(|(_, _, r)| r);
        let single = self.handles.iter_mut().chain(group).map(|(_, r)| r);
        for r in single.chain(several) {
            *r = Rect::from_center_size(r.center(), egui::vec2(size, size));
        }
        self
    }

    /// Draws the overlay in `style`; `picture` is the slide's picture the ghosts are cut from.
    /// A style not painted draws nothing.
    fn paint(&self, painter: &egui::Painter, picture: Option<TextureId>, style: &OverlayStyle) {
        if !style.painted {
            return;
        }
        let accent = style.accent;
        let grey = style.muted;
        let ink = style.ink;
        let line = Stroke::new(style.stroke, accent);
        let dashed = |q: &[Pos2; 4], stroke: Stroke| {
            let corners = [q[0], q[1], q[2], q[3], q[0]];
            Shape::dashed_line(&corners, stroke, style.dash.0, style.dash.1)
        };
        for r in &self.off_slide {
            painter.extend(dashed(&r_corners(*r), Stroke::new(style.stroke, grey)));
        }
        for q in &self.origins {
            painter.extend(dashed(q, Stroke::new(style.frame_stroke, grey)));
        }
        if let Some(texture) = picture {
            // The slide's picture as last drawn, a little see-through, so the element left
            // behind shows under it.
            let tint = Color32::from_white_alpha(style.ghost_alpha);
            for g in &self.ghosts {
                let mut mesh = Mesh::with_texture(texture);
                let uv = [
                    g.uv.left_top(),
                    g.uv.right_top(),
                    g.uv.right_bottom(),
                    g.uv.left_bottom(),
                ];
                for (pos, uv) in g.corners.iter().zip(uv) {
                    mesh.vertices.push(Vertex {
                        pos: *pos,
                        uv,
                        color: tint,
                    });
                }
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                painter.add(Shape::mesh(mesh));
            }
        }
        linked_marks::paint(&self.linked, painter, style);
        linked_marks::paint_changed(&self.changed, painter, style);
        layout_marks::paint(&self.layouts, painter, style);
        if let Some(marks) = &self.preview {
            layout_preview::paint(marks, painter, style);
        }
        if let Some((rect, lines)) = &self.mark_note {
            layout_preview::paint_words(painter, *rect, lines, style);
        }
        for q in self.selection.iter().chain(&self.chosen) {
            painter.add(Shape::convex_polygon(
                q.to_vec(),
                accent.gamma_multiply(style.selection_fill),
                Stroke::NONE,
            ));
        }
        if let Some(group) = &self.group {
            painter.extend(group.line(style));
        }
        for q in &self.outlines {
            painter.add(Shape::closed_line(q.to_vec(), line));
        }
        if let Some((q, stopped)) = &self.sized {
            let color = match stopped {
                true => style.room_past,
                false => accent,
            };
            painter.extend(dashed(q, Stroke::new(style.frame_stroke, color)));
        }
        if let Some(q) = self.editing {
            painter.extend(dashed(&q, Stroke::new(style.frame_stroke, accent)));
        }
        if let Some(r) = self.marquee {
            painter.rect_filled(r, 0.0, accent.gamma_multiply(style.marquee_fill));
            painter.rect_stroke(r, 0.0, line, StrokeKind::Inside);
        }
        if let Some(r) = self.drawn {
            painter.extend(dashed(
                &r_corners(r),
                Stroke::new(style.frame_stroke, accent),
            ));
        }
        if let Some(CellsHeld::Trades(back)) = self.cells_held {
            let edge = Stroke::new(style.frame_stroke, accent);
            painter.extend(dashed(&r_corners(back), edge));
        }
        let fill = match self.cells_held {
            Some(CellsHeld::Trades(_)) => style.taken,
            Some(CellsHeld::Taken) => style.room_past,
            None => accent,
        };
        for r in &self.cells {
            painter.rect_filled(*r, 0.0, fill.gamma_multiply(style.cells_fill));
            painter.rect_stroke(
                *r,
                0.0,
                Stroke::new(style.frame_stroke, fill),
                StrokeKind::Inside,
            );
        }
        for r in &self.cells_met {
            painter.rect_filled(*r, 0.0, style.room_past.gamma_multiply(style.cells_fill));
            let edge = Stroke::new(style.frame_stroke, style.room_past);
            painter.rect_stroke(*r, 0.0, edge, StrokeKind::Inside);
        }
        if let Some(r) = self.container {
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(style.frame_stroke, style.layout),
                StrokeKind::Middle,
            );
        }
        if let Some([a, b]) = self.insertion {
            painter.line_segment([a, b], Stroke::new(style.strong_stroke, accent));
        }
        for (points, closed) in &self.adjusted {
            painter.add(match closed {
                true => Shape::closed_line(points.clone(), line),
                false => Shape::line(points.clone(), line),
            });
        }
        if !self.connector.is_empty() {
            painter.add(Shape::line(self.connector.clone(), line));
        }
        for p in &self.sites {
            painter.circle(
                *p,
                style.site_radius,
                see_through(style.site_fill, style.site_alpha),
                Stroke::new(style.stroke, see_through(style.site_edge, style.site_alpha)),
            );
        }
        let group = self.group.iter().flat_map(|g| &g.handles);
        let several = self.several.iter().map(|(_, h, r)| (h, r));
        for (h, r) in group
            .chain(&self.handles)
            .map(|(h, r)| (h, r))
            .chain(several)
        {
            let (fill, outline) = match h {
                Handle::Adjust(_) => (style.adjust_fill, grey),
                Handle::Picture(_) => (style.handle_fill, grey),
                Handle::End(end) if self.glued[end_place(*end)] => {
                    (style.site_fill, style.site_edge)
                }
                // Filled, so that it reads apart from the corners that size the item.
                Handle::Span => (accent, accent),
                _ if self.layout_handles => (style.handle_fill, style.layout),
                _ => (style.handle_fill, accent),
            };
            let stroke = Stroke::new(style.stroke, outline);
            let square = match style.handle_shape {
                HandleShape::Square => true,
                HandleShape::Round => false,
                HandleShape::Mixed => {
                    matches!(h, Handle::Resize(_) | Handle::Span | Handle::Picture(_))
                }
            };
            if square {
                painter.rect_filled(*r, 0.0, fill);
                painter.rect_stroke(*r, 0.0, stroke, StrokeKind::Inside);
            } else {
                painter.circle(r.center(), r.width() / 2.0, fill, stroke);
            }
        }
        if let Some(crop) = &self.crop {
            crop.paint(painter, style);
        }
        for ([a, b], active) in &self.composition {
            let width = if *active {
                style.strong_stroke
            } else {
                style.stroke
            };
            painter.line_segment([*a, *b], Stroke::new(width, ink));
        }
        if let Some([a, b]) = self.caret {
            painter.line_segment([a, b], Stroke::new(style.stroke, ink));
        }
    }
}

/// Writes to the app's log at info that `event` reached the words being typed into, and whether
/// the canvas asked for the input method in the frame before. A pointer or other event is not
/// written.
fn log_text_entry(event: &Event, ime_asked: bool) {
    let typed = matches!(
        event,
        Event::Key { pressed: true, .. } | Event::Text(_) | Event::Ime(_)
    );
    if typed {
        log::info!(target: TEXT_ENTRY_LOG, "text entry took {event:?}; input method asked: {ime_asked}");
    }
}

/// The corners of the frame of the element `key` on the slide, at `scale` screen points a page
/// px: its box as it is turned (`handle::frame_corners`), or the box it is drawn in where it has
/// no edit geometry.
fn quad(slide: &dyn Answers, key: &NodeKey, scale: f64) -> Option<[Point; 4]> {
    match slide.element(key) {
        Some(e) => Some(frame_corners(e, scale)),
        None => box_of(slide.boxes(), key).map(PageRect::corners),
    }
}

/// The ghost of an element drawn in the box `from` that a drag would move by the map `m`:
/// the part of `from` on the slide, cut from the slide's picture and mapped. `None` for an
/// element wholly off the slide, whose pixels the picture does not hold.
fn ghost(from: PageRect, m: Affine, slide: PageRect, t: &PageTransform) -> Option<Ghost> {
    let cut = intersection(from, slide)?;
    let uv = Rect::from_min_max(
        pos2((cut.x / slide.width) as f32, (cut.y / slide.height) as f32),
        pos2(
            (cut.right() / slide.width) as f32,
            (cut.bottom() / slide.height) as f32,
        ),
    );
    Some(Ghost {
        corners: cut.corners().map(|p| {
            let p = m.apply(p);
            t.to_screen(p.x, p.y)
        }),
        uv,
    })
}

/// The part `a` and `b` share; `None` where they share no area.
fn intersection(a: PageRect, b: PageRect) -> Option<PageRect> {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (x1 > x0 && y1 > y0).then(|| PageRect::new(x0, y0, x1 - x0, y1 - y0))
}

/// The corners of `r`, from its top left clockwise.
fn r_corners(r: Rect) -> [Pos2; 4] {
    [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ]
}

/// How much a frame draws ahead ([`Canvas::prepare`]): at most `layers` layers of a played
/// scene, slides laid out first or only ones already laid out (`lay_out`), and when `pixels`
/// says so, no raster of more pixels than that. A host whose frames share one thread with the
/// drawing (the web page) keeps each still frame's share small.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AheadLimits {
    pub layers: usize,
    pub lay_out: bool,
    pub pixels: Option<usize>,
}

/// The slide widget, over the pages `P` a product draws and lays out and the store `C` it
/// keeps their drawings in.
pub struct Canvas<'a, P, C>
where
    P: PageDrawer + Surface + Copy,
    C: PageStore<Drawing = P::Drawing>,
{
    pages: P,
    index: usize,
    mode: Mode,
    zoom: Option<Zoom>,
    zoom_keys: bool,
    touch_pan: bool,
    /// Whether a press on a page that is only shown is the canvas's.
    takes_presses: bool,
    /// Whether the canvas asks for the input method while no widget holds the keyboard.
    keyboard_when_free: bool,
    owner_keys: Option<OwnerKeys<'a>>,
    ahead: bool,
    /// What the page is drawn from ahead when it is not the build's ([`Canvas::ahead_from`]).
    source: Option<Source<P::Drawing>>,
    fit_margin: f32,
    shadow: Option<Shadow>,
    layout: Option<&'a PageLayout>,
    drag_words: Option<&'a dyn DragWords>,
    preview: Option<&'a LayoutPreview>,
    /// The number of the build the page is drawn from, when the caller names it.
    build: Option<u64>,
    scene: Option<&'a dyn Scene<P, C>>,
    label: Option<String>,
    reading: bool,
    unshown: Option<UnshownMark<'a>>,
}

impl<'a, P, C> Canvas<'a, P, C>
where
    P: PageDrawer + Surface + Copy,
    C: PageStore<Drawing = P::Drawing>,
{
    /// The page at `index` of `pages`, drawn as `pages` draws it, in view mode.
    #[must_use]
    pub fn new(pages: P, index: usize) -> Self {
        Canvas {
            pages,
            index,
            mode: Mode::View,
            zoom: None,
            zoom_keys: true,
            touch_pan: false,
            takes_presses: false,
            keyboard_when_free: true,
            owner_keys: None,
            ahead: false,
            source: None,
            fit_margin: 0.0,
            shadow: None,
            layout: None,
            drag_words: None,
            preview: None,
            build: None,
            scene: None,
            label: None,
            reading: false,
            unshown: None,
        }
    }

    /// Publishes the slide to assistive technology as an image named `label` (the host's
    /// words for it, such as 「슬라이드 3」), with the rectangle it is shown in; in words mode
    /// as a document of that name. An accessibility press on a canvas that edits gives it the
    /// keyboard, and in words mode enters the words at their end.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// How the host marks a picture on the slide that cannot be shown: its words for it
    /// (「그림을 표시할 수 없습니다.」) and its icon ([`crate::unshown`]); without them the box
    /// is marked by its border only.
    #[must_use]
    pub fn unshown(mut self, mark: UnshownMark<'a>) -> Self {
        self.unshown = Some(mark);
        self
    }

    /// With [`Canvas::label`] and `on`, publishes under the slide's node the words and
    /// alternative text of its elements in reading order ([`Surface::reading`]), a node each.
    #[must_use]
    pub fn reading(mut self, on: bool) -> Self {
        self.reading = on;
        self
    }

    /// Draws the slide at a position `scene` plays instead of at rest: a slide show's slide
    /// (a presentation's show), drawn as the scene draws it.
    #[must_use]
    pub fn scene(mut self, scene: &'a dyn Scene<P, C>) -> Self {
        self.scene = Some(scene);
        self
    }

    /// This canvas showing `scene` in place of its own, the label left off: a frame of the
    /// scene's span drawn ahead.
    #[must_use]
    pub fn sampled(&self, scene: &'a dyn Scene<P, C>) -> Self {
        Canvas {
            scene: Some(scene),
            label: None,
            source: self.source.clone(),
            ..*self
        }
    }

    /// The pages the page shown is drawn from.
    #[must_use]
    pub fn pages(&self) -> &P {
        &self.pages
    }

    /// The index of the slide shown.
    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }

    /// The slide's laid-out tree from the build `deck` came from (the product's, as a presentation's `slide_layout`), which
    /// edit mode reads drops in a layout from and the elements whose composed words it fits
    /// again as the build will ([`PageLayout::refits`]); without it every drag is a free move
    /// and composed words are drawn at their stated fit. A layout of another slide is not read.
    #[must_use]
    pub fn layout(mut self, layout: &'a PageLayout) -> Self {
        self.layout = Some(layout);
        self
    }

    /// The words of the tip a drag a layout decides the outcome of shows beside the pointer; no
    /// tip without them.
    #[must_use]
    pub fn drag_words(mut self, words: &'a dyn DragWords) -> Self {
        self.drag_words = Some(words);
        self
    }

    /// Shows over the slide what a command would make of it, in place of the frames and handles
    /// of what is selected; edit mode alone draws it, and none while something is dragged.
    #[must_use]
    pub fn preview(mut self, preview: &'a LayoutPreview) -> Self {
        self.preview = Some(preview);
        self
    }

    /// Names the build the page is drawn from: a layout named as laid out from another build
    /// ([`PageLayout::with_build`]) answers no drop, and a drop released while it is the one
    /// given waits, the pointer's drag kept, until the caller gives the layout of this build.
    #[must_use]
    pub fn build(mut self, build: u64) -> Self {
        self.build = Some(build);
        self
    }

    #[must_use]
    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    /// Shows the slide at `zoom` this frame, whatever the state's zoom, and takes no zoom
    /// key or scroll: a slide show's or a preview's slide.
    #[must_use]
    pub fn zoom(mut self, zoom: Zoom) -> Self {
        self.zoom = Some(zoom);
        self
    }

    /// Leaves ⌘+, ⌘=, ⌘− and ⌘0 to the host, which zooms through [`PageState::zoom`] from
    /// commands of its own; scrolling still moves a zoomed slide.
    #[must_use]
    pub fn without_zoom_keys(mut self) -> Self {
        self.zoom_keys = false;
        self
    }

    /// In view mode, takes the slide's picture from what the cache's threads drew
    /// (`PageCache::picture_ahead_by`) instead of drawing it in this frame: until it lands
    /// the slide shows a picture of it at another size, or nothing
    /// ([`CanvasOutput::waiting`]). The host pumps the cache once a frame
    /// (`PageCache::pump_by`).
    #[must_use]
    pub fn ahead(mut self) -> Self {
        self.ahead = true;
        self
    }

    /// [`Canvas::ahead`] for a page that may be shown otherwise than the build has it (a slide
    /// without the ink that is replayed over it, under a key of its own:
    /// [`SHOWN_OTHERWISE`](crate::surface::SHOWN_OTHERWISE)): `source` draws it in place of the
    /// build's pages, `None` for the build's own page.
    #[must_use]
    pub fn ahead_from(mut self, source: Option<Source<P::Drawing>>) -> Self {
        self.source = source;
        self.ahead()
    }

    /// Whether this canvas takes its slide's picture from the cache's threads: a slide at
    /// rest, or a show's position at which the slide rests ([`Canvas::scene`]), while
    /// drawing threads run (`PageCache::set_source`). A position that moves is drawn in the
    /// frame from its layers; without threads (wasm32) a show draws in the frame as well, so
    /// it never shows a slide missing while a still frame draws it.
    fn rest_drawn_ahead(&self, state: &PageState<C>) -> bool {
        let Some(scene) = self.scene else {
            return true;
        };
        let Some(key) = Surface::page_key(&self.pages, self.index) else {
            return false;
        };
        let drawn = state.cache.kept(key, self.index);
        state.cache.source().is_some() && scene.rests(key, drawn)
    }

    /// Leaves `margin` points of the space around a fitted slide ([`Zoom::Fit`]); a slide at
    /// a scale takes the whole space.
    #[must_use]
    pub fn fit_margin(mut self, margin: f32) -> Self {
        self.fit_margin = margin;
        self
    }

    /// Draws `shadow` under the slide, as a slide stands on its workspace.
    #[must_use]
    pub fn shadow(mut self, shadow: Shadow) -> Self {
        self.shadow = Some(shadow);
        self
    }

    /// In view mode, lets a finger scroll a zoomed slide larger than its space; a swipe that
    /// turns the slide is the host's to read (`typecore_look::gesture`), from the slide's
    /// rectangle ([`CanvasOutput::response`]) and whether it fits ([`CanvasOutput::fits`]).
    #[must_use]
    pub fn touch_pan(mut self) -> Self {
        self.touch_pan = true;
        self
    }

    /// Whether a press on the page is the canvas's in view mode too (it is not by default). A
    /// list of pages of which one is typed into turns the page pressed to [`Mode::Words`] in the
    /// frame of the press; a widget pressed is the one that took presses in the frame before, so
    /// only then does the press land in the page's words.
    #[must_use]
    pub fn takes_presses(mut self, takes: bool) -> Self {
        self.takes_presses = takes;
        self
    }

    /// Whether the canvas asks for the input method while no widget holds the keyboard (it
    /// does by default). A window that shows two canvases to type into makes one of them the
    /// keyboard's owner and sets this to `false` on the other, so the input method is asked
    /// for by one canvas a frame.
    #[must_use]
    pub fn keyboard_when_free(mut self, owner: bool) -> Self {
        self.keyboard_when_free = owner;
        self
    }

    /// Leaves the keys `takes` names to the page's owner while words are edited: the first of a
    /// frame is answered in [`CanvasOutput::owner_key`] and ends what the canvas reads of that
    /// frame's keys (`crate::owner_keys`).
    #[must_use]
    pub fn owner_keys(mut self, takes: OwnerKeys<'a>) -> Self {
        self.owner_keys = Some(takes);
        self
    }

    /// Draws the slide in all the space `ui` has left and takes this frame's input.
    pub fn show(self, ui: &mut Ui, state: &mut PageState<C>) -> CanvasOutput {
        let label = self.label.clone();
        let reading = self.reading.then(|| self.pages.reading(self.index));
        let out = self.show_page(ui, state);
        // The slide's node stands where the slide is drawn, not over the space around it.
        if let (Some(_), Some(r)) = (label, out.page) {
            ui.ctx().accesskit_node_builder(out.response.id, |node| {
                node.set_bounds(NodeBounds {
                    x0: f64::from(r.min.x),
                    y0: f64::from(r.min.y),
                    x1: f64::from(r.max.x),
                    y1: f64::from(r.max.y),
                });
            });
            // Each element read is a node under the slide's, made in reading order so the
            // tree's order is the reading order; the nodes sense no press, so the slide
            // keeps the pointer.
            if let Some(reading) = reading {
                let parent = out.response.id;
                let inside =
                    ui.new_child(UiBuilder::new().max_rect(r).accessibility_parent(parent));
                for (i, element) in reading.iter().enumerate() {
                    let spoken = element.spoken();
                    inside
                        .interact(r, parent.with(("reading", i)), Sense::hover())
                        .widget_info(move || WidgetInfo::labeled(Role::Label, true, &spoken));
                }
            }
        }
        // The label over a run of linked text (「변수 · 발표일」) and the one under a changed run
        // (「바뀜」) are read where they are drawn, under the slide's node; like the reading nodes
        // they sense no press.
        let parent = out.response.id;
        let linked = out
            .overlay
            .linked
            .iter()
            .enumerate()
            .filter_map(|(i, mark)| {
                let label = mark.label.as_ref()?.replace('\n', ", ");
                Some((parent.with(("linked", i)), &mark.lines, label))
            });
        let changed = out.overlay.changed.iter().enumerate().map(|(i, mark)| {
            let label = mark.label.clone();
            (parent.with(("changed", i)), &mark.lines, label)
        });
        for (id, lines, label) in linked.chain(changed) {
            let at = linked_marks::run_rect(lines);
            ui.new_child(UiBuilder::new().max_rect(at).accessibility_parent(parent))
                .interact(at, id, Sense::hover())
                .widget_info(move || WidgetInfo::labeled(Role::Label, true, &label));
        }
        layout_marks::publish(ui, parent, &out.overlay.layouts);
        room_marks::publish(ui, parent, &out.overlay.layouts);
        more_marks::publish(ui, parent, &out.overlay.layouts);
        if let (Some(labels), Some(measure)) = (&state.layout_labels, state.edit.measure) {
            spacing_marks::publish(ui, parent, &out.overlay.layouts, labels, measure);
            track_marks::publish(ui, parent, &out.overlay.layouts, (labels, measure));
        }
        if let Some(marks) = &out.overlay.preview {
            layout_preview::publish(ui, parent, marks);
        }
        out
    }

    /// A modal window takes the keyboard from the page under it. The page has it again once the
    /// window closes, unless another widget holds it by then: what is typed after a question
    /// goes where it went before.
    fn keyboard_after_modal(&self, ui: &Ui, state: &mut PageState<C>) {
        let id = ui.next_auto_id();
        ui.memory_mut(|m| {
            if !m.allows_interaction(ui.layer_id()) {
                if m.has_focus(id) {
                    state.keyboard_covered = Some(id);
                }
            } else if state.keyboard_covered == Some(id) {
                state.keyboard_covered = None;
                if m.focused().is_none() {
                    m.request_focus(id);
                }
            }
        });
    }

    fn show_page(self, ui: &mut Ui, state: &mut PageState<C>) -> CanvasOutput {
        let sense = match (self.mode, self.touch_pan) {
            (Mode::View, false) if self.takes_presses => Sense::CLICK,
            (Mode::View, false) => Sense::hover(),
            (Mode::View, true) => Sense::drag(),
            (Mode::Edit | Mode::Read | Mode::Words, _) => Sense::click_and_drag(),
        };
        self.keyboard_after_modal(ui, state);
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), sense);
        if let Some(label) = &self.label {
            let role = match self.mode {
                Mode::Words => Role::Document,
                _ => Role::Image,
            };
            response.widget_info(|| WidgetInfo::labeled(role, true, label));
        }
        let mut out = CanvasOutput {
            response,
            intents: Vec::new(),
            stepped: false,
            room: None,
            more: None,
            track: None,
            hovered: None,
            transform: None,
            page: None,
            overlay: Overlay::default(),
            error: None,
            waiting: false,
            standing: false,
            fits: false,
            marks: None,
            owner_key: None,
        };
        if self.ahead && !self.mode.edits() && self.rest_drawn_ahead(state) {
            // A show's slide at rest is its picture: what the place drew played is over.
            if let Some(scene) = self.scene {
                scene.leave(out.response.id);
            }
            self.show_ahead(ui, state, rect, &mut out);
            if self.mode == Mode::Read {
                self.read_input(ui, state, &mut out, rect);
            }
            return out;
        }
        // Edit mode draws the slide with each element's edit geometry; the picture is the
        // same either way.
        let asked = DrawnFor {
            edit: self.mode != Mode::View,
            ranges: self.scene.is_some_and(|s| s.drawn_for().ranges),
            units: self.scene.is_some_and(|s| s.drawn_for().units),
            parts: self.scene.is_some_and(|s| s.drawn_for().parts),
        };
        let drawer = self.pages;
        let drawn = match state.cache.drawn_by(&drawer, self.index, asked) {
            Ok(d) => d,
            Err(e) => {
                // A slide that cannot be drawn, or waits for faces, is placed as it would be,
                // so its host stands the failure card or the fonts card there.
                self.place_undrawn(ui, state, rect, &mut out);
                out.error = Some(e);
                return out;
            }
        };
        // A page drawn whole with its edits is as tall as they make it, and it is placed so.
        let size = match self.mode.edits() {
            true => state.composed.made_over(&drawn).unwrap_or(&drawn).size(),
            false => drawn.size(),
        };
        if self.zoom.is_none() {
            self.zoom_input(ui, &out.response, state, size, rect);
        }
        if self.touch_pan && self.mode == Mode::View {
            self.touch_input(ui, &out.response, state, size, rect);
        }
        let zoom = self.zoom.unwrap_or(state.zoom);
        let pan = match self.zoom {
            Some(_) => Vec2::ZERO,
            None => state.pan,
        };
        let space = PageTransform::space(rect, zoom, self.fit_margin);
        let t = PageTransform::place(
            &[size.into()],
            Arrangement::Single,
            space,
            zoom,
            pan,
            ui.ctx().pixels_per_point(),
        );
        out.transform = Some(t);
        out.page = Some(t.page_rect(size.into()));
        out.fits = rect.expand(0.5).contains_rect(t.page_rect(size.into()));
        let painter = ui.painter_at(rect);
        if let Some(shadow) = self.shadow {
            painter.add(shadow.as_shape(t.page_rect(size.into()), 0));
        }
        let scale = f64::from(t.scale * ui.ctx().pixels_per_point());
        let mut played = false;
        if let Some(scene) = self.scene {
            let id = out.response.id;
            match scene.paint(&self, ui, &painter, id, state, &drawn, asked, &t, scale) {
                Ok(drawn) => {
                    played = drawn;
                }
                Err(e) => {
                    out.error = Some(e);
                    return out;
                }
            }
        }
        // A played position is drawn already; the element under the pointer is read off the
        // slide at rest either way.
        let mut picture_shape = None;
        let picture = match played {
            true => None,
            false => match state
                .cache
                .picture_by(ui.ctx(), &drawer, self.index, asked, scale)
            {
                Ok((texture, _)) => {
                    state.cache.shows(texture);
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    let page = t.page_rect(drawn.size().into());
                    picture_shape = Some(painter.image(texture, page, uv, Color32::WHITE));
                    unshown::paint(
                        &painter,
                        page,
                        state.cache.unshown_by(texture),
                        self.unshown.as_ref(),
                    );
                    Some(texture)
                }
                Err(e) => {
                    out.error = Some(e);
                    None
                }
            },
        };
        // The pixels the edits of words not built yet change lie over the picture and under
        // everything drawn after it; they are known once this frame's input is taken.
        let composed_slot = self.mode.edits().then(|| painter.add(Shape::Noop));
        for h in &state.highlights {
            h.paint(&painter, |x, y| t.to_screen(x, y), t.scale);
        }
        out.marks = Some(MarkSlot::new(painter.clone(), painter.add(Shape::Noop)));
        let pointer = out.response.hover_pos();
        let zoomed = f64::from(t.scale);
        if !self.mode.edits() {
            out.hovered = pointer.and_then(|p| {
                let (x, y) = t.to_page(p);
                drawn.element_at(x, y).cloned()
            });
            if self.mode == Mode::Read {
                self.read_input(ui, state, &mut out, rect);
            }
            return out;
        }
        let words_only = self.mode == Mode::Words;
        let base = drawn;
        state.edit.keep_to_selection();
        let composed = |state: &mut PageState<C>| self.composed(state, &base, asked);
        let mut drawn = match composed(state) {
            Ok(d) => d,
            Err(e) => {
                out.error = Some(e);
                return out;
            }
        };
        out.hovered = pointer.and_then(|p| {
            let (x, y) = t.to_page(p);
            drawn.target(x, y, zoomed).map(|hit| hit.key)
        });

        let handle_size = state.overlay_style.handle_size;
        // A press reads what it lands near by the scale of the page it lands on.
        state.edit.scale = zoomed;
        state.edit.size = size;
        // Words mode selects no layout.
        let framed = |state: &PageState<C>, slide: &dyn Answers, dragged: Option<&Dragged>| {
            if words_only {
                return Vec::new();
            }
            let shown = LayoutsShown {
                hovered: state.layout_hover.as_ref(),
                every: state.every_layout,
                labels: state.layout_labels.as_ref(),
                words: self.drag_words,
            };
            layout_marks::marks(&state.edit, slide, &shown, dragged, &t, &painter)
        };
        let before = {
            let slide = Laid {
                drawn: &*drawn,
                key: drawn.key(),
                layout: self.layout,
                build: self.build,
            };
            state.edit.hold_cells(&slide);
            let mut before =
                Overlay::of(&state.edit, &slide, &t, size, None).with_handle_size(handle_size);
            before.layouts = framed(state, &slide, None);
            before
        };
        // The mark of a layout a press at a point takes; a draw armed comes before every one.
        let armed = state.edit.armed;
        let marked = |p: Pos2| match before.pressed_at(p).filter(|_| !armed) {
            Some(Under::Mark(mark)) => Some(mark),
            _ => None,
        };
        let mut counted = state.presses.of_frame(ui);
        // The modifiers held at the press and the place it landed, as the press event reports
        // them: the pointer can have moved on by the time this frame is drawn.
        let mut press = None;
        for e in Pointed::of_frame(ui) {
            if let Pointed::Press {
                button: PointerButton::Primary,
                modifiers,
                at,
            } = e
                && lands(ui, &out.response, rect, at)
            {
                let count = state.presses.count(&mut counted, at);
                // Of two presses in one frame the first is read, and told as the pair they are.
                let (first, _) = press.unwrap_or(((modifiers, at), count));
                press = Some((first, count));
            }
        }
        // A secondary press selects what the shortcut menu the host opens then acts on.
        let context = Pointed::of_frame(ui).into_iter().find_map(|e| match e {
            Pointed::Press {
                button: PointerButton::Secondary,
                at,
                ..
            } if lands(ui, &out.response, rect, at) => Some(at),
            _ => None,
        });
        // Words mode selects no element for a shortcut menu.
        if let Some(p) = context.filter(|_| !words_only) {
            let (x, y) = t.to_page(p);
            let target = drawn.target(x, y, zoomed);
            let slide = Laid {
                drawn: &*drawn,
                key: drawn.key(),
                layout: self.layout,
                build: self.build,
            };
            out.intents.extend(match marked(p) {
                Some(Marked::Tag(layout) | Marked::Padding(layout, _) | Marked::Gap(layout, _)) => {
                    state.edit.press_layout(layout)
                }
                Some(Marked::Room(mark)) => state.edit.press_layout(mark.layout),
                Some(Marked::More(_)) => Vec::new(),
                Some(Marked::Headed(headed)) => {
                    if let Headed::Head(pressed) = headed {
                        out.track = Some(pressed);
                    }
                    Vec::new()
                }
                None => state.edit.context_press(&slide, target, (x, y)),
            });
        }
        if let Some(((modifiers, p), count)) = press {
            out.response.request_focus();
            let under = before.pressed_at(p);
            let handle = match &under {
                Some(Under::Handle(handle)) => Some(*handle),
                _ => None,
            };
            // A press while elements are selected that found no handle: where it landed, how
            // many elements were selected and how many handles were drawn, for the app's log.
            if matches!(under, None | Some(Under::Mark(_))) && !before.outlines.is_empty() {
                log::info!(
                    "press found no handle: at ({:.1}, {:.1}), {} selected, {} handles drawn",
                    p.x,
                    p.y,
                    before.outlines.len(),
                    before.handles.len() + before.several.len()
                );
            }
            let (x, y) = t.to_page(p);
            let target = drawn.target(x, y, zoomed);
            let slide = Laid {
                drawn: &*drawn,
                key: drawn.key(),
                layout: self.layout,
                build: self.build,
            };
            // The second press on a handle of a layout or of an item of one asks for the size its
            // contents and its layout make, in place of starting another drag.
            let refit = handle
                .filter(|_| count == 2 && !armed)
                .and_then(|handle| state.edit.refit(&slide, handle));
            let evened = match &under {
                Some(Under::Mark(Marked::Headed(Headed::Border {
                    layout,
                    axis,
                    border,
                    moves: true,
                }))) if count == 2 && !armed => EditState::evened(&slide, layout, *axis, *border),
                _ => None,
            };
            out.intents.extend(match under.filter(|_| !armed) {
                _ if words_only => state.edit.words_press(&slide, target, (x, y), modifiers),
                _ if refit.is_some() => refit.into_iter().collect(),
                _ if evened.is_some() => evened.into_iter().collect(),
                Some(Under::Mark(Marked::Tag(layout))) => {
                    state.edit.press_tag(&slide, layout, (x, y))
                }
                Some(Under::Mark(Marked::Room(mark))) => {
                    state.room_held = Some(mark);
                    Vec::new()
                }
                Some(Under::Mark(Marked::More(layout))) => {
                    state.more_held = Some(layout);
                    Vec::new()
                }
                Some(Under::Mark(Marked::Padding(layout, edge))) => {
                    state.edit.press_padding(layout, edge, (x, y));
                    Vec::new()
                }
                Some(Under::Mark(Marked::Gap(layout, axis))) => {
                    state.edit.press_gap(layout, axis, (x, y));
                    Vec::new()
                }
                Some(Under::Mark(Marked::Headed(headed))) => {
                    match headed {
                        Headed::Border {
                            layout,
                            axis,
                            border,
                            moves: true,
                        } => state.edit.press_border(layout, axis, border, (x, y)),
                        Headed::Add { .. } => state.add_held = Some(headed),
                        Headed::Head(_) | Headed::Border { .. } => {}
                    }
                    Vec::new()
                }
                Some(Under::One(key, handle)) => state.edit.press_one(key, handle, (x, y)),
                Some(Under::Frame(group, hold)) => {
                    state.edit.press_frame(&slide, group, hold, (x, y))
                }
                Some(Under::Handle(_)) | None => {
                    state.edit.press(&slide, target, (x, y), handle, modifiers)
                }
            });
            if count == 2 && !armed {
                out.intents.extend(state.edit.open_linked(&slide, (x, y)));
            }
        }
        if let Some(layout) = layout_marks::asked(ui, out.response.id, &before.layouts) {
            out.response.request_focus();
            out.intents.extend(state.edit.press_layout(layout));
        }
        out.room = room_marks::asked(ui, out.response.id, &before.layouts);
        out.more = more_marks::asked(ui, out.response.id, &before.layouts);
        if let Some(head) = track_marks::asked(ui, out.response.id, &before.layouts) {
            out.track = Some(head);
        }
        if let (Some(layout), Some(labels), Some(measure)) =
            (self.layout, &state.layout_labels, state.edit.measure)
        {
            let read = (labels, measure);
            let id = out.response.id;
            out.intents
                .extend(spacing_marks::asked(ui, id, &before.layouts, layout, read));
            out.intents
                .extend(track_marks::changed(ui, id, &before.layouts, layout, read));
        }
        // An accessibility press names no point: it gives the canvas the keyboard and leaves
        // the selection as it is; in words mode it also enters the words at their end, as a
        // press after their last letter does.
        if press.is_none()
            && ui.input(|i| i.has_accesskit_action_request(out.response.id, Action::Click))
        {
            out.response.request_focus();
            if words_only {
                let slide = Laid {
                    drawn: &*drawn,
                    key: drawn.key(),
                    layout: self.layout,
                    build: self.build,
                };
                out.intents.extend(state.edit.words_access_press(&slide));
            }
        }
        // Each event reads the words as the events before it left them.
        let recompose = |state: &mut PageState<C>, out: &mut CanvasOutput| match composed(state) {
            Ok(d) => Some(d),
            Err(e) => {
                out.error = Some(e);
                None
            }
        };
        let Some(now) = recompose(state, &mut out) else {
            return out;
        };
        drawn = now;
        let laid = Laid {
            drawn: &*drawn,
            key: drawn.key(),
            layout: self.layout,
            build: self.build,
        };
        let slide: &dyn Answers = &laid;
        let at = out.response.interact_pointer_pos().or(pointer);
        let modifiers = ui.input(|i| i.modifiers);
        if ui.input(|i| i.pointer.primary_down())
            && let Some(p) = at
        {
            match words_only {
                true => state.edit.drag_words(slide, t.to_page(p)),
                false => out
                    .intents
                    .extend(state.edit.drag_text(slide, t.to_page(p))),
            }
            state.edit.drag_crop(slide, t.to_page(p), modifiers);
        }
        if ui.input(|i| i.pointer.primary_released())
            && state.edit.drag.is_some()
            && let Some(p) = at
        {
            out.intents
                .extend(state.edit.released(slide, t.to_page(p), zoomed, modifiers));
        } else if state.edit.held_release.is_some() && !ui.input(|i| i.pointer.primary_down()) {
            // A drop held for the layout of the build drawn is taken once that layout is given.
            out.intents.extend(state.edit.release_held(slide));
        }
        // The mark of a layout short of room is pressed where the button is let go on it.
        if !ui.input(|i| i.pointer.primary_down())
            && let Some(held) = state.room_held.take()
        {
            let on = at.and_then(|p| room_marks::at(&before.layouts, p));
            out.room = on.filter(|mark| mark.same(&held));
        }
        if !ui.input(|i| i.pointer.primary_down())
            && let Some(held) = state.more_held.take()
        {
            let on = at.and_then(|p| more_marks::at(&before.layouts, p));
            out.more = on.filter(|on| **on == held).cloned();
        }
        if !ui.input(|i| i.pointer.primary_down())
            && let Some(held) = state.add_held.take()
        {
            let on = at.and_then(|p| track_marks::at(&before.layouts, p));
            out.intents
                .extend(on.filter(|on| *on == held).and_then(Headed::asked));
        }
        // The owner asked for the words, answered as the key that does the same, or in words
        // mode, where no element stands selected, as an accessibility press; or it asked for the
        // rows, the columns or the whole of a table.
        if let Some(asked) = state.edit.asked.take() {
            let mut press = |key: Key| {
                let event = Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                };
                state.edit.event(&event, slide, |k| drawn.holds_text(k))
            };
            let done = match asked {
                Asked::EnterWords if words_only => state.edit.words_access_press(slide),
                Asked::EnterWords => press(Key::Enter),
                Asked::LeaveWords => press(Key::Escape),
                Asked::Choose(whole) => state.edit.choose_whole(slide, whole),
            };
            out.intents.extend(done);
            out.response.request_focus();
        }
        if mem::take(&mut state.edit.takes_keys) {
            out.response.request_focus();
            // The keys egui reads itself, Escape among them, are the canvas's from the second
            // frame it has the keyboard in.
            ui.ctx().request_repaint();
        }
        if out.response.has_focus() {
            let filter = EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(out.response.id, filter));
            state.edit.nudge.at(zoomed, ui.input(|i| i.time));
            let mut events = ui.input(|i| i.filtered_events(&filter));
            // Escape closes a menu open over the page and leaves what is selected as it is.
            if Popup::is_any_open(ui.ctx()) {
                events.retain(|event| {
                    !matches!(
                        event,
                        Event::Key {
                            key: Key::Escape,
                            ..
                        }
                    )
                });
            }
            let from = out.intents.len();
            let read = self.read_keys(state, (&base, asked), events, &mut out.intents);
            out.stepped = out.intents[from..]
                .iter()
                .any(|intent| matches!(intent, Intent::Place { .. }));
            match read {
                Ok(owners) => out.owner_key = owners,
                Err(e) => {
                    out.error = Some(e);
                    return out;
                }
            }
        } else if state.edit.editing.is_some() {
            // Keyboard focus left the words while an input method was composing.
            out.intents.extend(state.edit.interrupt(Trigger::FocusLost));
        }
        // An edit settled between frames hands out the one waiting after it.
        out.intents.extend(state.edit.next_edit());
        out.intents.extend(state.edit.next_crop());
        let Some(drawn) = recompose(state, &mut out) else {
            return out;
        };
        let slide = Laid {
            drawn: &*drawn,
            key: drawn.key(),
            layout: self.layout,
            build: self.build,
        };
        // The words took or gave up lines: the host gives the page its new room next frame.
        if drawn.size() != size {
            ui.ctx().request_repaint();
        }
        let size = drawn.size();
        if let (Some(slot), Some(picture_shape)) = (composed_slot, picture_shape) {
            let side = ui.ctx().input(|i| i.max_texture_side) as f64;
            let drawn_scale = picture_scale(size, scale, side);
            let drawn_pixels = [pixels(size.0 * drawn_scale), pixels(size.1 * drawn_scale)];
            let drawn_at = (drawn_scale, drawn_pixels);
            if state.composed.whole() {
                painter.set(picture_shape, Shape::Noop);
            }
            let (x0, y0) = t.to_page(rect.min);
            let (x1, y1) = t.to_page(rect.max);
            let shown = PageRect::new(x0, y0, x1 - x0, y1 - y0);
            match state
                .composed
                .picture(ui.ctx(), drawn_at, shown, state.cache.images())
            {
                Ok(Some((texture, place))) => {
                    let r = t.page_rect(size.into());
                    let at =
                        |u: f32, v: f32| pos2(r.min.x + u * r.width(), r.min.y + v * r.height());
                    let screen = Rect::from_min_max(
                        at(place.min.x, place.min.y),
                        at(place.max.x, place.max.y),
                    );
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    let mut mesh = Mesh::with_texture(texture.id());
                    mesh.add_rect_with_uv(screen, uv, Color32::WHITE);
                    painter.set(slot, Shape::mesh(mesh));
                }
                Ok(None) => {}
                Err(e) => out.error = Some(e),
            }
        }
        // Linked text names itself while the pointer rests on it, not while it drags over it.
        state.edit.pointer = pointer
            .filter(|_| state.edit.drag.is_none())
            .map(|p| t.to_page(p));
        // A drop held for the layout of the build drawn stays where it was released.
        let dragged = match state.edit.held_release {
            Some(held) => state
                .edit
                .dragged_with(&slide, held.at, held.scale, held.modifiers),
            None => at.and_then(|p| {
                state
                    .edit
                    .dragged_with(&slide, t.to_page(p), zoomed, modifiers)
            }),
        };
        // The pointer on a mark keeps the layout whose mark it is under it: the name tag and the
        // marks of what it has no room for stand outside the layout's frame.
        state.layout_hover = match pointer {
            Some(p) if Marked::holds(&before.layouts, p) => state.layout_hover.take(),
            Some(p) if state.edit.drag.is_none() => {
                let at = t.to_page(p);
                let target = drawn.target(at.0, at.1, zoomed);
                layout_marks::hovered(&slide, target.as_ref(), at).or_else(|| {
                    let layout = self.layout.filter(|_| target.is_none())?;
                    more_marks::reached(layout, p, &t, painter.clip_rect()).cloned()
                })
            }
            _ => None,
        };
        out.overlay = Overlay::of(&state.edit, &slide, &t, size, dragged.as_ref())
            .with_handle_size(handle_size);
        out.overlay.layouts = framed(state, &slide, dragged.as_ref());
        let resting = pointer.filter(|_| state.edit.drag.is_none());
        track_marks::rest(&mut out.overlay.layouts, resting, state.track_open.as_ref());
        more_marks::rest(&mut out.overlay.layouts, resting);
        if let Some(preview) = self.preview.filter(|_| self.mode == Mode::Edit)
            && dragged.is_none()
        {
            let overlay = &mut out.overlay;
            overlay.outlines.clear();
            overlay.handles.clear();
            for mark in &mut overlay.layouts {
                mark.paddings.clear();
                mark.tracks = TrackMarks::default();
                mark.more = None;
            }
            let (layouts, style) = (&mut overlay.layouts, &state.overlay_style);
            overlay.preview = Some(layout_preview::marks(
                preview, &slide, layouts, &t, &painter, style,
            ));
        }
        out.overlay.mark_note = resting.and_then(|p| {
            let (layouts, style) = (&out.overlay.layouts, &state.overlay_style);
            room_marks::note(layouts, p, &painter, style)
                .or_else(|| more_marks::note(layouts, p, &painter, style))
                .or_else(|| track_marks::note(layouts, p, &painter, style))
        });
        // Over a table what a press there takes, where no handle and no mark of a layout is.
        let spot = pointer
            .filter(|p| out.overlay.pressed_at(*p).is_none())
            .and_then(|p| state.edit.pointer_shape(&slide, t.to_page(p), zoomed));
        let icon = pointer_icon::of(&state.edit, &slide, &out.overlay, pointer).or(spot);
        if let Some(icon) = icon.filter(|_| !words_only && !armed) {
            ui.ctx().set_cursor_icon(icon);
        }
        // Words mode frames no element: the words alone show where typing goes.
        let editing_frame = match words_only {
            true => out.overlay.editing.take(),
            false => out.overlay.editing,
        };
        if state.overlay_style.painted {
            view_lines::paint(
                &painter,
                &t,
                size,
                rect,
                &state.view_lines,
                &state.overlay_style,
            );
            if let Some(p) = at {
                // A layout decides where what is dropped in it stands and what becomes of its
                // items when a length changes: no smart guide pulls such a drag, and its left and
                // top say nothing.
                let keys: &[NodeKey] = match &state.edit.drag {
                    Some(Drag::Move { keys, .. }) => keys,
                    _ => &[],
                };
                let crossing =
                    state
                        .edit
                        .crossing(&slide, t.to_page(p), dragged.as_ref(), modifiers.command);
                if let Some(leaves) = &crossing.leaves
                    && let Some(words) = self.drag_words.and_then(|words| words.leaving(leaves))
                {
                    let from = t.rect_to_screen(leaves.from);
                    let at = from.left_bottom() + vec2(0.0, LEAVING_BELOW);
                    drag_tip::paint_words_at(&painter, at, &words, &state.overlay_style);
                }
                let dragging = dragged.as_ref().and_then(|dragged| match dragged {
                    Dragged::Place { drop, .. } => Some(Dragging::Drop {
                        keys,
                        drop,
                        joins: crossing.joins.as_ref(),
                    }),
                    Dragged::Maps(_) if crossing.over => Some(Dragging::Over),
                    Dragged::Size(size) => Some(Dragging::Size(size)),
                    Dragged::Span(span) => Some(Dragging::Span(span)),
                    Dragged::Gap(gap) => Some(Dragging::Gap(gap)),
                    Dragged::Padding(padding) => Some(Dragging::Padding(padding)),
                    Dragged::Tracks(tracks) => Some(Dragging::Tracks(tracks)),
                    _ => None,
                });
                // What stands free lands on the smart guides, over a layout too.
                if matches!(dragging, None | Some(Dragging::Over)) {
                    let lines = state.edit.smart_lines(&slide, t.to_page(p), modifiers);
                    view_lines::paint_smart(&painter, &t, &lines, &state.overlay_style);
                }
                if let Some(dragging) = dragging {
                    if let Some(words) = self.drag_words.and_then(|words| words.tip(dragging)) {
                        drag_tip::paint_words(&painter, p, &words, &state.overlay_style);
                    }
                } else {
                    let tip = state.tip_labels.as_ref().and_then(|labels| {
                        let tip = state
                            .edit
                            .drag_tip(&slide, t.to_page(p), zoomed, modifiers)?;
                        Some((tip, labels))
                    });
                    if let Some((tip, labels)) = tip {
                        drag_tip::paint(&painter, p, &tip, labels, &state.overlay_style);
                    }
                }
            }
        }
        out.overlay.paint(&painter, picture, &state.overlay_style);
        // An input method places its candidates beside the caret while words are edited, and
        // stays asked for as long as they are: without an answer the platform turns it off
        // and drops what it composes. Where the body answers no caret the candidates keep the
        // place they had, else go to the words' frame. It stays asked for while the window is
        // not focused too (egui's own text fields do the same): the platform answers a frame
        // without it by turning the input method off, and a key that reaches the window before
        // the next frame turns it on again would then pass uncomposed. The composition itself
        // is ended at the focus loss above, and the interrupt it asks for is handed on here.
        let interrupt = state
            .edit
            .editing
            .as_mut()
            .is_some_and(Words::take_interrupt);
        let owns_ime = ui.memory(|m| m.owns_ime_events(out.response.id));
        // With one element selected whose words typing writes into, the input method is asked
        // for too, its candidates at the end of those words: a composition typed over the
        // element is composed from its first key.
        let typed_into = match state.edit.editing {
            Some(_) => None,
            None => state.edit.typed_into(&slide, |k| drawn.holds_text(k)),
        };
        // With nothing typed into it is asked for as well, while the canvas holds the keyboard
        // or no other widget does and the canvas is the keyboard's owner then: a press that enters words is answered by the frame after
        // the press, and a key that reaches the window before that frame would otherwise pass
        // uncomposed (the platform decides at each key whether the input method sees it). A
        // composition that arrives with nothing to write into is ended at once, so it does not
        // carry its letters into the words a later press enters.
        let target = state.edit.editing.is_some() || typed_into.is_some();
        let free = self.keyboard_when_free && ui.memory(|m| m.focused().is_none());
        let stray = !target
            && ui.input(|i| {
                i.events.iter().any(|e| {
                    matches!(e, Event::Ime(ImeEvent::Preedit { text, .. } | ImeEvent::Commit(text)) if !text.is_empty())
                })
            });
        let kept_for_later = mem::take(&mut state.edit.end_composition);
        let interrupt = interrupt || stray || kept_for_later;
        let was_asked = state.ime_rect.is_some();
        let asks = (target && owns_ime) || (!target && (owns_ime || free));
        // The app's log records each frame the input method is asked for again or no longer,
        // and each ask to end the composition, beside the keys that reach the words.
        if asks != was_asked || interrupt {
            log::info!(
                target: TEXT_ENTRY_LOG,
                "input method asked: {asks} (was {was_asked}), composition interrupted: {interrupt}"
            );
        }
        if asks {
            let typed_caret = typed_into.as_ref().and_then(|w| {
                let c = slide.body(&w.key, w.cell)?.caret(w.cursor.pos)?;
                Some([t.to_screen(c.from.x, c.from.y), t.to_screen(c.to.x, c.to.y)])
            });
            let answered = out
                .overlay
                .ime_caret
                .or_else(|| out.overlay.composition.last().map(|(segment, _)| *segment))
                .or(typed_caret)
                .map(|[a, b]| Rect::from_two_pos(a, b));
            let cursor_rect = answered
                .or(state.ime_rect)
                .or_else(|| editing_frame.map(|q| Rect::from_points(&q)))
                .unwrap_or(rect);
            state.ime_rect = Some(cursor_rect);
            // The input method reads the text around the caret of the words being edited.
            if owns_ime
                && let Some(words) = &state.edit.editing
                && let Some(body) = slide.body(&words.key, words.cell)
            {
                words.caret_text(&body).publish(ui.ctx());
            }
            ui.ctx().output_mut(|o| {
                o.ime = Some(IMEOutput {
                    purpose: IMEPurpose::Normal,
                    rect,
                    cursor_rect,
                    should_interrupt_composition: interrupt,
                });
            });
        } else {
            state.ime_rect = None;
        }
        out
    }

    /// What `events`, keys pressed for this page, ask of it, read as [`Canvas::show`] reads those
    /// of a frame while the canvas has the keyboard: for keys whose turn comes once the window
    /// shows the page no more. The page is drawn into no window; an arrow moves by the scale the
    /// edit state holds, and `now` is the input clock, in seconds. A mode that edits
    /// nothing asks nothing. A key the page's owner carries out ([`Canvas::owner_keys`]) ends what
    /// is read, as in a frame.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the page, or the words typed on it, cannot be drawn.
    pub fn keys(
        &self,
        state: &mut PageState<C>,
        events: Vec<Event>,
        now: f64,
    ) -> Result<KeysAsked, CanvasError> {
        let mut asks = KeysAsked::default();
        if !self.mode.edits() {
            return Ok(asks);
        }
        let asked = DrawnFor {
            edit: true,
            ..DrawnFor::default()
        };
        let base = state.cache.drawn_by(&self.pages, self.index, asked)?;
        let scale = state.edit.scale;
        state.edit.nudge.at(scale, now);
        state.edit.size = base.size();
        asks.owner_key = self.read_keys(state, (&base, asked), events, &mut asks.intents)?;
        asks.intents.extend(state.edit.next_edit());
        Ok(asks)
    }

    /// The page drawn as `base`, recording what `asked` asks, with the words typed on it and not
    /// built yet, and with the picture that stands in for elements of it.
    fn composed(
        &self,
        state: &mut PageState<C>,
        base: &Arc<P::Drawing>,
        asked: DrawnFor,
    ) -> Result<Arc<P::Drawing>, CanvasError> {
        let unbuilt = Unbuilt {
            wanted: wanted(&state.edit),
            layout: self.layout,
            crops: state.edit.crop_drawn(&**base),
            retouch: state.edit.retouched.as_ref(),
            stand_in: state.edit.stand_in.as_ref(),
        };
        state
            .composed
            .drawn(&self.pages, self.index, base, asked, unbuilt)
    }

    /// Reads `events`, the keys of a frame, on the page drawn as `base` recording what `asked`
    /// asks, each in the words as the events before it left them, and puts what they ask after
    /// `intents`. What the repeats of a key held down ask of the same elements is one intent with
    /// what its press asked. Answers the key of the words left to the page's owner, which
    /// ends what is read of the frame's keys.
    fn read_keys(
        &self,
        state: &mut PageState<C>,
        (base, asked): (&Arc<P::Drawing>, DrawnFor),
        events: Vec<Event>,
        intents: &mut Vec<Intent>,
    ) -> Result<Option<OwnerKey>, CanvasError> {
        // The input method is asked for at the end of a frame, so the frame before this one's
        // ask governs how this frame's keys arrived.
        let ime_asked = state.ime_rect.is_some();
        let from = intents.len();
        let mut read = Ok(None);
        for (at, event) in events.iter().enumerate() {
            let drawn = match self.composed(state, base, asked) {
                Ok(drawn) => drawn,
                Err(e) => {
                    read = Err(e);
                    break;
                }
            };
            let slide = Laid {
                drawn: &*drawn,
                key: drawn.key(),
                layout: self.layout,
                build: self.build,
            };
            if let Some(takes) = self.owner_keys
                && let Some((key, settled)) =
                    state
                        .edit
                        .owner_key(takes, event, &events[at + 1..], &slide)
            {
                intents.extend(settled);
                read = Ok(Some(key));
                break;
            }
            let entered = state.edit.editing.is_some();
            let holds_text = |k: &NodeKey| drawn.holds_text(k);
            let answered = match self.mode {
                Mode::Words => state.edit.words_event(event, &slide, holds_text),
                Mode::View | Mode::Read | Mode::Edit => state.edit.event(event, &slide, holds_text),
            };
            if entered || state.edit.editing.is_some() {
                log_text_entry(event, ime_asked);
            }
            let repeated = matches!(event, Event::Key { repeat: true, .. });
            for intent in answered {
                let runs_on = repeated
                    && intents[from..]
                        .last_mut()
                        .is_some_and(|last| last.runs_on(&intent));
                if !runs_on {
                    intents.push(intent);
                }
            }
        }
        intents.extend(state.edit.settle_around());
        read
    }

    /// Draws ahead, for a canvas of `rect` that will show it, what this canvas would show,
    /// within `ahead`: for a played position the layers of its scene, and for a slide at rest
    /// its picture. Answers whether all it may draw is drawn. A frame that then shows it draws
    /// only what changed since.
    ///
    /// # Errors
    ///
    /// The slide's drawing, its playback or the backend failing.
    pub fn prepare(
        &self,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<C>,
        ahead: AheadLimits,
    ) -> Result<bool, CanvasError> {
        Ok(self.prepare_scene(ctx, rect, state, ahead)? != Prepared::More)
    }

    /// [`Canvas::prepare`], answering how far what it draws ahead is drawn: all of it, some left
    /// for later frames, or some drawn by the drawing threads, whose landing wakes the window.
    ///
    /// # Errors
    ///
    /// The slide's drawing, its playback or the backend failing.
    pub fn prepared(
        &self,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<C>,
        ahead: AheadLimits,
    ) -> Result<Prepared, CanvasError> {
        self.prepare_scene(ctx, rect, state, ahead)
    }

    /// Whether what a show draws can come on in a canvas of `rect` as it is, no smaller
    /// picture standing in for it and no frame rasterising: a slide at rest by its picture at
    /// this size, a change between two slides ([`Scene::is_change`]) by every layer of it.
    /// Where drawing threads run (`PageCache::set_source`) what is lacking is drawn there, as
    /// soon as what is on the screen is, and the window is woken as it lands; without them,
    /// and for a position drawn in the frame that shows it, it is ready.
    ///
    /// # Errors
    ///
    /// The slides' drawing, the playback or the backend failing.
    pub fn ready(
        &self,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<C>,
    ) -> Result<bool, CanvasError> {
        let Some(scene) = self.scene.filter(|_| state.cache.source().is_some()) else {
            return Ok(true);
        };
        if !scene.is_change() {
            if !self.ahead || !self.rest_drawn_ahead(state) {
                return Ok(true);
            }
            return match self.rest_picture(ctx, rect, state, Need::Shown) {
                Ahead::Drawn(_) => Ok(true),
                Ahead::Standing(_) | Ahead::Waiting => Ok(false),
                Ahead::Failed(e) => Err(e),
            };
        }
        let all = AheadLimits {
            layers: usize::MAX,
            lay_out: true,
            pixels: None,
        };
        // A change refused for want of room is drawn in its frames, never waited for.
        Ok(matches!(
            self.prepare_scene(ctx, rect, state, all)?,
            Prepared::Ready | Prepared::Refused
        ))
    }

    /// Whether this canvas's slide rests and its picture at the size a canvas of `rect` shows it
    /// is drawn already. Asks for nothing, so a slide a show has gone over is shown when its
    /// picture is there and never drawn for it.
    pub fn rest_drawn(&self, ctx: &Context, rect: Rect, state: &PageState<C>) -> bool {
        let scale = self.rest_scale(ctx, rect, state);
        self.rest_drawn_ahead(state) && state.cache.pictured_by(ctx, &self.pages, self.index, scale)
    }

    /// [`Canvas::prepare`], answering how far the scene is drawn. A change between slides is
    /// drawn ahead from its frames at [`TRANSITION_SAMPLES`] points of its time, so a slide
    /// one of its frames does not draw (faded in from nothing at its start) is drawn too; a
    /// morph, whose shapes change in every frame, from the frame asked for alone.
    fn prepare_scene(
        &self,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<C>,
        ahead: AheadLimits,
    ) -> Result<Prepared, CanvasError> {
        match self.scene {
            Some(scene) => scene.prepare(self, ctx, rect, state, ahead),
            None => self.prepare_frame(ctx, rect, state, ahead),
        }
    }

    /// The picture at rest of this canvas's slide at the size a canvas of `rect` shows it, as
    /// far as it is drawn; asked for as `need` when it is not.
    fn rest_picture(
        &self,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<C>,
        need: Need,
    ) -> Ahead {
        let scale = self.rest_scale(ctx, rect, state);
        self.ask_picture(ctx, state, scale, need)
    }

    /// The picture of this canvas's page at `scale` from the cache, asked for as `need` when it is
    /// not drawn, from the page's own source when it has one ([`Canvas::ahead_from`]).
    fn ask_picture(
        &self,
        ctx: &Context,
        state: &mut PageState<C>,
        scale: f64,
        need: Need,
    ) -> Ahead {
        if let (Some(source), Some(key)) =
            (&self.source, Surface::page_key(&self.pages, self.index))
        {
            state.cache.draw_page_from(key, Arc::clone(source));
        }
        state
            .cache
            .picture_ahead_by(ctx, &self.pages, self.index, scale, need, true)
    }

    /// The device pixels a slide px a canvas of `rect` shows this slide at.
    fn rest_scale(&self, ctx: &Context, rect: Rect, state: &PageState<C>) -> f64 {
        let size = self.size_ahead(state);
        let zoom = self.zoom.unwrap_or(state.zoom);
        let t = PageTransform::place(
            &[size.into()],
            Arrangement::Single,
            PageTransform::space(rect, zoom, self.fit_margin),
            zoom,
            Vec2::ZERO,
            ctx.pixels_per_point(),
        );
        f64::from(t.scale * ctx.pixels_per_point())
    }

    /// Draws ahead the frame this canvas shows ([`Canvas::prepare_scene`]).
    ///
    /// # Errors
    ///
    /// The slide's drawing, its playback or the backend failing.
    pub fn prepare_frame(
        &self,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<C>,
        ahead: AheadLimits,
    ) -> Result<Prepared, CanvasError> {
        let asked = DrawnFor {
            edit: self.mode.edits(),
            ranges: self.scene.is_some_and(|s| s.drawn_for().ranges),
            units: self.scene.is_some_and(|s| s.drawn_for().units),
            parts: self.scene.is_some_and(|s| s.drawn_for().parts),
        };
        let drawer = self.pages;
        // A show's slide at rest is drawn ahead by the cache's threads at the scale it will
        // be shown at, off this frame; its picture lands for the frame that shows it.
        if self.ahead && self.scene.is_some() && self.rest_drawn_ahead(state) {
            return match self.rest_picture(ctx, rect, state, Need::Ahead) {
                Ahead::Failed(e) => Err(e),
                Ahead::Drawn(_) => Ok(Prepared::Ready),
                // Asked for, it is done here: the thread that draws it wakes the window.
                Ahead::Standing(_) | Ahead::Waiting => Ok(Prepared::Waiting),
            };
        }
        let laid_out = |state: &PageState<C>, index: usize| {
            ahead.lay_out || state.cache.holds_by(&self.pages, index, asked)
        };
        if !laid_out(state, self.index) {
            return Ok(Prepared::Ready);
        }
        let drawn = state.cache.drawn_by(&drawer, self.index, asked)?;
        let size = drawn.size();
        let zoom = self.zoom.unwrap_or(state.zoom);
        let pan = match self.zoom {
            Some(_) => Vec2::ZERO,
            None => state.pan,
        };
        let space = PageTransform::space(rect, zoom, self.fit_margin);
        let t = PageTransform::place(
            &[size.into()],
            Arrangement::Single,
            space,
            zoom,
            pan,
            ctx.pixels_per_point(),
        );
        let scale = f64::from(t.scale * ctx.pixels_per_point());
        // A picture at rest is the whole slide's raster: drawn ahead only when it fits.
        let whole = (size.0 * scale) * (size.1 * scale);
        let picture_fits = ahead.pixels.is_none_or(|p| whole <= p as f64);
        let Some(scene) = self.scene else {
            if picture_fits {
                state
                    .cache
                    .picture_by(ctx, &drawer, self.index, asked, scale)?;
            }
            return Ok(Prepared::Ready);
        };
        match scene.prepare_played(self, ctx, state, &drawn, asked, scale, ahead)? {
            Some(prepared) => Ok(prepared),
            None => {
                if picture_fits {
                    state
                        .cache
                        .picture_by(ctx, &drawer, self.index, asked, scale)?;
                }
                Ok(Prepared::Ready)
            }
        }
    }

    /// View mode drawn ahead: the slide placed by the size kept or the deck's, its picture
    /// as far as it is drawn, the hits marked, and the element under the pointer read from
    /// its drawing once that is kept.
    fn show_ahead(&self, ui: &Ui, state: &mut PageState<C>, rect: Rect, out: &mut CanvasOutput) {
        let size = self.size_ahead(state);
        if self.zoom.is_none() {
            self.zoom_input(ui, &out.response, state, size, rect);
        }
        if self.touch_pan {
            self.touch_input(ui, &out.response, state, size, rect);
        }
        let zoom = self.zoom.unwrap_or(state.zoom);
        let pan = match self.zoom {
            Some(_) => Vec2::ZERO,
            None => state.pan,
        };
        let space = PageTransform::space(rect, zoom, self.fit_margin);
        let t = PageTransform::place(
            &[size.into()],
            Arrangement::Single,
            space,
            zoom,
            pan,
            ui.ctx().pixels_per_point(),
        );
        out.transform = Some(t);
        out.page = Some(t.page_rect(size.into()));
        out.fits = rect.expand(0.5).contains_rect(t.page_rect(size.into()));
        let painter = ui.painter_at(rect);
        if let Some(shadow) = self.shadow {
            painter.add(shadow.as_shape(t.page_rect(size.into()), 0));
        }
        let scale = f64::from(t.scale * ui.ctx().pixels_per_point());
        let shown = self.ask_picture(ui.ctx(), state, scale, Need::Shown);
        // Once the slide shown is drawn, the slides a move on and a move back go to are drawn
        // ahead at its scale, so moving to one shows it drawn rather than its smaller
        // picture stretched while it is drawn. A show knows what its next press shows, which
        // its host draws ahead ([`Canvas::prepare`]).
        if matches!(shown, Ahead::Drawn(_)) && self.scene.is_none() {
            let neighbours = [self.index.checked_add(1), self.index.checked_sub(1)];
            for index in neighbours.into_iter().flatten() {
                if index < self.pages.page_count() {
                    let _ = state.cache.picture_ahead_by(
                        ui.ctx(),
                        &self.pages,
                        index,
                        scale,
                        Need::Ahead,
                        true,
                    );
                }
            }
        }
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let page = t.page_rect(size.into());
        match shown {
            Ahead::Drawn(texture) => {
                painter.image(texture, page, uv, Color32::WHITE);
                unshown::paint(
                    &painter,
                    page,
                    state.cache.unshown_by(texture),
                    self.unshown.as_ref(),
                );
            }
            Ahead::Standing(texture) => {
                painter.image(texture, page, uv, Color32::WHITE);
                unshown::paint(
                    &painter,
                    page,
                    state.cache.unshown_by(texture),
                    self.unshown.as_ref(),
                );
                out.standing = true;
            }
            Ahead::Waiting => out.waiting = true,
            Ahead::Failed(e) => out.error = Some(e),
        }
        for h in &state.highlights {
            h.paint(&painter, |x, y| t.to_screen(x, y), t.scale);
        }
        let key = Surface::page_key(&self.pages, self.index);
        out.hovered = out.response.hover_pos().and_then(|p| {
            let drawn = state.cache.kept(key?, self.index)?;
            let (x, y) = t.to_page(p);
            drawn.element_at(x, y).cloned()
        });
    }

    /// Read mode's input (`crate::edit::read`) on the slide `out` placed, and the selection
    /// drawn over it. The slide's drawing with its edit geometry is taken from the cache
    /// only once a press lands or while something is selected, so a slide only looked at
    /// draws nothing more than view mode.
    fn read_input(&self, ui: &Ui, state: &mut PageState<C>, out: &mut CanvasOutput, rect: Rect) {
        let Some(t) = out.transform else {
            return;
        };
        let mut counted = state.presses.of_frame(ui);
        // The frame's pointer events in order: a double click, or a whole drag, can land
        // within one frame, and each press is where its own event put it.
        let events: Vec<Pointed> = Pointed::of_frame(ui)
            .into_iter()
            .filter(|e| match e {
                Pointed::Press { at, .. } => lands(ui, &out.response, rect, *at),
                Pointed::Move(_) | Pointed::Release(_) => true,
            })
            .collect();
        let pressed = events.iter().any(|e| matches!(e, Pointed::Press { .. }));
        if !pressed && state.edit.selected.is_empty() {
            return;
        }
        let asked = DrawnFor {
            edit: true,
            ranges: false,
            units: false,
            parts: false,
        };
        let drawer = self.pages;
        let drawn = match state.cache.drawn_by(&drawer, self.index, asked) {
            Ok(d) => d,
            Err(e) => {
                out.error = Some(e);
                return;
            }
        };
        let slide: &dyn Answers = &*drawn;
        let zoomed = f64::from(t.scale);
        for event in events {
            let (button, modifiers, p) = match event {
                Pointed::Move(at) => {
                    state.edit.drag_words(slide, t.to_page(at));
                    continue;
                }
                Pointed::Release(at) => {
                    state.edit.drag_words(slide, t.to_page(at));
                    state.edit.drag = None;
                    continue;
                }
                Pointed::Press {
                    button,
                    modifiers,
                    at,
                } => (button, modifiers, at),
            };
            if !matches!(button, PointerButton::Primary | PointerButton::Secondary) {
                continue;
            }
            let (x, y) = t.to_page(p);
            let target = drawn.target(x, y, zoomed);
            let secondary = button == PointerButton::Secondary;
            // A second primary press near the first within the double-click delay selects
            // the word under it, in place of placing the anchor; two presses in one frame are
            // such a pair.
            let count = match secondary {
                true => 1,
                false => state.presses.count(&mut counted, p),
            };
            if count > 1 && state.edit.editing.is_some() {
                state.edit.read_word(slide, (x, y), count);
                continue;
            }
            out.intents.extend(
                state
                    .edit
                    .read_press(slide, target, (x, y), modifiers, secondary),
            );
            if count > 1 {
                state.edit.read_word(slide, (x, y), count);
            }
        }
        let at = out
            .response
            .interact_pointer_pos()
            .or(out.response.hover_pos());
        if ui.input(|i| i.pointer.primary_down())
            && let Some(p) = at
        {
            state.edit.drag_words(slide, t.to_page(p));
        }
        // Read mode takes no keyboard focus, so the host's keys (arrows that turn the slide)
        // stay the host's; Escape and ⌘A are read while no other widget has the keyboard.
        if !state.edit.selected.is_empty() && ui.memory(|m| m.focused().is_none()) {
            let events = ui.input(|i| i.events.clone());
            for event in events {
                out.intents.extend(state.edit.read_event(&event, slide));
            }
        }
        let size = drawn.size();
        let mut overlay = Overlay::of(&state.edit, slide, &t, size, None);
        // Reading draws the selection alone: no caret, handles or editing frame.
        overlay.caret = None;
        overlay.handles.clear();
        overlay.several.clear();
        overlay.group = None;
        overlay.editing = None;
        overlay.off_slide.clear();
        if state.edit.editing.is_some() {
            overlay.outlines.clear();
        }
        overlay.paint(&ui.painter_at(rect), None, &state.overlay_style);
        out.overlay = overlay;
    }

    /// A finger dragged over a zoomed slide larger than its space scrolls it.
    fn touch_input(
        &self,
        ui: &Ui,
        response: &Response,
        state: &mut PageState<C>,
        size: (f64, f64),
        rect: Rect,
    ) {
        let overhangs = PageTransform::clamp_pan(
            &[size.into()],
            Arrangement::Single,
            rect,
            state.zoom,
            Vec2::splat(f32::MAX),
        ) != Vec2::ZERO;
        if response.dragged() && overhangs && ui.input(|i| i.any_touches()) {
            state.pan = PageTransform::clamp_pan(
                &[size.into()],
                Arrangement::Single,
                rect,
                state.zoom,
                state.pan - response.drag_delta(),
            );
        }
    }

    /// The size in page px of the page shown as the cache keeps it, else as the pages state it;
    /// none past the last page.
    fn size_ahead(&self, state: &PageState<C>) -> (f64, f64) {
        state
            .cache
            .size_ahead_by(&self.pages, self.index)
            .unwrap_or_default()
    }

    /// Places the slide of this canvas, which has no drawing, in `rect` by the size the cache
    /// knows or the deck's, as [`Canvas::show`] places a slide it drew.
    fn place_undrawn(&self, ui: &Ui, state: &PageState<C>, rect: Rect, out: &mut CanvasOutput) {
        let size = self.size_ahead(state);
        let zoom = self.zoom.unwrap_or(state.zoom);
        let space = PageTransform::space(rect, zoom, self.fit_margin);
        let t = PageTransform::place(
            &[size.into()],
            Arrangement::Single,
            space,
            zoom,
            Vec2::ZERO,
            ui.ctx().pixels_per_point(),
        );
        out.transform = Some(t);
        out.page = Some(t.page_rect(size.into()));
        out.fits = rect.expand(0.5).contains_rect(t.page_rect(size.into()));
    }

    /// ⌘+, ⌘− and ⌘0 while no other widget has the keyboard and the host has not kept them
    /// ([`Canvas::without_zoom_keys`]), and scrolling over a slide larger than its space. A
    /// zoom step starts from the scale the slide is shown at now.
    fn zoom_input(
        &self,
        ui: &Ui,
        response: &Response,
        state: &mut PageState<C>,
        size: (f64, f64),
        rect: Rect,
    ) {
        let free = self.zoom_keys
            && ui
                .ctx()
                .memory(|m| m.focused().is_none_or(|id| id == response.id));
        if free {
            let space = PageTransform::space(rect, state.zoom, self.fit_margin);
            let shown = PageTransform::place(
                &[size.into()],
                Arrangement::Single,
                space,
                state.zoom,
                state.pan,
                ui.ctx().pixels_per_point(),
            )
            .scale;
            let (larger, smaller, fit) = ui.input_mut(|i| {
                (
                    ZOOM_IN.iter().any(|k| i.consume_shortcut(k)),
                    i.consume_shortcut(&ZOOM_OUT),
                    i.consume_shortcut(&ZOOM_FIT),
                )
            });
            if fit {
                state.zoom = Zoom::Fit;
            } else if larger || smaller {
                state.zoom = Zoom::step(shown, larger);
            }
        }
        if response.hovered() {
            let scrolled = ui.input(|i| i.smooth_scroll_delta);
            state.pan -= scrolled;
        }
        state.pan = PageTransform::clamp_pan(
            &[size.into()],
            Arrangement::Single,
            rect,
            state.zoom,
            state.pan,
        );
    }
}
