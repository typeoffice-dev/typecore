//! The model's fills and lines read into the values the drawing rules work
//! on: colours resolved against the page's palette, a picture's bytes found
//! through the relationships of the part that states it.

pub mod fill;
pub mod line;

use std::sync::Arc;

use typecore_model::linked::LinkedSource;
use typecore_model::resolve::Palette;
use typecore_model::schema::a;

pub use fill::{FillSpec, GradientKind, GradientSpec, PatternSpec, PictureSpec};
pub use line::OutlineSpec;
use typecore_model::relationship::{RelTarget, Relationship};

use crate::page_pictures::PagePictures;
use crate::resources::DrawingFiles;

/// What a fill or a line is read against: the palette its colours resolve
/// in, and the relationships and files its pictures are found through.
#[derive(Clone, Copy)]
pub struct Paints<'a> {
    pub palette: &'a Palette,
    pub rels: &'a [Relationship],
    /// The document's files the paints' pictures name.
    pub resources: &'a dyn DrawingFiles,
    /// The files the document's pictures link, as the caller's render options pass them.
    pub linked: Option<&'a dyn LinkedSource>,
    /// The picture files the page has read.
    pub pictures: &'a PagePictures,
}

/// Why a picture shows PowerPoint's frame in place of its file: the link it draws from
/// reaches no file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrokenLink {
    /// The blip's own file is linked (`a:blip@r:link`) and the blip embeds none.
    Picture,
    /// The blip's SVG original is linked (`asvg:svgBlip@r:link`).
    Svg,
}

impl<'a> Paints<'a> {
    /// These paints with the pictures found in `rels`, the relationships of the part the value
    /// painted was stated in.
    #[must_use]
    pub fn found_in(self, rels: &'a [Relationship]) -> Self {
        Paints { rels, ..self }
    }

    /// The bytes of the file relationship `id` names, read again where the
    /// store released them; `None` when it names no file the document holds or
    /// the file cannot be read again.
    pub fn asset(&self, id: &str) -> Option<Arc<[u8]>> {
        let rel = self.rels.iter().find(|r| r.id == id)?;
        match &rel.target {
            RelTarget::Asset(path) => self.resources.file(path),
            _ => None,
        }
    }

    /// The bytes of the file the link `id` names: a linked file the owner read, or a file of
    /// the document where the relationship names one; `None` when it reaches no file.
    fn linked_file(&self, id: &str) -> Option<Arc<[u8]>> {
        let rel = self.rels.iter().find(|r| r.id == id)?;
        match &rel.target {
            RelTarget::External(target) => self.linked?.get(target),
            RelTarget::Asset(path) => self.resources.file(path),
            _ => None,
        }
    }

    /// The blip's SVG original (`asvg:svgBlip`): its embedded file, or its linked one, which
    /// PowerPoint 16.114 draws when it reaches it; `Some(Err)` for a link reaching no file,
    /// which shows the frame whatever else the blip holds
    /// (`testing/powerpoint-probes/pictures-text`, `links`), `None` for none. A link naming
    /// no relationship was not measured and leaves the blip its own file.
    pub fn svg_original(&self, blip: &a::Blip) -> Option<Result<Arc<[u8]>, BrokenLink>> {
        let svg = blip
            .ext_lst
            .as_deref()
            .into_iter()
            .flat_map(|list| &list.ext)
            .find_map(|ext| ext.svg_blip.as_deref())?;
        if let Some(id) = svg.r_embed.as_deref() {
            return self.asset(id).map(Ok);
        }
        let id = svg.r_link.as_deref()?;
        if !self.rels.iter().any(|r| r.id == id) {
            return None;
        }
        Some(self.linked_file(id).ok_or(BrokenLink::Svg))
    }

    /// The blip's own file: the linked one where its link reaches a file, which PowerPoint
    /// 16.114 draws in place of an embedded copy, else the embedded one; `Some(Err)` for a
    /// link reaching no file with nothing embedded, `None` for no file at all
    /// (`testing/powerpoint-probes/pictures-text`, `links`).
    pub fn blip_file(&self, blip: &a::Blip) -> Option<Result<Arc<[u8]>, BrokenLink>> {
        let linked = blip.r_link.as_deref().and_then(|id| self.linked_file(id));
        if let Some(bytes) = linked {
            return Some(Ok(bytes));
        }
        if let Some(bytes) = blip.r_embed.as_deref().and_then(|id| self.asset(id)) {
            return Some(Ok(bytes));
        }
        blip.r_link
            .as_deref()
            .filter(|id| self.rels.iter().any(|r| r.id == *id))
            .map(|_| Err(BrokenLink::Picture))
    }

    /// The frame `blip` shows in place of its picture, or `None` when it draws a file.
    pub fn broken_link(&self, blip: &a::Blip) -> Option<BrokenLink> {
        match self.svg_original(blip) {
            Some(Err(broken)) => Some(broken),
            Some(Ok(_)) => None,
            None => self.blip_file(blip).and_then(Result::err),
        }
    }
}
