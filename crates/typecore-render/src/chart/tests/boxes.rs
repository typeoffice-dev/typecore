//! The boxes of a chart's text parts: the fill and border a title, an axis title, the
//! legend, a display units label and a trendline label state, drawn around the text as
//! PowerPoint 16.114 for Mac drew them (`testing/powerpoint-probes/not-drawn`, `boxes`).

use crate::chart::rig::{Rig, filled};

/// The probe frame, px: 648 x 333 pt.
const W: f64 = 864.0;
const H: f64 = 444.0;

const NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

fn look(rgb: &str) -> String {
    format!(
        r#"<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln w="25400"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></c:spPr>"#
    )
}

fn rich(text: &str, size: u32) -> String {
    format!(
        r#"<c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{size}"/></a:pPr><a:r><a:rPr lang="en-US" sz="{size}"/><a:t>{text}</a:t></a:r></a:p></c:rich></c:tx>"#
    )
}

fn values(scale: u32) -> String {
    let pts: String = [18, 30, 12, 26, 20]
        .iter()
        .enumerate()
        .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{}</c:v></c:pt>"#, v * scale))
        .collect();
    format!(
        r#"<c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="5"/>{pts}</c:numLit></c:val>"#
    )
}

/// `make_decks.py`'s `boxes_part`: a filled title, legend and axis title, with the display
/// units label or the trendline label where asked.
fn chart(legend: &str, units: bool, trend: bool) -> String {
    let scale = if units { 1000 } else { 1 };
    let trendline = if trend {
        format!(
            r#"<c:trendline><c:trendlineType val="linear"/><c:dispRSqr val="0"/><c:dispEq val="1"/><c:trendlineLbl><c:numFmt formatCode="General" sourceLinked="0"/>{}</c:trendlineLbl></c:trendline>"#,
            look("FF00FF")
        )
    } else {
        String::new()
    };
    let disp = if units {
        format!(
            r#"<c:dispUnits><c:builtInUnit val="thousands"/><c:dispUnitsLbl><c:layout/>{}</c:dispUnitsLbl></c:dispUnits>"#,
            look("FFFF00")
        )
    } else {
        String::new()
    };
    format!(
        concat!(
            r#"<c:chartSpace {ns}><c:roundedCorners val="0"/><c:chart><c:title>{title}<c:overlay val="0"/>{title_look}</c:title><c:autoTitleDeleted val="0"/><c:plotArea><c:layout/>"#,
            r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S1</c:v></c:tx><c:invertIfNegative val="0"/>{trend}{values}</c:ser><c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart>"#,
            r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/><c:noMultiLvlLbl val="0"/></c:catAx>"#,
            r#"<c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:title>{axis_title}<c:overlay val="0"/>{axis_look}</c:title><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/>{disp}</c:valAx>"#,
            r#"</c:plotArea><c:legend><c:legendPos val="{legend}"/><c:overlay val="0"/>{legend_look}</c:legend><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:chartSpace>"#,
        ),
        ns = NS,
        title = rich("Chart title", 1800),
        title_look = look("00FF00"),
        trend = trendline,
        values = values(scale),
        axis_title = rich("Axis title", 1400),
        axis_look = look("00FFFF"),
        disp = disp,
        legend = legend,
        legend_look = look("FFA500"),
    )
}

#[test]
fn every_text_part_draws_the_box_its_shape_properties_fill() {
    let rig = Rig::default();
    for (legend, units, trend, parts) in [
        ("r", false, false, vec!["00FF00", "FFA500", "00FFFF"]),
        (
            "t",
            true,
            false,
            vec!["00FF00", "FFA500", "00FFFF", "FFFF00"],
        ),
        (
            "l",
            false,
            true,
            vec!["00FF00", "FFA500", "00FFFF", "FF00FF"],
        ),
    ] {
        let space = Rig::chart_space(&chart(legend, units, trend));
        let data = rig.read(&space);
        let drawn = rig.draw_text(&data, W, H);
        for rgb in parts {
            let boxes = filled(&drawn, rgb);
            assert_eq!(boxes.len(), 1, "{legend} {rgb}");
            assert!(
                boxes[0].stroke.is_some(),
                "{legend} {rgb}: the box keeps its border"
            );
        }
    }
}

/// The title's box is centred over the frame and ends 40 px below its top, as PowerPoint
/// drew it (`readings.json` `boxes`: x 428 to 532 and y 58 to 88 on the slide, the frame at
/// 48 px, the fill's ink inside a 2 pt border). Its width and height follow the face, which
/// the rig sets in DejaVu Sans for Calibri.
#[test]
fn a_titles_box_stands_where_powerpoint_drew_it() {
    let rig = Rig::default();
    let space = Rig::chart_space(&chart("r", false, false));
    let data = rig.read(&space);
    let drawn = rig.draw_text(&data, W, H);
    let title = &filled(&drawn, "00FF00")[0].bounds;
    let centre = title.x + title.width / 2.0;
    assert!(
        (centre - ((428.0 + 532.0) / 2.0 - 48.0)).abs() < 1.0,
        "{title:?}"
    );
    assert!(
        (title.y + title.height - (88.0 - 48.0)).abs() < 1.5,
        "{title:?}"
    );
}
