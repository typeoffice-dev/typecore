//! Source marks: what the ranges of a module's text are, for the colours a source view shows
//! them in. One parse of the module with its tokens kept answers them: keywords, strings and
//! numbers are tokens, comments are the parser's, and tag and attribute names are the names of
//! the JSX elements it read. A word a keyword and a name share (`type`, `from`, `as`) is a
//! keyword only where the parser read no name.
//!
//! A text with a syntax error has no marks of its own: the parser gives up on most of them and
//! stops reading at the others, so the marks of the text before it are read over the edits made
//! since ([`SourceMarks::moved`]), where a mark an edit replaced an end of is left out.
//! [`KeptMarks`] keeps the two together for a text as it is typed.
//!
//! Cost: one parse per call of [`SourceMarks::of`] (counted by
//! [`parse_work`](crate::parse_work)), twelve bytes a mark; a read costs the marks in the
//! range asked and, moved, the edits.

use std::ops::Range;

use oxc::allocator::Allocator;
use oxc::ast::ast::{
    BindingIdentifier, IdentifierName, IdentifierReference, JSXAttributeName, JSXElementName,
    JSXIdentifier, LabelIdentifier,
};
use oxc::ast_visit::{Visit, walk};
use oxc::diagnostics::{OxcDiagnostic, Severity};
use oxc::parser::config::TokensParserConfig;
use oxc::parser::{Kind, Parser};
use oxc::span::{GetSpan, SourceType, Span};

use crate::edits::{Edit, shift, unshift_to};
use crate::work::parsing;

/// What a marked range of a module's text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkKind {
    /// A reserved word, or a word the grammar reads as one where it stands.
    Keyword,
    /// The name of a JSX element, in its opening and its closing tag.
    Tag,
    /// The name of a JSX attribute.
    Attribute,
    /// A string, a template's text or a regular expression.
    String,
    /// A number, `true`, `false` or `null`.
    Number,
    /// A comment.
    Comment,
}

/// One marked range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    start: u32,
    end: u32,
    pub kind: MarkKind,
}

impl Mark {
    /// The bytes marked.
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
}

/// The marks of one module's text, in the text's order; no two overlap.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceMarks {
    marks: Vec<Mark>,
}

/// The names the parser read, and the marks its JSX names give.
#[derive(Default)]
struct Names {
    /// Where every identifier the parser read as a name starts.
    starts: Vec<u32>,
    marks: Vec<Mark>,
}

impl Names {
    fn mark(&mut self, span: Span, kind: MarkKind) {
        self.marks.push(Mark {
            start: span.start,
            end: span.end,
            kind,
        });
    }
}

impl<'a> Visit<'a> for Names {
    fn visit_identifier_name(&mut self, it: &IdentifierName<'a>) {
        self.starts.push(it.span.start);
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        self.starts.push(it.span.start);
    }

    fn visit_binding_identifier(&mut self, it: &BindingIdentifier<'a>) {
        self.starts.push(it.span.start);
    }

    fn visit_label_identifier(&mut self, it: &LabelIdentifier<'a>) {
        self.starts.push(it.span.start);
    }

    fn visit_jsx_identifier(&mut self, it: &JSXIdentifier<'a>) {
        self.starts.push(it.span.start);
    }

    fn visit_jsx_element_name(&mut self, it: &JSXElementName<'a>) {
        self.mark(it.span(), MarkKind::Tag);
        walk::walk_jsx_element_name(self, it);
    }

    fn visit_jsx_attribute_name(&mut self, it: &JSXAttributeName<'a>) {
        self.mark(it.span(), MarkKind::Attribute);
        walk::walk_jsx_attribute_name(self, it);
    }
}

/// What a token is marked as; none for punctuation, names and JSX text.
fn token_kind(kind: Kind) -> Option<MarkKind> {
    match kind {
        Kind::True | Kind::False | Kind::Null => Some(MarkKind::Number),
        Kind::Str
        | Kind::RegExp
        | Kind::NoSubstitutionTemplate
        | Kind::TemplateHead
        | Kind::TemplateMiddle
        | Kind::TemplateTail => Some(MarkKind::String),
        k if k.is_number() => Some(MarkKind::Number),
        k if k.is_any_keyword() => Some(MarkKind::Keyword),
        _ => None,
    }
}

impl SourceMarks {
    /// The marks of `source`, the module at document path `path`, whose extension gives its
    /// source type. None for a path that names no module source and for a text with a syntax
    /// error.
    #[must_use]
    pub fn of(path: &str, source: &str) -> Option<SourceMarks> {
        let source_type = SourceType::from_path(path).ok()?;
        // A mark holds its ends in 32 bits, as the parser's spans do.
        u32::try_from(source.len()).ok()?;
        parsing(source);
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, source_type)
            .with_config(TokensParserConfig)
            .parse();
        let failed = |d: &OxcDiagnostic| d.severity == Severity::Error;
        if parsed.fatal_error || parsed.diagnostics.iter().any(failed) {
            return None;
        }
        let mut names = Names::default();
        names.visit_program(&parsed.program);
        let Names {
            mut starts,
            mut marks,
        } = names;
        starts.sort_unstable();
        marks.extend(parsed.program.comments.iter().map(|c| Mark {
            start: c.span.start,
            end: c.span.end,
            kind: MarkKind::Comment,
        }));
        for token in &parsed.tokens {
            let Some(kind) = token_kind(token.kind()) else {
                continue;
            };
            // A keyword the parser read as a name is that name.
            if kind == MarkKind::Keyword && starts.binary_search(&token.start()).is_ok() {
                continue;
            }
            marks.push(Mark {
                start: token.start(),
                end: token.end(),
                kind,
            });
        }
        marks.sort_unstable_by_key(|m| (m.start, m.end));
        // A name's mark stands before a token's at the same place; what starts inside the
        // mark kept before it is left out.
        let mut kept: Vec<Mark> = Vec::with_capacity(marks.len());
        for mark in marks {
            if mark.start >= mark.end {
                continue;
            }
            match kept.last() {
                Some(last) if mark.start < last.end => {}
                _ => kept.push(mark),
            }
        }
        Some(SourceMarks { marks: kept })
    }

    /// The marks, in the text's order.
    #[must_use]
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// The marks that reach into `range` of the text they were read from.
    #[must_use]
    pub fn within(&self, range: Range<usize>) -> &[Mark] {
        let first = self
            .marks
            .partition_point(|m| m.end as usize <= range.start);
        let past = self
            .marks
            .partition_point(|m| (m.start as usize) < range.end);
        self.marks.get(first..past).unwrap_or_default()
    }

    /// The marks that reach into `range` of the text as it is after `edits`, each where it
    /// now stands: the marks of the text they were read from, carried over the edits. A mark
    /// typed into or shortened between its ends keeps its ends around what is there now; one
    /// an edit replaced an end of is left out.
    #[must_use]
    pub fn moved(&self, edits: &[Edit], range: Range<usize>) -> Vec<Mark> {
        let before = unshift_to(edits, range.start, false)..unshift_to(edits, range.end, true);
        self.within(before)
            .iter()
            .filter_map(|mark| {
                let start = shift(edits, mark.start as usize)?;
                let end = shift(edits, mark.end as usize)?;
                (start < end && start < range.end && end > range.start).then_some(Mark {
                    start: u32::try_from(start).ok()?,
                    end: u32::try_from(end).ok()?,
                    kind: mark.kind,
                })
            })
            .collect()
    }
}

/// The most edits marks are carried over: a text typed on for longer without parsing is shown
/// without marks until it parses.
const MOST_EDITS: usize = 256;

/// The marks of a text as it is typed: those of the text last read without a syntax error, and
/// the edits made since.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeptMarks {
    marks: SourceMarks,
    edits: Vec<Edit>,
    /// Whether the text changed since it was last read.
    stale: bool,
}

impl KeptMarks {
    /// The marks of `source`, the module at document path `path`; none for a text that does
    /// not parse.
    #[must_use]
    pub fn of(path: &str, source: &str) -> Self {
        KeptMarks {
            marks: SourceMarks::of(path, source).unwrap_or_default(),
            edits: Vec::new(),
            stale: false,
        }
    }

    /// Carries the marks over `edit`, made to the text: no parse. Letters typed one after
    /// another are one edit, and so are the letters deleted back from where the last edit
    /// ended, so a run of typing counts once against the edits the marks are carried over.
    pub fn edited(&mut self, edit: Edit) {
        self.stale = true;
        if let Some(last) = self.edits.last_mut() {
            let written = last.start + last.len;
            if edit.start == edit.end && edit.start == written {
                // A letter typed after the last one.
                last.len += edit.len;
                return;
            }
            if edit.len == 0 && edit.end == written && edit.start >= last.start {
                // Letters the last edit wrote, deleted back from its end.
                last.len -= edit.end - edit.start;
                return;
            }
            if edit.len == 0 && last.len == 0 && edit.end == last.start {
                // Letters deleted back from where the last deletion started.
                last.start = edit.start;
                return;
            }
        }
        if self.edits.len() == MOST_EDITS {
            self.marks = SourceMarks::default();
            self.edits.clear();
        }
        if !self.marks.marks.is_empty() {
            self.edits.push(edit);
        }
    }

    /// Whether the text was edited since it was last read.
    #[must_use]
    pub fn stale(&self) -> bool {
        self.stale
    }

    /// Reads `source`, the text as the edits left it: its own marks where it parses, the
    /// marks kept and their edits where it does not.
    pub fn read(&mut self, path: &str, source: &str) {
        self.take_read(SourceMarks::of(path, source));
    }

    /// Takes what [`SourceMarks::of`] answered for the text as the edits left it, read apart
    /// from the text's owner (a long module, on another thread): [`KeptMarks::read`] with the
    /// parse made elsewhere. The owner hands it over only while no edit was made since the
    /// text it was read from.
    pub fn take_read(&mut self, read: Option<SourceMarks>) {
        self.stale = false;
        if let Some(marks) = read {
            self.marks = marks;
            self.edits.clear();
        }
    }

    /// The marks that reach into `range` of the text as it is.
    #[must_use]
    pub fn within(&self, range: Range<usize>) -> Vec<Mark> {
        match self.edits.is_empty() {
            true => self.marks.within(range).to_vec(),
            false => self.marks.moved(&self.edits, range),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DECK: &str = "import { Slide, Box } from \"@typeslides/components\";\n// 분기 지표\nexport default function Kpi() {\n  const n = 3;\n  return (\n    <Slide layout=\"제목만\" type={n}>\n      <Box gap=\"0.74cm\">한글 {n} {/* 값 */}</Box>\n    </Slide>\n  );\n}\n";

    fn said(source: &str, marks: &[Mark]) -> Vec<(String, MarkKind)> {
        marks
            .iter()
            .map(|m| (source[m.range()].to_string(), m.kind))
            .collect()
    }

    fn has(source: &str, marks: &[Mark], text: &str, kind: MarkKind) -> bool {
        said(source, marks).contains(&(text.to_string(), kind))
    }

    #[test]
    fn keywords_names_strings_numbers_and_comments_are_marked() {
        let marks = SourceMarks::of("slides/kpi.tsx", DECK).expect("the module parses");
        let all = marks.marks();
        for (text, kind) in [
            ("import", MarkKind::Keyword),
            ("from", MarkKind::Keyword),
            ("export", MarkKind::Keyword),
            ("default", MarkKind::Keyword),
            ("function", MarkKind::Keyword),
            ("const", MarkKind::Keyword),
            ("return", MarkKind::Keyword),
            ("\"@typeslides/components\"", MarkKind::String),
            ("// 분기 지표", MarkKind::Comment),
            ("/* 값 */", MarkKind::Comment),
            ("3", MarkKind::Number),
            ("Slide", MarkKind::Tag),
            ("Box", MarkKind::Tag),
            ("layout", MarkKind::Attribute),
            ("gap", MarkKind::Attribute),
            ("\"제목만\"", MarkKind::String),
        ] {
            assert!(
                has(DECK, all, text, kind),
                "{text} as {kind:?}: {:?}",
                said(DECK, all)
            );
        }
        // Both tags of an element are marked.
        let tags = all.iter().filter(|m| m.kind == MarkKind::Tag).count();
        assert_eq!(tags, 4);
        // JSX text and plain names are not.
        assert!(
            !said(DECK, all)
                .iter()
                .any(|(t, _)| t.contains("한글") || t == "n" || t == "Kpi")
        );
    }

    #[test]
    fn a_word_read_as_a_name_is_no_keyword() {
        let marks = SourceMarks::of("slides/kpi.tsx", DECK).expect("the module parses");
        let all = marks.marks();
        assert!(has(DECK, all, "type", MarkKind::Attribute));
        assert!(!has(DECK, all, "type", MarkKind::Keyword));
        let source = "const from = 1;\nconst as = from;\n";
        let marks = SourceMarks::of("a.ts", source).expect("the module parses");
        assert!(!has(source, marks.marks(), "from", MarkKind::Keyword));
        assert!(!has(source, marks.marks(), "as", MarkKind::Keyword));
    }

    #[test]
    fn marks_are_in_order_and_none_overlap() {
        let marks = SourceMarks::of("slides/kpi.tsx", DECK).expect("the module parses");
        for pair in marks.marks().windows(2) {
            assert!(pair[0].end <= pair[1].start, "{pair:?}");
        }
    }

    #[test]
    fn a_range_answers_the_marks_that_reach_into_it() {
        let marks = SourceMarks::of("slides/kpi.tsx", DECK).expect("the module parses");
        let line = DECK.find("  const n = 3;").expect("the line");
        let end = line + "  const n = 3;".len();
        let found = said(DECK, marks.within(line..end));
        assert_eq!(
            found,
            vec![
                ("const".to_string(), MarkKind::Keyword),
                ("3".to_string(), MarkKind::Number)
            ]
        );
        assert!(marks.within(DECK.len()..DECK.len()).is_empty());
    }

    #[test]
    fn a_path_that_names_no_module_has_no_marks() {
        assert_eq!(SourceMarks::of("notes.txt", "const a = 1;"), None);
    }

    #[test]
    fn marks_move_over_edits_and_a_cut_mark_is_left_out() {
        let marks = SourceMarks::of("slides/kpi.tsx", DECK).expect("the module parses");
        // Three bytes typed inside the first string, then a line removed further on.
        let inside = DECK.find("@typeslides").expect("the string") + 1;
        let typed = Edit {
            start: inside,
            end: inside,
            len: 3,
        };
        let mut text = DECK.to_string();
        text.insert_str(inside, "abc");
        let line = text.find("  const n = 3;\n").expect("the line");
        let removed = Edit {
            start: line,
            end: line + "  const n = 3;\n".len(),
            len: 0,
        };
        text.replace_range(line..line + "  const n = 3;\n".len(), "");
        // The closing quote of a string written over, with what follows it.
        let end = text.find("cm\">").expect("the string's end") + 2;
        let cut = Edit {
            start: end,
            end: end + 2,
            len: 1,
        };
        text.replace_range(end..end + 2, "x");
        let edits = [typed, removed, cut];
        let moved = marks.moved(&edits, 0..text.len());
        let found = said(&text, &moved);
        // The string the letters went into holds them; the marks of the removed line are gone,
        // and so is the string whose end was written over.
        assert!(found.contains(&(
            "\"@abctypeslides/components\"".to_string(),
            MarkKind::String
        )));
        assert!(!found.contains(&("const".to_string(), MarkKind::Keyword)));
        assert!(!found.iter().any(|(t, _)| t.contains("0.74")));
        // Every other mark stands where its text now is.
        for (word, kind) in [
            ("import", MarkKind::Keyword),
            ("return", MarkKind::Keyword),
            ("Slide", MarkKind::Tag),
            ("\"제목만\"", MarkKind::String),
            ("/* 값 */", MarkKind::Comment),
        ] {
            assert!(
                found.contains(&(word.to_string(), kind)),
                "{word}: {found:?}"
            );
        }
        // A range of the text as it is answers only its own marks.
        let at = text.find("return").expect("the word");
        let some = said(&text, &marks.moved(&edits, at..at + 6));
        assert_eq!(some, vec![("return".to_string(), MarkKind::Keyword)]);
    }

    #[test]
    fn one_call_is_one_parse() {
        let before = crate::parse_work();
        let _ = SourceMarks::of("slides/kpi.tsx", DECK);
        let after = crate::parse_work();
        assert_eq!(after.parses - before.parses, 1);
        assert_eq!(after.bytes - before.bytes, DECK.len() as u64);
    }

    #[test]
    fn a_text_with_a_syntax_error_has_no_marks_of_its_own() {
        for broken in [
            DECK.replace("</Slide>", ""),
            DECK.replace("\"제목만\"", "\"제목만"),
            DECK.replace("{/* 값 */}", "{/* 값 }"),
            DECK.replace("return (", "return ({"),
        ] {
            assert_eq!(SourceMarks::of("slides/kpi.tsx", &broken), None, "{broken}");
        }
    }

    #[test]
    fn kept_marks_stay_through_a_text_that_does_not_parse() {
        let mut kept = KeptMarks::of("slides/kpi.tsx", DECK);
        assert!(!kept.stale());
        // A tag is opened inside the box: the text does not parse until it is closed.
        let at = DECK.find("한글").expect("the text");
        let mut text = DECK.to_string();
        for (n, typed) in ["<", "T", "e", "x", "t", ">"].into_iter().enumerate() {
            text.insert_str(at + n, typed);
            kept.edited(Edit {
                start: at + n,
                end: at + n,
                len: typed.len(),
            });
            assert!(kept.stale());
            kept.read("slides/kpi.tsx", &text);
            assert!(!kept.stale());
        }
        assert_eq!(SourceMarks::of("slides/kpi.tsx", &text), None);
        let found = said(&text, &kept.within(0..text.len()));
        for (word, kind) in [
            ("import", MarkKind::Keyword),
            ("Box", MarkKind::Tag),
            ("gap", MarkKind::Attribute),
            ("/* 값 */", MarkKind::Comment),
        ] {
            assert!(
                found.contains(&(word.to_string(), kind)),
                "{word}: {found:?}"
            );
        }
        // The letters typed one after another are carried as one edit.
        assert_eq!(kept.edits.len(), 1);
        // Closed, the text parses and has its own marks again.
        let close = text.find("</Box>").expect("the closing tag");
        text.insert_str(close, "</Text>");
        kept.edited(Edit {
            start: close,
            end: close,
            len: "</Text>".len(),
        });
        kept.read("slides/kpi.tsx", &text);
        assert!(kept.edits.is_empty());
        assert!(has(
            &text,
            &kept.within(0..text.len()),
            "Text",
            MarkKind::Tag
        ));
    }

    /// A module of `lines` lines: a slide of text boxes, each four lines.
    fn module_of(lines: usize) -> String {
        let mut text = String::from(
            "import { P, Slide, TextBox } from \"@typeslides/components\";\n\nexport default function Long() {\n  return (\n    <Slide layout=\"blank\" key=\"long\">\n",
        );
        let boxes = lines.saturating_sub(9) / 4;
        for n in 0..boxes {
            text.push_str(&format!(
                "      <TextBox key=\"box{n}\" frame={{{{ x: \"2cm\", y: \"{n}cm\", width: \"20cm\", height: \"1cm\" }}}}>\n        {{/* 항목 {n} */}}\n        <P>매출 {n}억 원</P>\n      </TextBox>\n"
            ));
        }
        text.push_str("    </Slide>\n  );\n}\n");
        text
    }

    #[test]
    fn carrying_marks_over_an_edit_reads_no_more_of_a_longer_module() {
        // One letter typed in the middle: the marks shown for 60 rows around it are found
        // without a parse, whatever the module's length.
        for lines in [200, 2_000, 20_000] {
            let text = module_of(lines);
            let mut kept = KeptMarks::of("slides/long.tsx", &text);
            assert!(!kept.stale());
            let at = text.len() / 2;
            let before = crate::parse_work();
            kept.edited(Edit {
                start: at,
                end: at,
                len: 1,
            });
            let shown = kept.within(at.saturating_sub(1_500)..at + 1_500);
            assert_eq!(crate::parse_work(), before, "{lines} lines");
            assert!(kept.stale());
            assert!(!shown.is_empty(), "{lines} lines");
            assert!(shown.len() < 400, "{lines} lines: {} marks", shown.len());
        }
    }

    #[test]
    fn a_run_of_typing_and_deleting_back_is_one_edit_the_marks_are_carried_over() {
        // An element typed letter by letter after the comment, never closed, so no text on
        // the way parses: more keys than the edits marks are carried over.
        let mut kept = KeptMarks::of("slides/kpi.tsx", DECK);
        let at = DECK.find("*/}").expect("the comment's end") + 3;
        let mut text = DECK.to_string();
        let mut caret = at;
        let key =
            |kept: &mut KeptMarks, text: &mut String, caret: &mut usize, letter: Option<char>| {
                match letter {
                    Some(c) => {
                        text.insert(*caret, c);
                        kept.edited(Edit {
                            start: *caret,
                            end: *caret,
                            len: 1,
                        });
                        *caret += 1;
                    }
                    None => {
                        let before = text[..*caret].chars().next_back().expect("a letter");
                        *caret -= before.len_utf8();
                        text.remove(*caret);
                        kept.edited(Edit {
                            start: *caret,
                            end: *caret + before.len_utf8(),
                            len: 0,
                        });
                    }
                }
                kept.read("slides/kpi.tsx", text);
            };
        for letter in "<Box gap=".chars().cycle().take(300) {
            key(&mut kept, &mut text, &mut caret, Some(letter));
        }
        // Back over the letters typed and on over the comment before them.
        for _ in 0..308 {
            key(&mut kept, &mut text, &mut caret, None);
        }
        assert_eq!(kept.edits.len(), 1);
        let found = said(&text, &kept.within(0..text.len()));
        for (word, kind) in [
            ("import", MarkKind::Keyword),
            ("\"제목만\"", MarkKind::String),
            ("Box", MarkKind::Tag),
        ] {
            assert!(
                found.contains(&(word.to_string(), kind)),
                "{word}: {found:?}"
            );
        }
        // The comment the deletion took is left out; the one before it stands.
        assert!(!found.iter().any(|(t, _)| t.contains('값')));
        assert!(found.contains(&("// 분기 지표".to_string(), MarkKind::Comment)));
    }

    #[test]
    fn marks_read_elsewhere_are_taken_as_a_read_of_the_text() {
        let mut kept = KeptMarks::of("slides/kpi.tsx", DECK);
        let mut text = DECK.to_string();
        text.insert_str(0, "// first\n");
        kept.edited(Edit {
            start: 0,
            end: 0,
            len: 9,
        });
        assert!(kept.stale());
        let read = SourceMarks::of("slides/kpi.tsx", &text);
        let before = crate::parse_work();
        kept.take_read(read);
        assert_eq!(crate::parse_work(), before);
        assert!(!kept.stale());
        assert_eq!(kept, KeptMarks::of("slides/kpi.tsx", &text));
    }

    #[test]
    #[ignore = "a measurement: it prints times and asserts nothing"]
    fn the_cost_of_marking_a_module_and_of_one_edit() {
        use std::time::Instant;
        for lines in [200, 2_000, 20_000] {
            let text = module_of(lines);
            let mut parse = Vec::new();
            let mut edit = Vec::new();
            for _ in 0..9 {
                let start = Instant::now();
                let mut kept = KeptMarks::of("slides/long.tsx", &text);
                parse.push(start.elapsed());
                let at = text.len() / 2;
                let start = Instant::now();
                kept.edited(Edit {
                    start: at,
                    end: at,
                    len: 1,
                });
                let shown = kept.within(at.saturating_sub(1_500)..at + 1_500);
                edit.push(start.elapsed());
                assert!(!shown.is_empty());
            }
            parse.sort();
            edit.sort();
            println!(
                "{lines} lines ({} bytes): parse median {:?}, one edit carried and 3 000 bytes read median {:?}",
                text.len(),
                parse[4],
                edit[4]
            );
        }
    }
}
