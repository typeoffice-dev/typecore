// Derived from deckmint (https://github.com/rebo/deckmint, commit
// 12fb82b3a1ff35d92f4b82e3aa3f4643ef360160), Copyright (c) 2026 deckmint
// contributors, MIT License. See LICENSE-deckmint.
//
// PowerPoint-specific post-processing for OMML equations.
//
// The raw OMML output from `mathml_to_omml::convert` is structurally correct
// but needs several adjustments before PowerPoint will render it properly:
//
// 1. Cambria Math font injection in every run and structural properties block
// 2. Wrapping in `<m:oMathPara>` with center-group justification

use std::sync::LazyLock;

use regex::{Error as RegexError, Regex};

use crate::MathError;

/// The font `<a:rPr>` fragment that PowerPoint expects in every math run.
const FONT_RPR: &str = r#"<a:rPr><a:latin typeface="Cambria Math" panose="02040503050406030204" pitchFamily="18" charset="0"/></a:rPr>"#;

/// The `<m:ctrlPr>` element injected into structural property blocks.
const CTRL_PR: &str = concat!(
    r#"<m:ctrlPr><a:rPr><a:latin typeface="Cambria Math" "#,
    r#"panose="02040503050406030204" pitchFamily="18" charset="0"/>"#,
    r#"</a:rPr></m:ctrlPr>"#,
);

/// A pattern compiled once, on first use. The patterns are literals, so
/// compilation cannot fail in practice; the `Result` keeps the failure a
/// value rather than a panic.
type Pattern = LazyLock<Result<Regex, RegexError>>;

/// `<m:oMath ...>...</m:oMath>`: the opening tag may carry attributes or a
/// namespace declaration. The body is matched lazily so the capture closes
/// on the element's own end tag; `m:oMath` never nests inside itself, and a
/// greedy body would run two sibling elements together into one capture
/// whose content carries a stray `</m:oMath>`.
static RE_OMATH: Pattern = LazyLock::new(|| Regex::new(r"(?s)<m:oMath(\s[^>]*)?>(.+?)</m:oMath>"));

fn pattern(re: &'static Pattern) -> Result<&'static Regex, MathError> {
    re.as_ref()
        .map_err(|e| MathError::Xml(format!("post-processing pattern: {e}")))
}

/// Apply all PowerPoint-specific post-processing to raw OMML output.
/// Returns the equation XML ready to embed inside a `<a:p>` paragraph.
pub fn postprocess_omml(raw_omml: &str) -> Result<String, MathError> {
    let s = inject_run_fonts(raw_omml);
    let s = inject_ctrl_pr(&s);
    wrap_omath_para(&s)
}

// ---------------------------------------------------------------------------
// Step 1a: Inject Cambria Math font into every <m:r> element
// ---------------------------------------------------------------------------

/// In every `<m:r>` run, add the DrawingML font block that pins Cambria Math.
///
/// `CT_R` sequences a run's children as `m:rPr?`, then the `w:EG_RPr` font
/// block, then the text, so the two property blocks stand side by side. The
/// font block therefore goes *after* `</m:rPr>` where the run carries math
/// properties, and directly after `<m:r>` where it carries none. `m:rPr` is
/// the run's math style - `m:scr` names the alphabet (double-struck,
/// fraktur, script, sans-serif, monospace), `m:sty` the weight and slope,
/// and `m:nor` marks the run as ordinary prose rather than maths - so
/// overwriting it would discard what the source markup asked for.
///
/// A run that already carries the font block is left alone, which keeps the
/// pass idempotent.
fn inject_run_fonts(omml: &str) -> String {
    const RUN: &str = "<m:r>";
    const RPR_OPEN: &str = "<m:rPr>";
    const RPR_CLOSE: &str = "</m:rPr>";
    const FONT_OPEN: &str = "<a:rPr>";

    // Rust regex has no lookahead, so the scan is done by hand.
    let mut result = String::with_capacity(omml.len() + 256);
    let mut pos = 0;
    while let Some(idx) = omml[pos..].find(RUN) {
        let after_run = pos + idx + RUN.len();
        let insert_at = if omml[after_run..].starts_with(RPR_OPEN) {
            match omml[after_run..].find(RPR_CLOSE) {
                // `m:rPr` holds self-closing property elements and never
                // another `m:rPr`, so the first end tag is this run's.
                Some(end) => after_run + end + RPR_CLOSE.len(),
                // An unterminated block: copy the remainder verbatim rather
                // than guess where the run's properties end.
                None => break,
            }
        } else {
            after_run
        };
        result.push_str(&omml[pos..insert_at]);
        if !omml[insert_at..].starts_with(FONT_OPEN) {
            result.push_str(FONT_RPR);
        }
        pos = insert_at;
    }
    result.push_str(&omml[pos..]);
    result
}

// ---------------------------------------------------------------------------
// Step 1b: Inject <m:ctrlPr> into structural property blocks
// ---------------------------------------------------------------------------

/// The structural property element names that need a `<m:ctrlPr>` child.
const STRUCT_PR_TAGS: &[&str] = &[
    "m:fPr",
    "m:sSupPr",
    "m:sSubPr",
    "m:radPr",
    "m:dPr",
    "m:eqArrPr",
    "m:limLowPr",
    "m:limUppPr",
    "m:accPr",
    "m:barPr",
    "m:groupChrPr",
    "m:borderBoxPr",
    "m:funcPr",
    "m:phantPr",
    "m:sPrePr",
    "m:boxPr",
    "m:naryPr",
];

/// For each structural properties block (e.g. `<m:fPr>...</m:fPr>`), ensure it
/// contains a `<m:ctrlPr>` element. If one already exists, leave it alone.
fn inject_ctrl_pr(omml: &str) -> String {
    let mut result = omml.to_string();

    for tag in STRUCT_PR_TAGS {
        let open = format!("<{tag}>");
        let close = format!("</{tag}>");

        // Find each occurrence of this properties block
        let mut search_from = 0;
        while let Some(pos) = result[search_from..].find(&open) {
            let start = search_from + pos;
            let Some(end) = result[start..].find(&close).map(|pos| start + pos) else {
                break;
            };

            let block = &result[start + open.len()..end];

            if block.contains("<m:ctrlPr>") {
                search_from = end + close.len();
            } else {
                // Insert <m:ctrlPr> just before the closing tag
                let insert_pos = end;
                result.insert_str(insert_pos, CTRL_PR);
                // Advance past what we just inserted
                search_from = insert_pos + CTRL_PR.len() + close.len();
            }
        }
    }

    result
}

// ---------------------------------------------------------------------------
// Step 2: Wrap in <m:oMathPara>
// ---------------------------------------------------------------------------

/// Wrap the `<m:oMath ...>` element in an `<m:oMathPara>` with center-group
/// justification, preserving the inner content.
fn wrap_omath_para(omml: &str) -> Result<String, MathError> {
    let Some(caps) = pattern(&RE_OMATH)?.captures(omml) else {
        // If we can't find the expected structure, return as-is
        return Ok(omml.to_string());
    };
    let inner = caps.get(2).map_or("", |m| m.as_str());
    Ok(format!(
        concat!(
            r#"<m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">"#,
            r#"<m:oMathParaPr><m:jc m:val="centerGroup"/></m:oMathParaPr>"#,
            r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">"#,
            "{}",
            "</m:oMath>",
            "</m:oMathPara>",
        ),
        inner
    ))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_run_font_injection_keeps_existing_rpr() {
        let input = r#"<m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>x</m:t></m:r>"#;
        let result = inject_run_fonts(input);
        assert_eq!(
            result,
            format!(r#"<m:r><m:rPr><m:sty m:val="p"/></m:rPr>{FONT_RPR}<m:t>x</m:t></m:r>"#)
        );
    }

    #[test]
    fn test_run_font_injection_keeps_the_nor_flag() {
        let input = "<m:r><m:rPr><m:nor/></m:rPr><m:t>hi</m:t></m:r>";
        let result = inject_run_fonts(input);
        assert_eq!(
            result,
            format!("<m:r><m:rPr><m:nor/></m:rPr>{FONT_RPR}<m:t>hi</m:t></m:r>")
        );
    }

    #[test]
    fn test_run_font_injection_inserts_missing_rpr() {
        let input = "<m:r><m:t>x</m:t></m:r>";
        let result = inject_run_fonts(input);
        assert_eq!(result, format!("<m:r>{FONT_RPR}<m:t>x</m:t></m:r>"));
    }

    #[test]
    fn test_run_font_injection_is_idempotent() {
        let input = r#"<m:r><m:rPr><m:scr m:val="double-struck"/></m:rPr><m:t>R</m:t></m:r><m:r><m:t>x</m:t></m:r>"#;
        let once = inject_run_fonts(input);
        assert_eq!(once, inject_run_fonts(&once));
        assert_eq!(once.matches("<a:rPr>").count(), 2, "{once}");
    }

    #[test]
    fn test_run_font_injection_leaves_an_unterminated_rpr_alone() {
        let input = "<m:r><m:rPr><m:t>x</m:t></m:r>";
        assert_eq!(inject_run_fonts(input), input);
    }

    #[test]
    fn test_omath_capture_stops_at_its_own_end_tag() {
        let two = concat!(
            "<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>",
            "<m:oMath><m:r><m:t>y</m:t></m:r></m:oMath>",
        );
        let result = wrap_omath_para(two).unwrap();
        // The wrapped body is one element's content, with no stray end tag.
        assert!(!result.contains("</m:oMath><m:oMath>"), "{result}");
        assert_eq!(result.matches("</m:oMath>").count(), 1, "{result}");
        assert!(result.contains("<m:t>x</m:t>"), "{result}");
    }

    #[test]
    fn test_ctrl_pr_injection() {
        let input = "<m:fPr><m:type m:val=\"bar\"/></m:fPr>";
        let result = inject_ctrl_pr(input);
        assert!(result.contains("<m:ctrlPr>"));
        assert!(result.contains("Cambria Math"));
    }

    #[test]
    fn test_ctrl_pr_not_duplicated() {
        let input = "<m:fPr><m:ctrlPr><a:rPr/></m:ctrlPr></m:fPr>";
        let result = inject_ctrl_pr(input);
        // Should still have exactly one ctrlPr
        assert_eq!(result.matches("<m:ctrlPr>").count(), 1);
    }

    #[test]
    fn test_omath_para_wrapping() {
        let input = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath>"#;
        let result = wrap_omath_para(input).unwrap();
        assert!(result.contains("<m:oMathPara"));
        assert!(result.contains("<m:oMathParaPr>"));
        assert!(result.contains("centerGroup"));
    }

    #[test]
    fn test_postprocess_full_pipeline() {
        let input = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath>"#;
        let result = postprocess_omml(input).unwrap();
        assert!(result.starts_with("<m:oMathPara"));
        assert!(result.contains("Cambria Math"));
        assert!(result.contains("<m:oMathPara"));
        assert!(result.ends_with("</m:oMathPara>"));
    }
}
