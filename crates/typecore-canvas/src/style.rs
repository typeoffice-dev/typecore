//! How edit mode's overlay is drawn: its colours, stroke widths, handle size and shape, and
//! whether the canvas paints it at all. A host with an interface of its own (an embedding app)
//! gives its own values, or takes only the overlay's geometry ([`OverlayStyle::painted`] false,
//! read from `CanvasOutput::overlay`) and draws it itself. The default is the look the
//! viewer and the editor draw.

use egui::Color32;

/// How a handle is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleShape {
    /// Resize handles square, rotation and connector-end handles round, adjust handles round:
    /// the default.
    Mixed,
    /// Every handle a square.
    Square,
    /// Every handle a circle.
    Round,
}

/// The colours, widths and sizes edit mode's overlay is drawn with (`Overlay`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayStyle {
    /// Whether the canvas paints the overlay; without, it only hands back its geometry in
    /// `CanvasOutput::overlay`.
    pub painted: bool,
    /// The selection's boxes, the words' frame, handle outlines, a drag's marks.
    pub accent: Color32,
    /// The outline of elements wholly off the page, adjust handles' outlines.
    pub muted: Color32,
    /// The caret and an input method's composition underline.
    pub ink: Color32,
    /// The cells a drop would take where another item stands.
    pub taken: Color32,
    /// The fill of resize, rotation and connector-end handles.
    pub handle_fill: Color32,
    /// The fill of adjust handles.
    pub adjust_fill: Color32,
    /// The fill and the edge of a connector's end glued to a connection site, and of the sites a
    /// connector's end can take, drawn see-through by `site_alpha` (0 clear to 255 opaque).
    pub site_fill: Color32,
    pub site_edge: Color32,
    pub site_alpha: u8,
    /// How see-through the moved pictures of a drag are drawn (0 clear to 255 opaque).
    pub ghost_alpha: u8,
    /// How strongly the accent fills the selected words, a marquee and free cells (0 to 1).
    pub selection_fill: f32,
    pub marquee_fill: f32,
    pub cells_fill: f32,
    /// Outlines, handle outlines, a connector and a dragged adjust outline.
    pub stroke: f32,
    /// The frame of the words being edited and of the cells a drop would take.
    pub frame_stroke: f32,
    /// The insertion line of a drop and the clause an input method converts.
    pub strong_stroke: f32,
    /// The length of a dash and of the gap after it, in screen points.
    pub dash: (f32, f32),
    /// The side of a handle, in screen points; presses take a handle within
    /// `HANDLE_REACH` of its centre or its edge, whichever reaches farther.
    pub handle_size: f32,
    pub handle_shape: HandleShape,
    /// The radius of a connection site, in screen points.
    pub site_radius: f32,
    /// The colours linked text is marked with: a document variable's, a data read's and a
    /// computed value's (components-ui.md 「연결된 글자 표시」, the value chips' colours).
    pub linked_variable: Color32,
    pub linked_data: Color32,
    pub linked_computed: Color32,
    /// The outline and the label of a run a build changed with no edit of its words
    /// (special-features.md 「바뀐 내용 보기」, the colour of 「바뀜」).
    pub changed: Color32,
    /// The sides of the cells of the table selected on which no line is drawn.
    pub cell_side: Color32,
    /// The path of the element whose points are edited, the fill of its vertices and the outline of
    /// their handles, and the line from a vertex to each of its handles.
    pub point_path: Color32,
    pub point_fill: Color32,
    pub point_handle: Color32,
    /// The smart guides drawn while a move is dragged.
    pub smart_guide: Color32,
    /// The tip beside the pointer while an element is moved, resized or turned: its fill, its
    /// edge and its words ([`crate::drag_tip`]).
    pub tip_fill: Color32,
    pub tip_edge: Color32,
    pub tip_text: Color32,
    /// The smaller words under the first line of a tip and of what a command would change.
    pub tip_note: Color32,
    /// The fill of the tip of a drag something holds back, or whose release leaves a layout short
    /// of room.
    pub tip_warn: Color32,
    /// What lies over an element where it stands now while a command that would move it is
    /// shown.
    pub veil: Color32,
    /// How strongly a link's colour tints its text (0 to 1).
    pub linked_fill: f32,
    /// The frames around layouts, their name tags and the bands of a layout's gaps
    /// ([`crate::layout_marks`]).
    pub layout: Color32,
    /// A gap's value, and the box it stands in where its band has no room for it.
    pub layout_value: Color32,
    pub layout_value_fill: Color32,
    pub layout_value_edge: Color32,
    /// How strongly the colour of a layout fills the band of a gap (0 to 1).
    pub layout_fill: f32,
    /// How strongly a layout around the one that holds the element is drawn (0 to 1).
    pub layout_outer: f32,
    /// Crop mode's marks ([`crate::crop_marks`]): the fill of a crop handle, the line of the
    /// picture's edge, and the line outside both that parts them from the picture.
    pub crop_handle: Color32,
    pub crop_edge: Color32,
    pub crop_halo: Color32,
    /// The label under an item its layout has no room for at its written length
    /// ([`crate::room_marks`]): its fill, its edge and its words.
    pub room_shrunk_fill: Color32,
    pub room_shrunk_edge: Color32,
    pub room_shrunk_text: Color32,
    /// What the items of a layout cover past its end, and how strongly the area is filled
    /// (0 to 1).
    pub room_past: Color32,
    pub room_past_fill: f32,
}

impl Default for OverlayStyle {
    fn default() -> Self {
        OverlayStyle {
            painted: true,
            accent: Color32::from_rgb(0x1a, 0x73, 0xe8),
            muted: Color32::from_gray(0x80),
            ink: Color32::from_gray(0x10),
            taken: Color32::from_rgb(0xf5, 0x7c, 0x00),
            handle_fill: Color32::WHITE,
            adjust_fill: Color32::from_rgb(0xff, 0xd5, 0x00),
            // PowerPoint 16.114's connection sites and glued ends (measured).
            site_fill: Color32::from_rgb(0xcd, 0xed, 0x98),
            site_edge: Color32::from_rgb(0x57, 0x68, 0x4b),
            site_alpha: 0x99,
            ghost_alpha: 0xb0,
            selection_fill: 0.3,
            marquee_fill: 0.12,
            cells_fill: 0.25,
            stroke: 1.0,
            frame_stroke: 1.5,
            strong_stroke: 2.0,
            dash: (4.0, 3.0),
            handle_size: 7.0,
            handle_shape: HandleShape::Mixed,
            site_radius: 4.0,
            linked_variable: Color32::from_rgb(0x6d, 0x28, 0xd9),
            linked_data: Color32::from_rgb(0x15, 0x80, 0x3d),
            linked_computed: Color32::from_rgb(0x6b, 0x6b, 0x6b),
            changed: Color32::from_rgb(0xb4, 0x53, 0x09),
            // PowerPoint 16.114's gridlines of a table (measured over white and over the fill of
            // cells chosen).
            cell_side: Color32::from_rgb(0xf3, 0xf6, 0xfc),
            point_path: Color32::from_rgb(0xff, 0x00, 0x00),
            point_fill: Color32::BLACK,
            point_handle: Color32::from_rgb(0x00, 0x00, 0xff),
            // PowerPoint 16.114 drew them this colour over white, dashed 4 on and 3 off
            // (measured).
            smart_guide: Color32::from_rgb(0xc8, 0x91, 0x82),
            // PowerPoint 16.114's drag tip (measured).
            tip_fill: Color32::from_gray(0x23),
            tip_edge: Color32::from_gray(0x4f),
            tip_text: Color32::WHITE,
            tip_note: Color32::from_rgb(0xcb, 0xd5, 0xe1),
            tip_warn: Color32::from_rgb(0x8a, 0x5a, 0x00),
            veil: Color32::from_white_alpha(0xa6),
            linked_fill: 0.14,
            layout: Color32::from_rgb(0xd4, 0x56, 0x9b),
            layout_value: Color32::from_rgb(0xb0, 0x30, 0x6f),
            layout_value_fill: Color32::from_rgb(0xfd, 0xf0, 0xf6),
            layout_value_edge: Color32::from_rgb(0xe8, 0xa3, 0xc6),
            layout_fill: 0.18,
            layout_outer: 0.7,
            // PowerPoint 16.114's crop mode (measured).
            crop_handle: Color32::BLACK,
            crop_edge: Color32::from_gray(0x60),
            crop_halo: Color32::WHITE,
            room_shrunk_fill: Color32::from_rgb(0xff, 0xe3, 0x8a),
            room_shrunk_edge: Color32::from_rgb(0xd9, 0xa4, 0x00),
            room_shrunk_text: Color32::from_rgb(0x5a, 0x43, 0x00),
            room_past: Color32::from_rgb(0xc4, 0x2b, 0x1c),
            room_past_fill: 0.08,
        }
    }
}
