//! The drawing (`dsp:drawing`) of a SmartArt: the shapes `typecore_layout::smartart`
//! lays out, each filled, lined and styled by its style label in the diagram's quick
//! style (`dgm:styleDef`) and color definition (`dgm:colorsDef`), with its text as
//! PowerPoint writes it for the `tx` algorithm.

use typecore_color::{Hsl, Rgb};
use typecore_layout::smartart::{Align, Anchor, Paragraph, PathCmd, Shape};
use typecore_model::schema::{a, dgm};
use typecore_ooxml::write_fragment;

const A: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
const DGM: &str = r#"xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram""#;
const DSP: &str = r#"xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram""#;

/// The color PowerPoint writes for a style label the color definition lacks.
const BLACK: &str = r#"<a:scrgbClr r="0" g="0" b="0"/>"#;

/// The default tab stop as a multiple of the paragraph's size.
const TAB_STOPS_PER_SIZE: f64 = 3.5;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// One paragraph as `tx` writes it.
fn paragraph(p: &Paragraph) -> String {
    let align = match p.align {
        Align::L => "l",
        Align::Ctr => "ctr",
        Align::R => "r",
    };
    let tab = (f64::from(p.size) / 100.0 * TAB_STOPS_PER_SIZE * 12_700.0).round() as i64;
    let bullet = if p.bullet {
        r#"<a:buChar char="•"/>"#
    } else {
        "<a:buNone/>"
    };
    let margin = p.margin;
    let indent = -p.margin;
    let size = p.size;
    let run = if p.text.is_empty() {
        format!(r#"<a:endParaRPr lang="en-US" sz="{size}" kern="1200"/>"#)
    } else {
        format!(
            r#"<a:r><a:rPr lang="en-US" sz="{size}" kern="1200"/><a:t>{}</a:t></a:r>"#,
            escape(&p.text)
        )
    };
    format!(
        r#"<a:p><a:pPr marL="{margin}" lvl="{}" indent="{indent}" algn="{align}" defTabSz="{tab}"><a:lnSpc><a:spcPct val="{}"/></a:lnSpc><a:spcBef><a:spcPct val="0"/></a:spcBef><a:spcAft><a:spcPct val="{}"/></a:spcAft>{bullet}</a:pPr>{run}</a:p>"#,
        p.level, p.line, p.after
    )
}

/// A shape's text body (`a:CT_TextBody`) under the element `name`, as the drawing holds
/// it; the layout pass measures the same body when it fits the text size. `insets` are
/// left, top, right and bottom.
pub fn text_body(name: &str, paragraphs: &[Paragraph], insets: [i64; 4], anchor: Anchor) -> String {
    let anchor = match anchor {
        Anchor::T => "t",
        Anchor::Ctr => "ctr",
        Anchor::B => "b",
    };
    let [l, t, r, b] = insets;
    let body: String = paragraphs.iter().map(paragraph).collect();
    format!(
        r#"<{name} {A}><a:bodyPr spcFirstLastPara="0" vert="horz" wrap="square" lIns="{l}" tIns="{t}" rIns="{r}" bIns="{b}" numCol="1" spcCol="1270" anchor="{anchor}" anchorCtr="0"><a:noAutofit/></a:bodyPr><a:lstStyle/>{body}</{name}>"#
    )
}

/// A color of a color list (`dgm:CT_Colors`) as XML.
fn color_xml(c: &dgm::ColorsChoiceChoice) -> String {
    use dgm::ColorsChoiceChoice as K;
    match c {
        K::ScrgbClr(x) => write_fragment(&**x, "a:scrgbClr"),
        K::SrgbClr(x) => write_fragment(&**x, "a:srgbClr"),
        K::HslClr(x) => write_fragment(&**x, "a:hslClr"),
        K::SysClr(x) => write_fragment(&**x, "a:sysClr"),
        K::SchemeClr(x) => write_fragment(&**x, "a:schemeClr"),
        K::PrstClr(x) => write_fragment(&**x, "a:prstClr"),
    }
}

/// Turns a color of a color list into the color it shows, with the document's theme.
pub type ColorOf<'a> = &'a dyn Fn(&dgm::ColorsChoiceChoice) -> Option<Rgb>;

/// A color's hue in 60000ths of a degree, its saturation (truncated) and lightness (rounded)
/// in 100000ths, as PowerPoint takes them to step between two colors (measurement
/// `testing/powerpoint-probes/smartart-algorithms`, `colors-span`, `colors-cycle`: the steps
/// from accent1 to accent4 of the test theme end at satOff 47968 and lumOff -1765).
fn steps_of(rgb: Rgb) -> (f64, f64, f64) {
    let hsl = Hsl::from_rgb(rgb);
    (
        (hsl.h * 21_600_000.0).round(),
        (hsl.s * 100_000.0).trunc(),
        (hsl.l * 100_000.0).round(),
    )
}

/// `color` with the hue, saturation and lightness offsets that take it `frac` of the way to
/// `to`, the hue always turning down the wheel whatever `hueDir` says (`colors-span-ccw`
/// equals `colors-span-2c`).
fn toward(
    color: &dgm::ColorsChoiceChoice,
    to: &dgm::ColorsChoiceChoice,
    frac: f64,
    color_of: ColorOf<'_>,
) -> Option<String> {
    let (h0, s0, l0) = steps_of(color_of(color)?);
    let (h1, s1, l1) = steps_of(color_of(to)?);
    let dh = if h1 - h0 > 0.0 {
        h1 - h0 - 21_600_000.0
    } else {
        h1 - h0
    };
    let off = |d: f64| (frac * d).round() as i64;
    let mods = format!(
        r#"<a:hueOff val="{}"/><a:satOff val="{}"/><a:lumOff val="{}"/><a:alphaOff val="0"/>"#,
        off(dh),
        off(s1 - s0),
        off(l1 - l0)
    );
    let xml = color_xml(color);
    // The offsets follow the color's own transforms.
    Some(match xml.strip_suffix("/>") {
        Some(open) => {
            let name = open.split_whitespace().next().unwrap_or("<a:schemeClr");
            format!("{open}>{mods}</{}>", &name[1..])
        }
        None => {
            let close = xml.rfind("</").unwrap_or(xml.len());
            format!("{}{mods}{}", &xml[..close], &xml[close..])
        }
    })
}

/// The color of the `index`th of `count` shapes of a label in `list` (`meth`), as
/// PowerPoint writes it (measurement `colors-*`): `repeat` goes round the list; `span`
/// steps from the first color to the last over the shapes, and `cycle` out to the last and
/// back, each shape at `t` along the list (in colors) taking the color before it with the
/// offsets toward the next, a whole `t` past the first counted as the end of the step
/// before it.
pub(crate) fn pick(
    list: &dgm::Colors,
    index: usize,
    count: usize,
    color_of: ColorOf<'_>,
) -> Option<String> {
    let colors = &list.choice;
    if colors.is_empty() {
        return None;
    }
    let n = colors.len();
    let last = (n - 1) as f64;
    let t = match list.meth.as_ref().unwrap_or(&dgm::ClrAppMethod::Span) {
        dgm::ClrAppMethod::Repeat => return colors.get(index % n).map(color_xml),
        dgm::ClrAppMethod::Cycle if count > 0 => {
            last * 2.0 * index.min(count.saturating_sub(index)) as f64 / count as f64
        }
        dgm::ClrAppMethod::Span if count > 1 => last * index as f64 / (count - 1) as f64,
        _ => 0.0,
    };
    let t = t.clamp(0.0, last);
    let step = if t <= 0.0 { 0 } else { t.ceil() as usize - 1 };
    let frac = t - step as f64;
    if n == 1 || frac <= 0.0 {
        return colors.get(step).map(color_xml);
    }
    toward(&colors[step], &colors[step + 1], frac, color_of)
        .or_else(|| colors.get(t.round() as usize).map(color_xml))
}

/// A fill as the drawing writes it.
fn fill_of(f: &a::ShapePropertiesChoice2Choice) -> Option<String> {
    use a::ShapePropertiesChoice2Choice as F;
    Some(match f {
        F::NoFill(x) => write_fragment(&**x, "a:noFill"),
        F::SolidFill(x) => write_fragment(&**x, "a:solidFill"),
        F::GradFill(x) => write_fragment(&**x, "a:gradFill"),
        F::PattFill(x) => write_fragment(&**x, "a:pattFill"),
        F::BlipFill(_) | F::GrpFill(_) => return None,
    })
}

/// The XML of `style` under `name`, its font reference colored `text` when given.
fn style_xml(style: &a::ShapeStyle, text: Option<&str>) -> String {
    let xml = write_fragment(style, "dsp:style");
    let Some(text) = text else {
        return xml;
    };
    // The text color replaces whatever color the font reference holds.
    let Some(start) = xml.find("<a:fontRef") else {
        return xml;
    };
    let Some(open_end) = xml[start..].find('>').map(|i| start + i) else {
        return xml;
    };
    if xml[..=open_end].ends_with("/>") {
        let head = &xml[..open_end - 1];
        return format!("{head}>{text}</a:fontRef>{}", &xml[open_end + 1..]);
    }
    let Some(close) = xml[open_end..].find("</a:fontRef>").map(|i| open_end + i) else {
        return xml;
    };
    format!("{}{text}{}", &xml[..=open_end], &xml[close..])
}

fn label<'d>(colors: &'d dgm::ColorTransform, name: &str) -> Option<&'d dgm::CTStyleLabel> {
    colors
        .style_lbl
        .iter()
        .find(|l| l.name.as_deref() == Some(name))
}

/// The `rot` attribute of a turn of `degrees`, none for a whole turn.
fn turn(degrees: f64) -> String {
    match (degrees.rem_euclid(360.0) * 60_000.0).round() as i64 {
        0 | 21_600_000 => String::new(),
        rot => format!(r#" rot="{rot}""#),
    }
}

/// One shape: its box, preset, fill and line by its style label, the quick style's
/// references, its text and its text rectangle.
fn shape(
    s: &Shape,
    style: &dgm::StyleDefinition,
    colors: &dgm::ColorTransform,
    color_of: ColorOf<'_>,
) -> String {
    // A shape with no style label takes `node1`'s (measurement
    // `testing/powerpoint-probes/smartart-algorithms`, `pyra`: an unlabelled level is filled
    // as the nodes are).
    let lbl = Some(s.style_label.as_deref().unwrap_or("node1"));
    let tint = lbl.and_then(|l| label(colors, l));
    let take = |list: Option<&Box<dgm::Colors>>| {
        list.and_then(|c| pick(c, s.style_index, s.style_count, color_of))
    };
    // A label the color definition lacks is filled and lined black (`pyra-acct`: PowerPoint
    // writes an empty `a:scrgbClr`).
    let missing = || Some(BLACK.to_string());
    let fill = match tint {
        Some(t) => take(t.fill_clr_lst.as_ref()),
        None => missing(),
    };
    let line = match tint {
        Some(t) => take(t.lin_clr_lst.as_ref()),
        None => missing(),
    };
    let text = tint.and_then(|t| take(t.tx_fill_clr_lst.as_ref()));
    let f = s.frame;
    let rot = turn(s.rotation);
    let flips = format!(
        "{}{}",
        if s.flip_h { r#" flipH="1""# } else { "" },
        if s.flip_v { r#" flipV="1""# } else { "" }
    );
    let av: String = s
        .adjust
        .iter()
        .map(|(n, v)| format!(r#"<a:gd name="{n}" fmla="val {v}"/>"#))
        .collect();
    let av = if av.is_empty() {
        "<a:avLst/>".to_string()
    } else {
        format!("<a:avLst>{av}</a:avLst>")
    };
    // A fill or a line the definition states for the shape stands over its label's
    // (built-in `textcardshortline`: the accent line filled accent1 by `dgm1612:spPr`).
    let stated = s.sp_pr.as_deref();
    let stated_fill = stated.and_then(|p| p.choice_2.as_ref()).and_then(fill_of);
    let fill = if stated_fill.is_some() { None } else { fill };
    let fill_xml = match (&s.line, s.geometry, &fill) {
        (None, true, _) if stated_fill.is_some() => stated_fill.clone().unwrap_or_default(),
        (Some(_), _, _) => "<a:noFill/>".to_string(),
        (None, false, _) => "<a:noFill/>".to_string(),
        (None, true, Some(c)) => format!("<a:solidFill>{c}</a:solidFill>"),
        (None, true, None) => String::new(),
    };
    let ends = match s.line {
        Some((head, tail)) => format!(
            "{}{}",
            if head {
                r#"<a:headEnd type="triangle"/>"#
            } else {
                ""
            },
            if tail {
                r#"<a:tailEnd type="triangle"/>"#
            } else {
                ""
            }
        ),
        None => String::new(),
    };
    let line_xml = match (s.geometry, &line) {
        (false, _) => "<a:ln><a:noFill/></a:ln>".to_string(),
        (true, Some(c)) => format!("<a:ln><a:solidFill>{c}</a:solidFill>{ends}</a:ln>"),
        (true, None) if !ends.is_empty() => format!("<a:ln>{ends}</a:ln>"),
        (true, None) => String::new(),
    };
    // A label the quick style lacks takes `node1`'s style, or its first.
    let style_part = lbl
        .and_then(|l| {
            style
                .style_lbl
                .iter()
                .find(|x| x.name.as_deref() == Some(l))
                .or_else(|| {
                    style
                        .style_lbl
                        .iter()
                        .find(|x| x.name.as_deref() == Some("node1"))
                })
                .or(style.style_lbl.first())
        })
        .and_then(|x| x.style.as_deref())
        .map(|st| style_xml(st, text.as_deref()))
        .unwrap_or_default();
    let body = match &s.text {
        Some(t) => {
            let tf = s.text_frame;
            format!(
                r#"{}<dsp:txXfrm{}><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></dsp:txXfrm>"#,
                text_body("dsp:txBody", &t.paragraphs, t.insets, t.anchor)
                    .replace(&format!(" {A}"), ""),
                turn(s.text_turn),
                tf.x,
                tf.y,
                tf.cx,
                tf.cy
            )
        }
        None => String::new(),
    };
    let geometry = match &s.path {
        Some(path) => custom(path),
        None => format!(r#"<a:prstGeom prst="{}">{av}</a:prstGeom>"#, s.preset),
    };
    format!(
        r#"<dsp:sp modelId="{}"><dsp:nvSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvSpPr/></dsp:nvSpPr><dsp:spPr><a:xfrm{rot}{flips}><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>{geometry}{fill_xml}{line_xml}<a:effectLst/></dsp:spPr>{style_part}{body}</dsp:sp>"#,
        escape(&s.model_id),
        f.x,
        f.y,
        f.cx,
        f.cy
    )
}

/// A connector's custom geometry: its path in its box's own lengths.
fn custom(path: &[PathCmd]) -> String {
    let n = |v: f64| v.round() as i64;
    let a = |v: f64| (v * 60_000.0).round() as i64;
    let steps: String = path
        .iter()
        .map(|c| match *c {
            PathCmd::Move(x, y) => {
                format!(r#"<a:moveTo><a:pt x="{}" y="{}"/></a:moveTo>"#, n(x), n(y))
            }
            PathCmd::Line(x, y) => format!(r#"<a:lnTo><a:pt x="{}" y="{}"/></a:lnTo>"#, n(x), n(y)),
            PathCmd::Arc {
                wr,
                hr,
                start,
                sweep,
            } => format!(
                r#"<a:arcTo wR="{}" hR="{}" stAng="{}" swAng="{}"/>"#,
                n(wr),
                n(hr),
                a(start),
                a(sweep)
            ),
        })
        .collect();
    format!(
        r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="0" b="0"/><a:pathLst><a:path>{steps}</a:path></a:pathLst></a:custGeom>"#
    )
}

/// The drawing part of `shapes`, styled by the diagram's quick style and colors.
pub fn drawing(
    shapes: &[Shape],
    style: &dgm::StyleDefinition,
    colors: &dgm::ColorTransform,
    color_of: ColorOf<'_>,
) -> String {
    let body: String = shapes
        .iter()
        .map(|s| shape(s, style, colors, color_of))
        .collect();
    format!(
        r#"<dsp:drawing {DGM} {DSP} {A}><dsp:spTree><dsp:nvGrpSpPr><dsp:cNvPr id="0" name=""/><dsp:cNvGrpSpPr/></dsp:nvGrpSpPr><dsp:grpSpPr/>{body}</dsp:spTree></dsp:drawing>"#
    )
}

#[cfg(test)]
mod tests {
    use typecore_ooxml::{Value, read_fragment};

    use super::*;

    fn colors(meth: &str, list: &[&str]) -> dgm::Colors {
        let inner: String = list
            .iter()
            .map(|c| format!(r#"<a:schemeClr val="{c}"/>"#))
            .collect();
        read_fragment(
            format!(r#"<dgm:fillClrLst {DGM} {A} meth="{meth}">{inner}</dgm:fillClrLst>"#)
                .as_bytes(),
        )
        .unwrap()
    }

    /// The test theme's accents.
    fn theme(c: &dgm::ColorsChoiceChoice) -> Option<Rgb> {
        let dgm::ColorsChoiceChoice::SchemeClr(x) = c else {
            return None;
        };
        let hex = match x.val.as_ref()?.format().as_str() {
            "accent1" => 0x4472C4,
            "accent2" => 0xED7D31,
            "accent3" => 0xA5A5A5,
            "accent4" => 0xFFC000,
            _ => return None,
        };
        Some(Rgb::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8))
    }

    #[test]
    fn a_label_picks_its_color_by_method() {
        let r = colors("repeat", &["accent1", "accent2"]);
        assert!(pick(&r, 4, 5, &theme).unwrap().contains("accent1"));
        assert!(pick(&r, 3, 5, &theme).unwrap().contains("accent2"));
        // Span: a quarter of the way from accent1 to accent4 (`colors-span-2c-5`).
        let s = colors("span", &["accent1", "accent4"]);
        let quarter = pick(&s, 1, 5, &theme).unwrap();
        assert!(quarter.contains(r#"val="accent1""#), "{quarter}");
        assert!(quarter.contains(r#"<a:satOff val="11992"/>"#), "{quarter}");
        assert!(quarter.contains(r#"<a:lumOff val="-441"/>"#), "{quarter}");
        // A whole step past the first ends the step before it (`colors-span-3c-7`).
        let s = colors("span", &["accent1", "accent2", "accent3"]);
        let third = pick(&s, 3, 7, &theme).unwrap();
        assert!(third.contains(r#"val="accent1""#), "{third}");
        assert!(third.contains(r#"<a:satOff val="31896"/>"#), "{third}");
        // Cycle: out and back (`colors-cycle-2c-5`).
        let c = colors("cycle", &["accent1", "accent4"]);
        assert_eq!(pick(&c, 2, 5, &theme), pick(&c, 3, 5, &theme));
        assert!(
            pick(&c, 1, 5, &theme)
                .unwrap()
                .contains(r#"<a:lumOff val="-706"/>"#)
        );
    }

    #[test]
    fn a_turn_is_written_in_sixty_thousandths_and_a_whole_one_not_at_all() {
        for (degrees, written) in [
            (0.0, ""),
            (360.0, ""),
            (359.999_999_9, ""),
            (90.0, r#" rot="5400000""#),
            (-90.0, r#" rot="16200000""#),
        ] {
            assert_eq!(turn(degrees), written, "{degrees}");
        }
    }

    #[test]
    fn the_text_color_fills_the_font_reference() {
        let style: a::ShapeStyle = read_fragment(
            format!(r#"<dgm:style {DGM} {A}><a:lnRef idx="2"><a:scrgbClr r="0" g="0" b="0"/></a:lnRef><a:fillRef idx="1"><a:scrgbClr r="0" g="0" b="0"/></a:fillRef><a:effectRef idx="0"><a:scrgbClr r="0" g="0" b="0"/></a:effectRef><a:fontRef idx="minor"/></dgm:style>"#).as_bytes(),
        )
        .unwrap();
        let xml = style_xml(&style, Some(r#"<a:schemeClr val="lt1"/>"#));
        assert!(
            xml.contains(r#"<a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef>"#),
            "{xml}"
        );
    }
}
