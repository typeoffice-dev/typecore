# 공유 계약 2: 테마 범위

테마 범위 계약은 DrawingML 요소를 그리거나 서식을 읽을 때 색, 글꼴, 서식을 어디에서 찾는지 정한다. 공유 그리기와 서식 모델은 테마의 색
구성, 글꼴 구성, 서식 구성과 요소의 적용 값을 이 공유 계약으로만 읽는다. 어느 빌드 단위의 테마를 쓰는지, 어떤 상속 단계를 지나는지는 제품이
정한다. 공유 범위는 [typecore.md](typecore.md), 요소에서 읽는 값은 [typecore-drawing-element.md](typecore-drawing-element.md)가 정한다.

## TypeSlides와 TypePages의 요구

**TypeSlides.** 상속 값은 슬라이드, 슬라이드 레이아웃, 마스터, 테마 순서로 찾는다(`slideglance_model::resolve`). 이 상속을 구현하는 타입은
다음과 같다.

- `Scope<'a>{deck, master, layout, slide}`: `Scope::slide`, `layout`, `master`, `notes`, `notes_master`가 만든다.
- 테마 조회: `font_scheme`, `color_scheme`, `format_scheme`은 슬라이드의 테마 재정의, 슬라이드 레이아웃의 재정의, 마스터의 테마 순서로
  찾고, `Scope::theme`이 세 구성과 색 대응(`color_map`)을 `Theme`으로 준다. `typeface`, `palette`, `rels(Source)`.
- 요소의 적용 값: `shape_properties`, `picture_properties`, `connector_properties`, `group_fill`, `group_effects`, `body_properties`,
  `shape_text`, `paragraph`, `run_properties`, `transform`, `placeholder_transform`. 적용 값과 출처는 `Applied<'a, T>{value, source}`이고,
  검토의 글자 크기 안내(`slideglance_doc::review`)가 출처를 문장으로 표시한다.
- 선의 꺾임(`LineJoin`)은 단계가 정하지 않으면 둥근 꺾임(`PRESENTATION_DRAWING_DEFAULTS`)이다. PowerPoint의 PDF 내보내기가 그렇게 그린다.
- 텍스트: `slideglance_text::applied`의 `shape_text_body`, `cell_text_body`, `bare_shape_text_body`(본문이 없는 도형에 첫 글자를 쓸 때의
  빈 본문)는 개체 틀 상속으로 본문의 상속 사슬(`Scope::shape_text`, `cell_text`)과 본문 속성(`body_properties`)을 구하고,
  `typecore_text::applied::text_body`로 텍스트 모델을 채운다. 문자 체계별 글꼴(`script_fonts`)은 `Theme`만 읽는다. 텍스트 채우기
  (`body_paint`)는 사슬과 팔레트를, 런 속성과 글머리 기호는 그림 글머리 기호와 링크가 있는 파트의 관계, 덱의 파일, 링크의 해석을
  `DeckText`(`TextSources`의 구현)로 읽는다.
- 렌더는 빌드 단위 하나를 그릴 때 그 단위의 팔레트를 한 번 구하고(`Renderer::palette`), 요소마다 `Part{scope, key, rels, is_slide}`로 상속을
  찾는다. 차트 그리기는 차트 틀의 위치만 상속으로 찾고, 데이터 읽기(`chart::read(&Theme, …)`), 팔레트, 글꼴, 서식은 그 슬라이드의
  `Theme`으로 읽는다.

**TypePages.** DOCX의 테마는 문서에 하나(`word/theme/theme1.xml`)이고 색 대응은 `w:settings` › `w:clrSchemeMapping`이다. 문서 섹션이나 쪽마다
테마를 바꾸지 않는다. DrawingML 요소(`wps:wsp`, `pic:pic`, 차트, SmartArt 그림)의 `a:style` 참조(`a:fillRef`, `a:lnRef`, `a:effectRef`,
`a:fontRef`)는 그 테마의 서식 구성과 글꼴 구성에서 찾는다. 개체 틀 상속이 없으므로 요소의 상속 단계는 「요소 자신의 속성, 스타일 참조,
묶음 채우기」뿐이다. WordprocessingML 문단과 런의 스타일 상속은 DrawingML 범위가 아니며 TypePages가 해석한다. HWPX에는 DrawingML 테마가
없고, HWPX의 차트는 테마 없이 기본 색 순환을 쓴다.

## 공유 계약

테마 구성은 자료이고 요소의 상속은 동작이다. 이 공유 계약은 둘을 나눈다.

```rust
/// The theme a build unit draws with: the schemes after every override, and the colour map.
#[derive(Debug, Clone, Copy, Default)]
pub struct Theme<'a> {
    pub colors: Option<&'a a::ColorScheme>,
    pub fonts: Option<&'a a::FontScheme>,
    pub formats: Option<&'a a::StyleMatrix>,
    pub color_map: Option<&'a a::ColorMapping>,
}

impl<'a> Theme<'a> {
    /// The palette scheme colours resolve in: the colour scheme through the colour map.
    pub fn palette(&self) -> Result<Palette, ColorError>;
    /// A stated face, a theme token resolved against the font scheme for a run in `lang`.
    pub fn typeface(&self, font: &'a a::TextFont, lang: Option<&str>) -> Option<Typeface<'a>>;
    /// The fill, line and effect styles of the format scheme a style reference names.
    pub fn fill_style(&self, r: &'a a::StyleMatrixReference) -> Option<Themed<'a, Fill<'a>>>;
    pub fn line_style(&self, r: &'a a::StyleMatrixReference) -> Option<&'a a::LineProperties>;
    pub fn effect_style(&self, r: &'a a::StyleMatrixReference) -> Option<Effects<'a>>;
}

/// Where an effective value came from. The shared stages are named; an inherited stage is the
/// product's, named by the build unit or style it was stated in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source<'a> {
    Own,
    ListStyle,
    FontRef,
    Group,
    TableStyle,
    Inherited(Origin<'a>),
    /// A format of the theme of the build unit with this key, through a style reference.
    Theme(&'a str),
    Default(DefaultRule),
}

/// A stage of a product's inheritance: TypeSlides' layout, master, master text styles and
/// presentation default; TypePages' paragraph style and document defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin<'a> {
    /// The stage, as a stable identifier the screens localize; the product names its stages
    /// as constants.
    pub stage: &'static str,
    /// The key of the build unit or style it was stated in; `None` for a stage stated once
    /// per document.
    pub key: Option<&'a str>,
}

/// The values a product takes where no stage states one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawingDefaults {
    /// The join of a line no stage states (TypeSlides: round, as PowerPoint draws it).
    pub line_join: LineJoin,
}

/// What a drawer reads of an element through its product's inheritance. TypeSlides implements
/// it over its slide, layout and master scopes ([`SlideScope`]).
pub trait Inheritance<'a> {
    /// The frame the element is drawn in: its own, else the one a stage gives it.
    fn frame(&self, element: &ElementView<'a>)
        -> Result<Option<Applied<'a, &'a a::Transform2D>>, RenderError>;
    /// The fill, line and effects of a shape, a picture or a connector: its own, then its
    /// style references, then what the product's stages give.
    fn shape(&self, element: &ElementView<'a>) -> Result<AppliedShape<'a>, RenderError>;
    /// Whether the element stands in a placeholder a stage fills.
    fn is_placeholder(&self, element: &ElementView<'a>) -> Result<bool, RenderError>;
    /// The text body properties of a shape.
    fn body(&self, element: &ElementView<'a>) -> Result<AppliedBody<'a>, RenderError>;
    /// Whether a shape is filled with its build unit's background.
    fn uses_background(&self, element: &ElementView<'a>) -> Result<bool, RenderError>;
    /// The theme the build unit draws with.
    fn theme(&self) -> Theme<'a>;
    /// A shape's words as the text model, every property resolved.
    fn text_body(&self, element: &ElementView<'a>) -> Result<Option<TextBody>, RenderError>;
    /// The empty body a shape stating none takes once its first letter is typed.
    fn empty_text_body(&self, element: &ElementView<'a>)
        -> Result<Option<TextBody>, RenderError>;
    /// What paints a shape's runs, paragraph by paragraph.
    fn text_paint(&self, element: &ElementView<'a>)
        -> Result<Option<Vec<ParagraphPaint<'a>>>, RenderError>;
}

/// A presentation's inheritance over one slide, layout or master. It reads only the `p:`
/// element a view was made from, and answers any other with `RenderError::ForeignElement`.
pub struct SlideScope<'a>(pub Scope<'a>);
```

`AppliedShape`, `AppliedLine::applied_join`, `Fill`, `Themed`, `Effects`, `Applied`, `Palette`, `SchemaColor`, `color_ref`, `Typeface`는
DrawingML만 읽는 타입이다. `applied_join`은 단계가 정한 꺾임이 없으면 `DrawingDefaults::line_join`을 쓴다. 차트의 데이터 읽기와 팔레트는
`Theme`을 받는다. 묶음 채우기와 묶음 효과는 묶음의 보기에서 읽는다(`group_fill`, `group_effects`). 렌더가 요소마다 상속을 찾는 값은
빌드 단위가 주는 `Inheritance`와 그 빌드 단위의 `Palette`다. 도형의 글자와 그 칠은 `text_body`, `empty_text_body`, `text_paint`로
읽고, 자동 맞춤을 계산하는 `TextLeaf`는 적용된 도형 속성에서 만든다(`TextLeaf::of_applied`). 단계가 없는 제품의 상속(자기 속성, 스타일 참조, 묶음)은 그 제품이 이 트레이트로
구현한다.

TypeSlides는 `Scope`를 감싼 `SlideScope`로 `Inheritance`를 구현한다. `SlideScope`는 보기의 `product`에서 `p:` 요소를 꺼내 개체 틀과
상속을 찾는다. TypeSlides의 상속 단계는 `Origin`으로 다음과 같이 쓰고, 단계 이름은 `slideglance_model::resolve::stage`의 상수다.
`stage::layout`, `stage::master`, `stage::master_text_style`, `stage::presentation_default` 함수가 이 값을 만들고(`Source`는
`typecore-model`에 있으므로 TypeSlides는 그 형식에 고유 구현을 정의하지 않는다), `MasterTextStyle::of_stage`가 텍스트 스타일의
종류를 다시 읽는다. TypeSlides가 단계가 정하지 않은 값에 쓰는 기본값은 `PRESENTATION_DRAWING_DEFAULTS`다.

| TypeSlides의 단계 | `Source` |
| --- | --- |
| 슬라이드 레이아웃의 짝 개체 틀 | `Inherited(Origin{stage: "layout", key: Some(layout)})` |
| 마스터의 짝 개체 틀 | `Inherited(Origin{stage: "master", key: Some(master)})` |
| 마스터의 제목 텍스트 스타일(`p:titleStyle`) | `Inherited(Origin{stage: "master-title-style", key: Some(master)})` |
| 마스터의 본문 텍스트 스타일(`p:bodyStyle`) | `Inherited(Origin{stage: "master-body-style", key: Some(master)})` |
| 마스터의 기타 텍스트 스타일(`p:otherStyle`) | `Inherited(Origin{stage: "master-other-style", key: Some(master)})` |
| 프레젠테이션의 기본 텍스트 스타일 | `Inherited(Origin{stage: "presentation-default", key: None})` |
| 마스터의 테마 | `Theme(master)` |

### 텍스트 본문의 상속 사슬

```rust
// typecore-model
/// One stage of a text body's chain: a list style stated at `Source`, a font reference, or a
/// table style's cell text style.
pub enum Stage<'a> { List(Source<'a>, &'a a::TextListStyle), FontRef(&'a a::FontReference), Cell(&'a a::TableStyleTextStyle) }

impl<'a> TextChain<'a> {
    /// The chain of `stages`, nearest first, read against the font `scheme`, for a body held by
    /// `carrier` in a document that states a default text style or not. The list styles of
    /// the stage `unread_word_breaks` names are not read for `latinLnBrk`.
    pub fn new(stages: Vec<Stage<'a>>, scheme: Option<&'a a::FontScheme>, document_default: bool,
               carrier: Carrier, unread_word_breaks: Option<&'static str>) -> Self;
    pub fn paragraph(&self, paragraph: &'a a::TextParagraph) -> AppliedParagraph<'a>;
    pub fn run_properties(&self, paragraph: &AppliedParagraph<'a>,
                          r_pr: Option<&'a a::TextCharacterProperties>) -> AppliedRun<'a>;
}

impl<'a> AppliedBody<'a> {
    /// The body properties `stages` state, nearest first, else the schema's defaults.
    pub fn of(stages: &[(Source<'a>, &'a a::TextBodyProperties)]) -> Self;
}

// typecore-text
/// What a text body's document answers about the parts its values were stated in.
pub trait TextSources<'a> {
    fn rels(&self, source: Source<'a>) -> &'a [Relationship];
    fn file(&self, path: &str) -> Option<Arc<[u8]>>;
    fn hyperlink(&self, rels: &'a [Relationship], link: &a::Hyperlink)
        -> Result<Option<Hyperlink>, TextError>;
}

pub fn text_body<'a>(sources: &dyn TextSources<'a>, chain: &TextChain<'a>, body: &'a a::TextBody,
                     body_properties: BodyProperties) -> Result<TextBody, TextError>;
pub fn body_paint<'a>(palette: &Palette, chain: &TextChain<'a>, body: &'a a::TextBody)
    -> Result<Vec<ParagraphPaint<'a>>, ColorError>;
```

단계의 순서와 단계 이름은 제품이 정한다. 사슬은 단계를 가까운 것부터 읽고, 단계가 정하지 않은 값에는 측정한 기본값을 쓴다. 문서가
기본 텍스트 스타일을 두는지(`document_default`)와 본문을 담은 것(`Carrier`)에 따라 기본값이 달라진다. TypeSlides는 마스터의 기타 텍스트
스타일(`stage::MASTER_OTHER_STYLE`)을 `unread_word_breaks`로 준다. PowerPoint는 그 스타일의 `latinLnBrk`로 텍스트 상자의 단어
나눔을 정하지 않는다. 관계 ID가 가리키는 파일과 링크의 이동 대상은 제품이 구현한 `TextSources`로 읽는다. TypeSlides의
`DeckText`는 단계의 파트 관계(`Scope::rels`), 덱의 자산, `ppaction://` 동작과 슬라이드 번호를 읽는다.

## 크레이트 위치

| 항목 | 크레이트 | 이유 |
| --- | --- | --- |
| `Theme`, `Source`, `Origin`, `DrawingDefaults`, `LineJoin`, `Applied`, `AppliedShape`, `Palette` | `typecore-model` | DrawingML 타입만 읽는다 |
| 차트 텍스트, 문자 체계별 글꼴 | `typecore-text` | `Theme`만 읽는다 |
| `TextChain`, `Stage`, `Carrier`, `AppliedParagraph`, `AppliedRun`, `RunFill`, `AppliedBody` | `typecore-model` | DrawingML 타입만 읽고, 단계의 순서는 제품이 정한다 |
| 텍스트 채우기, 런 속성, 글머리 기호(`applied`: `text_body`, `body_paint`, `TextSources`, `TextError`) | `typecore-text` | 본문의 상속 사슬과, 제품이 `TextSources`로 주는 관계, 파일, 링크를 읽는다 |
| 사슬을 만드는 함수(`Scope::shape_text`, `cell_text`, `body_properties`), `DeckText`, 도형과 셀의 진입점(`shape_text_body`, `cell_text_body`, `shape_text_paint`, `cell_text_paint`), `deck_kinsoku` | `typeslides-model`, `typeslides-text` | 개체 틀 상속과 `p:` 요소를 읽는다 |
| 차트 그리기의 환경(`chart::Env`) | `typecore-render` | 슬라이드의 `Theme`을 담고, 차트 틀의 위치만 상속으로 찾는다 |
| 단계 이름(`stage`), `PRESENTATION_DRAWING_DEFAULTS` | `typeslides-model` | 프레젠테이션의 상속 단계와 기본값이다 |
| `Inheritance` | `typecore-render` | 답이 렌더의 오류(`RenderError`)이고 그리는 쪽만 읽는다 |
| `SlideScope`의 `Inheritance` | `typeslides-render` | `p:` 요소와 개체 틀 상속(`Scope`)을 읽는다 |

## 택하지 않은 설계

테마 조회와 상속을 트레이트 하나(`ThemeScope`)의 메서드로 두는 설계는 그리는 쪽이 `&dyn ThemeScope` 하나만 받지만, 테마가 없는 제품도 색
구성 조회를 구현해야 하고, 팔레트를 요소마다 구할지 빌드 단위마다 한 번 구할지가 제품의 구현에 달린다. 이 공유 계약은 테마 구성을 자료
(`Theme`)로 두어 팔레트를 빌드 단위마다 한 번 계산하고, 테마가 없는 제품은 `Theme::default()`를 쓰고, 상속이 없는 제품은 자기 속성과 스타일 참조만 읽는 `Inheritance`를 구현한다.

## 편집 하나의 비용

- 요소 하나의 서식 편집: 그 요소가 있는 빌드 단위 하나를 다시 그린다. 팔레트는 빌드 단위마다 한 번, 상속 조회는 요소마다 단계 수만큼
  한다. `Theme`은 차트 하나와 텍스트 본문 하나마다 만들고, 각 구성과 색 대응을 슬라이드의 재정의, 슬라이드 레이아웃의 재정의, 마스터
  순서로 찾는 상수 비용이다. 런마다 만들지 않으며, 덱의 크기에 따라 늘어나는 일을 더하지 않는다.
- 테마의 편집: 그 테마를 쓰는 모든 빌드 단위를 다시 그린다(계획 09 「여러 슬라이드에 미치는 편집」의 「테마, 테마 변형, 슬라이드 크기」 행).
  TypePages에서 테마의 편집은 모든 스토리를 다시 그린다.

## 차분 시험

- 공유 계약의 구현은 출력을 바꾸지 않는다. 기능 덱의 모든 요소에 대해 `Scope`의 메서드가 주는 적용 값과 출처가 `Inheritance`가 주는 값과 같고
  (출처는 위 표로 맞춰 비교한다), 모든 슬라이드의 그리기 목록 해시가 같다.
- 증분과 전체: 테마 색 하나를 바꾼 편집 뒤 증분 빌드와 전체 빌드의 그리기 목록이 모든 빌드 단위에서 같다.

## 범위 밖

- 표 스타일(`table_style_of`, `table_cell`, `cell_edge`, `cell_fill`, `table_background`): DrawingML 표는 DOCX 본문과 HWPX에 쓰이지 않는다.
  표 그리기와 표의 행 높이 계산은 TypeSlides에 남는다.
- 배경(`background`, `background_bw_mode`, `shows_master_shapes`): 슬라이드 배경이다. Word의 쪽 배경(`w:background`)은 DrawingML 배경이 아니다.
- 개체 틀과 마스터 텍스트 스타일(`layout_placeholders`, `unpaired_placeholders`, 짝 찾기): TypeSlides의 `Inheritance` 구현 안에 있다.
- WordprocessingML 스타일 상속: TypePages의 것이다.
