//! Where the elements of a document are written, by the numbers the JSX runtime names positions
//! by.

use rquickjs::Array;
use typecore_registry::Source;

use crate::ScriptError;
use crate::engine::Asked;
use crate::reader::failed;

/// The positions the modules of a document stated so far, each at the place of its number.
#[derive(Default)]
pub(crate) struct Positions {
    files: Vec<String>,
    ranges: Vec<Range>,
}

struct Range {
    file: usize,
    start: (u32, u32),
    end: (u32, u32),
}

/// The numbers a range is stated in: its file, and the line and column of its start and end.
const RANGE: usize = 5;

impl Positions {
    /// Takes in the files and positions stated since the runtime was asked last.
    pub(crate) fn take(&mut self, asked: &Asked<'_>) -> Result<(), ScriptError> {
        let stated: Array = asked.call("positions", ())?;
        let files: Vec<String> = stated.get(0).map_err(failed)?;
        let numbers: Vec<u32> = stated.get(1).map_err(failed)?;
        self.files.extend(files);
        let (ranges, _) = numbers.as_chunks::<RANGE>();
        self.ranges.extend(
            ranges
                .iter()
                .map(|&[file, line, column, end_line, end_column]| Range {
                    file: file as usize,
                    start: (line, column),
                    end: (end_line, end_column),
                }),
        );
        Ok(())
    }

    pub(crate) fn at(&self, position: u32) -> Result<Source, ScriptError> {
        self.ranges
            .get(position as usize)
            .and_then(|range| {
                Some(Source {
                    file: self.files.get(range.file)?.clone(),
                    line: range.start.0,
                    column: range.start.1,
                    end_line: range.end.0,
                    end_column: range.end.1,
                })
            })
            .ok_or_else(|| ScriptError::Engine(format!("no position {position} was stated")))
    }

    pub(crate) fn source(&self, position: Option<u32>) -> Result<Option<Source>, ScriptError> {
        position.map(|p| self.at(p)).transpose()
    }
}
