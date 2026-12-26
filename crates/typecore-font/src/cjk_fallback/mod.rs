// Same rationale as `mapping.rs` / `fallback_metrics.rs` - OOXML / OS
// font names are mixed-case proper nouns, not code identifiers.
#![allow(clippy::doc_markdown)]

//! Per-OS local CJK fallback chains for mapped Noto family names.
//!
//! When [`crate::mapping::get_mapped_font`] yields e.g. `Noto Sans JP`
//! but the host has no Noto installed, the renderer walks the chain
//! returned here and registers each entry as the next-best face.
//!
//! ## Ordering rule (project-explicit)
//!
//! Each chain is ordered:
//!
//! 1. **OS-preinstalled fonts first** - fonts that ship with the OS
//!    distribution itself (Apple's macOS, Microsoft's Windows, the
//!    Noto / `WenQuanYi` packages typically pulled in by Linux desktop
//!    environments). These are "almost certainly available" without
//!    user / admin action.
//! 2. **Commonly-installed OSS / community fonts** - popular OSS
//!    families a host *might* have installed but that are not part of
//!    the OS image (Pretendard, Nanum, Source Han, IPA on Linux).
//!    These are "likely available on developer machines".
//! 3. **Pan-CJK Noto aliases** - last resort, in case the host has
//!    only the pan-CJK Noto file installed instead of the language-
//!    standalone variant.
//!
//! The previous revision (Rust port) put Pretendard at the top of the
//! macOS Korean chain even though Pretendard is not preinstalled - //! Apple SD Gothic Neo is. The new ordering corrects that.
//!
//! ## CJK Script Equality
//!
//! All four CJK scripts (Jpan / Hang / Hans / Hant) get full
//! coverage on every supported platform, per the CJK Script Equality
//! rule: no script may be silently dropped at the resolver level, so
//! Chinese and Linux Japanese entries are populated with the same
//! care as Japanese and macOS/Windows entries.
//!
//! Linux Japanese carries Source Han Sans JP / Serif JP / IPAGothic /
//! IPAMincho / pan-CJK aliases, even though a Linux Noto install
//! usually ships JP directly and this chain rarely fires: it costs
//! ~10 entries, and prevents a silently-empty chain when a Linux user
//! has Noto in a non-default location.

use crate::text_measure::Script;

mod linux;
mod macos;
mod windows;

use linux::*;
use macos::*;
use windows::*;

/// The machine whose PowerPoint a fallback list was measured on.
///
/// Never read from the host: the reference is PowerPoint for Mac, so a deck is measured with
/// [`Self::MacOs`] wherever it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CjkPlatform {
    /// Apple macOS.
    MacOs,
    /// Microsoft Windows.
    Windows,
    /// Linux distributions.
    Linux,
    /// Any other target - yields empty fallback lists, since no
    /// per-platform chain is defined for it.
    Other,
}

/// Returns a unified platform fallback chain for `mapped_font_name`,
/// concatenating every platform's preinstalled / OSS / pan-CJK
/// fallbacks in a single order so the resulting SVG `font-family`
/// chain, and on the native viewer the resolver chain, is the same
/// regardless of which OS is parsing. The tables began with the CJK
/// families and carry the Indic and Thai families a theme declares as
/// well, in the same form.
///
/// CSS / WebView font matching picks the first listed family the host
/// actually has, so the unified chain naturally degrades:
///
/// - Windows host: `Malgun Gothic` / `Yu Gothic` / `Microsoft YaHei`
///   wins (preinstalled).
/// - macOS host: `Apple SD Gothic Neo` / `Hiragino Sans` /
///   `PingFang SC` wins (preinstalled).
/// - macOS host with Office installed: the Windows-native family
///   installed via Office wins (matches PowerPoint's render of the
///   same deck on Windows).
/// - Linux host: Noto / Source Han / IPA wins (commonly installed via
///   distro fontconfig defaults).
///
/// Order: Windows-native first (most decks are authored on Windows so
/// the original PPT font is the closest visual match), macOS-native
/// second, Linux community OSS / pan-CJK third. Within each section
/// the per-OS table's existing order is preserved. Duplicates are
/// filtered out.
///
/// `platform` is currently ignored - kept in the signature for source
/// compatibility with callers that already pass `CjkPlatform::current()`
/// and to leave room for future per-platform reordering. Returns an
/// owned `Vec` rather than a `&'static [&str]` because the unified
/// chain is materialised on the fly. Callers iterate the result and
/// the allocation cost is negligible (under ten string-pointers per
/// lookup).
#[must_use]
pub fn get_cjk_fallback_fonts(_platform: CjkPlatform, mapped_font_name: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    let mut seen: std::collections::HashSet<&'static str> = std::collections::HashSet::new();
    let push_chain = |chain: &'static [&'static str],
                      out: &mut Vec<&'static str>,
                      seen: &mut std::collections::HashSet<&'static str>| {
        for f in chain {
            if seen.insert(*f) {
                out.push(*f);
            }
        }
    };
    let lookup = |table: &'static [(&'static str, &'static [&'static str])]| {
        for (key, fallbacks) in table {
            if *key == mapped_font_name {
                return *fallbacks;
            }
        }
        &[] as &'static [&'static str]
    };
    push_chain(lookup(WINDOWS_FALLBACKS), &mut out, &mut seen);
    push_chain(lookup(MACOS_FALLBACKS), &mut out, &mut seen);
    push_chain(lookup(LINUX_FALLBACKS), &mut out, &mut seen);
    out
}

/// The letterform of the face a run draws in, which picks the list
/// [`get_glyph_link_fonts`] answers with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum GlyphLinkStyle {
    /// A face without serifs, or one whose letterform is not stated.
    #[default]
    Sans,
    /// A serif face: a Latin text serif, a Mincho, a Myeongjo, a Song.
    Serif,
}

/// The faces PowerPoint draws a character of `script` in when the face
/// chosen for its run lacks it, in the order it asks them, on `platform`.
///
/// One list for every East Asian character, Hangul, kana and Han alike:
/// the list does not pick a face by the character's script, it picks the
/// first face that carries the character (CJK equality: Jpan, Hang, Hans
/// and Hant are each measured below). The face chosen for the run picks
/// the list by its letterform.
///
/// macOS, measured in PowerPoint 16.113.4 for Mac (each reference PDF's
/// embedded font read back against the faces' `cmap`s):
///
/// - Sans: `Malgun Gothic`, then `MS Gothic`, then `Microsoft JhengHei`.
///   In a Calibri run, Hangul `한글` (corpus `generated/korean-bullets`
///   slide 2, Hang), `仮名文字` (`generated/japanese-bullets` slide 2,
///   Jpan), `化字` (`generated/simplified-chinese-bullets` slide 2, Hans)
///   and `正體字` (`generated/traditional-chinese-bullets` slide 2, Hant)
///   were drawn in Malgun Gothic, which carries them, although MS Gothic
///   and Microsoft JhengHei carry the Han ones too. `简`, which Malgun
///   Gothic and MS Gothic lack, was drawn in Microsoft JhengHei (same
///   slide, Hans). In a Malgun Gothic run, `縦` (the feature deck's
///   `text/vertical`, Jpan) and `划` (its `text/underlines-cjk`, Hans), which
///   Malgun Gothic lacks and both MS Gothic and Microsoft JhengHei carry,
///   were drawn in MS Gothic.
/// - Serif: `Batang`, then `MS Mincho`. In a run whose East Asian face is
///   Times New Roman, katakana `ゾ` and fullwidth `ＧＨＱ` were drawn in
///   Batang, which carries them as MS Mincho does, and `々`, which Batang
///   lacks, in MS Mincho (corpus `poi/with_japanese` slide 1, Jpan).
///
/// Thai, measured the same way: Thai letters in a Calibri run were drawn
/// in Leelawadee UI and not in the theme's `Thai` entry, Angsana New
/// (corpus `generated/thai-bullets` slide 2), whatever the run's
/// letterform. Every other complex script has no list: a Devanagari word
/// in the same place was drawn in the theme's `Deva` entry
/// (`generated/devanagari-bullets` slide 2), which the fallback asks
/// after the declared faces.
///
/// Windows and Linux have no measured list and answer none, which leaves
/// a missing character to the faces the host declared.
#[must_use]
pub fn get_glyph_link_fonts(
    platform: CjkPlatform,
    style: GlyphLinkStyle,
    script: Script,
) -> &'static [&'static str] {
    if platform != CjkPlatform::MacOs {
        return &[];
    }
    if script == Script::Thai {
        return &["Leelawadee UI"];
    }
    if !script.is_ea() || script == Script::Pua {
        return &[];
    }
    match style {
        GlyphLinkStyle::Sans => &["Malgun Gothic", "MS Gothic", "Microsoft JhengHei"],
        GlyphLinkStyle::Serif => &["Batang", "MS Mincho"],
    }
}

#[cfg(test)]
mod tests;
