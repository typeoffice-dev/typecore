//! What a drawer reads of an element through its product's inheritance: the frame and the
//! shape and text body properties an element takes once the product's stages are
//! consulted, whether it stands in a placeholder, and whether it takes its build unit's
//! background. The product implements it over its own scopes.

use typecore_font::text_model::TextBody;
use typecore_model::element::ElementView;
use typecore_model::relationship::Relationship;
use typecore_model::resolve::{Applied, AppliedBody, AppliedShape, Source, Theme};
use typecore_model::schema::a;
use typecore_text::applied::ParagraphPaint;

use crate::RenderError;

/// An element's values through its product's inheritance.
pub trait Inheritance<'a> {
    /// The frame the element is drawn in: its own, else the one a stage gives it; `None` for
    /// an element with neither.
    fn frame(
        &self,
        element: &ElementView<'a>,
    ) -> Result<Option<Applied<'a, &'a a::Transform2D>>, RenderError>;
    /// The fill, line and effects of a shape, a picture or a connector: its own, then its
    /// style references, then what the product's stages give.
    fn shape(&self, element: &ElementView<'a>) -> Result<AppliedShape<'a>, RenderError>;
    /// As [`Inheritance::shape`], for an element that states none of it itself: what its style
    /// references name, then what the product's stages give.
    fn inherited_shape(&self, element: &ElementView<'a>) -> Result<AppliedShape<'a>, RenderError>;
    /// Whether the element stands in one of the product's placeholders, which a stage of
    /// the product's inheritance fills.
    fn is_placeholder(&self, element: &ElementView<'a>) -> Result<bool, RenderError>;
    /// The text body properties of a shape.
    fn body(&self, element: &ElementView<'a>) -> Result<AppliedBody<'a>, RenderError>;
    /// Whether a shape is filled with its build unit's background.
    fn uses_background(&self, element: &ElementView<'a>) -> Result<bool, RenderError>;
    /// The theme the build unit draws with.
    fn theme(&self) -> Theme<'a>;
    /// The relationships of the part a value a stage gives (`source`) was stated in, which the
    /// pictures the value names are found through.
    fn rels(&self, source: Source<'a>) -> &'a [Relationship];
    /// A shape's words as the text model, every property resolved; `None` for a shape that
    /// states no text body.
    fn text_body(&self, element: &ElementView<'a>) -> Result<Option<TextBody>, RenderError>;
    /// The empty body a shape stating none takes once its first letter is typed.
    fn empty_text_body(&self, element: &ElementView<'a>) -> Result<Option<TextBody>, RenderError>;
    /// What paints a shape's runs, paragraph by paragraph; `None` for no text body.
    fn text_paint(
        &self,
        element: &ElementView<'a>,
    ) -> Result<Option<Vec<ParagraphPaint<'a>>>, RenderError>;
}
