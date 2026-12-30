//! The document: items written in order, the definitions they name
//! gathered in one `<defs>` ahead of them.
//!
//! Ids are minted from one counter per document in the order items are
//! written, so the same list always gives the same ids.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::Arc;

use typecore_draw::{
    Affine, Compose, Coverage, DisplayList, FillRule, GlyphRun, Group, ImageData, Item, Link,
    MaskKind, PathEl, PathItem, Picture, Surface, Warp,
};
use typecore_font::FontFace;
use typecore_image::PictureWork;
use typecore_raster::render_items_within;
use typecore_text::outline::{MissingFace, covering, run_outline};

use crate::JumpFragments;
use crate::error::SvgError;
use crate::fmt::{Num, escape_attr};
use crate::glyphs;
use crate::image::{data_url, pixels_url};
use crate::paint::matrix;

/// The most bytes the SVG pictures drawn more than once add to a document: each is written where
/// it is drawn, so a picture drawn many times is written as often.
const DRAWN_AGAIN_BYTES: usize = 64 << 20;

/// The pixels per px a solid is written as: sharp where the document is shown at twice its size.
const SOLID_SCALE: f64 = 2.0;

/// The longest side the pixels of one solid may have, and the most of them a document holds: a
/// solid past either is written at a coarser scale.
const MAX_SIDE: f64 = 8192.0;
const DOCUMENT_PIXELS: f64 = 2.0 * MAX_SIDE * MAX_SIDE;

/// The part of the pixels left that one solid may take.
const SHARE: f64 = 8.0;

/// The state of one document being written.
pub(crate) struct Writer<'l> {
    list: &'l DisplayList,
    /// The faces the list's glyph runs are drawn in, index for index with
    /// its face table.
    faces: &'l [Arc<FontFace>],
    /// How the product names a move inside its document.
    fragments: &'l dyn JumpFragments,
    /// The definitions written so far, in the order they were minted.
    pub(crate) defs: String,
    next_id: u32,
    /// The SVG pictures written so far, by their index in the list, and the bytes left to those
    /// written again.
    embedded: BTreeSet<usize>,
    again: usize,
    /// What the pictures decoded so far leave the ones after them, and the solids drawn into
    /// pixels.
    work: PictureWork,
    pixels: f64,
}

impl<'l> Writer<'l> {
    pub(crate) fn new(
        list: &'l DisplayList,
        faces: &'l [Arc<FontFace>],
        fragments: &'l dyn JumpFragments,
    ) -> Self {
        Self {
            list,
            faces,
            fragments,
            defs: String::new(),
            next_id: 0,
            embedded: BTreeSet::new(),
            again: DRAWN_AGAIN_BYTES,
            work: PictureWork::default(),
            pixels: DOCUMENT_PIXELS,
        }
    }

    /// A fresh id starting with `prefix`.
    pub(crate) fn mint(&mut self, prefix: &str) -> String {
        let id = format!("{prefix}{}", self.next_id);
        self.next_id += 1;
        id
    }

    /// The whole document.
    pub(crate) fn document(mut self) -> Result<String, SvgError> {
        for (index, image) in self.list.images().iter().enumerate() {
            // An SVG picture is written where it is drawn, at its drawn size
            // ([`Writer::picture`]).
            if image.format.is_svg() {
                continue;
            }
            let url = data_url(image, &mut self.work)?;
            let _ = write!(
                self.defs,
                "<image id=\"i{index}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" href=\"{url}\"/>",
                image.width, image.height
            );
        }
        let list = self.list;
        let mut body = String::new();
        self.items(&mut body, &list.items)?;
        let bounds = self.list.bounds();
        let (w, h) = (Num(bounds.width), Num(bounds.height));
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">"
        );
        if !self.defs.is_empty() {
            let _ = write!(out, "<defs>{}</defs>", self.defs);
        }
        out.push_str(&body);
        out.push_str("</svg>");
        Ok(out)
    }

    /// `items`, bottom first.
    pub(crate) fn items(&mut self, out: &mut String, items: &[Item]) -> Result<(), SvgError> {
        items.iter().try_for_each(|item| self.item(out, item))
    }

    fn item(&mut self, out: &mut String, item: &Item) -> Result<(), SvgError> {
        match item {
            Item::Path(p) => self.path(out, p),
            Item::Glyphs(run) => self.glyph_run(out, run),
            Item::Picture(picture) => {
                self.picture(out, picture);
                Ok(())
            }
            Item::Group(group) => self.group(out, group),
            Item::Warp(warp) => self.warp(out, warp),
        }
    }

    /// A warp. A sheet's source is defined once, then each cell a `<use>` of it under the cell's
    /// matrix, clipped to the cell's target triangle, and the cell's shade over it. A solid is
    /// written as pixels: a document has no way to tell which of its planes is nearest.
    fn warp(&mut self, out: &mut String, warp: &Warp) -> Result<(), SvgError> {
        let cells = match warp.surface() {
            Surface::Sheet(cells) => cells,
            Surface::Solid(_) => return self.solid(out, warp),
        };
        let id = self.mint("w");
        let mut def = format!("<g id=\"{id}\">");
        self.group(&mut def, warp.source())?;
        def.push_str("</g>");
        self.defs.push_str(&def);
        for cell in cells {
            let Some(map) = cell.map() else {
                continue;
            };
            let clip = self.mint("c");
            let mut triangle = String::new();
            for (i, p) in cell.to.iter().enumerate() {
                let _ = write!(
                    triangle,
                    "{}{} {}",
                    if i == 0 { "M" } else { " L" },
                    Num(p.x),
                    Num(p.y)
                );
            }
            triangle.push_str(" Z");
            let _ = write!(
                self.defs,
                "<clipPath id=\"{clip}\" clipPathUnits=\"userSpaceOnUse\"><path d=\"{triangle}\"/></clipPath>"
            );
            let _ = write!(
                out,
                "<g clip-path=\"url(#{clip})\"><use href=\"#{id}\" transform=\"{}\"/></g>",
                matrix(map)
            );
            if cell.shade > 0.0 {
                let _ = write!(
                    out,
                    "<path d=\"{triangle}\" fill=\"#000\" fill-opacity=\"{}\"/>",
                    Num(cell.shade)
                );
            }
        }
        Ok(())
    }

    /// A solid as the picture `typecore-raster` draws of it, over the box it covers.
    fn solid(&mut self, out: &mut String, warp: &Warp) -> Result<(), SvgError> {
        let Some(area) = warp.bounds().filter(|area| area.has_area()) else {
            return Ok(());
        };
        let scale = SOLID_SCALE
            .min(MAX_SIDE / area.width.max(area.height))
            .min((self.pixels / SHARE / (area.width * area.height)).sqrt());
        // From a whole pixel on, so that a document shown at that scale shows each as it is.
        let (left, top) = ((area.x * scale).floor(), (area.y * scale).floor());
        // Between 1 and MAX_SIDE + 2 by the scale chosen, so the casts are exact.
        let width = ((area.right() * scale).ceil() - left).max(1.0) as u32;
        let height = ((area.bottom() * scale).ceil() - top).max(1.0) as u32;
        self.pixels = (self.pixels - f64::from(width) * f64::from(height)).max(1.0);
        let raster = render_items_within(
            self.list,
            self.faces,
            &[Item::Warp(warp.clone())],
            Affine::translate(-left, -top).then(Affine::scale(scale, scale)),
            width,
            height,
            &mut self.work,
        )
        .map_err(SvgError::Raster)?;
        let _ = write!(
            out,
            "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" href=\"{}\"/>",
            Num(left / scale),
            Num(top / scale),
            Num(f64::from(width) / scale),
            Num(f64::from(height) / scale),
            pixels_url(width, height, &raster.straight())?
        );
        Ok(())
    }

    fn path(&mut self, out: &mut String, p: &PathItem) -> Result<(), SvgError> {
        out.push_str("<path d=\"");
        path_data(out, p.path.elements());
        out.push('"');
        self.fill_attrs(out, p.fill.as_ref())?;
        self.stroke_attrs(out, p.stroke.as_ref())?;
        if p.stroke_first && p.fill.is_some() && p.stroke.is_some() {
            out.push_str(" paint-order=\"stroke\"");
        }
        // `crispEdges` aliases a stroke by pixel centres, so a line under a
        // pixel wide vanishes; a crisp outline's whole-pixel width is a
        // rasterizer's rule SVG cannot state, and its stroke is written
        // smooth.
        if p.stroke.is_none() {
            Self::edge_attr(out, p.edges);
        }
        out.push_str("/>");
        Ok(())
    }

    /// A glyph run: one `<path>` of its glyphs' outlines, with its
    /// characters in `aria-label` unless the run keeps none
    /// ([`GlyphRun::text_layer`]), inside `<a>` where the run links.
    fn glyph_run(&mut self, out: &mut String, run: &GlyphRun) -> Result<(), SvgError> {
        let index = run.face().index();
        let face = self.faces.get(index).ok_or(SvgError::NoFace(index))?;
        let outline = run_outline(run, face);
        if outline.is_empty() {
            return Ok(());
        }
        let link = run
            .link
            .as_ref()
            .map(|l| href(l, self.fragments))
            .transpose()?
            .flatten();
        if let Some(href) = &link {
            let _ = write!(out, "<a href=\"{}\">", escape_attr(href));
        }
        if run.text_layer {
            let _ = write!(out, "<path aria-label=\"{}\" d=\"", escape_attr(run.text()));
        } else {
            out.push_str("<path d=\"");
        }
        glyphs::path_data(out, &outline);
        out.push('"');
        self.fill_attrs(out, run.fill.as_ref())?;
        // The line PowerPoint draws round letters is never thinner than a
        // pixel (`Coverage::Eighths`), and SVG cannot tell its viewer so: a
        // pixel of the page stands for it.
        let line = run.stroke.clone().map(|line| match line.coverage {
            Coverage::Eighths => line.at_least(1.0),
            Coverage::Area => line,
        });
        self.stroke_attrs(out, line.as_ref())?;
        out.push_str("/>");
        if link.is_some() {
            out.push_str("</a>");
        }
        Ok(())
    }

    /// Whether the document has room for the SVG picture `image`, the list's image `index`: always
    /// the first time it is drawn.
    fn embeds(&mut self, index: usize, image: &ImageData) -> bool {
        if self.embedded.insert(index) {
            return true;
        }
        let left = self.again.checked_sub(image.bytes.len());
        self.again = left.unwrap_or(self.again);
        left.is_some()
    }

    /// A picture: the image's source rectangle mapped onto the destination
    /// by a nested viewport, which also cuts off the pixels outside the
    /// source.
    fn picture(&mut self, out: &mut String, picture: &Picture) {
        let id = picture.image();
        let dest = picture.dest();
        let image = self.list.image(id);
        let source = image.map_or(dest, |image| picture.source_in(image));
        let faded = picture.opacity.get() < 1.0;
        if faded {
            let _ = write!(out, "<g opacity=\"{}\">", Num(picture.opacity.get()));
        }
        // An SVG picture's `<image>` is sized to the box it is drawn into: a
        // rasterizer draws an SVG image at the size its element states
        // (rsvg-convert drew one stated at its 199 by 119 intrinsic size
        // and mapped onto a 400 by 240 box as a scaled-up bitmap), so a
        // shared definition mapped by the viewport would draw it blurred. One the
        // document has no room for again is drawn white.
        let svg = image.filter(|i| i.format.is_svg());
        let url = svg.map(|image| match self.embeds(id.index(), image) {
            true => data_url(image, &mut PictureWork::default()),
            false => data_url(
                &ImageData::unread(Arc::default()),
                &mut PictureWork::default(),
            ),
        });
        if let Some(image) = svg
            && let Some(Ok(url)) = url
            && source.width > 0.0
            && source.height > 0.0
        {
            // Each length multiplied before it is divided, so a box twice the
            // source is written as exactly twice it.
            let x_of = |v: f64| v * dest.width / source.width;
            let y_of = |v: f64| v * dest.height / source.height;
            let _ = write!(
                out,
                "<svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"><image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" href=\"{url}\"/></svg>",
                Num(dest.x),
                Num(dest.y),
                Num(dest.width),
                Num(dest.height),
                Num(x_of(-source.x)),
                Num(y_of(-source.y)),
                Num(x_of(f64::from(image.width))),
                Num(y_of(f64::from(image.height))),
            );
            if faded {
                out.push_str("</g>");
            }
            return;
        }
        let _ = write!(
            out,
            "<svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"{} {} {} {}\" preserveAspectRatio=\"none\"><use href=\"#i{}\"/></svg>",
            Num(dest.x),
            Num(dest.y),
            Num(dest.width),
            Num(dest.height),
            Num(source.x),
            Num(source.y),
            Num(source.width),
            Num(source.height),
            id.index()
        );
        if faded {
            out.push_str("</g>");
        }
    }

    fn group(&mut self, out: &mut String, group: &Group) -> Result<(), SvgError> {
        if group.is_plain() {
            return self.items(out, &group.items);
        }
        let link = group
            .link
            .as_ref()
            .map(|l| href(l, self.fragments))
            .transpose()?
            .flatten();
        if let Some(href) = &link {
            let _ = write!(out, "<a href=\"{}\">", escape_attr(href));
        }
        out.push_str("<g");
        if group.transform != Affine::IDENTITY {
            let _ = write!(out, " transform=\"{}\"", matrix(group.transform));
        }
        if let Some(filter) = &group.filter {
            let id = self.filter(filter)?;
            let _ = write!(out, " filter=\"url(#{id})\"");
        }
        if let Some(clip) = &group.clip {
            let id = self.mint("c");
            let mut def =
                format!("<clipPath id=\"{id}\" clipPathUnits=\"userSpaceOnUse\"><path d=\"");
            path_data(&mut def, clip.path.elements());
            def.push('"');
            if clip.rule == FillRule::EvenOdd {
                def.push_str(" clip-rule=\"evenodd\"");
            }
            Self::edge_attr(&mut def, clip.edges);
            def.push_str("/></clipPath>");
            self.defs.push_str(&def);
            let _ = write!(out, " clip-path=\"url(#{id})\"");
        }
        if let Some(mask) = &group.mask {
            let id = self.mint("m");
            let region = covering(&mask.items, self.faces)
                .map_err(|MissingFace(index)| SvgError::NoFace(index))?
                .unwrap_or_default();
            let mut def = format!(
                "<mask id=\"{id}\" maskUnits=\"userSpaceOnUse\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"",
                Num(region.x),
                Num(region.y),
                Num(region.width),
                Num(region.height)
            );
            if mask.kind == MaskKind::Alpha {
                def.push_str(" mask-type=\"alpha\"");
            }
            def.push('>');
            self.items(&mut def, &mask.items)?;
            def.push_str("</mask>");
            self.defs.push_str(&def);
            let _ = write!(out, " mask=\"url(#{id})\"");
        }
        if group.opacity.get() < 1.0 {
            let _ = write!(out, " opacity=\"{}\"", Num(group.opacity.get()));
        }
        // CSS Compositing 2's name for the sum of two drawings, and what keeps it to its group.
        match (group.compose == Compose::Plus, group.adds()) {
            (true, _) => out.push_str(" style=\"mix-blend-mode:plus-lighter;isolation:isolate\""),
            (false, true) => out.push_str(" style=\"isolation:isolate\""),
            (false, false) => {}
        }
        if let Some(key) = &group.key {
            let _ = write!(out, " data-key=\"{}\"", escape_attr(key.as_str()));
        }
        out.push('>');
        // A pointer meets nothing where a shape paints nothing: its box answers for the link.
        if let (Some(_), Some(area)) = (&link, group.link_area) {
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" pointer-events=\"all\"/>",
                Num(area.x),
                Num(area.y),
                Num(area.width),
                Num(area.height)
            );
        }
        self.items(out, &group.items)?;
        out.push_str("</g>");
        if link.is_some() {
            out.push_str("</a>");
        }
        Ok(())
    }
}

/// The path data of `els`.
fn path_data(out: &mut String, els: &[PathEl]) {
    for (i, el) in els.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let _ = match *el {
            PathEl::MoveTo(p) => write!(out, "M{} {}", Num(p.x), Num(p.y)),
            PathEl::LineTo(p) => write!(out, "L{} {}", Num(p.x), Num(p.y)),
            PathEl::QuadTo(c, e) => {
                write!(out, "Q{} {} {} {}", Num(c.x), Num(c.y), Num(e.x), Num(e.y))
            }
            PathEl::CubicTo(c1, c2, e) => write!(
                out,
                "C{} {} {} {} {} {}",
                Num(c1.x),
                Num(c1.y),
                Num(c2.x),
                Num(c2.y),
                Num(e.x),
                Num(e.y)
            ),
            PathEl::Close => write!(out, "Z"),
        };
    }
}

/// Where `link` goes, as an `href`: a URL, a file or another document as
/// stated, a move between the document's units as the fragment `fragments`
/// names it and a named place as its name, which the page holding the SVG
/// can answer; `None` for an action to run (a
/// program, a macro, an OLE verb), which no SVG link may start, and for a
/// move the product names no fragment for.
fn href(link: &Link, fragments: &dyn JumpFragments) -> Result<Option<String>, SvgError> {
    if link.runs_code()
        && let Link::Url(url) | Link::File(url) | Link::Document { path: url, .. } = link
    {
        return Err(SvgError::UnsafeLink(url.as_str().to_owned()));
    }
    Ok(match link {
        Link::Url(url) | Link::File(url) | Link::Document { path: url, .. } => {
            Some(url.as_str().to_owned())
        }
        Link::Run(_) => None,
        Link::Internal(jump) => fragments.fragment(jump).map(|name| format!("#{name}")),
        Link::Anchor(name) => Some(format!("#{name}")),
    })
}
