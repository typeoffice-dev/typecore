# 공유 계약 4: 화면

화면 계약은 캔버스가 무엇을 그리고 무엇을 클릭 판정하는지 정한다. TypeSlides의 화면은 슬라이드 한 장이고, TypePages의 화면은 크기가 서로
다를 수 있는 쪽의 연속이다. 확대, 스크롤, 캐럿, 선택은 두 화면에 같은 규칙으로 정한다. 쪽의 크기와 그림은 제품이 주고, 쪽을 화면에 놓는
일과 보이는 쪽을 고르는 일은 캔버스가 한다. 공유 범위는 [typecore.md](typecore.md), 빌드 단위와 바뀐 단위의 목록은
[typecore-document-build.md](typecore-document-build.md)가 정한다.

## TypeSlides와 TypePages의 요구

**TypeSlides.**

- 캔버스: `typeslides_canvas::Canvas::new(pages: SlideDrawer::new(deck, options), index)`, `.mode(Mode::{View, Edit, Read})`, `.zoom(Zoom)`,
  `.layout(&PageLayout)`, `.playing(Playing)`, `.ahead()`, `.show(ui, &mut CanvasState) -> CanvasOutput`.
- 변환: `PageTransform::place(&[PageBox], Arrangement::Single, space, zoom, pan)`, `space`, `clamp_pan`, `to_screen`, `rect_to_screen`,
  `to_page`, `page_rect(PageBox)`. `to_page`는 슬라이드 밖의 점에도 답한다(끌기와 손이 닿는 범위의 클릭 판정이 이를 쓴다).
  `Zoom::{Fit, Scale}`, `ZOOM_STEPS`(10 %부터 400 %까지 11단계).
- 그림: `SlideCache`, `DrawnSlide{size, list, element_at, element_box, holds_text, text, elements, element, body, on_glyph}`,
  `SlideCache::invalidate(&PartChanges)`, `release_larger_than`, `size_ahead`, 미리 그리기(`ahead::{DrawSource, DRAWERS, Need}`,
  `SlideCache::picture_ahead`). 공용 패널의 보기 상태가 프레임마다 미리 그릴 그림을 그리기 스레드에 넘기고(`DeckView::end_frame`), 빌드마다
  바뀐 슬라이드의 그림만 놓는다(`DeckView::share_build`).
- 클릭 판정: `trait Answers{boxes, element, body, target, sites_at, layout}`, `hit_rule`, `LINE_REACH`, 손잡이, 놓기(`Drop`, `Mark`, `Place`).
- 편집 의도: `Intent::{Select, Text, Move, Resize, Rotate, Turn, Scale, Copy, Adjust, Connect, Replace, Flip, Place, Free, Insert, Draw}`와 그
  좌표(슬라이드 px). 캐럿, 선택, 입력기 조합(`edit/words.rs`, `composed/`)은 `typecore_text::editing::Placed`로 도형 하나의 본문 안에서
  움직이고, 선택한 요소에 바로 입력하는 경로(`typed_into`, `entered`)도 같은 본문 안에 있다.
- 화면 읽기 순서는 도형 트리(`p:spTree`)의 순서다.
- 쇼: `played`(`Playing::Step{timeline, at}` 외), `release_show`. 쇼는 TypeSlides의 화면이다.
- 공용 위젯의 휠 규칙(`look::wheel`)은 휠 스크롤로 다음 슬라이드를 표시한다.

**TypePages.** 쪽을 세로로 이어 놓고 문서 전체를 스크롤한다. 쪽 크기는 문서 섹션마다 다를 수 있다. 확대는 쪽 맞추기, 너비에 맞추기,
배율에서 고르고, 여러 쪽 보기와 두 쪽 나란히 보기를 고른다. 보이는 쪽만 그리고 쪽마다 그림을 따로 보관하며, 편집 하나가 바꾼 쪽만 다시
그린다. 캐럿과 선택은 스토리 안의 위치이고, 선택은 쪽 경계를 넘거나 표의 셀 범위가 될 수 있다. 클릭은 쪽을 먼저 찾고 그 쪽의 클릭 판정에
쪽 안의 좌표로 묻는다. 머리글처럼 여러 쪽에 그려진 요소는 같은 키를 돌려준다. 떠 있는 개체의 끌기는 쪽 경계를 넘을 수 있다.

## 공유 계약

```rust
/// A page of a surface: its size at 100 %, in px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageBox {
    pub width: f64,
    pub height: f64,
}

/// A page's identity across builds, for the canvas's picture cache: TypeSlides gives the
/// slide's key, TypePages the first story position the page holds and the layout generation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PageId(pub Arc<str>);

/// How the canvas arranges the pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Arrangement {
    /// One page, centred: a slide.
    Single,
    /// Pages one under another (TypePages).
    Column { gap: f32 },
    /// Pages side by side, `across` to a row (TypePages).
    Rows { across: u8, gap: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zoom {
    /// The page, or the current row of pages, fits the space.
    Fit,
    /// The widest page fits the width of the space (TypePages).
    FitWidth,
    Scale(f32),
}

/// What a product lays out for the canvas.
pub trait Surface {
    fn page_count(&self) -> usize;
    /// The size of `page` at 100 %; `None` past the last page.
    fn page_box(&self, page: usize) -> Option<PageBox>;
    /// The key of `page`'s `PageId`, borrowed, so a frame that asks makes no key.
    fn page_key(&self, page: usize) -> Option<&str>;
    fn arrangement(&self) -> Arrangement;
    fn page_id(&self, page: usize) -> Option<PageId>;
    /// What a screen reader reads of `page`, in the order the product walks its elements.
    fn reading(&self, page: usize) -> Vec<Reading>;
    /// The page and the place on it of a text position: where a caret is drawn (TypePages).
    fn locate(&self, at: &TextPosition) -> Option<(usize, CaretBox)>;
    /// The pages whose drawing a build changed, by identity (TypePages).
    fn changed(&self, changes: &PartChanges) -> PageChanges;
}

/// How soon a screen needs a picture.
pub enum Need { Shown, Ahead }

/// What a drawing records beyond its pixels; a drawing serves every request it covers.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct DrawnFor { pub edit: bool, pub ranges: bool, pub units: bool, pub parts: bool }

/// One drawing of a page: its list and the faces its glyph runs name, what it answers, and the
/// index and the requests it was drawn at.
pub trait PageDrawing: Answers + Send + Sync {
    /// The part kind of a page, whose changes drop its drawing (TypeSlides: `SLIDE`).
    const KIND: PartKind;
    fn key(&self) -> &str;
    fn index(&self) -> usize;
    fn drawn_for(&self) -> DrawnFor;
    fn size(&self) -> (f64, f64);
    fn list(&self) -> &DisplayList;
    fn faces(&self) -> &[Arc<FontFace>];
    fn fonts(&self) -> &DrawingFonts;
    /// The drawing with elements drawn alone put in (edit mode's words not built yet).
    fn with_elements(&self, redrawn: &[(String, Rendered)]) -> Result<Self, CanvasError>
    where
        Self: Sized;
    /// The drawing with an element's pictures drawn from other pixels (a picture retouched).
    fn with_image(&self, key: &str, image: &ImageData) -> Result<Self, CanvasError>
    where
        Self: Sized;
}

/// What draws the pages of a product for the canvas's picture cache, which the canvas state
/// holds. The cache keeps a drawing by its page's `PageId` and index and asks for a new one
/// only when the page changed, moved, or is asked for more than the kept one records.
pub trait PageDrawer {
    type Drawing: PageDrawing + 'static;
    fn page_key(&self, page: usize) -> Option<&str>;
    fn draw(&self, page: usize, asked: DrawnFor) -> Result<Self::Drawing, CanvasError>;
    /// An element drawn alone with the edits of its words not built yet (edit mode's typing).
    fn compose(&self, page: usize, composing: &Composing<'_>, asked: DrawnFor)
        -> Result<Option<Rendered>, CanvasError>;
    /// A page of one column drawn whole with the edits of its words not built yet, shown in
    /// place of its own drawing; `None` for a page whose elements keep their places.
    fn compose_page(&self, page: usize, composing: &[Composing<'_>], asked: DrawnFor)
        -> Result<Option<Self::Drawing>, CanvasError> { Ok(None) }
}

/// What the drawing threads draw a build's pages from, shared with the screen that shows the
/// build; each job draws with what the source holds.
pub trait PageSource {
    type Drawing: PageDrawing;
    fn draw(&self, page: usize) -> Result<Self::Drawing, CanvasError>;
}

/// What the canvas asks of a page a product plays: what its drawing records, whether it rests,
/// and the drawing of a position in the frame or ahead. TypeSlides' show implements it over its
/// played layers, which keep their own textures and budget.
pub trait Scene<P: PageDrawer + Surface + Copy, C: PageStore<Drawing = P::Drawing>> {
    fn drawn_for(&self) -> DrawnFor;
    fn is_change(&self) -> bool;
    fn rests(&self, key: &str, kept: Option<&P::Drawing>) -> bool;
    fn leave(&self, id: Id);
    // paint, prepare, prepare_played: draw the position on the page's drawing, given the
    // canvas (`Canvas<'_, P, C>`), its state (`PageState<C>`) and what the drawing records.
}

/// What a product keeps its pages' drawings in: the canvas's picture cache, with what the
/// product keeps beside it (TypeSlides: `SlideCache`, with the slide layout pictures).
pub trait PageStore: Default + DerefMut<Target = PageCache<Self::Drawing>> {
    type Drawing: PageDrawing + 'static;
}

/// Why the canvas could not draw a page: the shared reasons, and the product's own behind
/// `Product`.
#[derive(Clone, Debug)]
pub enum CanvasError {
    NoPage(usize), Render(RenderError), MissingFace(usize), Raster(RasterError), Stopped,
    BadWidth(usize), NoSize, Busy, Merge(MergeError), Retouch(DrawError), ImageTable,
    Product(Arc<dyn Error + Send + Sync>),
}

/// The resolver chain a document's words are drawn through, made once a build and lent to
/// every drawing of its pages.
pub struct FontChain { /* resolver, mapping, UI language, linked source, layout memo */ }

impl FontChain {
    pub fn with_faces(source: &dyn EmbeddedSource, files: &dyn DocumentFiles,
        app: Option<&Arc<AppFonts>>, faces: &mut DocumentFaces) -> Result<Self, ChainError>;
    /// The text half of the product's drawing options (`typecore_render::text::TextOptions`).
    pub fn text(&self) -> TextOptions<'_>;
    /// `text` keeping the measured runs and laid lines from one drawing to the next.
    pub fn edit_text(&self) -> TextOptions<'_>;
    pub fn linked(&self) -> Option<&dyn LinkedSource>;
}

/// The map from the surface to the screen.
pub struct SurfaceTransform { /* page origins, zoom, scroll */ }

impl SurfaceTransform {
    pub fn place(pages: &[PageBox], arrangement: Arrangement, space: Rect, zoom: Zoom, scroll: Vec2) -> Self;
    pub fn to_screen(&self, page: usize, x: f64, y: f64) -> Pos2;
    /// The page under a screen point and the point in that page's px (TypePages).
    pub fn to_page(&self, p: Pos2) -> Option<(usize, f64, f64)>;
    /// The pages the viewport shows, in order (TypePages).
    pub fn visible(&self, viewport: Rect) -> Range<usize>;
    pub fn clamp_scroll(&self, space: Rect, scroll: Vec2) -> Vec2;
}

/// A place in text: the body or story it is in, its table cell, its character offset, and
/// which side of a line break it stands on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextPosition {
    pub body: NodeKey,
    pub cell: Option<(usize, usize)>,
    pub offset: usize,
    pub affinity: Affinity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    Elements(Vec<NodeKey>),
    Text { anchor: TextPosition, focus: TextPosition },
    Cells { table: NodeKey, range: CellRange },
}
```

TypeSlides의 화면은 `SlideSurface`(덱 하나)이고, 쪽 수, 쪽 크기, 쪽 키(슬라이드 키), 배열(`Single`)을 빌려준다. 쪽마다 `pages()`
목록을 만들면 프레임마다 슬라이드 수만큼 일이 생기므로 쪽은 번호로 묻는다. 슬라이드의 그림은 캔버스 상태의 `SlideCache`가 덱에서 그리고,
그 그림의 키와 무효화는 슬라이드 키와 번호(`kept(key, index)`)다. `PageId`는 슬라이드 키이므로, 미리 보기를 슬라이드의 정체로 보관하는
일(슬라이드를 넣을 때 하나만 다시 그리기)은 캐시의 키에서 번호를 빼는 일이다. `locate`와 `changed`는 TypePages가 처음 쓰며, TypeSlides의
무효화는 `PartChanges`를 그대로 받는다.

`Arrangement::Column`, `Arrangement::Rows`, `Zoom::FitWidth`, `to_page`, `visible`은 TypePages가 처음 쓰며, 그 전에는 코드로 쓰지 않는다.
TypeSlides는 `Arrangement::Single`과 `Zoom::{Fit, Scale}`만 쓰고, 여러 쪽에서 `Fit`이 맞출 「현재 쪽」은 TypePages의 설계가 정한다.

TypeSlides는 `Surface`를 슬라이드 한 장(`pages()`가 하나, `Arrangement::Single`)으로 구현하고, `PageId`는 슬라이드 키다. `Answers`와
`Intent`의 좌표는 쪽 px이며 TypeSlides에서 쪽 px는 슬라이드 px다. `Selection::Text`의 두 위치는 TypeSlides에서 늘 같은 `body`이고,
TypePages에서는 다를 수 있다. `Selection::Cells`의 `range`(`typecore_render::boxes::edit::CellRange`)는 이웃한 행과 열의 범위이고,
고른 셀은 이 범위의 위치를 하나라도 덮는 셀(`ElementGeometry::cells_in`)이다. 병합한 셀은 일부만 걸쳐도 고른 셀이다. 편집 모드에서 고른 셀은 `EditState::cells_chosen`으로 읽는다. 미리 그리기는
`Need::Ahead`로 요청하고, 공용 패널의 그리기 예약은 쪽의 `PageId`로 그림을 놓는다.

쪽의 그림은 `PageDrawer::Drawing`의 형식 그대로 보관한다. 그림 하나에는 그리기 목록과 글리프 런이 가리키는 글꼴 면 표가 함께 있고,
편집 중인 요소를 그림에 합치는 일(`typecore_render::merge::put_element`)이 이 둘을 함께 고친다. 그래서 목록을 응답과 따로 두지 않는다.
캐시가 그림을 다시 쓰는 조건은 같은 쪽 번호에서 그린 그림이고, 그 그림이 기록한 것(`DrawnFor`)이 요청을 덮을 때다. 그림을 형식으로
보관하므로 제품 코드가 자기 그림을 읽을 때 형식 변환이 없고, 글자 하나의 편집에 할당이 늘지 않는다.

그림 캐시(`PageCache<D: PageDrawing>`)는 그리는 질의(`drawn_by`, `size_by`, `picture_by`, `pump_by`)를 `PageDrawer`에 묻고, 그리지
않고 답하는 질의(`size_ahead_by`, `picture_ahead_by`, `holds_by`, `want_pixels_by`, `fonts_by`, `waiting_by`)는 쪽 키와 쪽 크기만
쓰므로 제품의 `Surface`에 묻는다. 그래서 `PageDrawer`에는 쪽 크기 질의가 없다. 그리지 않는 질의에 그리기 옵션을 만들 필요가 없고, 쪽 크기의
출처는 `Surface::page_box` 하나다. 무효화는 `PartChanges`에서 `PageDrawing::KIND` 종류의 키만 읽는다. 그리기 스레드는 빌드마다 받은
`PageSource`(`ahead::Source`, `Arc<dyn PageSource + Send + Sync>`)로 그린다. 작업마다 원본을 함께 넘기므로, 원본이 바뀌어도 스레드는 그리던 그림을 마친다. 스레드는
제품 자신의 작업(TypeSlides: 쇼의 겹 래스터)도 함께 돌린다. 캐시는 그 작업의 내용을 모르고, 끝난 답을 제품에 돌려준다.
TypeSlides의 `SlideCache`는 이 캐시를 감싸 덱과 그리기 옵션으로 묻는 메서드와 슬라이드 레이아웃 그림(`LayoutPictures`)을 더하고,
`Deref`로 캐시와 같은 메서드를 제공한다.

캔버스는 `Canvas<'a, P, C>`다. `P`는 쪽을 그리고(`PageDrawer`) 놓는(`Surface`) 제품의 값이고(TypeSlides: 덱과 빌드의 그리기 옵션을 가진
`SlideDrawer`), `C`는 그 그림을 보관하는 `PageStore`다(TypeSlides: `SlideCache`). 캔버스의 상태는 `PageState<C>`다. `Scene`은 캔버스와
그 상태를 받으므로 그 둘의 형식 인자 `P`와 `C`를 함께 받는다. 그림의 형식 `D`만 받으면 장면이 제품의 그리기 옵션과 제품의 캐시 메서드를
쓸 수 없다. 편집 모드가 아직 빌드하지 않은 글자를 그림에 합치는 일과 다시 보정 중인 그림을 그리는 일은 `PageDrawing::with_elements`와
`with_image`로 그림의 형식에 묻는다. 요소가 위에서 아래로 한 단에 놓이고 자기 바탕이 없는 쪽(TypeSlides: 노트 창)은 글자가 한 줄 늘면 아래
요소가 움직이고 쪽이 길어지므로, `PageDrawer::compose_page`가 편집을 반영한 쪽 전체를 그린다. 캔버스는 빌드가 도착할 때까지 쪽의 그림 대신
그 그림을 표시하고, 쪽의 크기도 그 그림에서 읽는다. TypeSlides의 제품 크레이트는 `Canvas<'a> = Canvas<'a, SlideDrawer<'a>, SlideCache>`와
`PageState = PageState<SlideCache>`라는 이름을 둔다.

글자를 편집하는 중에 누른 키 가운데 캔버스가 그리는 쪽 하나로 처리할 수 없는 키(TypeSlides: 개요 보기에서 마지막 줄의 ↓, 글자 끝의 →)는
캔버스를 쓰는 화면 코드가 처리한다. 화면 코드는 그런 키를 판정하는 함수를 `Canvas::owner_keys`로 전달한다. 캔버스는 프레임의 키를 순서대로
읽다가 이 함수가 참을 돌려주는 키를 만나면 조합을 끝내고, 그 뒤의 입력은 읽지 않는다. 그 키와 남은 입력은 `CanvasOutput::owner_key`에
들어 있다. 남은 입력은 그 키보다 나중에 들어온 것이므로, 화면 코드는 키를 처리한 다음 남은 입력을 글자를 편집하는 캔버스에 다시 전달한다.

여러 쪽을 나열하고 그중 한 쪽만 편집하는 화면은 나머지 쪽을 `Mode::View`로 그리고 `Canvas::takes_presses`를 켠다. 사용자가 다른 쪽을
누르면 화면 코드는 누른 프레임에 그 쪽을 `Mode::Words`로 바꾸며, 캔버스는 누른 위치에 바로 커서를 둔다.

쇼는 TypeSlides의 화면이다. `typeslides-canvas`는 쇼를 `Scene`으로 구현하고, 캔버스는 재생 중인 장면을 그 `Scene`에 그리게 한다.
쇼의 장면은 겹(layer)마다 텍스처와 예산을 따로 두므로, 프레임마다 그리기 목록 하나를 돌려받아 다시 래스터화하지 않는다.
그래서 `typecore-canvas`는 쇼 재생 크레이트에 의존하지 않는다. 화면 읽기 순서는 제품이 요소를 그리는 순서다
([typecore-drawing-element.md](typecore-drawing-element.md)).

화면 읽기는 `Surface::reading`으로 제품에 묻는다. 그 값(`Reading`)과 접근성 노드를 만드는 일은 캔버스가 하고, 요소를 순회하는 일은
제품이 한다(TypeSlides: 도형 트리 `p:spTree`의 순서). 쇼의 재생 위치, 슬라이드 레이아웃처럼 제품만 아는 이유로 그리지 못하면
`CanvasError::Product`로 전달하고, 문구는 제품의 오류가 정한다(TypeSlides: `SlideError`). 캔버스의 글꼴 체인(`FontChain`)은 글자를
그리는 절반(`TextOptions`: 글꼴, 레이아웃 기억, UI 언어)만 제공하고, 제품이 이를 자기 그리기 옵션에 적용한다(TypeSlides:
`RenderOptions::with_text`를 쓰는 `DeckFonts`).

## 크레이트 위치

`PageBox`, `PageId`, `Arrangement`, `Zoom`, `Surface`, `Reading`, `Need`, `DrawnFor`, `PageDrawing`, `PageDrawer`, `PageSource`, `CanvasError`, `FontChain`, `SurfaceTransform`, `TextPosition`, `Affinity`, `CaretBox`, `Selection`,
`PageChanges`, 캔버스 위젯(`Canvas`, `PageState`), 그림 캐시(`PageCache`, `PageStore`)와 그리기 스레드, 편집 모드(`EditState`, `Intent`),
아직 빌드하지 않은 글자의 조합(`composed`), `Scene`은 `typecore-canvas`에 있다. `Surface::changed`가 받는 `PartChanges`는 문서 빌드 계약의 타입이다. TypeSlides의 슬라이드 화면과
쇼 화면은 `typeslides-canvas`가 구현한다.

## 택하지 않은 설계

제품이 쪽마다 문서 좌표의 사각형을 주고 캔버스는 확대와 스크롤만 하는 설계는, 화면 배열을 바꿀 때마다 제품이 배치를 다시 계산하고 같은
배열 코드가 제품마다 따로 생긴다. 이 공유 계약에서 제품은 쪽 크기 목록과 배열 방식만 주고, 쪽의 화면 위치, 보이는 쪽, 스크롤 범위는
`SurfaceTransform`이 계산한다. 여러 쪽 보기와 두 쪽 나란히 보기는 화면의 선택이므로 캔버스와 보기 상태에 있고 제품의 빌드에 들어가지 않는다.

## 편집 하나의 비용

- TypeSlides의 글자 하나: 슬라이드 하나를 다시 빌드하고, `changed`가 그 슬라이드의 `PageId` 하나를 돌려주며, 캔버스가 그 쪽 하나를 다시
  그린다.
- 끌기 중: 빌드하지 않는다. 캔버스는 마지막 그림 위에 끌리는 요소의 그림을 놓는다.
- TypePages의 글자 하나: 다시 조판한 쪽 가운데 보이는 쪽만 다시 그린다. 쪽 수와 쪽 크기가 바뀌지 않으면 `SurfaceTransform`은 그대로다. 쪽이
  늘거나 줄면 바뀐 첫 쪽부터 뒤쪽의 화면 위치를 다시 계산한다. 쪽 위치는 64쪽 단위 블록의 누적 합으로 보관하므로 이 계산은 블록 수에
  비례한다.
- 스크롤: 보이는 범위가 새로 덮은 쪽만 그린다. 보이지 않는 쪽의 그림은 그림 예산에 따라 놓는다.

## 차분 시험

- 공유 계약의 구현은 출력을 바꾸지 않는다: 슬라이드마다 캔버스 그림의 픽셀과 클릭 판정 결과(`target`, `sites_at`, 손잡이)가 같고, 확대 단계와
  맞추기 결과가 같다.
- 증분과 전체: 편집 뒤의 쪽 목록(`pages`, `page_id`)과 쪽마다 그리기 목록의 해시가 원문 전체를 다시 빌드한 결과와 같다.
- 세는 시험: 글자 하나에 다시 그린 쪽은 `changed`가 돌려준 쪽 가운데 보이는 쪽뿐이고, 끌기 중에는 0이다.
- 캐럿: 위치를 `locate`로 화면에 놓고 그 점을 다시 클릭 판정하면 같은 위치를 돌려준다(줄 끝의 `affinity` 포함).

## 범위 밖

- 슬라이드 쇼와 발표자 보기, 노트 창, 슬라이드 레이아웃 갤러리: TypeSlides의 것이다.
- 격자 화면: `Surface`의 질의(쪽 목록, 보이는 범위, 점에서 위치)는 격자의 행과 열로 넓힐 수 있는 모양이고, 틀 고정과 행 높이 조절은
  TypeSheets의 설계가 정한다.
- 쪽 배치: TypePages의 것이다. 이 공유 계약은 배치의 결과(쪽 목록과 그림)만 받는다.
