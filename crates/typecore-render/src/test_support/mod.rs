//! Picture files and DrawingML fragments for the drawing tests: this crate's, and a product's
//! through the `test-support` feature, which the product enables for its tests only.

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_draw::ImageData;
use typecore_model::resolve::Palette;
use typecore_model::schema::drawing;
use typecore_ooxml::{Element, read_fragment, read_understanding};

use crate::page_pictures::PagePictures;
use crate::resources::DrawingFiles;
use crate::spec::Paints;

pub mod chartex;
pub mod drawn;
pub mod glb;

/// The namespaces a DrawingML fragment's prefixes name.
const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// The colours of the Office theme's colour scheme (`a:clrScheme`'s content).
pub const CLR_SCHEME: &str = r#"<a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="44546A"/></a:dk2><a:lt2><a:srgbClr val="E7E6E6"/></a:lt2><a:accent1><a:srgbClr val="4472C4"/></a:accent1><a:accent2><a:srgbClr val="ED7D31"/></a:accent2><a:accent3><a:srgbClr val="A5A5A5"/></a:accent3><a:accent4><a:srgbClr val="FFC000"/></a:accent4><a:accent5><a:srgbClr val="5B9BD5"/></a:accent5><a:accent6><a:srgbClr val="70AD47"/></a:accent6><a:hlink><a:srgbClr val="0563C1"/></a:hlink><a:folHlink><a:srgbClr val="954F72"/></a:folHlink>"#;

/// A DrawingML part (a theme, a chart space) whose root element is `T`, every `mc:Choice`
/// requiring a namespace of the DrawingML family typed.
pub fn part<T: Element>(xml: &str) -> T {
    read_understanding(xml.as_bytes(), drawing::PREFIXES).expect("a part the schema reads")
}

/// A document's files by path, as the drawers read them.
#[derive(Default)]
pub struct Files(pub BTreeMap<String, Arc<[u8]>>);

impl DrawingFiles for Files {
    fn file(&self, path: &str) -> Option<Arc<[u8]>> {
        self.0.get(path).cloned()
    }
}

/// What `read` makes of the paints of a document with no theme and no files.
pub fn with_paints<R>(read: impl FnOnce(&Paints<'_>) -> R) -> R {
    read(&Paints {
        palette: &Palette {
            scheme: None,
            map: None,
        },
        rels: &[],
        resources: &Files::default(),
        linked: None,
        pictures: &PagePictures::default(),
    })
}

/// `fragment` read as `T`, its root element given the namespaces of [`NS`].
pub fn xml<T: Element>(fragment: &str) -> T {
    let name_end = fragment
        .get(1..)
        .and_then(|rest| rest.find([' ', '>', '/']))
        .map(|i| i + 1)
        .expect("a start tag");
    let declared = format!("{} {NS}{}", &fragment[..name_end], &fragment[name_end..]);
    read_fragment(declared.as_bytes()).expect("a fragment the schema reads")
}

/// A PNG's header of `w` by `h`, colour type `colour` at `depth` bits, with
/// a `pHYs` chunk of `per_metre` when given: what the renderer reads of a
/// picture file.
pub fn png(w: u32, h: u32, depth: u8, colour: u8, per_metre: Option<u32>) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend_from_slice(&13u32.to_be_bytes());
    out.extend_from_slice(b"IHDR");
    out.extend_from_slice(&w.to_be_bytes());
    out.extend_from_slice(&h.to_be_bytes());
    out.extend_from_slice(&[depth, colour, 0, 0, 0]);
    out.extend_from_slice(&[0; 4]);
    if let Some(ppm) = per_metre {
        out.extend_from_slice(&9u32.to_be_bytes());
        out.extend_from_slice(b"pHYs");
        out.extend_from_slice(&ppm.to_be_bytes());
        out.extend_from_slice(&ppm.to_be_bytes());
        out.push(1);
        out.extend_from_slice(&[0; 4]);
    }
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(b"IEND");
    out
}

/// A PNG file of `width` by `height` holding `data` in `colour` at `depth`.
pub fn encoded_png(
    width: u32,
    height: u32,
    colour: png::ColorType,
    depth: png::BitDepth,
    data: &[u8],
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(colour);
    encoder.set_depth(depth);
    let mut writer = encoder.write_header().expect("a header");
    writer.write_image_data(data).expect("the pixels");
    writer.finish().expect("the end");
    out
}

/// The pixels of `image` as straight RGBA, one array a pixel.
pub fn pixels_of(image: &ImageData) -> Vec<[u8; 4]> {
    typecore_image::decode(image)
        .expect("decodes")
        .to_rgba8()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| [c[0], c[1], c[2], c[3]])
        .collect()
}
