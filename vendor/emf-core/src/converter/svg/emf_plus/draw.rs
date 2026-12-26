//! The drawing records of the EMF+ SVG player (MS-EMFPLUS 2.3.4).

use super::*;

impl State {
    // Drawing records (MS-EMFPLUS 2.3.4).

    /// Clear: the clip region painted with the colour.
    pub fn clear(
        &mut self,
        record: &EmfPlusClear,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        if self.dual {
            return vec![];
        }
        let node = paint::Paint::color(&record.color)
            .apply(Node::new("path").set("d", clip::infinite_data()), "fill");

        self.clipped(node, defs)
    }

    pub fn fill_rects(
        &mut self,
        record: &EmfPlusFillRects,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let mut nodes = vec![];
        for r in &record.rect_data {
            nodes.extend(self.fill(
                &Outline::rect(&rect_f(r)),
                &record.brush_id,
                "nonzero",
                defs,
            ));
        }

        nodes
    }

    pub fn draw_rects(
        &mut self,
        record: &EmfPlusDrawRects,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        if self.dual {
            return vec![];
        }
        let Some(pen) = self.pen(u32::from(record.object_id)) else {
            return vec![];
        };
        let mut nodes = vec![];
        for r in &record.rect_data {
            let r = self.inset_rect(&pen, rect_f(r));
            nodes.extend(self.stroke_with(&pen, &Outline::rect(&r), defs));
        }

        nodes
    }

    /// FillPolygon fills with the alternate (even-odd) rule, GDI+'s
    /// default fill mode, since the record carries none.
    pub fn fill_polygon(
        &mut self,
        record: &EmfPlusFillPolygon,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let outline = Outline::polyline(&points(&record.point_data), true);

        self.fill(&outline, &record.brush_id, "evenodd", defs)
    }

    pub fn draw_lines(
        &mut self,
        record: &EmfPlusDrawLines,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let outline =
            Outline::polyline(&points(&record.point_data), record.closed);

        self.stroke(&outline, u32::from(record.object_id), defs)
    }

    pub fn fill_ellipse(
        &mut self,
        record: &EmfPlusFillEllipse,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let outline = ellipse(&rect_f(&record.rect_data));

        self.fill(&outline, &record.brush_id, "nonzero", defs)
    }

    pub fn draw_ellipse(
        &mut self,
        record: &EmfPlusDrawEllipse,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        if self.dual {
            return vec![];
        }
        let Some(pen) = self.pen(u32::from(record.object_id)) else {
            return vec![];
        };
        let r = self.inset_rect(&pen, rect_f(&record.rect_data));

        self.stroke_with(&pen, &ellipse(&r), defs)
    }

    pub fn fill_pie(
        &mut self,
        record: &EmfPlusFillPie,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let outline = pie(
            &rect_f(&record.rect_data),
            f64::from(record.start_angle),
            f64::from(record.sweep_angle),
        );

        self.fill(&outline, &record.brush_id, "nonzero", defs)
    }

    pub fn draw_pie(
        &mut self,
        record: &EmfPlusDrawPie,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let outline = pie(
            &rect_f(&record.rect_data),
            f64::from(record.start_angle),
            f64::from(record.sweep_angle),
        );

        self.stroke(&outline, u32::from(record.object_id), defs)
    }

    pub fn draw_arc(
        &mut self,
        record: &EmfPlusDrawArc,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let mut outline = Outline::new();
        arc(
            &mut outline,
            &rect_f(&record.rect_data),
            f64::from(record.start_angle),
            f64::from(record.sweep_angle),
            true,
        );

        self.stroke(&outline, u32::from(record.object_id), defs)
    }

    /// FillPath fills with the alternate (even-odd) rule: an EmfPlusPath
    /// object does not carry the path's fill mode, and alternate is the
    /// GDI+ default.
    pub fn fill_path(
        &mut self,
        record: &EmfPlusFillPath,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        if self.dual {
            return vec![];
        }
        let Some(outline) = self.path(record.object_id) else {
            return vec![];
        };

        self.fill(&outline, &record.brush_id, "evenodd", defs)
    }

    pub fn draw_path(
        &mut self,
        record: &EmfPlusDrawPath,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        if self.dual {
            return vec![];
        }
        let Some(outline) = self.path(record.object_id) else {
            return vec![];
        };

        self.stroke(&outline, record.pen_id, defs)
    }

    pub fn draw_beziers(
        &mut self,
        record: &EmfPlusDrawBeziers,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let outline = beziers(&points(&record.point_data));

        self.stroke(&outline, u32::from(record.object_id), defs)
    }

    pub fn fill_closed_curve(
        &mut self,
        record: &EmfPlusFillClosedCurve,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let points = points(&record.point_data);
        let outline = cardinal_spline(
            &points,
            f64::from(record.tension),
            true,
            0,
            points.len(),
        );
        let rule = if record.winding { "nonzero" } else { "evenodd" };

        self.fill(&outline, &record.brush_id, rule, defs)
    }

    pub fn draw_closed_curve(
        &mut self,
        record: &EmfPlusDrawClosedCurve,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let points = points(&record.point_data);
        let outline = cardinal_spline(
            &points,
            f64::from(record.tension),
            true,
            0,
            points.len(),
        );

        self.stroke(&outline, u32::from(record.object_id), defs)
    }

    /// DrawCurve: `num_segments` spans of the cardinal spline from the
    /// point at `offset`, with tangents from every point of the record.
    pub fn draw_curve(
        &mut self,
        record: &EmfPlusDrawCurve,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let points = points(&record.point_data);
        let outline = cardinal_spline(
            &points,
            f64::from(record.tension),
            false,
            usize::try_from(record.offset).unwrap_or(usize::MAX),
            usize::try_from(record.num_segments).unwrap_or(usize::MAX),
        );

        self.stroke(&outline, u32::from(record.object_id), defs)
    }

    /// FillRegion: the region object filled with the brush, as the
    /// infinite region limited to that region and to the clip.
    pub fn fill_region(
        &mut self,
        record: &EmfPlusFillRegion,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        if self.dual {
            return vec![];
        }
        let device = self.device();
        let Some(Object::Region(region)) = self.object(record.object_id)
        else {
            info!(region_id = %record.object_id, "EMF+ region object is not defined");

            return vec![];
        };
        let region = Region::from_object(region, &device);
        let Some(brush) = self.brush(&record.brush_id) else {
            return vec![];
        };
        let Some(paint) = brush.paint(&device, defs) else {
            return vec![];
        };
        let area = clip::emit(&region, defs);
        let node = paint
            .apply(Node::new("path").set("d", clip::infinite_data()), "fill");
        let Some(node) = area.wrap(node) else {
            return vec![];
        };

        self.clipped(node, defs)
    }

    /// Resolves a DrawImage record against the tracked objects, or `None`
    /// when the image is unknown, its unit is unsupported, or EMF+
    /// drawing is suppressed for a Dual metafile.
    pub fn resolve_draw_image(
        &self,
        record: &EmfPlusDrawImage,
    ) -> Option<DrawImage<'_>> {
        if self.dual {
            return None;
        }

        let bitmap = self.image(record.object_id, record.src_unit)?;

        Some(DrawImage {
            href: &bitmap.href,
            image_width: bitmap.width,
            image_height: bitmap.height,
            source: record.src_rect,
            destination: record.rect_data.as_rect_f(),
        })
    }

    /// The stored bitmap `object_id` for a draw whose source rectangle
    /// is in `src_unit`; only pixel source rectangles are drawn.
    fn image(
        &self,
        object_id: u8,
        src_unit: UnitType,
    ) -> Option<&StoredBitmap> {
        if !self.used(object_id) {
            return None;
        }
        let bitmap = self.images.get(&object_id)?;

        if src_unit != UnitType::UnitTypePixel {
            info!(?src_unit, "EMF+ DrawImage source unit is not supported");

            return None;
        }

        Some(bitmap)
    }

    /// The nested viewport that shows the `source` rectangle of `bitmap`
    /// in the `destination` rectangle.
    fn image_viewport(
        bitmap: &StoredBitmap,
        source: &EmfPlusRectF,
        destination: &EmfPlusRectF,
    ) -> Node {
        let image = Node::new("image")
            .set("x", "0")
            .set("y", "0")
            .set("width", bitmap.width)
            .set("height", bitmap.height)
            .set("href", &bitmap.href);

        Node::new("svg")
            .set("x", destination.x)
            .set("y", destination.y)
            .set("width", destination.width)
            .set("height", destination.height)
            .set(
                "viewBox",
                format!(
                    "{} {} {} {}",
                    source.x, source.y, source.width, source.height,
                ),
            )
            .set("preserveAspectRatio", "none")
            .add(image)
    }

    /// `node`, drawn in world space, mapped to device space by `m`; the
    /// identity leaves it as it is.
    pub(super) fn placed(node: Node, m: &Matrix) -> Option<Node> {
        if !m.is_finite() {
            info!("EMF+ transform is not finite");

            return None;
        }
        if *m == Matrix::IDENTITY {
            return Some(node);
        }

        Some(Node::new("g").set("transform", m.to_svg()).add(node))
    }

    /// DrawImage: the source rectangle of the image in the destination
    /// rectangle, through the world-to-device matrix.
    pub fn draw_image(
        &mut self,
        record: &EmfPlusDrawImage,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let Some(draw) = self.resolve_draw_image(record) else {
            return vec![];
        };
        let bitmap = StoredBitmap {
            width: draw.image_width,
            height: draw.image_height,
            href: String::from(draw.href),
        };
        let viewport =
            Self::image_viewport(&bitmap, &draw.source, &draw.destination);
        let Some(node) = Self::placed(viewport, &self.device()) else {
            return vec![];
        };

        self.clipped(node, defs)
    }

    /// DrawImagePoints: the source rectangle mapped onto the
    /// parallelogram whose upper-left, upper-right and lower-left
    /// corners are the record's three points (MS-EMFPLUS 2.3.4.9).
    pub fn draw_image_points(
        &mut self,
        record: &EmfPlusDrawImagePoints,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        if self.dual {
            return vec![];
        }
        let corners = points(&record.point_data);
        let [p0, p1, p2] = corners.as_slice() else {
            info!(
                count = corners.len(),
                "EMF+ DrawImagePoints needs three points"
            );

            return vec![];
        };
        let Some(bitmap) = self.image(record.object_id, record.src_unit) else {
            return vec![];
        };
        // The unit square onto the parallelogram.
        let affine = Matrix {
            m11: p1.x - p0.x,
            m12: p1.y - p0.y,
            m21: p2.x - p0.x,
            m22: p2.y - p0.y,
            dx: p0.x,
            dy: p0.y,
        };
        let unit = EmfPlusRectF { x: 0.0, y: 0.0, width: 1.0, height: 1.0 };
        let viewport = Self::image_viewport(bitmap, &record.src_rect, &unit);
        let Some(node) = Self::placed(viewport, &affine.then(&self.device()))
        else {
            return vec![];
        };

        self.clipped(node, defs)
    }
}
