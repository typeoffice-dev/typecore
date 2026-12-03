//! The harness of the trials that set equations in Cambria Math and compare them with
//! what PowerPoint drew with it.
//!
//! Cambria Math is not redistributable, so the trials look for `Cambria.ttc` in
//! `testing/fixtures/fonts`, then in the font cache (`$TYPECORE_FONTS`, or `target/fonts`
//! at the workspace root), then where Office or the system installs it. They are
//! `libtest-mimic` trials listed in every build: where the face is absent each is ignored
//! with the reason printed, so a run says how many did not run, and
//! `TYPECORE_REQUIRE_FONTS` turns the absence into a failure on a runner that is
//! supposed to have it.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::slice;

pub use libtest_mimic::Failed;
use libtest_mimic::{Arguments, Trial};
use typecore_math::typeset::MathFace;

/// The collection's file name in the repository's folders.
const CAMBRIA: &str = "Cambria.ttc";

/// Where Office and the systems put Cambria.
const PLACES: [&str; 3] = [
    "/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts/Cambria.ttc",
    "/Library/Fonts/Cambria.ttc",
    "C:\\Windows\\Fonts\\cambria.ttc",
];

/// One trial: its name and the check it runs on Cambria's bytes.
pub type Check = (&'static str, fn(&[u8]) -> Result<(), Failed>);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every place looked in, in order: the fixtures, the font cache, then Office and the
/// systems.
#[must_use]
pub fn candidates() -> Vec<PathBuf> {
    let cache = env::var_os("TYPECORE_FONTS")
        // The earlier name answers for one release.
        .or_else(|| env::var_os("SLIDEGLANCE_FONTS"))
        .map_or_else(|| root().join("target/fonts"), PathBuf::from);
    let mut paths = vec![
        root().join("testing/fixtures/fonts").join(CAMBRIA),
        cache.join(CAMBRIA),
    ];
    paths.extend(PLACES.iter().map(PathBuf::from));
    paths
}

/// Cambria's bytes, from the first place that has them.
#[must_use]
pub fn cambria() -> Option<Vec<u8>> {
    candidates().iter().find_map(|p| fs::read(p).ok())
}

fn fonts_required() -> bool {
    env::var_os("TYPECORE_REQUIRE_FONTS").is_some()
        || env::var_os("SLIDEGLANCE_REQUIRE_FONTS").is_some()
}

/// The collection's face that carries a `MATH` table.
///
/// # Panics
///
/// When no face of the first four does, which a file that is not Cambria is.
#[must_use]
pub fn math_index(bytes: &[u8]) -> u32 {
    (0..4)
        .find(|i| MathFace::new(bytes, *i).is_ok())
        .expect("the collection holds Cambria Math")
}

/// Runs `checks` as the test binary's trials, each ignored with the reason printed where
/// Cambria is absent, and exits with their result.
pub fn run(checks: Vec<Check>) -> ! {
    let args = Arguments::from_args();
    let bytes = cambria();
    let required = fonts_required();
    let absent = bytes.is_none().then(|| {
        format!(
            "Cambria Math is not installed here (looked in {}); these cases compare \
             against PowerPoint's own face",
            candidates()
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
    });
    let ignored = absent.is_some() && !required;
    let trials = checks
        .into_iter()
        .map(|(name, check)| {
            if ignored && !args.list {
                println!("{name}: ignored: {}", absent.as_deref().unwrap_or_default());
            }
            let bytes = bytes.clone();
            let why = absent.clone();
            Trial::test(name, move || match (&bytes, &why) {
                (Some(bytes), _) => check(bytes),
                (None, Some(why)) if required => Err(format!(
                    "TYPECORE_REQUIRE_FONTS is set, so this runner was supposed to have the \
                     face. {why}"
                )
                .into()),
                (None, why) => Err(why.clone().unwrap_or_default().into()),
            })
            .with_ignored_flag(ignored)
        })
        .collect();
    libtest_mimic::run(&args, trials).exit()
}

/// `<m:oMath>` holding `body`, its namespace declared.
#[must_use]
pub fn o_math(body: &str) -> String {
    format!(
        "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">{body}</m:oMath>"
    )
}

/// A math run of `t`.
#[must_use]
pub fn r(t: &str) -> String {
    format!("<m:r><m:t>{t}</m:t></m:r>")
}

/// `inner` between parentheses.
#[must_use]
pub fn d(inner: &str) -> String {
    format!("<m:d><m:e>{inner}</m:e></m:d>")
}

/// `num` over `den`.
#[must_use]
pub fn frac(num: &str, den: &str) -> String {
    format!("<m:f><m:num>{num}</m:num><m:den>{den}</m:den></m:f>")
}

/// A one-column matrix of a run per row.
#[must_use]
pub fn column(rows: &[&str]) -> String {
    matrix(&rows.iter().map(slice::from_ref).collect::<Vec<_>>())
}

/// A matrix of a run per cell.
#[must_use]
pub fn matrix(rows: &[&[&str]]) -> String {
    let mut body = String::new();
    for row in rows {
        body.push_str("<m:mr>");
        for cell in *row {
            body.push_str("<m:e>");
            body.push_str(&r(cell));
            body.push_str("</m:e>");
        }
        body.push_str("</m:mr>");
    }
    format!("<m:m>{body}</m:m>")
}

/// `base` to the `script`.
#[must_use]
pub fn sup(base: &str, script: &str) -> String {
    format!("<m:sSup><m:e>{base}</m:e><m:sup>{script}</m:sup></m:sSup>")
}

/// `base` sub `script`.
#[must_use]
pub fn sub(base: &str, script: &str) -> String {
    format!("<m:sSub><m:e>{base}</m:e><m:sub>{script}</m:sub></m:sSub>")
}

/// A sum from `i=1` to `n` of `body`, its limits at `loc`.
#[must_use]
pub fn nary(loc: &str, body: &str) -> String {
    format!(
        "<m:nary><m:naryPr><m:chr m:val=\"\u{2211}\"/><m:limLoc m:val=\"{loc}\"/></m:naryPr>\
         <m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{body}</m:e></m:nary>",
        r("i=1"),
        r("n")
    )
}

/// The square root of `body`, its degree hidden.
#[must_use]
pub fn rad(body: &str) -> String {
    format!("<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{body}</m:e></m:rad>")
}

/// `actual` within `tolerance` of the `expected` PowerPoint measured, or a failure naming
/// `what`.
///
/// # Errors
///
/// When it is not.
pub fn close(actual: f64, expected: f64, tolerance: f64, what: &str) -> Result<(), Failed> {
    if (actual - expected).abs() <= tolerance {
        Ok(())
    } else {
        Err(
            format!("{what}: {actual:.3} is not the measured {expected} (within {tolerance})")
                .into(),
        )
    }
}
