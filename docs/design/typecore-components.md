# 공유 계약 5: 구조 컴포넌트와 컴포넌트 패키지

구조 컴포넌트 계약은 제품이 공유 컴포넌트 기계 장치에 더하는 것을 정한다: 구조 컴포넌트, 자식을 묶는 규칙, 컴포넌트 패키지의 이름, 제품
스키마의 대응 표, 제품이 더하는 진단 코드. 컴포넌트와 props의 정의 방식, 원문 변환, 출처, 평가, 진단 기록, 작성 지원 질의, 언어 서버는
TypeCORE의 것이고, 무엇을 컴포넌트로 받는지는 제품이 정한다. 컴포넌트와 props는 [components.md](components.md), 컴포넌트 계약과 디자인은
[component-model.md](component-model.md), 진단 코드의 목록은 [agent-authoring.md](agent-authoring.md) 「코드 목록」, 공유 범위는
[typecore.md](typecore.md)가 정한다.

## TypeSlides와 TypePages의 요구

**TypeSlides.**

- 프레젠테이션의 등록은 `slideglance_registry::PRESENTATION_COMPONENTS`(`ProductComponents`)다. `Registry::new(&PRESENTATION_COMPONENTS)`는
  그 등록의 `bindings`(`slideglance_model::schema::bindings()`)의 모든 행에서 컴포넌트를 만들고 구조 컴포넌트와 자식 묶기 표를 등록에서
  읽으며, `Registry::shared()`는 프로세스에 하나인 정적 값이다. 패키지 이름과 생성 타입의 이름도 이 등록에서 읽는다.
- 구조 컴포넌트(`PRESENTATION_COMPONENTS.structure`, 기록 `meta::structure::RECORDS`, 라이브러리 컴포넌트는 `library_records`): `Presentation`, `Master`, `Layout`, `Slide`, `Notes`, `NotesMaster`, `HandoutMaster`, `Theme`,
  `ThemeOverride`, `Section`, `Chart`, `ExtendedChart`, `SmartArt`, `Diagram`, `AlternateContent`, `Choice`, `Fallback`, `Preserved`,
  `Comment`, `LegacyComment`, `CustomShow`, `Box`.
- 자식 묶기(`CHILD_WRAPS`): `p:CT_Shape`와 `a:CT_TableCell`의 `P`는 `a:CT_TextBody`로, `p:CT_GraphicalObjectFrame`의 `Table`은
  `a:CT_GraphicalObject`로, `a:CT_GraphicalObject`의 `Table`은 `a:CT_GraphicalObjectData`로, `a:CT_Table`의 `TableColumn`은
  `a:CT_TableGrid`로 묶는다. `WRAP_PROPS`, `TEXT_SLOTS`, `RESERVED_NAMES`, `ALIASES`가 함께 있다.
- 진단: `Diagnostic{code, family, severity, source, call_stack, element, prop, message, expected, expected_range, actual, measured, fixes}`.
  `Code`는 kebab-case 문자열 하나를 담은 값이고 그 문자열로 전달한다. `codes!` 매크로가 코드마다 상수(`Code::KeyDuplicate`)와 행
  (`CodeSpec`)을 만들며, 행은 공유 코드 `CORE_CODES`와 프레젠테이션의 코드 `PRESENTATION_CODES`(`PRESENTATION_COMPONENTS.codes`)로
  나뉜다. 프레젠테이션의 코드는 `layout-unknown`, `placeholder-unpaired`, `layout-off-slide`, `plan-slide-missing`,
  `plan-slide-unplanned`, `morph-unpaired`, `deck-types-stale`, `slide-title-missing`, `slide-title-duplicate`, `kit-invalid`다.
  `Registry::code`는 공유 코드와 제품의 코드에서 행을 찾는다. `Code::ALL`의 순서는 설계 표의 순서 그대로다.
- 패키지 이름: `@slideglance/components`(`exports`: `.`, `./primitives/*`, `./preserved`, JSX 런타임)와 `@slideglance/library`. 두 이름은
  `slideglance_author`의 `RUNTIME_SOURCE`, `LIBRARY_SOURCE`, 잉크 편집의 `CONTENT_PART_MODULE`, `PRESERVED_MODULE`, `slideglance-script`의
  모듈 적재, `slideglance-registry`의 선언 생성(생성 타입 `SlideGlanceElements`, `SlideGlanceElement`, `SlideGlanceNode`, `SlideGlanceText`),
  새 덱의 원문(`slideglance_lang::new_deck`), 덱 원문의 모든 `import`에 있다. 코드의 두 이름은 `PRESENTATION_COMPONENTS`의 `package`와
  `library`이고, 그 아래 모듈 이름(`CONTENT_PART_MODULE`, `PRESERVED_MODULE`, 스크립트의 모듈 표, 카탈로그 경로)은 두 이름을 담은
  매크로(`presentation_package!`, `presentation_library!`)에 하위 경로를 이어 만든다.
- 편리 컴포넌트, 라이브러리 컴포넌트의 계약과 디자인, 키트, 계획 파일, 슬라이드 패턴은 슬라이드를 그리는 내용이다.
- 언어 서버의 완성 항목은 슬라이드 레이아웃 아이디와 개체 틀의 `type`, `idx`를 채운다(`slideglance_lsp::PRESENTATION_COMPLETION`,
  서버의 `Options::completion`).

**TypePages.** 구조 컴포넌트는 문서, 문서 섹션, 머리글, 바닥글, 각주, 미주, 메모, 필드, 책갈피, 목차다. 문단(`P`)과 런(`R`)은
WordprocessingML 타입의 컴포넌트다. 표 셀의 문단, 글상자의 문단, 머리글의 문단처럼 제품의 그릇이 자식을 받는 규칙이 있다. 패키지는
`@typepages/components`이고, 한 문서가 TypeSlides와 TypePages의 컴포넌트를 섞어 쓰지 않는다. 진단 코드로 쪽 넘침, 끊긴 상호 참조, 갱신되지 않은 목차,
문서 섹션 설정의 충돌이 있다. 컴포넌트와 props의 정의 방식, 데이터 참조(`data()`), 배치 컴포넌트 `Box`, 문서 변형, 용어집, 일괄 생성,
공용 컴포넌트의 버전 고정은 공유한다.

## 공유 계약

```rust
// typecore-registry

/// What a product registers with the component mechanism.
pub struct ProductComponents {
    /// The package a document imports components from: "@typeslides/components".
    pub package: &'static str,
    /// The package of the product's library contracts and designs, if it has one.
    pub library: Option<&'static str>,
    /// Specifiers a document may import besides these, each resolved to `package` or
    /// `library`.
    pub aliases: &'static [(&'static str, &'static str)],
    /// The product's schema rows, beside the shared DrawingML rows.
    pub bindings: fn() -> Vec<TypeBinding>,
    /// The element types the product adds at the shared extension points.
    pub extensions: &'static ExtensionSet,
    /// The structure components, each with the children it takes, in the order listed.
    pub structure: &'static [Record],
    /// The library components: contracts, designs and expansions.
    pub library_records: &'static [Record],
    /// `(type, child component, wrapping type)`.
    pub child_wraps: &'static [(&'static str, &'static str, &'static str)],
    pub wrap_props: &'static [(&'static str, &'static str, &'static str, &'static str)],
    pub text_slots: &'static [(&'static str, TextSlotSpec)],
    pub reserved_names: &'static [&'static str],
    pub type_aliases: &'static [(&'static str, &'static str)],
    /// The names of the generated element types (`TypeSlidesElements` and the rest), with the
    /// names a document may still write for them.
    pub element_types: ElementTypeNames,
    /// The diagnostic codes the product adds to the shared ones.
    pub codes: &'static [CodeSpec],
    /// Where an element's non-visual name, description and hidden flag are written: the
    /// children of the element types that hold them (`p:nvSpPr` and the other `p:nv…Pr` in
    /// TypeSlides).
    pub non_visual: NonVisualPaths,
}

/// A component the product writes by hand: a structure component or a library component.
/// Its name, summary, guidance, the children it takes (`ChildRule`), its props and layout,
/// the component it expands to, its fixes and related components.
pub struct Record { /* name, tier, category, area, summary, guidance, children, props,
                       layout, expands_to, fixes, related */ }

/// A diagnostic code, as it travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Code(&'static str);

pub struct CodeSpec {
    pub code: Code,
    pub severity: Severity,
    pub family: Family,
    pub type_expressible: bool,
}

impl Registry {
    /// The registry of the shared rows and of `product`'s. A product keeps one in a static.
    pub fn new(product: &'static ProductComponents) -> Self;
    pub fn product(&self) -> &'static ProductComponents;
    pub fn code(&self, text: &str) -> Option<&CodeSpec>;
}

// typecore-lsp

/// The completion items a product offers for a prop (TypeSlides: layout ids, placeholder
/// types).
pub struct ProductCompletion {
    /// The items for the prop value at the asked offset; `None` where the product decides
    /// none, and the shared completion answers.
    pub complete: fn(CompletionContext<'_>) -> Option<Vec<CompletionItem>>,
}
```

공유 코드(`prop-unknown`, `child-not-allowed`, 데이터, 변형, 용어, 라이브러리, 원문의 코드)는 `typecore-registry`의 `CORE_CODES`에 있고,
제품의 코드는 `ProductComponents::codes`에 있다. 두 표에 같은 문자열은 없다. 제품은 자기 등록을 `ProductComponents::check`로 검사하는 시험을 둔다. `check`는 공유 코드와 겹치는
코드, 두 번 등록한 코드, 이름이 같은 컴포넌트, 제품의 패키지를 가리키는 별칭과 패키지가 아닌 곳을 가리키는 별칭을
`RegistrationError`로 알린다. `Family`는 공유 열거형
(`Style`, `Composition`, `Accessibility`, `Terms`, `Plan`, `Data`, `Structure`, `Variants`, `Library`, `Source`)이다. 제품은 자기 코드를
상수(`pub const SLIDE_TITLE_MISSING: Code`)로 두어 이름을 컴파일러로 확인한다.

`typecore-author`의 런타임 지정자 판정, `typecore-script`의 모듈 적재, `typecore-registry`의 선언 생성, 새 문서의 원문은 모두
`ProductComponents`의 `package`, `library`, `aliases`, `element_types`를 읽는다. 패키지는 제품마다 하나이고, 공유 기본 컴포넌트(채우기, 선,
효과, `P`, `R`, `Br`, 차트, SmartArt, `Box`, `data()`)와 제품의 구조 컴포넌트를 함께 내보낸다.

## 이름이 바뀐 패키지를 가져오는 문서

문서는 별칭(`aliases`)에 있는 지정자를 가져와도 빌드된다. 지정자의 하위 경로(`/primitives/*`, `/preserved`, `/jsx-runtime`,
`/jsx-dev-runtime`)도 같은 별칭으로 찾는다. 별칭으로 빌드한 문서에는 `source` 가족의 진단 `import-renamed`(경고) 하나를 남기고, 그 진단의
수정안이 `import`를 새 이름으로 바꾼다. 컴포넌트 업그레이드 명령은 같은 수정안을 문서 전체에 쓴다. 생성 타입의 이름도 같은 방식으로,
선언 파일이 별칭 이름을 새 타입의 별칭으로 선언한다. 별칭은 `aliases`에 행이 있는 동안 받는다. 지정자는
`ProductComponents::resolve_specifier`로 제품의 이름으로 바꾼 뒤 판정하고 적재한다. `import-renamed` 코드는 `aliases`의 첫 행과 함께
등록한다.

## 크레이트 위치

`ProductComponents`, `Record`, `RegistrationError`, `Code`, `CodeSpec`, `CORE_CODES`, `ElementTypeNames`, `NonVisualPaths`는 `typecore-registry`에, 완성
항목의 등록(`ProductCompletion`)은 `typecore-lsp`에 있다. TypeSlides의 표는 `typeslides-registry`, 완성 항목은 `typeslides-lang`에 있다.

## 택하지 않은 설계

- **진단 코드를 공유 열거형과 제품 열거형으로 나누는 설계.** `enum Code<P> { Core(CoreCode), Product(P) }`는 컴파일러가 코드를 검사하지만
  `Diagnostic`이 제품 매개변수를 받게 되어, 진단을 다루는 공유 크레이트(`author`, `script`, `doc`, `lang`, `lsp`, `session`, `panels`)로
  매개변수가 번진다. 이 공유 계약은 코드를 전달되는 모양 그대로(문자열) 두고 표로 등록한다. JSON 스키마, 언어 서버, MCP 응답의 모양은 같다.
- **공유 패키지와 제품 패키지를 나누는 설계.** `@typecore/components`가 공유 기본 컴포넌트와 JSX 런타임을, 제품 패키지가 구조 컴포넌트를
  내보내면 문서가 두 곳에서 가져오고 JSX 런타임의 위치를 정해야 한다. 이 공유 계약은 제품마다 패키지 하나를 두어 작성자와 에이전트가 기억할
  패키지를 하나로 하고, 이전 이름은 별칭 하나로 받는다.

## 편집 하나의 비용

`Registry`는 프로세스마다 한 번 만들고, 코드와 구조 컴포넌트의 조회는 표 조회다. 편집 하나에 더하는 일은 없다. 별칭은 모듈을 변환할 때
지정자 하나마다 표 조회 하나이며, 변환 결과는 원문의 SHA-256으로 보관한다.

## 차분 시험

- 공유 계약의 구현은 출력을 바꾸지 않는다: 생성한 선언 파일(`packages/components/src`)이 패키지와 생성 타입의 이름을 뺀 바이트에서 같고, 기능
  덱과 말뭉치의 진단이 코드 문자열, 심각도, 위치에서 같으며, 커버리지 표의 조인이 같다.
- 별칭: 별칭 지정자를 가져오는 문서와 새 지정자를 가져오는 같은 문서의 빌드 결과가 같고, 앞의 문서에만 `import-renamed`가 있다.
- 증분과 전체: `import` 줄 하나를 고친 편집 뒤 증분 빌드와 전체 빌드가 같다.

## 범위 밖

- 라이브러리 컴포넌트의 계약과 디자인, 키트, 슬라이드 패턴, 편리 컴포넌트, 계획 파일의 내용: TypeSlides의 것이다. 그 형식을 읽는 기계
  장치(계약 파일, 패키지 읽기, 버전 고정)는 TypeCORE에 있다.
- 가져온 PPTX의 재작성, 덱을 TSX로 출력하는 처리: TypeSlides의 것이다.
- WordprocessingML과 OWPML의 컴포넌트 목록: TypePages가 정한다.
