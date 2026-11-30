//! The document's math defaults, `m:mathPr`: the settings an equation falls back to
//! where its own properties are silent.

use super::*;

/// The document-wide math defaults of `m:mathPr`.
///
/// OMML keeps them beside the equations rather than inside them; MathML has
/// no document scope, so they land on the `<math>` element the converter
/// produces and on the tokens inside it.
#[derive(Debug, Default, Clone)]
pub(super) struct Defaults {
    /// CSS declarations for the `<math>` element, in the order they were
    /// read.
    pub(super) style: Vec<(&'static str, String)>,
    /// `m:defJc` and `m:wrapRight`, resolved to one alignment.
    pub(super) text_align: Option<&'static str>,
    /// `m:brkBin` and `m:brkBinSub`, resolved to one `linebreakstyle`.
    pub(super) line_break_style: Option<&'static str>,
    /// `m:smallFrac`: fractions are set at script size.
    pub(super) small_frac: bool,
    /// `m:dispDef`: the equations take the display-math defaults.
    pub(super) display: bool,
    /// `m:interSp`: the spacing between the equations of one paragraph.
    pub(super) inter_sp: Option<String>,
    /// `m:intLim`: where an integral puts its limits when `m:nary` does not
    /// say.
    pub(super) int_lim: Option<String>,
    /// `m:naryLim`: where any other n-ary operator puts its limits when
    /// `m:nary` does not say.
    pub(super) nary_lim: Option<String>,
    /// Whether the runs being converted name a function (`m:fName`),
    /// whose letters stay one upright name rather than a product of
    /// italic letters.
    pub(super) function_name: bool,
}

impl Defaults {
    /// Read `m:mathPr` from anywhere under `root`. A fragment that carries
    /// none takes the empty defaults.
    pub(super) fn read(root: Node<'_, '_>) -> Result<Self, MathError> {
        // An equation that does not say takes the display defaults:
        // PowerPoint 16.113 for Mac set both halves of a fraction in a
        // bare `m:oMath` at the text's 18 pt, not at script size.
        let mut defaults = Defaults {
            display: true,
            ..Defaults::default()
        };
        let Some(node) = find_first(root, "m:mathPr") else {
            return Ok(defaults);
        };
        let pr = Some(node);

        if let Some(font) = val(pr, "m:mathFont") {
            defaults.style.push(("font-family", font.to_string()));
        }
        defaults.line_break_style = line_break_style(val(pr, "m:brkBin"), val(pr, "m:brkBinSub"));
        defaults.small_frac = flag(pr, "m:smallFrac").unwrap_or(false);
        defaults.display = flag(pr, "m:dispDef").unwrap_or(true);
        for (name, property) in [
            ("m:lMargin", "margin-left"),
            ("m:rMargin", "margin-right"),
            ("m:preSp", "margin-top"),
            ("m:postSp", "margin-bottom"),
            // `m:intraSp` is the spacing between the lines of one equation,
            // which CSS calls the line height.
            ("m:intraSp", "line-height"),
        ] {
            if let Some(measure) = twips(pr, name)? {
                defaults.style.push((property, measure));
            }
        }
        defaults.inter_sp = twips(pr, "m:interSp")?;
        if let Some(indent) = twips(pr, "m:wrapIndent")? {
            // Wrapped lines are indented and the first line is not: a left
            // padding, with the first line pulled back out of it.
            defaults.style.push(("padding-left", indent.clone()));
            defaults.style.push(("text-indent", format!("-{indent}")));
        }
        if flag(pr, "m:wrapRight").unwrap_or(false) {
            // Wrapped lines run to the right margin. CSS aligns every line
            // of a block alike, so this is written as `text-align` and an
            // explicit `m:defJc` or `m:jc` overrides it below.
            defaults.text_align = Some("right");
        }
        if let Some(align) = val(pr, "m:defJc").and_then(justification) {
            defaults.text_align = Some(align);
        }
        defaults.int_lim = val(pr, "m:intLim").map(str::to_string);
        defaults.nary_lim = val(pr, "m:naryLim").map(str::to_string);
        Ok(defaults)
    }
}

/// Where a binary operator that is broken across lines puts its copy.
///
/// `m:brkBin` names the side. `m:brkBinSub` says what a subtraction does,
/// and only its `--` form, the sign repeated unchanged, is what MathML's
/// `linebreakstyle="duplicate"` means; the `-+` and `+-` forms change the
/// sign on the second line, which MathML has no keyword for.
pub(super) fn line_break_style(
    brk_bin: Option<&str>,
    brk_bin_sub: Option<&str>,
) -> Option<&'static str> {
    if brk_bin_sub == Some("--") {
        return Some("duplicate");
    }
    match brk_bin {
        Some("before") => Some("before"),
        Some("after") => Some("after"),
        Some("repeat") => Some("duplicate"),
        // No `m:brkBin` leaves the choice to the reader, which is what
        // omitting `linebreakstyle` means.
        _ => None,
    }
}

/// The CSS alignment of an `ST_Jc` justification.
pub(super) fn justification(value: &str) -> Option<&'static str> {
    match value {
        "left" => Some("left"),
        "right" => Some("right"),
        // `centerGroup` centres the group of equations rather than each
        // line, which CSS has one alignment for.
        "center" | "centerGroup" => Some("center"),
        // `ST_Jc` is a closed list; a value outside it leaves the alignment
        // to the reader rather than failing the equation.
        _ => None,
    }
}
