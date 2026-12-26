//! The fields of a bound type, reached by their place in its binding, and the reading, writing
//! and checking that goes over them.
//!
//! `typecore-ooxml-derive` writes for each type only where its fields are ([`Fields`], and for a
//! choice [`Choice`]). What is done with the fields is written here once for every type, driven by
//! the binding table, so the hundreds of types of a schema add little to what is compiled.

use super::*;

/// The fields of a bound struct, each at its place in the type's binding.
pub trait Fields {
    /// The field at `index` of the binding.
    fn slot(&self, index: usize) -> Option<Slot<'_>>;
    /// The field at `index` of the binding, to read into.
    fn slot_mut(&mut self, index: usize) -> Option<SlotMut<'_>>;
    /// What the input held that the type does not declare.
    fn unknown(&self) -> &Unknown;
    fn unknown_mut(&mut self) -> &mut Unknown;
}

/// A field, by what it holds.
pub enum Slot<'a> {
    /// The element's own text.
    Text(&'a Option<String>),
    /// The value of an attribute, or those of simple elements.
    Value(&'a dyn Values),
    Element(&'a dyn Elements),
    Choice(&'a dyn Choices),
}

impl<'a> Slot<'a> {
    /// The element at `index` of the child field `field`, whose slot this is: its name, for a
    /// simple element the attribute its value sits in ([`FieldBinding::value_attr`]), and what
    /// it holds.
    fn element(
        &self,
        field: &FieldBinding,
        index: usize,
    ) -> Option<(&'static str, Option<&'static str>, Held<'a>)> {
        match self {
            Slot::Text(_) => None,
            Slot::Value(held) => {
                let value = Held::Value(held.get(index)?);
                Some((field.xml, field.value_attr, value))
            }
            Slot::Element(held) => {
                let (fields, binding) = held.get(index)?;
                Some((field.xml, None, Held::Element(fields, binding)))
            }
            Slot::Choice(held) => {
                let (variant, held) = held.get(index)?;
                Some((variant.xml, variant.value_attr, held))
            }
        }
    }

    /// What the elements of the child field `field`, whose slot this is, hold, in order.
    fn elements(self, field: &FieldBinding) -> impl Iterator<Item = Held<'a>> {
        (0..).map_while(move |index| Some(self.element(field, index)?.2))
    }
}

/// A field to read into, by what it holds.
pub enum SlotMut<'a> {
    Text(&'a mut Option<String>),
    Value(&'a mut dyn Values),
    Element(&'a mut dyn Elements),
    Choice(&'a mut dyn Choices),
}

/// The values a field holds: one at most in an `Option`, any number in a `Vec`.
///
/// A value is `Eq`, so a bound type is compared with `==` totally: a field typed `f64` does not
/// compile (an `xsd:double` is [`value::XsdDouble`]).
pub trait Values {
    fn get(&self, index: usize) -> Option<&dyn Value>;
    /// Holds the value `text` spells: in an `Option` in place of the one there, in a `Vec` after
    /// the others.
    fn put(&mut self, text: &str) -> Result<(), String>;
}

impl<T: Value + Eq> Values for Option<T> {
    fn get(&self, index: usize) -> Option<&dyn Value> {
        match self {
            Some(value) if index == 0 => Some(value),
            _ => None,
        }
    }
    fn put(&mut self, text: &str) -> Result<(), String> {
        *self = Some(T::parse(text)?);
        Ok(())
    }
}

impl<T: Value + Eq> Values for Vec<T> {
    fn get(&self, index: usize) -> Option<&dyn Value> {
        match self.as_slice().get(index) {
            Some(value) => Some(value),
            None => None,
        }
    }
    fn put(&mut self, text: &str) -> Result<(), String> {
        self.push(T::parse(text)?);
        Ok(())
    }
}

/// The elements of one type a field holds.
pub trait Elements {
    fn get(&self, index: usize) -> Option<(&dyn Fields, TypeBinding)>;
    /// Holds one more element, empty, and gives its fields to read into.
    fn add(&mut self) -> (&mut dyn Fields, TypeBinding);
}

impl<T: Element> Elements for Option<T> {
    fn get(&self, index: usize) -> Option<(&dyn Fields, TypeBinding)> {
        match self {
            Some(element) if index == 0 => Some(element.fields()),
            _ => None,
        }
    }
    fn add(&mut self) -> (&mut dyn Fields, TypeBinding) {
        self.insert(T::empty()).fields_mut()
    }
}

impl<T: Element> Elements for Vec<T> {
    fn get(&self, index: usize) -> Option<(&dyn Fields, TypeBinding)> {
        self.as_slice().get(index).map(T::fields)
    }
    fn add(&mut self) -> (&mut dyn Fields, TypeBinding) {
        self.push_mut(T::empty()).fields_mut()
    }
}

/// The choice values a field holds.
pub trait Choices {
    fn get(&self, index: usize) -> Option<(&'static ChoiceVariant, Held<'_>)>;
    /// Holds one more value, read from the element `start` opened.
    fn read(&mut self, r: &mut Reader<'_>, start: &Start) -> Result<(), ReadError>;
}

impl<T: Choice> Choices for Option<T> {
    fn get(&self, index: usize) -> Option<(&'static ChoiceVariant, Held<'_>)> {
        match self {
            Some(value) if index == 0 => variant_of(value),
            _ => None,
        }
    }
    fn read(&mut self, r: &mut Reader<'_>, start: &Start) -> Result<(), ReadError> {
        *self = Some(T::read(r, start)?);
        Ok(())
    }
}

impl<T: Choice> Choices for Vec<T> {
    fn get(&self, index: usize) -> Option<(&'static ChoiceVariant, Held<'_>)> {
        self.as_slice().get(index).and_then(variant_of)
    }
    fn read(&mut self, r: &mut Reader<'_>, start: &Start) -> Result<(), ReadError> {
        self.push(T::read(r, start)?);
        Ok(())
    }
}

/// The binding of the variant `value` is, and what it holds.
fn variant_of<T: Choice>(value: &T) -> Option<(&'static ChoiceVariant, Held<'_>)> {
    let (index, held) = value.held();
    Some((T::binding().variants.get(index)?, held))
}

/// What a variant of a choice holds.
pub enum Held<'a> {
    /// The value of a simple element.
    Value(&'a dyn Value),
    Element(&'a dyn Fields, TypeBinding),
    Product(&'a ProductElement),
}

impl<'a> Held<'a> {
    pub fn value<T: Value + Eq>(value: &'a T) -> Self {
        Held::Value(value)
    }

    pub fn element<T: Element>(element: &'a T) -> Self {
        let (fields, binding) = element.fields();
        Held::Element(fields, binding)
    }

    /// Writes this as the element `name`: a simple element's value into its attribute
    /// `value_attr` where it has one, and as its text otherwise.
    pub(super) fn write(&self, name: &str, value_attr: Option<&str>, w: &mut Writer) {
        match self {
            Held::Value(value) => {
                let text = value.format();
                match value_attr {
                    Some(attr) => w.simple_attr(name, attr, &text),
                    None => w.simple(name, &text),
                }
            }
            Held::Element(fields, binding) => write(*fields, binding, w, name),
            Held::Product(element) => element.write(w, name),
        }
    }

    pub(super) fn missing_required(&self, out: &mut Vec<String>) {
        match self {
            Held::Value(_) => {}
            Held::Element(fields, binding) => missing_required(*fields, binding, out),
            Held::Product(element) => element.missing_required(out),
        }
    }

    pub(super) fn walk(&self, f: &mut dyn FnMut(&'static str, &Unknown)) {
        match self {
            Held::Value(_) => {}
            Held::Element(fields, binding) => walk(*fields, binding, f),
            Held::Product(element) => element.walk(f),
        }
    }
}

/// Reads the element `start` opened into `value`, whose fields are empty.
pub(super) fn read(
    value: &mut dyn Fields,
    binding: &TypeBinding,
    r: &mut Reader<'_>,
    start: &Start,
) -> Result<(), ReadError> {
    r.enter(binding.ct)?;
    for a in &start.attrs {
        read_attribute(value, binding, a);
    }
    let text = binding
        .fields
        .iter()
        .position(|f| f.kind == FieldKind::Text);
    let mut whitespace = String::new();
    let mut seq: Vec<u16> = Vec::new();
    if !start.empty {
        loop {
            match r.next_item()? {
                Item::End => break,
                Item::Text(t) => match text.and_then(|index| value.slot_mut(index)) {
                    Some(SlotMut::Text(held)) => held.get_or_insert_default().push_str(&t),
                    _ if t.trim().is_empty() => whitespace.push_str(&t),
                    _ => return Err(unexpected_text(binding.ct, &t)),
                },
                Item::Start(s) if *s.uri == *MC && s.local == "AlternateContent" => {
                    read_alternate(value, binding, r, &s, &mut seq)?;
                }
                Item::Start(s) => read_child(value, binding, r, &s, &mut seq)?,
            }
        }
    }
    let unknown = value.unknown_mut();
    if !whitespace.is_empty() && seq.is_empty() && unknown.children.is_empty() {
        unknown.whitespace = Some(whitespace);
    }
    if !unknown.alternates.is_empty() || !seq.is_sorted() {
        unknown.order = seq;
    }
    r.leave();
    Ok(())
}

/// Reads an attribute into the field that declares it. One no field declares is kept, and one
/// whose value its field does not accept is kept with the reason.
fn read_attribute(value: &mut dyn Fields, binding: &TypeBinding, a: &Attr) {
    for (index, field) in binding.fields.iter().enumerate() {
        if field.kind != FieldKind::Attribute || !is_named(field.xml, &a.uri, &a.local) {
            continue;
        }
        let Some(SlotMut::Value(held)) = value.slot_mut(index) else {
            continue;
        };
        match held.put(&a.value) {
            Ok(()) => return,
            Err(e) => {
                let reason = format!("@{}={:?}: {e}", field.xml, a.value);
                value.unknown_mut().rejected.push(reason);
            }
        }
    }
    value.unknown_mut().attrs.push(a.clone());
}

/// Reads the branch of an `mc:AlternateContent` markup compatibility selects into the fields and
/// keeps the others as read, or keeps the element whole where the type does not declare every
/// element of that branch. No branch is copied to be read: it is read where it stands.
fn read_alternate(
    value: &mut dyn Fields,
    binding: &TypeBinding,
    r: &mut Reader<'_>,
    start: &Start,
    seq: &mut Vec<u16>,
) -> Result<(), ReadError> {
    let Some(chosen) = alternate::choose(r, start, binding)? else {
        let whole = (seq.len(), r.capture(start)?);
        value.unknown_mut().children.push(whole);
        return Ok(());
    };
    let mut read = Alternate {
        at: seq.len(),
        count: 0,
        attrs: start.attrs.clone(),
        branches: Vec::new(),
        chosen_attrs: Vec::new(),
        chosen_namespaces: Vec::new(),
        chosen_fallback: false,
    };
    r.enter("mc:AlternateContent")?;
    while let Some(branch) = r.next_child()? {
        if read.branches.len() != chosen {
            read.branches.push(Some(r.capture(&branch)?));
            continue;
        }
        read.branches.push(None);
        read.chosen_fallback = alternate::is_fallback(&branch);
        if !read.chosen_fallback {
            read.chosen_namespaces = r.undeclared_requirements(&branch)?;
        }
        while let Some(s) = r.next_child()? {
            read_child(value, binding, r, &s, seq)?;
        }
        read.count = seq.len() - read.at;
        read.chosen_attrs = branch.attrs;
    }
    r.leave();
    value.unknown_mut().alternates.push(read);
    Ok(())
}

/// Reads the child element `start` opened into the first field that declares it and has room,
/// and adds the field's place among the child fields to `seq`; an element no field takes is
/// kept as read.
fn read_child(
    value: &mut dyn Fields,
    binding: &TypeBinding,
    r: &mut Reader<'_>,
    start: &Start,
    seq: &mut Vec<u16>,
) -> Result<(), ReadError> {
    let mut place = 0;
    for (index, field) in binding.fields.iter().enumerate() {
        if !field.is_child() {
            continue;
        }
        if field.reads(start)
            && let Some(slot) = value.slot_mut(index)
            && read_field(slot, field, r, start)?
        {
            seq.push(place);
            return Ok(());
        }
        place += 1;
    }
    let kept = (seq.len(), r.capture(start)?);
    value.unknown_mut().children.push(kept);
    Ok(())
}

/// Reads the element `start` opened as one of the values of `field`; `false`, and nothing read,
/// where the field already holds the one value it takes.
fn read_field(
    slot: SlotMut<'_>,
    field: &FieldBinding,
    r: &mut Reader<'_>,
    start: &Start,
) -> Result<bool, ReadError> {
    match slot {
        SlotMut::Value(held) if field.many || held.get(0).is_none() => {
            let text = simple_text(r, start, field.xml, field.value_attr)?;
            held.put(&text)
                .map_err(|e| bad_value(field.xml, &text, &e))?;
        }
        SlotMut::Element(held) if field.many || held.get(0).is_none() => {
            let (element, binding) = held.add();
            read(element, &binding, r, start)?;
        }
        SlotMut::Choice(held) if field.many || held.get(0).is_none() => held.read(r, start)?,
        _ => return Ok(false),
    }
    Ok(true)
}

/// Writes `value` as an element named `name`.
pub(super) fn write(value: &dyn Fields, binding: &TypeBinding, w: &mut Writer, name: &str) {
    let unknown = value.unknown();
    let mut text = "";
    // The child fields, each with how many elements it holds.
    let mut children: Vec<(usize, &FieldBinding)> = Vec::new();
    let mut counts: Vec<usize> = Vec::new();
    w.open(name);
    for (index, field) in binding.fields.iter().enumerate() {
        let slot = value.slot(index);
        match (field.kind, slot) {
            (FieldKind::Attribute, Some(Slot::Value(held))) => {
                if let Some(v) = held.get(0) {
                    w.attr(field.xml, &v.format());
                }
            }
            (FieldKind::Text, Some(Slot::Text(held))) => text = held.as_deref().unwrap_or(""),
            (FieldKind::Child | FieldKind::Choice, slot) => {
                children.push((index, field));
                counts.push(slot.map_or(0, |slot| slot.elements(field).count()));
            }
            _ => {}
        }
    }
    for a in &unknown.attrs {
        w.unknown_attr(a);
    }
    let childless = counts.iter().all(|&n| n == 0) && unknown.children.is_empty();
    if childless && text.is_empty() && unknown.whitespace.is_none() {
        w.close_empty();
        return;
    }
    w.close_start();
    w.text(text);
    if childless {
        w.text(unknown.whitespace.as_deref().unwrap_or(""));
    } else {
        assemble(w, &counts, unknown, |w, place, nth| {
            let (index, field) = children[place];
            let held = value.slot(index).and_then(|s| s.element(field, nth));
            if let Some((name, value_attr, held)) = held {
                held.write(name, value_attr, w);
            }
        });
    }
    w.end(name);
}

/// Adds to `out` what the schema requires and `value` or an element under it lacks.
pub(super) fn missing_required(value: &dyn Fields, binding: &TypeBinding, out: &mut Vec<String>) {
    for (index, field) in binding.fields.iter().enumerate() {
        let mut held = 0;
        match value.slot(index) {
            None | Some(Slot::Text(_)) => continue,
            Some(slot) => {
                for element in slot.elements(field) {
                    element.missing_required(out);
                    held += 1;
                }
            }
        }
        if field.required && held == 0 {
            out.push(match field.kind {
                FieldKind::Attribute => format!("{}@{}", binding.ct, field.xml),
                _ => format!("{}/{}", binding.ct, field.field),
            });
        }
    }
}

/// Calls `f` with the complex type and the undeclared content of `value` and of every element
/// under it, in document order.
pub(super) fn walk(
    value: &dyn Fields,
    binding: &TypeBinding,
    f: &mut dyn FnMut(&'static str, &Unknown),
) {
    f(binding.ct, value.unknown());
    for (index, field) in binding.fields.iter().enumerate() {
        if field.is_child()
            && let Some(slot) = value.slot(index)
        {
            for element in slot.elements(field) {
                element.walk(f);
            }
        }
    }
}
