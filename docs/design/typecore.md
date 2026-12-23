# TypeCORE 공유 범위와 공유 계약

TypeOffice는 같은 방식으로 만드는 문서 앱의 묶음이다. 프레젠테이션 제품 TypeSlides(이 저장소들), 워드프로세서 제품
TypePages(Word 문서와 한글 문서), 스프레드시트 제품 TypeSheets는 공유 라이브러리 TypeCORE를 기반으로 만든다. 이 문서는 무엇을
TypeCORE에 두는지 정하는 규칙, TypePages가 공유 라이브러리에 요구하는 것, 제품의 타입을 공유 코드에서 떼어 내는 공유 계약(shared contract)의
목록을 정한다. 공유 계약 하나는 문서 하나다.

- 크레이트 구성과 의존 방향은 [architecture.md](https://github.com/typeoffice-dev/typeslides-builder/blob/main/docs/design/architecture.md)가 정한다. TypeCORE의 크레이트도 같은 의존 방향 규칙을 따르고,
  TypeCORE의 어떤 크레이트도 제품 크레이트에 의존하지 않는다.
- 편집 하나가 지나는 증분 경로와 차분 시험은 [architecture.md](https://github.com/typeoffice-dev/typeslides-builder/blob/main/docs/design/architecture.md) 「편집」이 정한다. 공유 계약마다 그 경로에서 편집 하나의
  비용과 차분 시험을 적는다.

| 공유 계약 | 문서 | 정하는 것 |
| --- | --- | --- |
| 1. 문서 빌드 | [typecore-document-build.md](typecore-document-build.md) | 빌드 단위, 해시, 편집이 다시 빌드하는 범위, 세션의 스냅샷과 사건 |
| 2. 테마 범위 | [typecore-theme-scope.md](typecore-theme-scope.md) | 요소의 색, 글꼴, 서식을 찾는 범위와 상속 |
| 3. 그리기 요소 | [typecore-drawing-element.md](typecore-drawing-element.md) | 그리기와 서식 모델이 요소에서 읽는 것, 제품이 채우는 스키마 선택지, 패키지 루트, 링크의 이동 대상, 자원 |
| 4. 화면 | [typecore-surface.md](typecore-surface.md) | 캔버스가 그리고 클릭 판정하는 쪽의 목록, 확대, 스크롤, 캐럿, 선택 |
| 5. 구조 컴포넌트 | [typecore-components.md](typecore-components.md) | 구조 컴포넌트, 컴포넌트 패키지 이름, 제품의 진단 코드 |
| 6. 명령과 도구 | [typecore-commands.md](typecore-commands.md) | 명령 표, 메뉴 막대, 앱의 이름과 위치 |

## 공유 규칙

**다른 TypeOffice 앱이 쓸 것은 공유한다.** 크레이트가 어디에 있는지가 아니라 코드가 하는 일로 판단한다. MCP 서버는 모든 앱이
쓰므로 공유하고, 슬라이드 쇼는 TypeSlides만 쓰므로 공유하지 않는다.

이 규칙에 따라 코드를 다음과 같이 옮긴다.

- **통째로 옮김**: 제품 개념이 없는 크레이트(`units`, `color`, `ooxml`, `ooxml-derive`, `data`, `math`, `emf`, `image`, `draw`, `raster`,
  `svg`, `pdf`, `font`, `layout`, `l10n`, `l10n-build`, `about-build`, `compose`)는 그대로 옮긴다. 이 가운데 `layout`, `raster`,
  `svg`, `pdf`는 `text`에, `layout`과 `text`는 `model`의 DrawingML 부분에 의존하므로 `model`과 `text`를 나눈 뒤에 옮긴다.
- **잘라 냄**: 제품 크레이트 안의 공유 부분을 깨끗한 경계에서 떼어 낸다(`pptx`의 패키지 계층, `model`의 DrawingML 부분,
  `session`의 잠금 · 감시 · 패치 · 이력, `canvas`의 확대와 입력 같은 것).
- **먼저 일반화**: 공유할 코드가 제품 타입을 읽는다면 그 타입을 공유 계약으로 바꾼 뒤에 옮긴다. 아래 표의 공유 계약이 이 일을 한다.

TypeSlides에 남는 것: PresentationML 스키마와 `Deck`, 레이아웃과 마스터를 거치는 상속, PPTX 조립과 `.ppt`, PowerPoint의 복구와
클립보드 형식, 슬라이드 쇼 재생, 슬라이드와 노트 그리기, 유인물, 슬라이드의 구조 컴포넌트와 라이브러리 컴포넌트, 키트, 패턴,
쪽 나눔, 슬라이드 검토, 가져오기 재작성, 슬라이드 목록 · 여러 슬라이드 · 노트 창 · 애니메이션 창 · 발표자 보기 · 연결된 쇼 · 잉크,
슬라이드 · 섹션 · 배경 · 효과 명령, 슬라이드 MCP 도구. DrawingML 표(`a:tbl`)의 표 스타일, 표 그리기와 표의 행 높이
계산도 TypeSlides에 남는다. DOCX 본문과 HWPX의 표는 DrawingML 표가 아니다.

요소의 기본 이름(PowerPoint가 이름 없는 요소에 주는 「직사각형 3」 같은 이름, `typeslides_model::names`)은 TypeSlides의 것이다.
빌더가 직접 쓰는 문구의 언어와 그 자원 묶음(`typecore_model::language`, `strings/`)은 TypeCORE의 것이다.

## TypeCORE 크레이트

| 크레이트 | 담는 것 |
| --- | --- |
| `typecore-units`, `typecore-color`, `typecore-ooxml`, `typecore-ooxml-derive`, `typecore-data`, `typecore-math`, `typecore-emf`, `typecore-draw`, `typecore-image`, `typecore-raster`, `typecore-svg`, `typecore-pdf`, `typecore-font`, `typecore-layout` | 같은 이름의 빌더 크레이트 |
| `typecore-model` | DrawingML 스키마(`a`, 차트, SmartArt, 수식, 확장 이름공간), 기하, 자산 저장소, 색 해석, 잉크, 차트 데이터, 빌더 문구의 언어 |
| `typecore-package` | ZIP 계층(한도, 지연 읽기, 복구), OPC 계층(파트, 관계, 내용 형식, Strict 변환), 복합 파일과 암호화, 서명 확인 |
| `typecore-text` | 문단 배치, 줄바꿈, 캐럿, 선택, 자동 맞춤, 테마만 읽는 DrawingML 텍스트 속성 |
| `typecore-render` | DrawingML 그리기: 채우기, 효과, 3차원, 기하, 도형 · 그림 · 연결선 · 차트 · 텍스트 · SmartArt · 잉크 그리기, 요소 상자 |
| `typecore-registry`, `typecore-author`, `typecore-script`, `typecore-doc`, `typecore-lang`, `typecore-lsp` | 컴포넌트 기계 장치, 원문 변환과 출처, JS 실행, 평가와 빌드의 기억, 작성 지원 질의, 언어 서버 |
| `typecore-l10n`, `typecore-l10n-build`, `typecore-about-build`, `typecore-compose`, `typecore-apphost` | 화면 문구, 정보 생성, 입력기 조합, 앱 자료와 긴 작업과 파일 내려받기 |
| `typecore-session`, `typecore-canvas`, `typecore-look`, `typecore-panels` | 세션, 캔버스, 공용 위젯과 토큰, 공용 패널 |
| `typecore-commands` | 명령 표의 행, 명령, 입력, 메뉴 타입 |
| `typecore-app`, `typecore-embed`, `typecore-desktop`, `typecore-web` | 앱의 호스트와 열기 흐름, 웹 임베드 프로토콜, 데스크톱 셸과 창 호스트(제품은 자기 타입에 `DesktopProduct`를 구현한다, [typecore-document-build.md](typecore-document-build.md) 「앱과 제품」), 웹 셸 |

## TypePages의 요구

TypePages는 Word 문서(DOCX)와 한글 문서(HWPX)를 TSX로 작성하고, Word와 한글이 그리는 결과와 같게 화면에 그리고, 두 형식으로
내보낸다. 원문, 세션, 증분 경로는 TypeSlides와 같다. 근거 규격은 ECMA-376 1부 「WordprocessingML」(17절), 「DrawingML」(20절과
21절), 2부 「Open Packaging Conventions」와 KS X 6101 「개방형 워드프로세서 마크업 언어(OWPML) 문서 구조」다. 아래의 요소와 속성
이름은 TypePages의 코드를 쓰기 전에 두 규격의 원문과 대조한다.

### 문서 모델의 단위

| 단위 | DOCX | HWPX | TypeSlides의 대응 |
| --- | --- | --- | --- |
| 문서 | `w:document`, `w:body` | `hh:head`와 `hs:sec`의 묶음 | 덱(`p:presentation`) |
| 문서 섹션 | `w:sectPr`(본문 끝, 또는 문단 속성 안) | `hs:sec` 하나, 첫 문단의 `hp:secPr` | 없음 |
| 스토리(story) | 본문, 머리글(`w:hdr`), 바닥글(`w:ftr`), 각주(`w:footnote`), 미주(`w:endnote`), 글상자 본문(`w:txbxContent`), 메모 | 본문, `hp:header`, `hp:footer`, `hp:footNote`, `hp:endNote`, 글상자의 `hp:subList` | 슬라이드 하나의 도형 트리, 발표자 노트 |
| 문단 | `w:p` | `hp:p` | `a:p` |
| 런 | `w:r` | `hp:run` | `a:r` |
| 표 | `w:tbl` | `hp:tbl` | `a:tbl`(그래픽 틀 안) |
| 떠 있는 개체 | `w:drawing` › `wp:anchor` | `hp:pos`의 `treatAsChar="0"`인 그리기 개체 | 슬라이드 위 모든 요소 |
| 글자처럼 놓인 개체 | `wp:inline` | `hp:pos`의 `treatAsChar="1"`인 그리기 개체 | 없음 |

스토리는 같은 문단 규칙으로 조판하는 문단의 연속이다. TypePages의 빌드 단위는 「문서 섹션 하나의 본문」과 「스토리 하나」이고,
슬라이드처럼 크기가 정해진 빌드 단위는 없다([typecore-document-build.md](typecore-document-build.md)).

### 쪽에 걸쳐 흐르는 본문

본문은 쪽 크기와 여백이 정한 영역에 문단을 차례로 채우고, 영역이 차면 다음 쪽으로 넘어간다. 쪽이 나뉘는 위치는 조판의 결과이며
원문에는 없다. 원문에 있는 것은 강제 나눔(`w:br w:type="page"`, `w:pageBreakBefore`, HWPX의 `pageBreak`)과 나눔 규칙
(`w:keepNext`, `w:keepLines`, `w:widowControl`, HWPX 문단 모양의 `keepWithNext`, `keepLines`, `widowOrphan`)이다.

- **줄 단위 조판 질의.** `typecore-text`는 문단 하나를 줄마다 다른 폭으로 나누고, 줄마다 높이, 기준선, 글자 범위를 돌려준다. 떠 있는
  개체를 피해 본문을 배치하면 같은 문단 안에서도 줄의 시작 위치와 폭이 바뀐다. TypePages는 줄을 하나씩 받아 쪽에 놓고, 쪽 끝에서
  남은 줄을 다음 쪽으로 넘긴다.
- **조판의 재시작.** 문단 하나를 쪽 경계에서 이어 조판할 때 앞 쪽에서 끝난 줄 다음 글자부터 같은 결과를 낸다. 줄 나눔은 문단 시작부터의
  상태(양쪽 정렬의 공백 분배, 한·중·일 금칙, 들여쓰기)에 따르므로, 질의는 문단 단위로 결과를 보관하고 쪽 나눔은 줄 목록을 자르기만 한다.
- **조판이 멈추는 조건.** 편집 하나는 편집한 문단이 있는 쪽부터 다시 조판한다. 다시 조판한 쪽의 끝이 이전 조판과 같은 문단의 같은
  줄에서 끝나면 그 뒤의 쪽은 이전 결과를 쓴다. 이 조건이 성립하지 않는 편집(쪽 하나 분량의 문단을 넣는 편집)은 문서 끝까지 다시
  조판한다. TypePages의 편집 하나의 비용은 상수가 아니고, 상한은 「편집한 문단부터 쪽 나눔이 다시 같아지는 쪽까지」다. TypePages의
  세는 시험은 빌드 단위가 아니라 다시 조판한 쪽 수를 센다.

### 문서 섹션과 쪽 설정

문서 섹션마다 쪽 크기, 방향, 여백, 단(段), 머리글과 바닥글, 쪽 번호 형식이 다르다(DOCX `w:pgSz`, `w:pgMar`, `w:cols`,
`w:headerReference`, `w:titlePg`, `w:pgNumType`; HWPX `hp:pagePr`, `hp:margin`, `hp:colPr`, `hp:pageNum`). 쪽 크기는 문서 하나 안에서
쪽마다 다를 수 있다. 캔버스는 크기가 서로 다른 쪽을 이어 놓고([typecore-surface.md](typecore-surface.md)), 문서 변형의 크기 축은
제품이 정하는 쪽 설정을 가리킨다.

### 머리글과 바닥글

머리글과 바닥글은 문서 섹션마다 첫 쪽, 짝수 쪽, 기본 쪽의 세 종류가 있고, `w:headerReference`가 없는 문서 섹션은 앞 문서 섹션의 것을
이어받는다. 원문 요소 하나를 여러 쪽에 그리므로 클릭 판정은 그 요소의 출처 키와 쪽 번호를 따로 돌려준다. 요소 상자의
`own_part`(「이 그림을 낸 빌드 단위가 이 요소의 원문 빌드 단위인가」)가 그 구분을 담는다.

### 각주와 미주

각주는 각주 참조가 놓인 쪽의 아래에 그린다. 각주가 길면 다음 쪽으로 이어지고, 각주의 높이가 본문 영역을 줄이므로 본문의 쪽 나눔이
각주에 따라 바뀐다. 번호는 문서 섹션이나 문서 단위로 다시 매긴다(`w:footnotePr`, HWPX `hp:footNotePr`). 각주는 본문과 다른
빌드 단위이고, 본문 편집이 각주 빌드 단위를 다시 만들지 않는다. 쪽 배치는 TypePages가 한다.

### 쪽에 걸치는 표

표는 행 단위로 쪽을 나누고 머리글 행을 다음 쪽에 반복한다(`w:tblHeader`, HWPX `repeatHeader`). 행 하나가 쪽을 넘으면 행 안에서 나눌 수
있다(`w:cantSplit`가 없을 때, HWPX의 셀 나눔). 셀은 가로와 세로로 병합하고(`w:gridSpan`, `w:vMerge`, HWPX `cellSpan`), 표 안에 표를
넣을 수 있다. 셀 안의 본문은 스토리와 같은 줄 단위 조판을 쓰고, 선택은 셀 범위가 될 수 있다.

### 떠 있는 개체와 본문 배치

DOCX의 떠 있는 개체는 `wp:anchor` 안에 위치(`wp:positionH`, `wp:positionV`; 기준은 쪽, 여백, 단, 문단, 글자)와 본문 배치 방식
(`wp:wrapSquare`, `wp:wrapTight`, `wp:wrapThrough`, `wp:wrapTopAndBottom`, `wp:wrapNone`, `behindDoc`)을 둔다. 내용은 `a:graphic`이고
`a:graphicData`의 URI로 그림(`pic:pic`), 도형(`wps:wsp`), 묶음(`wpg:wgp`), 캔버스(`wpc:wpc`), 차트, SmartArt를 구분한다. HWPX의 그리기
개체(`hp:pic`, `hp:rect`, `hp:ellipse`, `hp:line`, `hp:polygon`, `hp:container`)는 `hp:pos`의 기준(`vertRelTo`, `horzRelTo`)과
`textWrap`(`SQUARE`, `TIGHT`, `THROUGH`, `TOP_AND_BOTTOM`, `BEHIND_TEXT`, `IN_FRONT_OF_TEXT`)을 둔다.

- `wps:wsp`의 도형 속성(`a:spPr`), 스타일(`a:style`), 본문 상자 속성(`a:bodyPr`)은 PresentationML의 `p:sp`와 같은 DrawingML 타입이다.
  공유 그리기는 그리기 요소 계약으로 이 속성을 읽는다([typecore-drawing-element.md](typecore-drawing-element.md)). `wps:wsp`의 본문은
  `wps:txbx` › `w:txbxContent`(WordprocessingML 문단)이고 TypePages가 조판해 그린다.
- `a:graphicData`의 선택지에는 TypePages가 WordprocessingML 그리기 이름공간(`wps`, `wpg`, `wpc`, `w14`, `w15`, `wp14`)을 채운다.
- `wp:wrapPolygon`과 `wrapTight`은 개체 윤곽을 따라 본문을 배치한다. 도형의 윤곽선 계산(`typecore-model`의 기하,
  `typecore-render`의 기하)이 다각형을 돌려준다.
- HWPX의 그리기 개체는 DrawingML이 아니다. TypePages가 그리기 목록으로 바로 바꾸고, 채우기, 선, 그림자 같은 그리기 목록 수준의
  항목(`typecore-draw`)을 공유한다.

### 레이아웃에 따르는 필드

쪽 번호(`PAGE`, `NUMPAGES`, `SECTIONPAGES`, HWPX `hp:autoNum`의 쪽 번호), 상호 참조(`REF`, `PAGEREF`), 목차(`TOC`), 번호 매기기
(`SEQ`)는 값이 조판 결과에 따른다. 값이 바뀌면 글자 폭이 바뀌어 조판이 다시 바뀔 수 있다.

- 필드 값은 조판 뒤에 채운다. 날짜와 시각의 언어별 형식은 공유하고(`typecore-render`의 필드 형식), 값의 출처(슬라이드 번호, 쪽
  번호)는 제품이 준다.
- 값이 바뀐 필드가 있는 쪽은 다시 그린다. `NUMPAGES`처럼 문서 전체로 정해지는 값은 쪽 수가 바뀌는 편집에서 모든 쪽을 다시 그린다.
- 값이 바뀌어 다시 조판이 필요한 필드(목차, `PAGEREF`)는 값이 고정될 때까지 조판을 되풀이한다. 되풀이에 상한을 두고, 상한에서 멈춘
  문서에는 진단을 남긴다.

### 여러 쪽 보기와 선택

화면은 쪽을 세로로 이어 놓고 문서 전체를 스크롤하며, 쪽 맞추기, 너비에 맞추기, 배율, 여러 쪽 보기, 두 쪽 나란히 보기를 고른다.
캔버스는 보이는 쪽만 그리고 쪽마다 그림을 따로 보관하므로, 수백 쪽 문서에서도 스크롤 한 번이 보이지 않는 쪽을 그리지 않는다.

선택은 스토리 안의 두 위치 사이의 범위다. 범위는 쪽 경계를 넘고, 표의 셀 안에서 시작해 셀 밖에서 끝날 수 있다. 표 안에서 셀 여러 개를
고르면 직사각형 셀 범위가 된다. 캐럿 위치에는 글자 위치와 함께 「줄 끝인가 다음 줄 시작인가」를 기록한다. 캐럿과 선택은 쪽 번호가 아니라
스토리 안의 위치로 정하고, 화면 좌표는 캔버스가 위치를 쪽과 줄로 바꿔 얻는다([typecore-surface.md](typecore-surface.md)).

### 증분 조판과 차분 시험

TypePages의 편집 하나도 원문 패치, 바뀐 모듈의 재평가, 바뀐 빌드 단위의 빌드, 바뀐 쪽의 그리기를 지난다. 문단 하나의 편집은 그
스토리 하나를 다시 빌드하고, 쪽 배치는 「조판이 멈추는 조건」에 따라 다시 한다. 차분 시험은 편집 뒤의 증분 결과와 원문 전체를 다시
빌드한 결과가 모델, 빌드 단위의 해시, 쪽 나눔, 그리기 목록에서 같은지 본다.

### 패키지

- DOCX는 OPC 패키지다(`[Content_Types].xml`, `_rels/.rels`, `word/document.xml`, `word/styles.xml`, `word/numbering.xml`,
  `word/settings.xml`, `word/theme/theme1.xml`, `word/fontTable.xml`, `word/footnotes.xml`, `word/endnotes.xml`, 머리글과 바닥글 파트,
  `word/media/`). 암호화, Strict 형식 변환, ZIP 한도와 복구가 PPTX와 같다.
- HWPX는 OPC가 아니다. 첫 항목이 압축하지 않은 `mimetype`이고, `META-INF/container.xml`, `Contents/content.hpf`(파일 목록),
  `Contents/header.xml`, `Contents/section0.xml` …, `BinData/`, `Preview/`가 들어 있으며 파트 관계와 내용 형식 표가 없다.
  `typecore-package`는 ZIP 계층과 OPC 계층을 나누고, HWPX는 ZIP 계층만 쓴다.

### 테마, 스타일, 단위

- DOCX의 테마는 DrawingML 테마(`a:theme`) 하나이고, 색 대응은 `w:settings`의 `w:clrSchemeMapping`이 정한다. 런의 `w:color@themeColor`,
  `themeTint`, `themeShade`와 `w:rFonts@asciiTheme`은 테마 색과 테마 글꼴을 가리킨다. 문단 스타일, 문자 스타일, 표 스타일, 번호 매기기,
  `w:docDefaults`의 상속은 TypePages가 해석한다.
- HWPX에는 DrawingML 테마가 없다. 색은 RGB이고 글꼴은 `hh:fontfaces`에서 언어별로 고른다.
- 단위: DOCX는 1/20 pt(트윕), 1/2 pt(글자 크기), EMU(그리기)를 쓰고 HWPX는 1/7200 인치(HWPUNIT)를 쓴다. `typecore-units`가 두 단위를
  담는다.

테마 범위 계약([typecore-theme-scope.md](typecore-theme-scope.md))은 DrawingML 그리기가 테마를 찾는 범위만 정하고, 문단과 런의 스타일
상속은 담지 않는다.

### 작성과 컴포넌트

TypePages의 원문은 `@typepages/components`의 컴포넌트로 쓴다. 문서, 문서 섹션, 문단, 런, 표, 머리글, 바닥글, 각주, 필드 같은 구조
컴포넌트와, 그림, 도형, 차트처럼 DrawingML 요소에 1:1로 대응하는 컴포넌트가 있다. 컴포넌트와 props 정의 방식, 원문 변환, 출처, 평가,
진단, 작성 지원 질의, 언어 서버, MCP 도구는 TypeCORE의 기계 장치를 쓰고, 구조 컴포넌트와 진단 코드의 일부는 제품이 더한다
([typecore-components.md](typecore-components.md), [typecore-commands.md](typecore-commands.md)).

## 격자 화면과 셀 범위

TypeSheets는 쪽이 아닌 격자 하나를 그린다. 행 높이와 열 너비가 서로 다르고, 틀 고정(행과 열의 머리)이 있으며, 보이는 셀만 그린다. 선택은
셀 범위(`A1:C5`)와 그 묶음이다. 화면 계약의 영역 질의(보이는 범위, 점에서 위치)는 화면 종류와 무관한 모양이고, 셀 참조와 범위의 읽기는
`typecore-data`에 있다. 격자 화면의 공유 계약은 TypeSheets의 설계에서 정한다.

## 범위 밖

- WordprocessingML과 OWPML의 스키마 타입, 문단 스타일 상속, 번호 매기기, 쪽 배치 알고리즘: TypePages의 설계에서 정한다.
- 변경 내용 추적, 문서 속성과 미리 보기 그림, 서명, 인쇄: 모든 앱에 없는 기능이며, 만들 때 TypeCORE에 만든다.
- HWP(바이너리) 형식.
- TypeSlides만 쓰는 슬라이드 쇼, 발표자 보기, 화면 전환과 애니메이션 재생, 연결된 쇼, 발표자 노트 창, 유인물, 슬라이드 목록과 여러
  슬라이드 보기, 슬라이드 섹션, 개체 틀과 마스터 텍스트 스타일의 상속, 상속 캐시(`AppliedCache`), 슬라이드 키(`SlideKeys`), DrawingML 표,
  `lc:lockedCanvas`를 PresentationML 타입에 대응시키는 처리: 공유 계약을 만들지 않는다.
