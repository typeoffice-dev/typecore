use super::BareFamilyClaims;
use super::{BufferFontResolver, FontResolver};
use std::sync::Arc;

/// The fixture collection ships Regular, Bold, Light and Black in
/// that order, so a last-write-wins registration would draw a plain
/// run in Black.
#[test]
fn register_file_keeps_the_bare_family_on_the_regular_face() {
    let bytes = Arc::new(
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/SlideglanceTest.ttc"
        ))
        .expect("font fixture"),
    );
    let mut buffer = BufferFontResolver::new();
    let mut claims = BareFamilyClaims::new();
    buffer
        .register_file(&bytes, &mut claims)
        .expect("the fixture parses");
    assert!(
        claims.into_deferred().is_empty(),
        "regular claimed the bare name"
    );
    let bare = buffer.resolve("Slideglance Test").expect("bare family");
    assert_eq!(bare.weight(), 400);
    let bold = buffer
        .resolve("Slideglance Test Bold")
        .expect("suffixed alias");
    assert_eq!(bold.weight(), 700);
    let black = buffer
        .resolve("Slideglance Test Black")
        .expect("suffixed alias");
    assert_eq!(black.weight(), 900);
    assert!(
        Arc::ptr_eq(&bare.shared_data(), &bytes),
        "faces share the file instead of copying it"
    );
}

/// A lighter face spelling its typographic family in Korean,
/// Japanese, Simplified and Traditional Chinese is a weight of the
/// family in each of those languages, so none of those spellings
/// goes to it while the regular face is in the set, whichever file
/// comes last. `malgunsl.ttf` took `맑은 고딕` from `malgun.ttf` this
/// way, and PowerPoint draws a run naming `맑은 고딕` in the regular
/// (corpus `generated/inherit-korean` slide 1).
#[test]
fn a_localized_typographic_family_stays_on_the_regular_face() {
    let read = |file: &str| {
        Arc::new(
            std::fs::read(format!(
                "{}/../../testing/fixtures/fonts/{file}",
                env!("CARGO_MANIFEST_DIR")
            ))
            .expect("font fixture"),
        )
    };
    let regular = read("SlideglanceTest-Localized.ttf");
    let light = read("SlideglanceTest-LocalizedSemilight.ttf");
    for files in [[&regular, &light], [&light, &regular]] {
        let (buffer, refused) = BufferFontResolver::from_files(files);
        assert_eq!(refused.len(), 0);
        for name in [
            "Slideglance Test Localized",
            "슬라이드글랜스 시험체",
            "スライドグランス試験体",
            "幻灯片测试体",
            "投影片測試體",
        ] {
            let face = buffer.resolve(name).expect("bare family");
            assert_eq!(face.weight(), 400, "{name} went to the light face");
        }
        let light_face = buffer
            .resolve("슬라이드글랜스 시험체 Semilight")
            .expect("suffixed alias");
        assert_eq!(light_face.weight(), 300);
    }
}

/// The families whose lighter or slanted faces share a name with the
/// regular one, registered as a machine holds them, in file order and
/// reversed: every spelling of the bare family goes to the upright 400
/// face, and `Calibri Light`, the legacy family of both the Light and
/// the Light Italic, to the upright Light. PowerPoint draws a run
/// naming `맑은 고딕` in the regular (corpus `generated/inherit-korean`
/// slide 1) and one naming `Calibri Light` upright (corpus
/// `generated/inherit-greek` slide 1). Malgun Gothic, Yu Gothic,
/// Microsoft YaHei and Microsoft JhengHei are each checked in English
/// and in their own language (CJK equality).
#[test]
fn a_family_name_goes_to_the_face_nearest_the_plain_style() {
    let stems = [
        "MalgunGothic-Regular",
        "MalgunGothic-Semilight",
        "YuGothic-Regular",
        "YuGothic-Light",
        "MicrosoftYaHei-Regular",
        "MicrosoftYaHei-Light",
        "MicrosoftJhengHei-Regular",
        "MicrosoftJhengHei-Light",
        "Calibri-Regular",
        "Calibri-Light",
        "Calibri-LightItalic",
    ];
    let files: Vec<Arc<Vec<u8>>> = stems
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
    let reversed: Vec<Arc<Vec<u8>>> = files.iter().rev().cloned().collect();
    for order in [&files, &reversed] {
        let (buffer, refused) = BufferFontResolver::from_files(order.iter());
        assert_eq!(refused.len(), 0);
        for name in [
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
            let face = buffer.resolve(name).expect("bare family");
            assert_eq!(face.weight(), 400, "{name} went to a lighter face");
            assert!(!face.draws_italic(), "{name} went to an italic face");
        }
        let light = buffer.resolve("Calibri Light").expect("Calibri Light");
        assert_eq!(light.weight(), 300);
        assert!(
            !light.draws_italic(),
            "Calibri Light went to the Light Italic"
        );
    }
}

/// The fixture names Regular, Bold and Black through Macintosh
/// records alone and Light through both platforms, which is the
/// shape of Apple's bundled collections: a reader that decodes only
/// the Unicode records meets one face and hands it the bare name.
#[test]
fn a_collection_named_in_mac_roman_keeps_the_bare_family_on_the_regular_face() {
    let bytes = Arc::new(
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/SlideglanceTest-MacNames.ttc"
        ))
        .expect("font fixture"),
    );
    let mut buffer = BufferFontResolver::new();
    let mut claims = BareFamilyClaims::new();
    buffer
        .register_file(&bytes, &mut claims)
        .expect("the fixture parses");
    for (name, face) in claims.into_deferred() {
        buffer.insert_arc(name, face);
    }
    let bare = buffer.resolve("Slideglance Test").expect("bare family");
    assert_eq!(bare.weight(), 400, "the bare name is the regular face");
    for (alias, weight) in [
        ("Slideglance Test Bold", 700),
        ("Slideglance Test Light", 300),
        ("Slideglance Test Black", 900),
    ] {
        let face = buffer.resolve(alias).expect(alias);
        assert_eq!(face.weight(), weight, "{alias}");
    }
}

#[test]
fn regular_takes_the_bare_family_whatever_the_order() {
    for order in [[600_u16, 400], [400, 600]] {
        let mut claims = BareFamilyClaims::new();
        let mut registered: Vec<&str> = Vec::new();
        for w in order {
            let value = if w == 400 { "regular" } else { "semibold" };
            if claims.admit("Pretendard", Some("Pretendard"), w, &value) {
                registered.push(value);
            }
        }
        assert_eq!(registered, vec!["regular"], "order {order:?}");
        assert!(claims.into_deferred().is_empty(), "order {order:?}");
    }
}

#[test]
fn a_family_with_no_regular_face_falls_back_to_the_nearest_weight() {
    let mut claims = BareFamilyClaims::new();
    for (w, v) in [(900_u16, "black"), (500, "medium"), (700, "bold")] {
        assert!(!claims.admit("Pretendard", Some("Pretendard"), w, &v));
    }
    // 500 is nearest 400, and the bare name is handed out once.
    assert_eq!(
        claims.into_deferred(),
        vec![("Pretendard".to_string(), "medium")]
    );
}

#[test]
fn suffixed_aliases_are_never_held_back() {
    let mut claims = BareFamilyClaims::new();
    assert!(claims.admit("Pretendard Bold", Some("Pretendard"), 700, &"bold"));
    assert!(claims.admit("Pretendard-Bold", Some("Pretendard"), 700, &"bold"));
    assert!(claims.into_deferred().is_empty());
}

#[test]
fn a_face_reporting_no_family_claims_every_name() {
    let mut claims = BareFamilyClaims::new();
    assert!(claims.admit("Whatever", None, 900, &"x"));
    assert!(claims.into_deferred().is_empty());
}
