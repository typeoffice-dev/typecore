# 공유 계약 3: 그리기 요소

그리기 요소 계약은 공유 그리기와 서식 모델이 도형, 그림, 연결선, 묶음, 그래픽 틀에서 무엇을 읽는지 정한다. 요소를 담는 그릇
(PresentationML의 `p:sp`, WordprocessingML의 `wps:wsp`)은 제품의 타입이고, 그릇 안의 속성(`a:spPr`, `a:style`, `a:bodyPr`,
`a:blipFill`, `a:graphic`)은 DrawingML 타입이다. 이 문서는 같은 공유 계약에 포함된 항목도 함께 정한다: DrawingML 스키마가 제품 타입을
이름 짓지 않도록 하는 제품 선택지, 패키지의 파트 루트, 하이퍼링크의 이동 대상, 그림과 차트의 바이트를 찾는 자원. 공유 범위는
[typecore.md](typecore.md), 상속은 [typecore-theme-scope.md](typecore-theme-scope.md)가 정한다.

## TypeSlides와 TypePages의 요구

**TypeSlides.**

- 렌더의 요소 그리기는 `&mut Renderer`, `Part`와 `p::Shape`, `p::Picture`, `p::Connector`, `p::GraphicalObjectFrame`, `p::GroupShape`를
  받는다. 차트 그리기의 입구는 `chart::draw(r, part, place, &p::GraphicalObjectFrame, key)`이고, 도형의 텍스트는
  `typeslides_text::leaf::leaf_of(&Scope, &p::Shape)`로 읽는다.
- 렌더가 덱에서 읽는 것은 자산(`deck.assets`: 그림, 미디어, 잉크), 차트와 확장 차트와 SmartArt 파트(`deck.charts`, `extended_charts`,
  `diagrams`), 하이퍼링크의 슬라이드 이동과 잉크(`deck.slides`), 마스터(`deck.masters`), 프레젠테이션(`deck.presentation`)이다.
- 요소 상자(`typeslides_render::boxes::edit::ElementGeometry{key, top, own_part, kind, frame, frame_inherited, …}`)는 편집 모드의 기하다.
- 컴포넌트 대응: `typeslides_registry`의 `CHILD_WRAPS`(`p:CT_Shape`, `p:CT_GraphicalObjectFrame`), 쓰기의 `p:CT_Shape`와 `p:CT_Picture`
  자동 맞춤 특례, `convenience/`의 편리 컴포넌트(`p:CT_Shape` 34곳, `p:CT_Picture` 29곳, `p:CT_Connector` 16곳).
- 요소의 기본 이름은 PowerPoint의 규칙(`typeslides_model::names`: 요소 종류의 낱말과 `p:cNvPr@id`에서 1을 뺀 번호)으로 정한다.
- 스키마: DrawingML 이름공간의 파일은 PresentationML 타입을 이름 짓지 않는다. `a:graphicData`, `a:ext`, `c:ext`, `cx:ext`에 오는
  PresentationML 요소(`p`, `p14`, `pc`, `p15`, `p188`, `p1912`, `p223`, `p228`, `p232`의 요소)는 `ProductElement` 변형이고, 그 코덱은 제품이
  준다(아래 「제품이 채우는 선택지」). 스키마 모듈은 공유하는 DrawingML 계열(`schema::drawing`)과 PresentationML 계열(`schema::presentation`)로 나뉘고, 모델의 표
  (`schema::bindings()`, `token_bindings`, `union_bindings`, `MODELLED_PREFIXES`, `PRESENTATION_FACETS`)는 두 계열의 표를 합친 것이다(아래
  「스키마 계열의 표」). `#[derive(Ooxml)]`은 타입 매개변수를 받지 않는다.
- 패키지: `typeslides_pptx::Content::Typed{prolog, root: Root}`의 `Root`는 `p:` 루트를 포함한 모델 루트의 열거형이다.
- 링크: `typeslides_render::hyperlink::link(&a::Hyperlink, rels, &Deck)`가 PowerPoint의 링크 동작(`ppaction://`)과 슬라이드 관계를
  `Link`로 읽는다. 슬라이드 번호를 찾으려고 덱의 슬라이드 목록을 읽는다.

**TypePages.** DOCX의 그리기 요소는 `wps:wsp`(도형; `wps:cNvPr`, `wps:cNvSpPr`, `wps:spPr`, `wps:style`, `wps:txbx` › `w:txbxContent`,
`wps:bodyPr`), `pic:pic`(그림), `wpg:wgp`(묶음), `wpc:wpc`(캔버스), 차트와 SmartArt(`a:graphicData`의 `c:chart`, `dgm:relIds`)다. 비시각 속성
(이름, 설명, 숨김)은 `wp:docPr`에 있다. 위치와 크기는 `wp:inline`과 `wp:anchor`의 `wp:extent`가 정하고, 묶음과 캔버스 안의 요소는
`a:xfrm`을 쓴다. `wps:wsp`의 본문은 WordprocessingML 문단이며 TypePages가 조판한다. 잉크는 InkML(`w14:contentPart`)이고, SmartArt와 차트는
PPTX와 같은 파트다. `a:graphicData`의 선택지에 WordprocessingML 그리기 이름공간을 채우고, PresentationML 타입은 선택지에 없어야 한다.
하이퍼링크는 책갈피(`w:hyperlink@w:anchor`, HWPX 책갈피 필드)로 이동하고, PDF에서는 그 책갈피가 있는 쪽으로 이동한다. DOCX는 OPC
패키지이고 HWPX는 OPC가 아닌 ZIP 패키지다.

## 공유 계약: 요소 보기

요소는 제품의 그릇에서 만든 보기(view) 값 하나로 전달한다. 보기는 참조만 담은 값이고, 그리기와 서식 모델은 이 값을 읽는다.
제품의 상속 단계를 거쳐야 정해지는 값(틀, 서식, 본문 속성, 개체 틀 여부, 배경 채우기)은 보기에 넣지 않고 상속(`Inheritance`,
[typecore-theme-scope.md](typecore-theme-scope.md))에서 읽는다.

```rust
// typecore-model: element
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementKind {
    Shape,
    Connector,
    Picture,
    /// A graphic frame: a table, a chart, a diagram, an OLE object or a frame of content the
    /// renderer draws from its stored picture.
    Frame,
    Group,
}

/// What a graphic frame holds, told apart by what a person edits in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FrameContent {
    Table,
    Chart,
    ExtendedChart,
    Diagram,
    /// An OLE object, a 3D model, a locked canvas, content kept as written.
    Other,
}

/// The non-visual properties: `p:cNvPr` in TypeSlides, `wp:docPr` in TypePages.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NonVisual<'a> {
    pub id: Option<i64>,
    pub name: Option<&'a str>,
    pub description: Option<&'a str>,
    pub title: Option<&'a str>,
    pub hidden: bool,
    /// `adec:decorative val="1"` in the properties' extension list.
    pub decorative: bool,
    pub click: Option<&'a a::Hyperlink>,
    pub hover: Option<&'a a::Hyperlink>,
}

/// The frame an element states of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OwnFrame<'a> {
    Transform(&'a a::Transform2D),
    Group(&'a a::GroupTransform2D),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ElementText<'a> {
    None,
    /// DrawingML text (`a:txBody`).
    Drawing(&'a a::TextBody),
}

/// What the drawers and the format model read of one element.
#[derive(Debug, Clone, Copy)]
pub struct ElementView<'a> {
    pub kind: ElementKind,
    pub non_visual: NonVisual<'a>,
    pub locks: Locks,
    pub frame: Option<OwnFrame<'a>>,
    pub properties: Option<&'a a::ShapeProperties>,
    pub group_properties: Option<&'a a::GroupShapeProperties>,
    pub style: Option<&'a a::ShapeStyle>,
    pub picture: Option<&'a a::BlipFillProperties>,
    pub graphic: Option<&'a a::GraphicalObject>,
    /// A connector's `a:stCxn` and `a:endCxn`.
    pub connection: Option<Connection<'a>>,
    pub text: ElementText<'a>,
    /// The product's own element, which only the product reads back.
    pub product: &'a (dyn Any + Send + Sync),
}

// typecore-model: resolve
pub fn group_fill<'a>(ancestors: &[ElementView<'a>]) -> Option<Applied<'a, Themed<'a, Fill<'a>>>>;
pub fn group_effects<'a>(ancestors: &[ElementView<'a>]) -> Option<Effects<'a>>;
```

`Locks`는 DrawingML 잠금 형식(`a:spLocks`, `a:cxnSpLocks`, `a:picLocks`, `a:graphicFrameLocks`, `a:grpSpLocks`)의 모든 플래그를 담고,
편집 모드의 요소 기록(`ElementGeometry`)도 같은 `ElementKind`와 `Locks`를 쓴다. 그래픽 틀의 기록에는 틀에 담긴 내용의 종류(`holds`, `FrameContent`)도 들어 있어
편집기가 표, 차트, SmartArt를 구분한다. TypeSlides는 `element::presentation`의 `shape_view`,
`picture_view`, `connector_view`, `frame_view`, `group_view`로 `p:` 요소의 보기를 만들고(잠금은 `shape_locks` 등), 보기 형식에 고유
구현을 정의하지 않는다. 형식과 구현이 다른 크레이트에 있으면 고유 구현을 정의할 수 없기 때문이다. 묶음의 보기는 그 묶음에 들어갈 때 한 번 만들어 구성원이 함께
읽는다(`group_fill`, `group_effects`). 보존 조각의 여부처럼 제품 요소 전체를 순회해야 하는 값은 보기에 넣지 않고 제품이 그리기에 인자로
준다. TypePages는 DrawingML 밖에서 정한 틀(`wp:extent`)과 제품의 글상자(`wps:txbx`)를 위해 `OwnFrame`과 `ElementText`에 형태를 더한다.

공유 그리기는 도형, 그림, 연결선, 3차원 모델 틀, 차트와 확장 차트와 SmartArt 틀을 보기와 상속으로 그린다. 그림이 아닌 내용을 `p:` 요소로
바꿔 슬라이드 순회에 다시 넣는 일(SmartArt 그림과 차트 안 도형의 변환, 틀의 대체 그림과 도형 수집, 잠긴 캔버스)과 잉크, OLE 개체의 미리
보기 찾기는 TypeSlides의 모듈이 한다. 틀의 대체 그림과 도형은 그 틀의 보기로 찾는다(`FrameShapes::fallback`, `FrameShapes::of`).

## 공유 계약: 제품이 채우는 선택지

`a:graphicData`, `a:ext`, `c:ext`, `cx:ext`의 내용은 「어떤 이름공간의 요소든 올 수 있는」 위치다. 공유 스키마의 선택지는 그 위치에 오는 제품
요소도 변형으로 두되, 변형의 이름, XML 이름, 순서는 그대로 두고 값만 제품이 정하는 타입(`ProductElement`)으로 둔다. 제품은 그 요소를
읽는 코덱을 표(`ExtensionSet`)로 주고, 리더는 그 표를 보관하며(`Reader::with_extensions`), 대응 표를 순회하는 코드는 그 표를 인자로 받는다.

생성기(`tools/model-gen/gen.py`)는 설정의 `other_families`가 `"extension"`이면 생성하지 않는 계열의 요소도 이 위치의 변형으로 쓴다. 요소의
형식이 생성하는 계열에 있으면(`p14:laserClr`의 `a:CT_Color`) 그 형식의 변형이고, 아니면 `extension` 표시를 단 `ProductElement` 변형이다.
변형의 이름과 순서는 두 계열을 함께 생성할 때와 같다. typecore-model의 설정(`tools/model-gen/typecore-model.json`)이 이 방식을 쓰고,
설정이 없으면(`"drop"`) 생성하지 않는 계열의 요소는 변형으로 쓰지 않는다.

```rust
// typecore-ooxml

/// A value of a product's schema type at a shared position.
pub trait ExtensionElement: Any + Debug + Send + Sync { /* write, missing_required, walk, clone, eq */ }
impl<T: Element + Clone + Eq + Debug + Send + Sync + 'static> ExtensionElement for T { /* … */ }

/// The typed value a codec read, or the element as read when the reader had no codec for it.
pub enum ProductElement {
    Typed(Box<dyn ExtensionElement>),
    Opaque(Opaque),
}
impl ProductElement {
    pub fn get<T: 'static>(&self) -> Option<&T>;
}

/// How a product reads one element at a shared position.
pub struct ExtensionCodec {
    pub xml: &'static str,
    /// The position the codec is for, where the product's schema gives the name another
    /// type there; `None` for every position.
    pub point: Option<&'static str>,
    pub read: fn(&mut Reader<'_>, &Start) -> Result<ProductElement, ReadError>,
    pub binding: fn() -> TypeBinding,
}

pub struct ExtensionSet {
    pub codecs: &'static [ExtensionCodec],
}
impl ExtensionSet {
    pub fn codec(&self, point: &str, xml: &str) -> Option<&'static ExtensionCodec>;
}

/// What a choice variant's element holds.
pub enum VariantElement {
    Value,
    Element(fn() -> TypeBinding),
    Extension { point: &'static str },
}
impl ChoiceVariant {
    pub fn element(&self, extensions: Option<&ExtensionSet>) -> Option<fn() -> TypeBinding>;
}
```

```rust
#[derive(Debug, Clone, PartialEq, Ooxml)]
#[ooxml(choice, extension_point = "a:graphicData")]
pub enum GraphicalObjectDataContentChoice {
    #[ooxml(child = "a:graphic")]
    Graphic(Box<GraphicalObject>),
    // … every variant, in its place …
    #[ooxml(child = "p:oleObj", extension)]
    OleObj(ProductElement),
}
```

`ProductElement`의 `Debug`는 값 자신의 `Debug`를 그대로 쓰므로, 값을 `Box`로 담았을 때와 출력이 같다. 코덱이 없는 리더는 그 요소를 보존
조각으로 두고 그대로 다시 쓴다. TypeSlides는 PresentationML 요소 181개의 코덱을 `PRESENTATION_EXTENSIONS`에 두고, 모델의 파트 읽기
(`read_part`)가 그 표를 리더에 준다. 같은 이름을 위치마다 다른 타입으로 읽는 요소(`p14:extLst`)는 `point`로 구분한다. TypePages는 `wps`,
`wpg`, `wpc` 같은 WordprocessingML 그리기 요소를 같은 방식으로 위치에 더하고 자기 표를 준다.

## 공유 계약: 스키마 계열의 표

스키마 모듈은 계열로 나뉜다. 계열마다 이름공간 접두사 목록, 그 이름공간의 구조체·토큰·합집합 대응 표, 단순 타입 제약 표가 있다.
DrawingML 계열은 모든 제품이 함께 쓰고, 제품은 자기 계열을 더한다. 문서의 표는 공유 계열의 행 다음에 제품 계열의 행이 오는 순서로 합친
것이다.

```rust
// typecore-model: schema::drawing (a product's family has the same four items)
pub const PREFIXES: &[&str];
pub fn bindings() -> Vec<TypeBinding>;
pub fn token_bindings() -> Vec<TokenBinding>;
pub fn union_bindings() -> Vec<UnionBinding>;

// typecore-model: facets
/// One family's facets, each list sorted by type and name.
pub struct FacetTable {
    pub attributes: &'static [Facets],
    pub lists: &'static [Facets],
    pub children: &'static [Facets],
}

/// A document's tables, the shared family's first.
pub struct FacetTables { /* … */ }

impl FacetTables {
    pub const fn new(tables: &'static [&'static FacetTable]) -> Self;
    pub fn check(&self, ct: &str, attr: &str, value: &str) -> Result<(), FacetViolation>;
    pub fn check_child(&self, ct: &str, child: &str, value: &str) -> Result<(), FacetViolation>;
}

pub fn scan(
    xml: &str,
    root: TypeBinding,
    extensions: Option<&ExtensionSet>,
    facets: &FacetTables,
) -> Vec<Scanned>;
```

한 형식의 행은 그 접두사가 속한 계열의 표에만 있으므로 찾기는 행을 하나만 만난다. 제약 표의 패턴(`Pattern`)은 그 행이 있는 표에 있고 처음
쓸 때 컴파일한다. 생성기(`tools/model-gen/facets.py`)는 스키마 폴더의 계열 모듈에서 `PREFIXES`를 읽어 계열마다 제약 표를 만들고, 어느 계열에도
속하지 않거나 두 계열에 속한 접두사의 행이 있으면 생성을 멈춘다. TypeSlides의 표는 `schema::bindings()`와 `PRESENTATION_FACETS`다.
registry는 쓰는 값을, 패키지 검사는 읽은 파트를 이 표로 검사한다. TypePages는 WordprocessingML 계열을 더한 자기 표를 만든다.

## 공유 계약: 패키지 루트

```rust
// typecore-package

/// The roots a format types: what a part's root element is read as.
pub trait PartRoots: Sized + Debug + Clone + PartialEq {
    /// The root of a part whose root element is `qname`, read from `xml`, or `None` to keep
    /// the part as XML.
    fn read(qname: &str, xml: &[u8]) -> Option<Result<Self, ReadError>>;
    fn qname(&self) -> &'static str;
    fn ct(&self) -> &'static str;
    fn write(&self) -> String;
    fn missing_required(&self, out: &mut Vec<String>);
    fn walk(&self, f: &mut dyn FnMut(&'static str, &Unknown));
}

/// The DrawingML roots every format shares: table styles, theme, theme override, chart,
/// chart drawing, chart style and colours, extended chart, the diagram parts.
pub enum DrawingRoot { /* … */ }

impl DrawingRoot {
    /// Read with the product's reader (its prefixes, required-only namespaces, extensions).
    pub fn read(qname: &str, xml: &[u8], reader: &PartReader) -> Option<Result<DrawingRoot, ReadError>>;
}

pub struct Package<R> { pub parts: Vec<Part<R>>, pub strict: bool, pub findings: Vec<Finding> }

pub enum Content<R> {
    Typed { prolog: String, root: R },
    Xml(Vec<u8>),
    Binary(Vec<u8>),
}
```

ZIP 계층(한도, 지연 읽기, ZIP 복구)과 OPC 계층(파트, 관계, 내용 형식, Strict 변환)은 나뉘고, HWPX는 ZIP 계층만 쓴다. TypeSlides의 `Root`는
`Drawing(DrawingRoot)`과 PresentationML 루트를 담는다. 파트는 지금처럼 루트 요소의 이름으로 고르므로 형식으로 읽는 파트가 달라지지 않고,
DrawingML 루트도 제품의 읽기 설정(`PartReader`: 모델링한 접두사, 요구만 하는 이름공간, 확장 코덱)으로 읽으므로 `mc:Choice` 분기가 그대로다.

## 공유 계약: 링크의 이동 대상

```rust
// typecore-draw
/// The address a link leads to. All that is drawn with one link shares its text; whether it runs
/// code (`javascript:`, `vbscript:`, `data:`) is read once.
pub struct Address { /* … */ }
impl Address {
    pub fn as_str(&self) -> &str;
    pub fn runs_code(&self) -> bool;
}

pub enum Link {
    Url(Address),
    /// A move between the document's units.
    Internal(Jump),
    File(Address),
    /// Another document, opened at a unit when given.
    Document { path: Address, part: Option<NonZeroU32> },
    Run(Run),
    /// A named place in the document: a bookmark.
    Anchor(Arc<str>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Jump {
    /// The unit with this 1-based number in the document's order (a slide).
    Part(NonZeroU32),
    Next,
    Previous,
    First,
    Last,
    End,
    LastViewed,
    /// A move only the product's viewer runs (a custom show), which no backend writes.
    Product { kind: &'static str, id: u32, back: bool },
}

// typecore-svg
/// How a product names a move between its units as an `href` fragment.
pub trait JumpFragments {
    fn fragment(&self, jump: &Jump) -> Option<String>;
}
impl<F: Fn(&Jump) -> Option<String>> JumpFragments for F { /* … */ }

pub fn write_svg(list: &DisplayList, faces: &[Arc<FontFace>], fragments: &dyn JumpFragments)
    -> Result<String, SvgError>;

// typecore-pdf
pub struct PdfPage<'a> {
    // list, faces, title, section, notes …
    /// The named places (bookmarks) this page holds.
    pub anchors: &'a [&'a str],
}

// typecore-render
/// The product's reading of a link's target: a slide to a number, a bookmark to a place.
pub trait LinkTargets {
    fn link(&self, link: &a::Hyperlink, rels: &[Relationship]) -> Option<Link>;
}
```

주소는 `Address`가 담는다. 링크 하나로 그린 글자, 도형, 그림은 주소의 문자열을 함께 쓰므로, 그린 조각의 수에 주소 길이를 곱한
메모리가 들지 않는다. `Jump`은 값 복사가 되는 타입이고, 이름 있는 위치는 `Link::Anchor`로 둔다. SVG는 `Jump`을 제품이 주는 조각 이름으로, 이름 있는 위치를 그 이름의
조각(`#이름`)으로 쓴다. PDF는 `Jump::Part(n)`을 n번째 쪽으로, `Next`, `Previous`, `First`, `Last`를 쪽 이동으로, 이름 있는 위치를 그 위치를
담은 쪽(`PdfPage::anchors`)을 표시하는 동작으로 쓰고, `End`, `LastViewed`, `Product`는 쓰지 않는다.

TypeSlides는 슬라이드 번호를 `Jump::Part`, 쇼 끝을 `Jump::End`, 재구성한 쇼를 `Jump::Product{kind: CUSTOM_SHOW, id, back}`, 다른
프레젠테이션을 `Link::Document{path, part}`로 쓴다. SVG 조각 이름은 `typeslides_render::slide_fragment`(`slide-3`, `next-slide`,
`custom-show-2-return` 같은 이름)이고, 슬라이드 쇼 재생은 `Jump::Product` 가운데 `CUSTOM_SHOW` 종류만 읽는다.

## 공유 계약: 자원

```rust
// typecore-model
/// The DrawingML parts a document holds beside its own (`parts`).
pub struct Chart { /* chart space, rels, workbook, style, colors, user shapes, theme override */ }
pub struct ChartDrawing { /* cdr drawing, rels */ }
pub struct ExtendedChart { /* cx chart space, style, colors, rels */ }
pub enum Workbook { Cells(Vec<Sheet>), Package(Vec<u8>) }
pub struct Diagram { /* data, layout, style, colors, data rels, drawing, drawing rels */ }

// typecore-render
/// The document's files, which a fill, a line, a picture or ink reads its bytes from.
pub trait DrawingFiles {
    fn file(&self, path: &str) -> Option<Arc<[u8]>>;
}

/// The document's files and DrawingML parts, the parts living as long as the document.
pub trait DrawingResources<'d>: DrawingFiles {
    fn chart(&self, index: usize) -> Option<&'d Chart>;
    fn extended_chart(&self, index: usize) -> Option<&'d ExtendedChart>;
    fn diagram(&self, index: usize) -> Option<&'d Diagram>;
}
```

렌더가 그리는 동안 문서에서 읽는 값은 `DrawingFiles`, `DrawingResources`, `LinkTargets`로만 읽는다. 파트는 관계 대상(`RelTarget::Chart`,
`RelTarget::ExtendedChart`, `RelTarget::Diagram`)의 번호로 찾고, 파일은 관계 대상의 경로로 찾는다. 잉크 파일도 경로로 읽는 파일이다.

- 채우기, 선, 그림의 문맥(`Paints`)과 차트의 문맥은 파일만 읽으므로 `&dyn DrawingFiles`를 필드로 둔다. 그 문맥들은 짧은 수명으로
  줄여 쓸 수 있어야 하고, 파트의 수명을 담은 `DrawingResources<'d>`는 수명이 고정되기 때문이다.
- 렌더러는 `&dyn DrawingResources<'a>`와 `&dyn LinkTargets`를 필드로 둔다. TypeSlides는 덱 하나를 감싼 `DeckResources`로 둘을 함께
  구현하고, 렌더러를 만들 때마다 그 값을 전달한다.
- 링크의 이동 대상과 문서의 기본 언어(차트가 직접 만드는 글의 언어)는 제품이 정한다. TypeSlides는 기본 언어를
  `p:defaultTextStyle`의 `a:defPPr`, `a:lvl1pPr`에서 읽는다.
- 필드 문맥(`FieldContext`)은 필드가 출력하는 단위의 번호와 시각이다. 슬라이드의 문맥은 TypeSlides가 덱의 첫 슬라이드 번호로 만든다.
- 렌더러는 제품이 정한 기본값(`DrawingDefaults`)을 필드로 둔다. 선을 만드는 곳(도형, 그림, 표 테두리, 차트)은 단계가 정하지 않은
  꺾임을 이 값에서 읽는다. TypeSlides는 렌더러를 만들 때 `PRESENTATION_DRAWING_DEFAULTS`를 전달한다.

렌더의 오류(`RenderError`)는 제품의 오류 형식을 이름 짓지 않는다. 텍스트 본문이 문서에 없는 관계나 파일을 가리키면
`RenderError::Text(TextError)`다. `TextError`는 `typecore-text`의 형식이고 공유 그리기도 이 오류를 낸다. 그 밖에 제품이 문서를 읽지
못한 경우(TypeSlides에서는 슬라이드, 레이아웃, 마스터가 덱에 없는 경우)는 `RenderError::Product(ProductError)`다. `ProductError`는
읽던 대상의 문구와 제품의 오류(`Arc<dyn Error + Send + Sync>`)를 담고, `{문구}: {오류}`로 출력하며, `downcast_ref`로 제품의 오류를
돌려준다. TypeSlides는 `resolve_failure`로 자기 오류를 변환한다.

```rust
// typecore-render
pub enum RenderError { Product(ProductError), Color(ColorError), Draw(DrawError), Text(TextError), NotImplemented(&'static str), Waiting(Vec<String>), ForeignElement(ElementKind) }
pub struct ProductError { /* context: &'static str, error: Arc<dyn Error + Send + Sync> */ }
impl ProductError {
    pub fn new(context: &'static str, error: impl Error + Send + Sync + 'static) -> Self;
    pub fn downcast_ref<E: Error + 'static>(&self) -> Option<&E>;
}
```

## 공유 계약: 관계

파트가 다른 파트, 파일, 주소를 가리키는 관계(`Relationship`)는 `typecore-model`에 있다. 관계의 종류(`RelKind`)는 쓰는 관계 형식을
정하고, 대상(`RelTarget`)은 가리키는 것을 정한다. 모든 제품이 쓰는 종류와 대상은 공유 변형이고, 제품만의 것은 제품이 채우는 값이다.

```rust
// typecore-model
pub struct Relationship { pub id: String, pub kind: RelKind, pub target: RelTarget }

pub enum RelKind {
    Image, HdPhoto, Hyperlink, Video, Audio, Media, OleObject, Package, Font, Model3D,
    Chart, ExtendedChart, DiagramData, DiagramLayout, DiagramStyle, DiagramColors,
    CustomXml, Control, Ink, InkXml, Track, PrinterSettings, ThemeVariant,
    /// 제품의 종류: 쓰는 관계 형식을 값으로 갖는다.
    Product(&'static str),
}

pub enum RelTarget {
    Asset(String), External(String), Internal(String), Workbook,
    Chart(usize), ExtendedChart(usize), Diagram(usize),
    /// 제품의 대상: 제품이 채우는 열쇠.
    Product(ProductTarget),
}

pub enum ProductTarget { Unit(String), Part(usize) }
```

- TypeSlides의 슬라이드, 태그, 스마트 태그는 제품 값이다. 종류는 관계 형식을 담은 상수(`SLIDE_RELATIONSHIP`, `TAGS_RELATIONSHIP`,
  `SMART_TAGS_RELATIONSHIP`, 모두 `RelKind::Product(형식)`)이고, 슬라이드의 대상은 `RelTarget::Product(ProductTarget::Unit(키))`, 태그
  목록의 대상은 `ProductTarget::Part(번호)`다. `Part`의 번호가 어느 파트 목록의 번호인지는 종류가 정하고, TypeSlides에서 `Part`를
  대상으로 하는 종류는 태그 목록뿐이다.
- 차트, 확장 차트, 다이어그램의 번호는 공유 변형이다. 차트와 다이어그램은 모든 제품이 드는 DrawingML 파트이기 때문이다.
- 제품 종류의 관계는 그 값(관계 형식)을 그대로 쓰고, 파트마다 관계의 순서는 종류와 무관하게 정해진다. 읽기가 아는 형식이 아닌 관계는
  종류로 바꾸지 않는다. 대상이 패키지 안의 파트이고 그 파트를 보존 파트로 둘 수 있으면 관계와 대상 파트를 읽은 그대로(형식 문자열과
  대상) 두었다가 그대로 다시 쓰고, 외부 대상이거나 보존할 수 없는 파트면 버린 관계로 보고한다. `RelKind::Product`는 정적 문자열만
  담으므로 실행 중에 읽은 형식은 종류가 되지 않는다.
- 종류에서 관계 형식, 파일 위치, 콘텐츠 형식, 파트 이름을 정하는 곳과 대상에서 다른 값을 만드는 곳(번호 다시 매기기, 해시, 출력)은
  모든 종류와 대상을 빠짐없이 나열하고, 제품 값은 이름 있는 분기(`RelKind::Product`, `RelTarget::Product(ProductTarget::Unit(키))`)로
  받는다. 와일드카드 분기는 대상 몇 가지만 쓰는 곳(관계 목록에서 차트 하나를 찾는 곳, 파일을 가리키는 대상만 보는 판정)에만 두고,
  그 분기는 대상이 없는 경우와 같게 처리한다(`None`, `false`, 건너뛰기, 대상 없음 오류).
- 스키마 필드에서 관계 종류를 정하는 표(`REL_ATTRIBUTES`)와 같은 파트의 도형을 가리키는 속성 표(`SHAPE_REFERENCES`)는 스키마
  계열마다 하나다. DrawingML 계열의 행(`a:CT_Blip@r:embed`, `a:CT_Connection@id` …)은 공유 표에, PresentationML 계열의 행
  (`p:CT_OleObject@r:id`, `p:CT_TagsData@r:id`, `p:CT_TLShapeTargetElement@spid` …)은 TypeSlides의 표
  (`PRESENTATION_REL_ATTRIBUTES`, `PRESENTATION_SHAPE_REFERENCES`)에 있다. 제품의 등록이 자기 표를 포함하고
  (`ProductComponents.rel_attributes`, `shape_references`), 레지스트리는 공유 표 다음에 등록의 표를 찾는다. 행 하나는 그 접두사의
  계열 표에만 있다. `ProductComponents::check`는 공유 표와 겹치는 행, 두 번 등록한 행, 제품의 바인딩에 없는 형식의 행을 거부하고,
  행의 형식이 그 표의 계열에 속하는지는 TypeSlides의 테스트가 계열별 바인딩(`drawing::bindings`, `presentation::bindings`)으로
  확인한다.

## 크레이트 위치

| 항목 | 크레이트 |
| --- | --- |
| `ElementKind`, `NonVisual`, `OwnFrame`, `ElementText`, `ElementView`, `Locks`, `Connection`, `group_fill`, `group_effects` | `typecore-model` |
| `Inheritance`, `LinkTargets`, `DrawingFiles`, `DrawingResources`, `RenderError`, `ProductError` | `typecore-render` |
| `Chart`, `ChartDrawing`, `ExtendedChart`, `Workbook`, `Sheet`, `CellValue`, `Diagram` (`parts`) | `typecore-model` |
| `ExtensionCodec`, `ExtensionSet`, `ExtensionElement`, `ProductElement`, `VariantElement`, `Reader::with_extensions` | `typecore-ooxml` |
| `#[ooxml(extension)]` | `typecore-ooxml-derive` |
| `PartRoots`, `DrawingRoot`, `Package`, `Content` | `typecore-package` |
| `Relationship`, `RelKind`, `RelTarget`, `ProductTarget` | `typecore-model` |
| `Link`, `Address`, `Jump` | `typecore-draw` |
| `JumpFragments` | `typecore-svg` |
| DrawingML 계열(`schema::drawing`, `facets`의 DrawingML 표), `FacetTable`, `FacetTables`, `Pattern`, `scan` | `typecore-model` |
| TypeSlides의 `element::presentation`(`shape_view` 등), `SlideScope`, `DeckResources`(`LinkTargets`, `DrawingResources`의 구현), 덱의 오류 변환(`resolve_failure`), PresentationML의 `ExtensionSet`, PresentationML 계열(`schema::presentation`, PresentationML 제약 표), `PRESENTATION_FACETS`, `Root`, 기본 이름 | `typeslides-render`, `typeslides-model`, `typeslides-pptx` |

## 택하지 않은 설계

- **요소를 트레이트 객체로 전달하는 설계.** `trait DrawingElement`에 `kind()`, `properties()`, `style()`, `text()`, `children()`을 두고 제품이
  그릇마다 구현하면, 메서드 호출마다 동적 호출이 생기고 묶음의 자식을 돌려줄 때 `Box<dyn …>`이나 콜백이 필요하다. 그리기가 요소마다 읽는
  필드는 정해져 있으므로 이 공유 계약은 보기 값을 전달한다. 보기 하나를 만드는 비용은 필드 수에 비례하는 상수이고, 제품만 아는 정보(개체 틀)는
  `product`에서 꺼내며 이 다운캐스트는 제품 크레이트 안에서만 한다.
- **선택지를 타입 매개변수로 만드는 설계.** `GraphicalObjectDataContentChoice<X>`처럼 제품이 `X`를 정하면, `a:ext`가 거의 모든 DrawingML 타입의
  `a:extLst` 안에 있으므로 매개변수가 DrawingML 타입 대부분으로 번지고 파생 매크로가 매개변수를 받아야 한다.
- **제품 요소를 변형 하나(`Product`)로 모으는 설계.** 변형의 순서와 이름이 바뀌어, 대응 표의 순서로 만드는 TypeScript 선언과 변형 번호로 대응
  표를 읽는 곳, 모델의 `Debug`로 만드는 일치 해시가 바뀐다.
- **코덱을 프로세스 전체에 등록하는 설계.** 대응 표와 읽기가 그 프로세스에서 먼저 실행된 일에 따라 달라지고, 등록을 거치지 않은 읽기는
  알리지 않고 결과가 달라진다.
- **DrawingML 밖의 요소를 보존 조각으로 두는 설계.** 바이트 왕복은 같지만 `p:oleObj`와 `p14:` 확장이 컴포넌트 대응 표와 모델 검증에서 빠져
  출력이 바뀐다.
- **관계를 제품의 종류와 대상으로 매개변수화하는 설계.** `Relationship<K, T>`는 모델의 모든 관계 목록(차트, 다이어그램, 잉크, 슬라이드)에
  매개변수를 퍼뜨린다. 제품 값을 이름 있는 변형 하나로 받으면 공유 코드는 매개변수 없이 남는다.
- **관계를 그대로 옮기는 설계.** 슬라이드와 태그 변형을 둔 채 옮기면 TypeCORE가 프레젠테이션의 파트를 이름으로 안다.

## 편집 하나의 비용

- 요소 하나의 서식 편집: 그 빌드 단위를 다시 그릴 때 요소마다 보기를 하나 만든다. 보기는 필드 수만큼의 참조 복사이며, 요소 수와 무관한
  일을 더하지 않는다.
- 읽기: 확장 지점에서 DrawingML 변형에 없는 이름 하나마다 `ExtensionSet` 조회가 하나 생긴다. 편집은 원문 패치이므로 패키지를 읽지 않고,
  이 비용은 가져오기와 열기에서만 생긴다.
- 값 검사: registry가 값 하나를 쓸 때 제약 검사는 계열 표마다 이진 탐색 한 번이고, 표를 합친 목록을 만들지 않는다. 패턴은 처음 쓸 때 한 번
  컴파일한다.
- 링크: 이동 대상은 링크마다 한 번 해석하고, 쪽은 PDF를 쓸 때만 찾는다.

## 차분 시험

- 공유 계약의 구현은 출력을 바꾸지 않는다: 말뭉치 왕복(바이트 같음), OOXML 검증, 커버리지 표의 조인(행이 같음), 모든 덱의 그리기 목록 해시,
  SVG와 PDF의 바이트가 같다.
- 확장 지점: `p:oleObj`, `p14:` 확장, `p14:laserTraceLst`가 든 파트를 읽고 써서 바이트가 같고, 값이 보존 조각이 아니라
  `ExtensionElement`로 읽혔는지 확인한다.
- 증분과 전체: 요소 서식 편집 뒤 그 빌드 단위의 그리기 목록이 전체 빌드와 같다.

## 범위 밖

- `lc:lockedCanvas`를 PresentationML 타입에 대응시키는 처리: TypeSlides만 쓴다. Word의 캔버스(`wpc:wpc`)는 TypePages가 자기 요소 트리로 표시한다.
- 요소 트리의 순회(`ElementTree`): TypeCORE는 제공하지 않는다. 순회는 제품이 한다. TypeSlides는 `p:spTree`를 순회하며 공유 그리기에
  보기를 전달한다. 차트 안 도형(`cdr:`)과 SmartArt 그림(`dsp:`)까지 함께 순회하는 공유 순회는 둘째 제품의 순회가 생길 때 설계한다.
- VML(`v:`)과 레거시 그리기.
- 떠 있는 개체의 위치와 본문 배치(`wp:anchor`, `hp:pos`): TypePages의 쪽 배치가 정한다.
- OLE 개체의 실행과 미디어 재생: 제품의 것이다.
