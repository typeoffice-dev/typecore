//! The comments pane's threads (mockup `vgComments`, `.pn-pane`).

use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Key, Label as EguiLabel,
    Layout, Margin, Popup, Rect, Response, RichText, Role, ScrollArea, Sense, Stroke, Ui,
    UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use typecore_l10n::{SHOWN_LINE, SHOWN_PASSAGE, ScreenText, shown};
use typecore_look::fonts::bold;
use typecore_look::palette::{colors, colors_of};
use typecore_look::tokens::LINE_WIDTH;
use typecore_look::widgets::{
    Button, MenuItem, MenuKind, PaneClose, TextField, ToolbarButton, menu_frame,
};
use typecore_look::{Icon, Look};

/// One thread of the comments pane: its comment's author, date and place, its text and its
/// replies; a resolved thread folded to its header and dimmed.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadCard {
    /// The author's name as the deck writes it.
    pub author: String,
    pub initials: Option<String>,
    pub when: Option<ScreenText>,
    pub place: ScreenText,
    pub text: String,
    pub replies: Vec<(String, Option<ScreenText>, String)>,
    pub resolved: bool,
}

/// What was pressed in the comments pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentsAnswer {
    /// The header's close button.
    Close,
    /// 「이전」.
    Previous,
    /// 「다음」.
    Next,
    /// A thread, by its index.
    Thread(usize),
    /// 「새 메모」: start writing a comment on the slide shown.
    NewComment,
    /// 「게시」 on the comment being written, or Return in its field: post it.
    Post,
    /// 「취소」 on the comment being written, or Escape in its field: drop it.
    Cancel,
    /// 「스레드 삭제」 of the thread selected, by its index: delete the thread with its replies.
    DeleteThread(usize),
    /// 「스레드 확인」 of the thread selected: resolve it.
    ResolveThread(usize),
    /// 「스레드 다시 열기」 of the resolved thread selected: open it again.
    ReopenThread(usize),
    /// 「메모 삭제」 of a reply of the thread selected: delete that reply.
    DeleteReply { thread: usize, reply: usize },
    /// 「댓글 게시」, or Return in the 회신 field, of the thread selected: post the reply written.
    PostReply(usize),
}

/// What the pane draws for editing the thread selected, in an app that edits comments
/// (mockup 「검토와 원문 · 메모 창」): an open thread's 「추가 스레드 작업」 menu (「스레드 확인」,
/// 「스레드 삭제」), each reply's 「메모 액션 더 보기」 menu (「메모 삭제」) and the 회신 field with
/// 「댓글 게시」; a resolved thread's 「스레드 다시 열기」 and 「스레드 삭제」.
#[derive(Debug)]
pub struct ThreadEdits<'a> {
    pub thread_actions: ScreenText,
    pub resolve: ScreenText,
    pub delete_thread: ScreenText,
    pub reply_actions: ScreenText,
    pub delete_reply: ScreenText,
    pub reopen: ScreenText,
    /// The 회신 field's name and its hint while empty.
    pub reply_field: ScreenText,
    pub post_reply: ScreenText,
    /// The reply being written to the thread selected.
    pub reply: &'a mut String,
}

/// What the pane draws for writing comments, in an app that writes them: the 「새 메모」 button
/// before 「이전」 · 「다음」, and while one is written, its card at the top of the threads.
#[derive(Debug)]
pub struct CommentWriting<'a> {
    pub new_comment: ScreenText,
    pub draft: Option<DraftCard<'a>>,
}

/// The card of the comment being written (mockup 「리본과 창 · 메모 창 · 새 메모」): its author and
/// place as a thread's card has them, the field holding its words, 「게시」 and 「취소」.
#[derive(Debug)]
pub struct DraftCard<'a> {
    pub author: String,
    pub initials: Option<String>,
    pub place: ScreenText,
    pub text: &'a mut String,
    /// The field's name for screen readers and its hint while empty.
    pub field: ScreenText,
    pub post: ScreenText,
    pub cancel: ScreenText,
    /// Whether the field takes the keyboard this frame (the card just opened).
    pub focus: bool,
}

/// The comments pane's content: the header 「메모」 with its close button, 「이전」 · 「다음」, and
/// the threads' cards in slide order, the current one lit. A host that draws the header itself
/// takes the content without it ([`CommentsList::headless`]).
#[derive(Debug)]
pub struct CommentsList<'a> {
    look: &'a Look,
    title: ScreenText,
    close: ScreenText,
    steps: [ScreenText; 2],
    cards: &'a [ThreadCard],
    current: Option<usize>,
    /// Whether the current card is scrolled into view.
    reveal: bool,
    header: bool,
    writing: Option<CommentWriting<'a>>,
    /// The edit commands of the thread selected, in an app that edits comments.
    edits: Option<ThreadEdits<'a>>,
}

/// The pane's padding, its header's padding above and below its row (the close button's
/// height) and its text size, the space under the buttons, a card's padding,
/// the space between cards, the space above a draft's field and above its buttons, and the
/// avatar's side (mockup `.pn-pane`, `.pane-h`, `vgComments`, `.pn-th`, `.mn-card`, `.pn-av`).
const PANE_PADDING: f32 = 14.0;
const HEADER_PADDING_TOP: f32 = 12.0;
const HEADER_PADDING_BOTTOM: f32 = 8.0;
const HEADER_TEXT: f32 = 14.0;
const BUTTONS_GAP: f32 = 10.0;
const CARD_PADDING: f32 = 10.0;
const CARD_GAP: f32 = 8.0;
const DRAFT_GAP: f32 = 6.0;
/// The space above a selected thread's buttons and its 회신 field (mockup `.pn-acts`,
/// `.pn-in`), and the side of a 「…」 button (mockup `.pn-more`).
const ACTIONS_GAP: f32 = 6.0;
const MORE_SIDE: f32 = 22.0;
const AVATAR: f32 = 22.0;
const CARD_RADIUS: u8 = 6;
const CARD_TEXT: f32 = 12.5;
const CARD_SMALL: f32 = 11.0;
const RESOLVED_OPACITY: f32 = 0.55;

impl<'a> CommentsList<'a> {
    /// The pane titled `title`, its close button named `close`, its step buttons `steps`
    /// (previous, next), holding `cards`, `current` lit.
    #[must_use]
    pub fn new(
        look: &'a Look,
        title: ScreenText,
        close: ScreenText,
        steps: [ScreenText; 2],
        cards: &'a [ThreadCard],
        current: Option<usize>,
    ) -> Self {
        CommentsList {
            look,
            title,
            close,
            steps,
            cards,
            current,
            reveal: false,
            header: true,
            writing: None,
            edits: None,
        }
    }

    /// Scrolls the current thread's card to the top of the list, as far as the list scrolls,
    /// when `reveal`.
    #[must_use]
    pub fn reveal(mut self, reveal: bool) -> Self {
        self.reveal = reveal;
        self
    }

    /// Draws the edit commands of the thread selected ([`ThreadEdits`]).
    #[must_use]
    pub fn edits(mut self, edits: ThreadEdits<'a>) -> Self {
        self.edits = Some(edits);
        self
    }

    /// Draws the 「새 메모」 button and the card of a comment being written.
    #[must_use]
    pub fn writing(mut self, writing: CommentWriting<'a>) -> Self {
        self.writing = Some(writing);
        self
    }

    /// The content without the header: a host's header names the pane and closes it (the
    /// editor's right pane, whose tabs hold every pane open).
    #[must_use]
    pub fn headless(mut self) -> Self {
        self.header = false;
        self
    }

    /// Draws the pane's content; what was pressed.
    pub fn show(mut self, ui: &mut Ui) -> Option<CommentsAnswer> {
        let p = colors(ui);
        let mut answer = None;
        let [previous, next] = self.steps;
        // Without its header the content starts at the host's header line: the buttons stand
        // right under it, as under `.pane-h`.
        let top = match self.header {
            true => HEADER_PADDING_TOP,
            false => 0.0,
        };
        Frame::new()
            .inner_margin(Margin {
                top: top as i8,
                ..Margin::same(PANE_PADDING as i8)
            })
            .show(ui, |ui| {
                if self.header {
                    // The row is the close button's height; the title stands in its middle
                    // however tall its line is, as `.pane-h` centres it.
                    let (row, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), PaneClose::SIDE),
                        Sense::hover(),
                    );
                    let mut row = ui.new_child(
                        UiBuilder::new()
                            .max_rect(row)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    let title = RichText::new(self.title.as_str())
                        .size(HEADER_TEXT)
                        .family(bold())
                        .color(p.ink);
                    row.add(EguiLabel::new(title).selectable(false));
                    row.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(PaneClose::new(self.look, self.close)).clicked() {
                            answer = Some(CommentsAnswer::Close);
                        }
                    });
                    space(ui, HEADER_PADDING_BOTTOM);
                }
                let mut draft = None;
                ui.horizontal(|ui| {
                    if let Some(writing) = self.writing {
                        let new =
                            Button::primary(self.look, writing.new_comment).icon(Icon::Comment);
                        if ui.add(new).clicked() {
                            answer = Some(CommentsAnswer::NewComment);
                        }
                        draft = writing.draft;
                    }
                    let previous = Button::secondary(self.look, previous).icon(Icon::ChevronUp);
                    if ui.add(previous).clicked() {
                        answer = Some(CommentsAnswer::Previous);
                    }
                    let next = Button::secondary(self.look, next).icon(Icon::ChevronDown);
                    if ui.add(next).clicked() {
                        answer = Some(CommentsAnswer::Next);
                    }
                });
                space(ui, BUTTONS_GAP);
                ScrollArea::vertical()
                    .id_salt("typecore-panels comments")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        if let Some(card) = draft {
                            if let Some(a) = draft_card(self.look, ui, card) {
                                answer = Some(a);
                            }
                            ui.add_space(CARD_GAP);
                        }
                        for (i, card) in self.cards.iter().enumerate() {
                            let current = self.current == Some(i);
                            let edits = self.edits.as_mut().filter(|_| current);
                            let pressed = thread_card(self.look, ui, card, current, edits);
                            if current && self.reveal {
                                pressed.card.scroll_to_me(Some(Align::Min));
                            }
                            if let Some(edit) = pressed.edit {
                                answer = Some(edit.answer(i));
                            } else if pressed.card.clicked() {
                                answer = Some(CommentsAnswer::Thread(i));
                            }
                            ui.add_space(CARD_GAP);
                        }
                    });
            });
        answer
    }
}

/// Space of `gap` points between the item before and the next, the layout's own spacing counted
/// in.
fn space(ui: &mut Ui, gap: f32) {
    ui.add_space(gap - ui.spacing().item_spacing.y);
}

/// The card of the comment being written; what was pressed in it.
fn draft_card(look: &Look, ui: &mut Ui, card: DraftCard<'_>) -> Option<CommentsAnswer> {
    let p = colors(ui);
    let mut answer = None;
    Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(LINE_WIDTH, p.accent))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::same(CARD_PADDING as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            who(ui, &card.author, card.initials.as_deref(), None, |c| c);
            let place = RichText::new(card.place.as_str())
                .size(CARD_SMALL)
                .color(p.ink_2);
            ui.add(EguiLabel::new(place).selectable(false));
            ui.add_space(DRAFT_GAP);
            let width = ui.available_width();
            let field = TextField::new(look, card.text, card.field.clone(), width).hint(card.field);
            let response = ui.add(field);
            if card.focus {
                response.request_focus();
            }
            if response.lost_focus() {
                ui.input(|i| {
                    if i.key_pressed(Key::Enter) {
                        answer = Some(CommentsAnswer::Post);
                    } else if i.key_pressed(Key::Escape) {
                        answer = Some(CommentsAnswer::Cancel);
                    }
                });
            }
            ui.add_space(DRAFT_GAP);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let post =
                        Button::primary(look, card.post).enabled(!card.text.trim().is_empty());
                    if ui.add(post).clicked() {
                        answer = Some(CommentsAnswer::Post);
                    }
                    if ui.add(Button::secondary(look, card.cancel)).clicked() {
                        answer = Some(CommentsAnswer::Cancel);
                    }
                });
            });
        });
    answer
}

/// An edit command pressed on the card of the thread selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edit {
    Resolve,
    Reopen,
    DeleteThread,
    DeleteReply(usize),
    PostReply,
}

impl Edit {
    /// The pane's answer for the thread at `thread`.
    fn answer(self, thread: usize) -> CommentsAnswer {
        match self {
            Edit::Resolve => CommentsAnswer::ResolveThread(thread),
            Edit::Reopen => CommentsAnswer::ReopenThread(thread),
            Edit::DeleteThread => CommentsAnswer::DeleteThread(thread),
            Edit::DeleteReply(reply) => CommentsAnswer::DeleteReply { thread, reply },
            Edit::PostReply => CommentsAnswer::PostReply(thread),
        }
    }
}

/// What was pressed on a thread's card: the card, and an edit command on it.
struct CardPressed {
    card: Response,
    edit: Option<Edit>,
}

/// Where the edit commands of the thread selected stand on its card, laid out with the card
/// and drawn over its own sense once the card is.
#[derive(Default)]
struct EditPlaces {
    /// The 「추가 스레드 작업」 button, at the end of the author line.
    thread_actions: Option<Rect>,
    /// Each reply's 「메모 액션 더 보기」 button, at the end of its author line.
    reply_actions: Vec<Rect>,
    /// The 회신 field and 「댓글 게시」 under it.
    reply: Option<(Rect, Rect)>,
    /// 「스레드 다시 열기」 and 「스레드 삭제」 of a resolved thread.
    resolved: Option<(Rect, Rect)>,
}

/// One thread's card, lit when `current`, with the edit commands `edits` of the thread
/// selected.
fn thread_card(
    look: &Look,
    ui: &mut Ui,
    card: &ThreadCard,
    current: bool,
    mut edits: Option<&mut ThreadEdits<'_>>,
) -> CardPressed {
    let p = colors(ui);
    let ink = |c: Color32| match card.resolved {
        true => c.gamma_multiply(RESOLVED_OPACITY),
        false => c,
    };
    let border = match current {
        true => p.accent,
        false => p.line,
    };
    let frame = Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(LINE_WIDTH, border))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::same(CARD_PADDING as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            let right = ui.max_rect().right();
            let more_at = |row: Rect| {
                Rect::from_center_size(
                    pos2(right - MORE_SIDE / 2.0, row.center().y),
                    vec2(MORE_SIDE, MORE_SIDE),
                )
            };
            let mut places = EditPlaces::default();
            let row = who(
                ui,
                &card.author,
                card.initials.as_deref(),
                card.when.as_ref(),
                ink,
            );
            let place = RichText::new(card.place.as_str())
                .size(CARD_SMALL)
                .color(ink(p.ink_2));
            ui.add(EguiLabel::new(place).selectable(false));
            if card.resolved {
                if let Some(edits) = edits.as_deref() {
                    let reopen = Button::secondary(look, edits.reopen.clone());
                    let delete = Button::secondary(look, edits.delete_thread.clone());
                    ui.add_space(ACTIONS_GAP);
                    places.resolved = Some(button_pair(ui, reopen.size(ui), delete.size(ui)));
                }
                return places;
            }
            if edits.is_some() {
                places.thread_actions = Some(more_at(row));
            }
            if !card.text.is_empty() {
                let body = RichText::new(shown(&card.text, SHOWN_PASSAGE))
                    .size(CARD_TEXT)
                    .color(p.ink);
                ui.add(EguiLabel::new(body).selectable(false).wrap());
            }
            for (author, when, text) in &card.replies {
                ui.add_space(4.0);
                ui.indent("reply", |ui| {
                    let row = who(ui, author, None, when.as_ref(), ink);
                    if edits.is_some() {
                        places.reply_actions.push(more_at(row));
                    }
                    let body = RichText::new(shown(text, SHOWN_PASSAGE))
                        .size(CARD_TEXT)
                        .color(p.ink);
                    ui.add(EguiLabel::new(body).selectable(false).wrap());
                });
            }
            if let Some(edits) = edits.as_deref_mut() {
                ui.add_space(ACTIONS_GAP);
                let width = ui.available_width();
                let field = TextField::new(look, edits.reply, edits.reply_field.clone(), width);
                let (field_at, _) =
                    ui.allocate_exact_size(vec2(width, field.height(ui)), Sense::hover());
                let post = Button::primary(look, edits.post_reply.clone()).size(ui);
                ui.add_space(ACTIONS_GAP);
                let (row, _) = ui.allocate_exact_size(vec2(width, post.y), Sense::hover());
                let post_at = Rect::from_min_size(pos2(row.right() - post.x, row.top()), post);
                places.reply = Some((field_at, post_at));
            }
            places
        });
    let response = ui.interact(
        frame.response.rect,
        ui.scope_id().with((
            "thread",
            frame.response.rect.min.x as i32,
            frame.response.rect.min.y as i32,
        )),
        Sense::click(),
    );
    let name = format!(
        "{}, {}, {}: {}",
        card.author,
        card.when
            .as_ref()
            .map(ScreenText::as_str)
            .unwrap_or_default(),
        card.place.as_str(),
        card.text
    );
    response.widget_info(move || WidgetInfo::selected(Role::Button, true, current, name.clone()));
    // The commands are put after the card's own sense, so a press on one is the command's.
    let edit = edits.and_then(|edits| put_edits(look, ui, frame.inner, edits));
    CardPressed {
        card: response,
        edit,
    }
}

/// Two buttons of `first` and `second`'s sizes side by side at the start of a row; their
/// places.
fn button_pair(ui: &mut Ui, first: Vec2, second: Vec2) -> (Rect, Rect) {
    let gap = ui.spacing().item_spacing.x;
    let (row, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), first.y.max(second.y)),
        Sense::hover(),
    );
    let first_at = Rect::from_min_size(row.min, first);
    let second_at = Rect::from_min_size(pos2(first_at.right() + gap, row.top()), second);
    (first_at, second_at)
}

/// Draws the edit commands of the thread selected at `places`; the one pressed. A 「…」 button
/// opens its menu under it, as PowerPoint's pane opens them on a press.
fn put_edits(
    look: &Look,
    ui: &mut Ui,
    places: EditPlaces,
    edits: &mut ThreadEdits<'_>,
) -> Option<Edit> {
    let mut edit = None;
    let more = |ui: &mut Ui, at: Rect, name: &ScreenText| {
        ui.put(
            at,
            ToolbarButton::icon_only(look, Icon::MoreHorizontal, name.clone()).square(MORE_SIDE),
        )
    };
    let menu = |button: &Response, rows: &[(&ScreenText, Edit)]| {
        let mut pressed = None;
        Popup::menu(button)
            .frame(menu_frame(MenuKind::Light, colors_of(&button.ctx)))
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (text, edit) in rows {
                    let row = MenuItem::new(look, MenuKind::Light, (*text).clone());
                    if ui.add(row).clicked() {
                        pressed = Some(*edit);
                    }
                }
            });
        pressed
    };
    if let Some((reopen_at, delete_at)) = places.resolved {
        if ui
            .put(reopen_at, Button::secondary(look, edits.reopen.clone()))
            .clicked()
        {
            edit = Some(Edit::Reopen);
        }
        if ui
            .put(
                delete_at,
                Button::secondary(look, edits.delete_thread.clone()),
            )
            .clicked()
        {
            edit = Some(Edit::DeleteThread);
        }
    }
    if let Some(at) = places.thread_actions {
        let button = more(ui, at, &edits.thread_actions);
        let rows = [
            (&edits.resolve, Edit::Resolve),
            (&edits.delete_thread, Edit::DeleteThread),
        ];
        edit = menu(&button, &rows).or(edit);
    }
    for (i, at) in places.reply_actions.into_iter().enumerate() {
        let button = more(ui, at, &edits.reply_actions);
        let rows = [(&edits.delete_reply, Edit::DeleteReply(i))];
        edit = menu(&button, &rows).or(edit);
    }
    if let Some((field_at, post_at)) = places.reply {
        let written = !edits.reply.trim().is_empty();
        let field = TextField::new(
            look,
            edits.reply,
            edits.reply_field.clone(),
            field_at.width(),
        )
        .hint(edits.reply_field.clone());
        let response = ui.put(field_at, field);
        if written && response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            edit = Some(Edit::PostReply);
        }
        let post = Button::primary(look, edits.post_reply.clone()).enabled(written);
        if ui.put(post_at, post).clicked() {
            edit = Some(Edit::PostReply);
        }
    }
    edit
}

/// A note's author line: the avatar with the initials, the name, bold, and the date.
fn who(
    ui: &mut Ui,
    author: &str,
    initials: Option<&str>,
    when: Option<&ScreenText>,
    ink: impl Fn(Color32) -> Color32,
) -> Rect {
    let p = colors(ui);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(AVATAR, AVATAR), Sense::hover());
        let letter: String = initials.map_or_else(
            || author.chars().take(1).collect(),
            |initials| shown(initials, SHOWN_LINE).to_owned(),
        );
        ui.painter()
            .circle_filled(rect.center(), AVATAR / 2.0, ink(p.accent));
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            letter,
            FontId::new(CARD_SMALL, FontFamily::Proportional),
            p.on_accent,
        );
        let name = RichText::new(shown(author, SHOWN_LINE))
            .size(CARD_TEXT)
            .family(bold())
            .color(ink(p.ink));
        ui.add(EguiLabel::new(name).selectable(false));
        if let Some(when) = when {
            let when = RichText::new(when.as_str())
                .size(CARD_SMALL)
                .color(ink(p.ink_3));
            ui.add(EguiLabel::new(when).selectable(false));
        }
    })
    .response
    .rect
}
