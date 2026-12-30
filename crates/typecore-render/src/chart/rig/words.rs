//! The words of a chart against those PowerPoint 16.114 for Mac drew of it, as `charts.json` of
//! `testing/powerpoint-probes/number-formats` holds them.

use std::collections::BTreeMap;

use serde_json::Value;
use typecore_draw::Item;

use super::parts::{numbers, text, whole};
use super::runs;
use crate::chart::common::pt_px;

/// What the probe holds of its charts.
const CHARTS: &str =
    include_str!("../../../../../testing/powerpoint-probes/number-formats/charts.json");

/// The words of a text that are not black: their colour, `RRGGBB`.
type Colour = Option<String>;

/// Draws every chart of the decks `decks` with `draw`, from its part and in its size in px, and fails where the words are
/// not PowerPoint's, but for the charts `set_aside` takes out.
pub(crate) fn every_chart(
    decks: &[&str],
    draw: impl Fn(&str, (f64, f64)) -> Vec<Item>,
    set_aside: impl Fn(&str) -> bool,
) {
    let read: Value = serde_json::from_str(CHARTS).expect("the readings");
    let texts = read["texts"].as_array().expect("texts").iter();
    let texts: Vec<&str> = texts.map(text).collect();
    let charts = read["charts"].as_array().expect("charts").iter();
    let mut misses = Vec::new();
    let mut count = 0;
    for chart in charts.filter(|chart| decks.contains(&text(&chart["deck"]))) {
        let part = whole(text(&chart["part"]), &texts);
        if set_aside(&part) {
            continue;
        }
        count += 1;
        let [w, h] = numbers(&chart["size"]).map(pt_px);
        let drawn: Vec<_> = runs(&draw(&part, (w, h))).iter().map(word).collect();
        let theirs = chart["words"].as_array().expect("words").iter();
        let theirs: Vec<_> = theirs.map(|word| read_word(text(word))).collect();
        if !say_the_same(&drawn, &theirs) {
            misses.push(format!("{part}\n  {drawn:?}\n  PowerPoint's {theirs:?}"));
        }
    }
    let missed = misses.len();
    assert!(count > 0, "no chart of {decks:?} is held");
    assert!(
        misses.is_empty(),
        "{missed} of {count}:\n{}",
        misses.join("\n")
    );
}

/// A run without the blanks in it, and its colour.
fn word(run: &super::Run) -> (String, Colour) {
    let held = run.text.chars().filter(|c| !c.is_whitespace()).collect();
    let colour = run
        .fill
        .map(|c| format!("{:02X}{:02X}{:02X}", c.rgb.r, c.rgb.g, c.rgb.b));
    (held, colour.filter(|colour| colour != "000000"))
}

/// The words `held` of the readings, their colour behind them in braces.
fn read_word(held: &str) -> (String, Colour) {
    let coloured = held
        .strip_suffix('}')
        .and_then(|held| held.rsplit_once('{'));
    match coloured {
        Some((words, colour)) => (words.to_owned(), Some(colour.to_owned())),
        None => (held.to_owned(), None),
    }
}

/// The characters of `words` one after another, each in its colour.
fn characters(words: &[(String, Colour)]) -> Vec<(char, &Colour)> {
    let mut out = Vec::new();
    for (held, colour) in words {
        out.extend(held.chars().map(|c| (c, colour)));
    }
    out
}

/// Whether the runs `drawn` say the lines `read` in the same colours, wherever a label breaks: one after another, else
/// whatever the order, each line a run or a part of what the runs that are no line of their own say one after another.
fn say_the_same(drawn: &[(String, Colour)], read: &[(String, Colour)]) -> bool {
    if characters(drawn) == characters(read) {
        return true;
    }
    let mut left: Vec<_> = drawn.iter().filter(|(held, _)| !held.is_empty()).collect();
    let mut broken = Vec::new();
    for line in read {
        match left.iter().position(|run| *run == line) {
            Some(at) => drop(left.remove(at)),
            None => broken.push(line),
        }
    }
    let mut said: BTreeMap<&Colour, String> = BTreeMap::new();
    for (held, colour) in left {
        said.entry(colour).or_default().push_str(held);
    }
    broken.sort_by_key(|(line, _)| std::cmp::Reverse(line.len()));
    let all = broken.iter().all(|(line, colour)| {
        let Some(said) = said.get_mut(colour) else {
            return false;
        };
        let at = said.find(line.as_str());
        at.map(|at| said.replace_range(at..at + line.len(), "\n"))
            .is_some()
    });
    all && said.values().all(|said| said.chars().all(|c| c == '\n'))
}
