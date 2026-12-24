//! What every document canvas shares, whatever the product: the egui widget that draws a page
//! in view, read and edit mode ([`Canvas`], with its state [`PageState`]), edit mode's state and
//! the intents it hands back ([`edit`]), the words of an input method drawn before they are
//! built ([`composed`]), the picture cache of the pages drawn and its drawing threads
//! ([`PageCache`], [`ahead`]), the surface a product lends the canvas (its pages, their keys and
//! how they are arranged), the map from a page to the screen, the look of edit mode's overlay
//! and the handles it draws, where a dragged element goes in a laid-out page, what a screen
//! reader reads of a page, and the font chain a document's words are drawn with. A product
//! gives the canvas its pages ([`PageDrawer`] and [`Surface`]) and the store of their drawings
//! ([`PageStore`]); a page it plays is a [`Scene`].

pub mod ahead;
pub mod canvas;
pub mod composed;
pub mod crop_marks;
pub mod drag_tip;
pub mod drawn;
pub mod edit;
pub mod error;
pub mod fonts;
pub mod group_frame;
pub mod handle;
pub mod highlight;
pub mod hit;
pub mod host_pixels;
pub mod layout_marks;
pub mod layout_preview;
pub mod linked_marks;
pub mod more_marks;
pub mod owner_keys;
pub mod page;
pub mod place;
pub mod point_marks;
pub mod pointed;
mod pointer_icon;
mod presses;
pub mod reach;
pub mod reading;
pub mod room_marks;
pub mod scene;
pub mod spacing_marks;
pub mod style;
pub mod surface;
pub mod track_marks;
pub mod transform;
pub mod unshown;
pub mod view_lines;

pub use ahead::{DRAWERS, IMAGE_BUDGET};
pub use canvas::{
    AheadLimits, Canvas, CanvasOutput, CellsHeld, Ghost, HANDLE_REACH, Mode, Overlay, PageState,
    TEXT_ENTRY_LOG,
};
pub use composed::ComposeWork;
pub use crop_marks::{CropMarks, Grip};
pub use drag_tip::{DragTip, DragWords, Dragging, TipLabels, TipWords};
pub use drawn::{Ahead, CacheWork, DRAWN_LIMIT, PICTURE_BUDGET, PageCache, PageStore};
pub use edit::{
    Asked, Attach, Cells, ChangedText, Composer, Composition, CropPart, Cropped, Cropping, Drag,
    Dragged, Drawing, Edge, EditState, Editing, Ended, Ending, Flip, GUIDE_REACH, Grid,
    HeldRelease, Intent, Joining, Leaving, LinkKind, LinkedText, Measure, NewGap, NewPadding,
    NewSize, NewSpan, NewTracks, PATH_CLOSES, PathTool, PointEdit, PointPart, Points, PressedText,
    Retouched, SCALE_STEP, SITE_REACH, SMART_OVERHANG, SMART_REACH, Settled, SmartLine, StandIn,
    Steps, Still, Stop, TrackChange, Trigger, UNSETTLED_LIMIT, Unsettled, UnsettledEdits, Whole,
    Words, takes_points, trigger_of,
};
pub use error::CanvasError;
pub use fonts::FontChain;
pub use group_frame::{FrameHold, GroupFrame};
pub use handle::{End, GROUP_GAP, Handle, ROTATION_REACH, Side};
pub use highlight::{Highlight, HighlightArea, MarkSlot};
pub use hit::{Answers, LINE_REACH, Laid, Target, hit_rule};
pub use host_pixels::{
    Answer as PixelsAnswer, MAX_PENDING_PIXEL_BYTES, MAX_PIXEL_REQUESTS, MAX_PIXELS_AREA,
    MAX_PIXELS_SIDE, Pixels,
};
pub use layout_marks::{LayoutLabels, LayoutMark, LayoutStanding, LayoutTag};
pub use layout_preview::{LayoutPreview, PreviewMarks, PreviewedLayout};
pub use linked_marks::{ChangedMark, LinkedMark};
pub use more_marks::MoreMark;
pub use owner_keys::{KeysAsked, OwnerKey, OwnerKeys};
pub use page::{DrawnFor, Need, PageDrawer, PageDrawing, PageSource};
pub use place::{
    Carried, CellMark, Drop, Gap, Held, KeyedLayout, LEAVE_REACH, Mark, PageLayout, Past, Place,
    Rest, Shortened, Track,
};
pub use point_marks::PointMarks;
pub use reading::Reading;
pub use room_marks::{Lack, RoomMark, RoomPressed};
pub use scene::{Prepared, Scene};
pub use spacing_marks::{GapMark, PaddingMark};
pub use style::{HandleShape, OverlayStyle};
pub use surface::{PageId, SHOWN_OTHERWISE, Surface, build_key};
pub use track_marks::{BorderMark, HeadMark, TrackMarks, TrackPressed, TrackSaid};
pub use transform::{Arrangement, PageBox, PageTransform, ZOOM_STEPS, Zoom};
pub use typecore_layout::GridTracks;
pub use unshown::{UnshownMark, UnshownStyle};
pub use view_lines::{Guide, MIN_GAP, ViewLines, gridline_step};
