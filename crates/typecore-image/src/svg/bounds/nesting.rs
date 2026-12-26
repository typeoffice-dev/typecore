//! How deep the elements of a document stand in one another, asked before it is parsed.
//!
//! The XML parser goes one call deeper for each element it opens, so a document of a hundred
//! thousand of them, each in the one before, ends the program that parses it. The bytes are gone
//! through as the parser goes through them (`roxmltree` 0.21): a comment, a section of characters,
//! an instruction, a declaration and a quoted value are passed whole, each to where the parser takes
//! it to end, so that none of them hides an element or closes one. Past what the parser refuses
//! nothing is asked. An entity opens no element: one that holds any is refused before.

/// Whether more than `most` elements of `text` are open at once.
pub(super) fn deeper_than(text: &str, most: usize) -> bool {
    let mut rest = text.as_bytes();
    let mut open = 0usize;
    while let Some(at) = rest.iter().position(|b| *b == b'<') {
        let markup = &rest[at..];
        let end = if markup.starts_with(b"<!--") {
            past(markup, 4, b"-->")
        } else if markup.starts_with(b"<![CDATA[") {
            past(markup, 9, b"]]>")
        } else if markup.starts_with(b"<?") {
            past(markup, 2, b"?>")
        } else if markup.starts_with(b"<!DOCTYPE") {
            // The declarations in its brackets are passed one by one.
            unquoted(markup, |b| matches!(b, b'[' | b'>'))
        } else if markup.starts_with(b"<!") {
            past(markup, 2, b">")
        } else if markup.starts_with(b"</") {
            open = open.saturating_sub(1);
            past(markup, 2, b">")
        } else {
            let end = unquoted(markup, |b| b == b'>');
            if end.is_some_and(|end| markup[end - 2] != b'/') {
                open += 1;
                if open > most {
                    return true;
                }
            }
            end
        };
        let Some(end) = end else {
            return false;
        };
        rest = &markup[end..];
    }
    false
}

/// Where the first `close` of `bytes` at or after `from` ends.
fn past(bytes: &[u8], from: usize, close: &[u8]) -> Option<usize> {
    let at = bytes[from..]
        .windows(close.len())
        .position(|w| w == close)?;
    Some(from + at + close.len())
}

/// Where the first byte of `bytes` that `stops` and stands in no quoted value ends.
fn unquoted(bytes: &[u8], stops: impl Fn(u8) -> bool) -> Option<usize> {
    let mut quote = None;
    let at = bytes.iter().position(|&b| {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if matches!(b, b'"' | b'\'') => quote = Some(b),
            None => return stops(b),
        }
        false
    })?;
    Some(at + 1)
}

#[cfg(test)]
mod tests {
    use super::deeper_than;

    /// Whether `inside` stands no deeper than `levels` elements, and does stand that deep.
    fn stands(before: &str, inside: &str, levels: usize) -> bool {
        let text = format!("{before}<svg>{inside}</svg>");
        !deeper_than(&text, levels) && deeper_than(&text, levels - 1)
    }

    #[test]
    fn elements_beside_one_another_stand_no_deeper() {
        assert!(stands("", "", 1));
        assert!(stands("", "<g><g/></g><g><g></g></g>", 3));
        assert!(stands("", &"<g></g>".repeat(1_000), 2));
        assert!(stands("", &"<g a=\"/>\" b='>'/>".repeat(1_000), 1));
        let deep = "<g>".repeat(100_000) + &"</g>".repeat(100_000);
        assert!(deeper_than(&deep, 99_999) && !deeper_than(&deep, 100_000));
    }

    /// Each of these closes elements, or starts what would hide some, where the parser takes it for
    /// text.
    #[test]
    fn what_the_parser_passes_whole_neither_closes_nor_hides_an_element() {
        for passed in [
            "<!-- </g></g><g> -->",
            "<![CDATA[</g></g><g><!--]]>",
            "<?x </g></g><g><!-- ?>",
        ] {
            assert!(
                stands("", &format!("<g>{passed}<g></g></g>"), 3),
                "{passed}"
            );
        }
        for before in [
            r#"<?xml version="1.0"?><!-- <g> -->"#,
            r#"<!DOCTYPE svg SYSTEM "<!--">"#,
            r#"<!DOCTYPE svg [ <!ATTLIST g a CDATA "<!--"> <!ENTITY e "a>b"> <!-- ]> --> ]>"#,
        ] {
            assert!(stands(before, "<g><g></g></g><!-- -->", 3), "{before}");
        }
    }
}
