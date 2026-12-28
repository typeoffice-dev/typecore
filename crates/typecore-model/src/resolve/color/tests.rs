use typecore_ooxml::read_fragment;

use super::*;

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

fn palette() -> Palette {
    Palette {
        scheme: None,
        map: None,
    }
}

/// The places and red levels of the stops a gradient of `stops` stops, each a level redder
/// than the one before it, is painted with.
fn painted(stops: usize) -> Vec<(f64, u8)> {
    let list: String = (0..stops)
        .map(|i| {
            let pos = i * 100_000 / stops;
            let red = i * 255 / stops;
            format!(r#"<a:gs pos="{pos}"><a:srgbClr val="{red:02X}0000"/></a:gs>"#)
        })
        .collect();
    let fill = format!("<a:gradFill {NS}><a:gsLst>{list}</a:gsLst></a:gradFill>");
    let fill: a::GradientFillProperties = read_fragment(fill.as_bytes()).expect("a fill");
    let stops = palette().gradient_stops(&fill, None).expect("stops");
    stops.iter().map(|s| (s.position, s.color.rgb.r)).collect()
}

/// A theme's gradient is painted in every shape that names it.
#[test]
fn a_gradient_is_painted_with_a_bounded_number_of_stops() {
    assert_eq!(painted(0), []);
    assert_eq!(painted(1), [(0.0, 0)]);
    assert_eq!(painted(MOST_STOPS).len(), MOST_STOPS);
    let of_many = painted(40_000);
    assert_eq!(of_many.len(), MOST_STOPS);
    assert_eq!(of_many[0], (0.0, 0));
    assert_eq!(of_many[MOST_STOPS - 1], (99_997.0 / 100_000.0, 254));
    assert!(of_many.is_sorted_by(|a, b| a.0 < b.0 && a.1 <= b.1));
}

/// A theme's colour is resolved for everything drawn in it.
#[test]
fn a_colour_applies_a_bounded_number_of_transforms() {
    let resolved = |transforms: usize| {
        let shade = r#"<a:lumMod val="90000"/>"#.repeat(transforms);
        let color = format!(
            r#"<a:solidFill {NS}><a:srgbClr val="FF8040">{shade}</a:srgbClr></a:solidFill>"#
        );
        let fill: a::SolidColorFillProperties = read_fragment(color.as_bytes()).expect("a colour");
        palette().solid(&fill, None).expect("a resolved colour")
    };
    assert_ne!(resolved(1), resolved(0));
    assert_eq!(resolved(20_000), resolved(MOST_TRANSFORMS));
}
