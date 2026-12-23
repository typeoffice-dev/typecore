//! Positions in a source: line and column of a byte offset.

/// `(line, column)` of a byte offset, both from 1, the column in UTF-16 code units: the
/// one position function for the source transform's messages and the positions the JSX
/// runtime receives. Many offsets of one source are asked of its [`Lines`].
pub fn position(source: &str, offset: usize) -> (u32, u32) {
    let at = boundary(source, offset);
    let line = source[..at].matches('\n').count() + 1;
    let start = source[..at].rfind('\n').map_or(0, |i| i + 1);
    (to_u32(line), column(&source[start..at]))
}

/// The lines of a source, by the byte offset each starts at.
pub(crate) struct Lines<'s> {
    source: &'s str,
    starts: Vec<usize>,
}

impl<'s> Lines<'s> {
    pub(crate) fn new(source: &'s str) -> Self {
        let after = source.match_indices('\n').map(|(at, _)| at + 1);
        Lines {
            source,
            starts: std::iter::once(0).chain(after).collect(),
        }
    }

    /// [`position`] of `offset`, read from its line alone.
    pub(crate) fn position(&self, offset: usize) -> (u32, u32) {
        let at = boundary(self.source, offset);
        let line = self.starts.partition_point(|start| *start <= at);
        let start = self.starts[line - 1];
        (to_u32(line), column(&self.source[start..at]))
    }
}

/// The character boundary of `source` at or before `offset`.
fn boundary(source: &str, offset: usize) -> usize {
    let mut at = offset.min(source.len());
    while !source.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// The column after `before`, the text of the line up to it.
fn column(before: &str) -> u32 {
    to_u32(before.encode_utf16().count() + 1)
}

fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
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

    #[test]
    fn the_lines_of_a_source_answer_as_the_source_read_whole() {
        for source in ["", "\n", "ab\ncd", "가나\r\n𝒳 다\n\n끝"] {
            let lines = Lines::new(source);
            for offset in 0..=source.len() + 1 {
                assert_eq!(
                    lines.position(offset),
                    position(source, offset),
                    "{source:?} at {offset}"
                );
            }
        }
    }
}
