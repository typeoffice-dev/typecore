//! A value a drawing's inheritance gives, with the stage and node that set it.

/// A value and where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied<'a, T> {
    pub value: T,
    pub source: Source<'a>,
}

impl<'a, T> Applied<'a, T> {
    pub fn new(value: T, source: Source<'a>) -> Self {
        Applied { value, source }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Applied<'a, U> {
        Applied {
            value: f(self.value),
            source: self.source,
        }
    }
}

/// The node and stage that set an effective value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source<'a> {
    /// The node itself: the paragraph's `a:pPr`, the run's `a:rPr`, the shape's own
    /// `a:bodyPr` or `a:xfrm`.
    Own,
    /// The shape's own list style (`a:lstStyle` in its text body).
    ListStyle,
    /// The shape's `p:style` font reference (`a:fontRef`).
    FontRef,
    /// An enclosing group's `p:grpSpPr`, which a node's `a:grpFill` names.
    Group,
    /// The table style's cell text style (`a:tcTxStyle`) of the region the cell is in.
    TableStyle,
    /// A stage of the product's inheritance: in a presentation the paired placeholder of
    /// a layout or a master, a master's text style, or the presentation's default text
    /// style.
    Inherited(Origin<'a>),
    /// A format of the theme of the master with this key, through a `p:style` or
    /// `p:bgRef` reference.
    Theme(&'a str),
    /// Nothing in the chain states it; the value is a rule's.
    Default(DefaultRule),
}

/// A stage of a product's inheritance and the build unit or style it was stated in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin<'a> {
    /// The stage, as a stable identifier the screens localize.
    pub stage: &'static str,
    /// The key of the build unit or style it was stated in; `None` for a stage stated once
    /// per document (the presentation's default text style).
    pub key: Option<&'a str>,
}

/// Why a value nothing states is what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultRule {
    /// The schema's default for the attribute.
    Schema,
    /// A value PowerPoint uses where the chain states none, measured and named at the
    /// place that applies it.
    Measured,
}
