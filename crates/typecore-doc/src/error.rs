//! Why a document could not be built or written ([`DocError`]): what the shared build refuses,
//! and what a product refuses of its own ([`ProductError`]), which the shared code reads only as
//! an error and as diagnostics.

use std::any::Any;
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use typecore_package::Question;
use typecore_registry::diagnostic::{Code, Diagnostic};
use typecore_script::ScriptError;

use crate::eval::EvalError;

/// Why a document could not be built or written.
#[derive(Debug)]
pub enum DocError {
    /// Sources that could not be transformed: `syntax` diagnostics.
    Author(Vec<Diagnostic>),
    /// The document did not evaluate.
    Script(ScriptError),
    /// What the evaluated tree says that the model cannot take, with source positions:
    /// every diagnostic of the evaluation and the build, at least one of them an error.
    Model(Vec<Diagnostic>),
    /// What the product refused of its own: its layout, its package or its clipboard. It is
    /// shared, so the memo keeps a failure a build of the same inputs gives again.
    Product(Arc<dyn ProductError>),
}

/// What a product refuses of its own building or writing of a document: an error the shared
/// code shows, tells as diagnostics, and hands back to the product by its type.
pub trait ProductError: Error + Send + Sync + 'static {
    /// The error as diagnostics: none unless the product has a code for it.
    fn diagnostics(&self) -> Vec<Diagnostic> {
        Vec::new()
    }

    /// The error, to read back by its type.
    fn as_any(&self) -> &dyn Any;

    /// The question an application asks before it opens again the package this refused: none
    /// unless the product's read refused it for a password, its integrity or a repair.
    fn question(&self) -> Option<Question> {
        None
    }

    /// Whether a build of the same inputs fails with this again, so the memo keeps it for
    /// them in place of building again: none unless the product says so.
    fn kept(&self) -> bool {
        false
    }
}

impl fmt::Display for DocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lines = |f: &mut fmt::Formatter<'_>, items: Vec<String>| -> fmt::Result {
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    writeln!(f)?;
                }
                write!(f, "{item}")?;
            }
            Ok(())
        };
        match self {
            DocError::Author(errors) => lines(f, errors.iter().map(ToString::to_string).collect()),
            DocError::Script(e) => write!(f, "{e}"),
            DocError::Model(findings) => {
                lines(f, findings.iter().map(ToString::to_string).collect())
            }
            DocError::Product(e) => write!(f, "{e}"),
        }
    }
}

impl Error for DocError {}

impl From<EvalError> for DocError {
    fn from(error: EvalError) -> Self {
        match error {
            EvalError::Author(errors) => DocError::Author(errors),
            EvalError::Script(e) => DocError::Script(e),
        }
    }
}

impl DocError {
    /// The error as diagnostics: the records of the transform, the evaluation and the
    /// build, a module that cannot be found as `module-unresolved`, and what the product
    /// answers for its own error. An engine failure and a thrown exception have no code and
    /// answer none.
    #[must_use]
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        match self {
            DocError::Author(d) | DocError::Model(d) => d.clone(),
            DocError::Script(ScriptError::Runtime(d)) => d.clone(),
            DocError::Script(ScriptError::Module(m)) => {
                vec![Diagnostic::new(Code::ModuleUnresolved, m.clone())]
            }
            DocError::Script(_) => Vec::new(),
            DocError::Product(e) => e.diagnostics(),
        }
    }

    /// The question an application asks before it opens again the package this refused
    /// ([`ProductError::question`]); `None` for every refusal of the shared build.
    #[must_use]
    pub fn question(&self) -> Option<Question> {
        match self {
            DocError::Product(e) => e.question(),
            _ => None,
        }
    }

    /// The product's own error, when it is an `E`.
    #[must_use]
    pub fn product<E: ProductError>(&self) -> Option<&E> {
        match self {
            DocError::Product(e) => e.as_any().downcast_ref::<E>(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A product's error with a code of its own.
    #[derive(Debug)]
    struct Refused;

    impl fmt::Display for Refused {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("refused")
        }
    }

    impl Error for Refused {}

    impl ProductError for Refused {
        fn diagnostics(&self) -> Vec<Diagnostic> {
            vec![Diagnostic::new(Code::KeyDuplicate, "refused".to_owned())]
        }

        fn as_any(&self) -> &dyn Any {
            self
        }
    }

    #[test]
    fn a_products_error_is_shown_told_and_read_back_by_its_type() {
        let error = DocError::Product(Arc::new(Refused));
        assert_eq!(error.to_string(), "refused");
        assert_eq!(error.diagnostics()[0].code, Code::KeyDuplicate);
        assert!(error.product::<Refused>().is_some());
        assert!(DocError::Model(Vec::new()).product::<Refused>().is_none());
    }
}
