//! Fonts for SlideGlance: the faces a deck is measured and drawn in, the chain that picks one
//! for every run, shaping, and advance measurement.
//!
//! Only faces handed in are ever read: the deck's own (embedded and from its `fonts/` folder)
//! and the app font set pinned in `fonts/fonts.lock` ([`app_fonts`]). Nothing installed on the
//! machine is read, so a deck measures alike natively, in WASM and on every machine.
//!
//! ## Modules
//!
//! - [`app_fonts`] - the app font set, read on first request and checked against its pinned
//!   SHA-256, and [`DeckFontResolver`], the deck's faces ahead of the set's.
//! - [`font_set`] - [`deck_resolver`], the chain a deck is measured and drawn through.
//! - [`mapping`] - the substitution table from Office families to the set's families.
//! - [`cjk_fallback`] - the glyph-link lists PowerPoint for Mac was measured to use for a
//!   character the run's face lacks.
//! - [`last_resort`] - the rule that picks which last-resort face draws a run.
//! - [`script_context`] - the theme's per-script faces, every script kept.
//! - [`fallback_metrics`] - character-width tables for a family no face answers for.
//! - [`text_measurer`] - measurers over a resolver chain, among them [`PairedTextMeasurer`],
//!   which measures in the face the renderer draws.
//! - [`text_wrap`], [`text_block`], [`paragraph_room`] - line breaking and paragraph layout.
//! - [`opentype`] - `ttf-parser` wrapper that owns the font bytes.
//!
//! ## CJK Script Equality
//!
//! This crate treats `Jpan`, `Hang`, `Hans`, and `Hant` symmetrically per
//! the project rule in `CLAUDE.md`. Affected modules document the
//! requirement inline.
//!
//! ## Demoted resolvers (KDD-20)
//!
//! `MappedFontResolver` and `CjkFallbackResolver` are intentionally
//! `pub(crate)`: external callers compose chains via the public
//! [`standard_resolver_chain`] factory. The doc-tests below verify the
//! demotion holds.
//!
//! ```compile_fail
//! // MappedFontResolver must not be reachable from the public surface.
//! let _ = slideglance_font::MappedFontResolver::new(
//!     slideglance_font::BufferFontResolver::default(),
//!     slideglance_font::FontMapping::new(),
//! );
//! ```
//!
//! ```compile_fail
//! // CjkFallbackResolver must not be reachable from the public surface.
//! let _ = slideglance_font::CjkFallbackResolver::new(
//!     slideglance_font::BufferFontResolver::default(),
//!     slideglance_font::CjkPlatform::Other,
//! );
//! ```

#![deny(missing_docs)]

pub mod app_fonts;
pub mod bidi;
pub mod candidates;
pub mod caps;
pub mod cjk_fallback;
mod decimal;
pub mod decoration;
pub mod extracted_metrics;
pub mod fallback;
pub mod fallback_metrics;
pub mod family_names;
pub mod font_file;
pub mod font_metric;
pub mod font_report;
pub mod font_resolver;
pub mod font_set;
pub mod item_breaks;
pub mod kinsoku;
pub mod last_resort;
pub mod latin_defaults;
pub mod line_metrics;
pub mod mapping;
pub mod memoising;
pub mod name_table;
pub mod opentype;
pub mod paragraph_room;
pub mod script_context;
mod shaper;
pub mod shaping;
#[cfg(test)]
mod test_fonts;
pub mod text_block;
pub mod text_engine;
pub mod text_measure;
pub mod text_measurer;
pub mod text_model;
pub mod text_path;
pub mod text_wrap;
pub mod ttc;
pub mod variants;
pub mod web_font;
pub mod word_bounds;

pub use app_fonts::{
    AppFontError, AppFontFile, AppFontSource, AppFonts, AppStyle, DeckFontResolver,
    DirectorySource, LAST_RESORT_FAMILIES, MemorySource, app_font_files,
};
pub use bidi::{effective_alignment, visual_order};
pub use candidates::{
    ChainOrder, ChainStep, FontCandidate, FontChain, MeasuredRun, build_font_family_candidates,
    build_font_family_candidates_with, build_font_family_chain, build_font_family_value,
    build_font_family_value_with, escape_font_name, needs_script_split, resolve_run_face,
    script_font_slots,
};
pub use cjk_fallback::{CjkPlatform, GlyphLinkStyle, get_cjk_fallback_fonts, get_glyph_link_fonts};
pub use extracted_metrics::{
    Face as ExtractedFace, extracted_face, extracted_faces, width_change_percent,
};
pub use fallback::{
    FacedSegment, FallbackFaces, LinkedFaces, PieceView, faced_run_segment, faced_segment,
    link_style_of,
};
pub use fallback_metrics::{FontMetrics, get_font_metrics, get_metrics_fallback_font};
pub use family_names::{
    FamilyNames, face_family_names, face_is_symbol, file_family_names, picked_families,
};
pub use font_file::{FontFile, FontFileError, FontSource};
pub use font_metric::{
    FontMetricVector, MetricResolver, Panose, family_of, find_best_metric_match,
    known_metric_fonts, metric_distance, metric_for_family,
};
pub use font_report::{FontReport, FontStep, FontSubstitution};
pub use font_resolver::{
    Answer, BareFamilyClaims, BufferFontResolver, ChainFontResolver, FontResolver,
    FontVariantResolver, LastResortResolver, standard_resolver_chain,
    standard_resolver_chain_reporting,
};
pub use font_set::{SetFont, deck_resolver, font_set_measurer, font_set_measurer_reporting};
pub use kinsoku::{
    EastAsianBreaking, Kinsoku, KinsokuLevel, east_asian_language, forbids_break,
    forbids_break_for, forbids_break_in_run, forbids_spaced_break_in_run,
};
pub use last_resort::face_for_text;
pub use latin_defaults::{get_latin_os_defaults, get_missing_face_substitutes};
pub use mapping::{
    DEFAULT_FONT_MAPPING, FontMapping, create_font_mapping, default_font_mapping, get_mapped_font,
};
pub use memoising::{MemoisingMeasurer, RUN_CACHE_BYTES};
pub use name_table::{decode_mac_roman, name_record_text};
pub use opentype::{
    FontError, FontFace, all_face_family_names, display_family_names, face_fs_types,
};
pub use paragraph_room::{
    ParagraphColumn, ParagraphRoom, format_auto_num, has_visible_bullet, paragraph_rooms,
};
pub use script_context::{CJK_SCRIPT_CODES, ScriptFontContext};
pub use shaping::{
    ADVANCE_GRID_PX, KernThreshold, MissingGlyphAdvance, ShapeOptions, ShapedGlyph,
    glyph_advance_px, shape, shape_with_context, shaped_advance, shaped_advance_px,
    snap_advance_px, tracked_advance_px, tracking_step_px, upright_advance,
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
    shrink_to_fit_scale, text_block_height, word_strips,
};
pub use text_engine::{RenderMode, TextEngine, TextEngineBuilder};
pub use text_measure::{
    HALFWIDTH_RATIO, Script, TextPart, classify_script, get_ascender_ratio, get_line_height_ratio,
    is_cjk_codepoint, is_complex_script_codepoint, is_halfwidth_cjk_codepoint, is_hangul_codepoint,
    is_pua_codepoint, is_sym_pua_codepoint, measure_text_width, split_by_script,
};
pub use text_measurer::{
    AtomicRunBox, ColumnMeasurer, FontStyle, HandedFace, HeuristicTextMeasurer, KumimojiPiece,
    LineHeightSource, OpentypeTextMeasurer, PairedTextMeasurer, STACKED_CELL_PER_EXTENT,
    STACKED_GAP_ALLOWANCE_EM, StackedCell, TextMeasurer, UprightMeasurer, VERTICAL_COLUMN_PITCH,
    kumimoji_pieces, kumimoji_row_of, kumimoji_row_px, kumimoji_rows, stacked_cell_of,
    upright_centre_of, upright_glyph_centre_of,
};
pub use text_path::{
    DEFAULT_DECIMAL_PLACES, GlyphAdvances, UprightGlyph, glyphs_to_svg_path, text_to_svg_path,
    text_to_svg_path_kerned, text_to_svg_path_with_precision, upright_char_to_svg_path,
};
pub use text_wrap::{
    DEFAULT_FONT_SIZE, LineSegment, WrapColumn, WrappedLine, char_tracking_px,
    clamped_char_advances, column_holding, run_has_content, tracked_run_width, tracking_px,
    wrap_paragraph, wrap_paragraph_with_chain, wrap_paragraph_with_first_line,
};
pub use ttc::{extract_first_ttc_face, extract_ttc_faces, is_ttc, parse_font_data, ttc_face_count};
pub use variants::{pin_axes, resolve_styled};
pub use web_font::{WebFontError, sfnt_bytes};
pub use word_bounds::{WordSpan, word_around};
