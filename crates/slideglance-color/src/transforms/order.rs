//! The order a colour's transforms were written in.
//!
//! `PowerPoint` applies the children of a colour element in document order,
//! and the stages do not commute: `C0504D` with `redMod 150%` then
//! `lumMod 70%` draws `BC1E1B`, and with the two written the other way round
//! draws `A73431` (`testing/powerpoint-probes/vrt-variants`,
//! `colour-transforms`). [`WrittenOrder`] keeps that order beside the fields
//! of [`ColorTransform`].

use super::ColorTransform;

/// One colour transform element, without its amount. The alpha transforms
/// act on opacity alone, which no colour transform reads, so they are not
/// listed.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TransformKind {
    /// `<a:hue>`
    Hue,
    /// `<a:hueOff>`
    HueOff,
    /// `<a:hueMod>`
    HueMod,
    /// `<a:sat>`
    Sat,
    /// `<a:satOff>`
    SatOff,
    /// `<a:satMod>`
    SatMod,
    /// `<a:lum>`
    Lum,
    /// `<a:lumOff>`
    LumOff,
    /// `<a:lumMod>`
    LumMod,
    /// `<a:red>`
    Red,
    /// `<a:redOff>`
    RedOff,
    /// `<a:redMod>`
    RedMod,
    /// `<a:green>`
    Green,
    /// `<a:greenOff>`
    GreenOff,
    /// `<a:greenMod>`
    GreenMod,
    /// `<a:blue>`
    Blue,
    /// `<a:blueOff>`
    BlueOff,
    /// `<a:blueMod>`
    BlueMod,
    /// `<a:comp>`
    Comp,
    /// `<a:inv>`
    Inv,
    /// `<a:gray>`
    Gray,
    /// `<a:gamma>`
    Gamma,
    /// `<a:invGamma>`
    InvGamma,
    /// `<a:tint>`
    Tint,
    /// `<a:shade>`
    Shade,
}

/// How many distinct [`TransformKind`]s there are, and so the most a
/// [`WrittenOrder`] holds.
const KINDS: usize = 25;

/// A step of [`super::apply_color_transforms`]: the transforms of one stage
/// written next to each other are applied together.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    Hsl,
    Channels,
    Comp,
    Inv,
    Gray,
    Gamma,
    InvGamma,
    Tint,
    Shade,
}

impl Stage {
    /// The order the stages take for transforms with no written order: a
    /// [`ColorTransform`] built in code, and whatever fields a written order
    /// leaves out.
    pub(super) const STAGED: [Self; 9] = [
        Self::Hsl,
        Self::Channels,
        Self::Comp,
        Self::Inv,
        Self::Gray,
        Self::Gamma,
        Self::InvGamma,
        Self::Tint,
        Self::Shade,
    ];
}

impl TransformKind {
    pub(super) fn stage(self) -> Stage {
        match self {
            Self::Hue
            | Self::HueOff
            | Self::HueMod
            | Self::Sat
            | Self::SatOff
            | Self::SatMod
            | Self::Lum
            | Self::LumOff
            | Self::LumMod => Stage::Hsl,
            Self::Red
            | Self::RedOff
            | Self::RedMod
            | Self::Green
            | Self::GreenOff
            | Self::GreenMod
            | Self::Blue
            | Self::BlueOff
            | Self::BlueMod => Stage::Channels,
            Self::Comp => Stage::Comp,
            Self::Inv => Stage::Inv,
            Self::Gray => Stage::Gray,
            Self::Gamma => Stage::Gamma,
            Self::InvGamma => Stage::InvGamma,
            Self::Tint => Stage::Tint,
            Self::Shade => Stage::Shade,
        }
    }

    /// Moves this kind's field from `from` to `to`, leaving it unset in
    /// `from`.
    pub(super) fn carry(self, from: &mut ColorTransform, to: &mut ColorTransform) {
        fn flag(from: &mut bool, to: &mut bool) {
            *to = std::mem::take(from);
        }
        match self {
            Self::Hue => to.hue = from.hue.take(),
            Self::HueOff => to.hue_off = from.hue_off.take(),
            Self::HueMod => to.hue_mod = from.hue_mod.take(),
            Self::Sat => to.sat = from.sat.take(),
            Self::SatOff => to.sat_off = from.sat_off.take(),
            Self::SatMod => to.sat_mod = from.sat_mod.take(),
            Self::Lum => to.lum = from.lum.take(),
            Self::LumOff => to.lum_off = from.lum_off.take(),
            Self::LumMod => to.lum_mod = from.lum_mod.take(),
            Self::Red => to.red = from.red.take(),
            Self::RedOff => to.red_off = from.red_off.take(),
            Self::RedMod => to.red_mod = from.red_mod.take(),
            Self::Green => to.green = from.green.take(),
            Self::GreenOff => to.green_off = from.green_off.take(),
            Self::GreenMod => to.green_mod = from.green_mod.take(),
            Self::Blue => to.blue = from.blue.take(),
            Self::BlueOff => to.blue_off = from.blue_off.take(),
            Self::BlueMod => to.blue_mod = from.blue_mod.take(),
            Self::Comp => flag(&mut from.comp, &mut to.comp),
            Self::Inv => flag(&mut from.inv, &mut to.inv),
            Self::Gray => flag(&mut from.gray, &mut to.gray),
            Self::Gamma => flag(&mut from.gamma, &mut to.gamma),
            Self::InvGamma => flag(&mut from.inv_gamma, &mut to.inv_gamma),
            Self::Tint => to.tint = from.tint.take(),
            Self::Shade => to.shade = from.shade.take(),
        }
    }

    fn is_blend(self) -> bool {
        matches!(self, Self::Tint | Self::Shade)
    }
}

/// The colour transforms of a [`ColorTransform`] in the order a document
/// wrote them. Empty for a transform built in code, which takes the staged
/// order ([`super::apply_color_transforms`]).
///
/// [`ColorTransform`] holds one value per element, so an element written
/// twice keeps its last value at its last place.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WrittenOrder {
    kinds: [Option<TransformKind>; KINDS],
}

impl WrittenOrder {
    /// Records `kind` as written after every kind recorded so far.
    pub fn push(&mut self, kind: TransformKind) {
        let mut kept = self.iter().filter(|&k| k != kind).collect::<Vec<_>>();
        kept.push(kind);
        *self = Self::of(&kept);
    }

    /// The kinds in the order written.
    pub fn iter(&self) -> impl Iterator<Item = TransformKind> + '_ {
        self.kinds.iter().map_while(|k| *k)
    }

    /// Whether no order was written.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kinds[0].is_none()
    }

    /// Whether another transform is written after the `tint` and `shade`,
    /// and every `tint` and `shade` written comes before every other
    /// transform, so the blend stage leads.
    #[must_use]
    pub fn blend_leads(&self) -> bool {
        let mut after = self.iter().skip_while(|k| k.is_blend()).peekable();
        after.peek().is_some() && after.all(|k| !k.is_blend())
    }

    fn of(kinds: &[TransformKind]) -> Self {
        let mut order = Self::default();
        for (slot, kind) in order.kinds.iter_mut().zip(kinds) {
            *slot = Some(*kind);
        }
        order
    }
}

impl ColorTransform {
    /// This transform with its `tint` and `shade` moved ahead of every other
    /// transform, `tint` first: how a colour carried in ahead of a written
    /// colour's own transforms is applied.
    #[must_use]
    pub fn with_blend_first(mut self) -> Self {
        let mut kinds = Vec::with_capacity(KINDS);
        if self.tint.is_some() {
            kinds.push(TransformKind::Tint);
        }
        if self.shade.is_some() {
            kinds.push(TransformKind::Shade);
        }
        kinds.extend(self.order.iter().filter(|k| !k.is_blend()));
        self.order = WrittenOrder::of(&kinds);
        self
    }
}
