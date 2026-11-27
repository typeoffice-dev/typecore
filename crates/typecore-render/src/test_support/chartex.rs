//! Extended chart parts (`cx:chartSpace`) written as XML for the drawing tests.

use typecore_model::schema::cx;

use super::part;

/// An extended chart part of `data` (the `cx:data` elements), `chart` (the `cx:chart`
/// element's content) and `space` (what follows `cx:chart` in the chart space).
pub fn space(data: &str, chart: &str, space: &str) -> cx::ChartSpace {
    let xml = format!(
        concat!(
            r#"<cx:chartSpace xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
            r#"xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex">"#,
            r#"<cx:chartData>{}</cx:chartData><cx:chart>{}</cx:chart>{}</cx:chartSpace>"#,
        ),
        data, chart, space
    );
    part(&xml)
}

/// A `cx:data` of id 0 holding the leaf-first category `levels` and `values`.
pub fn data_of(levels: &[Vec<String>], values: &[f64]) -> String {
    let mut out = String::from(r#"<cx:data id="0">"#);
    if !levels.is_empty() {
        out.push_str(r#"<cx:strDim type="cat">"#);
        for level in levels {
            out.push_str(&format!(r#"<cx:lvl ptCount="{}">"#, level.len()));
            for (i, t) in level.iter().enumerate() {
                out.push_str(&format!(r#"<cx:pt idx="{i}">{t}</cx:pt>"#));
            }
            out.push_str("</cx:lvl>");
        }
        out.push_str("</cx:strDim>");
    }
    out.push_str(&format!(
        r#"<cx:numDim type="val"><cx:lvl ptCount="{}">"#,
        values.len()
    ));
    for (i, v) in values.iter().enumerate() {
        out.push_str(&format!(r#"<cx:pt idx="{i}">{v}</cx:pt>"#));
    }
    out.push_str("</cx:lvl></cx:numDim></cx:data>");
    out
}

/// A plot area of one series of `layout` reading data 0, stating `inner` inside the series
/// after its data labels, and `axes` after the region.
pub fn plot(layout: &str, inner: &str, axes: &str) -> String {
    format!(
        r#"<cx:plotArea><cx:plotAreaRegion><cx:series layoutId="{layout}"><cx:dataLabels/><cx:dataId val="0"/>{inner}</cx:series></cx:plotAreaRegion>{axes}</cx:plotArea>"#
    )
}
