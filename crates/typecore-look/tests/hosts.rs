//! The one message bar host and the one dialog host: each holds one thing whatever is posted
//! or opened, hands back the app's own value for what the user pressed, and lets go of it then.
#![cfg(not(target_arch = "wasm32"))]

use crate::common;

use std::sync::Arc;

use egui::{
    Event, Id, Key as EguiKey, Modifiers, PointerButton, Pos2, Rect, Role, Sense, Theme, Ui, Vec2,
    vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use typecore_font::AppFonts;
use typecore_l10n::{Key, Language, Localizer};
use typecore_look::Look;
use typecore_look::form::{Form, InputKind};
use typecore_look::tokens::dialog::BESIDE_LEFT;
use typecore_look::tokens::{message, touch};
use typecore_look::widgets::{
    Bar, BarOutcome, ButtonPlace, Checkbox, Dialog, DialogButton, DialogHost, DialogKind,
    DialogOutcome, DialogSize, DialogSpec, Label, MessageHost, MessageKind, body_room, list_height,
    scrolled_past,
};

use common::copy;

/// What the bars' buttons mean to the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Fetch,
    Later,
}

/// The dialog the app opens: what it edits.
#[derive(Clone, Debug, PartialEq)]
struct Export {
    hidden: bool,
    asked: u32,
}

struct State {
    look: Look,
    app: Arc<AppFonts>,
    l10n: Localizer,
    bars: MessageHost<Action>,
    /// A widget drawn before the bar, which moves the ids counted after it.
    above: bool,
    dialogs: DialogHost<Export>,
    bar_outcomes: Vec<BarOutcome<Action>>,
    dialog_outcomes: Vec<DialogOutcome<Export>>,
}

fn fetch_bar() -> Bar<Action> {
    Bar::new(MessageKind::Info, Key::message("w-fetch-fonts"))
        .primary_action(Key::message("w-fetch"), Action::Fetch)
        .action(Key::message("w-later"), Action::Later)
        .closable()
}

fn draw(ui: &mut Ui, s: &mut State) {
    if s.look.fonts().is_none() {
        let app = Arc::clone(&s.app);
        s.look.set_fonts(ui.ctx(), &app, Language::Korean);
    }
    s.look.apply_once(ui.ctx());
    if s.above {
        ui.allocate_exact_size(vec2(1.0, 1.0), Sense::hover());
    }
    if let Some(outcome) = s.bars.show(ui, &s.look, &s.l10n) {
        s.bar_outcomes.push(outcome);
    }
    let (look, l10n) = (&s.look, &s.l10n);
    let outcome = s.dialogs.show(
        ui.ctx(),
        look,
        |_| DialogSpec {
            title: copy(l10n, "w-export"),
            kind: DialogKind::Standard,
            buttons: vec![
                DialogButton::secondary(copy(l10n, "w-cancel")),
                DialogButton::primary(copy(l10n, "w-export-button")),
            ],
        },
        |dialog, ui| {
            dialog.asked += 1;
            ui.add(Checkbox::new(
                look,
                &mut dialog.hidden,
                copy(l10n, "w-pdf-hidden"),
            ));
        },
    );
    if let Some(outcome) = outcome {
        s.dialog_outcomes.push(outcome);
    }
}

fn harness() -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        app: common::app_fonts(),
        l10n: common::localizer(Language::Korean),
        bars: MessageHost::default(),
        above: false,
        dialogs: DialogHost::default(),
        bar_outcomes: Vec::new(),
        dialog_outcomes: Vec::new(),
    };
    Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(1000.0, 500.0))
        .build_ui_state(draw, state)
}

/// Posting a bar any number of times shows one, the last; opening a dialog any number of
/// times holds one, the last.
#[test]
fn the_hosts_hold_one_bar_and_one_dialog_however_many_come() {
    let mut bars: MessageHost<Action> = MessageHost::default();
    let mut dialogs: DialogHost<Export> = DialogHost::default();
    for asked in 0..1000 {
        bars.post(fetch_bar());
        dialogs.open(Export {
            hidden: false,
            asked,
        });
    }
    assert_eq!(bars.shown(), Some(&fetch_bar()));
    assert_eq!(dialogs.current().map(|d| d.asked), Some(999));
    bars.clear();
    dialogs.close();
    assert!(bars.shown().is_none() && dialogs.current().is_none());
}

/// A press on a bar's button answers the action it means and takes the bar away; the close
/// button answers that it was closed.
#[test]
fn a_bar_answers_the_action_pressed_and_goes() {
    let mut h = harness();
    h.state_mut().bars.post(fetch_bar());
    h.run();
    h.get_by_label("받기").click();
    h.run();
    assert_eq!(h.state().bar_outcomes, [BarOutcome::Action(Action::Fetch)]);
    assert!(h.state().bars.shown().is_none());
    assert!(h.query_by_label("받기").is_none(), "the bar is gone");

    h.state_mut().bars.post(fetch_bar());
    h.run();
    h.get_by_label("닫기").click();
    h.run();
    assert_eq!(
        h.state().bar_outcomes,
        [BarOutcome::Action(Action::Fetch), BarOutcome::Closed]
    );
}

/// A press on the close button lands although the widgets drawn before the bar change between
/// the press and the release.
#[test]
fn a_press_on_a_bar_lands_when_what_stands_before_it_changes() {
    let mut h = harness();
    h.state_mut().bars.post(fetch_bar());
    h.run();
    let at = h.get_by_label("닫기").rect().center();
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.hover_at(at);
    h.step();
    h.event(press(true));
    h.step();
    h.state_mut().above = true;
    h.step();
    h.event(press(false));
    h.run();
    assert_eq!(h.state().bar_outcomes, [BarOutcome::Closed]);
}

/// Presses the pointer at `at` and lets it go there.
fn press_at(h: &mut Harness<'static, State>, at: Pos2) {
    h.input_mut().events.push(Event::PointerMoved(at));
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
}

/// A bar that takes a press is a button named by its sentence, pressed anywhere outside its
/// buttons; a button on it still answers its own action, and a bar that takes none answers
/// nothing.
#[test]
fn a_bar_that_takes_a_press_answers_it_outside_its_buttons() {
    let sentence = |h: &Harness<'static, State>| copy(&h.state().l10n, "w-fetch-fonts");
    let working = || {
        Bar::new(MessageKind::Info, Key::message("w-fetch-fonts"))
            .progress(0.4)
            .action(Key::message("w-cancel"), Action::Later)
    };
    let mut h = harness();
    h.state_mut().bars.post(working().on_press(Action::Fetch));
    h.run();
    let bar = h
        .get_by_role_and_label(Role::Button, sentence(&h).as_str())
        .rect();
    press_at(&mut h, bar.left_center() + vec2(300.0, 0.0));
    assert_eq!(h.state().bar_outcomes, [BarOutcome::Action(Action::Fetch)]);
    assert!(h.state().bars.shown().is_none());

    h.state_mut().bars.post(working().on_press(Action::Fetch));
    h.run();
    h.get_by_label("취소").click();
    h.run();
    assert_eq!(
        h.state().bar_outcomes,
        [
            BarOutcome::Action(Action::Fetch),
            BarOutcome::Action(Action::Later)
        ]
    );

    h.state_mut().bars.post(working());
    h.run();
    let bar = h
        .get_by_role_and_label(Role::Label, sentence(&h).as_str())
        .rect();
    press_at(&mut h, bar.left_center() + vec2(300.0, 0.0));
    assert_eq!(h.state().bar_outcomes.len(), 2, "nothing was pressed");
    assert!(h.state().bars.shown().is_some());
}

/// A page under the bar above it, in a place that puts `spacing` between its items.
struct Paged {
    form: Form,
    look: Look,
    app: Arc<AppFonts>,
    l10n: Localizer,
    bars: MessageHost<Action>,
    spacing: f32,
    /// Where the place and the page in it begin.
    top: f32,
    page: f32,
}

fn draw_paged(ui: &mut Ui, s: &mut Paged) {
    s.form.store(ui.ctx());
    if s.look.fonts().is_none() {
        let app = Arc::clone(&s.app);
        s.look.set_fonts(ui.ctx(), &app, Language::Korean);
    }
    s.look.apply_once(ui.ctx());
    ui.spacing_mut().item_spacing.y = s.spacing;
    s.top = ui.max_rect().top();
    let _: Option<BarOutcome<Action>> = s.bars.show_above_page(ui, &s.look, &s.l10n);
    let (page, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    s.page = page.top();
}

/// A page begins [`message::PAGE_GAP`] under the bar above it (viewer.md 「치수」 메시지 막대
/// 아래의 쪽), whatever space the place puts between its items and however high the bar is, and
/// at the place's top while no bar is shown.
#[test]
fn a_page_begins_its_gap_under_the_bar_above_it() {
    for input in [InputKind::Pointer, InputKind::Touch] {
        for spacing in [0.0, 4.0, 10.0] {
            let size = vec2(1000.0, 500.0);
            let mut h = Harness::builder()
                .with_theme(Theme::Light)
                .with_size(size)
                .build_ui_state(
                    draw_paged,
                    Paged {
                        form: Form::of(input, size.x, size),
                        look: Look::new(),
                        app: common::app_fonts(),
                        l10n: common::localizer(Language::Korean),
                        bars: MessageHost::default(),
                        spacing,
                        top: 0.0,
                        page: 0.0,
                    },
                );
            h.run();
            assert_eq!(
                h.state().page,
                h.state().top,
                "{input:?}, {spacing} between items: no bar is shown"
            );
            h.state_mut().bars.post(fetch_bar());
            h.run();
            let text = copy(&h.state().l10n, "w-fetch-fonts");
            let bar = h.get_by_role_and_label(Role::Label, text.as_str()).rect();
            let gap = h.state().page - bar.bottom();
            assert!(
                (gap - message::PAGE_GAP).abs() < 0.01,
                "{input:?}, {spacing} between items: the page begins {gap} under {bar:?}"
            );
        }
    }
}

/// The bar's text follows the UI language from the next frame: the host keeps its key.
#[test]
fn a_bar_is_written_again_in_the_language_switched_to() {
    let mut h = harness();
    h.state_mut().bars.post(fetch_bar());
    h.run();
    assert!(h.query_by_label("받기").is_some());
    h.state_mut().l10n.set_language(Language::English);
    h.run();
    assert!(h.query_by_label("받기").is_none());
    assert!(h.query_by_label("Download").is_some());
}

/// A press on a dialog's button answers its index with the dialog as the body left it, and
/// closes it; Esc dismisses it.
#[test]
fn a_dialog_answers_the_button_pressed_with_what_it_edited() {
    let mut h = harness();
    h.state_mut().dialogs.open(Export {
        hidden: false,
        asked: 0,
    });
    h.run();
    h.get_by_label("숨긴 슬라이드 포함 (슬라이드 1개)").click();
    h.run();
    h.get_by_label("내보내기").click();
    h.run();
    let outcomes = &h.state().dialog_outcomes;
    assert_eq!(outcomes.len(), 1);
    match &outcomes[0] {
        DialogOutcome::Pressed(dialog, index) => {
            assert_eq!(*index, 1);
            assert!(dialog.hidden, "the body's change reaches the answer");
        }
        other => panic!("{other:?}"),
    }
    assert!(h.state().dialogs.current().is_none());

    h.state_mut().dialogs.open(Export {
        hidden: false,
        asked: 0,
    });
    h.run();
    h.key_press(EguiKey::Escape);
    h.run();
    assert!(matches!(
        h.state().dialog_outcomes.last(),
        Some(DialogOutcome::Dismissed(_))
    ));
    assert!(h.state().dialogs.current().is_none());
}

/// What the dialog that replaces another draws: a tall one, then a short question.
struct Replaced {
    look: Look,
    app: Arc<AppFonts>,
    l10n: Localizer,
    dialogs: DialogHost<bool>,
}

fn draw_replaced(ui: &mut Ui, s: &mut Replaced) {
    if s.look.fonts().is_none() {
        let app = Arc::clone(&s.app);
        s.look.set_fonts(ui.ctx(), &app, Language::Korean);
    }
    s.look.apply_once(ui.ctx());
    let (look, l10n) = (&s.look, &s.l10n);
    s.dialogs.show(
        ui.ctx(),
        look,
        |tall| DialogSpec {
            title: copy(l10n, if *tall { "w-export" } else { "w-fetch" }),
            kind: DialogKind::Question,
            buttons: vec![DialogButton::primary(copy(l10n, "w-later"))],
        },
        |tall, ui| {
            let lines = if *tall { 8 } else { 1 };
            for _ in 0..lines {
                ui.add(Label::new(copy(l10n, "w-pdf-note")).wrap());
            }
        },
    );
}

/// The distance from the dialog's title to its button, with `first` open before the short
/// question.
fn question_height(first: Option<bool>) -> f32 {
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(1000.0, 700.0))
        .build_ui_state(
            draw_replaced,
            Replaced {
                look: Look::new(),
                app: common::app_fonts(),
                l10n: common::localizer(Language::Korean),
                dialogs: DialogHost::default(),
            },
        );
    if let Some(tall) = first {
        h.state_mut().dialogs.open(tall);
        h.run();
    }
    h.state_mut().dialogs.open(false);
    h.run();
    let title = h
        .get_by_role_and_label(Role::Label, copy(&h.state().l10n, "w-fetch").as_str())
        .rect();
    let button = h
        .get_by_label(copy(&h.state().l10n, "w-later").as_str())
        .rect();
    button.center().y - title.center().y
}

/// A short question opened in place of a taller dialog is as tall as when it opens alone: it
/// keeps none of the taller one's height.
#[test]
fn a_dialog_opened_in_place_of_a_taller_one_takes_its_own_height() {
    let alone = question_height(None);
    let replacing = question_height(Some(true));
    assert!(
        (replacing - alone).abs() < 0.5,
        "alone {alone}, in place of a taller dialog {replacing}"
    );
}

/// A dialog stands on whole points whatever the window's size: its contents are placed alike
/// at one and at two pixels a point, where a centred box of an odd size would stand half a
/// point off.
#[test]
fn a_dialog_stands_on_whole_points() {
    for height in [700.0, 701.0] {
        for ppp in [1.0, 2.0] {
            let mut h = Harness::builder()
                .with_theme(Theme::Light)
                .with_size(vec2(1000.0, height))
                .with_pixels_per_point(ppp)
                .build_ui_state(draw, {
                    State {
                        look: Look::new(),
                        app: common::app_fonts(),
                        l10n: common::localizer(Language::Korean),
                        bars: MessageHost::default(),
                        above: false,
                        dialogs: DialogHost::default(),
                        bar_outcomes: Vec::new(),
                        dialog_outcomes: Vec::new(),
                    }
                });
            h.state_mut().dialogs.open(Export {
                hidden: false,
                asked: 0,
            });
            h.run();
            let at = h
                .get_by_role_and_label(Role::Dialog, copy(&h.state().l10n, "w-export").as_str())
                .rect()
                .min;
            assert_eq!(
                (at.x.fract(), at.y.fract()),
                (0.0, 0.0),
                "window height {height}, {ppp} pixels a point: {at:?}"
            );
        }
    }
}

/// A dialog about the page behind it leaves the page in sight at its right.
#[test]
fn a_dialog_beside_the_page_stands_at_the_windows_left() {
    let mut h = Harness::builder()
        .with_size(vec2(1201.0, 701.0))
        .build_ui_state(
            |ui, state: &mut (Look, Localizer)| {
                if state.0.fonts().is_none() {
                    let app = common::app_fonts();
                    state.0.set_fonts(ui.ctx(), &app, Language::Korean);
                    ui.ctx().request_repaint();
                    return;
                }
                let title = copy(&state.1, "w-export");
                Dialog::new(&state.0, Id::unique("dialog beside"), title)
                    .kind(DialogKind::Beside)
                    .show(ui.ctx(), |ui| {
                        ui.allocate_space(vec2(100.0, 40.0));
                    });
            },
            (Look::new(), common::localizer(Language::Korean)),
        );
    h.run();
    let title = copy(&h.state().1, "w-export");
    let at = h.get_by_role_and_label(Role::Dialog, title.as_str()).rect();
    assert_eq!(at.left(), BESIDE_LEFT);
    assert_eq!(at.top().fract(), 0.0);
    assert!((at.center().y - 350.5).abs() <= 1.0, "{at:?}");
}

/// What a dialog draws whose size the tests read: a measured one, one line and the height a list
/// under it takes, which fills what the body has left; one as high as what it holds, so many
/// lines and the room its body has.
struct Measured {
    look: Look,
    app: Arc<AppFonts>,
    l10n: Localizer,
    dialogs: DialogHost<()>,
    lines: usize,
    left: f32,
}

/// A dialog measured at 400 × 362 points, as 「재구성한 쇼」 is in PowerPoint 16.114.
const MEASURED: DialogSize = DialogSize {
    width: 400.0,
    height: Some(362.0),
};

fn draw_measured(ui: &mut Ui, s: &mut Measured) {
    if s.look.fonts().is_none() {
        let app = Arc::clone(&s.app);
        s.look.set_fonts(ui.ctx(), &app, Language::Korean);
    }
    s.look.apply_once(ui.ctx());
    let (look, l10n) = (&s.look, &s.l10n);
    let mut left = 0.0;
    s.dialogs.show(
        ui.ctx(),
        look,
        |()| {
            DialogSpec {
                title: copy(l10n, "w-export"),
                kind: DialogKind::Standard,
                buttons: vec![DialogButton::primary(copy(l10n, "w-later"))],
            }
            .measured(MEASURED)
        },
        |(), ui| {
            ui.add(Label::new(copy(l10n, "w-pdf-note")).wrap());
            left = list_height(ui, 0.0, 0.0, 0.0);
        },
    );
    s.left = left;
}

/// A window of `size` whose one dialog `draw` draws, open.
fn opened(size: Vec2, draw: fn(&mut Ui, &mut Measured)) -> Harness<'static, Measured> {
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(size)
        .build_ui_state(
            draw,
            Measured {
                look: Look::new(),
                app: common::app_fonts(),
                l10n: common::localizer(Language::Korean),
                dialogs: DialogHost::default(),
                lines: LINES,
                left: 0.0,
            },
        );
    h.state_mut().dialogs.open(());
    h.run();
    h
}

/// A measured dialog is its measured size, not its kind's width and not the height of what it
/// holds: its button stands at its bottom and its body leaves the rest to fill.
#[test]
fn a_measured_dialog_takes_its_measured_size() {
    let h = opened(vec2(1000.0, 700.0), draw_measured);
    let dialog = boxed(&h);
    assert_eq!(dialog.size(), vec2(400.0, 362.0), "{dialog:?}");
    let button = h
        .get_by_label(copy(&h.state().l10n, "w-later").as_str())
        .rect();
    // The button row's button is 24 high and stands 20 above the box's foot (viewer.md
    // 「대화상자 치수」).
    assert!(
        (button.height() - 24.0).abs() < 0.01
            && (dialog.bottom() - button.bottom() - 20.0).abs() < 0.5,
        "the button stands at the bottom: {button:?} in {dialog:?}"
    );
    let left = h.state().left;
    assert!(
        left > 150.0 && button.top() - left > dialog.top(),
        "the body leaves {left} under its line"
    );
}

/// How many lines the dialog of [`draw_long`] holds as it opens.
const LINES: usize = 12;

/// A dialog as high as what it holds, which is a number of lines in the room the window leaves
/// its body.
fn draw_long(ui: &mut Ui, s: &mut Measured) {
    if s.look.fonts().is_none() {
        let app = Arc::clone(&s.app);
        s.look.set_fonts(ui.ctx(), &app, Language::Korean);
    }
    s.look.apply_once(ui.ctx());
    let (look, l10n, lines) = (&s.look, &s.l10n, s.lines);
    let mut left = 0.0;
    s.dialogs.show(
        ui.ctx(),
        look,
        |()| DialogSpec {
            title: copy(l10n, "w-export"),
            kind: DialogKind::Standard,
            buttons: vec![DialogButton::primary(copy(l10n, "w-later"))],
        },
        |(), ui| {
            left = body_room(ui);
            scrolled_past(ui, "lines", left, |ui| {
                for _ in 0..lines {
                    ui.add(Label::new(copy(l10n, "w-pdf-note")).wrap());
                }
            });
        },
    );
    s.left = left;
}

/// Where the dialog of `h` stands.
fn boxed(h: &Harness<'static, Measured>) -> Rect {
    let title = copy(&h.state().l10n, "w-export");
    h.get_by_role_and_label(Role::Dialog, title.as_str()).rect()
}

/// A dialog without a measured height is as high as what it holds where the window has the room,
/// and in a lower window as high as the window less its margins, its body scrolled and its
/// button in the box.
#[test]
fn a_dialog_as_high_as_what_it_holds_scrolls_in_a_lower_window() {
    let sizes = [700.0, 260.0].map(|height| {
        let h = opened(vec2(1000.0, height), draw_long);
        let dialog = boxed(&h);
        let button = h
            .get_by_label(copy(&h.state().l10n, "w-later").as_str())
            .rect();
        assert!(
            (dialog.bottom() - button.bottom() - 20.0).abs() < 0.5,
            "the button stands at the box's foot in a window {height} high: {button:?} in {dialog:?}"
        );
        (dialog.height(), h.state().left)
    });
    let [(whole, room), (low, scrolled)] = sizes;
    assert!(
        whole < 700.0 - 2.0 * touch::MARGIN - 1.0,
        "the box is as high as its lines, {whole} high with {room} for its body"
    );
    assert!(
        (low - (260.0 - 2.0 * touch::MARGIN)).abs() < 0.5 && scrolled < room,
        "the box keeps the window's margins, {low} high with {scrolled} for its body"
    );
}

/// A dialog that comes to hold more while it stands open is as high as what it holds from that
/// frame on, and as low again when it holds less.
#[test]
fn a_dialog_as_high_as_what_it_holds_grows_and_shrinks_with_it() {
    let mut h = opened(vec2(1000.0, 700.0), draw_long);
    let whole = boxed(&h).height();
    let mut with = |lines: usize| {
        h.state_mut().lines = lines;
        h.step();
        boxed(&h).height()
    };
    let short = with(2);
    assert!(short < whole / 2.0, "two lines take {short} of {whole}");
    assert_eq!(with(LINES), whole);
    assert_eq!(with(2), short);
}

/// A dialog one page below another, with a button apart from its answers, in a window of `form`.
struct Below {
    form: Form,
    look: Look,
    app: Arc<AppFonts>,
    l10n: Localizer,
    dialogs: DialogHost<()>,
    outcomes: Vec<DialogOutcome<()>>,
}

fn draw_below(ui: &mut Ui, s: &mut Below) {
    s.form.store(ui.ctx());
    if s.look.fonts().is_none() {
        let app = Arc::clone(&s.app);
        s.look.set_fonts(ui.ctx(), &app, Language::Korean);
    }
    s.look.apply_once(ui.ctx());
    let (look, l10n) = (&s.look, &s.l10n);
    let outcome = s.dialogs.show(
        ui.ctx(),
        look,
        |()| DialogSpec {
            title: copy(l10n, "w-export"),
            kind: DialogKind::Standard,
            buttons: vec![
                DialogButton::secondary(copy(l10n, "w-back")).at(ButtonPlace::Heading),
                DialogButton::secondary(copy(l10n, "w-later")).at(ButtonPlace::Start),
                DialogButton::secondary(copy(l10n, "w-cancel")),
                DialogButton::primary(copy(l10n, "w-export-button")),
            ],
        },
        |(), ui| {
            ui.add(Label::new(copy(l10n, "w-pdf-note")).wrap());
        },
    );
    s.outcomes.extend(outcome);
}

fn below(input: InputKind, width: f32) -> Harness<'static, Below> {
    let size = vec2(width, 600.0);
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(size)
        .build_ui_state(
            draw_below,
            Below {
                form: Form::of(input, width, size),
                look: Look::new(),
                app: common::app_fonts(),
                l10n: common::localizer(Language::Korean),
                dialogs: DialogHost::default(),
                outcomes: Vec::new(),
            },
        );
    h.state_mut().dialogs.open(());
    h.run();
    h
}

/// The heading's link stands before the title on its line, the start's button at the button
/// row's left end and the answers at its right end, all on one line; each answers its index
/// among all the buttons. In the narrow touch layout the row's buttons stand one under another,
/// the link still in the heading.
#[test]
fn a_dialogs_buttons_stand_where_they_are_placed() {
    let mut h = below(InputKind::Pointer, 1000.0);
    let dialog = h
        .get_by_role_and_label(Role::Dialog, "PDF로 내보내기")
        .rect();
    let link = h.get_by_role_and_label(Role::Link, "돌아가기").rect();
    let title = h
        .get_by_role_and_label(Role::Label, "PDF로 내보내기")
        .rect();
    let button = |h: &Harness<'static, Below>, text: &str| {
        h.get_by_role_and_label(Role::Button, text).rect()
    };
    assert!(
        link.right() < title.left() && (link.center().y - title.center().y).abs() < 1.0,
        "the link {link:?} stands before the title {title:?}"
    );
    let [start, cancel, export] = ["나중에", "취소", "내보내기"].map(|text| button(&h, text));
    assert!(
        (start.left() - dialog.left() - 20.0).abs() < 0.5
            && (dialog.right() - export.right() - 20.0).abs() < 0.5
            && (export.left() - cancel.right() - 12.0).abs() < 0.5
            && (start.top() - export.top()).abs() < 0.01,
        "{start:?} {cancel:?} {export:?} in {dialog:?}"
    );
    for (role, text, index) in [
        (Role::Link, "돌아가기", 0),
        (Role::Button, "나중에", 1),
        (Role::Button, "취소", 2),
        (Role::Button, "내보내기", 3),
    ] {
        h.state_mut().dialogs.open(());
        h.run();
        h.get_by_role_and_label(role, text).click();
        h.run();
        assert_eq!(
            h.state().outcomes.last(),
            Some(&DialogOutcome::Pressed((), index)),
            "{text}"
        );
    }

    let h = below(InputKind::Touch, 590.0);
    let [start, cancel, export] = ["나중에", "취소", "내보내기"].map(|text| button(&h, text));
    assert!(
        export.bottom() <= cancel.top() && cancel.bottom() <= start.top(),
        "stacked: {export:?} {cancel:?} {start:?}"
    );
    let link = h.get_by_role_and_label(Role::Link, "돌아가기").rect();
    assert!(link.bottom() < export.top(), "{link:?}");
}
