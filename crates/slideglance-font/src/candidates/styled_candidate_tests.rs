use std::sync::Arc;

use crate::text_model::RunProperties;

use super::{FontCandidate, resolve_run_face};
use crate::font_report::FontStep;
use crate::{BufferFontResolver, FontResolver};

fn faces() -> BufferFontResolver {
    let files: Vec<Arc<Vec<u8>>> = [
        "MalgunGothic-Regular",
        "MalgunGothic-Bold",
        "YuGothic-Regular",
        "YuGothic-Bold",
        "MicrosoftYaHei-Regular",
        "MicrosoftYaHei-Bold",
        "MicrosoftJhengHei-Regular",
        "MicrosoftJhengHei-Bold",
        "Calibri-Regular",
        "Calibri-Bold",
    ]
    .iter()
    .map(|stem| {
        Arc::new(
            std::fs::read(format!(
                "{}/../../testing/fixtures/fonts/SlideglanceTest-Shape-{stem}.ttf",
                env!("CARGO_MANIFEST_DIR")
            ))
            .expect("font fixture"),
        )
    })
    .collect();
    let (resolver, refused) = BufferFontResolver::from_files(files.iter());
    assert!(refused.is_empty());
    resolver
}

/// A bold run that names no family of its own and reaches a family
/// through the theme's candidate draws in that family's bold face,
/// for every CJK script's family and for Latin alike (CJK equality:
/// Hang, Jpan, Hans, Hant). PowerPoint draws such runs in
/// MalgunGothicBold, YuGothic-Bold, MicrosoftYaHei-Bold,
/// MicrosoftJhengHeiBold and Calibri-Bold (usecases `product-plan-*`
/// slide 3 and slide 6).
#[test]
fn a_bold_run_reaching_a_candidate_draws_in_its_bold_face() {
    let resolver = faces();
    let bold = RunProperties {
        bold: Some(true),
        ..RunProperties::default()
    };
    let plain = RunProperties::default();
    for family in [
        "Malgun Gothic",
        "맑은 고딕",
        "Yu Gothic",
        "游ゴシック",
        "Microsoft YaHei",
        "微软雅黑",
        "Microsoft JhengHei",
        "微軟正黑體",
        "Calibri",
    ] {
        let candidates = [FontCandidate {
            name: family.to_owned(),
            step: FontStep::ThemeScript,
        }];
        let (face, _) = resolve_run_face(
            &resolver as &dyn FontResolver,
            &bold,
            None,
            None,
            Some(family),
            &candidates,
            "Ab",
        );
        assert_eq!(face.map(|f| f.weight()), Some(700), "{family}");
        let (face, _) = resolve_run_face(
            &resolver as &dyn FontResolver,
            &plain,
            None,
            None,
            Some(family),
            &candidates,
            "Ab",
        );
        assert_eq!(face.map(|f| f.weight()), Some(400), "{family}");
    }
}
