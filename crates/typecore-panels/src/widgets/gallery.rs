//! The gallery of the shared panels' own widgets: every widget of [`CATALOGUE`] drawn in its
//! variants and states with the look's UI fonts, a snapshot of each written to `tests/snapshots/`
//! (`UPDATE_SNAPSHOTS=1` writes them anew), and a widget this module defines but the catalogue
//! or the gallery lacks fails a test.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use egui::{Frame, Theme, Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use typecore_font::{AppFonts, DirectorySource};
use typecore_l10n::{Args, Key, Language, Localizer, ResourceFile, Resources};
use typecore_look::Look;
use typecore_look::palette::colors;
use typecore_look::widgets::Surface;
use typecore_render::boxes::search::SearchExcerpt;

use super::{
    CATALOGUE, CommentWriting, CommentsAnswer, CommentsList, DraftCard, FindResults, ResultRow,
    ThreadCard, ThreadEdits,
};

/// Which snapshot draws which widget of the catalogue.
const GALLERY: &[(&str, &[&str])] = &[
    ("viewer_find_results", &["FindResults"]),
    ("viewer_comments_list", &["CommentsList"]),
    (
        "viewer_comments_writing",
        &["CommentsList", "CommentWriting", "DraftCard"],
    ),
    ("viewer_comments_edit", &["CommentsList"]),
    ("viewer_comments_resolved", &["CommentsList"]),
];

/// A product's wording the gallery draws, for the tests only: where a hit or a comment stands.
static GALLERY_COPY: Resources = Resources::new(
    "typecore-panels gallery",
    &[
        ResourceFile::new(
            "ko",
            "gallery.ftl",
            include_str!("../../tests/strings/ko/gallery.ftl"),
        ),
        ResourceFile::new(
            "en",
            "gallery.ftl",
            include_str!("../../tests/strings/en/gallery.ftl"),
        ),
    ],
);

/// The app font set the crate's own kittests measure with, from `$TYPECORE_FONTS`.
fn test_app_fonts() -> Arc<AppFonts> {
    let dir = typecore_font::env::FONTS
        .get()
        .map(PathBuf::from)
        .expect("TYPECORE_FONTS names the app font set");
    Arc::new(AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads"))
}

/// The screen text the gallery draws: the units', the look's, the panels' and the product's
/// copy.
fn test_resources() -> [&'static Resources; 4] {
    [
        &typecore_l10n::RESOURCES,
        &typecore_look::RESOURCES,
        &crate::RESOURCES,
        &GALLERY_COPY,
    ]
}

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
}

fn harness(
    width: f32,
    height: f32,
    mut draw: impl FnMut(&mut Ui, &mut State) + 'static,
) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: Localizer::new(Language::Korean, &test_resources()),
        app: test_app_fonts(),
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(width, height))
        .build_ui_state(
            move |ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                draw(ui, s);
            },
            state,
        );
    h.run();
    h
}

fn excerpt(before: &str, matched: &str, after: &str) -> SearchExcerpt {
    SearchExcerpt {
        before: before.to_owned(),
        matched: matched.to_owned(),
        after: after.to_owned(),
        cut_before: false,
        cut_after: true,
    }
}

#[test]
fn find_results_snapshot() {
    let mut h = harness(420.0, 260.0, |ui, s| {
        let l10n = &s.l10n;
        let place = |key: &'static str, n: f64| {
            l10n.text_with(Key::message(key), &Args::new().number("number", n))
        };
        let rows = vec![
            ResultRow {
                place: place("gallery-place", 2.0),
                excerpt: excerpt("", "매출", " 412억 원, 전년 같은 분기보다"),
            },
            ResultRow {
                place: place("gallery-place", 3.0),
                excerpt: excerpt("3분기 ", "매출", "은 신규 계약"),
            },
            ResultRow {
                place: place("gallery-place-notes", 3.0),
                excerpt: excerpt("", "매출", "은 신규 계약 34건이"),
            },
        ];
        let title = l10n.text_with(
            Key::message("panels-find-results-title"),
            &Args::new().text("name", "매출").number("count", 3.0),
        );
        let name = l10n.text(Key::message("panels-find-results-name"));
        Frame::new()
            .fill(Surface::Workspace.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                FindResults::new(&s.look, name, title, &rows, Some(1)).show(ui);
            });
    });
    h.snapshot("viewer_find_results");
}

#[test]
fn comments_list_snapshot() {
    let mut h = harness(320.0, 420.0, |ui, s| {
        let l10n = &s.l10n;
        let text = |key: &'static str| l10n.text(Key::message(key));
        let place = l10n.text_with(
            Key::message("gallery-place-named"),
            &Args::new().number("number", 3.0).text("name", "매출"),
        );
        let cards = vec![
            ThreadCard {
                author: "박서연".to_owned(),
                initials: None,
                when: Some(l10n.number(2026.0, Some(0))),
                place: place.clone(),
                text: "412억은 결산 확정치인가요?".to_owned(),
                replies: vec![("김민준".to_owned(), None, "확정치입니다.".to_owned())],
                resolved: false,
            },
            ThreadCard {
                author: "최도윤".to_owned(),
                initials: Some("CD".to_owned()),
                when: None,
                place,
                text: "요약을 고쳐 주세요.".to_owned(),
                replies: Vec::new(),
                resolved: true,
            },
        ];
        Frame::new()
            .fill(Surface::Pane.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                CommentsList::new(
                    &s.look,
                    text("panels-comments-pane-name"),
                    text("panels-comments-close"),
                    [
                        text("panels-comments-previous"),
                        text("panels-comments-next"),
                    ],
                    &cards,
                    Some(0),
                )
                .show(ui);
            });
    });
    h.snapshot("viewer_comments_list");
}

/// The pane of an app that writes comments, with a comment being written: 「새 메모」 before the
/// steps, and the new comment's card above the threads holding the words typed so far.
fn writing_pane(ui: &mut Ui, s: &mut State, draft: &mut String, answers: &mut Vec<CommentsAnswer>) {
    let l10n = &s.l10n;
    let text = |key: &'static str| l10n.text(Key::message(key));
    let place = l10n.text_with(
        Key::message("gallery-place"),
        &Args::new().number("number", 3.0),
    );
    let cards = [ThreadCard {
        author: "최도윤".to_owned(),
        initials: Some("CD".to_owned()),
        when: None,
        place: place.clone(),
        text: "요약을 고쳐 주세요.".to_owned(),
        replies: Vec::new(),
        resolved: false,
    }];
    Frame::new()
        .fill(Surface::Pane.fill(colors(ui)))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            let list = CommentsList::new(
                &s.look,
                text("panels-comments-pane-name"),
                text("panels-comments-close"),
                [
                    text("panels-comments-previous"),
                    text("panels-comments-next"),
                ],
                &cards,
                None,
            )
            .headless()
            .writing(CommentWriting {
                new_comment: text("panels-comments-new"),
                draft: Some(DraftCard {
                    author: "박서연".to_owned(),
                    initials: None,
                    place,
                    text: draft,
                    field: text("panels-comments-field"),
                    post: text("panels-comments-post"),
                    cancel: text("panels-comments-cancel"),
                    focus: false,
                }),
            });
            answers.extend(list.show(ui));
        });
}

#[test]
fn comments_writing_snapshot() {
    let mut draft = "12%는 잠정치인가요?".to_owned();
    let mut h = harness(320.0, 420.0, move |ui, s| {
        writing_pane(ui, s, &mut draft, &mut Vec::new());
    });
    h.run();
    h.snapshot("viewer_comments_writing");
}

/// 「게시」 waits for words; with words it answers `Post`, and 「취소」 answers `Cancel`.
#[test]
fn the_comment_written_is_posted_once_it_holds_words() {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let words = Rc::new(RefCell::new(String::new()));
    let (a, w) = (answers.clone(), words.clone());
    let mut h = harness(320.0, 420.0, move |ui, s| {
        let mut out = Vec::new();
        writing_pane(ui, s, &mut w.borrow_mut(), &mut out);
        a.borrow_mut().extend(out);
    });
    let post = h.state().l10n.text(Key::message("panels-comments-post"));
    let cancel = h.state().l10n.text(Key::message("panels-comments-cancel"));
    h.get_by_label(post.as_str()).click();
    h.run();
    assert!(
        answers.borrow().is_empty(),
        "an empty comment is not posted"
    );
    words.borrow_mut().push_str("확인했습니다");
    h.run();
    h.get_by_label(post.as_str()).click();
    h.run();
    assert_eq!(answers.borrow().as_slice(), [CommentsAnswer::Post]);
    h.get_by_label(cancel.as_str()).click();
    h.run();
    assert_eq!(
        answers.borrow().as_slice(),
        [CommentsAnswer::Post, CommentsAnswer::Cancel]
    );
}

/// The pane of an app that edits comments, the thread `selected` selected: an open thread with
/// a reply, and a resolved one.
fn editing_pane(
    ui: &mut Ui,
    s: &mut State,
    selected: usize,
    reply: &mut String,
    answers: &mut Vec<CommentsAnswer>,
) {
    let l10n = &s.l10n;
    let text = |key: &'static str| l10n.text(Key::message(key));
    let place = l10n.text_with(
        Key::message("gallery-place"),
        &Args::new().number("number", 3.0),
    );
    let cards = [
        ThreadCard {
            author: "박서연".to_owned(),
            initials: None,
            when: None,
            place: place.clone(),
            text: "412억은 결산 확정치인가요?".to_owned(),
            replies: vec![("김민준".to_owned(), None, "확정치입니다.".to_owned())],
            resolved: false,
        },
        ThreadCard {
            author: "최도윤".to_owned(),
            initials: Some("CD".to_owned()),
            when: None,
            place,
            text: "요약을 고쳐 주세요.".to_owned(),
            replies: Vec::new(),
            resolved: true,
        },
    ];
    Frame::new()
        .fill(Surface::Pane.fill(colors(ui)))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            let list = CommentsList::new(
                &s.look,
                text("panels-comments-pane-name"),
                text("panels-comments-close"),
                [
                    text("panels-comments-previous"),
                    text("panels-comments-next"),
                ],
                &cards,
                Some(selected),
            )
            .headless()
            .edits(ThreadEdits {
                thread_actions: text("panels-comments-thread-actions"),
                resolve: text("panels-comments-resolve"),
                delete_thread: text("panels-comments-delete-thread"),
                reply_actions: text("panels-comments-reply-actions"),
                delete_reply: text("panels-comments-delete-reply"),
                reopen: text("panels-comments-reopen"),
                reply_field: text("panels-comments-reply-field"),
                post_reply: text("panels-comments-post-reply"),
                reply,
            });
            answers.extend(list.show(ui));
        });
}

/// A harness drawing [`editing_pane`] with `selected` selected; the answers and the reply.
#[allow(clippy::type_complexity)]
fn editing(
    selected: usize,
) -> (
    Harness<'static, State>,
    Rc<RefCell<Vec<CommentsAnswer>>>,
    Rc<RefCell<String>>,
) {
    let answers = Rc::new(RefCell::new(Vec::new()));
    let reply = Rc::new(RefCell::new(String::new()));
    let (a, r) = (answers.clone(), reply.clone());
    let h = harness(320.0, 460.0, move |ui, s| {
        let mut out = Vec::new();
        editing_pane(ui, s, selected, &mut r.borrow_mut(), &mut out);
        a.borrow_mut().extend(out);
    });
    (h, answers, reply)
}

fn label(h: &Harness<'static, State>, key: &'static str) -> String {
    h.state().l10n.text(Key::message(key)).as_str().to_owned()
}

#[test]
fn comments_edit_snapshot() {
    let (mut h, _, _) = editing(0);
    h.run();
    h.snapshot("viewer_comments_edit");
}

#[test]
fn comments_resolved_snapshot() {
    let (mut h, _, _) = editing(1);
    h.run();
    h.snapshot("viewer_comments_resolved");
}

/// The open thread selected has its 「추가 스레드 작업」 menu, a 「메모 액션 더 보기」 menu for its
/// reply and the 회신 field; no other thread has any. The menus answer the thread's and the
/// reply's commands.
#[test]
fn the_open_thread_selected_is_resolved_deleted_and_its_reply_deleted_from_its_menus() {
    let (mut h, answers, _) = editing(0);
    h.run();
    let thread_actions = label(&h, "panels-comments-thread-actions");
    let reply_actions = label(&h, "panels-comments-reply-actions");
    assert_eq!(h.query_all_by_label(&thread_actions).count(), 1);
    assert_eq!(h.query_all_by_label(&reply_actions).count(), 1);
    assert_eq!(
        h.query_all_by_label(&label(&h, "panels-comments-reply-field"))
            .count(),
        1
    );
    for (row, answer) in [
        ("panels-comments-resolve", CommentsAnswer::ResolveThread(0)),
        (
            "panels-comments-delete-thread",
            CommentsAnswer::DeleteThread(0),
        ),
    ] {
        h.get_by_label(&thread_actions).click();
        h.run();
        h.get_by_label(&label(&h, row)).click();
        h.run();
        assert_eq!(answers.borrow_mut().pop(), Some(answer), "{row}");
    }
    h.get_by_label(&reply_actions).click();
    h.run();
    h.get_by_label(&label(&h, "panels-comments-delete-reply"))
        .click();
    h.run();
    assert_eq!(
        answers.borrow().as_slice(),
        [CommentsAnswer::DeleteReply {
            thread: 0,
            reply: 0
        }]
    );
}

/// 「댓글 게시」 waits for words; with words it answers `PostReply` of the thread selected.
#[test]
fn a_reply_is_posted_once_it_holds_words() {
    let (mut h, answers, reply) = editing(0);
    h.run();
    let post = label(&h, "panels-comments-post-reply");
    h.get_by_label(&post).click();
    h.run();
    assert!(
        !answers.borrow().contains(&CommentsAnswer::PostReply(0)),
        "an empty reply is not posted"
    );
    reply.borrow_mut().push_str("확인했습니다");
    h.run();
    h.get_by_label(&post).click();
    h.run();
    assert_eq!(answers.borrow().last(), Some(&CommentsAnswer::PostReply(0)));
}

/// A resolved thread selected has 「스레드 다시 열기」 and 「스레드 삭제」, no menu and no 회신
/// field.
#[test]
fn a_resolved_thread_selected_is_reopened_or_deleted_by_its_buttons() {
    let (mut h, answers, _) = editing(1);
    h.run();
    assert_eq!(
        h.query_all_by_label(&label(&h, "panels-comments-thread-actions"))
            .count(),
        0
    );
    assert_eq!(
        h.query_all_by_label(&label(&h, "panels-comments-reply-field"))
            .count(),
        0
    );
    h.get_by_label(&label(&h, "panels-comments-reopen")).click();
    h.run();
    h.get_by_label(&label(&h, "panels-comments-delete-thread"))
        .click();
    h.run();
    assert_eq!(
        answers.borrow().as_slice(),
        [
            CommentsAnswer::ReopenThread(1),
            CommentsAnswer::DeleteThread(1)
        ]
    );
}

/// Without its header the list keeps its steps and cards and draws no name and no close button
/// of its own: a host's header (the editor's right pane) names and closes it.
#[test]
fn the_comments_list_without_its_header_keeps_its_steps_and_cards() {
    for headless in [false, true] {
        let h = harness(320.0, 300.0, move |ui, s| {
            let text = |key: &'static str| s.l10n.text(Key::message(key));
            let cards = [ThreadCard {
                author: "김민준".to_owned(),
                initials: None,
                when: None,
                place: text("panels-comments-pane-name"),
                text: "확정치입니다.".to_owned(),
                replies: Vec::new(),
                resolved: false,
            }];
            let list = CommentsList::new(
                &s.look,
                text("panels-comments-pane-name"),
                text("panels-comments-close"),
                [
                    text("panels-comments-previous"),
                    text("panels-comments-next"),
                ],
                &cards,
                None,
            );
            match headless {
                true => list.headless().show(ui),
                false => list.show(ui),
            };
        });
        let close = h.state().l10n.text(Key::message("panels-comments-close"));
        let previous = h
            .state()
            .l10n
            .text(Key::message("panels-comments-previous"));
        assert_eq!(
            h.query_by_label(close.as_str()).is_some(),
            !headless,
            "the close button stands only in the list's own header"
        );
        assert!(
            h.query_all_by_label_contains(previous.as_str())
                .next()
                .is_some()
        );
        assert!(
            h.query_all_by_label_contains("확정치입니다.")
                .next()
                .is_some()
        );
    }
}

/// The buttons stand where the mockup puts them: without the list's own header, right under
/// the host's header line (`vgComments`: no padding above them), and under its own header 38
/// points down (`.pane-h`: 12 above, the 18 point close button's row, 8 below); a draft's place
/// line follows its author's row with no space between (`.mn-card .pn-at`).
#[test]
fn the_comments_buttons_and_the_draft_stand_where_the_mockup_puts_them() {
    for (headless, want) in [(true, 0.0), (false, 38.0)] {
        let origin = Rc::new(Cell::new(f32::NAN));
        let o = origin.clone();
        let h = harness(320.0, 420.0, move |ui, s| {
            o.set(ui.cursor().top());
            let text = |key: &'static str| s.l10n.text(Key::message(key));
            let list = CommentsList::new(
                &s.look,
                text("panels-comments-pane-name"),
                text("panels-comments-close"),
                [
                    text("panels-comments-previous"),
                    text("panels-comments-next"),
                ],
                &[],
                None,
            );
            match headless {
                true => list.headless().show(ui),
                false => list.show(ui),
            };
        });
        let previous = h
            .state()
            .l10n
            .text(Key::message("panels-comments-previous"));
        let top = h.get_by_label(previous.as_str()).rect().top() - origin.get();
        assert_eq!(top, want, "the buttons' top, headless {headless}");
    }
    let mut draft = "12%는 잠정치인가요?".to_owned();
    let h = harness(320.0, 420.0, move |ui, s| {
        writing_pane(ui, s, &mut draft, &mut Vec::new());
    });
    let name = h.get_by_label("박서연").rect();
    let place = h
        .get_all_by_label("슬라이드 3")
        .next()
        .expect("the draft's place")
        .rect();
    // The author's row is the avatar's 22 points with the name in its middle; the place line
    // follows the row with no space between.
    let below = place.top() - name.bottom();
    assert!(
        (below - (22.0 - name.height()) / 2.0).abs() < 0.5,
        "the draft's place stands {below} under the author's name"
    );
}

#[test]
fn every_panel_widget_is_catalogued_and_in_the_gallery() {
    let snapshots = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let drawn: Vec<&str> = GALLERY
        .iter()
        .flat_map(|(_, w)| w.iter().copied())
        .collect();
    for entry in CATALOGUE {
        assert!(
            drawn.contains(&entry.widget),
            "{} is in no gallery snapshot",
            entry.widget
        );
    }
    for (name, _) in GALLERY {
        assert!(
            snapshots.join(format!("{name}.png")).is_file(),
            "the gallery names {name}, which no snapshot wrote"
        );
    }
    let source = [
        include_str!("mod.rs"),
        include_str!("find_results.rs"),
        include_str!("comments_list.rs"),
    ]
    .concat();
    let defined: Vec<&str> = source
        .lines()
        .filter_map(|l| {
            let rest = l
                .strip_prefix("pub struct ")
                .or_else(|| l.strip_prefix("pub enum "))?;
            rest.split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
        })
        // The catalogue's own type.
        .filter(|name| *name != "PanelWidget")
        .collect();
    for name in defined {
        assert!(
            CATALOGUE
                .iter()
                .any(|e| e.widget == name || e.parts.contains(&name)),
            "{name} is defined in the widget module but not in its CATALOGUE"
        );
    }
}
