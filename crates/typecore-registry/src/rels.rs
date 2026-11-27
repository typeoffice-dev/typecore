//! Attributes that refer outside their part (`r:embed`, `r:id`, `r:link`): what a deck
//! writes there, and the relationship it becomes.
//!
//! A deck writes the thing referred to, never a relationship ID: a file of the deck by
//! path (`img/logo.png` from the deck folder, `./logo.png` from the source file), an
//! address (`https://…`, `mailto:…`), an external target that names no address
//! (`external:Book1`), or another slide (`slide:results`). The registry gives the part a
//! relationship for it and writes the relationship's ID.

use slideglance_image::corrections::Corrections;
use typecore_model::relationship::{ProductTarget, RelKind, RelTarget};

/// The relationship each referring attribute of a DrawingML element makes, by
/// `(type, attribute)`. A product's registration adds the rows of its own elements
/// ([`crate::ProductComponents::rel_attributes`]); a row is in one table only.
pub const REL_ATTRIBUTES: &[(&str, &str, RelKind)] = &[
    ("a:CT_Blip", "r:embed", RelKind::Image),
    ("a:CT_Blip", "r:link", RelKind::Image),
    ("asvg:CT_SVGBlip", "r:embed", RelKind::Image),
    ("asvg:CT_SVGBlip", "r:link", RelKind::Image),
    // A picture's layer, the original its corrections and effects are computed from, takes the
    // hdphoto relationship whatever its format: PowerPoint 16.114 repairs a deck relating it as
    // an image and keeps a PNG or JPEG layer related so
    // (`testing/powerpoint-probes/picture-corrections`).
    ("a14:CT_PictureLayer", "r:embed", RelKind::HdPhoto),
    ("dgm:CT_Shape", "r:blip", RelKind::Image),
    ("a:CT_Hyperlink", "r:id", RelKind::Hyperlink),
    (
        "a1611:CT_PictureAttributionSourceURL",
        "r:id",
        RelKind::Hyperlink,
    ),
    ("a:CT_VideoFile", "r:link", RelKind::Video),
    ("a:CT_QuickTimeFile", "r:link", RelKind::Video),
    ("a:CT_AudioFile", "r:link", RelKind::Audio),
    ("a:CT_EmbeddedWAVAudioFile", "r:embed", RelKind::Audio),
    ("am3d:CT_Model3D", "r:embed", RelKind::Model3D),
    ("am3d:CT_Model3D", "r:link", RelKind::Model3D),
    ("c:CT_RelId", "r:id", RelKind::Chart),
    ("c:CT_ExternalData", "r:id", RelKind::Package),
    ("cx:CT_RelId", "r:id", RelKind::ExtendedChart),
    ("cx:CT_ExternalData", "r:id", RelKind::Package),
    ("dgm:CT_RelIds", "r:dm", RelKind::DiagramData),
    ("dgm:CT_RelIds", "r:lo", RelKind::DiagramLayout),
    ("dgm:CT_RelIds", "r:qs", RelKind::DiagramStyle),
    ("dgm:CT_RelIds", "r:cs", RelKind::DiagramColors),
    ("a14:CT_GvmlContentPart", "r:id", RelKind::Ink),
    ("cdr14:CT_ContentPart", "r:id", RelKind::Ink),
    ("thm15:CT_ThemeVariant", "r:id", RelKind::ThemeVariant),
];

/// What a deck writes before an InkML file's path to relate a content part to it by the
/// `inkXml` relationship type (`RelKind::InkXml`), which PowerPoint draws as nothing,
/// instead of as ink.
pub const INK_XML_PREFIX: &str = "inkXml:";

/// What a deck writes before an external target that has no scheme (a linked workbook
/// PowerPoint relates as `Книга1`, a Windows path), which would otherwise name a file of the
/// deck.
pub const EXTERNAL_PREFIX: &str = "external:";

/// The relationship kinds a media reference can state before its target
/// (`audio:media/clip.mp4`). A reference takes the kind of the attribute it is written in
/// (`a:videoFile` relates by `video`, `a:audioFile` by `audio`, `p14:media` by `media`); a
/// package that relates the file by another kind states that kind, which the build writes
/// back.
const MEDIA_KINDS: &[(&str, RelKind)] = &[
    ("video:", RelKind::Video),
    ("audio:", RelKind::Audio),
    ("media:", RelKind::Media),
];

/// The text that states `kind` before a media target, `None` for a kind that is no media
/// kind.
pub fn media_prefix(kind: RelKind) -> Option<&'static str> {
    MEDIA_KINDS
        .iter()
        .find(|(_, k)| *k == kind)
        .map(|(prefix, _)| *prefix)
}

/// Splits a reference into the media kind it states and its target. An address whose
/// scheme is named like a kind (`video://host/clip`) states none.
pub fn stated_media_kind(value: &str) -> Option<(RelKind, &str)> {
    MEDIA_KINDS.iter().find_map(|(prefix, kind)| {
        value
            .strip_prefix(prefix)
            .filter(|target| !target.starts_with("//"))
            .map(|target| (*kind, target))
    })
}

/// What a deck writes for a media relationship printed with its kind in front, in an
/// attribute whose relationship kind is `default`: the kind stays only where the
/// attribute is a media reference that takes another kind. Where the attribute is not a
/// media reference the build would read the prefix as part of a path.
pub fn keep_stated_kind(default: RelKind, value: &str) -> &str {
    match stated_media_kind(value) {
        Some((stated, target)) if stated == default || media_prefix(default).is_none() => target,
        _ => value,
    }
}

/// The extensions of files that are packages themselves: an embedded workbook, document or
/// presentation is related by the package relationship, not as an OLE object.
const PACKAGE_EXTENSIONS: &[&str] = &["xlsx", "docx", "pptx"];

/// The extensions of HD Photo files (MS-ODRAWXML 2.1.4).
const HD_PHOTO_EXTENSIONS: &[&str] = &["wdp", "hdp", "jxr"];

/// Whether the file at `path` is an HD Photo picture, which PowerPoint relates by the
/// `hdphoto` relationship type rather than as an image.
pub fn is_hd_photo(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ext)| HD_PHOTO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
}

/// The folder the path of a corrected picture the build computes starts with. A deck folder's
/// reading skips hidden entries, so no file of the deck has a path in it.
pub const CORRECTED_FOLDER: &str = ".corrected/";

/// The path of the corrected picture the build computes from the deck file `original` with
/// `corrections`:
/// `.corrected/sharpness=<a>,brightness=<b>,contrast=<c>,saturation=<s>,temperature=<t>/<original>.png`,
/// each value in the file's unit (thousandths of a percent, kelvin), so the same original and
/// values always name the same picture and no file of the deck has the path.
pub fn corrected_path(original: &str, corrections: &Corrections) -> String {
    let Corrections {
        sharpness,
        brightness,
        contrast,
        saturation,
        temperature,
    } = corrections;
    format!(
        "{CORRECTED_FOLDER}sharpness={sharpness},brightness={brightness},contrast={contrast},saturation={saturation},temperature={temperature}/{original}.png"
    )
}

/// The original and the corrections a corrected picture's path names ([`corrected_path`]);
/// `None` for any other path.
pub fn corrected_from(path: &str) -> Option<(&str, Corrections)> {
    let (values, original) = path.strip_prefix(CORRECTED_FOLDER)?.split_once('/')?;
    let original = original.strip_suffix(".png")?;
    let mut fields = values.split(',');
    let mut next = |name: &str| -> Option<i32> {
        let (key, value) = fields.next()?.split_once('=')?;
        let n: i32 = value.parse().ok()?;
        (key == name && n.to_string() == value).then_some(n)
    };
    let corrections = Corrections {
        sharpness: next("sharpness")?,
        brightness: next("brightness")?,
        contrast: next("contrast")?,
        saturation: next("saturation")?,
        temperature: next("temperature")?,
    };
    (fields.next().is_none() && !original.is_empty()).then_some((original, corrections))
}

/// What a deck writes for an external relationship target: the address itself, or the
/// target behind [`EXTERNAL_PREFIX`] where [`target`] would read it as something else, `unit`
/// being the prefix of a reference to a build unit.
pub fn external_value(address: &str, unit: Option<&str>) -> String {
    match target(address, None, unit) {
        Ok(RelTarget::External(a)) if a == address => address.to_string(),
        _ => format!("{EXTERNAL_PREFIX}{address}"),
    }
}

/// The characters of a deck file's path a link's target writes as their percent escape:
/// PowerPoint 16.114 writes a space as `%20` and reads `%25` and `%23` back as the file name's
/// `%` and `#`, a bare `#` being the start of a place in the file; every other character,
/// Korean and the `/` between folders included, is written as it is (measured,
/// `testing/powerpoint-probes/deck-file-links`).
const ESCAPED_IN_FILE_LINKS: [char; 3] = [' ', '%', '#'];

/// The external target a link to the deck file at `path` writes.
pub fn file_link_target(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        match ESCAPED_IN_FILE_LINKS.contains(&c) {
            true => out.push_str(&format!("%{:02X}", c as u32)),
            false => out.push(c),
        }
    }
    out
}

/// The deck file an external link target names: a path relative to the deck folder, its
/// percent escapes read as the bytes of UTF-8 text. None for an address (a scheme or
/// `mailto:`), an absolute path, a target naming a place in a file (a bare `#`), an escape that
/// is not two hex digits or text that is not UTF-8, and a path leaving the deck folder.
pub fn file_link_path(target: &str, unit: Option<&str>) -> Option<String> {
    if target.contains('#') || target.starts_with('/') || target.contains('\\') {
        return None;
    }
    let Ok(RelTarget::Asset(_)) = self::target(target, None, unit) else {
        return None;
    };
    let bytes = target.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let hex = target.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    let path = String::from_utf8(out).ok()?;
    match self::target(&path, None, unit) {
        Ok(RelTarget::Asset(p)) if p == path => Some(path),
        _ => None,
    }
}

/// Whether the file at `path` is embedded as a package.
pub fn is_package(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ext)| PACKAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
}

/// The relationship the attribute `attr` of `ct` makes by the rows of `table`.
pub fn kind_in(table: &[(&str, &str, RelKind)], ct: &str, attr: &str) -> Option<RelKind> {
    table
        .iter()
        .find(|(c, a, _)| *c == ct && *a == attr)
        .map(|(_, _, k)| *k)
}

/// Collapses `.` and `..`; `None` when the path leaves the deck folder.
fn normalize(path: &str) -> Option<String> {
    let mut out: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            s => out.push(s),
        }
    }
    (!out.is_empty()).then(|| out.join("/"))
}

/// What a referring attribute's value names. `file` is the source file the value was
/// written in, for a path relative to it; `unit` is the prefix a reference to a build unit of
/// the product is written with (`slide` in `slide:results`).
pub fn target(value: &str, file: Option<&str>, unit: Option<&str>) -> Result<RelTarget, String> {
    if let Some(address) = value.strip_prefix(EXTERNAL_PREFIX) {
        return Ok(RelTarget::External(address.to_string()));
    }
    let v = value.trim();
    // A corrected picture names its original as written: a path relative to the source file
    // is resolved before the picture is named by it.
    if let Some((original, corrections)) = corrected_from(v) {
        return match target(original, file, unit)? {
            RelTarget::Asset(original) => {
                Ok(RelTarget::Asset(corrected_path(&original, &corrections)))
            }
            _ => Err(format!(
                "{original:?}: a picture's corrections are computed from a file of the document folder"
            )),
        };
    }
    // A place in the part itself.
    if v.starts_with('#') {
        return Ok(RelTarget::Internal(v.to_string()));
    }
    if let Some(key) = unit
        .and_then(|prefix| v.strip_prefix(prefix))
        .and_then(|rest| rest.strip_prefix(':'))
    {
        return Ok(RelTarget::Product(ProductTarget::Unit(key.to_string())));
    }
    // The parts the deck builder makes: a chart, an extended chart, a workbook, a diagram.
    if let Some(n) = v.strip_prefix("chart:").and_then(|n| n.parse().ok()) {
        return Ok(RelTarget::Chart(n));
    }
    if let Some(n) = v.strip_prefix("chartex:").and_then(|n| n.parse().ok()) {
        return Ok(RelTarget::ExtendedChart(n));
    }
    if v == "workbook:" {
        return Ok(RelTarget::Workbook);
    }
    if let Some(n) = v.strip_prefix("diagram:").and_then(|n| n.parse().ok()) {
        return Ok(RelTarget::Diagram(n));
    }
    let is_address = v.starts_with("mailto:")
        || v.split_once("://").is_some_and(|(scheme, _)| {
            !scheme.is_empty()
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        });
    if is_address {
        return Ok(RelTarget::External(v.to_string()));
    }
    let joined = if v.starts_with("./") || v.starts_with("../") {
        let dir = file.and_then(|f| f.rsplit_once('/')).map_or("", |(d, _)| d);
        format!("{dir}/{v}")
    } else {
        v.to_string()
    };
    normalize(&joined)
        .map(RelTarget::Asset)
        .ok_or_else(|| format!("{value:?} is not a file in the document folder"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The deck file links of `testing/powerpoint-probes/deck-file-links`'s escape cases, each
    /// with the target PowerPoint 16.114 writes for it.
    const FILE_LINKS: [(&str, &str); 6] = [
        ("보고서 1.pptx", "보고서%201.pptx"),
        ("a b.pptx", "a%20b.pptx"),
        ("100%.pptx", "100%25.pptx"),
        ("a#b.pptx", "a%23b.pptx"),
        ("폴더 A/계획 2.pptx", "폴더%20A/계획%202.pptx"),
        ("plain.pptx", "plain.pptx"),
    ];

    #[test]
    fn a_file_links_target_escapes_what_powerpoint_escapes_and_reads_back() {
        for (path, written) in FILE_LINKS {
            assert_eq!(file_link_target(path), written, "{path}");
            assert_eq!(
                file_link_path(written, Some("slide")).as_deref(),
                Some(path),
                "{written}"
            );
        }
        // A Korean name PowerPoint was given escaped reads as the same file.
        assert_eq!(
            file_link_path("%EB%B3%B4%EA%B3%A0%EC%84%9C%201.pptx", Some("slide")).as_deref(),
            Some("보고서 1.pptx")
        );
        // A place in a file, an address, an absolute path, a broken escape: no deck file.
        for target in [
            "a#b.pptx",
            "https://x.org/a%20b",
            "/tmp/a.pptx",
            "100%.pptx",
            "%FF.pptx",
        ] {
            assert_eq!(file_link_path(target, Some("slide")), None, "{target}");
        }
    }

    #[test]
    fn values_name_files_addresses_and_slides() {
        assert_eq!(
            target("img/a.png", Some("slides/x.tsx"), Some("slide")),
            Ok(RelTarget::Asset("img/a.png".into()))
        );
        assert_eq!(
            target("./a.png", Some("slides/x.tsx"), Some("slide")),
            Ok(RelTarget::Asset("slides/a.png".into()))
        );
        assert_eq!(
            target("../img/a.png", Some("slides/x.tsx"), Some("slide")),
            Ok(RelTarget::Asset("img/a.png".into()))
        );
        assert!(
            target("../../a.png", Some("slides/x.tsx"), Some("slide")).is_err(),
            "a path leaving the deck"
        );
        assert_eq!(
            target("https://x.org/a", None, Some("slide")),
            Ok(RelTarget::External("https://x.org/a".into()))
        );
        assert_eq!(
            target("mailto:a@b.c", None, Some("slide")),
            Ok(RelTarget::External("mailto:a@b.c".into()))
        );
        assert_eq!(
            target("slide:results", None, Some("slide")),
            Ok(RelTarget::Product(ProductTarget::Unit("results".into())))
        );
        assert_eq!(
            target("chartex:2", None, Some("slide")),
            Ok(RelTarget::ExtendedChart(2))
        );
    }

    /// A corrected picture names its original resolved from the source file, so the build
    /// reads the file the source names, and no other path is read as one.
    #[test]
    fn a_corrected_picture_names_its_original_as_resolved() {
        let c = Corrections {
            brightness: 20_000,
            ..Corrections::NEUTRAL
        };
        let written = corrected_path("./a.png", &c);
        assert_eq!(
            target(&written, Some("slides/x.tsx"), Some("slide")),
            Ok(RelTarget::Asset(corrected_path("slides/a.png", &c)))
        );
        assert_eq!(
            corrected_from(&corrected_path("slides/a.png", &c)),
            Some(("slides/a.png", c))
        );
        assert!(
            target(
                &corrected_path("../../a.png", &c),
                Some("slides/x.tsx"),
                Some("slide")
            )
            .is_err()
        );
        for other in [
            ".corrected/a.png",
            ".corrected/sharpness=0,brightness=1,contrast=0,saturation=100000/a.png.png",
            ".corrected/sharpness=0,brightness=01,contrast=0,saturation=100000,temperature=6500/a.png.png",
            ".corrected/sharpness=0,brightness=1,contrast=0,saturation=100000,temperature=6500/a.jpg",
        ] {
            assert_eq!(corrected_from(other), None, "{other}");
        }
    }

    #[test]
    fn an_external_target_without_a_scheme_is_written_behind_its_prefix() {
        for address in ["Книга1", "file:///C:\\a b\\c.xlsx", "https://x.org/a", " a"] {
            let value = external_value(address, Some("slide"));
            assert_eq!(
                target(&value, Some("slides/x.tsx"), Some("slide")),
                Ok(RelTarget::External(address.into())),
                "{value}"
            );
        }
        assert_eq!(
            external_value("https://x.org/a", Some("slide")),
            "https://x.org/a"
        );
        assert_eq!(external_value("Книга1", Some("slide")), "external:Книга1");
    }

    #[test]
    fn a_media_reference_states_its_kind_before_the_target() {
        assert_eq!(
            stated_media_kind("video:media/clip.mp4"),
            Some((RelKind::Video, "media/clip.mp4"))
        );
        assert_eq!(
            stated_media_kind("audio:https://x.org/a.mp3"),
            Some((RelKind::Audio, "https://x.org/a.mp3"))
        );
        assert_eq!(
            stated_media_kind("media:./clip.mp4"),
            Some((RelKind::Media, "./clip.mp4"))
        );
        assert_eq!(stated_media_kind("media/clip.mp4"), None);
        assert_eq!(stated_media_kind("image:a.png"), None);
        assert_eq!(
            stated_media_kind("video://host/clip"),
            None,
            "a scheme named like a kind is an address"
        );
        for kind in [RelKind::Video, RelKind::Audio, RelKind::Media] {
            let prefix = media_prefix(kind).unwrap();
            assert_eq!(
                stated_media_kind(&format!("{prefix}a.mp4")),
                Some((kind, "a.mp4"))
            );
        }
        assert_eq!(media_prefix(RelKind::Image), None);
    }

    #[test]
    fn a_stated_kind_is_kept_only_where_the_attribute_takes_another_media_kind() {
        assert_eq!(
            keep_stated_kind(RelKind::Audio, "video:a.mp4"),
            "video:a.mp4"
        );
        assert_eq!(keep_stated_kind(RelKind::Video, "video:a.mp4"), "a.mp4");
        assert_eq!(keep_stated_kind(RelKind::Image, "video:a.mp4"), "a.mp4");
        assert_eq!(keep_stated_kind(RelKind::Audio, "a.mp4"), "a.mp4");
        assert_eq!(
            keep_stated_kind(RelKind::Audio, "video://host/a"),
            "video://host/a"
        );
    }
}
