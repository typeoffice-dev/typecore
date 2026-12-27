//! Clips, masks, groups and links.

use super::*;

#[test]
fn a_clip_is_a_user_space_clip_path_with_its_rule_and_edges() {
    let mut group = Group::new(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 10.0),
        solid("000000"),
    ))]);
    group.clip = Some(Clip {
        path: square(1.0, 1.0, 2.0),
        rule: FillRule::EvenOdd,
        edges: EdgeMode::Crisp,
    });
    let svg = written(vec![Item::Group(group)]);
    let doc = Document::parse(&svg).expect("parsed");
    let clip = only(&doc, "clipPath");
    assert_eq!(clip.attribute("clipPathUnits"), Some("userSpaceOnUse"));
    let path = clip.first_element_child().expect("a clip outline");
    assert_eq!(path.attribute("clip-rule"), Some("evenodd"));
    assert_eq!(path.attribute("shape-rendering"), Some("crispEdges"));
    let g = only(&doc, "g");
    assert_eq!(
        g.attribute("clip-path"),
        Some(format!("url(#{})", clip.attribute("id").expect("an id")).as_str())
    );
}

#[test]
fn a_mask_region_covers_what_the_mask_draws_and_states_its_kind() {
    let masked = |kind: MaskKind, items: Vec<Item>| {
        let mut group = Group::new(vec![Item::Path(PathItem::filled(
            square(0.0, 0.0, 50.0),
            solid("000000"),
        ))]);
        group.mask = Some(Box::new(Mask { kind, items }));
        Item::Group(group)
    };
    let svg = written(vec![
        masked(
            MaskKind::Alpha,
            vec![Item::Path(PathItem::filled(
                square(5.0, 6.0, 7.0),
                solid("FFFFFF"),
            ))],
        ),
        masked(MaskKind::Luminance, vec![]),
    ]);
    let doc = Document::parse(&svg).expect("parsed");
    let masks = elements(&doc, "mask");
    assert_eq!(masks.len(), 2);
    let region =
        |m: &Node| ["x", "y", "width", "height"].map(|a| m.attribute(a).unwrap_or("").to_owned());
    assert_eq!(masks[0].attribute("maskUnits"), Some("userSpaceOnUse"));
    assert_eq!(masks[0].attribute("mask-type"), Some("alpha"));
    assert_eq!(region(&masks[0]), ["5", "6", "7", "7"]);
    // A mask drawing nothing shows nothing: a region with no area.
    assert_eq!(masks[1].attribute("mask-type"), None);
    assert_eq!(region(&masks[1]), ["0", "0", "0", "0"]);
}

#[test]
fn a_group_writes_its_transform_opacity_key_and_link() {
    let mut group = Group::new(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 1.0),
        solid("000000"),
    ))]);
    group.transform = Affine::translate(3.0, 4.0);
    group.opacity = Opacity::new(0.75).expect("an opacity");
    group.key = Some(NodeKey::new("slide1/sp\"2").expect("a key"));
    group.link = Some(Link::Url("https://example.com/?a=1&b=2".to_owned()));
    let svg = written(vec![Item::Group(group)]);
    let doc = Document::parse(&svg).expect("parsed");
    let a = only(&doc, "a");
    assert_eq!(a.attribute("href"), Some("https://example.com/?a=1&b=2"));
    let g = only(&doc, "g");
    assert_eq!(g.parent_element(), Some(a));
    assert_eq!(g.attribute("transform"), Some("matrix(1 0 0 1 3 4)"));
    assert_eq!(g.attribute("opacity"), Some("0.75"));
    assert_eq!(g.attribute("data-key"), Some("slide1/sp\"2"));
}

/// A linked shape that paints nothing answers over its box, which draws nothing either.
#[test]
fn a_linked_group_that_paints_nothing_answers_over_its_area() {
    let mut group = Group::new(Vec::new());
    group.link_area = Some(Rect::new(1.0, 2.0, 30.0, 20.0));
    let unlinked = written(vec![Item::Group(group.clone())]);
    assert!(!unlinked.contains("<rect"), "{unlinked}");
    group.link = Some(Link::Url("https://example.com".to_owned()));
    let svg = written(vec![Item::Group(group)]);
    let doc = Document::parse(&svg).expect("parsed");
    let rect = only(&doc, "rect");
    let read = |name| rect.attribute(name);
    assert_eq!(read("fill"), Some("none"));
    assert_eq!(read("pointer-events"), Some("all"));
    let place = ["x", "y", "width", "height"].map(read);
    assert_eq!(place, [Some("1"), Some("2"), Some("30"), Some("20")]);
    assert!(rect.ancestors().any(|n| n.has_tag_name("a")));
}

#[test]
fn a_plain_group_writes_its_items_alone() {
    let group = Group::new(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 1.0),
        solid("000000"),
    ))]);
    let svg = written(vec![Item::Group(group)]);
    let doc = Document::parse(&svg).expect("parsed");
    assert!(elements(&doc, "g").is_empty());
    assert_eq!(elements(&doc, "path").len(), 1);
}

fn linked(link: Link) -> Result<String, SvgError> {
    let mut group = Group::new(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 1.0),
        solid("000000"),
    ))]);
    group.link = Some(link);
    write_svg(&list(vec![Item::Group(group)]), &[], &Names)
}

#[test]
fn a_move_inside_the_document_is_the_fragment_the_product_names() {
    let number = NonZeroU32::new(3).expect("non-zero");
    let show = |back| Jump::Product {
        kind: "custom-show",
        id: 2,
        back,
    };
    let cases = [
        (Jump::Part(number), "#slide-3"),
        (Jump::Next, "#next-slide"),
        (Jump::Previous, "#previous-slide"),
        (Jump::First, "#first-slide"),
        (Jump::Last, "#last-slide"),
        (Jump::End, "#end-show"),
        (Jump::LastViewed, "#last-viewed-slide"),
        (show(true), "#custom-show-2-return"),
        (show(false), "#custom-show-2"),
    ];
    for (jump, fragment) in cases {
        let svg = linked(Link::Internal(jump)).expect("written");
        assert!(svg.contains(&format!("<a href=\"{fragment}\">")), "{svg}");
    }
    let place = linked(Link::Anchor("results".to_owned())).expect("written");
    assert!(place.contains("<a href=\"#results\">"), "{place}");
    let nameless = |_: &Jump| None;
    let svg = write_svg(
        &list(vec![Item::Group({
            let mut group = Group::new(vec![Item::Path(PathItem::filled(
                square(0.0, 0.0, 1.0),
                solid("000000"),
            ))]);
            group.link = Some(Link::Internal(Jump::Next));
            group
        })]),
        &[],
        &nameless,
    )
    .expect("written");
    assert!(
        !svg.contains("<a "),
        "a move the product names no fragment for writes no link: {svg}"
    );
}

#[test]
fn an_action_to_run_writes_no_link_and_a_file_writes_its_path() {
    for run in [
        Run::Program("/Applications/Calculator.app".to_owned()),
        Run::Macro("Module1.Show".to_owned()),
        Run::OleVerb(0),
    ] {
        let svg = linked(Link::Run(run.clone())).expect("written");
        assert!(!svg.contains("<a "), "{run:?}: {svg}");
    }
    let svg = linked(Link::File("report.xlsx".to_owned())).expect("written");
    assert!(svg.contains("<a href=\"report.xlsx\">"), "{svg}");
    assert_eq!(
        linked(Link::File("javascript:x".to_owned())),
        Err(SvgError::UnsafeLink("javascript:x".to_owned()))
    );
}

#[test]
fn a_link_that_would_run_code_is_refused_however_it_is_spelt() {
    for url in [
        " JavaScript:alert(1)",
        "java\tscript:x",
        "data:text/html,x",
        "VBScript:x",
    ] {
        assert_eq!(
            linked(Link::Url(url.to_owned())),
            Err(SvgError::UnsafeLink(url.to_owned())),
            "{url:?}"
        );
    }
    for url in ["mailto:a@b.c", "file.pptx", "https://x/javascript:"] {
        assert!(linked(Link::Url(url.to_owned())).is_ok(), "{url:?}");
    }
}

#[test]
fn an_added_group_is_blended_plus_lighter_within_its_group() {
    let mut added = Group::new(vec![Item::Path(PathItem::filled(
        square(0.0, 0.0, 10.0),
        solid("FF0000"),
    ))]);
    added.compose = Compose::Plus;
    let svg = written(vec![Item::Group(Group::new(vec![Item::Group(added)]))]);
    let doc = Document::parse(&svg).expect("parsed");
    let styles: Vec<_> = elements(&doc, "g")
        .iter()
        .map(|g| g.attribute("style").unwrap_or("").to_owned())
        .collect();
    assert_eq!(
        styles,
        [
            "isolation:isolate",
            "mix-blend-mode:plus-lighter;isolation:isolate"
        ]
    );
}
