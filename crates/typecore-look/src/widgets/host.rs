//! The one place each app shows its message bars, its dialogs and its status popovers
//! (viewer.md 「화면 원칙」: 메시지 막대와 대화상자는 각각 한 곳에서 처리한다).
//!
//! A host holds what is shown, never what it does: a bar's buttons and a dialog are values of
//! the app's own type, which the host hands back when the user presses one, so the behaviour
//! stays with the app's command table. A bar keeps its text as a [`Message`] (a key and its
//! values) and a button as a [`Key`], and writes them in the UI language each frame, so a
//! language switch reaches what is shown.
//!
//! Bound: one bar, one dialog and one popover. Posting a bar replaces the one shown (viewer.md
//! 「창 구성」: 한 번에 하나); opening a dialog replaces the one open, and so does opening a
//! popover.

use egui::{
    Context, Frame, Id, Key as EguiKey, Popup, PopupCloseBehavior, RectAlign, Response, Ui,
    UiBuilder,
};
use typecore_l10n::{Key, Localizer, Message, ScreenText};

use super::dialog::{Dialog, DialogButton, DialogKind, DialogSize};
use super::message::{MessageBar, MessageKind};
use crate::tokens::message::PAGE_GAP;
use crate::{Icon, Look};

/// A button of a posted bar: its text and what pressing it means to the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarAction<A> {
    /// Its text.
    pub text: Key,
    /// What the app does when it is pressed.
    pub action: A,
    /// Whether it is the primary button, as 「받기」 is.
    pub primary: bool,
}

/// A message bar as an app posts it.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar<A> {
    /// What it says.
    pub kind: MessageKind,
    /// Its text, written in the UI language when it is drawn.
    pub message: Message,
    /// Its buttons, in order.
    pub actions: Vec<BarAction<A>>,
    /// Whether it has a close button.
    pub closable: bool,
    /// The icon in place of its kind's, as 「글꼴 받기 확인」's `text_font` is.
    pub icon: Option<Icon>,
    /// How far what it tells of is, 0 to 1, drawn as a progress bar after its text.
    pub progress: Option<f32>,
    /// What a press on the bar itself means, outside its buttons; none for a bar that takes no
    /// press.
    pub press: Option<A>,
}

impl<A> Bar<A> {
    /// A bar of `kind` saying `message`, with no buttons.
    #[must_use]
    pub fn new(kind: MessageKind, message: impl Into<Message>) -> Self {
        Bar {
            kind,
            message: message.into(),
            actions: Vec::new(),
            closable: false,
            icon: None,
            progress: None,
            press: None,
        }
    }

    /// Draws `icon` in place of its kind's.
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Draws a progress bar after its text, filled to `done` (0 to 1).
    #[must_use]
    pub fn progress(mut self, done: f32) -> Self {
        self.progress = Some(done);
        self
    }

    /// Adds the secondary button `text`, meaning `action`.
    #[must_use]
    pub fn action(mut self, text: Key, action: A) -> Self {
        self.actions.push(BarAction {
            text,
            action,
            primary: false,
        });
        self
    }

    /// Adds the primary button `text`, meaning `action`.
    #[must_use]
    pub fn primary_action(mut self, text: Key, action: A) -> Self {
        self.actions.push(BarAction {
            text,
            action,
            primary: true,
        });
        self
    }

    /// Gives the bar a close button.
    #[must_use]
    pub fn closable(mut self) -> Self {
        self.closable = true;
        self
    }

    /// Makes the bar itself a button meaning `action`, as the bar of a long job that opens the
    /// job's page.
    #[must_use]
    pub fn on_press(mut self, action: A) -> Self {
        self.press = Some(action);
        self
    }
}

/// What the user did with the bar shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BarOutcome<A> {
    /// Pressed the button, or the bar itself, meaning this.
    Action(A),
    /// Closed it.
    Closed,
}

/// The message bar host: the one bar shown, over the top of the area it is drawn in.
#[derive(Clone, Debug, PartialEq)]
pub struct MessageHost<A> {
    shown: Option<Bar<A>>,
}

impl<A> Default for MessageHost<A> {
    fn default() -> Self {
        MessageHost { shown: None }
    }
}

impl<A: Clone> MessageHost<A> {
    /// Shows `bar` in place of the bar shown.
    pub fn post(&mut self, bar: Bar<A>) {
        self.shown = Some(bar);
    }

    /// Takes the bar away.
    pub fn clear(&mut self) {
        self.shown = None;
    }

    /// The bar shown.
    #[must_use]
    pub fn shown(&self) -> Option<&Bar<A>> {
        self.shown.as_ref()
    }

    /// Draws the bar shown over the top of `ui`'s area, as wide as it, after what `ui` drew
    /// already, so it lies over it, as it lies over the page area. A press on a button, on the
    /// close button or on a bar that takes one takes the bar away and answers what it meant.
    pub fn show(&mut self, ui: &mut Ui, look: &Look, l10n: &Localizer) -> Option<BarOutcome<A>> {
        let area = ui.max_rect();
        let mut child = ui.new_child(UiBuilder::new().max_rect(area).id_salt("message host"));
        self.draw(&mut child, look, l10n)
    }

    /// Draws the bar shown above the page `ui` draws next, which begins [`PAGE_GAP`] under it
    /// (「뷰어 · 최근 목록을 읽을 수 없음」), whatever space `ui` puts between its items. Answers as
    /// [`MessageHost::show`] does.
    pub fn show_above_page(
        &mut self,
        ui: &mut Ui,
        look: &Look,
        l10n: &Localizer,
    ) -> Option<BarOutcome<A>> {
        let stands = self.shown.is_some();
        let outcome = self.draw(ui, look, l10n);
        if stands {
            ui.add_space(PAGE_GAP - ui.spacing().item_spacing.y);
        }
        outcome
    }

    /// Draws the bar shown at the top of what `ui` draws next, taking its height, so what
    /// follows stands below it, `ui`'s own space between items apart (a band of bars). Answers
    /// as [`MessageHost::show`] does.
    pub fn show_in_flow(
        &mut self,
        ui: &mut Ui,
        look: &Look,
        l10n: &Localizer,
    ) -> Option<BarOutcome<A>> {
        self.draw(ui, look, l10n)
    }

    fn draw(&mut self, ui: &mut Ui, look: &Look, l10n: &Localizer) -> Option<BarOutcome<A>> {
        let bar = self.shown.as_ref()?;
        let mut widget = MessageBar::new(look, l10n, bar.kind, l10n.message(&bar.message));
        for a in &bar.actions {
            widget = if a.primary {
                widget.primary_action(l10n.text(a.text))
            } else {
                widget.action(l10n.text(a.text))
            };
        }
        if bar.closable {
            widget = widget.closable();
        }
        if let Some(icon) = bar.icon {
            widget = widget.icon(icon);
        }
        if let Some(done) = bar.progress {
            widget = widget.progress(done);
        }
        if bar.press.is_some() {
            widget = widget.pressable();
        }
        let answer = widget.show(ui);
        let outcome = match (answer.action, answer.closed) {
            (Some(i), _) => bar
                .actions
                .get(i)
                .map(|a| BarOutcome::Action(a.action.clone())),
            (None, true) => Some(BarOutcome::Closed),
            (None, false) => bar
                .press
                .clone()
                .filter(|_| answer.pressed)
                .map(BarOutcome::Action),
        };
        if outcome.is_some() {
            self.shown = None;
        }
        outcome
    }
}

/// What a dialog looks like: its title, its width and its buttons. The app makes it from its
/// dialog value each frame.
#[derive(Clone, Debug)]
pub struct DialogSpec {
    /// Its title.
    pub title: ScreenText,
    /// Its kind, which sets its width when it has no measured size.
    pub kind: DialogKind,
    /// Its buttons, the primary one last.
    pub buttons: Vec<DialogButton>,
}

impl DialogSpec {
    /// This dialog at its measured `size`.
    #[must_use]
    pub fn measured(self, size: DialogSize) -> DialogLayout {
        DialogLayout {
            spec: self,
            size: Some(size),
        }
    }
}

/// A dialog's [`DialogSpec`] with the size it is measured at, if it is.
#[derive(Clone, Debug)]
pub struct DialogLayout {
    /// Its title, kind and buttons.
    pub spec: DialogSpec,
    /// Its measured size; `None` takes its kind's width.
    pub size: Option<DialogSize>,
}

impl From<DialogSpec> for DialogLayout {
    fn from(spec: DialogSpec) -> Self {
        DialogLayout { spec, size: None }
    }
}

/// What the user did with the dialog open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogOutcome<D> {
    /// Pressed the button at this index of its buttons.
    Pressed(D, usize),
    /// Closed it with Esc or a press outside it.
    Dismissed(D),
}

/// The dialog host: the one dialog open, a value of the app's own type that holds what the
/// dialog edits (a file name, a checkbox).
#[derive(Clone, Debug, PartialEq)]
pub struct DialogHost<D> {
    open: Option<D>,
}

impl<D> Default for DialogHost<D> {
    fn default() -> Self {
        DialogHost { open: None }
    }
}

impl<D> DialogHost<D> {
    /// Opens `dialog` in place of the one open.
    pub fn open(&mut self, dialog: D) {
        self.open = Some(dialog);
    }

    /// Closes the dialog open.
    pub fn close(&mut self) {
        self.open = None;
    }

    /// The dialog open.
    #[must_use]
    pub fn current(&self) -> Option<&D> {
        self.open.as_ref()
    }

    /// Draws the dialog open over everything in `ctx`: `spec` gives its title, size and
    /// buttons (a [`DialogSpec`], or a [`DialogLayout`] with its measured size), `body` draws
    /// what it holds and may change it. A press on a button or a dismissal closes it and
    /// answers which, with the dialog's value as it stood.
    pub fn show<S: Into<DialogLayout>>(
        &mut self,
        ctx: &Context,
        look: &Look,
        spec: impl FnOnce(&D) -> S,
        body: impl FnOnce(&mut D, &mut Ui),
    ) -> Option<DialogOutcome<D>> {
        let open = self.open.as_mut()?;
        let DialogLayout { spec, size } = spec(open).into();
        // A dialog of its own title keeps an area of its own: the area remembers its size, and a
        // question opened in place of a taller dialog would keep the taller one's height.
        let id = Id::unique("typecore-look dialog host").with(spec.title.as_str());
        let mut dialog = Dialog::new(look, id, spec.title);
        dialog = dialog.kind(spec.kind);
        if let Some(size) = size {
            dialog = dialog.size(size);
        }
        for button in spec.buttons {
            dialog = dialog.button(button);
        }
        let answer = dialog.show(ctx, |ui| body(open, ui));
        let pressed = answer.pressed;
        if pressed.is_none() && !answer.dismissed {
            return None;
        }
        let value = self.open.take()?;
        Some(match pressed {
            Some(index) => DialogOutcome::Pressed(value, index),
            None => DialogOutcome::Dismissed(value),
        })
    }
}

/// The popover host: the one status indicator popover open, above the indicator that opened
/// it (viewer.md 「위젯」 상태 표시의 팝오버). A press on its indicator opens it and a second
/// press closes it; a click elsewhere or Escape closes it too. It holds which popover is open,
/// a value of the app's own type, never what the popover shows.
///
/// Bound: one popover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopoverHost<P> {
    open: Option<P>,
}

impl<P> Default for PopoverHost<P> {
    fn default() -> Self {
        PopoverHost { open: None }
    }
}

impl<P: PartialEq> PopoverHost<P> {
    /// Opens `popover`, or closes it when it is the one open.
    pub fn toggle(&mut self, popover: P) {
        if self.open.as_ref() == Some(&popover) {
            self.open = None;
        } else {
            self.open = Some(popover);
        }
    }

    /// Closes the popover open.
    pub fn close(&mut self) {
        self.open = None;
    }

    /// Whether `popover` is the one open.
    #[must_use]
    pub fn is_open(&self, popover: &P) -> bool {
        self.open.as_ref() == Some(popover)
    }

    /// The popover open.
    #[must_use]
    pub fn current(&self) -> Option<&P> {
        self.open.as_ref()
    }

    /// Draws `popover`, when it is the one open, above `anchor`, its left edge on the
    /// anchor's, in `frame`; `body` draws what it holds. A click outside it and its anchor, or
    /// Escape, closes it.
    pub fn show(
        &mut self,
        popover: &P,
        anchor: &Response,
        frame: Frame,
        body: impl FnOnce(&mut Ui),
    ) {
        if !self.is_open(popover) {
            return;
        }
        let shown = Popup::from_response(anchor)
            .id(anchor.id.with("popover host"))
            .open(true)
            .align(RectAlign::TOP_START)
            .close_behavior(PopupCloseBehavior::IgnoreClicks)
            .frame(frame)
            .show(body);
        let escaped = anchor.ctx.input(|i| i.key_pressed(EguiKey::Escape));
        let elsewhere = shown
            .as_ref()
            .is_some_and(|s| s.response.clicked_elsewhere() && !anchor.clicked());
        if escaped || elsewhere {
            self.open = None;
        }
    }
}
