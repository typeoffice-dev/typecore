# 공유 계약 2: 테마 범위

테마 범위 계약은 DrawingML 요소를 그리거나 서식을 읽을 때 색, 글꼴, 서식을 어디에서 찾는지 정한다. 공유 그리기와 서식 모델은 테마의 색
구성, 글꼴 구성, 서식 구성과 요소의 적용 값을 이 공유 계약으로만 읽는다. 어느 빌드 단위의 테마를 쓰는지, 어떤 상속 단계를 지나는지는 제품이
정한다. 공유 범위는 [typecore.md](typecore.md), 요소에서 읽는 값은 [typecore-drawing-element.md](typecore-drawing-element.md)가 정한다.

## TypeSlides와 TypePages의 요구

**TypeSlides.** 상속은 슬라이드, 슬라이드 레이아웃, 마스터, 테마 순서로 간다(`slideglance_model::resolve`). 이 상속을 구현하는 타입은
다음과 같다.

- `Scope<'a>{deck, master, layout, slide}`: `Scope::slide`, `layout`, `master`, `notes`, `notes_master`가 만든다.
- 테마 조회: `font_scheme`, `color_scheme`, `format_scheme`은 슬라이드의 테마 재정의, 슬라이드 레이아웃의 재정의, 마스터의 테마 순서로
  찾는다. `typeface`, `color_map`, `palette`, `rels(Source)`.
- 요소의 적용 값: `shape_properties`, `picture_properties`, `connector_properties`, `group_fill`, `group_effects`, `body_properties`,
  `shape_text`, `paragraph`, `run_properties`, `transform`, `placeholder_transform`. 적용 값과 출처는 `Applied<'a, T>{value, source}`이고,
  편집기의 값 칩(`slideglance_lang::value_source`)이 출처를 표시한다.
- 선의 꺾임(`LineJoin`)은 단계가 정하지 않으면 둥근 꺾임(`UNSTATED_JOIN`)이다. PowerPoint의 PDF 내보내기가 그렇게 그린다.
- 텍스트: `slideglance_text::applied`의 `shape_text_body`, `cell_text_body`, `bare_shape_text_body`(본문이 없는 도형에 첫 글자를 쓸 때의
  빈 본문), `script_fonts`가 개체 틀 상속을 거쳐 텍스트 모델을 채운다. 차트 텍스트, 텍스트 채우기, 런 속성, 글머리 기호(`applied`의
  `chart`, `paint`, `run`, `bullet`)는 테마만 읽는다.
- 렌더는 빌드 단위 하나를 그릴 때 그 단위의 팔레트를 한 번 구하고(`Renderer::palette`), 요소마다 `Part{scope, key, rels, is_slide}`로 상속을
  찾는다. 차트 그리기는 `chart::read(&Scope, …)`, `palette(&Scope, …)`로 테마를 읽는다.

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
    /// The fill, line or effect style of the format scheme a style reference names.
    pub fn format(&self, reference: StyleRef) -> Option<&'a StyleEntry>;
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
    Theme,
    Inherited(Origin<'a>),
    Default(DefaultRule),
}

/// A stage of a product's inheritance: TypeSlides' layout, master, master text style and
/// presentation default; TypePages' paragraph style and document defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin<'a> {
    /// The stage, as a stable identifier the screens localize: "layout", "master",
    /// "master-text-style", "presentation-default", "style", "document-default".
    pub stage: &'static str,
    /// The key of the build unit or style it was stated in.
    pub key: &'a str,
}

/// The values a product takes where no stage states one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawingDefaults {
    /// The join of a line no stage states (TypeSlides: round, as PowerPoint draws it).
    pub line_join: LineJoin,
}

/// What the drawers and the format model read of an element through its product's
/// inheritance. TypeSlides implements it over its slide, layout and master scopes; TypePages
/// over one scope per document.
pub trait Inheritance<'a> {
    fn theme(&self) -> Theme<'a>;
    fn defaults(&self) -> &DrawingDefaults;
    /// The fill, line and effects of the element: its own, then its style references, then
    /// what the product's stages give.
    fn shape(&self, element: &ElementView<'a>) -> AppliedShape<'a>;
    /// The group fill and effects a member takes from its groups, innermost first.
    fn group(&self, ancestors: &[ElementView<'a>]) -> GroupApplied<'a>;
    /// The frame of an element that states none of its own (TypeSlides: its placeholder's).
    fn inherited_frame(&self, element: &ElementView<'a>) -> Option<Applied<'a, &'a a::Transform2D>>;
    /// The element's DrawingML text as the text model, every property resolved: the body it
    /// states, or the empty body it would take once typed into; `None` for an element whose
    /// text is the product's own (a `wps:txbx`).
    fn text(&self, element: &ElementView<'a>) -> Result<Option<TextBody>, TextError>;
    /// The relationships of the build unit a value from `source` was stated in.
    fn rels(&self, source: Source<'a>) -> &'a [Relationship];
}

/// The inheritance of a product with no stages of its own: own properties, style references
/// against `theme`, group fill. TypePages takes it as it is.
pub struct OwnScope<'a> {
    pub theme: Theme<'a>,
    pub defaults: DrawingDefaults,
    pub rels: &'a [Relationship],
}

impl<'a> Inheritance<'a> for OwnScope<'a> { /* own → style references → group */ }
```

`AppliedShape`, `AppliedLine::applied_join`, `Fill`, `Themed`, `Effects`, `Applied`, `Palette`, `SchemaColor`, `color_ref`, `Typeface`는
DrawingML만 읽는 타입이다. `applied_join`은 단계가 정한 꺾임이 없으면 `DrawingDefaults::line_join`을 쓴다. 차트의 데이터 읽기와 팔레트는
`Theme`을 받는다. 렌더가 요소마다 상속을 찾는 값은 `&dyn Inheritance`와 그 빌드 단위의 `Palette`다.

TypeSlides는 `Scope`를 감싼 `SlideScope`로 `Inheritance`를 구현한다. 개체 틀을 찾을 때는 `ElementView::product`에서 `p::Shape`를 꺼내
`p:ph`를 읽는다. TypeSlides의 상속 단계는 `Origin`으로 다음과 같이 쓴다.

| TypeSlides의 단계 | `Source` |
| --- | --- |
| 슬라이드 레이아웃의 짝 개체 틀 | `Inherited(Origin{stage: "layout", key})` |
| 마스터의 짝 개체 틀 | `Inherited(Origin{stage: "master", key})` |
| 마스터의 텍스트 스타일 | `Inherited(Origin{stage: "master-text-style", key})` |
| 프레젠테이션의 기본 텍스트 스타일 | `Inherited(Origin{stage: "presentation-default", key})` |
| 마스터의 테마 | `Theme` |

## 크레이트 위치

| 항목 | 크레이트 | 이유 |
| --- | --- | --- |
| `Theme`, `Source`, `Origin`, `DrawingDefaults`, `LineJoin`, `Applied`, `AppliedShape`, `Palette` | `typecore-model` | DrawingML 타입만 읽는다 |
| 차트 텍스트, 텍스트 채우기, 런 속성, 글머리 기호 | `typecore-text` | `Theme`만 읽는다. `OwnScope::text`가 이 함수로 본문의 목록 스타일과 테마 글꼴을 적용한다 |
| `Inheritance`, `OwnScope` | `typecore-render` | `text`가 `typecore-font`의 텍스트 모델과 `typecore-text`의 오류를 돌려주므로 둘보다 위에 둔다 |
| `SlideScope`의 `Inheritance` | `typeslides-render` | 개체 틀 상속에 `typeslides-text`의 `shape_text_body`, `cell_text_body`, `bare_shape_text_body`를 쓴다 |

## 택하지 않은 설계

테마 조회와 상속을 트레이트 하나(`ThemeScope`)의 메서드로 두는 설계는 그리는 쪽이 `&dyn ThemeScope` 하나만 받지만, 테마가 없는 제품도 색
구성 조회를 구현해야 하고, 팔레트를 요소마다 구할지 빌드 단위마다 한 번 구할지가 제품의 구현에 달린다. 이 공유 계약은 테마 구성을 자료
(`Theme`)로 두어 팔레트를 빌드 단위마다 한 번 계산하고, 테마가 없는 제품은 `Theme::default()`를, 상속이 없는 제품은 `OwnScope`를 쓴다.

## 편집 하나의 비용

- 요소 하나의 서식 편집: 그 요소가 있는 빌드 단위 하나를 다시 그린다. `Theme`과 팔레트는 빌드 단위마다 한 번, 상속 조회는 요소마다 단계
  수만큼 한다. 이 공유 계약은 조회를 더하지 않는다.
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
