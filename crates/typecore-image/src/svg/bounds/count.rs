//! The steps the elements of an SVG document take, everything they refer to included.

use std::cell::Cell;

use roxmltree::{Document, Node};
use simplecss::{DeclarationTokenizer, StyleSheet};

use super::names::{Names, Takes, href, targets};
use super::sheet::{Styled, sheet};
use super::{MAX_DEPTH, past};

/// The most elements that refer to one they stand in. `usvg` looks through the document again
/// for each.
const LOOPS: u64 = 64;

/// The steps of an element beside those of its attributes, and of a text or a comment.
const ELEMENT: u64 = 32;
const TEXT: u64 = 8;

/// The most properties `usvg` keeps of an element.
const PROPERTIES: u64 = 256;

pub(super) fn deep() -> String {
    format!("elements more than {MAX_DEPTH} deep")
}

/// What reading an element takes, everything it refers to included.
#[derive(Clone, Copy, Default)]
pub(super) struct Cost {
    pub(super) steps: u64,
    /// The elements read, which take what is inherited each for itself.
    elements: u64,
    /// The elements read, those of the markers at the points of its paths included.
    drawn: u64,
    /// The numbers of their paths, at each of which a marker may stand.
    numbers: u64,
    /// The bytes of their text.
    text: u64,
    /// The references to paints, clips, masks and filters they make.
    references: u64,
    /// The references among them to an element they stand in.
    loops: u64,
    /// The most steps one of their paints takes.
    paint: u64,
    pub(super) height: usize,
}

impl Cost {
    fn add(&mut self, inner: Cost) {
        self.steps = self.steps.saturating_add(inner.steps);
        self.elements = self.elements.saturating_add(inner.elements);
        self.drawn = self.drawn.saturating_add(inner.drawn);
        self.numbers = self.numbers.saturating_add(inner.numbers);
        self.text = self.text.saturating_add(inner.text);
        self.references = self.references.saturating_add(inner.references);
        self.loops = self.loops.saturating_add(inner.loops);
        self.paint = self.paint.max(inner.paint);
        self.height = self.height.max(inner.height + 1);
    }

    /// Adds what is read `times` over, for what stands up to `inside` elements deep.
    fn add_times(&mut self, inner: Cost, times: u64, inside: usize) {
        self.steps = self.steps.saturating_add(inner.steps.saturating_mul(times));
        self.references = self.references.saturating_add(times);
        self.height = self.height.max(inside + inner.height + 1);
    }

    fn take(&mut self, steps: u64) {
        self.steps = self.steps.saturating_add(steps);
    }
}

/// What the properties of one element ask of the elements inside it.
#[derive(Default)]
struct Around {
    /// What each element inside reads anew.
    inherited: Vec<Cost>,
    /// What stands at each point of its paths.
    markers: Vec<Cost>,
    /// The properties that refer to an element this one stands in.
    loops: u64,
    /// The filters that read one another, each a group round those before it.
    stacked: usize,
    properties: u64,
}

/// The cost of each element of a document, reckoned once.
pub(super) struct Count<'a, 'input> {
    names: Names<'a, 'input>,
    sheet: StyleSheet<'a>,
    /// The steps left to counting itself, which matches the style sheet: that goes through the
    /// elements an element stands in for each part of a selector.
    left: Cell<u64>,
    known: Vec<Option<Cost>>,
    open: Vec<bool>,
    /// Whether an element may take the clip, the mask or the filter of the one around it, or
    /// refer again to what that one refers to, by the value `inherit`.
    inherits: bool,
    /// Whether what stands in a marker may take the paint of the path it stands on.
    lent: bool,
    /// The most steps, and the most elements inside one another.
    steps: u64,
    depth: usize,
}

impl<'a, 'input> Count<'a, 'input> {
    /// What `doc` takes. `taken` is what counting took, whether or not it is refused.
    pub(super) fn of(
        doc: &'a Document<'input>,
        steps: u64,
        depth: usize,
        taken: &mut u64,
    ) -> Result<Cost, String> {
        let sheet = sheet(doc, steps)?;
        let names = Names::of(doc);
        let nodes = names.nodes();
        let mut count = Self {
            names,
            sheet,
            left: Cell::new(steps),
            known: vec![None; nodes],
            open: vec![false; nodes],
            inherits: says(doc, "inherit"),
            lent: says(doc, "context-"),
            steps,
            depth,
        };
        let cost = count.element(doc.root_element(), 0);
        *taken = steps - count.left.get();
        let mut cost = cost?;
        // What an element refers to is looked for among all that were referred to before.
        cost.take(cost.references.saturating_mul(cost.references) >> 8);
        match cost.steps > steps {
            true => Err(past()),
            false => Ok(cost),
        }
    }

    /// Takes `steps` of `cost` that counting goes through as well.
    fn take(&self, cost: &mut Cost, steps: u64) {
        cost.take(steps);
        self.left.set(self.left.get().saturating_sub(steps));
    }

    /// What `node` takes, `depth` elements standing around it.
    fn element(&mut self, node: Node<'a, 'input>, depth: usize) -> Result<Cost, String> {
        let at = node.id().get_usize();
        let height = self.known[at].map_or(0, |known| known.height);
        if depth + height >= self.depth {
            return Err(deep());
        }
        if let Some(known) = self.known[at] {
            return Ok(known);
        }
        self.open[at] = true;
        let mut cost = Cost {
            elements: 1,
            drawn: 1,
            ..Cost::default()
        };
        self.take(&mut cost, ELEMENT);
        for child in node.children() {
            if child.is_element() {
                let inner = self.element(child, depth + 1)?;
                cost.add(inner);
            } else {
                let text = child.text().map_or(0, str::len) as u64;
                cost.text += text;
                cost.take(TEXT + text);
            }
        }
        if let Some((id, takes)) = href(node) {
            if node.tag_name().name() == "tref" {
                // The element is looked for from the start of the document.
                cost.take(self.names.before(id) as u64);
            }
            let (inner, loops) = self.named(node, id, takes, depth)?;
            cost.loops += loops;
            for inner in inner {
                cost.add(inner);
            }
        }
        let mut around = Around::default();
        self.attributes(node, depth, &mut cost, &mut around)?;
        self.rules(node, depth, &mut cost, &mut around)?;
        self.inside(&mut cost, &around);
        match node.tag_name().name() {
            "text" if cost.elements > 1 => {
                // A text of more than one run is set whole for each, and its letters are looked
                // for among all of them.
                cost.take(cost.text.saturating_mul(cost.elements - 1));
                cost.take(cost.text.saturating_mul(cost.text) >> 6);
            }
            "filter" => {
                // What a primitive reads is looked for among the primitives before it.
                let inside = cost.elements - 1;
                cost.take(inside.saturating_mul(inside));
            }
            _ => {}
        }
        if cost.steps > self.steps {
            return Err(past());
        }
        if depth + cost.height >= self.depth {
            return Err(deep());
        }
        if cost.loops > LOOPS {
            return Err(format!(
                "more than {LOOPS} elements that refer to themselves"
            ));
        }
        self.open[at] = false;
        self.known[at] = Some(cost);
        Ok(cost)
    }

    /// Adds what the attributes of `node` take, those of its `style` included.
    fn attributes(
        &mut self,
        node: Node<'a, 'input>,
        depth: usize,
        cost: &mut Cost,
        around: &mut Around,
    ) -> Result<(), String> {
        for attribute in node.attributes() {
            let (name, value) = (attribute.name(), attribute.value());
            cost.take((name.len() + value.len()) as u64);
            around.properties += 1;
            match name {
                "d" | "points" => {
                    let numbers = numbers(value);
                    cost.numbers = cost.numbers.saturating_add(numbers);
                    cost.take(numbers * 8);
                }
                "style" => {
                    for declaration in DeclarationTokenizer::from(value) {
                        around.properties += 1;
                        let (name, value) = (declaration.name, declaration.value);
                        self.property(node, name, value, depth, cost, around)?;
                    }
                }
                _ => self.property(node, name, value, depth, cost, around)?,
            }
        }
        Ok(())
    }

    /// Adds what the rules of the style sheet take that `node` is matched with, and what those
    /// that match it declare.
    fn rules(
        &mut self,
        node: Node<'a, 'input>,
        depth: usize,
        cost: &mut Cost,
        around: &mut Around,
    ) -> Result<(), String> {
        for rule in 0..self.sheet.rules.len() {
            let before = self.left.get();
            let styled = Styled {
                node,
                left: &self.left,
            };
            let matches = styled.step(1) && self.sheet.rules[rule].selector.matches(&styled);
            cost.take(before - self.left.get());
            if self.left.get() == 0 {
                return Err(past());
            }
            if !matches {
                continue;
            }
            for i in 0..self.sheet.rules[rule].declarations.len() {
                let declaration = self.sheet.rules[rule].declarations[i];
                self.take(cost, declaration.value.len() as u64 + 8);
                around.properties += 1;
                let (name, value) = (declaration.name, declaration.value);
                self.property(node, name, value, depth, cost, around)?;
            }
        }
        Ok(())
    }

    /// Adds what the property `name` of `node` refers to by its `value`.
    fn property(
        &mut self,
        node: Node<'a, 'input>,
        name: &str,
        value: &str,
        depth: usize,
        cost: &mut Cost,
        around: &mut Around,
    ) -> Result<(), String> {
        for id in targets(name, value) {
            let (inner, loops) = self.named(node, id, Takes::Last, depth)?;
            around.loops += loops;
            around.stacked += usize::from(name == "filter");
            for inner in inner {
                match name {
                    "fill" | "stroke" => {
                        cost.paint = cost.paint.max(inner.steps);
                        around.inherited.push(inner);
                    }
                    _ if name.starts_with("marker") => around.markers.push(inner),
                    _ if self.inherits => around.inherited.push(inner),
                    _ => cost.add_times(inner, 1, 0),
                }
            }
        }
        Ok(())
    }

    /// Adds what the properties of an element ask of all that stands inside it.
    fn inside(&self, cost: &mut Cost, around: &Around) {
        // A property an element does not have is looked for on each it stands in.
        cost.take(
            cost.elements
                .saturating_mul(around.properties.min(PROPERTIES)),
        );
        let points = cost.elements.saturating_add(cost.numbers);
        let height = cost.height;
        let mut standing = 0u64;
        for marker in &around.markers {
            cost.add_times(*marker, points, height);
            standing = standing.saturating_add(marker.drawn.saturating_mul(points));
        }
        cost.drawn = cost.drawn.saturating_add(standing);
        let height = cost.height;
        let times = match self.lent {
            true => cost.drawn,
            false => cost.elements,
        };
        for inner in &around.inherited {
            cost.add_times(*inner, times, height);
        }
        let mut again = 1;
        if self.lent {
            cost.take(cost.paint.saturating_mul(standing));
        }
        if self.inherits {
            again = cost.elements;
            cost.height += around.stacked.saturating_mul(height + 1);
        } else {
            cost.height += around.stacked;
        }
        cost.loops = cost
            .loops
            .saturating_add(around.loops.saturating_mul(again));
    }

    /// What the elements `id` may lead to take, read for `node`, and how many of them `node`
    /// stands in, which `usvg` leaves out. References in a ring are refused, since `usvg`
    /// follows one of more than two.
    fn named(
        &mut self,
        node: Node<'a, 'input>,
        id: &str,
        takes: Takes,
        depth: usize,
    ) -> Result<(Vec<Cost>, u64), String> {
        let mut inner = Vec::new();
        let mut loops = 0;
        for target in self.names.all(id, takes) {
            if !self.open[target.id().get_usize()] {
                inner.push(self.element(target, depth + 1)?);
            } else if node.ancestors().any(|around| around == target) {
                loops += 1;
            } else {
                return Err("elements that refer to one another in a ring".into());
            }
        }
        Ok((inner, loops))
    }
}

/// Whether a value or a text of `doc` holds `word`.
fn says(doc: &Document<'_>, word: &str) -> bool {
    doc.descendants().any(|node| {
        node.attributes().any(|a| a.value().contains(word))
            || node.text().is_some_and(|text| text.contains(word))
    })
}

/// How many numbers `data` holds, the end of a part of a path counted as one: what follows it
/// starts at a point of its own.
fn numbers(data: &str) -> u64 {
    let mut inside = false;
    let mut count = 0;
    for b in data.bytes() {
        let digit = b.is_ascii_digit() || b == b'.';
        count += u64::from((digit && !inside) || matches!(b, b'z' | b'Z'));
        inside = digit;
    }
    count
}
