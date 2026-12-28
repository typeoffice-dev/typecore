//! References from one part to a file, another part or an address: the relationship a part
//! lists with the ID its XML uses. The kinds and targets every document relates by are shared;
//! a product relates its own parts by [`RelKind::Product`] and [`RelTarget::Product`].

/// A reference from one part to a file, another part or an address.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Relationship {
    /// The ID the referring part's XML uses (`r:embed="rIdA1"`).
    pub id: String,
    pub kind: RelKind,
    pub target: RelTarget,
}

/// What a relationship is for; it sets the relationship type the package records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RelKind {
    Image,
    /// An HD Photo picture (`a14:imgLayer`, MS-ODRAWXML 2.1.4), the layer PowerPoint's
    /// artistic effects are applied to.
    HdPhoto,
    Hyperlink,
    Video,
    Audio,
    /// The `p14:media` reference PowerPoint 2010 adds to a video or audio.
    Media,
    OleObject,
    Package,
    Font,
    Model3D,
    Chart,
    /// An extended chart part.
    ExtendedChart,
    DiagramData,
    DiagramLayout,
    DiagramStyle,
    DiagramColors,
    /// Customer data (`p:custData` in a presentation): an XML file of the document.
    CustomXml,
    /// An ActiveX control's persisted properties.
    Control,
    /// An ink content part (`p:contentPart`, `a14:contentPart`, `cdr14:contentPart`): an
    /// InkML file of the document.
    Ink,
    /// An ink content part related by the `inkXml` relationship type instead of the
    /// custom XML one: an InkML file of the document, which PowerPoint keeps and draws as
    /// nothing (`testing/powerpoint-probes/ink-relationship`).
    InkXml,
    /// A media caption track (`p173:track`): a WebVTT file of the document, or an address.
    Track,
    /// The printer settings PowerPoint keeps for the presentation.
    PrinterSettings,
    /// A theme variant (`thm15:themeVariant`): a theme manager file of the document
    /// (`a:themeManager`), related from the theme variant manager as an office document, the
    /// way PowerPoint's own theme files relate each variant.
    ThemeVariant,
    /// A kind a product relates its own parts by, as the relationship type it writes.
    Product(&'static str),
}

/// What a relationship points at.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelTarget {
    /// A file of the document, by its path; its bytes are in the document's assets.
    Asset(String),
    /// An address outside the package.
    External(String),
    /// A chart part, by index into the document's charts.
    Chart(usize),
    /// An extended chart part, by index into the document's extended charts.
    ExtendedChart(usize),
    /// The workbook of the chart part that holds the relationship.
    Workbook,
    /// A diagram's data, layout, style or colors part, by index into the document's diagrams.
    Diagram(usize),
    /// A target inside the package written as given, such as a fragment of the part
    /// itself (`#anchor`).
    Internal(String),
    /// A part of the product's own, by the key the product gives it.
    Product(ProductTarget),
}

/// The longest address a link goes to, in bytes: it is held again for every run and every shape
/// that names its relationship. Browsers take some two thousand characters.
pub const MOST_ADDRESS_BYTES: usize = 8 << 10;

impl RelTarget {
    /// The address or the path a link to this target goes to; `None` for a target that is a part
    /// of the document, and for an address longer than [`MOST_ADDRESS_BYTES`].
    #[must_use]
    pub fn address(&self) -> Option<&str> {
        match self {
            Self::Asset(at) | Self::External(at) | Self::Internal(at) => Some(at.as_str()),
            Self::Chart(_)
            | Self::ExtendedChart(_)
            | Self::Workbook
            | Self::Diagram(_)
            | Self::Product(_) => None,
        }
        .filter(|at| at.len() <= MOST_ADDRESS_BYTES)
    }
}

/// The key of a product's own part a relationship points at.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProductTarget {
    /// A build unit, by key (a presentation's slide).
    Unit(String),
    /// A part, by index into the product's list of it (a presentation's tag lists).
    Part(usize),
}
