//! The fills, lines and effects a drawing states or its theme's format scheme gives through a
//! style reference, whichever of the schema's identical choices they were stated in.

use super::{Applied, Source, Theme};
use crate::element::ElementView;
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
    fn effect_item(&self, r: &'a a::StyleMatrixReference) -> Option<&'a a::EffectStyleItem> {
        let idx = usize::try_from(r.idx?.checked_sub(1)?).ok()?;
        let styles = self.formats?.effect_style_lst.as_deref()?;
        styles.effect_style.get(idx)
    }

    /// The effects of the effect style a style reference names.
    pub fn effect_style(&self, r: &'a a::StyleMatrixReference) -> Option<Effects<'a>> {
        Some(match self.effect_item(r)?.choice.as_ref()? {
            a::EffectStyleItemChoiceChoice::EffectLst(l) => Effects::List(l),
            a::EffectStyleItemChoiceChoice::EffectDag(d) => Effects::Container(d),
        })
    }

    /// The 3-D scene of the effect style a style reference names.
    pub fn scene_style(&self, r: &'a a::StyleMatrixReference) -> Option<&'a a::Scene3D> {
        self.effect_item(r)?.scene3d.as_deref()
    }

    /// The 3-D format of the effect style a style reference names.
    pub fn solid_style(
        &self,
        r: &'a a::StyleMatrixReference,
    ) -> Option<Themed<'a, &'a a::Shape3D>> {
        Some(Themed {
            value: self.effect_item(r)?.sp3d.as_deref()?,
            placeholder_color: r.choice.as_ref(),
        })
    }
}

/// A line, one property at a time.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AppliedLine<'a> {
    pub width: Option<Applied<'a, i64>>,
    pub fill: Option<Applied<'a, Themed<'a, Fill<'a>>>>,
    pub dash: Option<Applied<'a, &'a a::LinePropertiesChoice2Choice>>,
    pub join: Option<Applied<'a, &'a a::LinePropertiesChoice3Choice>>,
    pub cap: Option<Applied<'a, &'a a::LineCap>>,
    pub compound: Option<Applied<'a, &'a a::CompoundLine>>,
    pub alignment: Option<Applied<'a, &'a a::PenAlignment>>,
    pub head_end: Option<Applied<'a, &'a a::LineEndProperties>>,
    pub tail_end: Option<Applied<'a, &'a a::LineEndProperties>>,
}

impl AppliedLine<'_> {
    /// The join the line is drawn with: the one a stage states, else the `defaults`' join.
    #[must_use]
    pub fn applied_join(&self, defaults: &DrawingDefaults) -> LineJoin {
        self.join
            .as_ref()
            .map_or(defaults.line_join, |j| match j.value {
                a::LinePropertiesChoice3Choice::Round(_) => LineJoin::Round,
                a::LinePropertiesChoice3Choice::Bevel(_) => LineJoin::Bevel,
                a::LinePropertiesChoice3Choice::Miter(_) => LineJoin::Miter,
            })
    }
}

/// A shape's, a picture's or a connector's effective shape properties.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AppliedShape<'a> {
    /// `a:prstGeom` or `a:custGeom`.
    pub geometry: Option<Applied<'a, &'a a::ShapePropertiesChoiceChoice>>,
    pub fill: Option<Applied<'a, Themed<'a, Fill<'a>>>>,
    pub line: AppliedLine<'a>,
    pub effects: Option<Applied<'a, Themed<'a, Effects<'a>>>>,
    /// The 3-D scene the shape is seen in (`a:scene3d`).
    pub scene: Option<Applied<'a, &'a a::Scene3D>>,
    /// The shape's 3-D format (`a:sp3d`), which is drawn in a scene alone.
    pub solid: Option<Applied<'a, Themed<'a, &'a a::Shape3D>>>,
}

/// The fill a node stating `a:grpFill` takes: the fill of the nearest group in `ancestors`
/// (nearest first, the shape tree's root last) whose group properties state a fill other
/// than `a:grpFill`. `None` where none states one, and the node is drawn unfilled.
pub fn group_fill<'a>(ancestors: &[ElementView<'a>]) -> Option<Applied<'a, Themed<'a, Fill<'a>>>> {
    ancestors.iter().find_map(|group| {
        let fill = Fill::from(group.group_properties?.choice.as_ref()?);
        (fill != Fill::Group).then(|| {
            Applied::new(
                Themed {
                    value: fill,
                    placeholder_color: None,
                },
                Source::Group,
            )
        })
    })
}

/// The effects of the nearest group around a shape that states some: PowerPoint 16.114 for
/// Mac drew a group's effect container over each of its shapes as over a shape stating it
/// (`testing/powerpoint-probes/not-drawn`, `same-group-effects`), and cast the effects of a
/// group's list from all of them together (`testing/powerpoint-probes/reflections`,
/// `grouped-effects`).
pub fn group_effects<'a>(ancestors: &[ElementView<'a>]) -> Option<Effects<'a>> {
    ancestors.iter().find_map(|group| {
        Some(match group.group_properties?.choice_2.as_ref()? {
            a::GroupShapePropertiesChoice2Choice::EffectLst(l) => Effects::List(l),
            a::GroupShapePropertiesChoice2Choice::EffectDag(d) => Effects::Container(d),
        })
    })
}
