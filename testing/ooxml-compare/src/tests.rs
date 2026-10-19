#[test]
fn siblings_of_different_names_reordered_are_equal_only_in_name_order() {
    let a = br#"<m:mPr xmlns:m="urn:m"><m:mcs><m:mc/></m:mcs><m:cGpRule m:val="0"/><m:ctrlPr/></m:mPr>"#;
    let b = br#"<m:mPr xmlns:m="urn:m"><m:cGpRule m:val="0"/><m:mcs><m:mc/></m:mcs><m:ctrlPr/></m:mPr>"#;
    let (ta, tb) = (
        super::parse(a, None).unwrap(),
        super::parse(b, None).unwrap(),
    );
    assert!(!super::diff(&ta, &tb).is_empty());
    assert!(super::diff(&super::in_name_order(&ta), &super::in_name_order(&tb)).is_empty());
}

#[test]
fn siblings_of_one_name_reordered_still_differ_in_name_order() {
    let a = br#"<p xmlns="urn:x"><r>1</r><r>2</r><e/></p>"#;
    let b = br#"<p xmlns="urn:x"><r>2</r><r>1</r><e/></p>"#;
    let (ta, tb) = (
        super::parse(a, None).unwrap(),
        super::parse(b, None).unwrap(),
    );
    assert!(!super::diff(&super::in_name_order(&ta), &super::in_name_order(&tb)).is_empty());
}

#[test]
fn an_element_holding_text_keeps_its_order() {
    let a = br#"<p xmlns="urn:x">a<b/><i/></p>"#;
    let b = br#"<p xmlns="urn:x">a<i/><b/></p>"#;
    let (ta, tb) = (
        super::parse(a, None).unwrap(),
        super::parse(b, None).unwrap(),
    );
    assert!(!super::diff(&super::in_name_order(&ta), &super::in_name_order(&tb)).is_empty());
}

use super::*;

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

#[test]
fn prefixes_attribute_order_and_lexical_forms_are_normalized() {
    let x = format!(
        r#"<a:p xmlns:a="{A}"><a:pPr marL="0" algn="ctr" rtl="false"/>  <a:r><a:t> x </a:t></a:r></a:p>"#
    );
    let y = format!(
        r#"<d:p xmlns:d="{A}"><d:pPr rtl="0" algn="ctr" marL="00"/><d:r><d:t> x </d:t></d:r></d:p>"#
    );
    assert_eq!(diff_xml(x.as_bytes(), y.as_bytes()).unwrap(), vec![]);
}

#[test]
fn percent_and_universal_measure_forms_equal_their_integers() {
    assert_eq!(normalize_value("50%"), "50000");
    assert_eq!(normalize_value("1in"), "914400");
    assert_eq!(normalize_value("2.5cm"), "900000");
    assert_eq!(normalize_value("accent1"), "accent1");
}

#[test]
fn a_changed_value_a_lost_attribute_and_a_lost_child_are_reported() {
    let x =
        format!(r#"<a:p xmlns:a="{A}"><a:pPr algn="ctr" lvl="1"/><a:r><a:t>x</a:t></a:r></a:p>"#);
    let y = format!(r#"<a:p xmlns:a="{A}"><a:pPr algn="l"/></a:p>"#);
    let d = diff_xml(x.as_bytes(), y.as_bytes()).unwrap();
    assert!(d.iter().any(|d| d.path.ends_with("@algn")), "{d:?}");
    assert!(d.iter().any(|d| d.path.ends_with("@lvl")), "{d:?}");
    assert!(d.iter().any(|d| d.detail.contains("nothing")), "{d:?}");
}

#[test]
fn text_inside_a_text_element_keeps_its_spaces() {
    let x = format!(r#"<a:t xmlns:a="{A}"> x</a:t>"#);
    let y = format!(r#"<a:t xmlns:a="{A}">x</a:t>"#);
    assert_eq!(diff_xml(x.as_bytes(), y.as_bytes()).unwrap().len(), 1);
}

/// A package of one part, `ppt/x.xml`.
fn pkg(part: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("ppt/x.xml", zip::write::SimpleFileOptions::default())
        .unwrap();
    std::io::Write::write_all(&mut zip, part).unwrap();
    zip.finish().unwrap().into_inner()
}

#[test]
fn packages_differing_only_in_sibling_order_compare_as_child_order_only() {
    let a = pkg(br#"<p xmlns="urn:x"><b/><c v="1"/><d/></p>"#);
    let reordered = pkg(br#"<p xmlns="urn:x"><c v="1"/><b/><d/></p>"#);
    let changed = pkg(br#"<p xmlns="urn:x"><c v="2"/><b/><d/></p>"#);
    assert_eq!(compare_packages(&a, &a).unwrap(), Comparison::Same);
    assert_eq!(
        compare_packages(&a, &reordered).unwrap(),
        Comparison::ChildOrderOnly
    );
    let Comparison::Different(found) = compare_packages(&a, &changed).unwrap() else {
        panic!("a changed value is a difference");
    };
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].detail.contains("@v"), "{found:?}");
}

#[test]
fn ill_formed_parts_compare_by_bytes() {
    let bad = b"<a><b></a>";
    assert_eq!(diff_packages(&pkg(bad), &pkg(bad)).unwrap(), vec![]);
    assert_eq!(
        diff_packages(&pkg(bad), &pkg(b"<a><c></a>")).unwrap().len(),
        1
    );
}

#[test]
fn relative_targets_resolve_against_the_source_part() {
    assert_eq!(
        resolve("ppt/slides", "../media/image1.png"),
        "ppt/media/image1.png"
    );
    assert_eq!(
        resolve("ppt", "/ppt/theme/theme1.xml"),
        "ppt/theme/theme1.xml"
    );
}

/// A package holding one slide that shows a diagram: the slide relates the data part as
/// `data_id` and the drawing as `drawing_id`, and the data part's `dsp:dataModelExt` names
/// the slide relationship `named`.
fn diagram_package(drawing_id: &str, data_id: &str, named: &str) -> Vec<u8> {
    use std::io::Write;
    let slide_rels = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="{data_id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData" Target="../diagrams/data1.xml"/><Relationship Id="{drawing_id}" Type="http://schemas.microsoft.com/office/2007/relationships/diagramDrawing" Target="../diagrams/drawing1.xml"/></Relationships>"#
    );
    let data = format!(
        r#"<dgm:dataModel xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dgm:ptLst/><dgm:extLst><a:ext uri="http://schemas.microsoft.com/office/drawing/2008/diagram"><dsp:dataModelExt xmlns:dsp="http://schemas.microsoft.com/office/drawing/2008/diagram" relId="{named}" minVer="http://schemas.openxmlformats.org/drawingml/2006/diagram"/></a:ext></dgm:extLst></dgm:dataModel>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, content) in [
        ("ppt/slides/_rels/slide1.xml.rels", slide_rels.as_str()),
        ("ppt/diagrams/data1.xml", data.as_str()),
    ] {
        zip.start_file(name, options).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn a_diagram_data_part_names_its_drawing_by_the_slide_relationship_not_its_id() {
    let a = diagram_package("rId8", "rId4", "rId8");
    let b = diagram_package("rId2", "rIdA3", "rId2");
    assert_eq!(diff_packages(&a, &b).unwrap(), vec![]);
}

#[test]
fn a_diagram_data_part_naming_another_relationship_differs() {
    let a = diagram_package("rId8", "rId4", "rId8");
    let b = diagram_package("rId2", "rIdA3", "rIdA3");
    assert!(!diff_packages(&a, &b).unwrap().is_empty());
}
