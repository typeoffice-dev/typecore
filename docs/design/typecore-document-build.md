# 공유 계약 1: 문서 빌드

문서 빌드 계약은 빌드 결과가 어떤 빌드 단위(build unit)로 이루어지는지, 빌드 단위마다 해시를 어떻게 매기는지, 편집 하나가 무엇을 다시
빌드하는지, 세션이 화면에 전달하는 스냅샷과 사건이 무엇을 담는지 정한다. 빌드 단위의 종류와 이름은 제품이 정하고, 빌드의 기억, 세션,
패널, 캔버스, 편집 명령은 빌드 단위를 키로만 다룬다. 공유 범위와 다른 공유 계약은 [typecore.md](typecore.md)가 정한다.

## TypeSlides와 TypePages의 요구

**TypeSlides.** 빌드 단위는 슬라이드, 슬라이드 레이아웃, 마스터, 노트 페이지다. 각 단위의 키는 출처에서 만든 슬라이드 키와 마스터 · 슬라이드 레이아웃의 키다.
TypeSlides가 이 공유 계약을 구현하는 타입은 다음과 같다.

- TypeSlides의 빌드 결과는 `typecore_doc::Built`이고, 그 모델(`Built::model`)은 덱(`Arc<Deck>`)과 배치 결과(`Arc<LayoutInfo>`)를 담은
  `typeslides_doc::DeckModel`이다. 덱이나 배치 결과를 읽는 함수는 `DeckModel::of(&built)`로 모델을 한 번 꺼내 아래 단계에 전달하고,
  슬라이드나 요소마다 꺼내지 않는다. `typeslides_doc::deck_built`는 덱과 배치 결과로 빌드 결과를 만들고, `with_deck`은 배치 결과를
  그대로 두고 덱만 바꾼다. 슬라이드 해시(슬라이드의 파트, 노트, 메모, 관계한 파트와 파일의 내용으로 만든다)는 `Built::parts`의
  `PartIndex`에 덱 순서로 담긴다. 슬라이드 키가 이전 빌드와 같은 순서이면 순서를 이전 빌드와 공유하고, 해시가 바뀐 64개 묶음만 새로
  만든다.
- `typeslides_doc::Memo`가 보관하는 슬라이드와 마스터의 파트(`typeslides_registry::build_deck_reusing`), 린트 결과, 슬라이드별 배치와
  SmartArt 그림, 마지막 빌드가 읽은 덱 설정은 TypeSlides의 `PartMemo`인 `SlidesMemo`다. 모듈 변환, 평가 엔진, 데이터 파일, 글꼴 면, 문서
  변형의 기억은 `Memo`의 공유 부분이다. 마스터, 확장, 슬라이드 검사, 배치, SmartArt 그림을 만든 수와 가져온 수는 `SlidesMemo::work`
  (`SlidesWork`)가 세고, 읽는 쪽은 `Memo::part_memo::<SlidesMemo>()`로 꺼낸다.
- `typeslides_registry::layout::PartRef{Master, Layout, Slide}`는 빌드 하나 안의 위치이고, `PartId`와 `PartRef`는 TypeSlides가 덱과
  `Sites`로 서로 바꾼다(`typeslides_registry::part_id`, `typeslides_registry::part_at`). 빌드 단위의 종류는 `typeslides_registry::kinds`의 `SLIDE`, `LAYOUT`, `MASTER`다. 슬라이드와 마스터의
  키는 각자의 JSX 키이고(빌드되는 덱에서 겹치지 않는다), 슬라이드 레이아웃의 키는 `kinds::layout_key`로 마스터 키의 바이트 길이, `:`,
  마스터 키, `/`, 레이아웃 키를 잇는다. 키에는 어떤 글자든 올 수 있으므로 구분 글자 대신 길이를 앞에 두며, 서로 다른 (마스터, 레이아웃)
  쌍은 같은 키를 만들지 않고, 이 키를 다시 나누어 읽는 곳은 없다.
- `PartKind`, `PartId`, `PartChanges`는 `typeslides_registry::part`에 있다. TypeSlides의 `PartChanges`가 담는 빌드 단위는 슬라이드
  (`typeslides_doc::SLIDE`)이고, 레이아웃이나 마스터가 바뀌면 그 레이아웃이나 마스터를 상속하는 슬라이드를 담는다.
- 두 빌드가 다른 슬라이드(`typeslides_doc::changes_between`, `drawn_changes_between`)와 빌드의 슬라이드 키 색인(`SlideKeys`), 새로 만든
  슬라이드만 읽는 비교(`Fresh`)는 빌드 옆의 `typeslides_doc::changes`가 정하고, 세션은 그 결과를 보관해 전달한다. 세션의 `Snapshot`,
  `Event`, `BuildState`는 아래의 공유 계약 타입이 된다. 숨긴 슬라이드, 슬라이드 잉크, PPTX
  패키지 이름(`PackageNames`), 연결된 쇼는 TypeSlides가 `Snapshot::product`(`typeslides_session::SlidesSnapshot`)와
  `Event::Product`(`SlidesEvent`)로 전달하고, 읽는 쪽은 다른 제품의 값을 `ForeignProduct` 오류로 거부한다.
- 공용 패널의 `Shown`과 보기 상태(`DeckView`)는 빌드 결과와 `PartChanges`만 읽고, 그리기 예약(`DeckView::end_frame`, `share_build`)과
  캔버스의 그림 보관(`SlideCache::invalidate`, `picture_ahead`)은 빌드 단위의 키로 그림을 무효로 한다.
- 편집 명령은 `Session::edit`, `edit_changes`의 결과를 `PartChanges`로 받고, 요소 상자(`ElementGeometry`)의 `own_part`는 그 요소를 그린 빌드 단위가 원문 빌드 단위인지를 뜻한다.

**TypePages.** 빌드 단위는 스토리다: 문서 섹션 하나의 본문, 머리글과 바닥글 하나, 각주와 미주 하나, 글상자 본문 하나, 메모 하나. 빌드 단위의
순서는 문서 순서이고, 화면의 쪽은 빌드 단위와 1:1이 아니다(쪽 배치는 TypePages가 빌드 결과를 읽어 만든다). 문단 하나의 편집은 스토리
하나를 다시 빌드하고, 문서 섹션 설정이나 스타일의 편집은 여러 빌드 단위에 미친다. 머리글처럼 원문 요소 하나를 여러 쪽에 그리는 빌드
단위가 있다.

## 공유 계약

빌드 단위의 이름은 문자열 키다.

```rust
/// What kind of build unit a product built: "slide", "layout", "master", "notes" in
/// TypeSlides; "body", "header", "footer", "footnote", "endnote", "comment" in TypePages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartKind(pub &'static str);

/// A build unit: its kind and the key provenance gives it. A key is unique within its kind;
/// a product whose unit is named by two keys (a layout by its master's and its own) joins
/// them injectively, the first behind its byte length, and never reads the key back.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartId {
    pub kind: PartKind,
    pub key: Arc<str>,
}

/// The content hash of one built unit: equal hashes mean no element differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PartHash(pub [u8; 32]);

/// The units of a build in document order, with their hashes, shared between builds. A build
/// that adds, removes or reorders no unit shares `order` and `by_key` with the build before it.
#[derive(Debug, Clone, PartialEq)]
pub struct PartIndex {
    order: Arc<[PartId]>,
    hashes: HashRuns,
    by_key: Arc<BTreeMap<PartId, usize>>,
}

impl PartIndex {
    pub fn len(&self) -> usize;
    pub fn get(&self, at: usize) -> Option<&PartId>;
    pub fn position(&self, part: &PartId) -> Option<usize>;
    pub fn hash(&self, part: &PartId) -> Option<PartHash>;
    /// The units of one kind, in document order: the slides, the bodies.
    pub fn of_kind(&self, kind: PartKind) -> impl Iterator<Item = &PartId>;
}

/// The hashes in runs of 64 shared between builds: a build that hashed one unit again copies
/// one run.
#[derive(Debug, Clone, PartialEq)]
pub struct HashRuns(Arc<[Arc<[PartHash]>]>);

/// The model a product built. The shared crates read it only through this trait; the product
/// reads its own type back through `as_any`.
pub trait DocumentModel: Any + Debug {
    fn as_any(&self) -> &dyn Any;
    /// Model equality, for the differential test.
    fn same(&self, other: &dyn DocumentModel) -> bool;
}

/// A model as a build and its readers share it.
pub type SharedModel = Arc<dyn DocumentModel + Send + Sync>;

/// A document built from its files.
#[derive(Debug, Clone)]
pub struct Built {
    pub model: SharedModel,
    pub parts: PartIndex,
    pub diagnostics: Vec<Diagnostic>,
    pub sites: Arc<Sites>,
    pub plan: LayoutPlan,
    pub data_files: Vec<DataFile>,
    pub data_uses: Vec<DataUse>,
    pub modules: Arc<ModuleIndexes>,
}

/// The units a build may have changed, against the build before it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartChanges {
    /// Every unit: a value all units read changed (a theme, a page setup, a master).
    pub all: bool,
    pub parts: BTreeSet<PartId>,
}

/// What a product does inside the memoized build, after evaluation and before drawing. The
/// memo holds it as `Arc<dyn Product>`, so no shared type takes the product as a parameter.
pub trait Product: Send + Sync + 'static {
    /// An empty memo of the product's units (TypeSlides: the slide and master memo and the
    /// layout memo).
    fn new_memo(&self) -> Box<dyn PartMemo + Send>;
    /// Builds the units of `request.evaluated`, taking from `memo` every unit whose nodes and
    /// inherited inputs did not change, and writes the work it did into `work`. It yields
    /// between units.
    fn build<'a>(
        &'a self,
        request: BuildRequest<'a>,
        memo: &'a mut dyn PartMemo,
        work: &'a mut PartWork,
    ) -> LocalBoxFuture<'a, Result<Built, DocError>>;
    /// Holds in `replaced` a share of each part of `was` that `is`, the build of `memo` after
    /// it, does not hold, with what `memo` kept of `was` and `is` took nothing from.
    fn hold_replaced(
        &self,
        memo: &mut dyn PartMemo,
        was: &Built,
        is: &Built,
        replaced: &mut Replaced,
    );
    /// The units whose drawing may differ between two builds: units of a different hash, and
    /// the units that inherit from a changed unit.
    fn changes(&self, old: &Built, new: &Built) -> PartChanges;
    /// Lets the asset store of `built`'s model release what `source` reads again.
    fn release_assets(&self, built: &mut Built, source: &Arc<dyn AssetSource>, budget: usize);
}

/// What the memo hands the product's step of one build.
pub struct BuildRequest<'a> {
    pub evaluated: &'a Evaluated,
    pub files: &'a dyn DocumentFiles,
    pub changed: &'a Changed,
    pub fonts: Option<&'a Arc<AppFonts>>,
    pub faces: &'a mut DocumentFaces,
    /// What the variants and the data references found.
    pub findings: &'a [Diagnostic],
    /// The modules the build was told are unchanged.
    pub unchanged: Option<&'a BTreeSet<String>>,
    /// The units a preview builds with their content.
    pub preview: Option<&'a BTreeSet<usize>>,
    /// The build the units' hashes are taken from.
    pub before: Option<&'a Built>,
    /// The children of the root that differ from the tree `before` was built from, by index,
    /// when they are all that differs.
    pub renewed: Option<&'a [usize]>,
    pub assets: Option<&'a (Arc<dyn AssetSource>, usize)>,
    pub progress: Option<&'a Arc<BuildProgress>>,
}

/// What a product reads of a document's files before its modules are evaluated.
pub trait ProductInputs: Send + Sync + 'static {
    fn author(&self) -> AuthorProduct;
    fn modules(&self) -> &'static dyn ProductModules;
    fn check(&self, files: &dyn DocumentFiles, memo: &mut dyn PartMemo,
        modules_changed: Option<&BTreeSet<String>>) -> Profiles;
    fn overlays(&self, files: &dyn DocumentFiles, memo: &dyn PartMemo,
        selection: &VariantSelection, cache: &mut VariantCache) -> Box<dyn Overlaid>;
    fn link<'t>(&self, files: &dyn DocumentFiles, entry: &str, modules: &mut ModuleSources,
        tags: &dyn Fn(&str) -> Option<&'t BTreeSet<String>>);
    fn records(&self, files: &dyn DocumentFiles) -> [u8; 32];
    fn config_kept(&self, files: &dyn DocumentFiles, memo: &mut dyn PartMemo) -> bool;
    fn kind(&self, path: &str) -> InputKind;
    fn holds_file(&self, built: &Built, path: &str) -> bool;
    fn stand_in(&self, source: &str) -> Option<String>;
    fn units<'n>(&self, root: &'n Node, out: &mut Vec<&'n Node>);
}

/// What a product keeps between builds of its units, behind the memo, with the work only it
/// counts.
pub trait PartMemo: Any {
    /// The units it holds, for the memory bound.
    fn held(&self) -> usize;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    /// The corrected pictures its builds computed and put off.
    fn bakes(&self) -> Option<&Bakes>;
    /// Forgets which units the last build made anew, as a build begins.
    fn begin_build(&mut self);
    /// A file the product's step reads, other than a module, changed.
    fn inputs_changed(&mut self);
    /// A memo of its own that holds what this one holds of its last build, for the builds of a
    /// copy of the document.
    fn fork(&self) -> Box<dyn PartMemo + Send>;
}

/// The work of the product's step, in units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PartWork {
    pub parts_built: u64,
    pub parts_reused: u64,
    pub parts_moved: u64,
    pub parts_compared: u64,
    pub parts_laid_out: u64,
    pub parts_hashed: u64,
}
```

`Memo`는 `Arc<dyn Product>`, `Arc<dyn ProductInputs>`, `Box<dyn PartMemo + Send>`를 갖추고, 모듈 변환, 평가 엔진, 데이터 파일, 글꼴 면
(`DocumentFaces`), 문서 변형(`VariantCache`)의 기억을 보관한다. 설정과 린트 프로필 읽기, 변형 사본, 컴포넌트 기록과 모듈 연결, 미리 보기의
대역 모듈처럼 평가 전에 제품의 개념을 읽는 단계는 `ProductInputs`에 묻는다. 이 단계들이 평가보다 먼저 실행되므로 빌드 단위를 빌드하는
`Product`와 따로 둔다. 바뀐 파일이 제품의 입력에서 무엇인지는 `ProductInputs::kind`(`InputKind`)로 판정하고, 모듈, 글꼴 파일, 변형 파일은
`Memo`가 직접 가린다. `Product::build`는 평가 결과와 함께 빌드에 쓰는 입력 전부를 `BuildRequest`로 받고, 빌드 단위 사이에서 양보하는
`LocalBoxFuture`를 반환한다. 그래서 데스크톱과 웹의 단계 실행이 그대로 유지된다. 편집 하나마다 이 요청과 상자에 담긴 future를 하나씩
할당하고, 이 할당은 문서 크기와 무관하다. 앞선 빌드와 다른 것이 루트의 자식 몇 개뿐이면 `Memo`는 그 자식의 위치를 `renewed`로 넘긴다.
제품은 이 위치로 고친 빌드 단위만 다시 빌드하고 나머지는 하나씩 비교하지 않는다. 그 밖의 입력이 바뀌었으면 `renewed`는 없다.
`PartMemo`의 `bakes`, `begin_build`, `inputs_changed`는 `Memo`가 평가 전에 호출하는 단계다.
보정 그림의 도착 수(`Bakes::landed`)는 같은 입력의 빌드인지 판정하는 데 쓰고, `begin_build`는 빌드를 시작할 때 지난 빌드가 새로 만든 빌드
단위를 지우고, `inputs_changed`는 모듈 아닌 입력 파일이 바뀌었을 때 배치 기억을 버린다. 미리 보기의 대역 기준(`STUB_MIN_BYTES`)은 `Memo`에
있다.

새 빌드가 쓰지 않는 앞선 빌드의 파트는 `Memo`가 `Replaced`(`typecore-registry`)에 보관했다가 나누어 해제한다. 제품은
`Product::hold_replaced`로 자기 모델과 제품 기억에서 그 파트를 넣고, `Memo`는 평가 트리의 요소를 넣는다. 한 묶음은 공유 포인터
하나이고, 다른 곳에서 그 파트를 아직 쓰면 해제하지 않고 남겨 둔다. 앱은 처리할 일이 없는 동안 `Memo::free_replaced(count)`를 호출한다.
빌드는 시작할 때 32개를 해제하고, 보관하는 수는 빌드 단위 수의 16배에 256을 더한 값을 넘지 않는다.

문서의 파일 하나만 바꾼 사본을 문서와 나란히 빌드할 때(데이터 행의 값을 넣어 보는 미리 보기)는 `Memo::fork`로 만든 기억을 쓴다. 이 기억은
문서의 마지막 빌드에서 시작한다. 바뀐 파일을 알려 주면 첫 빌드부터 그 파일을 읽는 빌드 단위만 빌드하고, 나머지 빌드 단위와 변환한 모듈,
글꼴 면, 데이터 파일은 문서의 기억과 공유한다. 평가 엔진은 새로 시작하므로 첫 빌드는 모듈을 모두 한 번 실행한다. 사본을 만드는 비용은 모듈과
빌드 단위의 수에 비례하고, 사본을 열 때 한 번만 든다. 그 뒤 두 기억의 빌드는 서로 영향을 주지 않는다. 빌드 단위의 기억은 제품이
`PartMemo::fork`로 복사하고, 보정 그림은 `Bakes::fork`로 복사한다. 문서가 계산을 미룬 그림은 사본에서도 임시 그림이고, 문서가 계산을 마치면 사본의 다음
빌드가 그 결과를 가져온다.

글꼴 해석 체인은 `typecore_doc::text_resolver(source, files, app, faces, report)`가 만든다. 순서는 문서 폴더의 `fonts/` 글꼴, 문서
패키지에 포함된 글꼴, 앱 글꼴 세트다. 같은 이름의 글꼴이 둘이면 뒤의 것을 쓰므로 포함된 글꼴이 폴더의 글꼴보다 우선한다. 패키지의 어느 파트가
포함된 글꼴인지와 파트 바이트에서 글꼴 파일을 꺼내는 규칙은 제품이 `EmbeddedSource::embedded(&mut DocumentFaces) -> Embedded`로 답한다(TypeSlides:
`p:embeddedFontLst`와 Embedded OpenType 컨테이너, `DeckEmbedded`). `DocumentFaces`는 파트마다 한 번만 읽어 여러 서체 이름이 함께 쓰고, 꺼낸 글꼴
파일은 합쳐 256 MiB, 등록하는 글꼴 면은 4,096개까지만 읽는다. 넘는 글꼴은 `UnreadReason::TooLarge`로 알린다. 파트를 푸는 데 든 일(만든 바이트와
글리프를 확인한 단계)도 세어, 8로 나눈 값이 글꼴 파일의 길이보다 크면 그 값을 길이로 친다. 글꼴을 얻지 못한 파트도 같다. 글꼴 하나는 파일 크기에 비해 지나치게
많은 일을 시키지 않는지 `typecore_font::bounds::within_bounds`로 한 번 확인한 뒤에만 쓴다. 체인을 만들지 못한 이유는 `ChainError::{Faces(String), App(AppFontError)}`이고,
제품 오류는 이 값에서 변환하며 문구를 그대로 둔다. 체인은 빌드마다 한 번 만들고 편집 하나에 일을 더하지 않는다.

문서 변형의 설정과 변형 파일 읽기, 모듈 사본 만들기(`variants::apply`, `Applied`와 그 `Overlaid` 구현), 변형 보고는 `typecore-doc`에
있다. 제품은 `ProductVariants` 표로 설정 파일의 경로, 모듈을 색인하는 컴포넌트, 번역 문장을 감싸는 런 컴포넌트와 그 가져오기 이름, 크기
값이 요소의 위치와 크기를 정하는 속성, 선택을 평가 트리에 적용하는 함수(`select`)를 준다. 크기 축의 옵션은 제품이 정하는 쪽 설정이다. 설정은
제품의 옵션 타입을 받는 `VariantSettings<S>`(`S: PageSetting`, 아이디 · 이름 · 읽기 오류만 공유한다)이고, 그 옵션을 고른 선택을 트리에 적용하는
일은 `select`가 한다. 타입 매개변수는 변형 모듈과 설정, 제품 안에만 있다. 세션, 패널, 뷰어와 작성 지원 질의는 축마다 옵션의 아이디와 이름만 담은
`VariantChoices`(`VariantSettings::choices()`)를 받고, 세션은 설정이 바뀔 때만 이것을 새로 만들고, 같으면 이전 `Arc`를 그대로 쓴다. `ProductInputs::overlays`는 제품의 `PartMemo`가 보관한 설정의 `variants`로 공유 `apply`를 호출한다. 표는 정적이고
`apply`는 `Memo`가 이미 읽은 설정을 빌려 읽으므로 편집 하나에 더하는 일은 없다.
빌드 단위의 기억은 `PartMemo`가 보관하고, 제품은 `Memo::part_memo::<T>()`로 자기 타입을 다시 읽는다(`as_any`). `Memo`는 이 기억을 `Send`인
트레이트 객체로 보관하므로 첫 빌드를 하는 스레드에서 문서를 여는 스레드로, 사본의 빌드는 그 빌드를 맡은 스레드로 옮길 수 있다. `Work`의 빌드 단위 항목은
`PartWork`이고, `masters_built`처럼 제품에만 뜻이 있는 항목은 제품의 `PartMemo`가 센다. 제품의 오류(TypeSlides의 배치, PPTX 조립, 쓰기, 읽기, 분해, 병합, 클립보드 오류)는
`DocError::Product(Arc<dyn ProductError>)`로 전달한다. `ProductError`는 `Error + Send + Sync + 'static`에 오류를 진단으로 답하는
`diagnostics`(기본은 빈 목록), 원래 타입으로 다시 읽는 `as_any`, 같은 입력의 빌드가 다시 같은 오류로 실패하는지 판정하는 `kept`(기본은
거짓)를 더한다. `Memo`는 모델 오류와 `kept`가 참인 제품 오류를 마지막 빌드 결과로 보관하고, 같은 입력의 빌드에 그 오류를 다시
반환한다. 오류를 공유해야 하므로 `Box`가 아닌 `Arc`로 담는다. TypeSlides에서는 배치 실패(`DeckError::Layout`)가 `kept`다. `DocError::diagnostics`는 제품의 오류에 그 답을 묻는다.
TypeSlides는 PPTX 조립이 거부한 이유를 진단 코드로 나타내고(`KeyDuplicate`, `LayoutUnknown` 등), 빌드 오류를 진단으로 읽는 곳은 이
코드를 받는다. `Box<dyn Error + Send + Sync>`만으로는 이 답을 물을 수 없다. 제품은 `DocError::product::<E>()`로 자기 오류를 다시 읽고,
TypeSlides의 오류 타입은 `typeslides_doc::DeckError`다.

제품의 모델 전체를 담는 타입이 구현하는 트레이트(`DocumentModel`, `PartMemo`, `ProductChecks`, `PageSource`)에는 `Send`와 `Sync`를 상위
트레이트로 적지 않고, 스레드 사이에 옮기는 트레이트 객체의 타입에 적는다(`Box<dyn PartMemo + Send>`). 상위 트레이트로 적으면 컴파일러가
구현 타입의 메서드 표를 만들 때 항목마다 이 조건을 다시 증명하고, 증명할 때마다 모델에 든 스키마 타입을 모두 검사한다.

`Sites`는 빌드 단위의 `PartId`와 빌드 안의 위치를 서로 바꾼다. 요소 상자의 `own_part: bool`은 「이 그림을 낸 빌드 단위가 이 요소의 원문 빌드 단위인가」를
뜻한다. TypeSlides에서 레이아웃과 마스터의 도형이 슬라이드에 그려질 때, TypePages에서 머리글이 쪽마다 그려질 때 거짓이다.

`LayoutPlan`과 `PartPlan`은 `typecore-registry`의 `layout`에 있다. `PartPlan.part`는 빌드 단위의 `PartId`이고, `Box`가 틀을 받는
영역(`areas`)은 제품이 정한 값을 담는 `PlanArea`다. `PlanArea`는 `Arc<dyn AreaValue>`이고, `AreaValue`는 `Any + Send + Sync`에 같은
타입의 값과 같은지 보는 `same`과 원래 타입으로 다시 읽는 `as_any`를 더한다. 같음을 비교할 수 있는 타입은 모두 `AreaValue`다. 증분
빌드와 전체 빌드를 비교하는 시험과 배치 기억이 계획을 값으로 비교하므로, 영역도 값으로 비교할 수 있어야 한다. TypeSlides의 영역은
슬라이드 레이아웃의 개체 틀(`typeslides_registry::layout::Area`, 종류와 번호)이고, 배치는 다른 타입의 영역을 받으면 실패로
처리한다. 계획은 마스터, 슬라이드 레이아웃, 슬라이드 순서로 놓이고, 계획마다 덱 안의 위치(`PartRef`)는 TypeSlides의 빌드
결과(`typeslides_registry::Built::plan_parts`)가 같은 순서로 담는다.

`LayoutPlan::part(order, kind, key)`는 빌드 단위의 계획을 그 단위의 `PartOrder` 위치로 찾는다. 빌드 단위의 계획은 다른 파트의
계획 뒤에 `order` 순서로 놓이므로, 계획을 하나씩 비교하지 않고 위치로 이진 탐색한다. 계획이 없는 빌드 단위가 있어 계획 목록 안의
순번과 단위의 위치가 같지는 않다. `order`에 없는 파트(TypeSlides의 마스터와 슬라이드 레이아웃)의 계획은 이 조회로 찾지 않는다.

세션의 값:

```rust
pub enum BuildState {
    Built { parts: usize },
    Building { done: usize, total: usize },
    Failed,
    Stale,
}

/// `P` is the app's problem sentence type (`Snapshot<Message>`); it is not a product.
pub struct Snapshot<P> {
    /// Where the elements of the last build that succeeded were written.
    pub sites: Option<Arc<Sites>>,
    pub problem: Option<P>,
    pub drawn_changes: PartChanges,
    pub changes: PartChanges,
    pub build: BuildState,
    /// What the product adds to a snapshot (TypeSlides: `PackageNames`, the slide ink state).
    pub product: Option<Arc<dyn Any + Send + Sync>>,
    // writer, source, fonts, font_files, linked, unread_faces, folder_faces, placed,
    // variants, variant
}

pub enum Event<P> {
    Opened(Result<Snapshot<P>, OpenError>),
    Built(Snapshot<P>),
    Waiting,
    Failed(SessionError),
    Variant(VariantSelection),
    /// The job asked with `id` ran: what it returned, and what the session holds after it.
    Done { id: RequestId, result: Result<(), SessionError>, after: After },
    /// What the product's own jobs report (TypeSlides: hidden slides, ink, unsaved ink, a
    /// dropped signature, an unverified package).
    Product(Box<dyn Any + Send>),
}
```

스냅샷은 빌드 결과(`Built`)를 담지 않는다. 빌드마다 복제하면 진단과 데이터까지 복사하므로 편집 한 번에 드는 일이 문서 크기에 비례해 는다. 그래서 스냅샷은 그 빌드의 사이트(`Arc<Sites>`)와 제품이 만든 부분(`product`: TypeSlides는 덱과 슬라이드 키)을 담는다.

TypeSlides의 숨긴 슬라이드 설정과 슬라이드 잉크 쓰기는 `SessionThread::run(id, Job)`으로 보내는 작업이고, 세션은 그 결과를
`Event::Product`로 보고한다.

작업의 응답 `Done`은 작업이 끝난 뒤의 세션 상태 `After`를 담는다. 세션 스레드는 작업 전후의 빌드 번호(`Session::build_number`)를
비교해 세션이 빌드했는지(`Ran::Built`, `Ran::Nothing`)를 판정하고, 실행 취소 기록(`HistoryMark`)과 파일 변경 위치(`FilesMark`)를
함께 읽는다. 빌드했으면 작업의 성공 여부와 관계없이 그 빌드의 스냅샷(`Event::Built`)을 한 번 보내고, 빌드하지 않았으면 보내지
않는다. 작업 중의 빌드 진행은 스레드가 쥔 `BuildProgress`에 기록되므로(`Session::follow_builds`), 첫 빌드와 같은
`SessionThread::build_state`로 읽는다.

세션은 파일을 바꾼 읽기 전용 빌드를 만든다. 바꾸는 파일은 모듈 하나이고, 아직 하지 않은 편집의 결과를 보일 때는 그 편집이 함께 쓰는 파일도 바꾼다.

```rust
impl Session {
    /// A preview of the session's files with the module at `module_path` holding `text`, built
    /// in the variant `selection`.
    pub fn preview_row(&self, module_path: &str, text: Vec<u8>, selection: VariantSelection)
        -> Result<PreviewBuild, DocError>;
    /// The same with its first build left to make, in steps or on another thread.
    pub fn preview_row_unbuilt(&self, module_path: &str, text: Vec<u8>,
        selection: VariantSelection) -> PreviewBuild;
    /// A preview with each of `files` in the place of the one at its path, or with no file
    /// there where it has no bytes; its first build is left to make.
    pub fn preview_files(&self, files: BTreeMap<String, Option<Vec<u8>>>,
        selection: VariantSelection) -> PreviewBuild;
}

impl PreviewBuild {
    /// Shows `text` in the module's place over the files `live` holds now: one build of what
    /// changed since the last one.
    pub fn show(&mut self, live: &Session, text: Vec<u8>) -> Result<(), &DocError>;
    /// The two halves of `show`: what changed taken with nothing built, and the build in steps.
    pub fn set(&mut self, live: &Session, text: Vec<u8>);
    /// `set` with more files replaced, by path: what a change that writes more than the module
    /// leaves. A file replaced before and not in `others` is the one `live` holds again.
    pub fn set_with(&mut self, live: &Session, text: Vec<u8>, others: BTreeMap<String, Vec<u8>>);
    pub async fn build(&mut self) -> Result<(), &DocError>;
    /// `set` for an owner whose text of the module stands: the other files `live` changed.
    pub fn follow(&mut self, live: &Session);
    /// Where the files of `live` stood when the preview last took them.
    pub fn files_mark(&self) -> FilesMark;
    /// The preview with its first build made.
    pub async fn built(self) -> Result<PreviewBuild, DocError>;
    /// Whether `live` changed since the preview followed it: its files, or its build.
    pub fn is_stale(&self, live: &Session) -> bool;
    pub fn snapshot<P>(&mut self, describe: fn(&DocError) -> P) -> Snapshot<P>;
    /// The preview's own session: to read, and to plan an edit on what is shown.
    pub fn session(&self) -> &Session;
    pub fn session_mut(&mut self) -> &mut Session;
}
```

`PreviewBuild` 안에는 보기 전용 세션이 하나 있다. 그래서 창은 문서와 같은 `Snapshot`을 받아 문서와 같은 캔버스와 목록으로 그린다. 첫 스냅샷의
`drawn_changes`는 문서의 빌드와 다른 빌드 단위이고, 다음부터는 앞 미리 보기와 다른 빌드 단위다. 미리 보기는 세션의 파일, 실행 취소 기록, 빌드를
바꾸지 않는다. 미리 보기가 열린 동안의 편집은 문서만 빌드한다. 미리 보기는 세션의 파일 변경 기록과 빌드 번호로 뒤처졌는지 판정하고, 다시 보일 때 그동안
바뀐 파일을 가져와 한 번 빌드한다. 모듈 원문은 `files_mark` 뒤에 그 모듈이 바뀌었을 때만 호출자가 다시 만들어 `set`으로 넘기고, 아니면 `follow`로 나머지
파일만 가져온다. 파일이 바뀌지 않은 세션의 빌드(계산을 마친 보정 그림, 받은 글꼴 면) 뒤에도 한 번 빌드한다. 파일은 세션과 같은 저장소를
쓰고 바꾼 파일의 원문만 한 벌 더 보관하며, 미리 보기를 닫으면 모두 해제한다.

문서의 이전 버전을 문서와 나란히 보일 때는 `preview_files`에 두 빌드에서 다른 파일을 모두 넘긴다. 내용이 없는 항목은 그 경로에 파일이 없다는
뜻이다. 문서 폴더에는 같은 경로에 다른 내용이 있으므로, 넘긴 파일의 내용은 저장소 예산과 관계없이 미리 보기를 닫을 때까지
보관한다(`Assets::insert_held`).

세션은 파일에 남는 변경마다 기록자(`Recorder`)를 호출한다. 기록자는 세션의 소유자가 `Session::set_recorder`로 하나를 등록하며, 적용한
변경과 그 변경을 되돌리는 변경, 변경을 만든 단계(`Step`: 편집, 입력한 글자, 실행 취소, 다시 실행, 쓰지 못해 폴더의 내용으로 되돌린
파일)를 `Applied`로 빌려 읽는다. 검사에서 거부된 에이전트 편집, 폴더에 쓰지 못한 편집, 끌기를 놓기 전의 값은 파일에 남지 않으므로
기록자를 호출하지 않는다. `Session::suppose`로 파일에 쓰지 않고 빌드에만 넣은 변경도 호출하지 않으며, 그 위에서 편집하면 두 변경을 한 단계로
알린다. `Session::recorder_mut`는 기록자와 함께 그런 변경을 뺀 파일(`MadeFiles`)을 준다. 보기 전용 세션은 기록자를 받지 않는다. 편집 한 번에 더하는 일은 그 변경의 크기에 비례하고, 기록자가 없으면
아무것도 만들지 않는다.

제품이 자기 폴더(`DocumentFolder::document_dir`)에 두는 파일은 문서의 파일이 아니다. 데스크톱에서는 `typecore-doc`의
`append_deck_file`, `list_deck_files`, `move_deck_entry`로, 브라우저에서는 `BrowserFolder`의 `read_own`, `write_own`, `append_own`,
`remove_own`, `list_own`, `move_own`으로 다룬다. 문서 폴더 밖을 가리키는 링크는 문서의 파일과 같은 규칙으로 거부한다. 브라우저 폴더의
감시는 문서 파일의 수정 시각과 크기만 비교하므로, 제품의 파일을 써도 다른 프로그램의 변경으로 처리하지 않는다.

빌드한 문서의 검사(`typecore-lang`의 `Checker`)도 나누어 실행할 수 있다. 빌드 단위를 읽는 제품의 검사 단계(`CheckSource::begin`,
`ProductCheck::terms`)는 future를 돌려주고, 이 future는 빌드 단위를 읽는 사이마다 `Pending`을 돌려주어 다음 단계를 언제 실행할지
호출자가 정하게 한다(`typecore-registry`의 `steps`). 한 번에 읽는 빌드 단위의 수는 호출자가 `Pace`로 정한다. `Checker::check`는 `Checker::check_stepping`을 `Pace::Whole`로
끝까지 실행하므로 두 검사의 결과와 일의 양이 같다. 스레드가 없는 호출자(브라우저)는 프레임마다 정한 시간만큼 단계를 실행하고,
스레드가 있는 호출자는 한 번의 호출로 실행한다. 호출자는 어느 단계에서든 검사를 그만둘 수 있다(`steps::until`). 제품은 그때까지 읽은
빌드 단위를 보관해 다음 검사가 나머지만 읽게 하고, 파일이 바뀌어 버릴 것(파일 다이제스트, 문서 글꼴, 제품의 측정)은 첫 단계가 끝나기 전에
모두 버린다.

## 크레이트 위치

| 항목 | 크레이트 | 이유 |
| --- | --- | --- |
| `PartKind`, `PartId`, `PartHash`, `HashRuns`, `PartOrder`, `PartIndex`, `PartChanges` | `typecore-registry` | `Sites`와 렌더의 요소 상자가 빌드 단위를 키로 쓰므로 둘보다 아래에 둔다 |
| `Sites`, `ShapeSite`, `PartSites`, `UnitTable`, `SitesWork` | `typecore-registry`(`sites`) | 빌드 단위의 위치를 담고 진단과 편집 명령이 함께 읽으므로 `PartOrder`와 함께 둔다 |
| `LayoutPlan`, `PartPlan`, `PlanArea`, `AreaValue` | `typecore-registry`(`layout`) | 배치 트리의 식별자(`PlanKey`, `Element`)와 함께 두고, `Built`가 담는다 |
| `DocumentModel`, `Built`, `Product`, `PartMemo`, `PartWork`, `Memo`, `DocError`, `ProductError` | `typecore-doc` | 빌드와 그 기억, 빌드가 실패한 이유를 담는다 |
| `EmbeddedSource`, `OwnFaces`, `ChainError`, `text_resolver` | `typecore-doc` | 글꼴 면의 기억(`DocumentFaces`)과 함께 두고, 레이아웃과 캔버스가 같은 체인으로 글자를 잰다 |
| `BuildState`, `Snapshot`, `Event` | `typecore-session` | 세션의 값이다 |
| `Deck`의 `DocumentModel`, 슬라이드 빌드의 `Product`와 `PartMemo` | `typeslides-doc` | TypeSlides의 구현이다 |
| `App`, `AppHooks`, `AppProduct`, `AppTexts` | `typecore-app` | 창마다 두는 앱의 값과 제품에 묻는 훅이다 |

## 앱과 제품

앱(`typecore-app`)은 빌드 단위와 모델을 전달하는 방식을 그대로 따르고, 명령 타입만 제품의 것을 쓴다. `App`은 창마다 두는 값(세션과
보이는 빌드, 열기 흐름과 그 질문, 호스트, 모양, 언어와 화면 형태, 앱 자료, 글꼴, 긴 작업)을 담고 타입 매개변수가 없다. 제품의 앱은
`App`과 제품의 부분을 함께 가지며(TypeSlides 뷰어의 `Viewer { app, slides }`), `AppHooks`를 구현한다. `AppHooks`는 `App`의 접근자와
제품의 설정 값, 명령 표, 명령의 사용 가능 여부와 켜짐 상태, 앱이 직접 실행하지 않는 명령의 실행, 보기에 관한 값을 제공한다. 앱의 코드 가운데
제품의 값을 읽는 부분은 모듈마다 `AppHooks` 위의 확장 트레이트(`DispatchCore`, `OpeningCore`, `SteppedCore` 등)로 쓰고 모든 `AppHooks`에
일괄 구현한다. 이 트레이트와 훅은 공유 크레이트의 타입만 쓴다.

- **확장 트레이트를 쓰는 이유.** 앱과 제품은 명령을 `typecore-commands`의 `Command<P>`로 주고받으므로 `AppHooks`는 제품의 명령 타입과
  행 타입을 연관 타입으로 가진다. `dyn AppHooks` 위에 고유 구현을 써도 앱의 코드는 제품마다 따로 컴파일되고, 모든 호출이 `core()`를
  거쳐야 한다. 앱 하나에는 제품이 하나이므로 확장 트레이트도 컴파일 비용이 같고, 호출의 형태(`viewer.run(ctx, command)`)를 바꾸지 않는다.
- **제품의 부분이 훅을 구현하지 않는 이유.** 제품의 메서드 대부분이 `App`과 제품의 부분을 함께 읽는다. 부분이 훅을 구현하면 이 메서드를
  모두 부분과 앱을 따로 받는 형태로 바꾸고 공개 메서드마다 위임을 두어야 한다.
- **제품의 값은 `App::new`가 받는 `AppProduct`로 전달한다.** 앱의 정체(`AppIdentity`), 저장소 주소, 제품의 문구 키(`AppTexts`),
  스냅샷을 보이는 빌드로 만드는 함수, 문서 오류와 세션 오류의 문장이다.
- **제품의 개념을 쓰는 메시지는 제품의 자원에 둔다.** 값이나 속성 가운데 하나라도 제품의 개념을 쓰는 메시지는 메시지 전체를 제품의 `strings/`에
  두고, 앱은 그 키를 `AppTexts`로 받는다. 나머지 메시지는 `typecore-app`의 `strings/`에 두며 메시지 식별자는 바꾸지 않는다.
- **데스크톱의 창 호스트는 제품이 소유한 타입으로 제품을 받는다.** `typecore-desktop`의 `Host<P: DesktopProduct>`는 문서마다 창 하나를
  열고, 창마다 `P::App`(제품의 앱, `AppHooks`를 구현한다)을 둔다. `DesktopProduct`는 앱 타입이 아니라 제품의 앱 바이너리가 소유한 타입에
  구현한다(TypeSlides 뷰어의 `ViewerDesktop { type App = Viewer }`). 트레이트와 앱 타입이 모두 바이너리 밖에 있으면 바이너리가 구현을 둘 수
  없기 때문이다(고아 규칙). 공유 설정, 함께 쓰는 그림, 클릭 횟수, 설치된 글꼴의 변화는 이 트레이트의 연관 함수가 앱을 받아 전달한다.
  창 목록은 `typecore-app`의 시험용 제품(`test-support` 기능의 `test_app`)으로 시험한다.
- **매 프레임 읽는 값은 상수 시간에 구한다.** 명령의 행은 표를 차례로 찾지 않고 행 번호로 찾으며(`command_spec`), 페이지가 기다리는
  글꼴 묶음은 목록을 만들지 않고 페이지마다 콜백으로 전달한다(`fonts_waited_for`).

## 택하지 않은 설계

제품 타입을 타입 매개변수로 전달하는 설계(`Built<M>`, `Session<P: Product>`, `Snapshot<P::Model>`, `Shown<P>`, `DeckView<P>`,
`CanvasState<P>`)는 모델을 꺼낼 때 다운캐스트(downcast)가 없지만, 세션, 공용 패널, 캔버스, 앱, 편집 명령, 편집기 화면의 거의 모든 타입과
함수에 매개변수가 붙고 앱마다 이 크레이트들을 따로 단형화한다. 이 공유 계약은 빌드 단위를 문자열 키로, 모델을 트레이트 객체로 전달한다.
제품은 함수 하나에 한 번 `as_any().downcast_ref()`로 자기 모델을 꺼내고(TypeSlides의 `DeckModel::of`), 슬라이드나 요소마다 꺼내지 않는다. 키를 잘못 쓴 실수는 시험으로 찾는다.

## 편집 하나의 비용

글자 하나를 입력한 편집:

1. 세션이 원문 패치 하나를 쓴다. `Changed::Files`는 모듈 하나를 이름 짓는다.
2. `Memo`가 그 모듈을 다시 변환하고, 평가 엔진이 그 모듈과 그 모듈을 가져오는 모듈만 다시 실행한다.
3. `Product::build`가 노드가 바뀐 빌드 단위만 다시 빌드하고, 나머지는 `PartMemo`에서 가져온다. 빌드 단위를 더하거나 빼거나 옮기지 않은
   빌드는 `order`와 `by_key`를 앞 빌드와 공유하고, 해시는 바뀐 빌드 단위가 든 64개 묶음 하나만 새로 만든다.
4. `Product::changes`가 다시 빌드한 빌드 단위의 해시만 앞 빌드와 비교한다.
5. 세션은 `PartChanges`를 스냅샷에 담고, 공용 패널과 캔버스는 그 빌드 단위의 그림만 무효로 한다.

빌드가 답을 내지 못하고 끝나면(변환되지 않는 모듈, 실패한 평가, 단계 사이에서 그만둔 빌드) 그 빌드가 받은 바뀐 파일을 다음 빌드의 바뀐
파일에 더한다. 구문 오류가 남아 있는 동안의 빌드는 어느 파일을 편집했든 그 모듈을 다시 읽어 같은 오류로 실패하고, 오류를 고친 빌드에는
그동안 바뀐 모듈과 데이터 파일이 모두 반영된다. 실패가 이어지는 동안에는 편집마다 이렇게 더한 파일도 함께 읽는다.

해시 묶음의 바깥 배열은 빌드 단위 64개마다 참조 하나이고, 편집 하나가 복사하는 것은 이 배열과 묶음 하나다. 나머지 단계는 편집한 모듈과
빌드 단위의 크기에 비례한다. 세는 시험(글자 하나는 빌드 단위 하나를 빌드하고, 끌기 중에는 빌드하지 않으며, 놓을 때 한 번 빌드한다)은
그대로다.

TypePages는 이 위에 쪽 배치를 더하고, 쪽 배치의 비용은 [typecore.md](typecore.md) 「쪽에 걸쳐 흐르는 본문」을 따른다.

## 차분 시험

편집 하나마다 다음이 같아야 한다.

- 증분 빌드의 `Built`와 같은 원문을 새 `Memo`로 빌드한 `Built`: `model.same(&full.model)`, `parts == full.parts`(순서와 해시), `sites`, `plan`,
  `diagnostics`.
- `PartChanges`는 해시가 달라진 모든 빌드 단위와 그 빌드 단위를 상속하는 모든 빌드 단위를 포함한다. 시험은 앞 빌드와 새 전체 빌드의 해시를
  비교해 실제로 달라진 빌드 단위를 구하고, 그 집합이 `changes.parts`에 들어 있거나 `changes.all`이 참인지 확인한다.
- `PartWork::parts_built`는 글자 하나의 편집에서 1이다.

## 범위 밖

- PPTX 패키지의 파트 이름, 숨긴 슬라이드, 슬라이드 잉크, 연결된 쇼: TypeSlides만 쓴다. `Snapshot::product`와 `Event::Product`로 전달한다.
- 쪽 배치의 결과(쪽 목록, 쪽 나눔): 화면 계약([typecore-surface.md](typecore-surface.md))이 다룬다.
- 상속 캐시(`AppliedCache`): 슬라이드, 슬라이드 레이아웃, 마스터의 상속을 보관하는 TypeSlides의 것이다.
