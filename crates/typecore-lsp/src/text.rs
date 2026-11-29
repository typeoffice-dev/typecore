//! Positions in a text as the protocol counts them (lines from 0, columns in UTF-16 code
//! units), the edits a text took since a build, and file URIs.

// Byte ranges of a source, beside the protocol's line and character `Range`.
use std::ops::Range as ByteRange;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use lsp_types::{Position, Range, Uri};
use typecore_author::offset;
use typecore_registry::Source;

/// The byte offset where each line of a text starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    pub fn new(text: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        LineIndex { starts }
    }

    /// The byte offset of a protocol position; a column past the end of its line answers
    /// the line's end, a line past the end the text's end.
    pub fn offset(&self, text: &str, position: Position) -> usize {
        let Some(&start) = self.starts.get(position.line as usize) else {
            return text.len();
        };
        let end = self
            .starts
            .get(position.line as usize + 1)
            .map_or(text.len(), |e| e - 1);
        let mut units = position.character as usize;
        for (i, c) in text[start..end].char_indices() {
            if units == 0 {
                return start + i;
            }
            units = units.saturating_sub(c.len_utf16());
        }
        end
    }

    /// The protocol position of a byte offset.
    pub fn position(&self, text: &str, offset: usize) -> Position {
        let mut at = offset.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        let line = self.starts.partition_point(|&s| s <= at) - 1;
        let column: usize = text[self.starts[line]..at].encode_utf16().count();
        Position::new(to_u32(line), to_u32(column))
    }

    pub fn range(&self, text: &str, bytes: ByteRange<usize>) -> Range {
        Range::new(
            self.position(text, bytes.start),
            self.position(text, bytes.end),
        )
    }
}

fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The byte offset in `text` of a source position (lines and UTF-16 columns from 1).
pub fn source_offset(text: &str, line: u32, column: u32) -> Option<usize> {
    offset(text, line, column)
}

/// The byte range of a source in `text`.
pub fn source_range(text: &str, source: &Source) -> Option<ByteRange<usize>> {
    let start = source_offset(text, source.line, source.column)?;
    let end = source_offset(text, source.end_line, source.end_column).unwrap_or(start);
    Some(start..end.max(start))
}

/// One edit of a text: the bytes `start..end` of the text before it became `len` bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub len: usize,
}

impl Edit {
    /// Where `offset` of the text before the edit is in the text after it; none for an
    /// offset inside the bytes the edit replaced.
    pub fn shift(&self, offset: usize) -> Option<usize> {
        if offset <= self.start {
            Some(offset)
        } else if offset >= self.end {
            Some(offset - (self.end - self.start) + self.len)
        } else {
            None
        }
    }
}

/// Where `offset` of a text is after `edits`, applied in order.
pub fn shift(edits: &[Edit], offset: usize) -> Option<usize> {
    edits.iter().try_fold(offset, |at, e| e.shift(at))
}

/// Where `offset` of the text after `edits` was before them; none for an offset inside
/// the bytes an edit wrote.
pub fn unshift(edits: &[Edit], offset: usize) -> Option<usize> {
    edits.iter().rev().try_fold(offset, |at, e| {
        if at <= e.start {
            Some(at)
        } else if at >= e.start + e.len {
            Some(at - e.len + (e.end - e.start))
        } else {
            None
        }
    })
}

/// The path of a `file:` URI.
pub fn uri_path(uri: &Uri) -> Option<PathBuf> {
    let rest = uri.as_str().strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Some(PathBuf::from(String::from_utf8(out).ok()?))
}

/// The `file:` URI of a path.
pub fn path_uri(path: &Path) -> Option<Uri> {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(b));
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    Uri::from_str(&out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_utf16_units_across_hangul_emoji_and_tabs() {
        let text = "a\t한😀b\nxy\n";
        let lines = LineIndex::new(text);
        let b = text.find('b').unwrap();
        assert_eq!(lines.position(text, b), Position::new(0, 5));
        assert_eq!(lines.offset(text, Position::new(0, 5)), b);
        let y = text.find('y').unwrap();
        assert_eq!(lines.position(text, y), Position::new(1, 1));
        assert_eq!(lines.offset(text, Position::new(1, 9)), text.len() - 1);
        assert_eq!(lines.offset(text, Position::new(5, 0)), text.len());
    }

    #[test]
    fn an_offset_shifts_past_an_edit_and_inside_one_is_lost() {
        let edits = [Edit {
            start: 4,
            end: 6,
            len: 5,
        }];
        assert_eq!(shift(&edits, 2), Some(2));
        assert_eq!(shift(&edits, 8), Some(11));
        assert_eq!(shift(&edits, 5), None);
        assert_eq!(unshift(&edits, 11), Some(8));
        assert_eq!(unshift(&edits, 6), None);
    }

    #[test]
    fn a_path_round_trips_through_its_uri() {
        let path = Path::new("/tmp/문서 a/main.tsx");
        let uri = path_uri(path).unwrap();
        assert!(uri.as_str().starts_with("file:///tmp/"));
        assert_eq!(uri_path(&uri).as_deref(), Some(path));
    }
}
