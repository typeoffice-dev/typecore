//! Why a query has no answer ([`QueryError`]), with the check that says why a document did
//! not build ([`CheckReport`]). A product's own reasons travel as
//! [`QueryError::Product`]: the product writes them with their own `kind`, so the wire form is
//! one tagged object whichever crate names the reason.

use std::any::Any;
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_registry::diagnostic::nearest;
use typecore_registry::{Diagnostic, Measured, Severity};

/// A product's reason a query has no answer: shown as its message, written as one object
/// tagged `kind`.
pub trait ProductQueryError:
    fmt::Debug + fmt::Display + erased_serde::Serialize + Send + Sync + 'static
{
    fn as_any(&self) -> &dyn Any;
    fn clone_box(&self) -> Box<dyn ProductQueryError>;
    /// Whether `other` is the same reason.
    fn same(&self, other: &dyn ProductQueryError) -> bool;
}

erased_serde::serialize_trait_object!(ProductQueryError);

impl Clone for Box<dyn ProductQueryError> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

impl PartialEq for Box<dyn ProductQueryError> {
    fn eq(&self, other: &Self) -> bool {
        self.same(other.as_ref())
    }
}

/// What checking a document found.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CheckReport {
    /// Every diagnostic of the transform, the evaluation, the build and the layout, in the
    /// order they were found, then the review's, then the glossary's (`glossary-invalid`,
    /// `term-*`), then the plan file's (`plan-*`).
    // Shared, so a check that keeps what it found hands on the diagnostics an edit did not
    // change by pointer.
    pub diagnostics: Vec<Arc<Diagnostic>>,
    pub errors: usize,
    pub warnings: usize,
    pub infos: usize,
    /// What the text was measured with: `Estimate` where no app font set was given or
    /// none of its faces could be used.
    pub measured: Measured,
    /// Why the document could not be checked to the end, where what stopped it carries no
    /// code: an engine failure, an exception the document threw, a layout that failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
    /// Whether a term of the document glossary in Han or kana waits for the word dictionary
    /// (`typecore_text::terms::install_dictionary`): its findings are not in `diagnostics` yet, so
    /// every build gives the same findings or says it has not given them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub glossary_pending: bool,
}

impl CheckReport {
    /// The report of `diagnostics`, counted by severity.
    pub fn new<D: Into<Arc<Diagnostic>>>(
        diagnostics: impl IntoIterator<Item = D>,
        measured: Measured,
        failure: Option<String>,
    ) -> Self {
        let diagnostics: Vec<Arc<Diagnostic>> = diagnostics.into_iter().map(Into::into).collect();
        let count = |s: Severity| diagnostics.iter().filter(|d| d.severity == s).count();
        CheckReport {
            errors: count(Severity::Error),
            warnings: count(Severity::Warning),
            infos: count(Severity::Info),
            diagnostics,
            measured,
            failure,
            glossary_pending: false,
        }
    }

    /// The report with `more` added after its own diagnostics, counted.
    pub fn with<D: Into<Arc<Diagnostic>>>(self, more: impl IntoIterator<Item = D>) -> Self {
        let mut more = more.into_iter().peekable();
        if more.peek().is_none() {
            return self;
        }
        let glossary_pending = self.glossary_pending;
        let mut diagnostics = self.diagnostics;
        diagnostics.extend(more.map(Into::into));
        let mut out = CheckReport::new(diagnostics, self.measured, self.failure);
        out.glossary_pending = glossary_pending;
        out
    }

    /// Whether the document builds: no error diagnostic and no failure.
    pub fn passes(&self) -> bool {
        self.errors == 0 && self.failure.is_none()
    }
}

/// Why a query has no answer.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum QueryError {
    /// The document did not build, so a query that reads the build has nothing to read:
    /// the check says why.
    NotBuilt { check: Box<CheckReport> },
    /// No component has the name; `nearest` are the names a reader would take it for.
    UnknownComponent { name: String, nearest: Vec<String> },
    /// An edit cannot be applied to the files as they are.
    Edit { message: String },
    /// A structured unit is not a node tree of its schema, or a pattern gives no schema: its
    /// module does not evaluate to a unit with nothing found.
    Structured { message: String },
    /// The card has no page of that number; its pages run from 1 to `pages`.
    NoPage { page: usize, pages: usize },
    /// No element of the evaluated tree is at the element path.
    NoElement { element: String },
    /// A line a watching query read is not a query it answers.
    QueryInvalid { message: String },
    /// The document folder a watching query answers for cannot be read.
    DocumentUnreadable { message: String },
    /// No catalog file is at the path; `nearest` are the paths a reader would take it for.
    UnknownFile { path: String, nearest: Vec<String> },
    /// A new document's language is no BCP 47 language tag.
    LanguageTag { tag: String },
    /// A data file, sheet or range a data query names cannot be read; `nearest` are the
    /// names a reader would take it for.
    Data {
        message: String,
        nearest: Vec<String>,
    },
    /// A swap to another component that the call's contract declares no role mapping to
    /// (`docs/design/component-model.md`, 「바꾸기」); `targets` are the components it does
    /// declare one to.
    MappingMissing {
        component: String,
        target: String,
        targets: Vec<String>,
    },
    /// Why a query of the product has no answer, written by the product with its own
    /// `kind`.
    #[serde(untagged)]
    #[schemars(skip)]
    Product(Box<dyn ProductQueryError>),
}

impl QueryError {
    /// No component is `name`, with the three of `names` a reader would take it for.
    pub fn unknown_component<'n>(names: impl Iterator<Item = &'n str>, name: &str) -> Self {
        QueryError::UnknownComponent {
            name: name.to_string(),
            nearest: nearest(name, names, 3),
        }
    }

    /// The product's reason.
    pub fn product(error: impl ProductQueryError) -> Self {
        QueryError::Product(Box::new(error))
    }

    /// The product's reason, when it is one of type `E`.
    pub fn product_error<E: ProductQueryError>(&self) -> Option<&E> {
        match self {
            QueryError::Product(e) => e.as_any().downcast_ref(),
            _ => None,
        }
    }

    pub fn edit(message: String) -> Self {
        QueryError::Edit { message }
    }
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QueryError::NotBuilt { check } => {
                write!(f, "the document does not build")?;
                for d in check.diagnostics.iter().filter(|d| d.is_error()) {
                    write!(f, "\n{d}")?;
                }
                if let Some(failure) = &check.failure {
                    write!(f, "\n{failure}")?;
                }
                Ok(())
            }
            QueryError::UnknownComponent { name, nearest } if nearest.is_empty() => {
                write!(f, "no component is named {name:?}")
            }
            QueryError::UnknownComponent { name, nearest } => write!(
                f,
                "no component is named {name:?}; did you mean {}?",
                nearest.join(", ")
            ),
            QueryError::NoPage { page, pages } => {
                write!(f, "the card has pages 1 to {pages}, not {page}")
            }
            QueryError::NoElement { element } => write!(f, "no element is at {element}"),
            QueryError::QueryInvalid { message } => write!(f, "not a query: {message}"),
            QueryError::DocumentUnreadable { message } => {
                write!(f, "the document cannot be read: {message}")
            }
            QueryError::UnknownFile { path, nearest } if nearest.is_empty() => {
                write!(f, "no catalog file is at {path:?}")
            }
            QueryError::UnknownFile { path, nearest } => write!(
                f,
                "no catalog file is at {path:?}; did you mean {}?",
                nearest.join(", ")
            ),
            QueryError::LanguageTag { tag } => {
                write!(f, "{tag:?} is no language tag (ko-KR, en-US)")
            }
            QueryError::Edit { message } | QueryError::Structured { message } => {
                write!(f, "{message}")
            }
            QueryError::Data { message, nearest } if nearest.is_empty() => write!(f, "{message}"),
            QueryError::Data { message, nearest } => {
                write!(f, "{message}; did you mean {}?", nearest.join(", "))
            }
            QueryError::MappingMissing {
                component,
                target,
                targets,
            } if targets.is_empty() => write!(
                f,
                "{component} declares no role mapping, so it cannot become {target}"
            ),
            QueryError::MappingMissing {
                component,
                target,
                targets,
            } => write!(
                f,
                "{component} declares no role mapping to {target}; it maps to {}",
                targets.join(", ")
            ),
            QueryError::Product(e) => fmt::Display::fmt(e, f),
        }
    }
}

impl Error for QueryError {}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json, to_value};
    use typecore_registry::{Code, Diagnostic, Measured, Severity};

    use super::CheckReport;

    /// A report writes its shared diagnostics as the diagnostics themselves: the JSON a reader
    /// gets is the one a list of owned diagnostics writes.
    #[test]
    fn a_report_writes_its_shared_diagnostics_as_plain_diagnostics() {
        let diagnostics = vec![
            Diagnostic::new(Code::ValueInvalid, "bad value"),
            Diagnostic {
                severity: Severity::Info,
                ..Diagnostic::new(Code::SlideTitleDuplicate, "the same title")
            },
        ];
        let report = CheckReport::new(diagnostics.clone(), Measured::Estimate, None);
        let written = to_value(&report).expect("a report writes");
        let owned: Vec<Value> = diagnostics
            .iter()
            .map(|d| to_value(d).expect("a diagnostic writes"))
            .collect();
        assert_eq!(written["diagnostics"], Value::Array(owned));
        assert_eq!(written["errors"], json!(report.errors));
        assert_eq!(written["infos"], json!(1));
    }
}
