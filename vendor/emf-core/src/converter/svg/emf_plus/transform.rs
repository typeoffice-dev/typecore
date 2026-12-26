//! The transform, state and clipping records of the EMF+ SVG player
//! (MS-EMFPLUS 2.3.9, 2.3.7 and 2.3.1).

use super::*;

impl State {
    // Transform records (MS-EMFPLUS 2.3.9).

    /// Applies `m` to the world transform: after it when `append`, else
    /// before it (GDI+'s MatrixOrderAppend and MatrixOrderPrepend). A
    /// matrix that is not finite is skipped.
    fn multiply(&mut self, m: Matrix, append: bool) {
        if !m.is_finite() {
            info!("EMF+ world transform is not finite");

            return;
        }
        let world = &self.graphics.world;
        self.graphics.world =
            if append { world.then(&m) } else { m.then(world) };
    }

    pub fn set_world_transform(
        &mut self,
        record: &EmfPlusSetWorldTransform,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let m = Matrix::from(&record.matrix_data);
        if m.is_finite() {
            self.graphics.world = m;
        } else {
            info!("EMF+ world transform is not finite");
        }

        vec![]
    }

    pub fn reset_world_transform(
        &mut self,
        _record: &EmfPlusResetWorldTransform,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        self.graphics.world = Matrix::IDENTITY;

        vec![]
    }

    pub fn multiply_world_transform(
        &mut self,
        record: &EmfPlusMultiplyWorldTransform,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        self.multiply(Matrix::from(&record.matrix_data), record.post_multiply);

        vec![]
    }

    pub fn translate_world_transform(
        &mut self,
        record: &EmfPlusTranslateWorldTransform,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        self.multiply(
            Matrix::translate(f64::from(record.dx), f64::from(record.dy)),
            record.post_multiply,
        );

        vec![]
    }

    pub fn scale_world_transform(
        &mut self,
        record: &EmfPlusScaleWorldTransform,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        self.multiply(
            Matrix::scale(f64::from(record.sx), f64::from(record.sy)),
            record.post_multiply,
        );

        vec![]
    }

    pub fn rotate_world_transform(
        &mut self,
        record: &EmfPlusRotateWorldTransform,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        self.multiply(
            Matrix::rotate(f64::from(record.angle)),
            record.post_multiply,
        );

        vec![]
    }

    pub fn set_page_transform(
        &mut self,
        record: &EmfPlusSetPageTransform,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let scale = f64::from(record.page_scale);
        if scale.is_finite() && scale > 0.0 {
            self.graphics.page_unit = record.page_unit;
            self.graphics.page_scale = scale;
        } else {
            info!(%scale, "EMF+ page scale is not a positive number");
        }

        vec![]
    }

    // State records (MS-EMFPLUS 2.3.7).

    fn push_state(&mut self, index: u32) {
        let weight = size_of::<Graphics>() + self.graphics.clip.weight();
        if !self.work.take(weight) {
            return;
        }
        self.stack.push((index, self.graphics.clone()));
    }

    /// Brings back the state pushed under `index`, dropping it and every
    /// state pushed after it.
    fn pop_state(&mut self, index: u32) {
        let at = self.stack.iter().rposition(|(i, _)| *i == index);
        // An index that was not saved is looked for in all of them.
        if at.is_none() {
            self.work.take(self.stack.len());
        }
        let Some(at) = at else {
            info!(%index, "EMF+ state index was not saved");

            return;
        };
        self.stack.truncate(at + 1);
        if let Some((_, graphics)) = self.stack.pop() {
            self.graphics = graphics;
            self.written_clip = None;
        }
    }

    /// The fresh state inside a container whose own transform is
    /// `container`: identity world transform, the default page, and the
    /// enclosing clip.
    fn enter_container(&mut self, container: Matrix) {
        let clip = self.graphics.clip.clone();
        self.graphics = Graphics { container, clip, ..Graphics::default() };
    }

    pub fn save(
        &mut self,
        record: &EmfPlusSave,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        self.push_state(record.stack_index);

        vec![]
    }

    pub fn restore(
        &mut self,
        record: &EmfPlusRestore,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        self.pop_state(record.stack_index);

        vec![]
    }

    /// BeginContainer: inside the container, the source rectangle maps
    /// onto the destination rectangle, which is given in the record's
    /// page unit in the enclosing world space.
    pub fn begin_container(
        &mut self,
        record: &EmfPlusBeginContainer,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let (src, dst) = (&record.src_rect, &record.dest_rect);
        let sx = f64::from(dst.width) / f64::from(src.width);
        let sy = f64::from(dst.height) / f64::from(src.height);
        let map = Matrix::translate(-f64::from(src.x), -f64::from(src.y))
            .then(&Matrix::scale(sx, sy))
            .then(&Matrix::translate(f64::from(dst.x), f64::from(dst.y)));
        // The destination's unit relative to the enclosing page unit.
        let (ux, uy) = self.unit_factor(record.page_unit);
        let (px, py) = self.unit_factor(self.graphics.page_unit);
        let page_scale = self.graphics.page_scale;
        let units =
            Matrix::scale(ux / (px * page_scale), uy / (py * page_scale));
        let container = map.then(&units).then(&self.device());

        self.push_state(record.stack_index);
        if container.is_finite() {
            self.enter_container(container);
        } else {
            info!("EMF+ container transform is not finite");
            self.enter_container(self.device());
        }

        vec![]
    }

    pub fn begin_container_no_params(
        &mut self,
        record: &EmfPlusBeginContainerNoParams,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let container = self.device();
        self.push_state(record.stack_index);
        self.enter_container(container);

        vec![]
    }

    pub fn end_container(
        &mut self,
        record: &EmfPlusEndContainer,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        self.pop_state(record.stack_index);

        vec![]
    }

    // Clipping records (MS-EMFPLUS 2.3.1).

    fn combine_clip(
        &mut self,
        mode: CombineMode,
        region: Region,
        defs: &mut Vec<Node>,
    ) {
        let current =
            core::mem::replace(&mut self.graphics.clip, Region::Infinite);
        self.set_clip(current.combine(mode, region, defs));
    }

    pub fn reset_clip(
        &mut self,
        _record: &EmfPlusResetClip,
        _defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        self.set_clip(Region::Infinite);

        vec![]
    }

    pub fn set_clip_rect(
        &mut self,
        record: &EmfPlusSetClipRect,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let outline =
            Outline::rect(&record.clip_rect).transform(&self.device());
        self.combine_clip(record.combine_mode, Region::Outline(outline), defs);

        vec![]
    }

    pub fn set_clip_path(
        &mut self,
        record: &EmfPlusSetClipPath,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let Some(outline) = self.path(record.object_id) else {
            return vec![];
        };
        let outline = outline.transform(&self.device());
        self.combine_clip(record.combine_mode, Region::Outline(outline), defs);

        vec![]
    }

    pub fn set_clip_region(
        &mut self,
        record: &EmfPlusSetClipRegion,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let Some(Object::Region(region)) = self.object(record.object_id)
        else {
            info!(region_id = %record.object_id, "EMF+ region object is not defined");

            return vec![];
        };
        let region = Region::from_object(region, &self.device());
        self.combine_clip(record.combine_mode, region, defs);

        vec![]
    }

    /// OffsetClip: the clip moved by a world-space offset.
    pub fn offset_clip(
        &mut self,
        record: &EmfPlusOffsetClip,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let (dx, dy) = self
            .device()
            .apply_vector(f64::from(record.dx), f64::from(record.dy));
        if !dx.is_finite() || !dy.is_finite() {
            info!("EMF+ clip offset is not finite");

            return vec![];
        }
        let moved = self.graphics.clip.offset(dx, dy, defs);
        self.set_clip(moved);

        vec![]
    }
}
