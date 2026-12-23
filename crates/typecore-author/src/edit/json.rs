//! Edits of a JSON file a document keeps beside its sources (its config, its plan), stated by
//! what they do: a value set at a place, an item of a list put in, moved or taken out.
//!
//! The text is read for where its values stand, and an edit writes only what it changes: a
//! number keeps its digits, a member its place and the lines around the change their layout. A
//! value written anew stands as its neighbours do, on one line or over several.

use std::fmt::Write as _;
use std::io;
use std::ops::Range;

use serde::Serialize;
use serde::de::IgnoredAny;
use serde_json::Deserializer;
use serde_json::ser::{Formatter, PrettyFormatter, Serializer};

use super::{EditError, Patch, fail, indentation, lifted, line_start, reindent, starts_line};

/// The columns a value with no neighbour to follow keeps within on one line.
const LINE: usize = 80;

/// One step from a value into what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonStep<'a> {
    /// The member of an object with this key.
    Key(&'a str),
    /// The item of a list at this index.
    Item(usize),
}

/// `steps` as a path is written: `slides[3].coreMessage`.
pub fn json_path(steps: &[JsonStep<'_>]) -> String {
    let mut out = String::new();
    for step in steps {
        match step {
            JsonStep::Key(key) => {
                if !out.is_empty() {
                    out.push('.');
                }
                out.push_str(key);
            }
            JsonStep::Item(index) => {
                let _ = write!(out, "[{index}]");
            }
        }
    }
    out
}

/// A JSON file's text, read whole as JSON once; each edit answers patches of the text as it is.
#[derive(Debug, Clone, Copy)]
pub struct JsonText<'a> {
    path: &'a str,
    text: &'a str,
}

/// Where a member or an item stands: from the start of its key, or of its value for an item and
/// for the whole text, to the end of its value.
#[derive(Debug, Clone)]
struct Place {
    start: usize,
    value: Range<usize>,
}

/// What a value holds.
enum Held {
    Members(Vec<(String, Place)>),
    Items(Vec<Place>),
    Nothing,
}

/// How a value written anew is laid out.
#[derive(Clone, Copy)]
enum Layout<'t> {
    /// On one line.
    Line,
    /// Over several lines when it holds anything, its last bracket at this indentation.
    Lines(&'t str),
}

impl<'a> JsonText<'a> {
    /// The JSON `text` of the file at `path`, or why it does not read as JSON.
    pub fn of(path: &'a str, text: &'a str) -> Result<Self, EditError> {
        match serde_json::from_str::<IgnoredAny>(text) {
            Ok(_) => Ok(JsonText { path, text }),
            Err(e) => fail(format!("{path}: {e}")),
        }
    }

    /// Where the value at `steps` stands; none when the text holds no such member or item.
    pub fn at(&self, steps: &[JsonStep<'_>]) -> Result<Option<Range<usize>>, EditError> {
        Ok(self.place(steps)?.map(|place| place.value))
    }

    /// The items of the list at `steps`, by where each stands.
    pub fn items(&self, steps: &[JsonStep<'_>]) -> Result<Vec<Range<usize>>, EditError> {
        let (_, items) = self.list(steps)?;
        Ok(items.into_iter().map(|item| item.value).collect())
    }

    /// Sets the value at `steps` to `value`: in place of the one there, or as the last member of
    /// an object that holds no member of that key.
    pub fn set<T: Serialize + ?Sized>(
        &self,
        steps: &[JsonStep<'_>],
        value: &T,
    ) -> Result<Patch, EditError> {
        if let Some(place) = self.place(steps)? {
            let indent = indentation(self.text, place.start);
            let written = match self.over_lines(&place) {
                true => self.written(value, Layout::Lines(indent))?,
                false => self.laid(value, place.start, indent, self.column(place.value.start))?,
            };
            return Ok(Patch::new(self.path, place.value, written));
        }
        let Some((JsonStep::Key(key), parent)) = steps.split_last() else {
            return fail(format!("{}: holds no {}", self.path, self.named(steps)));
        };
        let object = self.found(parent)?;
        let Held::Members(members) = self.held(&object.value)? else {
            return fail(format!(
                "{}: {} is no object, so it takes no `{key}`",
                self.path,
                self.named(parent)
            ));
        };
        let key = self.written(key, Layout::Line)?;
        let last = members.last().map(|(_, m)| m);
        let beside = last.unwrap_or(&object).start;
        self.put(&object, last, |indent, column| {
            let column = column + key.chars().count() + 2;
            let value = self.laid(value, beside, indent, column)?;
            Ok(format!("{key}: {value}"))
        })
    }

    /// Puts `value` at `index` of the list at `steps`, laid out as the item beside it.
    pub fn add<T: Serialize + ?Sized>(
        &self,
        steps: &[JsonStep<'_>],
        index: usize,
        value: &T,
    ) -> Result<Patch, EditError> {
        let (list, items) = self.list(steps)?;
        let n = items.len();
        if index > n {
            return fail(format!(
                "{}: {} has {n} items, so there is no place {index}",
                self.path,
                self.named(steps)
            ));
        }
        let beside = items.get(index).or(items.last());
        let written = |indent: &str, column: usize| match beside {
            Some(item) if self.over_lines(item) => self.written(value, Layout::Lines(indent)),
            Some(_) => self.written(value, Layout::Line),
            None => self.laid(value, list.start, indent, column),
        };
        let Some(next) = items.get(index) else {
            return self.put(&list, items.last(), written);
        };
        let indent = indentation(self.text, next.start);
        let gap = match (items.get(index + 1), index.checked_sub(1)) {
            (Some(after), _) => self.text[next.value.end..after.start].to_string(),
            (None, Some(before)) => self.text[items[before].value.end..next.start].to_string(),
            (None, None) if starts_line(self.text, next.start) => {
                format!(",{}{indent}", self.line_end())
            }
            (None, None) => ", ".to_string(),
        };
        let written = written(indent, self.column(next.start))?;
        Ok(Patch::insert(self.path, next.start, written + &gap))
    }

    /// Takes the member or the item at `steps` out, with the comma beside it; none when the text
    /// holds none there.
    pub fn remove(&self, steps: &[JsonStep<'_>]) -> Result<Option<Patch>, EditError> {
        let Some((last, parent)) = steps.split_last() else {
            return fail(format!("{}: the whole text is not taken out", self.path));
        };
        let Some(holder) = self.place(parent)? else {
            return Ok(None);
        };
        let (places, Some(index)) = self.named_by(&holder, last)? else {
            return Ok(None);
        };
        let range = match (index.checked_sub(1), places.get(index + 1)) {
            (_, Some(next)) => places[index].start..next.start,
            (Some(before), None) => places[before].value.end..places[index].value.end,
            (None, None) => holder.value.start + 1..holder.value.end - 1,
        };
        Ok(Some(Patch::new(self.path, range, "")))
    }

    /// Moves the item at `from` of the list at `steps` to `to`, its index once moved. Each item
    /// whose place changes is written into the place, so what stands between the items stays.
    pub fn move_item(
        &self,
        steps: &[JsonStep<'_>],
        from: usize,
        to: usize,
    ) -> Result<Vec<Patch>, EditError> {
        let (_, items) = self.list(steps)?;
        let n = items.len();
        if from >= n || to >= n {
            return fail(format!(
                "{}: {} has {n} items, so no move from {from} to {to}",
                self.path,
                self.named(steps)
            ));
        }
        let mut order: Vec<usize> = (0..n).collect();
        let moved = order.remove(from);
        order.insert(to, moved);
        Ok(order
            .into_iter()
            .enumerate()
            .filter(|(place, item)| place != item)
            .map(|(place, item)| {
                let text = reindent(
                    &lifted(self.text, &items[item].value),
                    indentation(self.text, items[place].start),
                );
                Patch::new(self.path, items[place].value.clone(), text)
            })
            .collect())
    }

    /// The patch that puts what `write` answers last into `holder`, after `last` when it holds
    /// something: on a line of its own when `last` stands on one, or when `holder` is empty and
    /// starts a line. `write` takes the indentation and the column of the place.
    fn put(
        &self,
        holder: &Place,
        last: Option<&Place>,
        write: impl FnOnce(&str, usize) -> Result<String, EditError>,
    ) -> Result<Patch, EditError> {
        let eol = self.line_end();
        if let Some(last) = last {
            let end = last.value.end;
            let indent = indentation(self.text, last.start);
            let text = match starts_line(self.text, last.start) {
                true => format!(",{eol}{indent}{}", write(indent, indent.len())?),
                false => format!(", {}", write(indent, self.column(end) + 2)?),
            };
            return Ok(Patch::insert(self.path, end, text));
        }
        let open = &self.text[holder.value.start..=holder.value.start];
        let close = &self.text[holder.value.end - 1..holder.value.end];
        let outer = indentation(self.text, holder.start);
        let text = match starts_line(self.text, holder.start) {
            true => {
                let inner = format!("{outer}{}", self.unit());
                let held = write(&inner, inner.len())?;
                format!("{open}{eol}{inner}{held}{eol}{outer}{close}")
            }
            false => {
                let held = write(outer, self.column(holder.value.start) + 2)?;
                match open {
                    "{" => format!("{{ {held} }}"),
                    _ => format!("[{held}]"),
                }
            }
        };
        Ok(Patch::new(self.path, holder.value.clone(), text))
    }

    /// Whether the value at `place` is written over several lines.
    fn over_lines(&self, place: &Place) -> bool {
        self.text[place.value.clone()].contains('\n')
    }

    /// How many characters stand before `at` on its line.
    fn column(&self, at: usize) -> usize {
        self.text[line_start(self.text, at)..at].chars().count()
    }

    /// The place of the value at `steps`.
    fn place(&self, steps: &[JsonStep<'_>]) -> Result<Option<Place>, EditError> {
        let start = self.skip_space(0);
        let mut place = Place {
            start,
            value: start..self.value_end(start)?,
        };
        for step in steps {
            let (mut places, Some(index)) = self.named_by(&place, step)? else {
                return Ok(None);
            };
            place = places.swap_remove(index);
        }
        Ok(Some(place))
    }

    /// The place of the value at `steps`, which the text has to hold.
    fn found(&self, steps: &[JsonStep<'_>]) -> Result<Place, EditError> {
        match self.place(steps)? {
            Some(place) => Ok(place),
            None => fail(format!("{}: holds no {}", self.path, self.named(steps))),
        }
    }

    /// The members or items `holder` holds, and which of them `step` names.
    fn named_by(
        &self,
        holder: &Place,
        step: &JsonStep<'_>,
    ) -> Result<(Vec<Place>, Option<usize>), EditError> {
        Ok(match (self.held(&holder.value)?, step) {
            (Held::Members(members), JsonStep::Key(key)) => {
                // Of a key written twice, JSON readers take the last.
                let index = members.iter().rposition(|(k, _)| k == key);
                (members.into_iter().map(|(_, m)| m).collect(), index)
            }
            (Held::Items(items), JsonStep::Item(index)) => {
                let index = Some(*index).filter(|i| *i < items.len());
                (items, index)
            }
            _ => (Vec::new(), None),
        })
    }

    /// The list at `steps` and its items.
    fn list(&self, steps: &[JsonStep<'_>]) -> Result<(Place, Vec<Place>), EditError> {
        let list = self.found(steps)?;
        match self.held(&list.value)? {
            Held::Items(items) => Ok((list, items)),
            Held::Members(_) | Held::Nothing => {
                fail(format!("{}: {} is no list", self.path, self.named(steps)))
            }
        }
    }

    /// `steps` as a message names them.
    fn named(&self, steps: &[JsonStep<'_>]) -> String {
        match steps {
            [] => "the text".to_string(),
            steps => format!("`{}`", json_path(steps)),
        }
    }

    /// What the value at `value` holds.
    fn held(&self, value: &Range<usize>) -> Result<Held, EditError> {
        let bytes = self.text.as_bytes();
        let object = match bytes.get(value.start) {
            Some(b'{') => true,
            Some(b'[') => false,
            _ => return Ok(Held::Nothing),
        };
        let mut members = Vec::new();
        let mut items = Vec::new();
        let mut at = self.skip_space(value.start + 1);
        while at + 1 < value.end {
            let start = at;
            if object {
                let key_end = self.value_end(start)?;
                let key = serde_json::from_str::<String>(&self.text[start..key_end])
                    .map_err(|e| self.unread(&e))?;
                let colon = self.skip_space(key_end);
                let from = self.skip_space(colon + 1);
                let value = from..self.value_end(from)?;
                at = value.end;
                members.push((key, Place { start, value }));
            } else {
                let value = start..self.value_end(start)?;
                at = value.end;
                items.push(Place { start, value });
            }
            at = self.skip_space(at);
            if bytes.get(at) == Some(&b',') {
                at = self.skip_space(at + 1);
            }
        }
        Ok(match object {
            true => Held::Members(members),
            false => Held::Items(items),
        })
    }

    /// The byte after the whitespace that starts at `at`.
    fn skip_space(&self, at: usize) -> usize {
        let rest = self.text.get(at..).unwrap_or_default();
        at + (rest.len() - rest.trim_start_matches([' ', '\t', '\n', '\r']).len())
    }

    /// The end of the value that starts at `at`.
    fn value_end(&self, at: usize) -> Result<usize, EditError> {
        let rest = self.text.get(at..).unwrap_or_default();
        let mut values = Deserializer::from_str(rest).into_iter::<IgnoredAny>();
        match values.next() {
            Some(Ok(_)) => Ok(at + values.byte_offset()),
            Some(Err(e)) => Err(self.unread(&e)),
            None => fail(format!("{}: ends where a value is due", self.path)),
        }
    }

    fn unread(&self, error: &serde_json::Error) -> EditError {
        EditError(format!("{}: {error}", self.path))
    }

    /// `value` written at `column` beside what stands from `beside`: on one line with it where it
    /// shares its line, however long, else [`fitted`](Self::fitted).
    fn laid<T: Serialize + ?Sized>(
        &self,
        value: &T,
        beside: usize,
        indent: &str,
        column: usize,
    ) -> Result<String, EditError> {
        match starts_line(self.text, beside) {
            true => self.fitted(value, indent, column),
            false => self.written(value, Layout::Line),
        }
    }

    /// `value` on one line where it ends within [`LINE`] columns when it starts at `column`,
    /// over several lines at `indent` else.
    fn fitted<T: Serialize + ?Sized>(
        &self,
        value: &T,
        indent: &str,
        column: usize,
    ) -> Result<String, EditError> {
        let line = self.written(value, Layout::Line)?;
        match column + line.chars().count() <= LINE {
            true => Ok(line),
            false => self.written(value, Layout::Lines(indent)),
        }
    }

    /// `value` as JSON laid out as `layout` says.
    fn written<T: Serialize + ?Sized>(
        &self,
        value: &T,
        layout: Layout<'_>,
    ) -> Result<String, EditError> {
        let mut out = Vec::new();
        let done = match layout {
            Layout::Line => value.serialize(&mut Serializer::with_formatter(
                &mut out,
                OneLine::default(),
            )),
            Layout::Lines(_) => {
                let pretty = PrettyFormatter::with_indent(self.unit().as_bytes());
                value.serialize(&mut Serializer::with_formatter(&mut out, pretty))
            }
        };
        done.map_err(|e| self.unread(&e))?;
        let text = String::from_utf8(out).map_err(|e| EditError(format!("{}: {e}", self.path)))?;
        // A line break inside a string is written as an escape: each one here ends a line.
        Ok(match layout {
            Layout::Line => text,
            Layout::Lines(indent) => text.replace('\n', &format!("{}{indent}", self.line_end())),
        })
    }

    /// What the text indents a level with: the whitespace its first indented line starts with,
    /// two spaces for a text without one.
    fn unit(&self) -> &'a str {
        self.text
            .lines()
            .map(|line| indentation(line, 0))
            .find(|indent| !indent.is_empty())
            .unwrap_or("  ")
    }

    /// What the text ends its lines with.
    fn line_end(&self) -> &'static str {
        match self.text.contains("\r\n") {
            true => "\r\n",
            false => "\n",
        }
    }
}

/// Writes a value on one line as `{ "a": 1, "b": [1, 2] }`.
#[derive(Default)]
struct OneLine {
    /// Whether the object being written holds a member.
    filled: bool,
}

impl Formatter for OneLine {
    fn begin_array_value<W: io::Write + ?Sized>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        match first {
            true => Ok(()),
            false => writer.write_all(b", "),
        }
    }

    fn begin_object<W: io::Write + ?Sized>(&mut self, writer: &mut W) -> io::Result<()> {
        self.filled = false;
        writer.write_all(b"{")
    }

    fn begin_object_key<W: io::Write + ?Sized>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        writer.write_all(if first { b" " } else { b", " })
    }

    fn begin_object_value<W: io::Write + ?Sized>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b": ")
    }

    fn end_object_value<W: io::Write + ?Sized>(&mut self, _: &mut W) -> io::Result<()> {
        self.filled = true;
        Ok(())
    }

    fn end_object<W: io::Write + ?Sized>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(if self.filled { b" }" } else { b"}" })
    }
}

#[cfg(test)]
mod tests {
    use super::JsonStep::{Item, Key};
    use super::*;
    use crate::edit::support::apply;
    use serde_json::json;

    const FILE: &str = "a.json";
    const PLAN: &str = "{\n  \"audience\": \"board\",\n  \"slides\": [\n    { \"key\": \"a\", \"title\": \"One\" },\n    { \"key\": \"b\", \"title\": \"Two\" }\n  ]\n}\n";
    const DEEP: &str = "{\n\t\"slides\": [\n\t\t{\n\t\t\t\"key\": \"a\"\n\t\t}\n\t]\n}\n";

    fn json(text: &str) -> JsonText<'_> {
        JsonText::of(FILE, text).expect("reads as JSON")
    }

    fn set(text: &str, steps: &[JsonStep<'_>], value: &serde_json::Value) -> String {
        let patch = json(text).set(steps, value).expect("is set");
        apply(text, &[patch])
    }

    fn add(text: &str, steps: &[JsonStep<'_>], index: usize, value: &serde_json::Value) -> String {
        let patch = json(text).add(steps, index, value).expect("is added");
        apply(text, &[patch])
    }

    fn remove(text: &str, steps: &[JsonStep<'_>]) -> String {
        let patch = json(text).remove(steps).expect("reads").expect("is there");
        apply(text, &[patch])
    }

    #[test]
    fn a_value_is_found_by_the_steps_to_it() {
        let text = r#"{ "a}\"": [1, { "b": "x]," }], "n": -1.50e3, "n": true }"#;
        let at = |steps: &[JsonStep<'_>]| json(text).at(steps).expect("reads").map(|r| &text[r]);
        assert_eq!(at(&[Key("a}\""), Item(1), Key("b")]), Some("\"x],\""));
        assert_eq!(at(&[Key("n")]), Some("true"), "the last of a key wins");
        assert_eq!(at(&[Key("a}\""), Item(2)]), None);
        assert_eq!(at(&[Key("a}\""), Key("b")]), None);
        assert_eq!(at(&[]), Some(text));
        assert_eq!(
            json_path(&[Key("slides"), Item(3), Key("coreMessage")]),
            "slides[3].coreMessage"
        );
    }

    #[test]
    fn a_value_set_in_place_changes_nothing_else() {
        let text = "{ \"n\": 1.50,   \"s\" : \"old\" }";
        assert_eq!(
            set(text, &[Key("s")], &json!("a \"b\"\n")),
            "{ \"n\": 1.50,   \"s\" : \"a \\\"b\\\"\\n\" }"
        );
        assert_eq!(
            set(PLAN, &[Key("slides"), Item(1), Key("title")], &json!("둘")),
            PLAN.replace("Two", "둘")
        );
        assert_eq!(
            set(DEEP, &[Key("slides"), Item(0)], &json!({ "key": "b" })),
            DEEP.replace("\"a\"", "\"b\"")
        );
        let long = "a word ".repeat(12);
        assert_eq!(
            set(
                "{ \"a\": { \"b\": 1 }, \"c\": 2 }",
                &[Key("a")],
                &json!({ "b": long })
            ),
            format!("{{ \"a\": {{ \"b\": \"{long}\" }}, \"c\": 2 }}"),
            "a value on a line with others stays on it, however long"
        );
    }

    #[test]
    fn a_member_is_added_last_as_the_members_before_it_stand() {
        assert_eq!(
            set(PLAN, &[Key("purpose")], &json!("decision")),
            PLAN.replace("  ]\n}", "  ],\n  \"purpose\": \"decision\"\n}")
        );
        assert_eq!(
            set(
                PLAN,
                &[Key("slides"), Item(0), Key("move")],
                &json!({ "to": "b" })
            ),
            PLAN.replace("\"One\" }", "\"One\", \"move\": { \"to\": \"b\" } }")
        );
        assert_eq!(
            set("{}\n", &[Key("a")], &json!({ "b": 1 })),
            "{\n  \"a\": { \"b\": 1 }\n}\n"
        );
        assert_eq!(
            set("{ \"a\": {} }", &[Key("a"), Key("b")], &json!([1, 2])),
            "{ \"a\": { \"b\": [1, 2] } }"
        );
        let long = "a word ".repeat(12);
        assert_eq!(
            set("{\n    \"a\": 1\n}", &[Key("b")], &json!({ "c": long })),
            format!("{{\n    \"a\": 1,\n    \"b\": {{\n        \"c\": \"{long}\"\n    }}\n}}"),
            "a value too long for one line stands over several"
        );
        let row = format!("[\n  {{ \"key\": \"a\", \"title\": \"{long}\" }}\n]");
        assert_eq!(
            set(&row, &[Item(0), Key("move")], &json!({ "to": long })),
            row.replace(
                "\" }",
                &format!("\", \"move\": {{ \"to\": \"{long}\" }} }}")
            ),
            "beside members on one line it stays on the line, however long"
        );
        assert_eq!(
            set(
                "{ \"a\": {} }",
                &[Key("a"), Key("b")],
                &json!({ "c": long })
            ),
            format!("{{ \"a\": {{ \"b\": {{ \"c\": \"{long}\" }} }} }}")
        );
        let refused = json(PLAN).set(&[Key("audience"), Key("x")], &1);
        assert!(refused.is_err(), "a string takes no member");
        assert!(json(PLAN).set(&[Key("none"), Key("x")], &1).is_err());
    }

    #[test]
    fn an_item_is_added_laid_out_as_the_one_beside_it() {
        let new = json!({ "key": "c" });
        let slides = [Key("slides")];
        assert_eq!(
            add(PLAN, &slides, 2, &new),
            PLAN.replace("\"Two\" }", "\"Two\" },\n    { \"key\": \"c\" }")
        );
        assert_eq!(
            add(PLAN, &slides, 0, &new),
            PLAN.replace(
                "{ \"key\": \"a\"",
                "{ \"key\": \"c\" },\n    { \"key\": \"a\""
            )
        );
        assert_eq!(
            add(PLAN, &slides, 1, &new),
            PLAN.replace(
                "{ \"key\": \"b\"",
                "{ \"key\": \"c\" },\n    { \"key\": \"b\""
            )
        );
        let after = "{\n\t\"slides\": [\n\t\t{\n\t\t\t\"key\": \"a\"\n\t\t},\n\t\t{\n\t\t\t\"key\": \"c\"\n\t\t}\n\t]\n}\n";
        assert_eq!(add(DEEP, &slides, 1, &new), after);
        assert_eq!(
            add(DEEP, &slides, 0, &json!({ "key": "0" })),
            after.replace("\"a\"", "\"0\"").replace("\"c\"", "\"a\"")
        );
        assert_eq!(add("[1, 2]", &[], 2, &json!(3)), "[1, 2, 3]");
        assert_eq!(add("[1]", &[], 0, &json!(0)), "[0, 1]");
        assert_eq!(
            add("{\n  \"slides\": []\n}", &slides, 0, &new),
            "{\n  \"slides\": [\n    { \"key\": \"c\" }\n  ]\n}"
        );
        let long = "a word ".repeat(12);
        assert_eq!(
            add("{ \"slides\": [] }", &slides, 0, &json!({ "title": long })),
            format!("{{ \"slides\": [{{ \"title\": \"{long}\" }}] }}")
        );
        assert!(json(PLAN).add(&slides, 3, &new).is_err());
        assert!(json(PLAN).add(&[Key("audience")], 0, &new).is_err());
    }

    #[test]
    fn a_member_or_an_item_is_taken_out_with_one_comma() {
        assert_eq!(remove("[1, 2, 3]", &[Item(0)]), "[2, 3]");
        assert_eq!(remove("[1, 2, 3]", &[Item(2)]), "[1, 2]");
        assert_eq!(remove("{ \"a\": 1 }", &[Key("a")]), "{}");
        assert_eq!(
            remove(PLAN, &[Key("slides"), Item(1)]),
            PLAN.replace(",\n    { \"key\": \"b\", \"title\": \"Two\" }", "")
        );
        assert_eq!(json(PLAN).remove(&[Key("purpose")]), Ok(None));
    }

    #[test]
    fn a_moved_item_leaves_what_stands_between_the_items() {
        let moved = |text: &str, from, to| {
            apply(text, &json(text).move_item(&[], from, to).expect("moves"))
        };
        assert_eq!(moved("[1, 2,\n 3]", 0, 2), "[2, 3,\n 1]");
        assert_eq!(moved("[1, 2,\n 3]", 2, 1), "[1, 3,\n 2]");
        assert!(json("[1]").move_item(&[], 0, 1).is_err());
    }

    #[test]
    fn a_text_keeps_its_line_ends_and_one_that_is_no_json_is_refused() {
        assert_eq!(
            set("{\r\n  \"a\": 1\r\n}\r\n", &[Key("b")], &json!(2)),
            "{\r\n  \"a\": 1,\r\n  \"b\": 2\r\n}\r\n"
        );
        for text in ["", "{", "{ \"a\": 1 } x", "{ a: 1 }"] {
            assert!(JsonText::of(FILE, text).is_err(), "{text}");
        }
    }
}
