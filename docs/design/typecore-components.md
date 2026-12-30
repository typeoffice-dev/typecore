# 공유 계약 5: 구조 컴포넌트와 컴포넌트 패키지

구조 컴포넌트 계약은 제품이 공유 컴포넌트 기계 장치에 더하는 것을 정한다: 구조 컴포넌트, 자식을 묶는 규칙, 컴포넌트 패키지의 이름, 제품
스키마의 대응 표, 제품이 더하는 진단 코드. 컴포넌트와 props의 정의 방식, 원문 변환, 출처, 평가, 진단 기록, 작성 지원 질의, 언어 서버는
TypeCORE의 것이고, 무엇을 컴포넌트로 받는지는 제품이 정한다. 컴포넌트와 props는 [components.md](https://github.com/typeoffice-dev/typeslides-builder/blob/main/docs/design/components.md), 컴포넌트 계약과 디자인은
[component-model.md](https://github.com/typeoffice-dev/typeslides-builder/blob/main/docs/design/component-model.md), 진단 코드의 목록은 [agent-authoring.md](https://github.com/typeoffice-dev/typeslides-builder/blob/main/docs/design/agent-authoring.md) 「코드 목록」, 공유 범위는
[typecore.md](typecore.md)가 정한다.

## TypeSlides와 TypePages의 요구

**TypeSlides.**

- 프레젠테이션의 등록은 `typeslides_registry::PRESENTATION_COMPONENTS`(`ProductComponents`)다. `Registry::new(&PRESENTATION_COMPONENTS)`는
  그 등록의 `bindings`(`typeslides_model::schema::bindings()`)의 모든 행에서 컴포넌트를 만들고 자식 묶기 표를 등록에서, 구조
  컴포넌트를 프레젠테이션의 기록 묶음(`PRESENTATION_RECORDS`)에서 읽으며, `Registry::shared()`는 프로세스에 하나인 정적 값이다. 패키지 이름과 생성 타입의 이름도 이 등록에서 읽는다.
- 구조 컴포넌트(`PRESENTATION_RECORDS.structure`, 라이브러리 컴포넌트는 `PRESENTATION_RECORDS.library`): `Presentation`, `Master`, `Layout`, `Slide`, `Notes`, `NotesMaster`, `HandoutMaster`, `Theme`,
  `ThemeOverride`, `Section`, `Chart`, `ExtendedChart`, `SmartArt`, `Diagram`, `AlternateContent`, `Choice`, `Fallback`, `Preserved`,
  `Comment`, `LegacyComment`, `CustomShow`, `Box`.
- 자식 묶기(`CHILD_WRAPS`): `p:CT_Shape`와 `a:CT_TableCell`의 `P`는 `a:CT_TextBody`로, `p:CT_GraphicalObjectFrame`의 `Table`은
  `a:CT_GraphicalObject`로, `a:CT_GraphicalObject`의 `Table`은 `a:CT_GraphicalObjectData`로, `a:CT_Table`의 `TableColumn`은
  `a:CT_TableGrid`로 묶는다. `WRAP_PROPS`, `TEXT_SLOTS`, `RESERVED_NAMES`, `ALIASES`가 함께 있다.
- 진단: `Diagnostic{code, family, severity, source, call_stack, element, prop, message, expected, expected_range, actual, measured, overflow, fixes}`.
  `Code`는 kebab-case 문자열 하나를 담은 값이고 그 문자열로 전달한다. `codes!` 매크로가 코드마다 상수(`Code::KeyDuplicate`)와 행
  (`CodeSpec`)을 만들며, 행은 공유 코드 `CORE_CODES`와 프레젠테이션의 코드 `PRESENTATION_CODES`(`PRESENTATION_COMPONENTS.codes`)로
  나뉜다. 프레젠테이션의 코드는 `layout-unknown`, `placeholder-unpaired`, `layout-off-slide`, `plan-slide-missing`,
  `plan-slide-unplanned`, `morph-unpaired`, `deck-types-stale`, `slide-title-missing`, `slide-title-duplicate`, `kit-invalid`다.
  `Registry::code`는 공유 코드와 제품의 코드에서 행을 찾는다. `Code::ALL`의 순서는 설계 표의 순서 그대로다.
- 수정안: `Fix{kind, args, title, edits, applicability}`. `kind`는 수정안 종류(`FixKind`)이고 kebab-case 식별자 하나로 전달한다.
  공유 기계 장치가 만드는 종류는 `CORE_FIX_KINDS`이고 문구는 `typecore-registry`의 `strings/<언어>/fixes.ftl`(`fix-<종류>`)에
  둔다. 프레젠테이션이 더하는 종류(`write-component`, `write-deck-types`)는 `typeslides_doc::fix_kinds::PRESENTATION_FIX_KINDS`이고
  문구는 `typeslides-doc`의 `strings/`에 둔다. `args`는 문구의 `{ $이름 }`에 들어갈 원문 값이고, `title`은 종류의 영어 문구에 `args`를
  채운 파생 값으로 `Fix::new`가 만든다. 다른 언어로 보이는 쪽은 `Fix::title_in`으로 문구를 만든다. 생산자마다 시험이
  `kind_problems`로 모든 종류의 문구가 지원 언어마다 있는지 확인한다.
- 빌더가 직접 만드는 문구는 `typecore_model::language::Catalog`의 자원이다. 문구에는 `{ $이름 }`을 쓸 수 있고
  `Catalog::fill`이 값을 채운다. 답이 한 언어의 문장을 담지 않도록, 문구를 돌려주는 훅은 메시지와 그 값(`Said`)을 돌려주고 읽는 쪽이
  보이는 언어로 만든다(`Said::text`). 같은 파일은 Fluent 자원으로도 읽히므로 앱은 같은 문구를 자기 지역화로 보인다(`Catalog::sources`).
- 패키지 이름: `@typeslides/components`(`exports`: `.`, `./primitives/*`, `./preserved`, JSX 런타임)와 `@typeslides/library`. 두 이름은
  `typeslides_author`의 `RUNTIME_SOURCE`, `LIBRARY_SOURCE`, 잉크 편집의 `CONTENT_PART_MODULE`, `PRESERVED_MODULE`, `typeslides-script`의
  모듈 적재, `typeslides-registry`의 선언 생성(생성 타입 `TypeSlidesElements`, `TypeSlidesElement`, `TypeSlidesNode`, `TypeSlidesText`),
  새 덱의 원문(`typeslides_lang::new_deck`), 덱 원문의 모든 `import`에 있다. 코드의 두 이름은 `PRESENTATION_COMPONENTS`의 `package`와
  `library`이고, 그 아래 모듈 이름(`CONTENT_PART_MODULE`, `PRESERVED_MODULE`, 스크립트의 모듈 표, 카탈로그 경로)은 두 이름을 담은
  매크로(`presentation_package!`, `presentation_library!`)에 하위 경로를 이어 만든다.
- 편리 컴포넌트, 라이브러리 컴포넌트의 계약과 디자인, 키트, 계획 파일, 슬라이드 패턴은 슬라이드를 그리는 내용이다.
- 언어 서버의 완성 항목은 슬라이드 레이아웃 아이디와 개체 틀의 `type`, `idx`를 채운다(`typeslides_lsp::PRESENTATION_COMPLETION`,
  제품이 서버에 주는 `LspProduct::completion`).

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
    /// The enumerations the values of those rows are taken from.
    pub tokens: fn() -> Vec<TokenBinding>,
    /// The element types the product adds at the shared extension points.
    pub extensions: &'static ExtensionSet,
    /// The facet tables a value the registry writes is checked against.
    pub facets: &'static FacetTables,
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
    /// What the product writes and reads beyond its bindings: its hooks.
    pub writing: ProductWriting,
    /// The product's rows of the reference tables, beside the shared DrawingML rows.
    pub rel_attributes: &'static [(&'static str, &'static str, RelKind)],
    pub shape_references: &'static [(&'static str, &'static str)],
    /// The attributes the package writer sets.
    pub package_writer_sets: &'static [(&'static str, &'static str)],
    /// The product's build unit (TypeSlides: the slide, referred to as `slide:<key>`).
    pub units: Option<Units>,
}

/// What the writer asks the product when it refuses a child or text.
pub trait ProductQueries {
    fn accepted(&self, name: &str) -> Option<Accepted>;
    fn is_authoring(&self, name: &str) -> bool;
}

/// The answers of a product with no component records and no library: the schema rules.
pub struct SchemaOnly<'r>(pub &'r Registry);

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
    /// A node written as an element, the refusals answered by `queries`.
    pub fn xml_from_node_with(
        &self,
        queries: &dyn ProductQueries,
        ct: &str,
        qname: &str,
        node: &Node,
    ) -> Result<(String, Vec<Relationship>), Vec<Diagnostic>>;
}

// typecore-lsp

/// The completion items a product offers for a prop (TypeSlides: layout ids, placeholder
/// types).
pub struct ProductCompletion<P: LspProduct> {
    /// The items for the prop value at the asked offset; `None` where the product decides
    /// none, and the shared completion answers.
    pub complete: fn(CompletionContext<'_, P>) -> Option<Vec<CompletionItem>>,
}
```

공유 코드(`prop-unknown`, `child-not-allowed`, 데이터, 변형, 용어, 라이브러리, 원문의 코드)는 `typecore-registry`의 `CORE_CODES`에 있고,
제품의 코드는 `ProductComponents::codes`에 있다. 두 표에 같은 문자열은 없다. 제품은 자기 등록을 `ProductComponents::check`로 검사하는 시험을 둔다. `check`는 공유 코드와 겹치는
코드, 두 번 등록한 코드, 제품의 패키지를 가리키는 별칭과 패키지가 아닌 곳을 가리키는 별칭을 `RegistrationError`로 알린다.
TypeSlides의 기록 묶음은 `ProductRecords::check`로 이름이 같은 기록을 알리고, 프레젠테이션의 시험이 두 검사를 함께 호출한다. `Family`는 공유 열거형
(`Style`, `Composition`, `Accessibility`, `Terms`, `Plan`, `Data`, `Structure`, `Variants`, `Library`, `Source`)이다. 제품은 자기 코드를
상수(`pub const SLIDE_TITLE_MISSING: Code`)로 두어 이름을 컴파일러로 확인한다.

`typecore-author`의 런타임 지정자 판정, `typecore-script`의 모듈 적재, `typecore-registry`의 선언 생성, 새 문서의 원문은 모두
`ProductComponents`의 `package`, `library`, `aliases`, `element_types`를 읽는다. 컴포넌트 라이브러리는 `typecore-author`가
`ProductLibrary`로, 함께 컴파일하는 모듈과 변환한 디자인 모듈은 `typecore-script`가 `ProductModules`로 받는다. 패키지는 제품마다 하나이고, 공유 기본 컴포넌트(채우기, 선,
효과, `P`, `R`, `Br`, 차트, SmartArt, `Box`, `data()`)와 제품의 구조 컴포넌트를 함께 내보낸다.

## 이름이 바뀐 패키지를 가져오는 문서

문서는 별칭(`aliases`)에 있는 지정자를 가져와도 빌드된다. 지정자의 하위 경로(`/primitives/*`, `/preserved`, `/jsx-runtime`,
`/jsx-dev-runtime`)도 같은 별칭으로 찾는다. 별칭으로 빌드한 문서에는 `source` 가족의 진단 `import-renamed`(경고) 하나를 남기고, 그 진단의
수정안이 `import`를 새 이름으로 바꾼다. 컴포넌트 업그레이드 명령은 같은 수정안을 문서 전체에 쓴다. 생성 타입의 이름도 같은 방식으로,
선언 파일이 별칭 이름을 새 타입의 별칭으로 선언한다. 별칭은 `aliases`에 행이 있는 동안 받는다. 지정자는
`ProductComponents::resolve_specifier`로 제품의 이름으로 바꾼 뒤 판정하고 적재한다. `import-renamed` 코드는 `aliases`의 첫 행과 함께
등록한다.

## 공유 계약: 레지스트리의 중립 핵심

레지스트리는 두 층이다. 중립 핵심(`typecore_registry::Registry`)은 제품의 등록(`ProductComponents`)에서 컴포넌트 집합을 만들고,
노드 트리를 읽고 쓰고, 진단을 만든다. 제품의 레지스트리(TypeSlides의 `typeslides_registry::Registry`)는 핵심을 감싸고 제품
내용(구조 컴포넌트와 라이브러리 컴포넌트의 기록, 라이브러리 계약과 디자인, 키트, 계획, SmartArt 대응)도 포함한다. 작성 프로필의 린트
규칙은 라이브러리 기록과 `Box` 배치 속성을 읽으므로 TypeSlides에 있다. 핵심은 린트가 쓰는 자료(작성한 숫자의 색인 `AuthoredNumbers`,
프로필 `Profiles`, 코드)만 가진다.

```rust
// typecore-registry
pub struct Registry { /* 제품 등록, 형식 표, 컴포넌트 이름, 요소 이름 */ }

impl Registry {
    pub fn new(product: &'static ProductComponents) -> Self;
    pub fn product(&self) -> &'static ProductComponents;
    // 형식의 컴포넌트 이름, 형식, 읽기, 쓰기(`xml_from_node_with`)
}

// typeslides-registry
pub struct Registry {
    core: typecore_registry::Registry,
    library: contract::Library,
    newest: OnceLock<Pins>,
    convenience_paths: OnceLock<Vec<(&'static str, &'static str, Vec<String>)>>,
}

impl Deref for Registry {
    type Target = typecore_registry::Registry;
}
```

- `Registry::new`를 호출하는 246곳과 `Registry::shared()`를 호출하는 79곳은 그대로 TypeSlides의 레지스트리를 만든다. 핵심만 받는
  함수(읽기, 쓰기, 쓰기 훅)는 `&typecore_registry::Registry`를 받고, TypeSlides의 레지스트리를 넘기면 `Deref`로 핵심이 전달된다.
- `registry.product()`를 읽는 22곳은 핵심의 메서드를 읽는다.
- 제품 파일의 `impl Registry` 블록(라이브러리, 재작성, 선언 생성, 덱 빌드, SmartArt 대응, 편리 컴포넌트 등 스무 파일)은 TypeSlides의
  레지스트리에 그대로 남는다.
- `component_names`, `registered_names`, `xml_from_node`는 TypeSlides의 레지스트리에 있다. 앞의 둘은 구조 컴포넌트와 라이브러리
  컴포넌트를 더하고, `xml_from_node`는 핵심의 `xml_from_node_with`에 자기를 질의로 전달한다.
- 감싸는 레지스트리는 핵심의 메서드 이름을 다시 정의하지 않는다. `self`를 받는 메서드는 `Deref`가 핵심에서 찾으므로 이름이 같으면 핵심의
  것이 가려진다. TypeSlides의 시험(`method_clash`)이 두 크레이트의 `impl Registry` 블록에서 `self`를 받는 메서드 이름을 모으고, 겹치는
  이름이 있으면 실패한다.
- TypePages는 자기 등록(`PAGES_COMPONENTS`)으로 `typecore_registry::Registry::new`를 호출하고, 자기 내용이 있으면 같은 방식으로 감싼다.
- 조회 비용: `Deref`는 인라인되는 필드 접근이고, 컴포넌트와 형식 조회는 지금과 같은 표 조회다. 쓰기와 편집 경로에 더하는 일은 없다.

### 쓰기 단계가 제품에 묻는 규칙

쓰기 단계는 노드를 스키마 형식으로 쓰는 중립 장치이고, 제품의 규칙은 등록의 함수 포인터(`ProductWriting`)로 묻는다.

| 규칙 | 형태 | 편집 경로에서 |
| --- | --- | --- |
| 편리 속성(`conveniences`, `morph`, `expand`, `without_conveniences`) | 표와 함수 포인터 | 쓰는 요소마다 `expand` 한 번 |
| 스케치 윤곽(`sketched_types`, `sketch_requested`, `write_sketch_path`) | 형식 목록과 함수 포인터 | 목록의 형식인 요소마다 한 번 |
| 기하가 없는 요소의 기본값(PowerPoint가 사각형과 선을 그리는 규칙) | 함수 포인터(`authored_defaults`) | 작성한 요소마다 한 번 |
| 대체 내용을 속성 하나로 읽기(`fold_alternate`, 슬라이드 전환) | 함수 포인터 | 가져오기에서 `mc:AlternateContent`마다 한 번 |
| 관계를 만드는 속성(`REL_ATTRIBUTES`)과 같은 파트의 도형을 가리키는 속성(`SHAPE_REFERENCES`) | 스키마 계열마다 표 하나: 공유 표와 등록의 표(`rel_attributes`, `shape_references`) | 참조 속성마다 두 표 조회 |
| 태그 목록(`p:CT_TagsData@r:id`가 가리키는 파트) | 제품 코드: 쓰기 단계는 `part_attributes`에 든 속성의 값을 `write_part` 훅에 전달하고, 훅은 쓰기 단계가 보관하는 제품 파트(`new_parts`)에 목록을 더하고 관계를 돌려준다 | 태그가 있는 요소마다 |
| 빌드 단위(`ProductComponents.units`) | 뿌리 형식(`p:CT_Slide`), 참조 접두사(`slide`), 관계 종류(`SLIDE_RELATIONSHIP`) | 뿌리 노드마다 한 번, 단위를 가리키는 참조마다 |
| 패키지 작성기가 정하는 속성(`package_writer_sets`) | 등록의 표 | 해당 속성마다 |
| 확장 요소, 패싯, 열거(`extensions`, `facets`, `tokens`) | 등록의 표 | 값과 선택 변형마다 표 조회 |
| `Box` 컨테이너(`p:CT_GroupShape`로 쓰는 배치 상자) | 제품 코드 | 상자마다 |

- 훅마다 부르는 때: `expand`는 쓰는 요소마다 한 번, `without_conveniences`는 `expand`가 문제를 돌려줄 때, `sketch_requested`와
  `write_sketch_path`는 `sketched_types`에 든 형식의 요소마다, `authored_defaults`는 작성한 모듈의 요소마다 한 번, `fold_alternate`는
  읽기가 `mc:AlternateContent`를 만날 때마다 호출한다.
- 규칙이 없는 제품은 `ProductWriting::NONE`을 등록한다. 편리 속성이 없어 요소의 속성을 적힌 그대로 쓰고, 스케치 윤곽을 쓰지 않고, 기하가 없는
  요소에 아무것도 더하지 않고, 대체 내용을 적힌 그대로 읽는다.
- 등록 검사(`ProductComponents::check`)는 편리 속성의 형식과 스케치 형식이 제품의 바인딩에 있는지, 한 형식의 편리 속성이 두 번 등록되지
  않았는지, 참조 표와 패키지 작성 표의 행이 바인딩에 있는 형식의 것이고 다른 표와 겹치지 않는지, 파트로 쓰는 속성이 관계를 만드는 속성인지,
  빌드 단위의 뿌리가 바인딩에 있는지 확인한다.

### 거절할 때 제품에 묻는 질의

쓰기 단계는 자식이나 글을 거절할 때만 제품에 묻는다(`ProductQueries`). `child-not-allowed`는 부모가 받는 작성 컴포넌트 가운데 그 자식을
받는 것을, `text-not-allowed`는 부모가 받는 컴포넌트 가운데 글을 담는 것을 나열한다. TypeSlides에서는 질의의 답을 기록과 라이브러리로 정하고,
라이브러리를 바꾼(`using_library`) 레지스트리에서는 바꾼 라이브러리로 정한다. 기록이나 라이브러리가 없는 제품은 핵심의 `SchemaOnly`를 전달한다.

- 이 동적 호출은 거절하는 경로에만 있다. 요소를 쓰는 편집 경로에는 더하는 일이 없다.
- 스케치 윤곽 훅은 핵심만 받으므로 그 안의 쓰기는 `SchemaOnly`로 묻는다. 그 쓰기의 진단은 메시지와 코드만 문자열로 쓰이므로 나열이 출력에
  나타나지 않는다.
- 두 진단의 문구, 필드 순서, 나열 순서는 TypeSlides의 시험(`refusal_lists`)이 바이트 단위로 고정한다.

함수 포인터 호출은 요소 하나에 수 나노초이고, 슬라이드 하나를 다시 쓰는 편집에서 측정한 시간은 기준과 차이가 없다(20/200/400장에서
2.7/3.6/4.3ms, 기준 2.8/3.4/4.4ms).

### 제품 내용으로 남는 모듈

라이브러리(`library`), 키트(`kits`), 계획 파일(`plan`), SmartArt 대응(`smartart_map`)과 이것을 읽는 계약(`contract`), 패키지 읽기
(`package`), 문서 컴포넌트(`deck_components`), 문서 기록(`deck_records`)은 TypeSlides의 내용이다. 이들이 TypeCORE로 옮겨 가려면
라이브러리 파일(계약, 디자인, 양식)과 키트 파일의 형식이 제품의 등록으로 바뀌어야 한다.

## 크레이트 위치

`ProductComponents`, `ProductWriting`, `PartWrite`, `Units`, `RegistrationError`, `ProductQueries`, `SchemaOnly`, `Accepted`, `Code`,
`CodeSpec`, `CORE_CODES`, `ElementTypeNames`, `NonVisualPaths`, 중립 핵심 `Registry`는 `typecore-registry`에, 완성 항목의 등록
(`ProductCompletion`)과 제품이 언어 서버에 주는 것(`LspProduct`)은 `typecore-lsp`에 있다. `typecore-lsp`는 질의와 서버로 나뉜다.
질의는 연결 없이 문서 집합(`Documents`: 파일, 열린 버퍼, 모듈 색인, 마지막 빌드)을 받아 문서 경로와 바이트 범위로 답하는 함수(완성
`completion_at`, 설명 `hover_at`, 수정안 `quick_fixes`)이고, 메시지 루프와 빌드 스레드와 요청 처리기는 기본 feature `server`가 감싼다.
빌드 하나는 `Snapshot`이다. 서버는 빌드 스레드에서, 편집기는 세션의 빌드와 검사 결과에서 만든다. TypeSlides의 표, 기록 묶음(`Record`,
`PRESENTATION_RECORDS`)과 린트는 `typeslides-registry`에 있다. 프레젠테이션의 언어 서버 `typeslides-lsp`에는 `LspProduct`의
구현(`Slides`), 덱 값의 완성 항목(`PRESENTATION_COMPLETION`), 정의 이동과 이름 바꾸기의 질의(`definition_at`, `rename_at`)가 있고, 두 기호
목록의 처리기와 `serve`는 `server` feature에 있다.
`typeslides-lang`은 LSP 타입에 의존하지 않는다.

## 택하지 않은 설계

- **완성 항목과 탐색 처리기를 `typeslides-lang`에 두는 설계.** 완성 항목과 처리기는 `lsp-types`의 타입으로 답하고 서버의 문서 상태를
  읽는다. `typeslides-lang`에 두면 편집기, MCP 서버, CLI의 질의처럼 `typeslides-lang`을 쓰는 모든 크레이트가 LSP 크레이트(`lsp-types`,
  `lsp-server`, `typecore-lsp`)에도 의존하게 된다. 이 공유 계약은 이것들을 프레젠테이션의 언어 서버 크레이트에 두고, 그 크레이트에는
  언어 서버를 실행하는 CLI와 원문 창이 있는 편집기만 의존한다. 편집기는 `server` feature를 끄고 질의만 써서 `lsp-server`에 의존하지
  않는다.

- **진단 코드를 공유 열거형과 제품 열거형으로 나누는 설계.** `enum Code<P> { Core(CoreCode), Product(P) }`는 컴파일러가 코드를 검사하지만
  `Diagnostic`이 제품 매개변수를 받게 되어, 진단을 다루는 공유 크레이트(`author`, `script`, `doc`, `lang`, `lsp`, `session`, `panels`)로
  매개변수가 번진다. 이 공유 계약은 코드를 전달되는 모양 그대로(문자열) 두고 표로 등록한다. JSON 스키마, 언어 서버, MCP 응답의 모양은 같다.
- **공유 패키지와 제품 패키지를 나누는 설계.** `@typecore/components`가 공유 기본 컴포넌트와 JSX 런타임을, 제품 패키지가 구조 컴포넌트를
  내보내면 문서가 두 곳에서 가져오고 JSX 런타임의 위치를 정해야 한다. 이 공유 계약은 제품마다 패키지 하나를 두어 작성자와 에이전트가 기억할
  패키지를 하나로 하고, 이전 이름은 별칭 하나로 받는다.
- **라이브러리를 등록의 트레이트 객체로 두는 설계.** `ProductComponents`가 `&'static dyn ProductLibrary`를 갖고 `Registry` 전체를
  TypeCORE로 옮기면, 제품 파일 스무 곳의 `impl Registry` 블록(라이브러리, 재작성, 선언 생성, 덱 빌드)을 확장 트레이트나 함수로 바꿔야
  한다. 형식과 고유 구현이 다른 크레이트에 있을 수 없기 때문이다. 감싸는 설계는 그 블록을 그대로 두고 핵심만 옮긴다.

- **린트 규칙을 등록의 훅 표로 두는 설계.** 작성 프로필의 린트 규칙은 라이브러리 기록, 라이브러리 호출, `Box` 배치 속성, 편리 속성의
  경로를 읽는다. 이것을 함수 포인터로 물으면 린트 전체가 훅 뒤에 들어가고 공유하는 것이 남지 않는다.
- **거절의 나열을 핵심의 진단에서 빼고 제품이 나중에 더하는 설계.** 진단의 필드와 순서가 바뀌어 출력이 달라진다.
- **기록 어휘를 TypeCORE에 두는 설계.** 기록의 변형(`Accept::ShapeTree`, `Accept::LaidOut`, `Category::Pattern`, `DeckValues::SlideKey`,
  `LayoutProps`)과 예제 경로(`catalog/examples/<name>.tsx`)는 프레젠테이션의 작성 스키마다. 두 번째 제품의 작성 스키마는 그 제품의 것이고,
  제품 사이에 공통된 부분이 보일 때까지 기록의 어느 것도 공유하지 않는다.

## 편집 하나의 비용

`Registry`는 프로세스마다 한 번 만들고, 코드와 구조 컴포넌트의 조회는 표 조회다. 편집 하나에 더하는 일은 없다. 별칭은 모듈을 변환할 때
지정자 하나마다 표 조회 하나이며, 변환 결과는 원문의 SHA-256으로 보관한다.

## 차분 시험

- 공유 계약의 구현은 출력을 바꾸지 않는다: 생성한 선언 파일(`packages/components/src`)이 패키지와 생성 타입의 이름을 뺀 바이트에서 같고, 기능
  덱과 말뭉치의 진단이 코드 문자열, 심각도, 위치에서 같으며, 커버리지 표의 조인이 같다.
- 별칭: 별칭 지정자를 가져오는 문서와 새 지정자를 가져오는 같은 문서의 빌드 결과가 같고, 앞의 문서에만 `import-renamed`가 있다.
- 증분과 전체: `import` 줄 하나를 고친 편집 뒤 증분 빌드와 전체 빌드가 같다.

## 범위 밖

- 라이브러리 컴포넌트의 계약과 디자인, 키트, 슬라이드 패턴, 편리 컴포넌트, 계획 파일의 내용: TypeSlides의 것이다. 그 형식을 읽는
  장치(계약 파일, 패키지 읽기, 버전 고정)도 라이브러리와 키트 파일의 형식이 제품의 등록으로 바뀔 때까지 TypeSlides에 있다.
- 가져온 PPTX의 재작성, 덱을 TSX로 출력하는 처리: TypeSlides의 것이다.
- WordprocessingML과 OWPML의 컴포넌트 목록: TypePages가 정한다.
