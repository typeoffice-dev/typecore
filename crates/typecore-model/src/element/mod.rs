//! What the drawers and the format model read of one drawing element: a view of references
//! into the product's element, built once per element and read by value. A product makes the
//! views of its own elements.

use std::any::Any;

use crate::schema::a;

/// What kind of element a view or an edit record is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementKind {
    Shape,
    Connector,
    Picture,
    /// A graphic frame: a table, a chart, a diagram, an OLE object or a frame of content the
    /// renderer draws from its stored picture.
    Frame,
    Group,
}

/// What a graphic frame holds, told apart by what a person edits in it: the words and the lines
/// of a table, the data of a chart, the items of a diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FrameContent {
    /// A table (`a:tbl`).
    Table,
    /// A chart (`c:chart`).
    Chart,
    /// An extended chart (`cx:chart`): a waterfall, a treemap, a histogram and their kin.
    ExtendedChart,
    /// A diagram (`dgm:relIds`).
    Diagram,
    /// Anything else: an OLE object, a 3D model, a locked canvas, content kept as written.
    Other,
}

impl FrameContent {
    /// What the frame of `graphic` holds: the first of its content that is told apart here,
    /// whatever its `uri` says.
    #[must_use]
    pub fn of(graphic: Option<&a::GraphicalObject>) -> FrameContent {
        graphic
            .and_then(|g| g.graphic_data.as_deref())
            .into_iter()
            .flat_map(|d| &d.content)
            .find_map(|c| match c {
                a::GraphicalObjectDataContentChoice::Tbl(_) => Some(FrameContent::Table),
                a::GraphicalObjectDataContentChoice::Chart(_) => Some(FrameContent::Chart),
                a::GraphicalObjectDataContentChoice::ChartEx(_) => {
                    Some(FrameContent::ExtendedChart)
                }
                a::GraphicalObjectDataContentChoice::RelIds(_) => Some(FrameContent::Diagram),
                _ => None,
            })
            .unwrap_or(FrameContent::Other)
    }
}

/// Every lock flag of DrawingML's locking types, false where the element states none. A
/// flag a locking type does not declare (`noCrop` on a shape, `noUngrp` on a picture) stays
/// false for that element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Locks {
    pub no_grp: bool,
    pub no_ungrp: bool,
    pub no_select: bool,
    pub no_rot: bool,
    pub no_change_aspect: bool,
    pub no_move: bool,
    pub no_resize: bool,
    pub no_edit_points: bool,
    pub no_adjust_handles: bool,
    pub no_change_arrowheads: bool,
    pub no_change_shape_type: bool,
    pub no_text_edit: bool,
    pub no_crop: bool,
    pub no_drilldown: bool,
}

fn on(flag: Option<bool>) -> bool {
    flag == Some(true)
}

impl From<&a::ShapeLocking> for Locks {
    fn from(l: &a::ShapeLocking) -> Self {
        Locks {
            no_grp: on(l.no_grp),
            no_select: on(l.no_select),
            no_rot: on(l.no_rot),
            no_change_aspect: on(l.no_change_aspect),
            no_move: on(l.no_move),
            no_resize: on(l.no_resize),
            no_edit_points: on(l.no_edit_points),
            no_adjust_handles: on(l.no_adjust_handles),
            no_change_arrowheads: on(l.no_change_arrowheads),
            no_change_shape_type: on(l.no_change_shape_type),
            no_text_edit: on(l.no_text_edit),
            ..Locks::default()
        }
    }
}

impl From<&a::ConnectorLocking> for Locks {
    fn from(l: &a::ConnectorLocking) -> Self {
        Locks {
            no_grp: on(l.no_grp),
            no_select: on(l.no_select),
            no_rot: on(l.no_rot),
            no_change_aspect: on(l.no_change_aspect),
            no_move: on(l.no_move),
            no_resize: on(l.no_resize),
            no_edit_points: on(l.no_edit_points),
            no_adjust_handles: on(l.no_adjust_handles),
            no_change_arrowheads: on(l.no_change_arrowheads),
            no_change_shape_type: on(l.no_change_shape_type),
            ..Locks::default()
        }
    }
}

impl From<&a::PictureLocking> for Locks {
    fn from(l: &a::PictureLocking) -> Self {
        Locks {
            no_grp: on(l.no_grp),
            no_select: on(l.no_select),
            no_rot: on(l.no_rot),
            no_change_aspect: on(l.no_change_aspect),
            no_move: on(l.no_move),
            no_resize: on(l.no_resize),
            no_edit_points: on(l.no_edit_points),
            no_adjust_handles: on(l.no_adjust_handles),
            no_change_arrowheads: on(l.no_change_arrowheads),
            no_change_shape_type: on(l.no_change_shape_type),
            no_crop: on(l.no_crop),
            ..Locks::default()
        }
    }
}

impl From<&a::GraphicalObjectFrameLocking> for Locks {
    fn from(l: &a::GraphicalObjectFrameLocking) -> Self {
        Locks {
            no_grp: on(l.no_grp),
            no_drilldown: on(l.no_drilldown),
            no_select: on(l.no_select),
            no_change_aspect: on(l.no_change_aspect),
            no_move: on(l.no_move),
            no_resize: on(l.no_resize),
            ..Locks::default()
        }
    }
}

impl From<&a::GroupLocking> for Locks {
    fn from(l: &a::GroupLocking) -> Self {
        Locks {
            no_grp: on(l.no_grp),
            no_ungrp: on(l.no_ungrp),
            no_select: on(l.no_select),
            no_rot: on(l.no_rot),
            no_change_aspect: on(l.no_change_aspect),
            no_move: on(l.no_move),
            no_resize: on(l.no_resize),
            ..Locks::default()
        }
    }
}

/// The non-visual properties of an element: `p:cNvPr` in a presentation.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NonVisual<'a> {
    pub id: Option<i64>,
    pub name: Option<&'a str>,
    pub description: Option<&'a str>,
    pub title: Option<&'a str>,
    pub hidden: bool,
    /// Marked decorative: `adec:decorative val="1"` in the properties' extension list.
    pub decorative: bool,
    pub click: Option<&'a a::Hyperlink>,
    pub hover: Option<&'a a::Hyperlink>,
}

impl<'a> NonVisual<'a> {
    /// The non-visual properties `c_nv_pr` states; all unset for an element stating none.
    pub fn of(c_nv_pr: Option<&'a a::NonVisualDrawingProps>) -> Self {
        let Some(c) = c_nv_pr else {
            return NonVisual::default();
        };
        let decorative = c.ext_lst.as_deref().is_some_and(|list| {
            list.ext
                .iter()
                .filter_map(|e| e.decorative.as_deref())
                .any(|d| d.val == Some(true))
        });
        NonVisual {
            id: c.id,
            name: c.name.as_deref(),
            description: c.descr.as_deref(),
            title: c.title.as_deref(),
            hidden: c.hidden == Some(true),
            decorative,
            click: c.hlink_click.as_deref(),
            hover: c.hlink_hover.as_deref(),
        }
    }
}

/// The frame an element states of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OwnFrame<'a> {
    /// `a:xfrm` of a shape, a picture, a connector, a graphic frame or ink.
    Transform(&'a a::Transform2D),
    /// `a:xfrm` of a group, with its child space.
    Group(&'a a::GroupTransform2D),
}

/// Where an element's text is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ElementText<'a> {
    None,
    /// DrawingML text (`a:txBody`), which the shared text drawer lays out.
    Drawing(&'a a::TextBody),
}

/// The shapes a connector's ends are attached to (`a:stCxn`, `a:endCxn`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Connection<'a> {
    pub start: Option<&'a a::Connection>,
    pub end: Option<&'a a::Connection>,
}

/// What the drawers and the format model read of one element.
#[derive(Debug, Clone, Copy)]
pub struct ElementView<'a> {
    pub kind: ElementKind,
    pub non_visual: NonVisual<'a>,
    pub locks: Locks,
    pub frame: Option<OwnFrame<'a>>,
    pub properties: Option<&'a a::ShapeProperties>,
    pub group_properties: Option<&'a a::GroupShapeProperties>,
    pub style: Option<&'a a::ShapeStyle>,
    pub picture: Option<&'a a::BlipFillProperties>,
    pub graphic: Option<&'a a::GraphicalObject>,
    pub connection: Option<Connection<'a>>,
    pub text: ElementText<'a>,
    /// The product's own element (`p::Shape`), which only the product reads back: a
    /// presentation finds a placeholder's `p:ph` through it.
    pub product: &'a (dyn Any + Send + Sync),
}

impl<'a> ElementView<'a> {
    /// The product's element, when it is a `T`.
    pub fn product<T: Any>(&self) -> Option<&'a T> {
        self.product.downcast_ref::<T>()
    }
}
