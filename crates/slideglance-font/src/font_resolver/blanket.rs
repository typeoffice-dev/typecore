//! The resolver traits implemented for references and smart pointers.

use super::*;

// Allow `&dyn FontResolver` and `Box<dyn FontResolver>` to forward.
impl<T: FontResolver + ?Sized> FontResolver for &T {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        (**self).resolve(name)
    }

    fn last_resort(&self, requested: &str) -> Option<Arc<FontFace>> {
        (**self).last_resort(requested)
    }

    fn last_resort_for_text(&self, requested: &str, text: &str) -> Option<Arc<FontFace>> {
        (**self).last_resort_for_text(requested, text)
    }

    fn resolve_theme(&self, requested: &str, theme_family: &str) -> Option<Arc<FontFace>> {
        (**self).resolve_theme(requested, theme_family)
    }

    fn resolve_candidate(
        &self,
        requested: &str,
        candidate: &str,
        step: FontStep,
    ) -> Option<Arc<FontFace>> {
        (**self).resolve_candidate(requested, candidate, step)
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        (**self).resolve_answered(name)
    }

    fn resolve_added(&self, name: &str) -> Option<Arc<FontFace>> {
        (**self).resolve_added(name)
    }

    fn resolve_added_answered(&self, name: &str) -> Option<Answer> {
        (**self).resolve_added_answered(name)
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        (**self).resolve_variant_face(name, style)
    }

    fn resolve_variant_face_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        (**self).resolve_variant_face_added(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        (**self).declared_faces()
    }

    fn chain_end(&self) -> Option<&FaceList> {
        (**self).chain_end()
    }

    fn chain_end_waiting(&self, text: &str) -> Option<WaitingFace> {
        (**self).chain_end_waiting(text)
    }

    fn linked_names(&self, style: GlyphLinkStyle, script: Script) -> Vec<&'static str> {
        (**self).linked_names(style, script)
    }

    fn resolve_linked(&self, name: &str) -> Option<Arc<FontFace>> {
        (**self).resolve_linked(name)
    }
}

impl<T: FontResolver + ?Sized> FontResolver for Box<T> {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        (**self).resolve(name)
    }

    fn last_resort(&self, requested: &str) -> Option<Arc<FontFace>> {
        (**self).last_resort(requested)
    }

    fn last_resort_for_text(&self, requested: &str, text: &str) -> Option<Arc<FontFace>> {
        (**self).last_resort_for_text(requested, text)
    }

    fn resolve_theme(&self, requested: &str, theme_family: &str) -> Option<Arc<FontFace>> {
        (**self).resolve_theme(requested, theme_family)
    }

    fn resolve_candidate(
        &self,
        requested: &str,
        candidate: &str,
        step: FontStep,
    ) -> Option<Arc<FontFace>> {
        (**self).resolve_candidate(requested, candidate, step)
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        (**self).resolve_answered(name)
    }

    fn resolve_added(&self, name: &str) -> Option<Arc<FontFace>> {
        (**self).resolve_added(name)
    }

    fn resolve_added_answered(&self, name: &str) -> Option<Answer> {
        (**self).resolve_added_answered(name)
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        (**self).resolve_variant_face(name, style)
    }

    fn resolve_variant_face_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        (**self).resolve_variant_face_added(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        (**self).declared_faces()
    }

    fn chain_end(&self) -> Option<&FaceList> {
        (**self).chain_end()
    }

    fn chain_end_waiting(&self, text: &str) -> Option<WaitingFace> {
        (**self).chain_end_waiting(text)
    }

    fn linked_names(&self, style: GlyphLinkStyle, script: Script) -> Vec<&'static str> {
        (**self).linked_names(style, script)
    }

    fn resolve_linked(&self, name: &str) -> Option<Arc<FontFace>> {
        (**self).resolve_linked(name)
    }
}

impl<T: FontResolver + ?Sized> FontResolver for Arc<T> {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        (**self).resolve(name)
    }

    fn last_resort(&self, requested: &str) -> Option<Arc<FontFace>> {
        (**self).last_resort(requested)
    }

    fn last_resort_for_text(&self, requested: &str, text: &str) -> Option<Arc<FontFace>> {
        (**self).last_resort_for_text(requested, text)
    }

    fn resolve_theme(&self, requested: &str, theme_family: &str) -> Option<Arc<FontFace>> {
        (**self).resolve_theme(requested, theme_family)
    }

    fn resolve_candidate(
        &self,
        requested: &str,
        candidate: &str,
        step: FontStep,
    ) -> Option<Arc<FontFace>> {
        (**self).resolve_candidate(requested, candidate, step)
    }

    fn resolve_answered(&self, name: &str) -> Option<Answer> {
        (**self).resolve_answered(name)
    }

    fn resolve_added(&self, name: &str) -> Option<Arc<FontFace>> {
        (**self).resolve_added(name)
    }

    fn resolve_added_answered(&self, name: &str) -> Option<Answer> {
        (**self).resolve_added_answered(name)
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        (**self).resolve_variant_face(name, style)
    }

    fn resolve_variant_face_added(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        (**self).resolve_variant_face_added(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        (**self).declared_faces()
    }

    fn chain_end(&self) -> Option<&FaceList> {
        (**self).chain_end()
    }

    fn chain_end_waiting(&self, text: &str) -> Option<WaitingFace> {
        (**self).chain_end_waiting(text)
    }

    fn linked_names(&self, style: GlyphLinkStyle, script: Script) -> Vec<&'static str> {
        (**self).linked_names(style, script)
    }

    fn resolve_linked(&self, name: &str) -> Option<Arc<FontFace>> {
        (**self).resolve_linked(name)
    }
}
