//! Why a page could not be drawn.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use slideglance_draw::DrawError;
use typecore_model::element::ElementKind;
use typecore_model::resolve::ColorError;
use typecore_text::applied::TextError;

/// Why a page could not be drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum RenderError {
    /// What the product failed to read of its document: a part it does not hold, a text body
    /// naming something it lacks.
    Product(ProductError),
    /// A colour the page paints with cannot be resolved.
    Color(ColorError),
    /// An item came out with a value the display list refuses.
    Draw(DrawError),
    /// A text body refers to a relationship or a file the document does not hold.
    Text(TextError),
    /// The page holds something this renderer does not draw yet, and the
    /// caller asked for it.
    NotImplemented(&'static str),
    /// The page's text asks for faces of the app font set whose files have not arrived:
    /// it is not drawn in another face. The groups it waits for, by identifier, in the order
    /// first asked (the product's drawing answers them with the files).
    Waiting(Vec<String>),
    /// An element view whose product is not the element of its kind the product reading it
    /// keeps: a product reads only the element of its own schema a view was made from.
    ForeignElement(ElementKind),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Product(e) => write!(f, "{e}"),
            Self::Color(e) => write!(f, "a colour cannot be resolved: {e}"),
            Self::Draw(e) => write!(f, "an item cannot be drawn: {e}"),
            Self::Text(e) => write!(f, "a text body cannot be read: {e}"),
            Self::NotImplemented(feature) => {
                write!(f, "renderer feature not implemented: {feature}")
            }
            Self::Waiting(groups) => write!(
                f,
                "the slide waits for app font groups not fetched: {}",
                groups.join(", ")
            ),
            Self::ForeignElement(kind) => {
                write!(
                    f,
                    "a {kind:?} element view is not over an element this product keeps"
                )
            }
        }
    }
}

impl Error for RenderError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Product(e) => Some(e.error.as_ref()),
            Self::Color(e) => Some(e),
            Self::Draw(e) => Some(e),
            Self::Text(e) => Some(e),
            Self::NotImplemented(_) | Self::Waiting(_) | Self::ForeignElement(_) => None,
        }
    }
}

/// A product's failure to read its document, with what it was reading: printed as
/// `{context}: {error}`.
#[derive(Debug, Clone)]
pub struct ProductError {
    context: &'static str,
    error: Arc<dyn Error + Send + Sync>,
}

impl ProductError {
    /// The failure `error` met while reading `context` (`the slide cannot be resolved`).
    pub fn new(context: &'static str, error: impl Error + Send + Sync + 'static) -> Self {
        ProductError {
            context,
            error: Arc::new(error),
        }
    }

    /// The product's own error, when it is an `E`.
    pub fn downcast_ref<E: Error + 'static>(&self) -> Option<&E> {
        self.error.downcast_ref()
    }
}

impl fmt::Display for ProductError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.context, self.error)
    }
}

/// Two failures are equal when they read the same and say the same.
impl PartialEq for ProductError {
    fn eq(&self, other: &Self) -> bool {
        self.context == other.context && self.error.to_string() == other.error.to_string()
    }
}

impl From<ColorError> for RenderError {
    fn from(e: ColorError) -> Self {
        Self::Color(e)
    }
}

impl From<TextError> for RenderError {
    fn from(e: TextError) -> Self {
        Self::Text(e)
    }
}

impl From<DrawError> for RenderError {
    fn from(e: DrawError) -> Self {
        Self::Draw(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_includes_feature_name() {
        let err = RenderError::NotImplemented("effects");
        assert_eq!(err.to_string(), "renderer feature not implemented: effects");
    }

    #[test]
    fn equality_by_feature_tag() {
        assert_eq!(
            RenderError::NotImplemented("effects"),
            RenderError::NotImplemented("effects")
        );
        assert_ne!(
            RenderError::NotImplemented("effects"),
            RenderError::NotImplemented("spAutofit")
        );
    }

    #[test]
    fn a_text_failure_keeps_its_own_error() {
        let text = RenderError::from(TextError::MissingAsset {
            path: "a.png".into(),
        });
        assert_eq!(
            text,
            RenderError::Text(TextError::MissingAsset {
                path: "a.png".into()
            })
        );
        assert!(text.source().is_some());
    }
}
