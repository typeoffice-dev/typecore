//! The fills, lines and effects a drawing states or its theme's format scheme gives through a
//! style reference, whichever of the schema's identical choices they were stated in.

use super::Theme;
use crate::schema::a;

/// A fill, whichever of the schema's identical fill choices it was stated in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fill<'a> {
    None,
    Solid(&'a a::SolidColorFillProperties),
    Gradient(&'a a::GradientFillProperties),
    Picture(&'a a::BlipFillProperties),
    Pattern(&'a a::PatternFillProperties),
    /// The fill of the group the shape is in.
    Group,
}

macro_rules! fill_from {
    ($($ty:ty),*) => {$(
        impl<'a> From<&'a $ty> for Fill<'a> {
            fn from(c: &'a $ty) -> Self {
                type C = $ty;
                match c {
                    C::NoFill(_) => Fill::None,
                    C::SolidFill(f) => Fill::Solid(f),
                    C::GradFill(f) => Fill::Gradient(f),
                    C::BlipFill(f) => Fill::Picture(f),
                    C::PattFill(f) => Fill::Pattern(f),
                    C::GrpFill(_) => Fill::Group,
                }
            }
        }
    )*};
}

fill_from!(
    a::ShapePropertiesChoice2Choice,
    a::FillStyleListChoiceChoice,
    a::BackgroundFillStyleListChoiceChoice,
    a::GroupShapePropertiesChoiceChoice,
    a::TablePropertiesChoiceChoice,
    a::TableCellPropertiesFillPropertiesChoice,
    a::FillPropertiesChoiceChoice
);

impl<'a> From<&'a a::LinePropertiesChoiceChoice> for Fill<'a> {
    fn from(c: &'a a::LinePropertiesChoiceChoice) -> Self {
        match c {
            a::LinePropertiesChoiceChoice::NoFill(_) => Fill::None,
            a::LinePropertiesChoiceChoice::SolidFill(f) => Fill::Solid(f),
            a::LinePropertiesChoiceChoice::GradFill(f) => Fill::Gradient(f),
            a::LinePropertiesChoiceChoice::PattFill(f) => Fill::Pattern(f),
        }
    }
}

/// A value the theme gives through a style reference, with the color the reference
/// names for the format's `phClr`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Themed<'a, T> {
    pub value: T,
    pub placeholder_color: Option<&'a a::StyleMatrixReferenceChoiceChoice>,
}

/// How a line's corners are joined (`a:round`, `a:bevel`, `a:miter`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineJoin {
    Round,
    Bevel,
    Miter,
}

/// The values a product takes where no stage states one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawingDefaults {
    /// The join of a line no stage states.
    pub line_join: LineJoin,
}

/// An effect list or an effect container.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effects<'a> {
    List(&'a a::EffectList),
    Container(&'a a::EffectContainer),
}

impl<'a> Theme<'a> {
    /// The fill a style reference's `idx` names in the format scheme: 1 to 999 the fill
    /// styles, 1001 and up the background fill styles, 0 no fill.
    pub fn fill_style(&self, r: &'a a::StyleMatrixReference) -> Option<Themed<'a, Fill<'a>>> {
        let idx = r.idx?;
        let scheme = self.formats?;
        let value = match idx {
            0 => Fill::None,
            1..=999 => scheme
                .fill_style_lst
                .as_deref()?
                .choice
                .get(usize::try_from(idx.checked_sub(1)?).ok()?)?
                .into(),
            _ => scheme
                .bg_fill_style_lst
                .as_deref()?
                .choice
                .get(usize::try_from(idx.checked_sub(1001)?).ok()?)?
                .into(),
        };
        Some(Themed {
            value,
            placeholder_color: r.choice.as_ref(),
        })
    }

    /// The line style a style reference's `idx` names in the format scheme.
    pub fn line_style(&self, r: &'a a::StyleMatrixReference) -> Option<&'a a::LineProperties> {
        let idx = usize::try_from(r.idx?.checked_sub(1)?).ok()?;
        self.formats?.ln_style_lst.as_deref()?.ln.get(idx)
    }

    /// The effect style a style reference's `idx` names in the format scheme.
    pub fn effect_style(&self, r: &'a a::StyleMatrixReference) -> Option<Effects<'a>> {
        let idx = usize::try_from(r.idx?.checked_sub(1)?).ok()?;
        let item = self
            .formats?
            .effect_style_lst
            .as_deref()?
            .effect_style
            .get(idx)?;
        Some(match item.choice.as_ref()? {
            a::EffectStyleItemChoiceChoice::EffectLst(l) => Effects::List(l),
            a::EffectStyleItemChoiceChoice::EffectDag(d) => Effects::Container(d),
        })
    }
}
