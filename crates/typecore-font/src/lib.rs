//! Fonts for TypeSlides: the faces a deck is measured and drawn in, the chain that picks one
//! for every run, shaping, and advance measurement.
//!
//! The faces read are the deck's own (embedded and from its `fonts/` folder), the faces
//! installed on the machine where the host turns them on ([`installed`], never in the wasm
//! build), the faces the host supplies as an index ([`hosted`], the way a page that runs the
//! wasm build reaches the machine's fonts), and the app font set pinned in `fonts/fonts.lock`
//! ([`app_fonts`]). With installed and hosted faces off, a deck measures alike natively, in
//! WASM and on every machine.
//!
//! ## Modules
//!
//! - [`app_fonts`] - the app font set, read on first request and checked against its pinned
//!   SHA-256, and [`DocumentFontResolver`], the deck's faces ahead of the set's.
//! - [`installed`] - the faces installed on the machine, indexed once per process
//!   ([`InstalledFonts`]), step 3 of the chain (not in the wasm build).
//! - [`hosted`] - the faces a host supplies as an index and fetches as text asks for them
//!   ([`HostedFonts`]), step 3 of the chain beside the installed faces.
//! - [`font_set`] - [`deck_resolver`], the chain a deck is measured and drawn through.
//! - [`mapping`] - the substitution table from Office families to the set's families.
//! - [`cjk_fallback`] - the glyph-link lists PowerPoint for Mac was measured to use for a
//!   character the run's face lacks.
//! - [`last_resort`] - the rule that picks which last-resort face draws a run.
//! - [`script_context`] - the theme's per-script faces, every script kept.
//! - [`fallback_metrics`] - character-width tables for a family no face answers for.
//! - [`symbol_faces`] - the Unicode characters a symbol face's characters stand for, drawn where
//!   no face answers for it.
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
//! let _ = typecore_font::MappedFontResolver::new(
//!     typecore_font::BufferFontResolver::default(),
//!     typecore_font::FontMapping::new(),
//! );
//! ```
//!
//! ```compile_fail
//! // CjkFallbackResolver must not be reachable from the public surface.
//! let _ = typecore_font::CjkFallbackResolver::new(
//!     typecore_font::BufferFontResolver::default(),
//!     typecore_font::CjkPlatform::Other,
//! );
//! ```

#![deny(missing_docs)]

pub mod app_fonts;
pub mod bidi;
pub mod bounds;
pub mod candidates;
pub mod caps;
pub mod cjk_fallback;
pub mod decoration;
pub mod drawn_fonts;
pub mod embedded;
pub mod embedding;
pub mod env;
pub mod extracted_metrics;
pub mod fallback;
pub mod fallback_metrics;
pub mod family_names;
pub mod font_file;
pub mod font_metric;
pub mod font_report;
pub mod font_resolver;
pub mod font_set;
mod hold;
pub mod hosted;
#[cfg(not(target_arch = "wasm32"))]
pub mod installed;
pub mod item_breaks;
pub mod kinsoku;
pub mod last_resort;
pub mod latin_defaults;
pub mod lazy;
pub mod line_metrics;
pub mod mapping;
pub mod memoising;
pub mod mtx;
pub mod name_table;
pub mod opentype;
pub mod script_context;
mod sfnt;
mod shaper;
pub mod shaping;
pub mod symbol_faces;
#[cfg(test)]
mod test_fonts;
pub mod text_engine;
pub mod text_measure;
pub mod text_measurer;
pub mod text_model;
pub mod text_path;
pub mod ttc;
pub mod variants;
pub mod web_font;
pub mod word_bounds;

pub use app_fonts::{
    AppFontError, AppFontFile, AppFontGroup, AppFontSource, AppFonts, AppLookup, AppStyle,
    ArrivingSource, DirectorySource, DocumentFontResolver, InstalledSeen, LAST_RESORT_FAMILIES,
    MemorySource, WaitingFace, app_font_files, app_font_groups,
};
pub use bidi::{base_is_rtl, char_levels, effective_alignment, visual_chars, visual_order};
pub use candidates::{
    ChainOrder, ChainStep, FontCandidate, FontChain, MeasuredRun, build_font_family_candidates,
    build_font_family_candidates_with, build_font_family_chain, build_font_family_value,
    build_font_family_value_with, escape_font_name, needs_script_split, resolve_run_face,
    script_font_slots,
};
pub use cjk_fallback::{CjkPlatform, GlyphLinkStyle, get_cjk_fallback_fonts, get_glyph_link_fonts};
pub use drawn_fonts::{
    DocumentFontUse, DrawingFonts, InstalledFamily, OwnFamily, SubstitutedFamily, WaitingGroup,
    Walk,
};
pub use extracted_metrics::{
    Face as ExtractedFace, extracted_face, extracted_faces, width_change_percent,
};
pub use fallback::{
    CharacterGlyphs, ClusterGlyph, FacedSegment, FallbackFaces, LinkedFaces, PieceView, RunGlyphs,
    character_glyphs, faced_run_segment, faced_segment, link_style_of,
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
pub use font_report::{
    DECK_GLYPH_LOOKUP, FontReport, FontStep, FontSubstitution, InstalledRecord, keep_row,
};
pub use font_resolver::{
    Answer, BareFamilyClaims, BufferFontResolver, ChainFontResolver, ChosenFaces, FontResolver,
    FontVariantResolver, LastResortResolver, standard_resolver_chain,
    standard_resolver_chain_reporting,
};
pub use font_set::{
    ParsedSetFont, SetFont, deck_resolver, deck_resolver_parsed, font_set_measurer,
    font_set_measurer_reporting,
};
pub use hosted::{HOSTED_GROUP, HostedFace, HostedFile, HostedFonts, HostedIndex, HostedLookup};
#[cfg(not(target_arch = "wasm32"))]
pub use installed::{InstalledFonts, InstalledIndex, os_font_directories, os_last_resort_families};
pub use kinsoku::{
    EastAsianBreaking, Kinsoku, KinsokuLevel, east_asian_language, forbids_break,
    forbids_break_for, forbids_break_in_run, forbids_spaced_break_in_run,
};
pub use last_resort::face_for_text;
pub use latin_defaults::{get_latin_os_defaults, get_missing_face_substitutes};
pub use lazy::{FaceList, Picked, Probe};
pub use mapping::{
    DEFAULT_FONT_MAPPING, FontMapping, ReplacementWidths, create_font_mapping,
    default_font_mapping, get_mapped_font, shared_font_mapping,
};
pub use memoising::{GLYPH_CACHE_BYTES, MeasureMemo, MemoisingMeasurer, RUN_CACHE_BYTES};
pub use name_table::{decode_mac_roman, name_record_text};
pub use opentype::{
    FontError, FontFace, all_face_family_names, display_family_names, face_fs_types,
};
pub use script_context::{CJK_SCRIPT_CODES, ScriptFontContext};
pub use shaping::{
    ADVANCE_GRID_PX, AdvanceGrid, KernThreshold, MissingGlyphAdvance, ShapeOptions, ShapedGlyph,
    glyph_advance_px, shape, shape_with_context, shaped_advance, shaped_advance_px,
    shapes_right_to_left, snap_advance_px, tracked_advance_px, tracking_step_px, upright_advance,
};
pub use text_engine::{RenderMode, TextEngine, TextEngineBuilder};
pub use text_measure::{
    EAST_ASIAN_QUOTES, EAST_ASIAN_SYMBOLS, HALFWIDTH_RATIO, OrientedPart, Script, TextPart,
    classify_script, classify_script_in, get_ascender_ratio, get_line_height_ratio,
    is_cjk_codepoint, is_complex_script_codepoint, is_east_asian_language,
    is_halfwidth_cjk_codepoint, is_hangul_codepoint, is_pua_codepoint, is_sym_pua_codepoint,
    measure_text_width, split_by_orientation, split_by_script, split_run_by_script, stands_upright,
};
pub use text_measurer::{
    AtomicRunBox, ColumnMeasurer, FontStyle, HandedFace, HeuristicTextMeasurer, KumimojiPiece,
    LineHeightSource, OpentypeTextMeasurer, PairedTextMeasurer, STACKED_CELL_PER_EXTENT,
    STACKED_GAP_ALLOWANCE_EM, StackedCell, TextMeasurer, UprightMeasurer, VERTICAL_COLUMN_PITCH,
    kumimoji_pieces, kumimoji_row_of, kumimoji_row_px, kumimoji_rows, stacked_cell_of,
    upright_centre_of, upright_glyph_centre_of,
};
pub use text_path::{
    DEFAULT_DECIMAL_PLACES, GlyphAdvances, OutlineCommand, UprightGlyph, UprightOutline,
    glyph_is_coloured, glyph_outline, glyphs_to_outline, glyphs_to_svg_path, outline_to_svg_path,
    text_to_outline, text_to_svg_path, text_to_svg_path_kerned, text_to_svg_path_with_precision,
    upright_char_outline, upright_char_to_svg_path,
};
pub use ttc::{extract_ttc_face, is_ttc, parse_font_data, ttc_face_count};
pub use variants::{pin_axes, resolve_styled};
pub use web_font::{WebFontError, sfnt_bytes};
pub use word_bounds::{WordSpan, word_around};
