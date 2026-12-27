//! The fonts report behind the status bar's 「글꼴 대체 n」 and 「이 컴퓨터의 글꼴 n」 (viewer.md
//! 「상태와 문구」 글꼴): the families the pages drawn so far had drawn in another face, each with
//! its pages and the face drawn instead, the families they had drawn in a face installed on the
//! machine, each with its pages, and the fonts the document supplies that were not read,
//! each with why.
//!
//! The first two parts are read from what the drawings recorded ([`SlideCache::fonts`]): every page
//! drawn since it last changed, whatever drawing was released since. The second is the
//! build's ([`Shown::unread_faces`]). The report is folded again only when either moved: a
//! new build or a page drawn with another answer, so one edit, which drops the pages it
//! changed and draws them again, folds it once over the few rows each drawn page keeps.
//!
//! Bound: one row per family and the face that drew it, one per family and the installed face
//! that drew it, and one per font the document supplies.

use typecore_doc::{UnreadFace, UnreadReason};
use typecore_font::{DocumentFontUse, InstalledFamily, OwnFamily, SubstitutedFamily};
use typecore_l10n::{Args, Key, Localizer, ScreenText};
use typecore_look::widgets::{ReportRow, ReportSection};
use typecore_panels::FontTexts;

use crate::keys::{
    APP_FONTS_INSTALLED_HINT, APP_FONTS_INSTALLED_TITLE, APP_FONTS_NOT_DRAWN,
    APP_FONTS_REPLACEMENT_ROW, APP_FONTS_UNREAD_BARE, APP_FONTS_UNREAD_COMPRESSED,
    APP_FONTS_UNREAD_HINT, APP_FONTS_UNREAD_MALFORMED, APP_FONTS_UNREAD_NOT_A_FONT,
    APP_FONTS_UNREAD_ROW, APP_FONTS_UNREAD_TOO_LARGE,
};
use crate::texts::AppTexts;

/// A font the document supplies that was not read: its name and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreadFont {
    /// The typeface the document names it by, or the file's path in the document
    /// folder where no list names it.
    pub name: String,
    pub reason: UnreadReason,
}

impl UnreadFont {
    /// The fonts of `faces` once each by name and reason, in the order first listed.
    #[must_use]
    pub fn of(faces: &[UnreadFace]) -> Vec<Self> {
        let mut out: Vec<Self> = Vec::new();
        for face in faces {
            let font = Self {
                name: face.typeface.clone().unwrap_or_else(|| face.source.clone()),
                reason: face.reason,
            };
            if !out.contains(&font) {
                out.push(font);
            }
        }
        out
    }

    /// The sentence saying why it was not read.
    #[must_use]
    pub fn why(&self, texts: &FontTexts) -> Key {
        reason_key(self.reason, texts)
    }
}

/// What the status bar's fonts report shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontReport {
    /// What the report was folded from: the document's address and the cache's change count.
    pub seen: Option<(usize, u64)>,
    /// The families drawn in another face, by family, then by the face.
    pub substituted: Vec<SubstitutedFamily>,
    /// The families drawn in a face installed on the machine, by family, then by the face.
    pub installed: Vec<InstalledFamily>,
    /// The families drawn in a face of their own, the document's or the app set's, by family.
    pub own: Vec<OwnFamily>,
    /// The fonts not read, once each by name and reason, in the order the build lists them.
    pub unread: Vec<UnreadFont>,
}

impl FontReport {
    /// Folds the report again when `seen` (the document's address and the cache's change count)
    /// is not what it was folded from: `used` answers what the pages were drawn in and `unread`
    /// the faces the build could not read. With nothing shown (`None`) it is empty.
    pub fn refresh<'f>(
        &mut self,
        seen: Option<(usize, u64)>,
        used: impl FnOnce() -> DocumentFontUse,
        unread: impl FnOnce() -> &'f [UnreadFace],
    ) {
        if self.seen == seen {
            return;
        }
        if seen.is_none() {
            *self = FontReport::default();
            return;
        }
        let used = used();
        *self = FontReport {
            seen,
            substituted: used.substituted,
            installed: used.installed,
            own: used.own,
            unread: UnreadFont::of(unread()),
        };
    }

    /// The number 「글꼴 대체 n」 shows: each family drawn in another face, and each font not
    /// read whose name is not among those families, once.
    #[must_use]
    pub fn count(&self) -> usize {
        let mut names: Vec<&str> = self
            .substituted
            .iter()
            .map(|s| s.requested.as_str())
            .collect();
        names.sort_unstable();
        names.dedup();
        let families = names.len();
        let mut unread: Vec<&str> = self
            .unread
            .iter()
            .map(|u| u.name.as_str())
            .filter(|n| names.binary_search(n).is_err())
            .collect();
        unread.sort_unstable();
        unread.dedup();
        families + unread.len()
    }

    /// The popover's sections in the UI language of `l10n`: the families drawn in another
    /// face, then the fonts not read, each only when it has a row.
    #[must_use]
    pub fn sections(&self, l10n: &Localizer, texts: &AppTexts) -> Vec<ReportSection> {
        let mut sections = Vec::new();
        if !self.substituted.is_empty() {
            let rows = self
                .substituted
                .iter()
                .map(|family| {
                    let replacement = family
                        .used
                        .clone()
                        .unwrap_or_else(|| l10n.text(APP_FONTS_NOT_DRAWN).as_str().to_owned());
                    let slides = page_list(&family.pages);
                    ReportRow {
                        name: family.requested.clone(),
                        detail: Some(
                            l10n.text_with(
                                texts.fonts_pages,
                                &Args::new()
                                    .text("pages", &slides)
                                    .number("count", family.pages.len() as f64),
                            ),
                        ),
                        label: l10n.text_with(
                            APP_FONTS_REPLACEMENT_ROW,
                            &Args::new()
                                .text("name", &family.requested)
                                .text("replacement", &replacement),
                        ),
                        replacement: Some(replacement),
                    }
                })
                .collect();
            sections.push(ReportSection {
                title: l10n.text(texts.fonts_substituted_title),
                rows,
                hint: Some(l10n.text(texts.fonts_substituted_hint)),
            });
        }
        if !self.unread.is_empty() {
            let rows = self
                .unread
                .iter()
                .map(|font| {
                    let reason = l10n.text(font.why(texts.fonts));
                    ReportRow {
                        name: font.name.clone(),
                        label: l10n.text_with(
                            APP_FONTS_UNREAD_ROW,
                            &Args::new()
                                .text("name", &font.name)
                                .text("reason", reason.as_str()),
                        ),
                        detail: Some(reason),
                        replacement: None,
                    }
                })
                .collect();
            sections.push(ReportSection {
                title: l10n.text(texts.fonts_unread_title),
                rows,
                hint: Some(l10n.text(APP_FONTS_UNREAD_HINT)),
            });
        }
        sections
    }
}

impl FontReport {
    /// The warning lines of the PDF export's dialog (viewer.md 「PDF로 내보내기」): for each font
    /// installed on this computer that laid out pages, the pages and the font. The export is
    /// not held back by them.
    #[must_use]
    pub fn export_warnings(&self, l10n: &Localizer, texts: &AppTexts) -> Vec<ScreenText> {
        self.installed
            .iter()
            .map(|family| {
                let pages = family
                    .pages
                    .iter()
                    .map(|i| (i + 1).to_string())
                    .collect::<Vec<_>>()
                    .join(" · ");
                l10n.text_with(
                    texts.pdf_installed,
                    &Args::new()
                        .text("pages", pages)
                        .number("count", family.pages.len() as f64)
                        .text("name", &family.used),
                )
            })
            .collect()
    }

    /// The popover of 「이 컴퓨터의 글꼴 n」 in the UI language of `l10n`: its header, a row per
    /// family with the pages drawn in it (the installed face after an arrow when its family
    /// is not the one named) and the hint.
    #[must_use]
    pub fn installed_sections(&self, l10n: &Localizer, texts: &AppTexts) -> Vec<ReportSection> {
        let rows = self
            .installed
            .iter()
            .map(|family| {
                let pages = l10n.text_with(
                    texts.fonts_pages,
                    &Args::new()
                        .text("pages", page_list(&family.pages))
                        .number("count", family.pages.len() as f64),
                );
                let replacement = (family.used != family.requested).then(|| family.used.clone());
                let label = match &replacement {
                    Some(used) => l10n.text_with(
                        APP_FONTS_REPLACEMENT_ROW,
                        &Args::new()
                            .text("name", &family.requested)
                            .text("replacement", used),
                    ),
                    None => l10n.text_with(
                        texts.fonts_installed_row,
                        &Args::new()
                            .text("name", &family.requested)
                            .text("pages", pages.as_str()),
                    ),
                };
                ReportRow {
                    name: family.requested.clone(),
                    detail: Some(pages),
                    replacement,
                    label,
                }
            })
            .collect();
        vec![ReportSection {
            title: l10n.text(APP_FONTS_INSTALLED_TITLE),
            rows,
            hint: Some(l10n.text(APP_FONTS_INSTALLED_HINT)),
        }]
    }
}

/// Pages by their numbers, as the popovers write them (「1, 3」).
fn page_list(pages: &[usize]) -> String {
    pages
        .iter()
        .map(|i| (i + 1).to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The sentence saying why a font was not read.
fn reason_key(reason: UnreadReason, texts: &FontTexts) -> Key {
    match reason {
        UnreadReason::Missing => texts.unread_missing,
        UnreadReason::Compressed => APP_FONTS_UNREAD_COMPRESSED,
        UnreadReason::Malformed => APP_FONTS_UNREAD_MALFORMED,
        UnreadReason::NotAFont => APP_FONTS_UNREAD_NOT_A_FONT,
        UnreadReason::NotEnabled => texts.unread_not_enabled,
        UnreadReason::Bare => APP_FONTS_UNREAD_BARE,
        UnreadReason::TooLarge => APP_FONTS_UNREAD_TOO_LARGE,
    }
}
