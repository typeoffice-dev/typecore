//! The parts of a batch settings file that name no output format: the data rows, where a
//! variable's value comes from, and what happens to a file already written. The product's
//! batch settings hold them beside the formats it writes.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The data file, the range of its rows and the column that names a row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BatchRows {
    /// The data file, a path from the document folder.
    pub file: String,
    /// A cell range (`고객!A1:F121`), a table name, or the whole sheet when none is given. The
    /// first row of the range holds the column names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<String>,
    /// The column whose value names a row in reports, `only` and `--only`.
    pub key: String,
}

/// Where a variable's value comes from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum BatchVariable {
    /// A column, read as the variable's kind.
    Column(String),
    /// A column with the display format of a date variable, or the number format a number
    /// cell is written in for a text variable.
    Formatted {
        column: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
    },
}

impl BatchVariable {
    /// The column the value is read from.
    pub fn column(&self) -> &str {
        match self {
            BatchVariable::Column(column) | BatchVariable::Formatted { column, .. } => column,
        }
    }

    /// The format, when one is given.
    pub fn format(&self) -> Option<&str> {
        match self {
            BatchVariable::Column(_) => None,
            BatchVariable::Formatted { format, .. } => format.as_deref(),
        }
    }
}

/// What happens to a file of the same name in the output folder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum BatchExisting {
    /// The file is written over.
    #[default]
    Overwrite,
    /// The file is left as it is and the report lists it as skipped.
    Skip,
}
