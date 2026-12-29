//! The tokens of the look: the colours that do not follow the theme (the themed ones are the
//! [`palette`](crate::palette)'s), the content widths of an information page and the sizes
//! the widgets are drawn at, in screen points.
//!
//! Every value comes from the public viewer design (`typeslides-builder`
//! `docs/design/viewer.md` 「모양」) or, where that design names a widget without its numbers,
//! from the viewer frames of the editor's UI mockup (`typeslides-editor`
//! `docs/design/mockup`), which viewer.md names as the source of a value it calls 「목업」.
//! Each constant says which.

use egui::Color32;

/// What the dark menu of a dark view and the show controls is drawn in (viewer.md
/// 「치수」 발표자 보기 · 메뉴, and the row under the pointer from the mockup `.vw-menu div.hov`).
pub mod dark_menu {
    use egui::Color32;

    /// `#2B2B2B`: the menu's background.
    pub const FILL: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);
    /// `#3D3D3D`: its border, its separators and the row under the pointer.
    pub const BORDER: Color32 = Color32::from_rgb(0x3D, 0x3D, 0x3D);
    /// `#E0E0E0`: a row's name.
    pub const TEXT: Color32 = Color32::from_rgb(0xE0, 0xE0, 0xE0);
    /// `#8A8A8A`: a row's shortcut.
    pub const SHORTCUT: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x8A);
}

/// Dark surfaces, drawn dark in both themes: a page shown on the whole screen or in a window
/// view, the panel beside it, and the bars and tools drawn on them (viewer.md 「치수」 발표자
/// 보기, 슬라이드 쇼 and 읽기용 보기).
pub mod dark {
    use egui::Color32;

    /// `#000000`: what a page shown on the whole screen or in a window view leaves around it,
    /// and a screen with no page (viewer.md 「치수」 읽기용 보기 · 슬라이드).
    pub const BLACK: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    /// `#191919`: the panel beside a page shown on the whole screen (viewer.md 「치수」 발표자
    /// 보기).
    pub const PANEL: Color32 = Color32::from_rgb(0x19, 0x19, 0x19);
    /// `#A3A3A3`: text on the dark panel and on a screen with no page (viewer.md 「치수」 발표자
    /// 보기, 슬라이드 쇼 · 끝 화면 문구).
    pub const TEXT: Color32 = Color32::from_rgb(0xA3, 0xA3, 0xA3);
    /// `#303030`: separators on the dark panel (viewer.md 「치수」 발표자 보기).
    pub const LINE: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
    /// `#B5B5B5`: the names and icons of the tools on the dark panel (viewer.md 「치수」 발표자
    /// 보기 · 위 도구).
    pub const TOOL_TEXT: Color32 = Color32::from_rgb(0xB5, 0xB5, 0xB5);
    /// White at 16 % (premultiplied): a tool under the pointer on the dark surfaces (viewer.md
    /// 「치수」 슬라이드 쇼 · 쇼 도구 막대).
    pub const TOOL_HOVER: Color32 = Color32::from_rgba_premultiplied(41, 41, 41, 41);
    /// A tools bar button's icon and name in white, the name 14 points (mockup `.vw-ctl span`,
    /// `.vw-ctl span.vk-lab`).
    pub const TOOLS_INK: Color32 = Color32::WHITE;
    pub const TOOLS_TEXT: f32 = 14.0;
    /// The bar in the band under a page shown in a window view: 34 high (the band PowerPoint
    /// leaves under a 16:9 page in a 1600 x 1000 window), 12 from the window's sides, its
    /// buttons and text 4 apart (viewer.md 「치수」 읽기용 보기 · 읽기 막대).
    pub const BAR_HEIGHT: f32 = 34.0;
    pub const BAR_MARGIN: i8 = 12;
    pub const BAR_GAP: f32 = 4.0;
    /// A window view's title bar: 32 high in `#FFFFFF`, its title in `#595959` starting 3.5
    /// right of the window buttons' room (viewer.md 「치수」 읽기용 보기 · 제목 표시줄; the
    /// capture's title starts at 85.5 in a window whose buttons take 82).
    pub const TITLE_HEIGHT: f32 = 32.0;
    pub const TITLE_GAP: f32 = 3.5;
}

/// How opaque a disabled button's icon is painted: the same path at 35 % (viewer.md 「아이콘」).
pub const DISABLED_OPACITY: f32 = 0.35;

/// The widest an information page's content column grows: title, lists, tables and button
/// rows (viewer.md 「정보 쪽」).
pub const CONTENT_WIDTH: f32 = 960.0;

/// The widest a paragraph inside the content column grows (viewer.md 「정보 쪽」).
pub const PROSE_WIDTH: f32 = 720.0;

/// The widest an empty-state or error notice centred in the page grows (viewer.md 「정보 쪽」).
pub const NOTICE_WIDTH: f32 = 560.0;

/// The widest a summary or preview column right of the content column grows (viewer.md
/// 「정보 쪽」).
pub const SIDE_WIDTH: f32 = 360.0;

/// The gap between the content column and the side column (viewer.md 「정보 쪽」).
pub const SIDE_GAP: f32 = 28.0;

/// Text sizes, in points.
pub mod text {
    /// The toolbar, message bars, fields and menus of the list views (viewer.md 「치수」 창,
    /// 「색」 메시지 막대).
    pub const BODY: f32 = 12.5;
    /// The status bar (viewer.md 「치수」 창).
    pub const STATUS: f32 = 12.0;
    /// A secondary button's and a checkbox's text (mockup `.pbtn`, `.check`).
    pub const SMALL: f32 = 12.0;
    /// A large button's text and the recent list's rows (mockup `.vw-openrow .pbtn`,
    /// `.bs-list .r`).
    pub const LARGE: f32 = 13.0;
    /// An empty area's notice title and its hint (mockup `.vw-empty h3`, `.vw-empty`).
    pub const NOTICE_TITLE: f32 = 18.0;
    pub const NOTICE_HINT: f32 = 14.0;
    /// A dialog's heading, bold (viewer.md 「대화상자 치수」; mockup `.dlg .dh`).
    pub const DIALOG_TITLE: f32 = 13.0;
    /// An information page's title (viewer.md 「정보 쪽」 시작 쪽).
    pub const PAGE_TITLE: f32 = 24.0;
    /// A dark view's top tools' names (viewer.md 「치수」 발표자 보기 · 위 도구: 이름 12).
    pub const DARK_TOOL: f32 = 12.0;
    /// The dark menu's row names at a pointer: PowerPoint's menu text, 13 (viewer.md 「치수」
    /// 발표자 보기 · 메뉴).
    pub const DARK_MENU: f32 = 13.0;
    /// The dark menu's shortcuts at a pointer (viewer.md 「치수」 발표자 보기 · 메뉴).
    pub const DARK_MENU_SHORTCUT: f32 = 12.0;
    /// A light menu row's shortcut (mockup `.popmenu small`).
    pub const MENU_SHORTCUT: f32 = 10.5;
    /// The line under a name in a status indicator's popover: the pages it is used on, why it
    /// was not read (mockup `.vw-popr small`).
    pub const POPOVER_DETAIL: f32 = 11.0;
    /// The hint at the foot of a status indicator's popover (mockup `.vw-popf`).
    pub const POPOVER_HINT: f32 = 11.5;
    /// How high a line of the windows' text stands, as a multiple of its size (mockup
    /// `--ui-line`): a button's text takes this line whatever height its font gives the letters.
    pub const LINE_HEIGHT: f32 = 1.2;
}

/// The tint an image is drawn with to show its own pixels: a page's picture, the logo. It is
/// the same in both themes, since a page is drawn as authored.
pub const AS_DRAWN: Color32 = Color32::WHITE;

/// The width of every line and border the widgets draw.
pub const LINE_WIDTH: f32 = 1.0;

/// How much of the selection colour a text selection is drawn in: the find highlight's 22 %
/// (viewer.md 「치수」 찾기).
pub const SELECTION_OPACITY: f32 = 0.22;

/// How wide the strip along a pane's edge that takes a drag to resize it is, centred on the edge.
pub const RESIZE_REACH: f32 = 8.0;

/// The find's marks and its results list (viewer.md 「치수」 찾기, mockup `.vw-hl`, `.vw-fres`,
/// `.vw-thumbs .vw-hit`).
pub mod find {
    /// How much of the selection colour the current hit is drawn in: 38 %.
    pub const CURRENT_OPACITY: f32 = 0.38;
    /// The selection-colour outline around the current hit, and around the element a comment
    /// points at.
    pub const CURRENT_OUTLINE: f32 = 3.0;
    /// The results list's width, and its space from the page area's right and top edges.
    pub const RESULTS_WIDTH: f32 = 330.0;
    pub const RESULTS_RIGHT: f32 = 12.0;
    pub const RESULTS_TOP: f32 = 10.0;
    /// The results list's text, its rows' padding, the place column and its corner radius.
    pub const RESULTS_TEXT: f32 = 12.5;
    pub const ROW_PADDING: [f32; 2] = [12.0, 7.0];
    pub const PLACE_WIDTH: f32 = 74.0;
    pub const RESULTS_RADIUS: u8 = 8;
    /// The most rows the results list shows before it scrolls.
    pub const RESULTS_HEIGHT: f32 = 420.0;
    /// A badge on a preview: its text, height, corner radius, padding and space from the
    /// preview's top right corner (the hit count and 「방금 바뀜」 alike).
    pub const BADGE_TEXT: f32 = 10.5;
    pub const BADGE_HEIGHT: f32 = 16.0;
    pub const BADGE_PADDING: f32 = 5.0;
    pub const BADGE_INSET: f32 = 4.0;
}

/// The sides of the icon sizes, in points ([`IconSize`](crate::IconSize)).
pub mod icon {
    /// A message bar's close button and a checkbox's mark (mockup `.fx-msg-x`).
    pub const S12: u16 = 12;
    /// A button's and a text field's icon (mockup `.pbtn`, `.vtool .find`).
    pub const S14: u16 = 14;
    /// The status bar (viewer.md 「치수」 창).
    pub const S15: u16 = 15;
    /// A message bar (viewer.md 「색」 메시지 막대) and a large button (mockup
    /// `.vw-openrow .pbtn`).
    pub const S16: u16 = 16;
    /// The backstage menu's rows (mockup `.bs-menu svg`).
    pub const S18: u16 = 18;
    /// A toolbar button (viewer.md 「위젯」), a dark view's top tools and the recent
    /// list's rows (mockup `.bs-list .r`).
    pub const S20: u16 = 20;
    /// A dark view's bottom tools and the show controls (viewer.md 「치수」).
    pub const S28: u16 = 28;
    /// A large button of the editor's ribbon (mockup `.big .bi svg`).
    pub const S32: u16 = 32;
    /// A pane with nothing to list, or one that could not be read (mockup `.m3a-big svg`).
    pub const S36: u16 = 36;
    /// A page that could not be drawn (viewer.md 「치수」 창 · 그리지 못한 슬라이드).
    pub const S48: u16 = 48;
}

/// The mark over a picture on a slide that cannot be shown (viewer.md 「치수」 슬라이드 · 그릴 수
/// 없는 그림), in screen points whatever the zoom, as PowerPoint 16.114 draws it (measured at
/// 60 % and 119 %).
pub mod unshown {
    /// The border's width.
    pub const BORDER_WIDTH: f32 = 1.0;
    /// The icon's side, and how far in from the box's top left corner it and the words stand.
    pub const ICON: f32 = 14.0;
    pub const INSET: f32 = 7.0;
    /// Where the words start from the box's left edge, and what they keep clear of its right.
    pub const WORDS_LEFT: f32 = 27.5;
    pub const WORDS_RIGHT: f32 = 4.0;
    /// The words' size and line spacing.
    pub const WORDS_SIZE: f32 = 10.5;
    pub const WORDS_LINE: f32 = 12.5;
}

/// A scroll area's thumb while its content runs past it, shown at rest as PowerPoint 16.114's
/// 도형 서식 pane shows it (measured: 9 pt wide, 4 pt from the area's right edge; mockup
/// `.sbar-mark`).
pub mod scroll {
    /// The thumb's width.
    pub const WIDTH: f32 = 9.0;
    /// The space between the thumb and the area's edge.
    pub const MARGIN: f32 = 4.0;
    /// How much darker the thumb is drawn under the pointer, as a multiple of its rest opacity.
    pub const HOVER_DARKEN: f32 = 1.6;
}

/// Popovers and the light menu (viewer.md 「위젯」 팝오버와 메뉴; mockup `.vw-pop`, `.vw-ddm`).
pub mod popover {
    use egui::{Color32, Margin, Shadow};

    /// The corner radius (viewer.md).
    pub const RADIUS: u8 = 8;
    /// The shadow: 0 8 24 at 18 % black (mockup `.vw-pop`, `.vw-ddm`).
    pub const SHADOW: Shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(46),
    };
    /// The space above and below the rows (mockup `.vw-ddm`).
    pub const MARGIN: Margin = Margin::symmetric(0, 4);
    /// A status indicator's popover: its width (viewer.md 「위젯」 상태 표시의 팝오버; mockup
    /// `.vw-pop`).
    pub const REPORT_WIDTH: f32 = 380.0;
    /// The space at a report header's ends and above and below its text (mockup `.vw-poph`).
    pub const HEADER_PADDING: (f32, f32) = (14.0, 9.0);
    /// The space at a report row's ends and above and below its text (mockup `.vw-popr`).
    pub const ROW_PADDING: (f32, f32) = (14.0, 7.0);
    /// The space at a report hint's ends and above and below its text (mockup `.vw-popf`).
    pub const HINT_PADDING: (f32, f32) = (14.0, 8.0);
    /// The column of the arrow between a name and what stands in for it, and the gap on each
    /// side of it (mockup `.vw-popr`: `1fr 18px 1fr`, gap 6).
    pub const ARROW_COLUMN: f32 = 18.0;
    pub const ROW_GAP: f32 = 6.0;
}

/// Menu rows (mockup `.vw-ddm div`, `.popmenu hr`, `.vw-menu div`, `.vw-menu hr`; the dark
/// menu's numbers are viewer.md 「치수」 발표자 보기 · 메뉴).
pub mod menu {
    use egui::{Color32, Margin, Shadow};

    /// A light row's space at its ends and above and below its text (a row 24 high, as PowerPoint's
    /// menu rows are: 80-menu-02 of the editor's PowerPoint reference).
    pub const LIGHT_PADDING: (f32, f32) = (14.0, 4.5);
    /// The space between a menu and the reason a dimmed row of it tells beside it.
    pub const REASON_GAP: f32 = 4.0;
    /// A light menu's narrowest width (mockup `.vw-ddm`).
    pub const LIGHT_MIN_WIDTH: f32 = 170.0;
    /// The name over a list's rows (mockup `.dropmenu .h`): 11 point, 12 at the ends, 6 above and
    /// 2 below.
    pub const LIST_HEADING_TEXT: f32 = 11.0;
    pub const LIST_HEADING_PADDING: Margin = Margin {
        left: 12,
        right: 12,
        top: 6,
        bottom: 2,
    };
    /// The space above and below a light separator (mockup `.popmenu hr`).
    pub const LIGHT_SEPARATOR_MARGIN: f32 = 4.0;
    /// A dark row's space at its ends and above and below its text (viewer.md: 4 x 16, a row
    /// 24 high as PowerPoint's menu rows are).
    pub const DARK_PADDING: (f32, f32) = (16.0, 4.0);
    /// A dark menu's narrowest width (viewer.md: 196 or more).
    pub const DARK_MIN_WIDTH: f32 = 196.0;
    /// The dark menu's corner radius (viewer.md).
    pub const DARK_RADIUS: u8 = 10;
    /// The space above and below a dark separator (mockup `.vw-menu hr`).
    pub const DARK_SEPARATOR_MARGIN: f32 = 5.0;
    /// The space above and below the dark menu's rows (mockup `.vw-menu`).
    pub const DARK_MARGIN: Margin = Margin::symmetric(0, 4);
    /// The dark menu's shadow: 0 12 32 at 50 % black (mockup `.vw-menu`).
    pub const DARK_SHADOW: Shadow = Shadow {
        offset: [0, 12],
        blur: 32,
        spread: 0,
        color: Color32::from_black_alpha(128),
    };
    /// The gap between a row's icon and its name, and between its name and its shortcut.
    pub const ICON_GAP: f32 = 8.0;
    pub const SHORTCUT_GAP: f32 = 30.0;
    /// At the touch sizes: a light menu's names 13.5 with 16 at the ends; a dark menu's names
    /// 14 and keys 12.5 with 18 at the ends, at least 280 wide (mockup `.vk-win
    /// .popmenu.vk-menu div`, `.vk-full .vk-menu.popmenu`).
    pub const TOUCH_LIGHT_TEXT: f32 = 13.5;
    pub const TOUCH_LIGHT_PADDING: f32 = 16.0;
    pub const TOUCH_DARK_TEXT: f32 = 14.0;
    pub const TOUCH_DARK_SHORTCUT: f32 = 12.5;
    pub const TOUCH_DARK_PADDING: f32 = 18.0;
    pub const TOUCH_DARK_MIN_WIDTH: f32 = 280.0;
}

/// The toolbar (viewer.md 「창 구성」, 「치수」 창; mockup `.vtool`, `.sm`, `.vsep`).
pub mod toolbar {
    use egui::Margin;

    /// The row's height (viewer.md 「창 구성」 도구 막대, 33~73).
    pub const TOOLBAR_HEIGHT: f32 = 40.0;
    /// A button's height (viewer.md 「치수」 창).
    pub const BUTTON_HEIGHT: f32 = 28.0;
    /// The space at the row's ends and above and below its buttons (mockup `.vtool`).
    pub const MARGIN: Margin = Margin::symmetric(10, 6);
    /// The gap between buttons (mockup `.vtool`).
    pub const BUTTON_GAP: f32 = 4.0;
    /// Space left and right of a button's content (mockup `.sm`).
    pub const PADDING: f32 = 5.0;
    /// Space between a button's icon and its name (mockup `.sm`).
    pub const GAP: f32 = 4.0;
    /// A button's corner radius (mockup `.sm`).
    pub const RADIUS: u8 = 4;
    /// A separator's height and the space either side of it (mockup `.vsep`).
    pub const SEPARATOR_HEIGHT: f32 = 18.0;
    pub const SEPARATOR_MARGIN: f32 = 3.0;
}

/// The window's bars and panes (viewer.md 「창 구성」, 「치수」 창).
pub mod window {
    /// The title bar's height (viewer.md 「치수」 창 · 제목 표시줄, 0~33).
    pub const TITLE_BAR_HEIGHT: f32 = 33.0;
    /// The room the macOS window buttons (close, minimize, zoom) take at the left end of a title
    /// bar the app draws under them, up to where its own buttons start: the mockup's
    /// `.titlebar` padding 12, the three 12 point lights 8 apart and their margin 18.
    pub const WINDOW_BUTTONS_WIDTH: f32 = 82.0;
    /// The title bar's buttons (viewer.md 「치수」 창 · 제목 표시줄 단추, PowerPoint 16.114's quick
    /// access, measured): the first stands 100 from the window's left edge when the window has
    /// the system's buttons, each 28 wide with no space between them, its icon 16 in its middle.
    pub const TITLE_BUTTONS_LEFT: f32 = 100.0;
    pub const TITLE_BUTTON_WIDTH: f32 = 28.0;
    /// The side of the chevron beside a title bar button, which opens a list.
    pub const TITLE_LIST: f32 = 16.0;
    pub const TITLE_BUTTON_HEIGHT: f32 = 24.0;
    /// The space between the 「…」 at the end of the title bar's buttons and the menu it opens
    /// under it from its left end (viewer.md 「치수」 창 · 제목 표시줄 단추; PowerPoint 16.114,
    /// measured: the menu's top 6 under the button's).
    pub const TITLE_MENU_GAP: f32 = 6.0;
    /// The space between the title bar's buttons and the document's name, and between the
    /// name's icon, the name and its state (mockup `.titlebar` gap 10, `.doc-title` gap 6).
    pub const TITLE_GAP: f32 = 6.0;
    /// The comments pane's width (viewer.md 「창 구성」 메모 창).
    pub const COMMENTS_WIDTH: f32 = 300.0;
    /// The smallest window the apps open (the mockup's 「뷰어 · 작은 창의 시작 쪽」, 800 × 600).
    pub const MIN_WINDOW: [f32; 2] = [800.0, 600.0];
}

/// The status bar (viewer.md 「창 구성」; mockup `.status`, `.status .seg`, `.status .vb`).
pub mod status {
    use egui::Margin;

    /// The bar's height (viewer.md 「창 구성」 상태 표시줄, 973~1000): the 「상태 표시줄 높이」
    /// setting's 「보통」.
    pub const STATUS_BAR_HEIGHT: f32 = 27.0;
    /// The bar's heights the 「상태 표시줄 높이」 setting chooses: 「작게」, 「보통」 and 「크게」
    /// (viewer.md 「치수」 상태 표시줄 높이).
    pub const STATUS_BAR_HEIGHTS: [f32; 3] = [23.0, STATUS_BAR_HEIGHT, 31.0];
    /// The space at the bar's ends and above and below its segments (mockup `.status`).
    pub const MARGIN: Margin = Margin::symmetric(12, 3);
    /// The gap between segments (mockup `.status`).
    pub const SEGMENT_GAP: f32 = 16.0;
    /// A segment's height and an icon-only segment's width (mockup `.status .vb`).
    pub const SEGMENT_HEIGHT: f32 = 20.0;
    pub const ICON_BUTTON_WIDTH: f32 = 26.0;
    /// Space between a segment's icon and its name (mockup `.status .seg`).
    pub const GAP: f32 = 4.0;
    /// Space left and right of a segment that is on (mockup `.status .seg.on`).
    pub const ON_PADDING: f32 = 6.0;
    /// A segment's corner radius (mockup `.status .seg.on`).
    pub const RADIUS: u8 = 4;
}

/// The status bar's zoom control (mockup `statusbar` `.zoom`, `.zoom .track`, `.zoom .track i`).
pub mod zoom {

    /// The space between its parts.
    pub const GAP: f32 = 6.0;
    /// The track: 100 x 3, `#B8B8B8`, rounded.
    pub const TRACK_WIDTH: f32 = 100.0;
    pub const TRACK_HEIGHT: f32 = 3.0;
    pub const TRACK_RADIUS: u8 = 2;
    /// The thumb: a 13 point white circle with a `#A0A0A0` border.
    pub const THUMB: f32 = 13.0;
    /// 「−」 and 「+」: the corner of their pointer-over fill (each is as wide as its glyph).
    pub const SIGN_RADIUS: u8 = 4;
}

/// The keyboard shortcuts sheet (viewer.md 「치수」 키보드 바로 가기; mockup `.vw-ktab`, `.vw-kg`,
/// `.vw-kg h4`, `.vw-kg div`, `.vw-kg kbd`).
pub mod keys {

    /// The space between two cards side by side.
    pub const CARD_GAP: f32 = 14.0;
    /// A card's corner and the space inside it (12 at its sides, 8 above and below); its border
    /// is the palette's `keys_card_border`.
    pub const CARD_RADIUS: u8 = 8;
    pub const CARD_PADDING: (i8, i8) = (12, 8);
    /// A card's heading: 13 bold, 2 above it and 6 below.
    pub const HEADING_SIZE: f32 = 13.0;
    pub const HEADING_ABOVE: f32 = 2.0;
    pub const HEADING_BELOW: f32 = 6.0;
    /// A row: 3 above and below, the gap between its name and its keys, and the line above it,
    /// `#F3F3F3`.
    pub const ROW_PADDING: f32 = 3.0;
    pub const ROW_GAP: f32 = 10.0;
    /// A key cap: 11.5 text, `#F1F1F1` with a `#D6D6D6` border, a corner of 4 and 5 at its
    /// sides.
    pub const CAP_TEXT: f32 = 11.5;
    pub const CAP_RADIUS: u8 = 4;
    pub const CAP_PADDING: f32 = 5.0;
}

/// The primary and secondary buttons (mockup `.pbtn`, `.vw-openrow .pbtn`).
pub mod button {
    use crate::icons::IconSize;

    /// The sizes of a button: its text, the space around it, its icon and the gap after the
    /// icon.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct ButtonMetrics {
        /// Its text size.
        pub text: f32,
        /// Space at its ends and above and below its text.
        pub padding: (f32, f32),
        /// Its icon's size.
        pub icon: IconSize,
        /// The gap after the icon.
        pub gap: f32,
    }

    /// A button's corner radius (mockup `.pbtn`).
    pub const RADIUS: u8 = 5;
    /// A dialog's, a message bar's and a page's button at the touch sizes, at least the touch
    /// target high, 8 round (mockup `.vk-win .msgbar .pbtn`, `.vk-win .dlg .pbtn`).
    pub const TOUCH: ButtonMetrics = ButtonMetrics {
        text: super::touch::TEXT,
        padding: (16.0, 5.0),
        icon: IconSize::S14,
        gap: 5.0,
    };
    pub const TOUCH_RADIUS: u8 = 8;
    /// A dialog's, a message bar's and a page row's button (mockup `.pbtn`).
    pub const REGULAR: ButtonMetrics = ButtonMetrics {
        text: super::text::SMALL,
        padding: (10.0, 5.0),
        icon: IconSize::S14,
        gap: 5.0,
    };
    /// A dialog's button row's button: the regular button 24 points high and at least
    /// [`DIALOG_MIN_WIDTH`] wide, as PowerPoint 16.114's dialogs draw 「취소」 and 「확인」
    /// (viewer.md 「대화상자 치수」 단추 줄, measured).
    pub const DIALOG: ButtonMetrics = ButtonMetrics {
        text: super::text::SMALL,
        padding: (10.0, 3.8),
        icon: IconSize::S14,
        gap: 5.0,
    };
    pub const DIALOG_MIN_WIDTH: f32 = 70.0;
    /// An alert's button: its text 13 points and the button 28 high, as wide as the alert's
    /// button row gives it (viewer.md 「대화상자 치수」 알림, measured).
    pub const ALERT: ButtonMetrics = ButtonMetrics {
        text: super::text::LARGE,
        padding: (10.0, 5.2),
        icon: IconSize::S14,
        gap: 5.0,
    };
    /// A message bar's button: the regular button 20 points high (mockup `.msgbar .pbtn`).
    pub const BAR: ButtonMetrics = ButtonMetrics {
        text: super::text::SMALL,
        padding: (10.0, 1.8),
        icon: IconSize::S14,
        gap: 5.0,
    };
    /// The button of a list's row: its text 11.5 points, 2 above and below it and 8 at its ends
    /// (mockup `.fx-acts .pbtn`).
    pub const ROW: ButtonMetrics = ButtonMetrics {
        text: super::text::POPOVER_HINT,
        padding: (8.0, 2.0),
        icon: IconSize::S14,
        gap: 5.0,
    };
    /// The box of a value picked in another window (viewer.md 「위젯」 대화상자 글자 칸): a dialog's
    /// text field, [`super::field::DIALOG_HEIGHT`] high with the border inside it.
    pub const FIELD: ButtonMetrics = ButtonMetrics {
        text: super::text::BODY,
        padding: (super::field::PADDING - super::LINE_WIDTH, 4.25),
        icon: IconSize::S14,
        gap: super::field::GAP,
    };
    /// The start page's 「찾아보기…」 (mockup `.vw-openrow .pbtn`).
    pub const LARGE: ButtonMetrics = ButtonMetrics {
        text: super::text::LARGE,
        padding: (14.0, 6.0),
        icon: IconSize::S16,
        gap: 6.0,
    };
}

/// A warning line in a dialog (mockup `.vw-warnline`): a 14 point icon and a 12 point text, top
/// aligned, 6 apart.
pub mod warning_line {
    /// Space between the icon and the text.
    pub const GAP: f32 = 6.0;
    /// How far the icon stands below the line's top.
    pub const ICON_DROP: f32 = 1.0;
}

/// The message bar (mockup `.msgbar`): 28 points high with its buttons 20 points high, as
/// PowerPoint 16.114 draws its message bar (measured).
pub mod message {
    /// Space at the bar's ends and above and below its content: a 20 point button, the padding
    /// and the top line make the bar's 28 points.
    pub const PADDING: (f32, f32) = (14.0, 3.5);
    /// The bar's least height at the pointer sizes.
    pub const HEIGHT: f32 = 28.0;
    /// The radius of the bar's two bottom corners; its top corners are square. PowerPoint
    /// 16.114 rounds them over 15.5 points along each edge, which a circular arc of 16
    /// follows within 0.07 of a pixel's coverage at a point per pixel (measured).
    pub const CORNER_RADIUS: f32 = 16.0;
    /// At the touch sizes: 14 at the left, the touch gap at the right, 4 above and below
    /// (mockup `.vk-win .msgbar`), as (left, right, vertical).
    pub const TOUCH_PADDING: (f32, f32, f32) = (14.0, 8.0, 4.0);
    /// Space between the icon, the text, the buttons and the close button.
    pub const GAP: f32 = 10.0;
    /// Space between a bar that stands above a page and the page (viewer.md 「치수」 메시지 막대
    /// 아래의 쪽).
    pub const PAGE_GAP: f32 = 4.0;
    /// The progress bar after the text of a bar telling of a download (「글꼴 받는 중」):
    /// its size, its corners' radius and the space before it (mockup `.vw-fprog`).
    pub const PROGRESS_WIDTH: f32 = 160.0;
    pub const PROGRESS_HEIGHT: f32 = 5.0;
    pub const PROGRESS_RADIUS: u8 = 3;
    pub const PROGRESS_GAP: f32 = 8.0;
}

/// The dialog frame (mockup `.scrim`, `.dlg`, `.dlg .dh`, `.dlg .db`, `.dlg .df`).
pub mod dialog {
    use egui::{Color32, Margin, Shadow};

    /// A dialog's width unless its kind has its own (mockup `.dlg`).
    pub const DIALOG_WIDTH: f32 = 560.0;
    /// 「PDF로 내보내기」 (viewer.md 「PDF로 내보내기」: 너비 500).
    pub const EXPORT_WIDTH: f32 = 500.0;
    /// A question before an action, as the overwrite question (viewer.md 「PDF로 내보내기」 같은
    /// 이름: 대화상자(너비 460); mockup 「뷰어 · PDF 덮어쓰기 확인」 `.dlg`).
    pub const QUESTION_WIDTH: f32 = 460.0;
    /// An alert, as PowerPoint 16.114 draws its alerts (viewer.md 「대화상자 치수」 알림, measured:
    /// 260 × 192 with two lines of message and one button, 260 × 208 with three and two).
    pub const ALERT_WIDTH: f32 = 260.0;
    /// How far in from the window's left edge a dialog stands that leaves the page in sight
    /// (mockup `tbMapDialog`: `padding-left:24px`).
    pub const BESIDE_LEFT: f32 = 24.0;
    /// The backdrop: black at 18 % (mockup `.scrim`).
    pub const BACKDROP: Color32 = Color32::from_black_alpha(46);
    /// The box's corner radius.
    pub const RADIUS: u8 = 10;
    /// The box's shadow: 0 16 48 at 30 % black.
    pub const SHADOW: Shadow = Shadow {
        offset: [0, 16],
        blur: 48,
        spread: 0,
        color: Color32::from_black_alpha(77),
    };
    /// The heading's height, its title centred in it; with the line under it the title bar is
    /// 31 high, as PowerPoint 16.114's dialogs draw theirs (viewer.md 「대화상자 치수」, measured).
    pub const HEADING_HEIGHT: f32 = 30.0;
    /// The space at the heading's ends: the title stands 20 in.
    pub const HEADING_MARGIN: Margin = Margin::symmetric(20, 0);
    /// The space either side of the arrow between a heading's link and the title (viewer.md
    /// 「대화상자 치수」 제목줄의 링크).
    pub const HEADING_LINK_GAP: f32 = 4.0;
    /// The space around the body: 20 at its sides and above and below it.
    pub const BODY_MARGIN: Margin = Margin::same(20);
    /// A body's names and the fields of their values in two columns (viewer.md 「대화상자 치수」
    /// 이름과 칸; mockup `.vw-dlgf`): the names' column, the gap after it and the gap between two
    /// rows. A field takes what the names leave of the body.
    pub const LABEL_WIDTH: f32 = 90.0;
    pub const COLUMN_GAP: f32 = 10.0;
    pub const ROW_GAP: f32 = 8.0;
    /// The text size of a sentence that explains what a dialog asks (mockup `.dlg .hint`).
    pub const HINT_TEXT: f32 = 11.5;
    /// The space around the button row: 20 at its ends, 16 above it and 20 below it.
    pub const FOOTER_MARGIN: Margin = Margin {
        left: 20,
        right: 20,
        top: 16,
        bottom: 20,
    };
    /// The gap between the button row's buttons.
    pub const FOOTER_BUTTON_GAP: f32 = 12.0;
    /// At the touch sizes the frame keeps its own spaces, its buttons the touch target high
    /// (mockup `.vk-win .dlg`): around the heading, the body and the button row, and between
    /// the row's buttons.
    pub const TOUCH_HEADING_MARGIN: Margin = Margin::symmetric(16, 14);
    pub const TOUCH_BODY_MARGIN: Margin = Margin::symmetric(16, 14);
    pub const TOUCH_FOOTER_MARGIN: Margin = Margin::symmetric(16, 10);
    pub const TOUCH_FOOTER_BUTTON_GAP: f32 = 8.0;
    /// The gap between the buttons of a row in the body, and between the body's items.
    pub const BUTTON_GAP: f32 = 8.0;
    pub const BODY_GAP: f32 = 10.0;
    /// An alert's message, bold, at the left: 22 in from the box's sides and 16 above the button
    /// row; its first line 100 below the box's top under the app's icon, where PowerPoint
    /// 16.114's alerts set it, or 24 below it when the app has no icon (viewer.md 「대화상자
    /// 치수」 알림, measured).
    pub const ALERT_MESSAGE_MARGIN: Margin = Margin {
        left: 22,
        right: 22,
        top: 100,
        bottom: 16,
    };
    pub const ALERT_MESSAGE_TOP_WITHOUT_ICON: i8 = 24;
    /// The app's icon in an alert: a square of this side, its top left this far from the box's
    /// top left (PowerPoint 16.114's alerts, measured: the icon's drawing 26 to 77.5 in both
    /// directions).
    pub const ALERT_ICON: f32 = 52.0;
    pub const ALERT_ICON_AT: f32 = 26.0;
    /// Its lines: [`text::DIALOG_TITLE`](super::text::DIALOG_TITLE) bold, 16 apart.
    pub const ALERT_LINE_HEIGHT: f32 = 16.0;
    /// An alert's button row: 16 from the box's sides and bottom, its buttons sharing the width
    /// 8 apart, one across all of it, two in halves.
    pub const ALERT_FOOTER_MARGIN: Margin = Margin {
        left: 16,
        right: 16,
        top: 0,
        bottom: 16,
    };
    pub const ALERT_BUTTON_GAP: f32 = 8.0;
    /// The rows of a dialog's body, as PowerPoint 16.114's dialogs step them (viewer.md
    /// 「대화상자 치수」 행 간격, measured): a radio row 18 high with no space between rows, its dot
    /// in the middle of its first line; a list's row 24 high. A check row is
    /// [`checkbox::HEIGHT`](super::checkbox::HEIGHT), 22.
    pub const RADIO_ROW: f32 = 18.0;
    pub const LIST_ROW: f32 = 24.0;
    /// The row of a dialog's table list, 19 high: 「재구성한 쇼」's shows and slides, 「하이퍼링크
    /// 삽입」's 「이 문서」 places and 「탭」's stops (PowerPoint 16.114, measured: rows 19 apart in
    /// each of the three).
    pub const TABLE_ROW: f32 = 19.0;
    /// A dialog's outline, as PowerPoint 16.114 draws 「하이퍼링크 삽입」's 「이 문서」 (measured):
    /// its rows are [`TABLE_ROW`] high; a group's disclosure, 13 by 17, stands 2 in from the
    /// row's start; a top row's name starts 17 in and each level below 16 further in.
    pub const OUTLINE_DISCLOSURE_AT: f32 = 2.0;
    pub const OUTLINE_DISCLOSURE_WIDTH: f32 = 13.0;
    pub const OUTLINE_DISCLOSURE_HEIGHT: f32 = 17.0;
    pub const OUTLINE_TEXT_AT: f32 = 17.0;
    pub const OUTLINE_INDENT: f32 = 16.0;
    /// A list row's text and the space kept at its ends; a name wider than the row ends in an
    /// ellipsis inside that space (PowerPoint 16.114's 「재구성한 쇼」, measured).
    pub const LIST_ROW_TEXT: f32 = 13.0;
    pub const LIST_ROW_INSET: f32 = 8.0;
}

/// The text field (viewer.md 「위젯」 글자 칸; mockup `.vtool .find`, `.vw-find .vw-fi`).
pub mod field {
    /// Its height on the ribbon, a pane and a toolbar, and in a dialog (viewer.md 「위젯」 글자 칸,
    /// 대화상자 글자 칸; PowerPoint 16.114's fields, measured).
    pub const HEIGHT: f32 = 24.0;
    pub const DIALOG_HEIGHT: f32 = 25.5;
    /// The toolbar's find field's width (viewer.md 「창 구성」 도구 막대: 찾기 칸 너비 240).
    pub const FIND_WIDTH: f32 = 240.0;
    /// The narrowest the find field is drawn in a narrow window before it becomes an icon
    /// button (viewer.md 「창 구성」 좁은 창: 너비 160).
    pub const FIND_NARROW: f32 = 160.0;
    /// Its corner radius, the space at its ends and between its icon and its text.
    pub const RADIUS: u8 = 6;
    pub const PADDING: f32 = 8.0;
    pub const GAP: f32 = 6.0;
    /// The focus ring's width (`box-shadow 0 0 0 2px`).
    pub const RING: f32 = 2.0;
    /// The button that empties a field while it holds words: a disc of this side with a cross
    /// whose arms reach `CLEAR_CROSS` from its centre, drawn `CLEAR_STROKE` thick (PowerPoint
    /// 16.114's title bar search, measured: a disc 12.5 across, 5.5 in from the field's edge).
    pub const CLEAR_SIZE: f32 = 12.0;
    pub const CLEAR_CROSS: f32 = 2.75;
    pub const CLEAR_STROKE: f32 = 1.5;
}

/// The checkbox (mockup `.check`, `.check i`, `.vw-sr small`).
pub mod checkbox {
    /// The box's side and corner radius, the gap before the label and the row's height.
    pub const BOX: f32 = 13.0;
    pub const RADIUS: u8 = 3;
    pub const GAP: f32 = 5.0;
    pub const HEIGHT: f32 = 22.0;
    /// The space between a label and its description.
    pub const DESCRIPTION_GAP: f32 = 2.0;
    /// The length of the bar a mixed box shows.
    pub const MIXED_BAR: f32 = 7.0;
}

/// An item of a radio list (viewer.md 「치수」 서식 창 · 라디오 행; mockup `.radio`, `.radio i`).
pub mod radio {
    /// The dot's side, the ring around its middle, and the gap before the name.
    pub const DOT: f32 = 14.0;
    pub const INNER_INSET: f32 = 4.0;
    pub const GAP: f32 = 8.0;
    /// A row's least height in a pane, the dot in the middle of it.
    pub const HEIGHT: f32 = 18.0;
    /// The name's size.
    pub const TEXT: f32 = 12.5;
}

/// The settings row (viewer.md 「위젯」 설정 행; mockup `.vw-sr`, `.vw-sr small`).
pub mod settings {
    /// The value column's width (viewer.md).
    pub const SETTING_VALUE_WIDTH: f32 = 280.0;
    /// The space above and below a row, between its columns, and between its name and its
    /// description.
    pub const PADDING: f32 = 11.0;
    pub const COLUMN_GAP: f32 = 24.0;
    pub const DESCRIPTION_GAP: f32 = 2.0;
    /// The space between a setting's words and the value under them in the narrow layout
    /// (mockup `.vw-sr`, its row gap).
    pub const STACKED_GAP: f32 = 6.0;
    /// A group's title size and the space below it, and the space below a group (mockup
    /// `.vw-sg h4`, `.vw-sg`).
    pub const GROUP_TITLE: f32 = 14.0;
    pub const GROUP_TITLE_GAP: f32 = 4.0;
    pub const GROUP_GAP: f32 = 24.0;
    /// The width of the small number dropdown beside 「목록 지우기」 (mockup `.vw-num`).
    pub const NUMBER_DROPDOWN_WIDTH: f32 = 64.0;
}

/// The backstage menu on the left of the settings page and of the editor's 파일 tab (viewer.md
/// 「치수」 설정 쪽 왼쪽 메뉴; mockup `.bs-menu`, `.bs-menu span`, `.bs-menu span.on`,
/// `.bs-menu hr`).
pub mod backstage {

    /// The menu's width and fill (`#F0F0F0`).
    pub const MENU_WIDTH: f32 = 200.0;
    /// The space above the first row and below the last one.
    pub const MENU_PADDING: f32 = 10.0;
    /// The space between two rows.
    pub const ROW_GAP: f32 = 2.0;
    /// A row's space at its ends and above and below its name, and the gap between its icon
    /// and its name.
    pub const ROW_PADDING: (f32, f32) = (18.0, 9.0);
    pub const ICON_GAP: f32 = 10.0;
    /// A row's text size.
    pub const TEXT: f32 = 13.5;
    /// The chosen row's border at its left edge; its left space shrinks by as much.
    pub const CHOSEN_BORDER: f32 = 3.0;
    /// The space above and below a separator and at its ends; its colour is the palette's
    /// `menu_separator`.
    pub const SEPARATOR_MARGIN: (f32, f32) = (14.0, 8.0);
}

/// The dropdown that shows a chosen value in a box (mockup `.inp.dd`, `.vw-sr .vw-sc .inp`).
pub mod dropdown {
    /// The box's height and corner radius, the space at its ends and between its value and its
    /// arrow.
    pub const HEIGHT: f32 = 26.0;
    pub const RADIUS: u8 = 4;
    pub const PADDING: f32 = 6.0;
    pub const GAP: f32 = 6.0;
    /// The space between the box and its list below it, which is as wide as the box (mockup
    /// 「뷰어 · 설정 · 표시 언어 목록」 `.vw-ddm`; viewer.md 「위젯」 드롭다운).
    pub const LIST_GAP: f32 = 16.0;
}

/// The document variant bar under the toolbar (viewer.md 「창 구성」 변형 막대, 「문서 변형」; mockup
/// `.vw-vbar`).
pub mod variants {
    /// The bar's height, the space at its ends and between its parts.
    pub const HEIGHT: f32 = 36.0;
    pub const MARGIN_X: f32 = 12.0;
    pub const GAP: f32 = 10.0;
    /// A dropdown's height on the bar (mockup `.vw-vbar .vw-dd`) and its corner radius.
    pub const DROPDOWN_HEIGHT: f32 = 24.0;
    pub const DROPDOWN_RADIUS: u8 = 5;
    /// The least width of a dropdown: as wide as its value needs, and never narrower.
    pub const DROPDOWN_WIDTH: f32 = 0.0;
}

/// The about page (mockup `.vw-about`).
pub mod about {
    /// The logo's side, the gap between it and the text, and the app name's size.
    pub const LOGO: f32 = 112.0;
    pub const GAP: f32 = 28.0;
    /// The gap on a phone, where the text stands under the logo (mockup `.vk-win.vp-win
    /// .vw-about`).
    pub const PHONE_GAP: f32 = 12.0;
    pub const NAME: f32 = 26.0;
    /// The space above and below the app's name (mockup `.vw-about h2`: margin 6 0 4).
    pub const NAME_ABOVE: f32 = 6.0;
    pub const NAME_BELOW: f32 = 4.0;
    /// The width of the label column of the fact list (`dl`) and its gaps.
    pub const FACT_LABEL: f32 = 72.0;
    pub const FACT_GAP: (f32, f32) = (12.0, 6.0);
    /// The space above the facts and above the buttons.
    pub const FACTS_TOP: f32 = 18.0;
    pub const ACTIONS_TOP: f32 = 20.0;
    /// The breadcrumb above the license list: the space either side of its arrow and below it
    /// (mockup `.vw-crumb`).
    pub const CRUMB_GAP: f32 = 6.0;
    pub const CRUMB_BELOW: f32 = 10.0;
    /// The space a touch screen adds after the parent's name, before the arrow (mockup
    /// `.vk-win .vw-crumb .lnk`).
    pub const CRUMB_TOUCH_GAP: f32 = 8.0;
}

/// The table of names, licenses and uses (mockup `.vw-lic`).
pub mod table {
    /// A header cell's height and a row's height: the cell text with its space above and below
    /// (`padding 6px 8px` and `8px`), and the space at a cell's ends.
    pub const HEADER_PADDING: f32 = 6.0;
    pub const ROW_PADDING: f32 = 8.0;
    pub const CELL_PADDING: f32 = 8.0;
    /// The text size.
    pub const TEXT: f32 = 12.5;
    /// The width of the second and third columns as shares of the table's width.
    pub const LICENSE_SHARE: f32 = 0.25;
    pub const USED_BY_SHARE: f32 = 0.3;
    /// The font group table of 설정 › 글꼴: the name, size and state columns as shares of
    /// the table's width (the button takes the rest), the progress bar of a group being
    /// fetched, and the space after a state's mark (mockup `.vw-fonts`, `.vw-ok`).
    pub const FONT_SHARES: [f32; 3] = [0.45, 0.25, 0.2];
    pub const FONT_PROGRESS_WIDTH: f32 = 90.0;
    pub const FONT_MARK_GAP: f32 = 6.0;
}

/// The information page and the start page (mockup `.bs-page`, `.bs-page h3`,
/// `.vw-openrow`, `.bs-list`).
pub mod page {
    use egui::Margin;

    use super::touch;

    /// The space between the window body's edge and the page's content.
    pub const PAGE_MARGIN: Margin = Margin::symmetric(40, 30);
    /// The same in the narrow layout: a narrow window's margin at the sides (viewer.md
    /// 「터치 치수」 가장자리 여백; mockup `.vk-c .bs-page`).
    pub const NARROW_PAGE_MARGIN: Margin = Margin {
        left: touch::MARGIN as i8,
        right: touch::MARGIN as i8,
        top: 12,
        bottom: 24,
    };
    /// The space under the title, between the open button and its hint, and above the
    /// recent list.
    pub const TITLE_GAP: f32 = 18.0;
    pub const OPEN_GAP: f32 = 14.0;
    pub const LIST_GAP: f32 = 28.0;
}

/// The list of errors under the notice of a document that did not build (viewer.md 「치수」
/// 창 · 오류 목록; mockup `.vw-diag`): its widest, a row's padding (across, down), the space
/// between a row's icon and its sentence, the corner radius, the sentence's and the place's sizes
/// and the space above the list.
pub mod errors {
    pub const WIDTH: f32 = 760.0;
    pub const ROW_PADDING: (f32, f32) = (14.0, 8.0);
    pub const ICON_GAP: f32 = 8.0;
    pub const RADIUS: u8 = 8;
    pub const TEXT: f32 = 12.5;
    pub const PLACE: f32 = 11.0;
    pub const GAP: f32 = 12.0;
}

/// An empty area's notice (mockup `.vw-empty`): the space between its title and its hint.
pub const NOTICE_GAP: f32 = 12.0;

/// What stands on the chrome of a window behind another (PowerPoint 16.114, measured; mockup
/// `.win.behind`).
pub mod behind {
    /// The share the tab names, the ribbon's and the toolbar's names and icons and the title
    /// bar's buttons are drawn at.
    pub const OPACITY: f32 = 0.6;
    /// The share the document's name and state in the title bar are drawn at.
    pub const TITLE_OPACITY: f32 = 0.83;
}

/// A notice's progress bar under its hint (viewer.md 「치수」 창 진행 막대; mockup `.vw-prog`):
/// its size, its corner radius, the space above it, its track and its fill.
pub mod progress {
    use std::time::Duration;

    pub const WIDTH: f32 = 320.0;
    pub const HEIGHT: f32 = 6.0;
    pub const RADIUS: u8 = 3;
    pub const GAP: f32 = 12.0;
    /// A busy bar: its segment's share of the track, the time it takes to cross, and the
    /// interval between its frames.
    pub const BUSY_SEGMENT: f32 = 0.3;
    pub const BUSY_PERIOD: Duration = Duration::from_millis(1500);
    pub const BUSY_FRAME: Duration = Duration::from_millis(33);
}

/// The recent list (viewer.md 「상태의 소유와 한도」 최근 목록; mockup `.bs-list .r`).
pub mod recent {
    /// The most rows the list shows: the largest number the settings offer (viewer.md).
    pub const RECENT_LIMIT: usize = 20;
    /// The icon, location and date columns' widths, the gap between columns and a row's
    /// padding at its ends and above and below.
    pub const ICON_COLUMN: f32 = 26.0;
    pub const LOCATION_COLUMN: f32 = 220.0;
    pub const MODIFIED_COLUMN: f32 = 140.0;
    pub const COLUMN_GAP: f32 = 10.0;
    pub const ROW_PADDING: (f32, f32) = (6.0, 8.0);
    /// The empty list's sentence: its space at its ends and above and below (mockup
    /// 「뷰어 · 최근 목록 없음」 `.vo-none`: padding 18px 6px).
    pub const EMPTY_PADDING: (f32, f32) = (6.0, 18.0);
}

/// A colour swatch (viewer.md 「치수」 색 칸, mockup `.vw-sw`): 20 across, 8 apart, a border of
/// black at 18 % (premultiplied); chosen, a white ring of 2 and a ring of the selection colour of
/// 2 outside it.
pub mod swatch {
    use egui::Color32;

    pub const SIDE: f32 = 20.0;
    pub const GAP: f32 = 8.0;
    /// The space between two rows of swatches in a grid (a colour menu's theme colours): the
    /// space between two swatches of a row.
    pub const ROW_GAP: f32 = GAP;
    pub const BORDER: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 46);
    pub const BORDER_WIDTH: f32 = 1.0;
    pub const RING_GAP: f32 = 2.0;
    /// The check over a marked swatch: how wide its corners stand and how thick its line is.
    pub const MARK: f32 = 7.0;
    pub const MARK_WIDTH: f32 = 1.5;
    /// Its ink on a light colour, and on a dark one.
    pub const MARK_ON_LIGHT: Color32 = Color32::BLACK;
    pub const MARK_ON_DARK: Color32 = Color32::WHITE;
    pub const RING_WIDTH: f32 = 2.0;
    /// The white ring between a chosen swatch and its selection ring.
    pub const RING: Color32 = Color32::WHITE;
}

/// The width classes and the phone class (viewer.md 「너비 등급과 터치 배치」): a window this
/// wide or wider is of the wide or the regular class, and one whose short side is under
/// [`PHONE`] is a phone.
pub mod form {
    pub const WIDE: f32 = 1024.0;
    pub const REGULAR: f32 = 600.0;
    pub const PHONE: f32 = 500.0;
}

/// Touch input (viewer.md 「터치 치수」): what a widget is given in place of 「치수」 when the main
/// input is touch, and the distances that tell a swipe from a press.
pub mod touch {
    use egui::Vec2;

    /// One finger held 0.5 s within 10 points is a long press (viewer.md 「터치 제스처」).
    pub const LONG_PRESS: f64 = 0.5;
    pub const LONG_PRESS_REACH: f32 = 10.0;
    /// The least width and height of anything pressed, and the space between two of them.
    pub const TARGET: f32 = 44.0;
    pub const GAP: f32 = 8.0;
    /// The toolbar's and the page bar's height, and a message bar's least height (the target
    /// and 4 above and below it).
    pub const BAR: f32 = 52.0;
    /// The status bar's height: the 「상태 표시줄 높이」 setting's 「보통」, the target and 4 above
    /// and below it as the toolbar has.
    pub const STATUS: f32 = 52.0;
    /// The status bar's heights the 「상태 표시줄 높이」 setting chooses: 「작게」, no lower than
    /// the target, 「보통」 and 「크게」 (viewer.md 「터치 치수」 터치 상태 표시줄).
    pub const STATUS_HEIGHTS: [f32; 3] = [TARGET, STATUS, 60.0];
    /// The status bar's ends: 14 at the left, the gap at the right, and 4 above and below the
    /// targets at its standard height (mockup `.vk-win .status`).
    pub const STATUS_MARGIN: egui::Margin = egui::Margin {
        left: 14,
        right: 8,
        top: 4,
        bottom: 4,
    };
    /// Space left and right of a toolbar button's content at the touch sizes (mockup
    /// `.vk-win .vtool .sm`).
    pub const BUTTON_PADDING: f32 = 10.0;
    /// The text of toolbar buttons, menu rows, message bars and dialogs at the touch sizes
    /// (mockup `.vk-win .vtool .sm`, `.vk-win .msgbar`: 13px).
    pub const TEXT: f32 = 13.0;
    /// A section's header in a strip of previews: a box 8 round (mockup `.vk-strip .sect`).
    pub const SECTION_RADIUS: u8 = 8;
    /// The space a narrow window keeps at the information pages' sides and around a dialog.
    pub const MARGIN: f32 = 16.0;
    /// A check box: its side and corners, and the space before its words (viewer.md 「터치
    /// 치수」 터치 확인란; mockup `.vk-win .dlg .check`). In a setting's row it stands in the middle
    /// of a column as wide as a target, and the words begin the row's column gap after that
    /// column (mockup `.vk-win .vw-sr.vw-chk`).
    pub const CHECK: f32 = 20.0;
    pub const CHECK_RADIUS: u8 = 4;
    pub const CHECK_GAP: f32 = 10.0;
    /// The space 「창에 맞춤」 keeps on every side of the page in the phone class.
    pub const PHONE_PAGE_MARGIN: f32 = 12.0;
    /// The notes pane's handle: its bar and the target around it (mockup `.vk-win .notes::before`).
    pub const HANDLE: Vec2 = Vec2::new(36.0, 4.0);
    /// The handle bar's middle stands this far inside the pane's edge (mockup: top 6, 4 high).
    pub const HANDLE_TOP: f32 = 8.0;
    /// The phone's page list drawer: its width.
    pub const DRAWER: f32 = 252.0;
    /// A bottom sheet: its top corners and its handle (viewer.md 「휴대폰 등급」 대화상자).
    pub const SHEET_RADIUS: u8 = 14;
    pub const SHEET_HANDLE: Vec2 = Vec2::new(36.0, 5.0);
    /// Two presses 0.3 s and 22 points apart at most are a double press.
    pub const DOUBLE_PRESS: f64 = 0.3;
    pub const DOUBLE_PRESS_REACH: f32 = 22.0;
    /// A swipe moves at least 32 points, at least twice as far along its direction as across
    /// it, and starts more than 16 points inside the screen's edge.
    pub const SWIPE: f32 = 32.0;
    pub const SWIPE_RATIO: f32 = 2.0;
    pub const EDGE: f32 = 16.0;
}

/// A list whose rows fall into named groups (viewer.md 「치수」 여러 슬라이드 · 섹션 머리글,
/// 끌어 놓을 자리).
pub mod list {
    /// A section header's text size.
    pub const SECTION_TEXT: f32 = 12.0;
    /// A section header's height and the space before its text (왼쪽 6, 위 6).
    pub const SECTION_HEIGHT: f32 = 24.0;
    pub const SECTION_INSET: f32 = 6.0;
    /// The line a list draws where dragged rows or a dragged section would drop, in the accent
    /// colour.
    pub const DROP_LINE: f32 = 2.0;
    /// How near a list's top or bottom edge a drag scrolls the list toward it, and how far it
    /// scrolls in one frame there.
    pub const DRAG_SCROLL_EDGE: f32 = 32.0;
    pub const DRAG_SCROLL_STEP: f32 = 12.0;
}

/// A page's preview and its card (viewer.md 「상태와 문구」 빌드하는 중, 「치수」 창 · 그리지 못한
/// 슬라이드).
pub mod preview {
    use egui::{Color32, Shadow};

    /// A preview whose picture is still being drawn: stripes of the palette's `page_pending`
    /// and `page_pending_stripe`, each 8 points across, at 135 degrees.
    pub const PENDING_WIDTH: f32 = 8.0;
    /// The card in the place of a page that could not be drawn (mockup `.vw-fail`): the space
    /// between its icon, title and reason, the title's and the reason's sizes, and its shadow.
    pub const FAILED_GAP: f32 = 10.0;
    pub const FAILED_TITLE: f32 = 16.0;
    pub const FAILED_REASON: f32 = 13.0;
    pub const FAILED_SHADOW: Shadow = Shadow {
        offset: [0, 1],
        blur: 4,
        spread: 0,
        color: Color32::from_black_alpha(64),
    };
}

/// A folding section of a pane (the animation pane's 「효과 옵션」, 「타이밍」, 「트리거」).
pub mod fold {
    /// The header row's height, its left padding, the space between the chevron and the title
    /// and the title's size.
    pub const HEADER_HEIGHT: f32 = 26.0;
    pub const PAD: f32 = 8.0;
    pub const GAP: f32 = 6.0;
    pub const TITLE_TEXT: f32 = 12.5;
    /// The space above and below a body that has no padding of its own (the animation pane's
    /// `.vae-body`: 4 above, 6 below).
    pub const BODY_TOP: f32 = 4.0;
    pub const BODY_BOTTOM: f32 = 6.0;
    /// A format pane's section (PowerPoint 16.114's, measured): a header 24 high and a line of
    /// 1 under it and under the open body, so closed sections stand 25 apart.
    pub const PANE_HEADER_HEIGHT: f32 = 24.0;
    pub const PANE_LINE: f32 = 1.0;
    /// A format pane's header: the space left of its chevron and between the chevron and the
    /// title, so the chevron's mark starts 11.5 and the title 22.5 from the pane's edge
    /// (PowerPoint 16.114, measured on 30-pane-02).
    pub const PANE_PAD: f32 = 7.0;
    pub const PANE_GAP: f32 = 3.5;
}

/// The colour picker a colour menu's 「다른 색...」 opens (viewer.md 「치수」 색 선택, editor
/// mockup `colorPicker`, `.cp`): a saturation and brightness square beside a hue strip, the new
/// and the current colour, the hexadecimal and channel fields, the recent colours and the
/// buttons, in a popover's frame.
pub mod picker {
    use egui::{Color32, Margin, Vec2};

    /// The width inside the frame: the recent row of ten swatches
    /// ([`super::swatch::SIDE`] apart by [`super::swatch::GAP`]).
    pub const WIDTH: f32 = 272.0;
    /// The space between the frame and what it holds.
    pub const MARGIN: Margin = Margin::same(12);
    /// The square, the strip beside it and the gap between them.
    pub const SQUARE: Vec2 = Vec2::new(248.0, 160.0);
    pub const STRIP_WIDTH: f32 = 16.0;
    pub const GAP: f32 = 8.0;
    /// The space between the rows.
    pub const ROW_GAP: f32 = 10.0;
    /// The new and the current colour, side by side, each over its name by the gap.
    pub const SAMPLE: Vec2 = Vec2::new(56.0, 28.0);
    pub const LABEL_GAP: f32 = 2.0;
    /// The size of the samples' names.
    pub const LABEL_TEXT: f32 = 11.0;
    /// The hexadecimal field and each channel's.
    pub const HEX_WIDTH: f32 = 84.0;
    pub const CHANNEL_WIDTH: f32 = 44.0;
    /// The ring marking the colour on the square, and the bar marking the hue on the strip.
    pub const MARKER: f32 = 6.0;
    pub const BAR: f32 = 3.0;
    /// How much wider than the strip the bar is.
    pub const BAR_REACH: f32 = 4.0;
    /// The inside of the ring and the bar, white in both themes inside a dark border.
    pub const MARKER_FILL: Color32 = Color32::WHITE;
    /// The corners of the square, the strip and the samples.
    pub const RADIUS: u8 = 3;
    /// The pixels across the square's texture and down the strip's; the square's is made
    /// again only when the hue changes.
    pub const SQUARE_PIXELS: usize = 64;
    pub const STRIP_PIXELS: usize = 256;
    /// What an arrow key moves on the square (a share of saturation or brightness) and on the
    /// strip (degrees of hue).
    pub const KEY_STEP: f32 = 0.01;
    pub const HUE_STEP: f32 = 1.0;
}
