//! Byte offsets of a text carried over the edits made to it: what was read from an earlier
//! text (a structure index, source marks) keeps answering where it now stands, and what an
//! edit cut into is lost.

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
    #[must_use]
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
#[must_use]
pub fn shift(edits: &[Edit], offset: usize) -> Option<usize> {
    edits.iter().try_fold(offset, |at, e| e.shift(at))
}

/// Where `offset` of the text after `edits` was before them; none for an offset inside
/// the bytes an edit wrote.
#[must_use]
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

/// Where `offset` of the text after `edits` was before them, an offset inside the bytes an
/// edit wrote answered by the end of the bytes that edit replaced (`after`) or by their start.
#[must_use]
pub fn unshift_to(edits: &[Edit], offset: usize, after: bool) -> usize {
    edits.iter().rev().fold(offset, |at, e| {
        if at <= e.start {
            at
        } else if at >= e.start + e.len {
            at - e.len + (e.end - e.start)
        } else if after {
            e.end
        } else {
            e.start
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offset_shifts_past_an_edit_and_inside_one_is_lost() {
        let edits = [Edit {
            start: 3,
            end: 6,
            len: 6,
        }];
        assert_eq!(shift(&edits, 2), Some(2));
        assert_eq!(shift(&edits, 8), Some(11));
        assert_eq!(shift(&edits, 5), None);
        assert_eq!(unshift(&edits, 11), Some(8));
        assert_eq!(unshift(&edits, 6), None);
    }

    #[test]
    fn an_offset_inside_written_bytes_goes_back_to_an_end_of_what_they_replaced() {
        let edits = [Edit {
            start: 3,
            end: 6,
            len: 6,
        }];
        assert_eq!(unshift_to(&edits, 6, false), 3);
        assert_eq!(unshift_to(&edits, 6, true), 6);
        assert_eq!(unshift_to(&edits, 2, true), 2);
        assert_eq!(unshift_to(&edits, 11, false), 8);
    }
}
