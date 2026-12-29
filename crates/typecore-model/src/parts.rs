//! The DrawingML parts a document holds beside its own: charts with their workbooks, style
//! and colour parts and user shapes, extended charts, and SmartArt diagrams with their
//! drawings. A document refers to them by index from a relationship
//! (`RelTarget::Chart`, `RelTarget::ExtendedChart`, `RelTarget::Diagram`).

use std::collections::BTreeMap;

use typecore_ooxml::value::XsdDouble;

use crate::relationship::Relationship;
use crate::schema::{a, c, cdr, cs, cx, dgm, dsp};

/// A chart part, the workbook that holds its data, and the parts beside it: its chart
/// style and chart colors parts and the drawing of its user shapes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chart {
    pub chart: c::ChartSpace,
    /// What the chart part refers to besides its style, colors and user shapes parts: its
    /// embedded workbook (`RelKind::Package` to a `RelTarget::Workbook`), pictures in
    /// its fills.
    pub rels: Vec<Relationship>,
    /// The embedded workbook, when the chart has one.
    pub workbook: Option<Workbook>,
    /// `cs:chartStyle`: the formatting PowerPoint gives the chart's elements when it
    /// restyles them. The chart part states what it draws; this part is kept for editing.
    pub style: Option<cs::ChartStyle>,
    /// `cs:colorStyle`: the colors the chart style's placeholder colors resolve to.
    pub colors: Option<cs::ColorStyle>,
    /// The drawing part `c:userShapes` names: shapes drawn over the chart. The package
    /// writer relates it from the chart part and names that relationship in the chart's
    /// `c:userShapes`, which it writes exactly when this is set, so the chart part here
    /// never carries `c:userShapes`.
    pub user_shapes: Option<ChartDrawing>,
    /// `a:themeOverride`: the colors, fonts and formats the chart takes in place of the
    /// theme of the slide that shows it, as PowerPoint keeps for a chart pasted from another
    /// deck. The package writer writes it as a part the chart part relates.
    pub theme_override: Option<a::BaseStylesOverride>,
}

/// A chart's user shapes part (`c:userShapes`, a chart drawing part of `cdr` anchors).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChartDrawing {
    pub drawing: cdr::Drawing,
    /// What the drawing part refers to: pictures in its shapes and fills.
    pub rels: Vec<Relationship>,
}

/// An extended chart part with its chart style and chart colors parts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtendedChart {
    pub chart: cx::ChartSpace,
    /// `cs:chartStyle`: the formatting the chart's elements take.
    pub style: Option<cs::ChartStyle>,
    /// `cs:colorStyle`: the colors the chart style's placeholder colors resolve to.
    pub colors: Option<cs::ColorStyle>,
    /// What the chart part refers to besides its style and colors: its embedded
    /// workbook (`RelKind::Package` to a file of the deck), pictures in its fills.
    pub rels: Vec<Relationship>,
}

/// A chart's embedded workbook: cells the package writer turns into a spreadsheet, or a
/// spreadsheet kept as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Workbook {
    Cells(Vec<Sheet>),
    Package(Vec<u8>),
}

/// One worksheet: its name and its cells, by zero-based row and column.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sheet {
    pub name: String,
    pub cells: BTreeMap<(u32, u32), CellValue>,
}

/// A cell's value. Equality is total: a number equals another when both are `NaN` or
/// their bits are equal ([`XsdDouble`]), so a workbook read from a chart cache that
/// states `NaN` equals itself.
#[derive(Debug, Clone)]
pub enum CellValue {
    Number(f64),
    Text(String),
}

impl PartialEq for CellValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (CellValue::Number(a), CellValue::Number(b)) => {
                XsdDouble::from(*a) == XsdDouble::from(*b)
            }
            (CellValue::Text(a), CellValue::Text(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for CellValue {}

/// A SmartArt diagram: its data, layout, quick style and colors parts, and the drawing
/// its layout makes of it.
///
/// The drawing is the cache a viewer draws (PowerPoint redraws it from the definitions).
/// One read from a package is kept as read; one an authored SmartArt lacks is made by
/// the layout pass. The package writer relates it from the slide that shows the diagram
/// and names that relationship in the data model (`dsp:dataModelExt`), so the data model
/// here never carries that extension.
///
/// A definition is `None` where the package lacks its part. The data model names each by an
/// identifier (`loTypeId`, `qsTypeId`, `csTypeId`), by which an application takes the definition
/// from its own, as PowerPoint does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diagram {
    pub data: dgm::DataModelRoot,
    pub layout: Option<dgm::DiagramDefinition>,
    pub style: Option<dgm::StyleDefinition>,
    pub colors: Option<dgm::ColorTransform>,
    /// What the data part refers to: pictures in its points' fills and `dgm:spPr` blips.
    pub data_rels: Vec<Relationship>,
    pub drawing: Option<dsp::Drawing>,
    /// What the drawing part refers to: the pictures its shapes draw.
    pub drawing_rels: Vec<Relationship>,
}
