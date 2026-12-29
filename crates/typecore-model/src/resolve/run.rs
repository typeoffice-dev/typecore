//! Run properties through a text body's inheritance chain: each list stage's `a:defRPr` at
//! the paragraph's level, and a font reference's or a table style's cell text style's face,
//! fill, weight and slant where the chain holds one.

use super::fonts::{self, Slot, Typeface};
use super::text::{AppliedParagraph, Carrier, Stage, TextChain};
use super::{Applied, DefaultRule, Source};
use crate::schema::a;
use typecore_ooxml::value as units;

/// The fill of a run's glyphs: as a stage states it, or the colour a font reference or a
/// table style gives.
#[derive(Debug, Clone, PartialEq)]
pub enum RunFill<'a> {
    Stated(&'a a::TextCharacterPropertiesChoiceChoice),
    Color(a::Color),
}

/// A run's effective properties.
#[derive(Debug, Clone, PartialEq)]
pub struct AppliedRun<'a> {
    pub sz: Option<Applied<'a, units::FontSize>>,
    pub b: Option<Applied<'a, bool>>,
    pub i: Option<Applied<'a, bool>>,
    pub u: Option<Applied<'a, a::TextUnderlineType>>,
    pub strike: Option<Applied<'a, a::TextStrikeType>>,
    /// The size from which the run is kerned, in hundredths of a point.
    pub kern: Option<Applied<'a, i64>>,
    pub cap: Option<Applied<'a, a::TextCapsType>>,
    pub spc: Option<Applied<'a, units::TextPoint>>,
    pub baseline: Option<Applied<'a, units::Percent>>,
    pub kumimoji: Option<Applied<'a, bool>>,
    pub normalize_h: Option<Applied<'a, bool>>,
    /// `a:rtl`: the run reads right to left.
    pub rtl: Option<Applied<'a, bool>>,
    pub lang: Option<Applied<'a, &'a str>>,
    pub alt_lang: Option<Applied<'a, &'a str>>,
    pub latin: Option<Applied<'a, Typeface<'a>>>,
    pub ea: Option<Applied<'a, Typeface<'a>>>,
    pub cs: Option<Applied<'a, Typeface<'a>>>,
    pub sym: Option<Applied<'a, Typeface<'a>>>,
    /// One slot for every kind of fill: the nearest stage stating a solid colour hides
    /// a gradient a farther one states, and the other way round.
    pub fill: Option<Applied<'a, RunFill<'a>>>,
    pub ln: Option<Applied<'a, &'a a::LineProperties>>,
    pub highlight: Option<Applied<'a, &'a a::Color>>,
    pub effects: Option<Applied<'a, &'a a::TextCharacterPropertiesChoice2Choice>>,
    pub underline_line: Option<Applied<'a, &'a a::TextCharacterPropertiesChoice3Choice>>,
    pub underline_fill: Option<Applied<'a, &'a a::TextCharacterPropertiesChoice4Choice>>,
}

/// The kerning threshold, in hundredths of a point, of a run in a presentation with no
/// `p:defaultTextStyle` when nothing in its chain names one.
const MISSING_STYLE_KERN: i64 = 1200;

impl<'a> TextChain<'a> {
    /// A run's effective properties, for a run with `r_pr` in `paragraph`. The same call
    /// with a paragraph's `a:endParaRPr` gives the properties its end mark is measured in.
    pub fn run_properties(
        &self,
        paragraph: &AppliedParagraph<'a>,
        r_pr: Option<&'a a::TextCharacterProperties>,
    ) -> AppliedRun<'a> {
        let level = paragraph.level;
        // The run's own properties, then its paragraph's `a:defRPr`.
        let own = [r_pr, paragraph.def_r_pr];
        let lang = self.run(own, level, |r| fonts::language(r.lang.as_deref()));
        let lang_value = lang.as_ref().map(|l| l.value);
        let scheme = self.scheme;
        let face = |slot: Slot| {
            move |stage: Stage<'a>| -> Option<Typeface<'a>> {
                match stage {
                    Stage::FontRef(_, fr) => font_ref_face(fr, scheme, slot, lang_value),
                    Stage::Cell(ts) => match ts.choice.as_ref()? {
                        a::TableStyleTextStyleChoiceChoice::Font(c) => {
                            let font = match slot {
                                Slot::Latin => c.latin.as_deref(),
                                Slot::EastAsian => c.ea.as_deref(),
                                Slot::ComplexScript => c.cs.as_deref(),
                            }?;
                            fonts::stated(font, scheme, lang_value)
                        }
                        a::TableStyleTextStyleChoiceChoice::FontRef(fr) => {
                            font_ref_face(fr, scheme, slot, lang_value)
                        }
                    },
                    Stage::List(..) => None,
                }
            }
        };
        let stated =
            |f: Option<&'a a::TextFont>| f.and_then(|f| fonts::stated(f, scheme, lang_value));

        // A run no stage names a Latin face for is drawn in the theme's minor Latin font,
        // as a `+mn-lt` would give it. Measured in PowerPoint 16.113.4 for Mac: the runs
        // of a presentation whose master states no text styles and whose presentation states no
        // default were drawn in Calibri and Calibri Bold, the theme's minor font
        // (SlideGlance 1 corpus `libreoffice/layout-clrmap-override` slide 1). A table
        // cell's run was not measured and keeps no face.
        let latin = self
            .run_with(
                own,
                level,
                |r| stated(r.latin.as_deref()),
                face(Slot::Latin),
            )
            .or_else(|| {
                let c = fonts::collection(scheme?, false)?;
                (self.carrier == Carrier::Shape).then(|| {
                    Applied::new(
                        fonts::theme_slot(c, Slot::Latin, lang_value),
                        Source::Default(DefaultRule::Measured),
                    )
                })
            });

        // Where nothing in the chain names a kerning threshold, PowerPoint kerns from
        // 12 pt in a presentation with no `p:defaultTextStyle` and not at all in one that
        // carries the style. Measured in PowerPoint 16 for Mac on SlideGlance 1's kerning
        // probes: Calibri `AV` `To` `Te` pairs with no style and no `kern` anywhere were
        // kerned at 12, 13, 14 and 24 pt and not at 10 or 11 pt, and at no size under a
        // style and master levels naming none.
        let kern = self.run(own, level, |r| r.kern).or_else(|| {
            (!self.document_default)
                .then(|| Applied::new(MISSING_STYLE_KERN, Source::Default(DefaultRule::Measured)))
        });

        let on_off = |v: &Option<a::OnOffStyleType>| match v.as_ref()? {
            a::OnOffStyleType::On => Some(true),
            a::OnOffStyleType::Off => Some(false),
            // `def` defers to what lies beyond, as a token the schema does not list does.
            a::OnOffStyleType::Def | a::OnOffStyleType::Unknown(_) => None,
        };
        let fill = self.run_with(
            own,
            level,
            |r| r.choice.as_ref().map(RunFill::Stated),
            |stage| match stage {
                Stage::FontRef(_, fr) => fr
                    .choice
                    .as_ref()
                    .map(|c| RunFill::Color(font_ref_color(c))),
                Stage::Cell(ts) => ts
                    .choice_2
                    .as_ref()
                    .map(|c| RunFill::Color(cell_color(c)))
                    .or_else(|| match ts.choice.as_ref()? {
                        a::TableStyleTextStyleChoiceChoice::FontRef(fr) => fr
                            .choice
                            .as_ref()
                            .map(|c| RunFill::Color(font_ref_color(c))),
                        a::TableStyleTextStyleChoiceChoice::Font(_) => None,
                    }),
                Stage::List(..) => None,
            },
        );

        AppliedRun {
            sz: self.run(own, level, |r| r.sz),
            b: self.run_with(
                own,
                level,
                |r| r.b,
                |s| match s {
                    Stage::Cell(ts) => on_off(&ts.b),
                    _ => None,
                },
            ),
            i: self.run_with(
                own,
                level,
                |r| r.i,
                |s| match s {
                    Stage::Cell(ts) => on_off(&ts.i),
                    _ => None,
                },
            ),
            u: self.run(own, level, |r| r.u.clone()),
            strike: self.run(own, level, |r| r.strike.clone()),
            kern,
            cap: self.run(own, level, |r| r.cap.clone()),
            spc: self.run(own, level, |r| r.spc),
            baseline: self.run(own, level, |r| r.baseline),
            alt_lang: self.run(own, level, |r| fonts::language(r.alt_lang.as_deref())),
            kumimoji: self.run(own, level, |r| r.kumimoji),
            normalize_h: self.run(own, level, |r| r.normalize_h),
            rtl: self.run(own, level, |r| {
                // An `a:rtl` with no `val` states true, the schema's default.
                r.rtl.as_deref().map(|b| b.val.is_none_or(|v| v.0))
            }),
            lang,
            latin,
            ea: self.run_with(
                own,
                level,
                |r| stated(r.ea.as_deref()),
                face(Slot::EastAsian),
            ),
            cs: self.run_with(
                own,
                level,
                |r| stated(r.cs.as_deref()),
                face(Slot::ComplexScript),
            ),
            sym: self.run(own, level, |r| stated(r.sym.as_deref())),
            fill,
            ln: self.run(own, level, |r| r.ln.as_deref()),
            highlight: self.run(own, level, |r| r.highlight.as_deref()),
            effects: self.run(own, level, |r| r.choice_2.as_ref()),
            underline_line: self.run(own, level, |r| r.choice_3.as_ref()),
            underline_fill: self.run(own, level, |r| r.choice_4.as_ref()),
        }
    }
}

/// The face a font reference gives a slot: the slot of the theme's major or minor
/// collection, and none for `idx="none"`.
fn font_ref_face<'a>(
    fr: &a::FontReference,
    scheme: Option<&'a a::FontScheme>,
    slot: Slot,
    lang: Option<&str>,
) -> Option<Typeface<'a>> {
    let major = match fr.idx.clone()? {
        a::FontCollectionIndex::Major => true,
        a::FontCollectionIndex::Minor => false,
        a::FontCollectionIndex::None | a::FontCollectionIndex::Unknown(_) => return None,
    };
    let c = fonts::collection(scheme?, major)?;
    Some(fonts::theme_slot(c, slot, lang))
}

/// The colour choices of `a:fontRef` and `a:tcTxStyle` are the same six elements as
/// `a:CT_Color`'s, generated as separate enums.
macro_rules! as_color {
    ($name:ident, $from:ty) => {
        fn $name(c: &$from) -> a::Color {
            use a::ColorChoiceChoice as C;
            type F = $from;
            let choice = match c {
                F::ScrgbClr(v) => C::ScrgbClr(v.clone()),
                F::SrgbClr(v) => C::SrgbClr(v.clone()),
                F::HslClr(v) => C::HslClr(v.clone()),
                F::SysClr(v) => C::SysClr(v.clone()),
                F::SchemeClr(v) => C::SchemeClr(v.clone()),
                F::PrstClr(v) => C::PrstClr(v.clone()),
            };
            a::Color {
                choice: Some(choice),
                ..a::Color::default()
            }
        }
    };
}

as_color!(font_ref_color, a::FontReferenceChoiceChoice);
as_color!(cell_color, a::TableStyleTextStyleChoice2Choice);
