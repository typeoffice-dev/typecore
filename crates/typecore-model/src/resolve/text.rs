//! Paragraph and run properties through a text body's inheritance chain.
//!
//! A paragraph property is looked up in the paragraph's `a:pPr`, then in each list style of
//! the chain at the paragraph's level (`a:lvlNpPr`). A run property is looked up the same way
//! in each level's `a:defRPr`, with a font reference (`a:fontRef`) or a table style's cell
//! text style read where the chain holds one. The product orders the stages.
//!
//! A list style's `a:defPPr` answers nothing, and the chain reads it at no stage.
//! PowerPoint 16.113 reads neither its alignment nor its run size in a shape's own list
//! style, a placeholder's, the master's title and other styles or the presentation's
//! default text style, whether the level leaves the field out or is missing altogether
//! (`testing/powerpoint-probes/list-style-default`); the layout placeholder's list style,
//! the one stage not measured, is read the same way.

use super::{Applied, DefaultRule, Origin, Source, Typeface, fonts};
use crate::schema::a;
use typecore_ooxml::value as units;

/// What holds a text body, where an answer depends on it rather than on the chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carrier {
    /// A shape, a placeholder or a text box.
    Shape,
    /// A table cell.
    TableCell,
}

/// One stage of the chain.
#[derive(Debug, Clone, Copy)]
pub enum Stage<'a> {
    List(Source<'a>, &'a a::TextListStyle),
    /// The font reference of the shape's own style ([`Source::FontRef`]), or of a shape's it
    /// inherits from.
    FontRef(Source<'a>, &'a a::FontReference),
    Cell(&'a a::TableStyleTextStyle),
}

/// The inheritance chain of one text body, nearest stage first.
#[derive(Debug, Clone)]
pub struct TextChain<'a> {
    stages: Vec<Stage<'a>>,
    pub(super) scheme: Option<&'a a::FontScheme>,
    /// Whether the document states a default text style; several measured defaults depend
    /// on it.
    pub(super) document_default: bool,
    pub(super) carrier: Carrier,
    /// The stage whose list styles do not say whether a word may break.
    unread_word_breaks: Option<&'static str>,
}

impl<'a> TextChain<'a> {
    /// The chain of `stages`, nearest first, read against the font `scheme`, for a body held
    /// by `carrier` in a document that states a default text style (`document_default`) or
    /// not. The list styles of the stage `unread_word_breaks` names are not read for
    /// `latinLnBrk`.
    pub fn new(
        stages: Vec<Stage<'a>>,
        scheme: Option<&'a a::FontScheme>,
        document_default: bool,
        carrier: Carrier,
        unread_word_breaks: Option<&'static str>,
    ) -> Self {
        TextChain {
            stages,
            scheme,
            document_default,
            carrier,
            unread_word_breaks,
        }
    }
}

/// A list style's properties at a level, 0 to 8.
fn list_level(style: &a::TextListStyle, level: u8) -> Option<&a::TextParagraphProperties> {
    match level {
        0 => style.lvl1p_pr.as_deref(),
        1 => style.lvl2p_pr.as_deref(),
        2 => style.lvl3p_pr.as_deref(),
        3 => style.lvl4p_pr.as_deref(),
        4 => style.lvl5p_pr.as_deref(),
        5 => style.lvl6p_pr.as_deref(),
        6 => style.lvl7p_pr.as_deref(),
        7 => style.lvl8p_pr.as_deref(),
        _ => style.lvl9p_pr.as_deref(),
    }
}

/// A paragraph's level: `lvl` from 0 to 8, 0 where absent.
pub fn paragraph_level(p_pr: Option<&a::TextParagraphProperties>) -> u8 {
    let lvl = p_pr.and_then(|p| p.lvl).unwrap_or(0);
    u8::try_from(lvl.clamp(0, 8)).unwrap_or(0)
}

/// A paragraph's effective properties. A property no stage states and no rule supplies
/// is `None`, and the text layer reads it as the schema's absence.
#[derive(Debug, Clone, PartialEq)]
pub struct AppliedParagraph<'a> {
    pub level: u8,
    pub mar_l: Option<Applied<'a, units::Emu>>,
    pub mar_r: Option<Applied<'a, units::Emu>>,
    pub indent: Option<Applied<'a, units::Emu>>,
    pub algn: Applied<'a, a::TextAlignType>,
    pub def_tab_sz: Option<Applied<'a, units::Emu>>,
    pub rtl: Option<Applied<'a, bool>>,
    pub ea_ln_brk: Option<Applied<'a, bool>>,
    pub font_algn: Option<Applied<'a, a::TextFontAlignType>>,
    pub latin_ln_brk: Option<Applied<'a, bool>>,
    pub hanging_punct: Option<Applied<'a, bool>>,
    pub ln_spc: Option<Applied<'a, &'a a::TextSpacing>>,
    pub spc_bef: Option<Applied<'a, &'a a::TextSpacing>>,
    pub spc_aft: Option<Applied<'a, &'a a::TextSpacing>>,
    pub bullet: Option<Applied<'a, &'a a::TextParagraphPropertiesChoice4Choice>>,
    /// The bullet's colour, size and face are resolved only under a visible bullet. The
    /// "follow text" elements (`a:buClrTx`, `a:buSzTx`, `a:buFontTx`) are values like
    /// any other, so the nearest stage stating either form wins and a farther explicit
    /// value never reaches past a nearer "follow text".
    pub bullet_color: Option<Applied<'a, &'a a::TextParagraphPropertiesChoiceChoice>>,
    pub bullet_size: Option<Applied<'a, &'a a::TextParagraphPropertiesChoice2Choice>>,
    pub bullet_font: Option<Applied<'a, &'a a::TextParagraphPropertiesChoice3Choice>>,
    pub tab_lst: Option<Applied<'a, &'a a::TextTabStopList>>,
    /// The paragraph's own `a:pPr/a:defRPr`, which a run's properties are read from
    /// after the run's own `a:rPr` and before every list style. PowerPoint 16.114 for
    /// Mac drew a run stating no size, typeface or language at the size, in the face and
    /// with the quotation marks' slot its paragraph's `defRPr` names, over the body's
    /// list style naming another, and a run's own size over the paragraph's
    /// (`testing/powerpoint-probes/east-asian-slot`, `paragraph`).
    pub def_r_pr: Option<&'a a::TextCharacterProperties>,
}

impl<'a> TextChain<'a> {
    /// Where the chain is for.
    pub fn carrier(&self) -> Carrier {
        self.carrier
    }

    /// A stated face, a theme token resolved against the chain's font scheme for a run in
    /// `lang`.
    pub fn typeface(&self, font: &'a a::TextFont, lang: Option<&str>) -> Option<Typeface<'a>> {
        fonts::stated(font, self.scheme, lang)
    }

    /// The nearest stage stating a paragraph property, the paragraph's own first.
    fn para<T>(
        &self,
        own: Option<&'a a::TextParagraphProperties>,
        level: u8,
        get: impl Fn(&'a a::TextParagraphProperties) -> Option<T>,
    ) -> Option<Applied<'a, T>> {
        if let Some(v) = own.and_then(&get) {
            return Some(Applied::new(v, Source::Own));
        }
        self.stages.iter().find_map(|stage| match *stage {
            Stage::List(source, style) => list_level(style, level)
                .and_then(&get)
                .map(|v| Applied::new(v, source)),
            Stage::FontRef(..) | Stage::Cell(_) => None,
        })
    }

    /// [`Self::para`] past the stage that does not say whether a word may break
    /// ([`Self::new`]'s `unread_word_breaks`).
    fn para_skipping_other_style<T>(
        &self,
        own: Option<&'a a::TextParagraphProperties>,
        level: u8,
        get: impl Fn(&'a a::TextParagraphProperties) -> Option<T>,
    ) -> Option<Applied<'a, T>> {
        if let Some(v) = own.and_then(&get) {
            return Some(Applied::new(v, Source::Own));
        }
        self.stages.iter().find_map(|stage| match *stage {
            Stage::List(Source::Inherited(Origin { stage, .. }), _)
                if Some(stage) == self.unread_word_breaks =>
            {
                None
            }
            Stage::List(source, style) => list_level(style, level)
                .and_then(&get)
                .map(|v| Applied::new(v, source)),
            Stage::FontRef(..) | Stage::Cell(_) => None,
        })
    }

    /// The nearest stage stating a run property: the run's own `a:rPr` and its
    /// paragraph's `a:defRPr` (`own`, in that order), each list stage's `a:defRPr` at
    /// the level, and what `extra` reads from a font reference or a table style.
    pub(super) fn run_with<T>(
        &self,
        own: [Option<&'a a::TextCharacterProperties>; 2],
        level: u8,
        get: impl Fn(&'a a::TextCharacterProperties) -> Option<T>,
        extra: impl Fn(Stage<'a>) -> Option<T>,
    ) -> Option<Applied<'a, T>> {
        if let Some(v) = own.into_iter().flatten().find_map(&get) {
            return Some(Applied::new(v, Source::Own));
        }
        let def_r_pr = |p: &'a a::TextParagraphProperties| p.def_r_pr.as_deref();
        self.stages.iter().find_map(|stage| match *stage {
            Stage::List(source, style) => list_level(style, level)
                .and_then(def_r_pr)
                .and_then(&get)
                .map(|v| Applied::new(v, source)),
            Stage::FontRef(source, _) => extra(*stage).map(|v| Applied::new(v, source)),
            Stage::Cell(_) => extra(*stage).map(|v| Applied::new(v, Source::TableStyle)),
        })
    }

    pub(super) fn run<T>(
        &self,
        own: [Option<&'a a::TextCharacterProperties>; 2],
        level: u8,
        get: impl Fn(&'a a::TextCharacterProperties) -> Option<T>,
    ) -> Option<Applied<'a, T>> {
        self.run_with(own, level, get, |_| None)
    }

    /// A paragraph's effective properties.
    pub fn paragraph(&self, paragraph: &'a a::TextParagraph) -> AppliedParagraph<'a> {
        let own = paragraph.p_pr.as_deref();
        let level = paragraph_level(own);
        let bullet = self.para(own, level, |p| p.choice_4.as_ref());
        let visible = bullet.as_ref().is_some_and(|b| {
            !matches!(b.value, a::TextParagraphPropertiesChoice4Choice::BuNone(_))
        });
        // Breaking inside a word: where nothing in the chain names it, PowerPoint keeps
        // words whole in a presentation that carries a `p:defaultTextStyle` and breaks a
        // shape's words at any character in one that does not. A table cell keeps its
        // words whole either way: PowerPoint 16 set `classical | form` and `славянских |
        // языках` in the cells of SlideGlance 1's corpus latin-table and cyrillic-table,
        // whose presentations carry no such style and whose text boxes break `brow|n`.
        // The master's other style does not say it for a text box: PowerPoint 16.113.4 for
        // Mac broke `doc|umentation` in text boxes of SlideGlance 1's writer deck 34 (the feature
        // deck's `text/latin-break` carries them),
        // whose other style states `latinLnBrk="0"`, and the shape's own `0`, its list
        // style's `0` and a default text style's `0` kept the words whole
        // (`testing/powerpoint-probes/ppt-findings`, `latin-breaks-*`).
        let latin_ln_brk = self
            .para_skipping_other_style(own, level, |p| p.latin_ln_brk)
            .or_else(|| {
                (!self.document_default && self.carrier == Carrier::Shape)
                    .then(|| Applied::new(true, Source::Default(DefaultRule::Measured)))
            });
        AppliedParagraph {
            level,
            mar_l: self.para(own, level, |p| p.mar_l),
            mar_r: self.para(own, level, |p| p.mar_r),
            indent: self.para(own, level, |p| p.indent),
            algn: self
                .para(own, level, |p| p.algn.clone())
                .unwrap_or(Applied::new(
                    a::TextAlignType::L,
                    Source::Default(DefaultRule::Schema),
                )),
            def_tab_sz: self.para(own, level, |p| p.def_tab_sz),
            rtl: self.para(own, level, |p| p.rtl),
            ea_ln_brk: self.para(own, level, |p| p.ea_ln_brk),
            font_algn: self.para(own, level, |p| p.font_algn.clone()),
            latin_ln_brk,
            hanging_punct: self.para(own, level, |p| p.hanging_punct),
            ln_spc: self.para(own, level, |p| p.ln_spc.as_deref()),
            spc_bef: self.para(own, level, |p| p.spc_bef.as_deref()),
            spc_aft: self.para(own, level, |p| p.spc_aft.as_deref()),
            bullet_color: visible
                .then(|| self.para(own, level, |p| p.choice.as_ref()))
                .flatten(),
            bullet_size: visible
                .then(|| self.para(own, level, |p| p.choice_2.as_ref()))
                .flatten(),
            bullet_font: visible
                .then(|| self.para(own, level, |p| p.choice_3.as_ref()))
                .flatten(),
            bullet,
            tab_lst: self.para(own, level, |p| p.tab_lst.as_deref()),
            def_r_pr: own.and_then(|p| p.def_r_pr.as_deref()),
        }
    }
}

/// The language a default text style states for its text: the `a:defRPr` of its `a:defPPr`,
/// then of its `a:lvl1pPr`.
pub fn stated_language(list: &a::TextListStyle) -> Option<&str> {
    [list.def_p_pr.as_deref(), list.lvl1p_pr.as_deref()]
        .into_iter()
        .flatten()
        .filter_map(|p| p.def_r_pr.as_deref())
        .find_map(|props| fonts::language(props.lang.as_deref()))
}
