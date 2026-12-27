//! What an app hands its panels every frame besides the build and the view state (viewer.md
//! 「공용 패널」 `PanelEnv`): the look its widgets draw in, the UI language's text, the window's
//! form, and which font groups a page waiting for them waits for the user to confirm.

use typecore_l10n::{Key, Localizer};
use typecore_look::Look;
use typecore_look::form::Form;

/// The rest of what the panels draw with in one frame.
#[derive(Clone, Copy)]
pub struct PanelEnv<'a> {
    /// The look: its tokens, UI fonts and icons.
    pub look: &'a Look,
    /// The UI language's text.
    pub l10n: &'a Localizer,
    /// The window's form: desktop, tablet or phone, its width class and orientation.
    pub form: Form,
    /// Which font groups wait for the user to confirm their fetch.
    pub waits: &'a dyn FontWaits,
}

/// What the app knows of the font groups a page waits for.
pub trait FontWaits {
    /// Whether one of `groups` waits for the user to confirm its fetch, so a page waiting for
    /// them is marked with the fonts icon rather than hatched as one whose faces are on their way.
    fn waits_for_user(&self, groups: &[String]) -> bool;
}

/// The keys of the sentences about the font groups an app fetches on confirmation, in the
/// product's words: every app of the product shows the same ones.
#[derive(Debug)]
pub struct FontTexts {
    /// The bar that asks before a group is fetched.
    pub download_message: Key,
    /// The question before a show, an export or a print: which pages need which group.
    pub confirm_message: Key,
    /// What starting without the groups shows.
    pub confirm_hint: Key,
    /// The card in the place of a page whose group was not fetched, and what draws it.
    pub missing_title: Key,
    pub missing_title_hint: Key,
    /// The card in the place of a page whose faces are on their way, and when it is drawn.
    pub downloading_title: Key,
    pub downloading_title_hint: Key,
    /// 「모두 받기」 of the settings and its description.
    pub fetch_all: Key,
    pub fetch_all_description: Key,
    /// 「컴퓨터에 설치된 글꼴 사용」 of the settings and its description.
    pub installed_fonts: Key,
    pub installed_fonts_description: Key,
    /// Why a font the document supplies was not read: its file is not there, or the document was
    /// saved with the embedding off.
    pub unread_missing: Key,
    pub unread_not_enabled: Key,
}
