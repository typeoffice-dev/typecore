// Wrapping every product / family name in `<backticks>` would litter the
// rustdoc table cells without adding clarity for OOXML font names, which
// are inherently mixed-case proper nouns rather than code identifiers.
#![allow(clippy::doc_markdown)]

//! User-overridable font name mapping.
//!
//! Maps PPTX font family names (e.g. `Calibri`, `Yu Gothic`,
//! `맑은 고딕`, `微软雅黑`, `PMingLiU`) onto the families of the app
//! font set ([`crate::app_fonts`]), so a deck that carries none of its
//! faces is measured and drawn in a face the app holds, without the
//! original Microsoft / Apple / Hanyang / Founder licensed bytes.
//!
//! ## Mapping rules (project-explicit)
//!
//! This table is written from a principled classification rather than
//! grown ad hoc, so it avoids a Japanese-leaning bias and arbitrary
//! inclusions or omissions:
//!
//! ### Classification axes
//!
//! 1. **Script** - `Latin` / `Japanese (Jpan)` / `Korean (Hang)` /
//!    `Simplified Chinese (Hans)` / `Traditional Chinese (Hant)`.
//! 2. **Style** - `sans-serif` (gothic / heiti / 黑体) /
//!    `serif` (mincho / song / myeongjo / kai / 楷).
//!
//! ### Mapping targets
//!
//! - **Latin**: Microsoft Core fonts → metric-compatible faces of the
//!   app set, so PowerPoint layout (line breaks, frame size) survives
//!   the swap.
//!
//!   | original | target |
//!   |----------|--------|
//!   | Calibri / Calibri Light | Carlito |
//!   | Arial / Helvetica / Arimo | Liberation Sans |
//!   | Times / Times New Roman / Tinos | Liberation Serif |
//!   | Courier / Courier New / Cousine | Liberation Mono |
//!   | Cambria                 | Caladea |
//!   | Segoe UI                | Selawik |
//!   | Cambria Math            | STIX Two Math |
//!
//!   Consolas has no metric clone and takes Liberation Mono so code
//!   stays monospaced; its advance (0.55 em) is narrower than Liberation
//!   Mono's (0.6 em), so a line set in it is laid out wider. Tahoma,
//!   Verdana, Georgia and the like are left unmapped: a run naming one
//!   goes on down the chain to PowerPoint's measured substitute for an
//!   absent face ([`crate::latin_defaults::get_missing_face_substitutes`]).
//!
//!   One family is mapped on a measurement rather than on metrics:
//!   Aptos, Office's default since 2023, has no metric clone, and the
//!   corpus reads a deck set in it closer to LibreOffice's page when it
//!   is drawn in Arial, the default it replaced, than when it falls
//!   through to the platform's sans (`SlideGlance/slideglance:testing/corpus/sweeps/
//!   f15-four-families.md` in SlideGlance 1, condition `aptos-arial`).
//!   It therefore takes Arial's substitute, Liberation Sans.
//!
//! - **Complex scripts**: the Arabic, Hebrew, Devanagari and Thai
//!   families a PowerPoint theme declares → the app set's Noto Sans
//!   face of that script.
//!
//! - **CJK**: every script + style cell maps to one consistent Noto
//!   target. Eight cells, eight Noto faces.
//!
//!   | script / style       | target          |
//!   |----------------------|-----------------|
//!   | Japanese sans-serif  | `Noto Sans JP`  |
//!   | Japanese serif       | `Noto Serif JP` |
//!   | Korean sans-serif    | `Noto Sans KR`  |
//!   | Korean serif         | `Noto Serif KR` |
//!   | Simplified Chinese sans-serif | `Noto Sans SC`  |
//!   | Simplified Chinese serif      | `Noto Serif SC` |
//!   | Traditional Chinese sans-serif | `Noto Sans TC`  |
//!   | Traditional Chinese serif      | `Noto Serif TC` |
//!
//! The spec's `Noto Serif CJK JP` quirk for Japanese mincho, which
//! would map it to the pan-CJK file while every other cell uses a
//! standalone one, is removed: every CJK cell uses the
//! language-standalone Noto file.
//!
//! ### Mapping keys (sources surveyed for each cell)
//!
//! - **Microsoft** - Office preinstalled families (Latin, Mincho,
//!   Gothic, Yu, Meiryo, Malgun, Dotum, Gulim, Batang, Gungsuh,
//!   Microsoft YaHei / JhengHei, SimSun / SimHei, MingLiU, PMingLiU,
//!   DFKai-SB, …). All localized aliases (`MS 明朝` ↔ `MS Mincho`,
//!   `맑은 고딕` ↔ `Malgun Gothic`, `微軟正黑體` ↔ `Microsoft JhengHei`).
//! - **Apple / macOS** - Hiragino (Pro / ProN / Std / StdN), Apple SD
//!   Gothic Neo, AppleGothic / AppleMyungjo, PingFang SC / TC / HK,
//!   Heiti / Songti / STHeiti / STSong / STFangsong / STKaiti.
//! - **System legacy** - Dotum / Gulim / Batang / Gungsuh + their
//!   `Che` variants and Hangul aliases.
//! - **Naver Nanum** - NanumGothic / NanumBarunGothic / NanumSquare /
//!   NanumSquareRound / NanumGothicCoding / NanumMyeongjo + Hangul
//!   aliases.
//! - **Adobe Source Han** - every language tag (J / JP / Japanese /
//!   K / KR / Korean / CN / SC / Simplified Chinese / TW / TC / HK /
//!   Traditional Chinese) for both `Source Han Sans` and
//!   `Source Han Serif`, plus Japanese / Chinese display names
//!   (`源ノ角ゴシック`, `源ノ明朝`, `思源黑体`, `思源宋体`).
//! - **Community** - Pretendard (+ JP variant routed to JP),
//!   Spoqa Han Sans, M PLUS 1p, IPA Gothic / Mincho, KoPub, 함초롬바탕
//!   / 함초롬돋움, HCR Batang / Dotum.
//! - **Hanyang (HY)** - Korean publishing-industry standard
//!   (`HY견고딕`, `HYHeadLineM`, `HY견명조`, `HYMyeongJo`, `HY궁서`).
//! - **Founder (FZ)** - Chinese publishing-industry standard
//!   (`FZHei-B01`, `FZShuSong-Z01`, 方正黑体 / 方正书宋).
//!
//! ### Pan-CJK alias normalization
//!
//! `Noto {Sans,Serif} CJK {JP,KR,SC,TC,HK}` → `Noto {Sans,Serif} {JP,KR,SC,TC}`
//! (HK collapses to TC). The standalone names are the targets every
//! table here keys on; the app set holds the pan-CJK files, which
//! answer to the standalone name of their region as well (the `also`
//! field of `fonts/fonts.lock`), the two being one design with one set
//! of metrics.
//!
//! ## Lookup semantics
//!
//! [`get_mapped_font`] resolution order (unchanged from previous
//! revisions):
//!
//! 1. Exact match on the raw input.
//! 2. Full-width → half-width normalization (`U+FF01..U+FF5E` → ASCII,
//!    `U+3000` → space), then exact match. PowerPoint themes
//!    occasionally emit `ＭＳ Ｐゴシック` instead of `MS Pゴシック`.
//! 3. ASCII-lowercase comparison after full-width normalization,
//!    against every key in the table.
//!
//! Returning `None` means "no entry" - callers go on down the chain.

use std::collections::BTreeMap;
use std::sync::OnceLock;

mod default_table;
mod widths;

pub use default_table::*;
pub use widths::ReplacementWidths;

/// Builds the default mapping table.
///
/// Single source of truth is [`DEFAULT_FONT_MAPPING`]; this function
/// just materializes it into a `BTreeMap` so callers can pass it
/// straight to [`get_mapped_font`] or merge user overrides.
#[must_use]
pub fn default_font_mapping() -> FontMapping {
    DEFAULT_FONT_MAPPING
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

/// The default mapping table, made once and read by everyone who changes nothing in it: a
/// document's faces are put together again for each of its builds, and none of them makes a
/// table of its own.
#[must_use]
pub fn shared_font_mapping() -> &'static FontMapping {
    static TABLE: OnceLock<FontMapping> = OnceLock::new();
    TABLE.get_or_init(default_font_mapping)
}

/// Merges user-supplied mappings on top of the default table.
///
/// User entries with the same key override the default. With `None` /
/// empty, returns a fresh copy of [`default_font_mapping`].
#[must_use]
pub fn create_font_mapping<I>(user: Option<I>) -> FontMapping
where
    I: IntoIterator<Item = (String, String)>,
{
    let mut mapping = default_font_mapping();
    if let Some(entries) = user {
        for (k, v) in entries {
            mapping.insert(k, v);
        }
    }
    mapping
}

/// Resolves a PPTX font name through the mapping table.
///
/// Returns `None` when no entry matches; callers go on down the chain.
/// Lookup order:
///
/// 1. Exact match against the raw input.
/// 2. Full-width → half-width normalization, then exact match.
/// 3. ASCII-lowercase comparison after full-width normalization,
///    against every key in the table.
#[must_use]
pub fn get_mapped_font(font_family: &str, mapping: &FontMapping) -> Option<String> {
    if font_family.is_empty() {
        return None;
    }

    // 1. Exact match on raw input.
    if let Some(value) = mapping.get(font_family) {
        return Some(value.clone());
    }

    // 2. Full-width normalization, then exact match.
    let normalized = normalize_full_width(font_family);
    if normalized != font_family
        && let Some(value) = mapping.get(&normalized)
    {
        return Some(value.clone());
    }

    // 3. Case-insensitive scan after full-width normalization on both sides.
    let lower = ascii_lowercase(&normalized);
    for (key, value) in mapping {
        if ascii_lowercase(&normalize_full_width(key)) == lower {
            return Some(value.clone());
        }
    }

    None
}

/// Normalizes full-width ASCII (`U+FF01..U+FF5E`) and ideographic space
/// (`U+3000`) to their half-width counterparts.
///
/// Korean and Japanese theme XML occasionally emits full-width Latin
/// names (e.g. `ＭＳ Ｐゴシック`) which would otherwise fail an
/// exact-match lookup against the half-width entries in the default
/// table.
fn normalize_full_width(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let cp = ch as u32;
        if (0xFF01..=0xFF5E).contains(&cp) {
            // Safe because the range maps to ASCII printable (0x21..0x7E).
            if let Some(mapped) = char::from_u32(cp - 0xFEE0) {
                out.push(mapped);
                continue;
            }
        }
        if cp == 0x3000 {
            out.push(' ');
            continue;
        }
        out.push(ch);
    }
    out
}

/// ASCII-only `to_lowercase`.
///
/// Locale-independent: only `A..Z` are folded. CJK characters pass
/// through unchanged (they have no case to fold).
fn ascii_lowercase(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_ascii_uppercase() {
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests;
