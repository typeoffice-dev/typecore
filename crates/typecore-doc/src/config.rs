//! The members of a document's configuration every product reads: the path rules of the lint
//! profiles ([`ProfilePaths`]), the findings the author keeps ([`ReviewSettings`]) and the
//! document variables module, and the reading of the file itself ([`read_config`]). The
//! product's configuration holds these members beside its own and reads the file as one.

use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::{self, DeserializeOwned, Deserializer};
use typecore_author::edit::variable_problems;
use typecore_author::position;
use typecore_model::assets::{AssetError, DocumentFiles};
use typecore_registry::{Code, Diagnostic, ProfileRules, Profiles, Source};

use crate::is_module;

/// The configuration at `path` among `files`, read as `T`: the default when the document has
/// none, and a `value-invalid` diagnostic at the file when it does not read.
pub fn read_config<T: DeserializeOwned + Default>(
    files: &dyn DocumentFiles,
    path: &str,
) -> Result<T, Box<Diagnostic>> {
    let bytes = match files.read(path) {
        Ok(bytes) => bytes,
        Err(AssetError::Unknown(_)) => return Ok(T::default()),
        Err(e) => {
            return Err(Box::new(
                Diagnostic::new(Code::ValueInvalid, e.to_string()).at(Some(Source {
                    file: path.to_string(),
                    line: 1,
                    column: 1,
                    end_line: 1,
                    end_column: 1,
                })),
            ));
        }
    };
    serde_json::from_slice(&bytes).map_err(|e| {
        let line = u32::try_from(e.line()).unwrap_or(1).max(1);
        let column = u32::try_from(e.column()).unwrap_or(1).max(1);
        Box::new(
            Diagnostic::new(Code::ValueInvalid, format!("{path}: {e}")).at(Some(Source {
                file: path.to_string(),
                line,
                column,
                end_line: line,
                end_column: column,
            })),
        )
    })
}

/// The variables module's path, refused when it holds a wildcard or leaves the document folder.
pub fn variables_module<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let path = String::deserialize(deserializer)?;
    if path.contains(['*', '?', '[', '{']) {
        return Err(de::Error::custom(format!(
            "`{path}` is a pattern: the variables module is one module"
        )));
    }
    if path.starts_with('/') || path.split('/').any(|s| s == "..") {
        return Err(de::Error::custom(format!(
            "`{path}` leaves the document folder: the variables module is a path in the folder"
        )));
    }
    Ok(Some(path))
}

/// Settings of the review diagnostics.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewSettings {
    /// The findings the author keeps, each with the reason it stays.
    #[serde(default)]
    pub kept: Vec<Kept>,
}

/// A review finding the author keeps: every diagnostic of `code` written in the module
/// `file`, or built inside a call written there, is reported as information with `reason`
/// beside its message. An entry names one module, never a pattern: a finding kept in bulk
/// is a finding silenced.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    #[serde(deserialize_with = "code_of")]
    pub code: Code,
    /// One module's path in the document folder, with no wildcard.
    #[serde(deserialize_with = "module_path")]
    pub file: String,
    pub reason: String,
}

impl Kept {
    /// Whether `d` is a finding this entry keeps.
    pub fn keeps(&self, d: &Diagnostic) -> bool {
        d.code == self.code
            && d.source
                .iter()
                .chain(&d.call_stack)
                .any(|s| s.file == self.file)
    }
}

/// A module's path, refused when it holds a wildcard.
fn module_path<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let path = String::deserialize(deserializer)?;
    if path.contains(['*', '?', '[', '{']) {
        return Err(de::Error::custom(format!(
            "`{path}` is a pattern: a kept finding names one module"
        )));
    }
    Ok(path)
}

/// A code by the text it travels as.
fn code_of<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Code, D::Error> {
    let text = String::deserialize(deserializer)?;
    Code::ALL
        .iter()
        .copied()
        .find(|c| c.as_str() == text)
        .ok_or_else(|| de::Error::custom(format!("unknown code `{text}`")))
}

/// The path rules of the lint profiles: globs in the document folder (`*` within a segment,
/// `**` any segments). A rule outranks a module's import marker.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProfilePaths {
    #[serde(default)]
    pub imported: Vec<String>,
    #[serde(default)]
    pub authored: Vec<String>,
}

impl ProfilePaths {
    pub fn rules(&self) -> ProfileRules {
        ProfileRules {
            imported: self.imported.clone(),
            authored: self.authored.clone(),
        }
    }
}

/// The lint profile of each module among `files`, by the configuration's path rules and the
/// modules' import markers.
pub fn profiles(files: &dyn DocumentFiles, paths: &ProfilePaths) -> Profiles {
    let read: Vec<_> = files
        .paths()
        .filter(|p| is_module(p))
        .filter_map(|path| Some((path, files.read(path).ok()?)))
        .collect();
    let modules = read
        .iter()
        .filter_map(|(path, bytes)| Some((*path, std::str::from_utf8(bytes).ok()?)));
    Profiles::new(modules, &paths.rules())
}

/// The findings of the document's variables module (`docs/design/agent-authoring.md`,
/// 「문서 변수」): `value-invalid` at the config's `variables` key when the module it names is
/// not among the document's files, and at every statement of the module that is not an
/// `export const` of a string or number literal.
pub fn variables_findings(
    files: &dyn DocumentFiles,
    path: &str,
    variables: Option<&str>,
) -> Vec<Diagnostic> {
    let Some(module) = variables else {
        return Vec::new();
    };
    match files.read(module) {
        Ok(bytes) => match std::str::from_utf8(&bytes) {
            Ok(text) => variable_problems(module, text),
            Err(_) => vec![
                Diagnostic::new(Code::ValueInvalid, format!("{module}: not UTF-8")).at(Some(
                    Source {
                        file: module.to_string(),
                        line: 1,
                        column: 1,
                        end_line: 1,
                        end_column: 1,
                    },
                )),
            ],
        },
        Err(_) => {
            let text = files
                .read(path)
                .ok()
                .and_then(|b| String::from_utf8(b.to_vec()).ok())
                .unwrap_or_default();
            let at = text.find("\"variables\"").unwrap_or(0);
            let (line, column) = position(&text, at);
            let (end_line, end_column) =
                position(&text, at + "\"variables\"".len().min(text.len() - at));
            vec![
                Diagnostic::new(
                    Code::ValueInvalid,
                    format!("variables names `{module}`, which is not among the document's files"),
                )
                .at(Some(Source {
                    file: path.to_string(),
                    line,
                    column,
                    end_line,
                    end_column,
                })),
            ]
        }
    }
}
