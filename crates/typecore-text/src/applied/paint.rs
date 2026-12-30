//! What paints each run's glyphs: the fill, the outline, the highlight, the underline's
//! own line and fill, and the glow and shadows, with every colour resolved against the
//! scope's theme and colour map ([`Scope::palette`]).
//!
//! The paint lives beside the text body rather than in it: the font crate's text model is
//! the subset measuring reads, and no paint moves a glyph. [`shape_text_paint`] and
//! [`cell_text_paint`] walk a body's paragraphs as [`super::shape_text_body`] and
//! [`super::cell_text_body`] do, so `paint[p].runs[r]` paints `body.paragraphs[p].runs[r]`.

use typecore_color::ResolvedColor;
use typecore_model::relationship::Relationship;
use typecore_model::resolve::{AppliedRun, RunFill, TextChain};
use typecore_model::resolve::{ColorError, GradientStop, Palette, SchemaColor};
use typecore_model::schema::{a, ahyp};

use super::TextSources;

/// A fill of glyphs, an outline or an underline, resolved.
#[derive(Debug, Clone, PartialEq)]
pub enum TextFill<'a> {
    /// `a:noFill`: nothing is drawn.
    None,
    Solid(ResolvedColor),
    /// A gradient's stops, resolved; its path, angle, tile rectangle, flip and
    /// `rotWithShape` are read from `fill`.
    Gradient {
        stops: Vec<GradientStop>,
        fill: &'a a::GradientFillProperties,
    },
    /// A pattern's two colours, `None` where the pattern states none; the preset is read
    /// from `fill`.
    Pattern {
        foreground: Option<ResolvedColor>,
        background: Option<ResolvedColor>,
        fill: &'a a::PatternFillProperties,
    },
    /// A picture fill, with the relationships of the part that states it.
    Picture {
        fill: &'a a::BlipFillProperties,
        rels: &'a [Relationship],
    },
    /// `a:grpFill`: the fill of the group the shape is in.
    Group,
}

/// A line around or under glyphs.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLine<'a> {
    /// The width in EMU: the line's `w`, else three quarters of a point, as the text
    /// model's outline reads it.
    pub width: i64,
    /// The line's fill; `None` where the line states none.
    pub fill: Option<TextFill<'a>>,
    /// The line itself, for its dash, join, cap and compound type.
    pub line: &'a a::LineProperties,
}

/// A glow around glyphs: its radius is read from `effect`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glow<'a> {
    pub effect: &'a a::GlowEffect,
    pub color: ResolvedColor,
}

/// A shadow cast by glyphs: its blur, distance, direction and the rest are read from
/// `effect`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OuterShadow<'a> {
    pub effect: &'a a::OuterShadowEffect,
    pub color: ResolvedColor,
}

/// A shadow inside glyphs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InnerShadow<'a> {
    pub effect: &'a a::InnerShadowEffect,
    pub color: ResolvedColor,
}

/// The glow, the shadows and the reflection a run's effect list states, or the ones an effect
/// container states at its top level.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RunEffects<'a> {
    pub glow: Option<Glow<'a>>,
    pub outer_shadow: Option<OuterShadow<'a>>,
    pub inner_shadow: Option<InnerShadow<'a>>,
    pub reflection: Option<&'a a::ReflectionEffect>,
}

/// What paints one run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunPaint<'a> {
    /// The glyphs' fill; `None` where no stage of the run's chain states one, the run, its
    /// paragraph, the list styles, the master's text styles, the presentation's default text
    /// style and the shape style alike. `PowerPoint` draws such glyphs opaque black (`000000`)
    /// whatever the theme's `dk1` and the colour map hold: it is not `tx1`.
    pub fill: Option<TextFill<'a>>,
    pub highlight: Option<ResolvedColor>,
    /// The glyphs' outline (`a:ln`).
    pub outline: Option<TextLine<'a>>,
    /// The underline's own line (`a:uLn`); `None` where the underline follows the text
    /// (`a:uLnTx`, or nothing stated).
    pub underline_line: Option<TextLine<'a>>,
    /// The underline's own fill (`a:uFill`); `None` where it follows the text's fill
    /// (`a:uFillTx`, or nothing stated).
    pub underline_fill: Option<TextFill<'a>>,
    pub effects: Option<RunEffects<'a>>,
    /// The run's own links, for a press on its glyphs (`a:hlinkClick`) and for the pointer coming
    /// onto them (`a:hlinkMouseOver`); a run inherits neither.
    pub click: Option<&'a a::Hyperlink>,
    pub hover: Option<&'a a::Hyperlink>,
}

/// What paints a paragraph's runs, one per run of the paragraph the text body holds, and
/// its end mark (`a:endParaRPr`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParagraphPaint<'a> {
    pub runs: Vec<RunPaint<'a>>,
    pub end: RunPaint<'a>,
    /// The bullet's own colour (`a:buClr`); `None` where the bullet follows its text
    /// (`a:buClrTx`, or nothing stated).
    pub bullet: Option<ResolvedColor>,
}

/// The paint of `body`'s runs through `chain`, paragraph by paragraph, against `palette`, the
/// parts its values were stated in answered by `sources`.
pub fn body_paint<'a>(
    palette: &Palette,
    sources: &dyn TextSources<'a>,
    chain: &TextChain<'a>,
    body: &'a a::TextBody,
) -> Result<Vec<ParagraphPaint<'a>>, ColorError> {
    body.p
        .iter()
        .map(|para| {
            let applied = chain.paragraph(para);
            let runs = para
                .choice
                .iter()
                .map(|child| {
                    let r_pr = match child {
                        a::TextParagraphChoiceChoice::R(r) => r.r_pr.as_deref(),
                        a::TextParagraphChoiceChoice::Br(b) => b.r_pr.as_deref(),
                        a::TextParagraphChoiceChoice::Fld(f) => f.r_pr.as_deref(),
                        // An equation's run takes the paragraph's run properties, as its
                        // measured run does.
                        a::TextParagraphChoiceChoice::M(_) => None,
                    };
                    let run = chain.run_properties(&applied, r_pr);
                    let mut paint = run_paint(palette, sources, &run)?;
                    paint.click = r_pr.and_then(|r| r.hlink_click.as_deref());
                    paint.hover = r_pr.and_then(|r| r.hlink_mouse_over.as_deref());
                    if let Some(link) = paint.click.or(paint.hover)
                        && let Some(color) = hyperlink_color(palette, link)?
                    {
                        paint.fill = Some(TextFill::Solid(color));
                    }
                    Ok(paint)
                })
                .collect::<Result<_, _>>()?;
            let end = run_paint(
                palette,
                sources,
                &chain.run_properties(&applied, para.end_para_r_pr.as_deref()),
            )?;
            let bullet = match applied.bullet_color.as_ref().map(|c| c.value) {
                Some(a::TextParagraphPropertiesChoiceChoice::BuClr(c)) => {
                    Some(palette.resolve(SchemaColor::of(c).ok_or(ColorError::NoColor)?)?)
                }
                Some(a::TextParagraphPropertiesChoiceChoice::BuClrTx(_)) | None => None,
            };
            Ok(ParagraphPaint { runs, end, bullet })
        })
        .collect()
}

/// The colour a linked run is drawn in: the colour map's `hlink`, whatever fill the run
/// states, unless the link's `ahyp:hlinkClr` says `tx`, which keeps the run's own.
/// PowerPoint 16.114 for Mac drew a red run linked to a web address in the theme's `hlink`
/// colour with no `ahyp:hlinkClr` and with `hlink`, and red with `tx`; a link to the next
/// slide and a mouse-over link the same (`testing/powerpoint-probes/not-drawn`, `hlink`,
/// `hlink2`).
fn hyperlink_color(
    palette: &Palette,
    link: &a::Hyperlink,
) -> Result<Option<ResolvedColor>, ColorError> {
    let stated = link
        .ext_lst
        .as_deref()
        .into_iter()
        .flat_map(|list| &list.ext)
        .find_map(|ext| ext.hlink_clr.as_deref()?.val.as_ref());
    match stated {
        Some(ahyp::HyperlinkColor2::Tx) => Ok(None),
        Some(ahyp::HyperlinkColor2::Hlink | ahyp::HyperlinkColor2::Unknown(_)) | None => {
            let hlink = a::SchemeColor {
                val: Some(a::SchemeColorVal::Hlink),
                ..a::SchemeColor::default()
            };
            palette.resolve(SchemaColor::Scheme(&hlink)).map(Some)
        }
    }
}

/// A run's paint from its effective properties.
pub fn run_paint<'a>(
    palette: &Palette,
    sources: &dyn TextSources<'a>,
    r: &AppliedRun<'a>,
) -> Result<RunPaint<'a>, ColorError> {
    let fill = match r.fill.as_ref().map(|f| (&f.value, f.source)) {
        None => None,
        Some((RunFill::Stated(c), source)) => Some(match c {
            a::TextCharacterPropertiesChoiceChoice::NoFill(_) => TextFill::None,
            a::TextCharacterPropertiesChoiceChoice::SolidFill(s) => {
                TextFill::Solid(palette.solid(s, None)?)
            }
            a::TextCharacterPropertiesChoiceChoice::GradFill(g) => gradient(palette, g)?,
            a::TextCharacterPropertiesChoiceChoice::PattFill(f) => pattern(palette, f)?,
            a::TextCharacterPropertiesChoiceChoice::BlipFill(b) => TextFill::Picture {
                fill: b,
                rels: sources.rels(source),
            },
            a::TextCharacterPropertiesChoiceChoice::GrpFill(_) => TextFill::Group,
        }),
        Some((RunFill::Color(c), _)) => Some(TextFill::Solid(
            palette.resolve(SchemaColor::of(c).ok_or(ColorError::NoColor)?)?,
        )),
    };
    let highlight = r
        .highlight
        .as_ref()
        .map(|h| palette.resolve(SchemaColor::of(h.value).ok_or(ColorError::NoColor)?))
        .transpose()?;
    let outline = r.ln.as_ref().map(|l| line(palette, l.value)).transpose()?;
    let underline_line = match r.underline_line.as_ref().map(|u| u.value) {
        Some(a::TextCharacterPropertiesChoice3Choice::ULn(l)) => Some(line(palette, l)?),
        Some(a::TextCharacterPropertiesChoice3Choice::ULnTx(_)) | None => None,
    };
    let underline_fill = match r.underline_fill.as_ref().map(|u| (u.value, u.source)) {
        Some((a::TextCharacterPropertiesChoice4Choice::UFill(w), source)) => w
            .choice
            .as_ref()
            .map(|c| underline_fill(palette, sources.rels(source), c))
            .transpose()?,
        Some((a::TextCharacterPropertiesChoice4Choice::UFillTx(_), _)) | None => None,
    };
    let effects = r
        .effects
        .as_ref()
        .map(|e| effects(palette, e.value))
        .transpose()?;
    Ok(RunPaint {
        fill,
        highlight,
        outline,
        underline_line,
        underline_fill,
        effects,
        click: None,
        hover: None,
    })
}

fn gradient<'a>(
    palette: &Palette,
    g: &'a a::GradientFillProperties,
) -> Result<TextFill<'a>, ColorError> {
    Ok(TextFill::Gradient {
        stops: palette.gradient_stops(g, None)?,
        fill: g,
    })
}

fn pattern<'a>(
    palette: &Palette,
    f: &'a a::PatternFillProperties,
) -> Result<TextFill<'a>, ColorError> {
    let color = |c: &Option<Box<a::Color>>| {
        c.as_deref()
            .and_then(SchemaColor::of)
            .map(|c| palette.resolve(c))
            .transpose()
    };
    Ok(TextFill::Pattern {
        foreground: color(&f.fg_clr)?,
        background: color(&f.bg_clr)?,
        fill: f,
    })
}

/// The width a text outline takes where its `a:ln` states none: 0.75 pt (9,525 EMU), the width
/// PowerPoint 16.114 draws it at (measured from the pictures it saves).
pub(crate) const DEFAULT_LINE_WIDTH: i64 = 9_525;

fn line<'a>(palette: &Palette, l: &'a a::LineProperties) -> Result<TextLine<'a>, ColorError> {
    let fill = match l.choice.as_ref() {
        None => None,
        Some(a::LinePropertiesChoiceChoice::NoFill(_)) => Some(TextFill::None),
        Some(a::LinePropertiesChoiceChoice::SolidFill(s)) => {
            Some(TextFill::Solid(palette.solid(s, None)?))
        }
        Some(a::LinePropertiesChoiceChoice::GradFill(g)) => Some(gradient(palette, g)?),
        Some(a::LinePropertiesChoiceChoice::PattFill(f)) => Some(pattern(palette, f)?),
    };
    Ok(TextLine {
        width: l.w.map_or(DEFAULT_LINE_WIDTH, |w| w.0),
        fill,
        line: l,
    })
}

/// The fill `c` of an underline, stated in the part whose relationships are `rels`.
fn underline_fill<'a>(
    palette: &Palette,
    rels: &'a [Relationship],
    c: &'a a::TextUnderlineFillGroupWrapperChoiceChoice,
) -> Result<TextFill<'a>, ColorError> {
    use a::TextUnderlineFillGroupWrapperChoiceChoice as C;
    Ok(match c {
        C::NoFill(_) => TextFill::None,
        C::SolidFill(s) => TextFill::Solid(palette.solid(s, None)?),
        C::GradFill(g) => gradient(palette, g)?,
        C::PattFill(f) => pattern(palette, f)?,
        C::BlipFill(b) => TextFill::Picture { fill: b, rels },
        C::GrpFill(_) => TextFill::Group,
    })
}

fn effects<'a>(
    palette: &Palette,
    e: &'a a::TextCharacterPropertiesChoice2Choice,
) -> Result<RunEffects<'a>, ColorError> {
    let glow = |g: &'a a::GlowEffect| -> Result<Glow<'a>, ColorError> {
        let c = g.choice.as_ref().ok_or(ColorError::NoColor)?;
        Ok(Glow {
            effect: g,
            color: palette.resolve(c)?,
        })
    };
    let outer = |s: &'a a::OuterShadowEffect| -> Result<OuterShadow<'a>, ColorError> {
        let c = s.choice.as_ref().ok_or(ColorError::NoColor)?;
        Ok(OuterShadow {
            effect: s,
            color: palette.resolve(c)?,
        })
    };
    let inner = |s: &'a a::InnerShadowEffect| -> Result<InnerShadow<'a>, ColorError> {
        let c = s.choice.as_ref().ok_or(ColorError::NoColor)?;
        Ok(InnerShadow {
            effect: s,
            color: palette.resolve(c)?,
        })
    };
    match e {
        a::TextCharacterPropertiesChoice2Choice::EffectLst(l) => Ok(RunEffects {
            glow: l.glow.as_deref().map(glow).transpose()?,
            outer_shadow: l.outer_shdw.as_deref().map(outer).transpose()?,
            inner_shadow: l.inner_shdw.as_deref().map(inner).transpose()?,
            reflection: l.reflection.as_deref(),
        }),
        a::TextCharacterPropertiesChoice2Choice::EffectDag(d) => {
            let mut out = RunEffects::default();
            for child in &d.choice {
                match child {
                    a::EffectContainerChoiceChoice::Glow(g) if out.glow.is_none() => {
                        out.glow = Some(glow(g)?);
                    }
                    a::EffectContainerChoiceChoice::OuterShdw(s) if out.outer_shadow.is_none() => {
                        out.outer_shadow = Some(outer(s)?);
                    }
                    a::EffectContainerChoiceChoice::InnerShdw(s) if out.inner_shadow.is_none() => {
                        out.inner_shadow = Some(inner(s)?);
                    }
                    a::EffectContainerChoiceChoice::Reflection(r) if out.reflection.is_none() => {
                        out.reflection = Some(r);
                    }
                    _ => {}
                }
            }
            Ok(out)
        }
    }
}
