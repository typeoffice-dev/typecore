//! Where a press on a run of text and the pointer coming onto it go (`a:hlinkClick` and
//! `a:hlinkMouseOver` of its properties), as links of the glyphs it is drawn with.

use typecore_draw::Link;
use typecore_model::relationship::Relationship;
use typecore_model::schema::a;
use typecore_text::applied::RunPaint;

use crate::resources::LinkTargets;

/// What the links of a body's runs are found through: the product's reading of a link, and the
/// relationships of the part the body is stated in.
#[derive(Clone, Copy)]
pub(crate) struct RunLinks<'p> {
    pub targets: &'p dyn LinkTargets,
    pub rels: &'p [Relationship],
}

impl RunLinks<'_> {
    /// Where a press on the glyphs of a run painted with `paint` and the pointer coming onto them
    /// go. A link whose scheme runs code is left out: no viewer follows one, a backend refuses a
    /// page that holds one, and words copied from a web page bring them (`javascript:void(0)`).
    pub(crate) fn of(&self, paint: &RunPaint<'_>) -> (Option<Link>, Option<Link>) {
        let link = |stated: Option<&a::Hyperlink>| {
            stated
                .and_then(|link| self.targets.link(link, self.rels))
                .filter(|link| !link.runs_code())
        };
        (link(paint.click), link(paint.hover))
    }
}

#[cfg(test)]
mod tests {
    use typecore_draw::Jump;

    use super::*;

    /// Reads a link's action as its address, and `next` as the move to the next page.
    struct Actions;

    impl LinkTargets for Actions {
        fn link(&self, link: &a::Hyperlink, _: &[Relationship]) -> Option<Link> {
            Some(match link.action.as_deref()? {
                "next" => Link::Internal(Jump::Next),
                action => Link::Url(action.to_owned()),
            })
        }
    }

    fn to(action: &str) -> a::Hyperlink {
        a::Hyperlink {
            action: Some(action.into()),
            ..a::Hyperlink::default()
        }
    }

    #[test]
    fn a_run_carries_the_links_it_states_and_none_that_runs_code() {
        let links = RunLinks {
            targets: &Actions,
            rels: &[],
        };
        let of = |click: Option<&str>, hover: Option<&str>| {
            let (click, hover) = (click.map(to), hover.map(to));
            links.of(&RunPaint {
                click: click.as_ref(),
                hover: hover.as_ref(),
                ..RunPaint::default()
            })
        };
        let next = Link::Internal(Jump::Next);
        let web = Link::Url("https://example.com/".to_owned());
        assert_eq!(of(None, None), (None, None));
        assert_eq!(
            of(Some("https://example.com/"), Some("next")),
            (Some(web), Some(next.clone()))
        );
        for code in ["javascript:void(0)", " JavaScript:alert(1)", "vbscript:x"] {
            assert_eq!(
                of(Some(code), Some("next")),
                (None, Some(next.clone())),
                "{code}"
            );
            assert_eq!(of(None, Some(code)), (None, None), "{code}");
        }
    }
}
