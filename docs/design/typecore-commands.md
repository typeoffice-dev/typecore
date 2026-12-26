# 공유 계약 6: 명령과 도구

명령과 도구 계약은 제품이 명령 표와 메뉴 막대에 무엇을 더하는지와 공유 라이브러리가 모든 앱에 무엇을 제공하는지 정한다. 명령 하나는
표의 행 하나이고, 메뉴 막대, 바로 가기 키, 명령 검색, 웹에 넣은 화면의 프로토콜이 같은 행을 읽는다. 앱의 이름과 위치(앱 자료 폴더, 번들 식별자,
파일 이름)도 제품이 이 공유 계약으로 준다. 편집기에만 있는 틀과 그 계약은 편집기 저장소의 설계 문서가 정한다. 공유 범위는
[typecore.md](typecore.md), 뷰어의 명령과 화면은 [viewer.md](https://github.com/typeoffice-dev/typeslides-builder/blob/main/docs/design/viewer.md), 에이전트 연결은 [agent-authoring.md](https://github.com/typeoffice-dev/typeslides-builder/blob/main/docs/design/agent-authoring.md)가
정한다.

## TypeSlides와 TypePages의 요구

**TypeSlides.**

- 뷰어: `typeslides_viewer::commands::CommandSpec{command, id, group, label, icon, inputs: &[Input], when: When, desktop_only}`.
  `Input::{Chord(Chord), Click, ShapeClick, …}`, `Chord{key, command, alt, shift}`, `When{views, over_pages, needs: Need}`,
  `Group::{Presentation, View, Show}`, `MenuSpec`, `MenuRole::Help`, `ELEMENT_MENU`, `SLIDE_MENU`. 사용 가능 여부는 선언(`When`)으로 정한다.
- 메뉴 막대: 뷰어는 자기 `MENU_BAR`를 데스크톱 앱에서 `muda`로 만든다.
- MCP 도구의 이름은 [agent-authoring.md](https://github.com/typeoffice-dev/typeslides-builder/blob/main/docs/design/agent-authoring.md)의 표를 따른다.
- 앱의 이름과 위치: 앱 자료 폴더 이름, 내보낸 파일의 기본 이름, 최근 목록의 종류(모두 `typeslides_session::TYPESLIDES`),
  쓰기 잠금 `.typeslides/lock`, 빌드 스크립트가 `typecore-about-build`에 넘기는 정보 모듈 경로, 뷰어가 편집기 앱을 부르는 이름, 열 수 있는 확장자, 번들의
  문서 형식.

**TypePages.** 같은 틀에 문서의 명령을 더한다: 문단 스타일, 쪽 나누기, 문서 섹션 나누기, 머리글과 바닥글 편집, 각주 넣기, 목차 갱신, 쪽
설정, 보기 전환(인쇄 모양, 웹 모양, 개요). 사용 가능 여부는 문서의 상태(선택이 표 안인가, 머리글 편집 중인가)로 정한다. 앱의 이름과
위치는 TypePages의 것이다.

## 공유 라이브러리가 모든 앱에 제공하는 항목

| 범위 | 항목 |
| --- | --- |
| 명령 | 실행 취소와 다시 실행, 잘라내기 · 복사 · 붙여넣기, 모두 선택, 찾기와 바꾸기, 확대와 축소, 창에 맞춤, 명령 검색, 옵션, 정보, 새로 만들기, 열기, 최근 문서, 다른 이름으로 저장, 내보내기, 인쇄, 닫기, 창 명령, 표시 언어, 단위 |
| 틀 | 명령 표와 바로 가기 키, 메뉴 막대, 바로 가기 메뉴, 명령 검색, 대화 상자, 옵션 페이지, 색 선택과 최근 색 |
| 호스트 | 메시지 막대, 대화 상자, 팝오버, 긴 작업, 앱 자료, 최근 목록, 암호와 무결성과 복구 질문, 글꼴 받기와 대체 보고, 내보내기, 인쇄 창 |

## 인쇄

제품은 인쇄할 쪽을 정하고 쪽마다 용지 크기에 맞춘 PDF 하나를 만든다. 앱은 이 PDF를 운영 체제의 인쇄 창으로 인쇄한다. 인쇄 대상, 색,
용지를 고르는 대화 상자는 제품이 만들고, 프린터, 매수, 쪽 범위, 미리 보기는 인쇄 창의 기능을 쓴다.

| 단계 | 처리 |
| --- | --- |
| 준비 | `App::start_print`가 별도 스레드에서 PDF를 만들고, 상태 표시줄에 만든 쪽과 전체 쪽을 표시한다. 웹에는 스레드가 없으므로 PDF를 한 번에 만들어 `App::print`를 호출한다 |
| 인쇄 창 | 셸이 `App::take_print_request`로 `PrintDocument`(제목, 파일 이름, PDF)를 받아 인쇄 창을 연다 |
| 결과 | 셸이 결과(`Printed`)를 `App::answer_print`로 알리고, 앱은 인쇄 창 대신 다른 방법을 쓴 경우와 실패한 경우에 메시지 막대를 표시한다 |

| 환경 | 인쇄 창 |
| --- | --- |
| macOS | 운영 체제의 인쇄 창을 연다. 창이 열려 있는 동안 앱의 다른 창은 입력을 받지 않는다. PDF의 쪽마다 용지 한 장을 쓰고, 쪽을 용지의 모서리에 맞춰 원래 크기로 그린다. 용지 가장자리에서 프린터가 인쇄하지 못하는 부분은 비운다 |
| Windows, Linux | PDF를 임시 폴더에 저장하고 PDF 앱에서 연다. 사용자는 PDF 앱의 인쇄 명령을 쓴다. 저장한 폴더와 파일은 다른 사용자가 읽을 수 없으며(Linux에서 0700, 0600), 다음 인쇄를 할 때나 앱을 끝낼 때(`print::forget`) 지운다 |
| 웹 | 화면에 보이지 않는 프레임에서 PDF를 열고 그 프레임을 인쇄한다. 브라우저가 웹 페이지 안에서 PDF를 표시하지 않거나 인쇄를 거부하면 파일로 내려받는다 |

인쇄하는 내용은 인쇄를 시작할 때의 문서다. 그 뒤의 편집은 인쇄를 기다리지 않고 반영되며, 인쇄 때문에 하는 일이 없다. 창 하나에서는 한 번에 문서
하나만 인쇄하고, 다른 문서를 열면 만들던 PDF를 버린다. 내려받지 않은 글꼴이 있으면 PDF 내보내기와 같이 먼저 묻는다.

## 공유 계약

```rust
// typecore-commands

/// One row of a command table, with what the product adds to a row (`X`).
pub struct CommandSpec<C: 'static, X: 'static> {
    pub command: C,
    /// The identifier a menu row, a setting, a log and the embed protocol carry.
    pub id: &'static str,
    pub label: TextKey,
    pub icon: Option<IconName>,
    /// The inputs that give it, the first the one a menu shows.
    pub inputs: &'static [Input],
    pub platforms: Platforms,
    pub product: X,
}

/// A command of the shared library or of the product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command<P> {
    Core(CoreCommand),
    Product(P),
}

/// The table a window reads: every row of the app over `Command<P>`, its rows for the shared
/// commands among its own in the order the app lists them.
pub struct CommandTable<P: 'static, X: 'static> {
    pub rows: &'static [CommandSpec<Command<P>, X>],
}

impl<P: Copy + Eq + 'static, X> CommandTable<P, X> {
    /// `None` for a shared command the app gives no row.
    pub fn spec(&self, command: Command<P>) -> Option<&CommandSpec<Command<P>, X>>;
    pub fn from_id(&self, id: &str) -> Option<Command<P>>;
    pub fn for_input(&self, input: Input) -> Option<Command<P>>;
}

pub struct MenuSpec<P: 'static> {
    pub role: MenuRole,
    pub label: TextKey,
    pub rows: &'static [MenuRow<P>],
}

// typecore-apphost

/// What an app is called and where it keeps its data.
pub struct AppIdentity {
    pub name: &'static str,
    pub bundle_id: &'static str,
    /// The app data folder's name (desktop) and the storage prefix (web).
    pub data_folder: &'static str,
    /// The folder inside a document folder that holds the lock, the socket and the history.
    pub document_dir: &'static str,
    /// The stem of an exported file when the document has no name.
    pub default_stem: &'static str,
    pub open_extensions: &'static [&'static str],
    pub recent_kinds: &'static [RecentKind],
    /// Earlier identities, newest first, whose app data is read while this identity holds none.
    pub earlier: &'static [EarlierIdentity],
    /// The stem of the app's log files in its app data folder.
    pub log_stem: &'static str,
    /// The document the app keeps its windows' places in, in the app data folder the apps of
    /// one product share.
    pub window_document: &'static str,
}

/// What a recent entry opens: a kind the app's identity lists.
pub struct RecentKind {
    /// The name the recent list's file records the kind by.
    pub name: &'static str,
    /// Whether the entry is a document folder; otherwise it is a file.
    pub folder: bool,
}

/// An identity an app had before, read under the new identity until it keeps its own.
pub struct EarlierIdentity {
    pub data_folder: &'static str,
    pub document_dir: &'static str,
}
```

제품의 값은 `typeslides_session::TYPESLIDES`에 있다. 앱 자료 폴더(`data_folder`), 문서 폴더 안의 폴더(`document_dir`,
`document_dir!`), 내보낸 파일의 기본 이름(`default_stem`), 열 수 있는 확장자(`PPTX_EXTENSIONS`), 최근 목록의 종류(`FOLDER`, `PPTX`)이고,
이전 정체(`earlier`)는 이름을 바꿀 때 첫 행과 함께 만든다. 로그 파일의 이름(`log_stem`)과 창 위치 문서(`window_document`)는 앱마다 다르므로 각 앱이 자기 정체에 적는다(뷰어는 `viewer`, `viewer-window.json`). 뷰어와 편집기는 이 값에 자기 이름과 번들 식별자를 더해 정체를
만들고(`VIEWER`, `EDITOR`), 그 값이 번들의 `Info.plist.in`과 같은지 시험으로 확인한다. 앱 자료는 앱의 정체로 만들고
(`AppData::new(identity, dir)`, `AppData::system(identity)`), 데스크톱에서는 시스템 자료 폴더 안의 `data_folder`에, 브라우저에서는
`<data_folder>/<이름>` 키에 문서를 둔다. 최근 목록 파일은 종류를 이름으로 적고, 정체에 없는 이름이 하나라도 있으면 목록 전체를 읽지 못한
것으로 처리한다. 브라우저가 문서 폴더를 두는 이름(개인 폴더, 잠금 이름, 잠금 보유자 키)은 `data_folder`를 ASCII 소문자로 바꾼
접두사로 시작한다(`DocumentFolder::storage_prefix`).

이전 정체가 있으면 앱 자료 문서는 새 정체의 사본이 없는 동안 이전 정체의 폴더(브라우저에서는 이전 키)에서 읽고, 저장은 새 정체에만
한다. 받은 글꼴처럼 앱 자료 폴더 안의 폴더는 처음 쓸 때 이전 정체의 폴더에서 옮겨 온다(`AppData::carried`). 옮기지 못하면 그
자리에서 읽는다. 브라우저의 문서 폴더는 새 접두사의 개인 폴더가 없는 동안 이전 접두사의 개인 폴더를 그 자리에서 읽고 쓴다(브라우저는
폴더를 옮기지 않는다). 쓰기 잠금은 새 이름과 이전 이름을 모두 잡아, 이전 버전의 탭이 같은 폴더를 함께 쓰지 못하게 한다
(`DocumentFolder::earlier_data_folders`).

`CoreCommand`는 「공유 라이브러리가 모든 앱에 제공하는 항목」의 명령을 담는다. 명령을 지금 쓸 수 있는지는 앱이 정한다. 뷰어는 보기와 필요
조건을 적은 선언(`When`)으로 정하고, 그 선언과 단축키 표의 묶음을 행에 더한다(`X`가 `ViewerRow{group, when}`). 행의 모양(`CommandSpec`,
`IconName`, `Input`, `Chord`, `Platforms`, `MenuSpec`, `MenuRow`, `MenuRole`, `SystemRow`)은 `typecore-commands`에 있고, 뷰어의
표(`CommandSpec<Command, ViewerRow>`)와 메뉴 막대(`MenuSpec<Command>`)가 그 위에 있다. 행은 아이콘을 아이콘 묶음 안의 이름(`IconName`)으로
적고, 공용 위젯 크레이트가 그 이름으로 그릴 아이콘을 찾는다(`Icon::named`). 운영 체제가 메뉴 막대에 넣는 행(`SystemRow`)의 이름은 앱이
자기 화면 문구로 정한다.

이 공유 계약은 행의 모양에 다음을 더한다.

- **단축키의 수정 키(`Chord`).** 단축키는 egui의 다섯 수정 키를 그대로 담는다. `command`(macOS의 ⌘, 다른 운영 체제의 Ctrl), `alt`,
  `shift`에 더해 `ctrl`(Control 키가 따로 있는 macOS의 ⌃)과 `mac_cmd`(macOS에만 있는 단축키의 ⌘)가 있어, ⌃⌥와 ⌃⌘로 쓰는 단축키도 표의
  행에 적는다. `Chord::of`는 egui의 수정 키에서 단축키를 만들고 `Chord::shortcut`은 같은 수정 키의 egui 단축키를 돌려주므로, egui로
  단축키를 받는 화면은 표의 행을 그대로 읽는다. `ctrl`도 `mac_cmd`도 없는 단축키는 그 전과 같은 키 입력에만 맞는다.
- **입력의 단축키(`Input::chord`).** 입력이 단축키이면 그 단축키를 돌려준다.
- **하위 메뉴(`MenuRow::Sub`).** 메뉴의 행 하나가 제목과 자기 행을 가진 하위 메뉴가 된다. 데스크톱 앱은 하위 메뉴의 행을 하위 메뉴 안에
  만든다. `CoreCommand`는 공유 명령의 정체만 정한다. 두 앱은 같은 공유 명령에도 서로 다른 문구, 아이콘, 입력을 쓰므로(뷰어의 확대는 아이콘 없이 ⌘+, 편집기의 확대는 아이콘과 ⌘+, ⌘=), 각 앱이 자기 화면 문구로 공유 명령의 행을 쓰고 자기 행 사이에 자기 순서로 둔다. 바로 가기 목록과 메뉴를 표의 순서대로 만들므로, 표는 공유 행을 앞에 모으지 않고 앱이 쓴 순서를 그대로 지킨다. 앱이 행을 두지 않는 공유 명령은 그 앱의 입력과 메뉴에 나오지 않는다. `typecore-about-build`은 생성할 모듈 경로를 호출하는 쪽에서 받는다.

## 크레이트 위치

| 항목 | 크레이트 | 이유 |
| --- | --- | --- |
| `CommandSpec`, `Command`, `CoreCommand`, `CommandTable`, `Input`, `Chord`, `Platforms`, `IconName`, `MenuSpec`, `MenuRow`, `MenuRole`, `SystemRow` | `typecore-commands`(`typecore-l10n`과 egui에만 의존) | 뷰어 앱과 데스크톱 셸이 함께 쓰므로 둘보다 아래에 둔다 |
| `AppIdentity`, `EarlierIdentity`, `RecentKind` | `typecore-apphost` | |
| TypeSlides의 표(뷰어의 슬라이드 명령, `MENU_BAR`) | `typeslides-viewer` | |

## 택하지 않은 설계

명령을 문자열 식별자로만 다루고 제품이 시작할 때 행을 등록하는 설계는 공유 크레이트에 타입 매개변수가 없지만, 빠진 행과 식별자 오자를
시험으로만 찾는다. 이 공유 계약은 열거형과 정적 표를 쓴다. 제품의 명령은 제품의 열거형이라 컴파일러가 표의 빠진 행을 확인하고(표가
열거형의 순서를 따르는 검사), 공유 명령은 공유 표에 한 번 있다.

## 편집 하나의 비용

명령의 사용 가능 여부는 프레임마다 묻고, 이때 원문을 해석하지 않는다. 공유 표와 제품 표를 이어 읽는 일은 표 두 개를 차례로 읽는 일이다.
편집 하나에 더하는 일은 없다.

## 차분 시험

- 공유 계약의 구현은 출력을 바꾸지 않는다: 명령 목록(식별자, 라벨 키, 입력, 플랫폼)과 메뉴 막대의 항목이 같다.
- 사용할 수 없는 명령은 어느 입구(메뉴 막대, 바로 가기 키, 명령 검색, 웹 프로토콜)에서도 아무것도 하지 않는다.

## 범위 밖

- 슬라이드, 섹션, 배경, 애니메이션, 쇼 명령과 슬라이드 MCP 도구: TypeSlides의 것이다.
- 메뉴의 구성과 명령의 배치: 제품이 측정한 대상 앱(PowerPoint, Word, 한글)을 따르므로 제품이 정한다.
