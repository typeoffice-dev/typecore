//! The effects of an element drawn in a 3D scene.
//!
//! PowerPoint 16.114 casts the shadows of such an element and lays its reflection from what it
//! draws flat, neither raised nor lit, on the backdrop of its scene, which the camera sees behind
//! it: the reflection of a deep picture turned by its camera showed the picture's own colours,
//! none of its sides, at the back of its depth, and the shadow of one seen in perspective narrowed
//! with it, as wide as the picture and its line. It leaves the soft edges and the inner shadow of a
//! solid out (`testing/powerpoint-probes/three-d-kinds`, `pictures` and `flats`;
//! `three-d-placement`, `shadow`).

use std::borrow::Cow;

use typecore_draw::Item;

use super::Body;
use super::copy::Copy;
use super::extent::{Extent, Lit};
use super::spec::{EffectList, EffectsSpec};
use crate::error::RenderError;
use crate::three_d::Backdrop;

/// An element drawn in a 3D scene, as its effects take it.
pub(crate) struct InScene {
    /// What it draws flat in its box, mirrored as the camera sees it; nothing for an element whose
    /// effects cast nothing ([`super::ElementEffects::casts`]).
    pub flat: Body,
    /// The plane behind it that takes its shadows and its reflection; `None` where that faces away
    /// from the camera, which shows neither.
    pub backdrop: Option<Backdrop>,
    /// Whether the scene raises it.
    pub solid: bool,
}

impl InScene {
    /// `spec` as the element shows it.
    pub(super) fn effects<'e>(&self, spec: &'e EffectsSpec) -> Cow<'e, EffectsSpec> {
        match spec {
            EffectsSpec::List(list)
                if self.solid && (list.soft_edge.is_some() || list.inner_shadow.is_some()) =>
            {
                Cow::Owned(EffectsSpec::List(Box::new(EffectList {
                    soft_edge: None,
                    inner_shadow: None,
                    ..(**list).clone()
                })))
            }
            _ => Cow::Borrowed(spec),
        }
    }

    /// `copy` of `flat`, part of what the element draws flat, on the backdrop; `None` where the
    /// camera shows nothing of it.
    pub(super) fn laid(
        &self,
        copy: &Copy,
        extent: &Extent<'_>,
        flat: &[Item],
    ) -> Result<Option<Item>, RenderError> {
        let (Some(backdrop), Some(area)) = (&self.backdrop, copy.area(extent, flat)) else {
            return Ok(None);
        };
        let Some(item) = copy.items(extent, flat, &Lit::default(), 0.0)? else {
            return Ok(None);
        };
        Ok(backdrop.lay(item, area)?)
    }
}
