//! Text every document lays out: paragraph layout, line breaking, autofit, chart text, and the
//! editing geometry an editor asks for (caret, selection rectangles, hit tests) together with the
//! text editing operations. A product fills the text model from its own inheritance.
//!
//! The editor never measures text another way; every answer about where text is comes from here.

// The model's types nest deeply enough that proving a static body Sync takes more than the default.
#![recursion_limit = "256"]

pub mod applied;
pub mod autofit;
pub mod body;
pub mod chart;
pub mod drawn;
pub mod editing;
pub mod leaf;
pub mod memo;
pub mod terms;

mod decimal;
pub mod math_measurer;
pub mod outline;
pub mod paragraph_room;
pub mod text_block;
pub mod text_wrap;
pub mod units;
pub mod writing;

pub use math_measurer::{EQUATION_BOX_CACHE_BYTES, EquationFace, MathMeasurer, math_markup};
pub use memo::{LayoutMemo, LayoutWork};
pub use paragraph_room::{
    ParagraphColumn, ParagraphRoom, format_auto_num, has_visible_bullet, paragraph_rooms,
};
pub use text_block::{
    AtomicLine, BlockAnchor, BlockBox, BlockLayout, BlockLine, EQUATION_DEEP_LINE_ABOVE_EM,
    EQUATION_LINE_ASCENDER_RATIO, EQUATION_ROOM_ABOVE_EM, EQUATION_SET_LINE_BELOW_EM,
    EQUATION_SET_LINE_MARGIN_EM, LineEnding, LineGlyph, PlacedLine, SegmentLike, WordStrip,
    atomic_line_ascent_pt, atomic_line_extent_pt, baseline_on_whole_point_pt,
    compute_line_natural_height, default_ascender_ratio_of, default_font_size_of,
    fixed_line_height_pt, get_default_line_height_ratio, get_line_spacing, get_paragraph_font_size,
    layout_paragraphs, layout_paragraphs_with, line_ending, line_glyphs, line_height_pt,
    paragraphs_height, place_paragraphs, resolve_spacing_px, resolve_spacing_px_opt,
    text_block_height, word_strips,
};
pub use text_wrap::incremental::{WrapMemo, WrapWork};
pub use text_wrap::{
    DEFAULT_FONT_SIZE, LineSegment, WrapColumn, WrappedLine, char_tracking_px,
    clamped_char_advances, column_holding, run_has_content, tracked_run_width, tracking_px,
    wrap_paragraph, wrap_paragraph_in, wrap_paragraph_with_chain, wrap_paragraph_with_first_line,
};
