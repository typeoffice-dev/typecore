use super::*;
use crate::edit::support::apply_to;

const THEME: &str = "export const brand = \"#1F4E79\";\nexport const accent = brand;\n";
const SLIDE: &str = "import { Shape } from \"@typeslides/components\";\nimport { brand } from \"../theme\";\nimport { accent as tone } from \"../theme\";\n\nfunction Card({ fill = brand }) {\n  const style = { fill };\n  return <Card2 fill={style.fill}>{brand}</Card2>;\n}\n\nfunction Card2({ fill, children }) {\n  return <Shape fill={fill} name={tone}>{children}</Shape>;\n}\n\nexport default <Card />;\n";

fn modules() -> Vec<(&'static str, &'static str)> {
    vec![("theme.ts", THEME), ("slides/a.tsx", SLIDE)]
}

#[test]
fn an_exported_binding_is_renamed_in_its_importers() {
    let m = modules();
    let at = THEME.find("brand").unwrap();
    let patches = rename(&m, "theme.ts", at, "primary").unwrap();
    assert_eq!(
        apply_to("theme.ts", THEME, &patches),
        "export const primary = \"#1F4E79\";\nexport const accent = primary;\n"
    );
    let slide = apply_to("slides/a.tsx", SLIDE, &patches);
    assert!(
        slide.contains("import { primary } from \"../theme\";"),
        "{slide}"
    );
    assert!(
        slide.contains("function Card({ fill = primary })"),
        "{slide}"
    );
    assert!(slide.contains("{primary}</Card2>"), "{slide}");
    // Renaming at a use in the importer renames the export the same way.
    let at = SLIDE.find("{brand}").unwrap() + 1;
    assert_eq!(rename(&m, "slides/a.tsx", at, "primary").unwrap(), patches);
    // An aliased import keeps its local name.
    let accent = THEME.find("accent").unwrap();
    let slide = apply_to(
        "slides/a.tsx",
        SLIDE,
        &rename(&m, "theme.ts", accent, "second").unwrap(),
    );
    assert!(
        slide.contains("import { second as tone } from \"../theme\";"),
        "{slide}"
    );
    assert!(slide.contains("name={tone}"), "{slide}");
}

#[test]
fn a_shorthand_keeps_its_key_and_a_component_its_closing_tag() {
    let m = modules();
    let fill = SLIDE.find("fill = brand").unwrap();
    let slide = apply_to(
        "slides/a.tsx",
        SLIDE,
        &rename(&m, "slides/a.tsx", fill, "tint").unwrap(),
    );
    assert!(
        slide.contains("function Card({ fill: tint = brand })"),
        "{slide}"
    );
    assert!(slide.contains("const style = { fill: tint };"), "{slide}");
    let card2 = SLIDE.find("Card2 fill").unwrap();
    let slide = apply_to(
        "slides/a.tsx",
        SLIDE,
        &rename(&m, "slides/a.tsx", card2, "Panel").unwrap(),
    );
    assert!(
        slide.contains("<Panel fill={style.fill}>{brand}</Panel>"),
        "{slide}"
    );
    assert!(
        slide.contains("function Panel({ fill, children })"),
        "{slide}"
    );
}

#[test]
fn a_rename_that_would_capture_or_be_captured_is_refused() {
    let m = modules();
    let fill = SLIDE.find("fill = brand").unwrap();
    // `style` is bound in the same scope.
    assert!(rename(&m, "slides/a.tsx", fill, "style").is_err());
    // `brand` is used inside the function and would be captured.
    assert!(rename(&m, "slides/a.tsx", fill, "brand").is_err());
    assert!(rename(&m, "slides/a.tsx", fill, "a-b").is_err());
    let shape = SLIDE.find("<Shape").unwrap() + 1;
    assert!(rename(&m, "slides/a.tsx", shape, "Box").is_err());
}

#[test]
fn a_module_exports_its_own_bindings_and_what_it_exports_again() {
    let module = "import { Mark } from \"./Mark\";\nexport { Card } from \"./Card\";\nexport { Mark as Sign };\nexport const Tile = 1;\nexport function Row() {}\nconst Own = 2;\n";
    let holds = |name: &str| exports("components/index.ts", module, name).unwrap();
    for name in ["Card", "Sign", "Tile", "Row"] {
        assert!(holds(name), "{name}");
    }
    for name in ["Mark", "Own", "Absent"] {
        assert!(!holds(name), "{name}");
    }
    assert!(exports("a.ts", "export {", "Card").is_err());
}
