//! Authoring every document shares: the source transform, the structure index, the ranges a
//! node's position names, the keys that name a literal, and the edits stated by what they do.
//! A product says which packages a document imports components from (the registry's
//! `ProductComponents`) and what its component library registers ([`ProductLibrary`]);
//! [`Product`] holds both.
//!
//! [`transform`] turns one TSX or TS source into an ES module the script host runs: types
//! are stripped and JSX becomes calls to the development JSX runtime of the product's
//! components package, which receive each element's source file and range, so every node of
//! the evaluated tree knows where it was written.
//!
//! [`element_at`] answers the JSX element written at such a position, with the byte ranges
//! of its tag, attributes, children and the literals written in them. A source patch built
//! from those ranges changes only what an edit touches, so the formatting and comments
//! people and agents wrote are kept. A value that reaches an element through a function
//! component's props or a `map` is not a literal of that element and has no range here;
//! [`literal_of`] follows such a value of an evaluated node back to the literal it was
//! written as, through function component props, `map` items and `const` bindings.
//!
//! [`index`] reads one module into its structure index: every JSX element with its ranges,
//! the element whose children hold it, and the component its tag names through the
//! module's imports, which the language server answers child positions from.
//!
//! [`SourceMarks`] are what the ranges of a module's text are (keyword, tag and attribute
//! name, string, number, comment), for the colours a source view shows them in ([`KeptMarks`]
//! for a text as it is typed), and [`Edit`] carries what was read from an earlier text over the
//! edits made since.
//!
//! [`provenance_key`] names a literal of a module by its declaration, element path and value
//! path instead of its byte position, and [`resolve_key`] finds it in the source as it is now;
//! [`text_units`] are a module's paragraphs as a translation reads them.
//!
//! [`edit`] answers the source patches of edits stated by what they do: an element put at
//! a place or moved there, array elements added, removed and reordered, a binding renamed
//! with its uses, a component made of selected JSX and document variables; [`extract_prop`],
//! [`extract_props`] and [`inline_reference`] follow a value to its literal first.
//! [`prop_types`] reads a document component's props from its TypeScript annotations.

mod data;
pub mod edit;
mod edits;
mod find;
mod index;
mod keys;
mod library;
mod linking;
mod lint;
mod provenance;
mod sources;
mod state;
mod tags;
mod transform;
mod types;
mod work;

use oxc::diagnostics::{OxcDiagnostic, Severity};
use typecore_registry::{Code, Diagnostic, Source};

pub use data::{
    Arg, DataCall, DataHandle, DataMethod, DataSites, Receiver, RowCall, RowMethod, data_sites,
};
pub use edits::{Edit, shift, unshift, unshift_to};
pub use find::{
    AttributeRange, ChildPart, ElementRanges, Literal, LiteralRange, Value, element_at, offset,
};
pub use index::{
    FunctionComponent, ImportBinding, IndexedElement, IndexedModule, KeptMarks, Mark, MarkKind,
    SourceMarks, StructureIndex, Tag, TopDeclaration, import_path, import_paths_of, index,
    resolve_import, resolve_import_path,
};
pub use keys::{
    KeyError, ProvenanceKey, TEXT, TextUnit, Translated, TranslationError, TranslationPart,
    ValuePath, ValueStep, clean_jsx_text, element_steps, ensure_keys, parse_translation,
    provenance_key, resolve_element, resolve_key, resolve_value, text_units, translate_unit,
};
pub use library::{Product, ProductLibrary};
pub use linking::{child_value_imports, element_type_imports};
pub use lint::{import_in_scope, lint, one_import_renamed};
pub use provenance::{
    ArraySite, CallFacts, CallResolution, DataOrigin, Extraction, Form, Hop, LiteralSite,
    array_in_prop, array_of, called_function, data_of, extract_prop, extract_props,
    inline_reference, literal_of,
};
pub use sources::is_component_source;
pub use state::{StateWrite, module_state};
pub use tags::jsx_tags;
pub use transform::transform;
pub use types::{
    PropType, REGISTRY_TYPE_DESCRIPTION, TypeKind, prop_types, registry_type_described,
};
pub use work::{ParseWork, parse_work};

/// The prop every JSX element is given with the end of its source range, `[line,
/// column]`: the development runtime takes it off the props and into the element's source.
pub const END_PROP: &str = "__tcEnd";

/// `(line, column)` of a byte offset, both from 1, the column in UTF-16 code units: the
/// one position function for the source transform's messages and the positions the JSX
/// runtime receives, matching the start positions the transformer writes.
pub fn position(source: &str, offset: usize) -> (u32, u32) {
    let mut at = offset.min(source.len());
    while !source.is_char_boundary(at) {
        at -= 1;
    }
    let before = &source[..at];
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |l| l.encode_utf16().count())
        + 1;
    (to_u32(line), to_u32(column))
}

fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The error-severity diagnostics as `syntax` diagnostics, each with its range.
fn syntax(path: &str, source: &str, diagnostics: &[OxcDiagnostic]) -> Vec<Diagnostic> {
    diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            let range = d.labels.as_ref().first().map(|l| {
                let start = l.offset() as usize;
                let (line, column) = position(source, start);
                let (end_line, end_column) = position(source, start + l.len() as usize);
                Source {
                    file: path.to_string(),
                    line,
                    column,
                    end_line,
                    end_column,
                }
            });
            let site = range.unwrap_or(Source {
                file: path.to_string(),
                line: 1,
                column: 1,
                end_line: 1,
                end_column: 1,
            });
            Diagnostic::new(Code::Syntax, d.message.to_string()).at(Some(site))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_count_utf16_code_units() {
        // "𝒳" is one character, four bytes and two UTF-16 code units.
        let source = "const a = \"𝒳\"; <P/>";
        let offset = source.find("<P").unwrap();
        assert_eq!(position(source, offset), (1, 17));
        assert_eq!(position("ab\ncd", 4), (2, 2));
    }
}
