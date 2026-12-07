//! How both apps mark a picture on a page that cannot be shown: the shared words and the
//! look's own picture-off icon ([`typecore_canvas::unshown`]).

use egui::Context;
use typecore_canvas::{UnshownMark, UnshownStyle};
use typecore_l10n::{Localizer, ScreenText};
use typecore_look::palette::colors_of;
use typecore_look::tokens::unshown;
use typecore_look::{Icon, IconSize, Look};

use crate::keys::PANELS_PAGE_PICTURE_UNSHOWN;

/// The words a picture that cannot be shown is marked with, in `l10n`'s language.
#[must_use]
pub fn unshown_words(l10n: &Localizer) -> ScreenText {
    l10n.text(PANELS_PAGE_PICTURE_UNSHOWN)
}

/// The mark of a picture that cannot be shown: `words` ([`unshown_words`]) beside the look's
/// picture-off icon at its 14 point size, in the look's colours and sizes for it (viewer.md
/// 「색」 and 「치수」 그릴 수 없는 그림), drawn for `ctx`'s screen.
#[must_use]
pub fn unshown_mark<'a>(look: &Look, ctx: &Context, words: &'a str) -> UnshownMark<'a> {
    let colors = colors_of(ctx);
    UnshownMark {
        words,
        icon: look
            .icon(ctx, Icon::ImageOff, IconSize::S14)
            .map(|texture| texture.id()),
        style: UnshownStyle {
            border: colors.unshown_border,
            border_width: unshown::BORDER_WIDTH,
            icon_ink: colors.unshown_icon,
            icon: unshown::ICON,
            inset: unshown::INSET,
            words_ink: colors.unshown_ink,
            words_left: unshown::WORDS_LEFT,
            words_right: unshown::WORDS_RIGHT,
            words_size: unshown::WORDS_SIZE,
            words_line: unshown::WORDS_LINE,
        },
    }
}
