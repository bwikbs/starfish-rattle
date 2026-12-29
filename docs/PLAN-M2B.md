# M2B 계획

M2 다음의 묶음이다. **보통 웹 페이지가 M2 뒤에도 가장 눈에 띄게 틀리는 것**을 재어 순서를 매기고, 위에서부터 M2보다 조금 작은 크기까지 담았다. [PLAN.md](PLAN.md)의 전제(0절), 크레이트 규약(2.3절), 완료 기준(4.1절), 리뷰 체크리스트(7절)와 [PLAN-M2.md](PLAN-M2.md)의 약속(3.4절), 표기를 그대로 쓰고 여기에는 더해지는 것만 적는다.

- 기준 코드: M2를 닫은 `main`(57f9db5)에 PR #42(칠하기 예산), #43(`font-size` 낱말, `<small>`·`<big>`), #44(마스크의 행)를 합친 것. 레퍼런스는 starfish-rs `8866dd1` 하나다. `1a56606`은 쓰지 않는다: 여기 있는 기능이 거기에는 거의 없다.
- **(측정)** 은 이 계획을 쓰면서 이 PC에서 돌려 본 것(2026-12-23, Chrome 159), **(추정)** 은 돌려 보지 않은 것이다.
- 3절의 시그니처는 두 컴파일러로 확인했다(측정): STYLE2의 뼈대(새 필드, `Length::Calc`, `Display`와 `TextAlign`의 새 값, `LineMetrics`, `FontQuery`, `LayoutBox`)는 기준 코드의 사본에 **실제로 넣어** 워크스페이스 전체가 rustc 1.95.0과 `tool/rattle.sh check`를 통과했고 M2의 게이트 결과도 CUT만 넣은 것과 같았으며(크레이트의 시험은 고치지 않아 돌리지 못했다), 나머지는 그 위의 시험 크레이트에 본문 없이 적어 통과했다. `CustomProps::get`과 `may_break`는 본문까지 써서 두 컴파일러로 시험했다.

## 1. 무엇이 가장 틀려 보이는가

### 1.1 어떻게 쟀는가

이 PC에 있는, 사람이 읽으라고 만든 HTML 385개를 모았다: 웹 기사의 사본 124개(이하 "기사"), 설치된 소프트웨어의 문서 186개("문서"), 작업 폴더의 보고서·도구 화면·견본 75개("작업"). 엔진 시험 페이지와 겹치는 것은 뺐고, 같은 폴더에서는 몇 개씩만 골랐다. 스크립트를 지우고 로컬 스타일시트를 문서 안에 넣은 뒤 Chrome에서 폭 800, 높이 2,400px까지 찍었다. 그리고 **기능을 하나씩 없앤 같은 페이지**를 다시 찍어 비교했다(3,330장). 선언이 적힌 수가 아니라 화면이 바뀐 페이지를 센 것이다.

- **바뀜**: 채널 차 16을 넘는 픽셀이 0.05 % 이상인 페이지의 비율. **크게**: 그런 픽셀이 5 % 이상인 페이지의 비율. **행**: 글이나 그림이 있던 픽셀 행 가운데 사라진 비율의 평균(위에서 밀려나기만 한 행은 세지 않는다). 셋 다 기사·문서·작업의 비율을 같은 무게로 평균했다(문서가 많아 한쪽으로 쏠리는 것을 막으려고).
- 한계: 한 번에 하나만 뺐으므로 겹치는 효과는 모른다. 기사의 71 %는 스타일시트가 원격에 있어 없는 채로 쟀으므로 CSS 기능은 실제보다 적게 나온다. 글꼴의 차이는 뺐다(DejaVu Sans로 바꾸면 거의 모든 페이지가 달라진다). 재지 않은 것: `fit-content` 같은 크기 낱말(11쪽에 적혀 있음), quirks 모드, 엔진에 이미 있는 기능의 버그. 스크립트와 결과, CUT과 STYLE2 뼈대의 시험판(`cut.diff`, `skeleton.diff`)은 이 PC의 `/home/bwikbs/.cache/rattle-review/m2b-plan/m`에 있다. 그림은 다시 만들 수 있어 지웠다.

### 1.2 순위

| 순위 | 기능 | 바뀜 % | 크게 % | 행 % | 패키지 |
|---:|---|---:|---:|---:|---|
| – | 링크된 스타일시트(`<link>`. M3의 일) | 29 | 28 | 27.5 | M3 (5.2절) |
| 1 | `var()`와 사용자 정의 속성 | 25 | 25 | 17.0 | VARS |
| 2 | 고정폭 글꼴(`<code>`, `<pre>`, `monospace`) | 46 | 31 | 16.3 | FONT2 |
| 3 | 구조 셀렉터(`:root`, `:first-child`, `:nth-child()` …) | 19 | 15 | 13.9 | SELECT |
| 4 | `@media` | 18 | 16 | 12.3 | VALUES |
| 5 | 표 | 33 | 27 | 11.3 | TREE, TABLE, COLLAPSE |
| 6 | `calc()` | 13 | 11 | 8.9 | VALUES |
| 7 | `<pre>`의 공백과 줄바꿈 | 21 | 16 | 7.2 | LINES |
| 8 | 속성 셀렉터 | 14 | 10 | 7.1 | SELECT |
| 9 | `:hover`, `:link` 등이 든 목록(하나를 모르면 규칙 전체를 잃는다) | 20 | 6 | 6.8 | SELECT |
| 10 | 한 변의 테두리(`border-left: …`) | 26 | 16 | 6.8 | STYLE2 |
| 11 | 인라인의 배경·테두리·패딩·마진 | 21 | 8 | 6.7 | LINES, INLINEBOX |
| 12 | `vw`, `vh` | 9 | 8 | 6.5 | VALUES |
| 13 | `:not()`, `:is()` | 14 | 8 | 5.8 | SELECT |
| 14 | `::before`, `::after` | 13 | 7 | 5.6 | PSEUDO |
| 15 | `font` 줄임 속성 | 12 | 10 | 5.3 | STYLE2 |
| 16 | 폼 컨트롤의 생김새(`<input>`, `<button>` …) | 32 | 21 | 4.9 | FORM |
| 17 | `white-space`(`<pre>` 말고) | 9 | 8 | 4.5 | LINES |
| 18 | `display: grid` | 8 | 5 | 4.4 | 뺌 |
| 19 | `overflow` | 15 | 8 | 4.1 | ORDER2 |
| 20 | 인라인 `<svg>` | 16 | 12 | 4.0 | 뺌 |
| 21 | `z-index` | 7 | 0 | 3.7 | ORDER2 |
| 22 | 이탤릭 | 38 | 1 | 3.5 | FONT2 |
| 23 | `+`, `~` | 7 | 4 | 3.1 | SELECT |
| 24 | `ex`, `ch` | 3 | 3 | 2.2 | VALUES |
| 25 | `transform` | 4 | 3 | 2.2 | 뺌 |
| 26 | `-`, `?`, `–` 뒤의 줄바꿈 | 19 | 3 | 2.0 | BREAK |
| 27 | CJK 줄바꿈 | 5 | 3 | 1.6 | BREAK |
| 28 | `oklch()` 등의 색 | 2 | 1 | 1.3 | 뺌 |
| 29 | `letter-spacing` | 6 | 1 | 1.3 | FONT2 |
| 30 | `inherit`, `unset`이 안 듣는 속성 | 9 | 3 | 1.2 | STYLE2 |
| 31 | `vertical-align`(표 말고) | 7 | 3 | 0.7 | VALIGN |

독립 검증(V-M2)이 알려 준 것을 같은 방법으로 따로 쟀다(행은 재지 않음):

| 기능 | 바뀜 % | 크게 % | 패키지 |
|---|---:|---:|---|
| 높이가 남는 `<button>`의 글을 세로 가운데에 | 5 | 5 | FORM |
| 인라인의 좌우 마진(메뉴의 간격. 11번에 이미 들어 있음) | 5 | 1 | LINES |
| `<center>`, `align=center`·`right` 안의 블록 | 3 | 2 | STYLE2, SELECT, TABLE |
| `<sub>`, `<sup>`의 글자 크기 | 2 | 1 | STYLE2 |
| `border-radius`가 있는 `<img>`: 10쪽에 있으나 그림이 원격이라 대부분 비어 있어 이 방법으로는 잴 수 없다. V-M2에서 사람이 본 10쪽 가운데 5쪽 | – | – | ORDER2 |

1 % 아래: `radial-gradient` 등 0.7, `text-shadow` 0.5, 그림자 여러 개·`inset` 0.4, `background: url()` 0.3, `text-indent` 0.3, `visibility` 0.2, `overflow-wrap`·`word-break` 0.2, `sticky` 0.1, `text-transform` 0.1. 화면에서 0.05 %를 넘게 바뀐 페이지가 셋 이하인 것: 점선·파선 테두리, `text-overflow`, `object-fit`, `order`·`align-content`, `text-align: end`, `lower-alpha` 등의 마커, `inside`, 다단. **적힌 횟수와 보이는 것은 다르다**: `text-overflow`는 86쪽에, `position: sticky`는 61쪽에, 점선 테두리는 74쪽에 적혀 있다.

측정이 가정을 뒤집은 것:

- **Chrome은 라틴 글자 사이에서 `;`, 괄호, `/`, `.`, `,` 뒤로 줄을 나누지 않는다.** 나누는 곳은 `-`, `?`, `–`, `—`, `…`, 소프트 하이픈, U+200B와 CJK 옆뿐이다(3.5절의 표). starfish-rs는 `-`에서도 나누지 않으므로 이 부분의 레퍼런스가 못 된다.
- **구획 안의 `<h1>`은 이제 작아지지 않는다**(Chrome 159에서 `<section><h1>`도 32px). 할 일이 없다.
- **`monospace` 하나만 적은 글꼴의 기본 크기는 13px이다**(새 프로필의 Chrome 159에서 다시 잼. 처음의 16px은 틀렸다). `<code>`, `<pre>` 등과 `font-family: monospace`는 13px, `1.5em`은 19.5px, `<h1><code>`는 26px이다. 부모나 자신의 `font-size`가 px면 그 값 그대로다(20px인 `<div>`의 `<code>`는 20px). `monospace, monospace`와 `Menlo, Consolas, monospace`는 16px이고, 13px인 상자 안에서 `serif`로 돌아온 `<p>`는 16px이다.
- **HTML 트리가 다르다.** 385쪽 가운데 162쪽에서 요소의 트리가 Chrome과 다르고, 그중 58쪽은 첫 차이가 끼워 넣는 `<tbody>`다. 표의 삽입 모드가 없어서 `<td>a<td>b`는 셀 안의 셀이 되고, `<pre>` 바로 뒤의 줄바꿈(38쪽)이 남는다. 셀렉터(`tbody tr:nth-child(2n)`)와 표가 이것에 기대므로 TREE 패키지를 더했다.

손으로 쓴 네 쪽(내비게이션이 있는 기사, 상품 카드, 가입 폼, 도움말)을 오늘의 엔진, starfish-rs, Chrome으로 그려 보았다. starfish-rs는 네 쪽 모두 Chrome과 거의 같은 배치다. 오늘의 엔진에서 틀린 것은 심한 순서로: 내비게이션이 본문 위에 겹침(`overflow: hidden`이 float를 감싸지 않음), 입력란과 "보내기" 단추가 보이지 않음, 표가 한 문단으로 이어짐, `<pre>`가 한 줄, 카드가 세로로 쌓임(grid), 흰 글자만 남은 배지(인라인 배경), 밑줄·인용 막대가 없음(한 변의 테두리), `*, *::before { box-sizing }`를 통째로 잃어 넘친 단추. 순위와 맞는다.

### 1.3 길이를 1/64px로 자르기

Chrome은 모든 길이를 1/64px의 정수배로 자르고, 우리와 starfish-rs는 자르지 않는다. V-M2에서 Chrome과 다른 무작위 페이지 551개 가운데 357개의 원인이다. **두 곳만 잘라 보았다**(측정, 9줄): `sizes::resolve`가 돌려주는 px와 `used_line_height`. V-M2의 무작위 페이지 240개에서:

| | 자르기 전 | 자른 뒤 |
|---|---:|---:|
| Chrome과 같음 | 143 | **207** |
| 같던 것이 달라짐 | | 0 |

M2의 게이트 59쪽은 그림이 모두 그대로 통과하고, 디스플레이 벡터는 셋(`demo`, `e2m1`, `bgpx`)만 달라진다. 차이는 모두 1/64px 자르기에서 온 소수부다. 이 묶음의 골든이 전부 Chrome이므로 맨 먼저 하는 것이 싸다: 뒤로 미루면 모든 패키지가 1px 어긋난 원인을 따로 찾는다. 그래서 **CUT을 웨이브 0에 둔다**(7.1절의 결정 1). 값은 "M2의 벡터는 starfish-rs와 비트까지 같다"를 세 쪽에서 잃는 것이다.

### 1.4 넣으면 얼마나 나아지는가

측정한 기능 가운데 **빠진 것이 하나도 없는** 페이지의 비율(링크된 시트는 있다고 치고, 글꼴은 빼고):

| | 전체 | 기사 | 문서 | 작업 |
|---|---:|---:|---:|---:|
| 오늘(M2 뒤) | 10 % | 25 % | 2 % | 5 % |
| M2B 뒤 | **74 %** | 72 % | 77 % | 72 % |
| 크게 바꾸는 것만 볼 때, 오늘 → M2B 뒤 | 21 → 82 % | 32 → 76 % | 16 → 87 % | 15 → 80 % |
| M2B + 인라인 SVG | 84 % | 95 % | 77 % | 80 % |
| M2B + grid + transform | 78 % | 73 % | 80 % | 81 % |

패키지 하나를 빼면 74 %가 이렇게 준다: FONT2 25, TABLE 46, LINES 49, SELECT 51, FORM 55, STYLE2 55, BREAK 55, INLINEBOX 61, VALUES 61, VARS 63, ORDER2 65, PSEUDO 67, VALIGN 71. BREAK는 눈에 덜 띄지만(크게 바뀌는 것 3 %) 걸리는 페이지가 많다.

## 2. 범위

### 2.1 넣는 것

| 기능 | 속성과 값 |
|---|---|
| HTML 트리 | 표의 삽입 모드(`<tbody>`·`<tr>`·`<colgroup>` 끼워 넣기, 생략한 끝 태그), 표 안의 잘못된 내용은 표 앞으로, `<pre>`·`<listing>`·`<textarea>` 뒤의 줄바꿈 하나를 버림 |
| 셀렉터 | `[a]`와 연산자 6종과 ` i`, `+`, `~`, `:root`, `:empty`, `:first-`·`:last-`·`:only-`·`:nth-`·`:nth-last-`의 `child`와 `of-type`, `:not()`·`:is()`·`:where()`(복합 셀렉터의 목록), `:link`·`:any-link`, `:checked`, `:disabled`, `:enabled`, `::before`, `::after`(콜론 하나도). 들을 수 없는 것(`:hover`, `:focus`, `:visited`, `:target`, `:has()` …)은 **문법에는 맞고 언제나 맞지 않는다** |
| 값 | `var()`와 `--*`, `calc()`(길이와 `%`의 합도), `min()`·`max()`·`clamp()`(px끼리나 `%`끼리), `vw vh vmin vmax ex ch`와 `dvh`류, `font-size` 낱말, `inherit`·`initial`·`unset`을 모든 지원 속성에 |
| `@media` | `<media-query-list>`: `screen`, `all`, `not`, `only`, `and`, `or`, `,`; `width`·`height`(`min-`, `max-`, 범위 문법), `orientation`, `prefers-*`, `hover`, `pointer`. `<style media>`도 |
| 테두리 | 변마다의 폭·유무·색: `border-top` 등, `border-top-style`·`-color` 등, `border-style`·`border-color`의 1~4값. 그리는 모양은 실선 하나다 |
| 정렬 | `<center>`, `align=`이 있는 `<div>`·`<p>`·`<h1>`~`<h6>`: 안의 블록과 표도 옮긴다. `<table align>` |
| 이미지 | `border-radius`가 있는 `<img>`의 그림을 둥글게 |
| 대체 글꼴 | DejaVu에 없는 글자를 TrueType 글꼴 하나에서: 한글, 한자, 가나 |
| 좌표 | 길이와 줄 높이를 1/64px로 자름 |
| 글꼴과 글 | `font`, `font-style`, 고정폭 글꼴, `letter-spacing`, `text-transform`, `text-indent`, `white-space` 5종, 탭, `overflow-wrap`(`word-wrap`), `word-break`, `text-align: start`·`end` |
| 인라인 상자 | 배경, 테두리, 둥근 모서리, 그림자, 좌우 마진과 패딩, 줄마다의 조각 |
| 세로 맞춤 | `vertical-align` 8낱말과 길이·`%`, 셀에서는 `top`·`middle`·`bottom`·`baseline` |
| 넘침과 순서 | `overflow`·`-x`·`-y`: `visible`이 아니면 모두 잘라 냄(둥근 모서리도), `z-index`, `visibility` |
| 표 | `display: table`류 10종, 자동·고정 열 폭, `colspan`, `rowspan`, `<caption>`, `<col>`, `border-spacing`, `border-collapse`, 익명 상자, 표의 표현 속성 |
| 생성된 내용 | `content`: 글자열, `attr()`, `none`, `normal`과 그 이음. `<q>`의 따옴표 |
| 폼 | `<input>`의 `value`와 `placeholder`, `<button>`, `<select>`, `<textarea>`, 체크 상자와 라디오, `<fieldset>`·`<legend>`: 보이기만 한다 |

UA 시트의 빠진 것도 채운다: `mark`, `small`, `big`, `sub`, `sup`, `code`·`kbd`·`samp`·`tt`·`pre`, `i`·`em`·`cite`·`var`·`dfn`·`address`, `th`, `[hidden]`, `dialog:not([open])`, 닫힌 `<details>`.

### 2.2 넣지 않는 것과 이유

- **grid, transform(M4), 인라인 SVG.** 각각 바뀜 8, 4, 16 %. grid는 레이아웃 방식 하나(starfish-rs에서 약 1,700줄)이고, SVG는 경로 래스터와 자기 속성 표가 필요한 별개의 일이다. 남는 것 가운데 가장 큰 것이 SVG이므로 다음 묶음의 첫 후보로 적는다.
- **파선·점선·이중선(처음 계획의 BORDER에서 모서리의 대각선을 뺀 것. 대각선은 테두리로 만든 삼각형 때문에 STYLE2에 들어갔다).** 새로 넣은 것(CUT, FALLBACK, 1.2절의 넷)만큼 뺐다. 근거: 화면이 0.05 % 넘게 바뀐 페이지가 0쪽, 한 픽셀이라도 바뀐 것이 10쪽(3 %)이다. 선언은 읽고 실선으로 그린다.
- **CFF 글꼴.** 이 PC의 한글 글꼴은 거의 다 CFF 윤곽의 `.ttc`(Noto Sans CJK)이고 `crates/ttf`는 `glyf`만 읽는다. 다음 묶음의 후보다(2.3절).
- **세리프 글꼴.** 글꼴을 적지 않은 페이지는 Chrome에서 세리프체다. 여기서는 레퍼런스의 M1 골든처럼 DejaVu Sans로 그린다.
- 1.2절에서 화면이 거의 바뀌지 않은 것: `text-overflow`, `sticky`(무효값이라 `static`이 된다), `list-style-position`, `lower-alpha` 등, `text-decoration`의 색·모양, `align-content`, `order`, `object-fit`, 다단, `text-shadow`, 그림자 여러 개, radial·conic, `background: url()`, 새 색 함수.
- `@import`, `<link>`, `@font-face`(M3와 그 뒤), `@supports`·`@layer`·`@container`(블록을 건너뛴다), `counter()`, `::first-letter`, `::marker`, `word-spacing`, `hyphens`, `caption-side`, `direction`.

### 2.3 다음 묶음의 후보

| 후보 | 크기(추정) | 근거 |
|---|---:|---|
| 인라인 SVG(도형, 경로, `viewBox`, 표현 속성) | 3,000줄 | 기사의 25 %. 남는 것 가운데 가장 크다 |
| CFF 글꼴과 `.ttc` | 1,000줄 | Type 2 문자열 해석기 400, CFF 표와 CID 키 200, `.ttc`와 3차 곡선 100, 깨진 입력을 포함한 시험 300. Noto Sans CJK를 읽게 된다 |
| grid, transform | 2,500줄 | 바뀜 8 %, 4 %(M4) |
| 테두리의 모양 | 400줄에서 모서리를 뺀 만큼 | 위 |

### 2.4 알면서 두는 차이

(한 줄에 하나씩. 패키지는 새로 찾은 것을 PLAN-M2.md 1.2절처럼 여기에 더한다.)

- `overflow: auto`와 `scroll`은 `hidden`으로 그린다. 스크롤바가 없고 자리도 차지하지 않는다(Chrome의 `--hide-scrollbars`와 같다. starfish-rs는 막대를 그린다).
- `<html>`의 `overflow`와, `<html>`이 `visible`일 때 `<body>`의 것은 뷰포트의 것이므로 아무것도 자르지 않는다. 그림은 언제나 페이지 전체다.
- `hover`와 `pointer`는 `none`이다(headless Chrome과 같다). `prefers-color-scheme`은 `light`, `prefers-reduced-motion`은 `no-preference`다. 뷰포트의 높이는 지금처럼 폭의 3/4다.
- `@media (scripting: enabled)`는 거짓이고 `none`이 참이다: 스크립트를 돌리지 않는다. Chrome은 거꾸로다.
- 미디어 쿼리 안의 `calc()`는 읽지 않는다. 그 쿼리는 거짓이다.
- 참인 `@media` 안의 `<!--`와 `-->`는 건너뛴다. Chrome은 그 뒤의 규칙을 버린다.
- `font-weight: calc(10 - .25)`는 정수로 자른다.
- 여러 순환이 얽힌 사용자 정의 속성은 Chrome이 순환 밖의 것까지 무효로 할 때가 있다. 여기서는 순환에 든 것만 무효다.
- `calc(9px +var(--n))`을 받는다(Chrome은 `+` 뒤에 공백이 없어 무효다). `var()`로 만든 글과 컴포넌트가 페이지에서 16 MiB를 넘으면 그 뒤의 것은 `unset`이다.
- `min(100%, 600px)`처럼 `%`와 px가 다투는 것은 선언을 버린다.
- `ex`는 글꼴과 상관없이 0.547em, `ch`는 0.636em이다(DejaVu Sans의 값). 고정폭 글꼴에서 `ch`가 5 % 크다.
- 테두리는 모양에 상관없이 실선이다. 색이 다른 두 변이 만나는 모서리는 대각선으로 나누지만, 대각선 위의 픽셀에서 Chrome은 두 색을 섞고 여기서는 한 색이다. 둥근 테두리의 색이 변마다 다르면 색마다 고리를 하나씩 그려서, 색이 만나는 곳에서 두 색이 함께 가늘어진다.
- `:has()`, `:lang()`, `:optional`, `:read-only`, `:nth-child(… of S)`와 `:is()`나 `:not()` 안의 결합자는 언제나 맞지 않는다. 그래서 이것들의 `:not()`은 모두에 맞는다.
- 8겹보다 깊은 셀렉터 함수와 `&`는 버린다. `[a=b s]`를 받는다. 처음부터 골라진 `<option>`은 `:checked`가 아니다. `:nth-child()`의 부호와 `n` 사이에 주석이 있으면 규칙을 버린다.
- quirks 모드에서 `#` 없는 색(`color: f00`)은 버린다(385쪽에 없다). 블록 안의 float에 준 `top: 50%`는 높이를 모르는 것으로 본다. `height`가 `%`인 이미지가 셀 안의 블록에 있으면 셀이 그만큼 넓어지지 않는다.
- 높이가 없는 깨진 이미지는 quirks 모드와 limited quirks 모드에서만 `alt`의 한 줄이나 아이콘(16px)만큼 높이를 차지한다. 그리지는 않는다. quirks 모드에서 `width`만 있는 것은 Chrome에서 정사각형이고 여기서는 높이가 0이다.
- quirks 모드에서 flex 컨테이너인 `<body>`의 아이템은 `height`나 세로 `flex-basis`가 `%`면 `auto`로 본다(Chrome은 창의 높이로 계산한다). 가로 방향이고 내용이 창보다 높으면 Chrome은 아이템을 창 높이에 맞추고, 여기서는 내용 높이에 맞춘다. `<body>` 맨 위의 `<p><a style='margin:0 4px'></a></p>`은 위 마진이 남는다(Chrome은 없앤다).
- `hidden=until-found`는 `[hidden]`처럼 상자를 없앤다. Chrome은 상자를 남기고 내용만 숨긴다(높이 0, 패딩과 배경은 보인다).
- 열린 `<dialog>`는 가운데에 놓이지 않는다.
- `z-index: 1.0`을 받는다(CSS에서는 정수가 아니다).
- `bolder`와 `lighter`는 부모의 굵기를 보지 않는다(그리는 굵기가 둘뿐이라 보통 보이지 않는다).
- 모양이 `none`인 부모의 테두리 폭을 `inherit`하면 3px이다. `currentcolor`가 든 그라디언트를 `inherit`하면 부모의 글자색이다(Chrome은 자기 글자색).
- `display: inline`인 `<button>`, `<input>`, `<select>`, `<textarea>`는 `inline-block`이다. Chrome은 `all: unset` 뒤(`appearance: none`)의 체크 상자와 라디오를 크기 없는 인라인으로 두고, 그런 컨트롤의 자식이 `display: inherit`하면 `inline`을 받는다.
- `all: revert`와 `all: revert-layer`는 다른 속성의 `revert`처럼 버린다. `--a: red`일 때 `all: var(--a)`는 `unset`이다(Chrome은 `red`를 받는 속성마다 `red`로 한다).
- `font: menu` 같은 시스템 글꼴은 초기값이다.
- 색이 다른 테두리로 만든 삼각형에 `border-radius`가 있으면 네모로 나온다.
- 대체 글꼴에는 굵은 면이 없다. 굵은 한글은 보통 굵기다. 대체 면은 하나라 한글 글꼴에 없는 글자는 빈 네모다.
- 낱말은 자르지 않은 자리에 그린다(자르면 `deco`에서 글리프 하나가 옮겨 간다. INLINEBOX가 자른 자리를 쓸 때 다시 본다). 고르지 않게 나눈 flex의 몫은 남은 1/64px이 Chrome과 다른 아이템에 갈 수 있다.
- 투명한 인라인은 배경, 테두리나 그림자가 있으면 줄마다 한 그림이고(줄끼리 겹친 곳은 비친다), 없으면 PLAN-M2.md 3.6절대로 낱말마다 따로 그린다. `z-index`가 있는 인라인도 낱말과 조각마다 따로 그린다.
- `box-shadow`만 있는 빈 `<span>`이 줄에 혼자 있으면 그리지 않는다(줄이 생기지 않는다).
- float 바로 앞에서 열리는 인라인에 `edge`가 있고 뒤의 글이 float 옆에 들어가지 않으면, 줄이나 float의 자리가 다를 수 있다(Chrome은 줄을 내리면서 float를 다시 놓는다). 닫히는 인라인 끝의 보존된 공백, 들여쓰기와 float가 함께일 때의 최소 폭도 그렇다.
- 줄 끝을 넘은 곳에서 만난 `absolute` 상자의 정적 위치는 다를 수 있다: 공백만 넘쳤을 때, 또는 자리를 차지하는 빈 인라인 바로 뒤일 때.
- 줄 끝의 음수 마진은 최대 폭을 줄이지 않는다(Chrome은 그만큼 좁다).
- 블록이 쪼갠 인라인은 좌우의 `edge`가 더해서 0이면 끝 상자를 남기지 않는다(`ends_show`. 배경이나 테두리가 있으면 남긴다). 쪼개진 인라인의 왼쪽 `edge` 바로 뒤가 블록이면 줄에 들어가지 않아도 그 줄에 남는다(Chrome에서는 그것만으로 다음 줄이 생긴다).
- 숫자로 적은 `line-height`는 1/64px 다를 수 있다(45px의 1.3배): 숫자를 `f32`로 읽는다. Chrome은 `p = n * 100`을 `f64`로 셈해 `cut(nearest(font_size) * p / 100)`이다.
- `<summary>`가 없는 `<details>`에 기본 제목이 없다. `tab-size`는 읽지 않고 언제나 8칸이다.
- 사용자 영역(U+E000–F8FF)의 글자는 글꼴에 없으면 폭 0으로 그리지 않는다. 아이콘 글꼴을 쓰는 페이지(16쪽)에서 빈 네모보다 낫다.
- `overflow: clip`은 `hidden`과 같다. 그래서 그런 블록이 든 inline-block의 기준선도 블록의 아래 끝이다(Chrome은 `clip`이면 마지막 줄의 것).
- 둥글게 자르는 상자가 9겹 이상이면 바깥 것은 네모로 자른다(가까운 8겹만 둥글다).
- 256px보다 작은 글자는 그리기 예산에 넣지 않는다.
- `overflow-wrap`이 낱말을 `-`나 `–` 바로 앞에서 자르면, Chrome은 다음 줄의 `-` 뒤에서 나누지 않는다(좁은 셀의 전화번호 `1234-5678`이 `1234`, `-567`, `8`). 여기서는 그 뒤에서도 나눈다.
- `vertical-align: top`이나 `bottom`인 상자가 줄의 나머지보다 높고, 그 안에 칠해졌거나 비었거나 `edge`나 원자 상자가 있는 인라인이 있으면, Chrome은 줄을 그것에도 맞춘다. 여기서는 CSS 2.1대로다.
- `vertical-align: middle`의 x 높이는 DejaVu의 힌팅 값이다. 다른 글꼴과 52px 위에서는 0.5px까지 다르다.
- 요소 너머로는 커닝하지 않는다: `<mark>greedily</mark>.`의 mark가 Chrome에서 2.28px 좁다(페이지 `article`이 `KERN`을 기다린다. 아직 없는 패키지다).
- `<img align="top">`, `middle` 등은 듣지 않는다(`hints.rs`). `<iframe>` 등도 같다.
- `<iframe>`, `<video>`, `<canvas>`, `<embed>`, `<object>`, `<audio controls>`는 자리와 상자(배경, 테두리)만 있다. Chrome이 불러오지 못한 `<iframe>`에 칠하는 회색(`#ddd`), 재생 단추, `poster`는 그리지 않는다. `<iframe>`의 `inset` 테두리는 Chrome의 기본 색으로 고정해서, 페이지가 `border-color`만 바꾸면 밝은 변과 어두운 변이 없다.
- 내용이 있는 `<object>`는 언제나 그 내용이다(Chrome은 불러오면 `data`를 보인다). 내용이 없는 것은 `type`이 무엇이든 자리가 있다(Chrome은 `text/html`이나 이미지를 불러오지 못하면 자리도 없다). `<embed hidden>`은 상자가 없다(Chrome은 빈 줄을 남긴다).
- `width`와 `height` 속성이 다 있는 `<video>`에 CSS가 `width: auto; height: auto`를 주면 Chrome은 폭을 가득 채우고, 여기서는 300px이다. quirks 모드의 셀에서 `<video>`와 `<audio>` 옆의 글은 나뉜다(Chrome은 이미지처럼 붙여 둔다).
- 논리 속성은 언제나 왼쪽에서 오른쪽, 위에서 아래다: `direction`과 `writing-mode`를 읽지 않는다. `border-start-start-radius` 등은 없다(`border-top-left-radius` 등 모서리 하나의 속성도 아직 없다).
- `<body>`의 `vlink`와 `alink`는 읽지 않는다: 방문했거나 누르고 있는 링크가 없다.
- 빈 블록만 든 `<li>`의 마커는 내용 폭에 맞춘 상자(float, flex 아이템, 셀)의 폭에 들지 않는다(Chrome은 점의 폭 7px을 더한다). 인라인이 쪼개진 높이 있는 블록(`<li><a><div style="height:5px">`)은 마커와 같은 줄로 내려가지 않는다. 빈 `<table>`이나 블록인 이미지(`<iframe>` 등도)만 든 `<li>`에는 마커도 그 자리도 없다. 세로 flex 아이템인 `<li>`는 마커보다 낮게 줄어든다. `height: 0`이고 빈 블록이 든 `<li>`의 다음 항목은 16px 위에 있다.
- `<li>`는 `display: block`이어도 목록의 항목이다(Chrome에서는 마커가 없다): `height: 1px`이고 빈 블록이 든 것은 19px 높이이고(Chrome 1px), `<hr>`만 든 것도 그렇다(Chrome 2px). `list-style: none`이면 같다. 385쪽 가운데 그런 `<li>`에 점이 보이는 쪽은 하나다.
- quirks 모드에서 목록 밖의 `<li>`는 첫 내용이 블록이면 마커가 한 줄을 차지하지만, 점은 항목의 왼쪽 밖에 있다(Chrome은 안쪽에 둔다). 첫 내용이 글이면 Chrome은 글을 점의 폭만큼 민다. `display: block`인 것에도 그 줄이 있다(Chrome은 없다).
- quirks 모드에서 높이를 모르는 상자 안의 이미지는 `min-height`와 `max-height`의 `%`를 바깥 높이로 계산한다. Chrome은 깨진 이미지에만 그렇게 한다(`<iframe>` 등은 Chrome과 같다).
- `<svg>` 안의 `<iframe>`, `<video>`, `<canvas>`, `<audio>`, `<object>`는 상자가 없다. `<svg>` 자체의 자리가 없는 것은 그대로다.
- 블록이 쪼갠 인라인이 다음 줄에서 닫히면 그 줄의 높이에 들지 않는다.
- 비었거나 float만 든 인라인은, 뒤의 낱말이 다음 줄이나 float 아래로 내려갈 때 Chrome과 다른 줄의 높이에 들 수 있다(`vertical-align`이나 `line-height`가 있으면 보인다).
- 첫 블록이 flex 컨테이너이거나 안쪽 목록의 `<li>`이면 마커가 없다(`boxtree.rs`의 `insert_marker`). 첫 블록이 반투명하면 마커도 함께 반투명하다.
- `content`의 `counter()`, `counters()`와 그림(`url()`, 그라디언트)은 아무것도 보이지 않는다. 상자는 남는다.
- 따옴표는 언제나 “ ” ‘ ’이다: `quotes`와 `lang`을 보지 않는다.
- `attr()`에 형(`type()`, `px` 등)을 적으면 상자가 없다. `raw-string`과 글자열로 된 대체값은 읽고, 다른 대체값(`attr(a, attr(b))`, `attr(a, open-quote)`)은 상자를 없앤다. 대체값의 `var()`는 쓰이지 않아도 값이 있어야 한다. `--x: attr(a)`는 `--x`를 정한 요소가 아니라 상자를 가진 요소의 속성을 읽는다.
- `<input>` 가운데 `checkbox`와 `radio`에만 `::before`와 `::after`가 있다. Chrome은 날짜, `range`, `color`, `file`에도 만든다.
- `::before`와 `::after`의 글이 페이지에서 4 MiB를 넘으면 그 뒤의 상자는 비어 있다.
- `border` 속성의 `outset`·`inset` 색은 검은 글자일 때의 Chrome 색으로 고정한다. 글자색이나 `border-color`가 다른 표에서는 밝은 변과 어두운 변이 다르다.
- 행이나 묶음의 그라디언트는 셀마다 처음부터 되풀이한다. Chrome은 행 전체에 하나를 칠한다.
- `<col>`과 `<colgroup>`의 배경은 칠하지 않는다.
- 셀이 시작하지 않는 열에 있는 `<col min-width>`는 세지 않는다. Chrome은 합쳐진 열의 것을 표의 폭에 더한다.
- `overflow: hidden`인 표의 캡션은 표의 테두리 폭만큼 잘린다.
- `height`가 있는 빈 셀의 기준선이 Chrome과 다르다.
- `display: table-row`에서 셀 뒤에 오는 `absolute` 상자의 정적 위치가 Chrome과 다르다.
- `<tr>`의 `overflow: hidden`은 자르지 않는다.
- `frame`, `bordercolor` 속성과 `empty-cells`는 읽지 않는다. `rules="groups"`는 묶음 사이의 선을 그리지 않는다.
- 붙은 테두리: `hidden`은 `none`과 같다(그래서 `border` 없는 `rules`의 바깥 선이 남는다). 안쪽 선이 굵을 때 Chrome이 표의 오른쪽 테두리를 넓히는 것은 따르지 않는다. 셀이 빠진 행에서는 선이 다를 수 있다. 한 페이지에서 셀 자리가 2,000,000개를 넘으면 그 뒤의 표는 셀마다 테두리를 따로 그린다.
- 블록이 쪼갠 `position: relative` 인라인의 `left`·`top`은 그 안의 블록을 옮기지 않는다. 줄이 없는 곳에 있는 빈 인라인이 `absolute` 상자의 기준일 때, 그 인라인의 `vertical-align`은 자리에 들지 않는다.
- `position: relative`인 인라인 요소에서 `absolute` 상자 뒤에 오는 글은 그 상자 위에 그려진다. Chrome은 `z-index`가 없어도 상자를 글 위에 그린다(`::before`로 만든 덮개). 여러 줄에 걸친 반투명한 인라인에서는 뒤의 줄이 앞 줄의 상자 위로 비친다.
- `<col style="min-width:40px" span=2>` 옆에 `%` 폭의 `<col>`이 있으면 auto 표의 폭이 Chrome보다 좁다.
- 폼 컨트롤은 Chrome의 모양이 아니라 1px 테두리의 단순한 상자다. 글꼴은 DejaVu Sans 13.333px이라 폭을 적지 않은 단추의 폭이 Chrome과 다르다.
- 컨트롤에 없는 그림: `<select>`의 화살표(자리는 있다), 체크 표시(체크된 상자는 파란 바탕만), `range`·`color`·`file`의 모양, 목록에서 고른 줄의 배경과 굵은 묶음 이름. `progress`와 `meter`는 보통 인라인이다.
- `::placeholder`를 읽지 않는다: 언제나 `#757575`다. 날짜와 시각은 `value`에 적힌 그대로 보인다.
- 입력란의 폭은 Arial, DejaVu Sans, 고정폭 글꼴의 것뿐이고 다른 글꼴은 Arial로 센다. `number`의 `min`과 `max`는 폭을 바꾸지 않는다. 굵은 Arial에서 1px 다를 때가 있다.
- `<textarea>`는 1,000줄까지다. 한 페이지에서 컨트롤의 글이 4 MiB를 넘으면(줄마다 16바이트) 그 뒤의 것은 비어 있다.
- `<fieldset>`의 위 테두리는 상자의 위 끝에 있고 `<legend>` 자리에서 끊기지 않는다. Chrome은 `<legend>`의 가운데 높이에 그린다. `<legend>`의 `text-align`과 `auto` 마진은 자리를 바꾸지 않고, flex인 `<fieldset>`에서는 테두리에 걸치지 않는다.
- 세로 flex와 늘어나는 가로 flex에서도 체크 상자는 13px이다. 글보다 낮은 `<select>`의 기준선, 빈 목록의 높이, `%` 폭의 체크 상자가 든 표의 폭은 Chrome과 몇 px 다르다.

## 3. 인터페이스

PLAN.md 3절과 PLAN-M2.md 3절에 더해지거나 바뀌는 것만 적는다. 규칙은 같다: `pub`과 여기 적힌 `pub(crate)`를 바꾸려면 이 문서를 먼저 고친다. 새 크레이트는 없다.

### 3.1 `starfish_dom`, `starfish_html`

```rust
impl Document {
    /// `child`(부모가 없는 노드)를 `before` 앞에 넣는다. `None`이면 `append_child`와 같다.
    pub fn insert_before(&mut self, parent: NodeId, child: NodeId, before: Option<NodeId>);
}
```

TREE가 더한다(표 앞으로 내보내는 데 쓰고, PSEUDO가 다시 쓴다). `starfish_html`의 공개 함수는 그대로다.

### 3.2 `starfish_css`

```rust
/// `@media`가 묻는 것: 폭과 높이(px). 화면이고, 가리킬 도구가 없고, 밝고, 1px이 1px이다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Media { pub width: f32, pub height: f32 }          // Default: 800 × 600

/// `@media` 블록은 여기서 판정한다: 맞으면 규칙을 그 자리에 펴고, 아니면 버린다. 모델에 조건이 남지 않는다.
pub fn parse_stylesheet_for(css: &str, media: &Media) -> Stylesheet;
/// `<style media>`와 M3의 `<link media>`에 쓴다. 빈 글은 참, 못 읽는 질의는 거짓.
pub fn media_matches(query: &str, media: &Media) -> bool;
// `parse_stylesheet(css)`는 남는다: `parse_stylesheet_for(css, &Media::default())`.

#[derive(Debug, PartialEq, Eq)]
pub enum Combinator { Descendant, Child, Next, Later }        // 뒤의 둘: `+`, `~`

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttrOp { Exists, Equals, Word, Dash, Prefix, Suffix, Contains }

/// `name`은 소문자. `Exists`면 `value`는 비어 있다.
#[derive(Debug)]
pub struct AttrTest { pub name: String, pub op: AttrOp, pub value: String, pub ignore_case: bool }

#[derive(Debug)]
pub enum Pseudo {
    Root,
    Empty,
    /// `an+b`. `:first-child`는 `{ 0, 1, false, false }`, `:only-child`는 앞뒤로 둘이다.
    Nth { a: i32, b: i32, of_type: bool, from_end: bool },
    Link,
    Checked,
    Disabled,
    Enabled,
    PlaceholderShown,
    /// 복합 셀렉터만 받는다. 결합자가 있는 것은 목록에서 뺀다.
    Not(Vec<Compound>),
    /// `:is`와 `:where`. 특이도는 만들 때 이미 셌다.
    Is(Vec<Compound>),
    /// 문법에는 맞지만 여기서는 언제나 맞지 않는 것.
    Never,
}

#[derive(Debug)]
pub struct Compound {
    pub tag: Option<String>, pub universal: bool, pub ids: Vec<String>, pub classes: Vec<String>,   // M1
    pub attrs: Vec<AttrTest>,
    pub pseudos: Vec<Pseudo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PseudoElement { Before, After }
// `Selector`에 `pub pseudo: Option<PseudoElement>`가 는다.
```

모르는 이름(`:foo`, `::foo`)은 지금처럼 규칙 전체를 버린다. 아는데 그릴 수 없는 의사 요소(`::selection`, `::placeholder`, `::marker`, `::first-line`, `::first-letter`, 모든 `::-webkit-*`)는 `Never`가 된다: `a, a::selection { … }`가 `a`를 잃지 않는다. `::-moz-*`와 `::-ms-*`는 Chrome처럼 규칙을 버린다. `:not`과 `:is`의 겹침은 8까지다.

### 3.3 `starfish_style`

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    Px(f32), Percent(f32), Auto,
    /// `percent %`와 `px`의 합. 둘 가운데 하나뿐이면 `Px`나 `Percent`로 만든다.
    Calc { percent: f32, px: f32 },
}
impl Length {
    /// 기준이 있어야 풀리는가: `Percent`나 `Calc`. `matches!(l, Length::Percent(_))`를 대신한다.
    pub fn has_percent(self) -> bool;
}
/// 뒤의 셋은 `<center>`와 `align=`의 것(Chrome의 `-webkit-center` 등): 글은 앞의 셋과 같고, 폭이 남고 `auto` 마진이 없는
/// 블록 자식도 그쪽으로 옮긴다. 상속하며, 저자의 `text-align`이 보통 값으로 되돌린다.
pub enum TextAlign { Left, Right, Center, Justify, LeftBlocks, RightBlocks, CenterBlocks }

pub enum Display {
    Block, Inline, InlineBlock, Flex, InlineFlex, None,       // M2
    Table, InlineTable, TableCaption, TableHeaderGroup, TableRowGroup, TableFooterGroup, TableRow, TableCell,
    TableColumnGroup, TableColumn,
}
pub enum WhiteSpace { Normal, Nowrap, Pre, PreWrap, PreLine }
impl WhiteSpace {
    pub fn keeps_spaces(self) -> bool;      // Pre, PreWrap
    pub fn keeps_newlines(self) -> bool;    // Pre, PreWrap, PreLine
    pub fn wraps(self) -> bool;             // Nowrap, Pre가 아님
}
pub enum TextTransform { None, Uppercase, Lowercase, Capitalize }
pub enum WordBreak { Normal, BreakAll, KeepAll }
pub enum OverflowWrap { Normal, BreakWord, Anywhere }
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VerticalAlign { Baseline, Sub, Super, TextTop, TextBottom, Middle, Top, Bottom, Length(Length) }
/// `visible`이 아닌 것은 모두 `Hidden`. 두 축 가운데 하나라도 그러면 그렇다.
pub enum Overflow { Visible, Hidden }
/// 레이아웃이 폼 컨트롤에 대해 알아야 하는 것. `None` 말고는 저마다 자기 서식 문맥을 갖고, `Fieldset` 말고는 블록이어도
/// 내용만큼만 넓다. `Button`과 `Field`(한 줄 입력란, `<select>`, 체크 상자)는 내용이 높이의 가운데에 있고, `Field`와
/// `Area`(`<textarea>`, 목록)는 `%` 폭이면 둘레의 최소 폭을 늘리지 않는다. `Legend`는 `Fieldset`의 첫 `<legend>`다.
pub enum Control { None, Button, Field, Area, Fieldset, Legend }

/// 요소의 `--name` 값들: 자기 것과, `around`를 따라 물려받은 것. 복사하지 않고 부모의 것을 가리킨다.
#[derive(Debug, PartialEq)]
pub struct CustomProps { own: Vec<(String, Option<String>)>, around: Option<Rc<CustomProps>> }
```

`ComputedStyle`에서 바뀌는 필드와 새 필드(주석은 초기값):

```rust
pub border_style: [BorderStyle; 4],     // 위, 오른쪽, 아래, 왼쪽. None (M2: 하나). `BorderStyle`은 M2 그대로 `None`, `Solid`
pub border_color: [Rgba; 4],            // 글자색 (M2: 하나)
// 상속 안 함
pub border_is_current_color: [bool; 4], // true. 테두리 색을 `inherit`하는 자식은 자기 글자색을 쓴다
pub background_is_current_color: bool,  // false. 배경을 `inherit`하는 자식은 자기 글자색을 쓴다
pub vertical_align: VerticalAlign,      // Baseline
pub z_index: Option<i32>,               // None (`auto`)
pub overflow: Overflow,                 // Visible
pub table_fixed: bool,                  // false
pub native: bool,                       // false. `appearance`가 `none`이 아니다(초기값이 `none`이고, UA가 컨트롤에 `auto`)
pub control: Control,                   // None. cascade가 아니라 `make_controls`가 정한다
// 상속함
pub italic: bool,                       // false (`oblique`도 true)
pub visible: bool,                      // true (`collapse`는 false)
pub white_space: WhiteSpace,            // Normal
pub text_transform: TextTransform,      // None
pub word_break: WordBreak,              // Normal
pub overflow_wrap: OverflowWrap,        // Normal
pub border_collapse: bool,              // false
pub letter_spacing: f32,                // 0.0
pub text_indent: Length,                // Px(0.0)
pub border_spacing: [f32; 2],           // [0.0, 0.0] (가로, 세로. UA가 `table`에 2px)
pub custom: Option<Rc<CustomProps>>,    // None
```

```rust
/// 엔진이 부르는 것: `style_tree`에 뷰포트의 크기와 생성된 내용을 더한 것.
/// `style_tree(&Document, &[Stylesheet])`는 시험용으로 남는다(`Media::default()`, 생성된 내용 없음).
pub fn style_page(doc: &mut Document, author_sheets: &[Stylesheet], media: &Media) -> StyledTree;

// ---- values.rs ----
/// `EmContext`와 `em`, `rem` 인자를 대신한다. `font-size`를 읽을 때의 `em`은 부모의 것이다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Units { pub em: f32, pub rem: f32, pub vw: f32, pub vh: f32 }
/// `length_pct`를 대신한다. 함수는 VALUES가 채운다. 음수의 판정은 계산한 값으로 하되 `calc()`의 음수는 0이 된다.
pub(crate) fn length(c: &Component, units: &Units) -> Option<Length>;
/// 수와, 결과가 수인 `calc()`(`line-height`, `opacity`, `flex`, `z-index`).
pub(crate) fn number(c: &Component) -> Option<f32>;

// ---- vars.rs ----
impl CustomProps { pub fn get(&self, name: &str) -> Option<&str>; }
/// 값 하나와 그 안의 치환 결과의 한도(바이트).
pub(crate) const MAX_VALUE: usize = 64 * 1024;
/// `raw`의 `var()`를 모두 푼다. `None`은 "계산할 때 무효": 그 속성은 `unset`이 된다.
/// 만든 바이트를 `spent`에 더하고, 페이지 전체에 16 MiB를 넘으면 `None`이다. 값마다 처음 64바이트는 세지 않는다:
/// 요소 10만 개가 저마다 짧은 값을 가질 수 있다.
pub(crate) fn substitute(raw: &str, props: Option<&CustomProps>, spent: &mut usize) -> Option<String>;
/// 푼 것의 기억: 선언의 번호마다 마지막에 쓴 목록과 푼 선언. 페이지에 하나이고 `spent`도 여기 있다. 컴포넌트만이
/// 아니라 선언인 것은 `font`와 `font-family`에 글이 필요해서다(`Red`는 컴포넌트에서 색이다). `spent`는 글과 컴포넌트를
/// 다 센다. `var()`가 없는 선언은 여기 오지 않고 베끼지도 않는다.
#[derive(Default)]
pub(crate) struct VarCache { read: BTreeMap<usize, (Option<Rc<CustomProps>>, Option<Rc<Declaration>>)>, spent: usize, .. }
impl VarCache {
    pub(crate) fn declaration(&mut self, place: Option<usize>, decl: &Declaration, props: Option<&Rc<CustomProps>>) -> Option<Rc<Declaration>>;
    /// 요소의 목록. `declared`는 그 요소의 `--*` 선언들이고 이름마다 마지막 것이 이긴다. `places`(그 번호들)와 `around`가
    /// 같은 요소는 같은 `Rc`를 받으므로, 같은 클래스가 변수를 정하는 요소들도 `declaration`의 기억을 나눠 쓴다.
    pub(crate) fn custom(&mut self, places: Option<Vec<usize>>, declared: &[&Declaration], around: Option<&Rc<CustomProps>>) -> Option<Rc<CustomProps>>;
}
// cascade.rs의 `cascade()`: `root_font_size: f32` 대신 `units: Units`를, 그리고 `families` 뒤에 `vars: &mut VarCache`를 받는다.
// VALUES가 둘 다 배선한다(VARS 전에는 `VarCache`를 쓰지 않는다).
// properties.rs: 그 속성이 값을 받았는가를 돌려준다. `effects::apply`도 같다.
pub(crate) fn apply_declaration(..) -> bool;

// ---- generate.rs ----
pub(crate) struct Generated { pub of: NodeId, pub first: bool, pub text: String, pub style: Rc<ComputedStyle> }
/// cascade가 끝난 뒤 생성된 상자마다 DOM에 요소를 하나 만들어 넣고 그 스타일을 `styles`에 더한다.
pub(crate) fn generate(doc: &mut Document, made: Vec<Generated>, styles: &mut Vec<Option<Rc<ComputedStyle>>>);

// ---- controls.rs ----
/// `generate` 뒤에 컨트롤이 보이는 것을 `::value` 같은 상자로 `doc`에 넣고, 컨트롤의 `control`과 모양을 정한다.
pub(crate) fn make_controls(doc: &mut Document, styles: &mut Vec<Option<Rc<ComputedStyle>>>);
```

- REST가 `starfish_style::integer(&str) -> Option<u32>`(HTML의 정수 속성)를 공개한다. 레이아웃이 `<canvas>`와 `<video>`의 크기를 읽는 데 쓴다.
- **생성된 상자는 진짜 DOM 노드다.** 이름이 `::before`나 `::after`인 요소와 그 안의 글자 노드를 첫 자식과 마지막 자식으로 넣는다. 셀렉터는 이미 다 맞춘 뒤라 영향이 없고, HTML에서는 그런 이름이 나올 수 없다. 이 노드의 번호는 문서 순서가 아니고(끝에 붙는다), `dump style`에는 줄이 는다. 레이아웃과 페인트는 상자의 스타일을 언제나 `NodeId`로 찾으므로 `BoxStyleRef`에 갈래를 더하지 않아도 되고 고칠 코드가 없다. 폼의 `value`도 같은 길로 글자가 된다.
- **`var()`가 든 선언**은 cascade에서 이긴 뒤에 풀어 `parse_components`로 다시 읽는다. 결과는 `VarCache`가 (선언의 번호, `CustomProps`의 `Rc`가 같은지)로 기억해서 모든 요소가 `:root`의 것을 나눠 쓰는 보통 페이지에서는 선언마다 한 번만 읽는다. `font-size`를 먼저 적용하는 순서는 그대로다.
- **푼 값이 틀려도 `unset`이다.** `substitute`가 `None`일 때만이 아니라, 푼 결과를 속성이 받지 않을 때도 그렇다: `color: red; color: var(--w); --w: 10px`은 빨강이 아니라 물려받은 색이다(Chrome에서 측정). 그래서 `apply_declaration`과 `effects::apply`가 받았는지를 돌려준다. `var()`가 없는 틀린 선언은 지금처럼 버린다.
- **`CustomProps`는 물려받은 것과 같은 값을 담지 않는다.** 푼 값이 `around`의 것과 같으면 `own`에 넣지 않고, 남는 것이 없으면 부모의 `Rc`를 그대로 쓴다. `* { --tw-…: … }`로 50개를 정하는 흔한 모양에서 요소마다 목록이 생기면 요소 10만 개에 557 MB다(리뷰의 측정). `own`은 이름순이고 이분 탐색한다.
- `parser.rs`는 이름이 `--`로 시작하는 선언에서 세 가지를 다르게 한다(지금은 셋 다 틀리다): 이름의 대소문자를 지키고, 빈 값 `--x: ;`를 남기고, 값 안의 `{}`를 받는다.
- **형제 공유.** `Subject`가 비교하는 것에, 시트의 어느 셀렉터가 보는 속성들의 값과(그런 셀렉터가 있을 때만) 형제 사이의 자리, 앞 형제에서 온 표시, 비었는지(`:empty`)를 더한다. 저마다 그런 셀렉터가 있을 때만이다. **UA 시트에는 구조 셀렉터를 쓰지 않는다**: 모든 페이지에서 공유가 준다. 스타일을 나눠 쓰는 형제도 `attr()`의 글은 요소마다 따로 읽는다. 구조 셀렉터가 있는 페이지에서 공유가 줄어드는 것은 받아들인다.
- `+`와 `~`는 지금의 비트 표시(`Marks`)에 "바로 앞 형제"와 "앞 형제 가운데 하나"의 두 줄을 더해 푼다. 되돌아가 찾지 않으므로 비용은 여전히 요소 × 복합 셀렉터다. 형제 사이의 번호는 부모마다 한 번에 센다.
- **메모리.** `ComputedStyle`은 320바이트에서 504바이트(rustc 496)가 된다(측정: 필드를 실제로 넣은 사본에서). `Length`가 8에서 12바이트가 되는 몫이 100이다. 요소 10만 개가 저마다 다른 스타일을 갖는 페이지는 지금 401 MB이고(측정) 약 18 MB, 5 %가 는다. 그래서 필드를 `Rc`로 묶지 않는다: 접근하는 곳을 모두 바꾸는 값에 비해 얻는 것이 적다. `size_of::<ComputedStyle>() <= 512`를 시험으로 두고, 넘기려면 먼저 묶는다.

### 3.4 `starfish_font`, `starfish_raster`, `starfish_paint`, `starfish_engine`

```rust
// starfish_font
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontSpec { pub mono: bool, pub weight: u16, pub italic: bool, pub size: f32, pub letter_spacing: f32 }
pub enum FaceId { Regular, Bold, Mono, MonoBold, Fallback }     // Fallback은 FALLBACK이 더한다

/// 목록에서 처음 나온 아는 이름이 고정폭인가: `monospace`, `ui-monospace`, `Courier`, `Courier New`, `Consolas`, `Menlo`,
/// `Monaco`, `DejaVu Sans Mono`. `sans-serif`, `serif`, `DejaVu Sans` 등이 먼저면 아니다.
pub fn is_mono(family: &[String]) -> bool;

impl FontDb {
    pub fn from_bytes(regular: Vec<u8>, bold: Option<Vec<u8>>) -> Result<FontDb, FaceError>;    // 그대로
    pub fn with_mono(self, regular: Vec<u8>, bold: Option<Vec<u8>>) -> Result<FontDb, FaceError>;
    // `weight: u16, size: f32`를 받던 것들
    pub fn face_for(&self, font: &FontSpec) -> FaceId;
    pub fn shape(&self, text: &str, font: &FontSpec) -> Vec<ShapedGlyph>;
    pub fn advance_width(&self, text: &str, font: &FontSpec) -> f32;
    pub fn line_metrics(&self, font: &FontSpec) -> FontMetrics;
    /// `x`의 높이(px). `vertical-align: middle`에 쓴다.
    pub fn x_height(&self, font: &FontSpec) -> f32;
    // `italic`이면 윤곽을 `x += y / 4`로 기울인다(레퍼런스와 Chrome의 합성 이탤릭).
    pub fn glyph_outline(&self, face: FaceId, italic: bool, glyph_id: u16, size: f32) -> Option<(Vec<PathSeg>, f32)>;
    pub fn rasterize_indexed_glyph(&self, face: FaceId, italic: bool, glyph_id: u16, size: f32) -> GlyphBitmap;
    pub fn glyph_box(&self, face: FaceId, italic: bool, glyph_id: u16, size: f32) -> Option<[f32; 4]>;

    // ---- FALLBACK ----
    /// 자기 면에도 보통 면에도 없는 글자를 그릴 면.
    pub fn with_fallback(self, data: Vec<u8>) -> Result<FontDb, FaceError>;
    /// `text`에 대체 면으로 그리는 글자가 있으면 그 면의 메트릭.
    pub fn fallback_metrics(&self, text: &str, font: &FontSpec) -> Option<FontMetrics>;
}
```

`letter_spacing`이 0이 아니면 합자를 만들지 않고 글자마다 뒤에 더한다. 고정폭 파일이 없으면 보통 면으로 그린다. `cli`의 인자는 늘지 않는다: 고정폭은 기본 경로(`/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf`, `-Bold`)에서만 찾는다. `decoration.rs`가 면을 `bool`로 기억하는 곳은 `FaceId`로 바꾼다.

```rust
// starfish_raster
impl Pixmap {
    /// 그 뒤의 그리기를 이 안으로 자른다(페이지 좌표. `None`이면 버퍼 전체). `round`의 coverage를 모두 곱한다.
    /// 모든 그리기가 `paint_area`를 지나므로 거기 한 곳에서 한다. `clip()`은 버퍼와 이것의 겹친 곳이다.
    /// 마스크는 **모서리의 네모 넷에만** 만든다: 그 밖의 coverage는 255다.
    pub fn set_clip(&mut self, clip: Option<[i32; 4]>, round: Vec<RoundRect>);
}

// starfish_paint
pub enum PaintCmd {
    GlyphRun { origin: (f32, f32), text: String, font: FontSpec, color: Rgba, ascent: f32 },    // 바뀜
    /// `corners`는 그림(content 상자)의 모서리. 테두리와 패딩의 안쪽 반지름이다.
    Image { dest: Rect, corners: Corners, image: ImageId },                                      // 바뀜
    /// 여기부터는 이 안에만 그린다. **짝이 없는 상태 변경**이다: 다음 `Clip`이 대신한다. `rect`는 모든 조상의
    /// 겹친 곳, `round`는 그 가운데 둥근 것들(많아야 8. 더 많으면 바깥 것부터 각진 것으로 본다).
    Clip { rect: Option<Rect>, round: Vec<(Rect, Corners)> },
    // 나머지는 M2와 같다
}

// order.rs
pub(crate) enum Step {
    Open(f32), Close, Paint(BoxId, f32), Picture(BoxId),        // M2
    /// 다음 것들은 이 상자의 패딩 상자와, 그 상자를 자르는 모든 것으로 잘린다. 앞의 것과 다를 때만 나온다.
    Clip(Option<BoxId>),
}

// starfish_engine
pub struct FontPaths<'a> {
    pub regular: &'a str, pub bold: Option<&'a str>, pub mono: Option<&'a str>, pub mono_bold: Option<&'a str>,
    pub fallback: Option<&'a str>,      // FONT2가 필드를 만들고 FALLBACK이 읽는다
}
/// 대체 글꼴을 찾는 자리, 앞의 것이 먼저(4절의 FALLBACK).
pub const FALLBACK_PATHS: &[&str];
pub fn load_fonts(paths: &FontPaths) -> Result<FontDb, String>;
```

- **자르기는 스택이 아니라 상태다.** 그리는 순서는 상자의 겹침과 다르다: `overflow: hidden` 안의 `absolute`는 컨테이닝 블록이 밖이면 잘리지 않고, 안의 `relative`는 나중에 따로 그려진다. 그래서 `sort`가 상자마다 자기를 자르는 상자를 정해 두고(흐름 안의 것은 부모의 것, `absolute`는 가장 가까운 위치 지정된 조상의 것, `fixed`는 없음) 바뀔 때만 명령을 낸다. 한 줄로 이어지므로 512겹이어도 상자마다 O(1)이다.
- **`emit_box`는 트리를 받는다**: `emit_box(tree: &BoxTree, b, style, background, out)`. 캡션은 자식을, 행의 배경은 셀의 자리를 보아야 한다. 부르는 곳이 `display.rs`라 웨이브 2에 그 파일을 가진 FONT2가 인자를 미리 넘기고(아직 쓰지 않는다), TABLE은 `effects.rs`만 고친다. 행과 묶음은 자기 셀들의 테두리 상자마다 배경을 한 번씩 칠한다.
- **자르기와 칠하기 예산**(PR #42의 `LIMITS.work`). `cost()`는 페이지가 아니라 **지금 자르는 사각형** 안의 픽셀을 세므로 잘린 것은 싸진다. `Clip` 자체도 센다: 모서리의 네모 넷의 픽셀마다 4 ns. 예산을 넘으면 각진 것으로 자른다. 페이지 전체를 덮는 마스크를 만들면(800 × 20,000에 21 ms, 리뷰의 측정) 둥근 상자 안의 둥근 카드 1만 개에 약 210초라서, 모서리에만 만드는 것과 예산에 넣는 것이 둘 다 필요하다.
- **둥근 이미지**는 `Image`를 그리기 앞뒤에 그 모서리로 잠깐 자르는 것이다. 새 그리기 코드가 없다.
- 레이어의 버퍼에도 같은 상태를 건다. 레이어 안의 것은 이미 잘려 있으므로 합성할 때는 자르지 않는다.
- **그리는 순서**(PLAN-M2.md 3.6절에 더해지는 것): `z_index`가 있고 위치 지정되었거나 flex 아이템인 상자는 쌓임 맥락이다. 맥락의 목록을 `z-index`로 안정 정렬해서 음수는 맥락 자신의 배경 다음, 블록들 앞에, `auto`와 0은 지금의 자리에, 양수는 그 뒤에 그린다. `visible`이 `false`인 상자는 배경·테두리·글자를 건너뛰되 자식은 본다.
- **디스플레이 덤프.** 새 줄 `C`(자르기), 둥근 이미지의 `I` 뒤에 모서리 8개, 그리고 보통이 아닌 글꼴의 글자는 `T` 대신 `U`. 똑바른 DejaVu Sans의 줄은 형식이 M1과 같아서 M1·M2의 벡터가 그대로 쓰인다(CUT이 다시 만드는 셋 포함).

### 3.5 `starfish_layout`

공개 부분:

```rust
/// `BoxKind::InlineBox`가 **배치가 끝난 트리에도 남는다**: 그릴 것이 있는 인라인 요소의 줄마다 조각 하나.
/// `LineBox`의 자식이고 자식은 없다. 자기 첫 낱말 바로 앞에 있다. `dimensions`에는 그 조각에 있는 변만 있다.
pub struct LayoutBox {
    // M2의 필드들. `BoxKind::Image`는 `<iframe>`, `<video>` 등의 자리이기도 하다(REST).
    /// 인라인 조각: 왼쪽 끝과 오른쪽 끝이 여기 있는가. 그 밖의 상자는 `[true, true]`. 모서리와 테두리를 이것으로 정한다.
    /// **배치 전의** `InlineBox`에서도 뜻이 있다: 블록이 쪼갠 인라인이 자리를 차지하면 `build_children`이 앞에
    /// `[true, false]`, 뒤에 `[false, true]`인 빈 상자를 하나씩 남긴다.
    pub ends: [bool; 2],
    pub part: Option<TablePart>,
    /// 붙은 테두리 모델에서 셀과 표의 테두리. 있으면 스타일의 것 대신 쓴다(표의 패딩은 0이 된다).
    pub borders: Option<Box<CellBorders>>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TablePart { Table, Caption, Group, Row, Cell }
#[derive(Debug, Clone, Copy, PartialEq)]
/// `width`는 네 변에 놓인 선의 절반. `is_raised`인 셀은 선 위에 그린다. 표는 `lines`에 모든 선을 그릴 순서로 갖는다.
pub struct CellBorders { pub width: [f32; 4], pub is_raised: bool, pub lines: Vec<Line> }
/// 두 교차점 사이의 선. `rect`는 배치 뒤 표의 내용 상자 왼쪽 위에서 잰다.
pub struct Line { pub rect: Rect, pub color: Rgba, .. }

pub struct FontQuery<'a> { pub family: &'a [String], pub weight: FontWeight, pub italic: bool, pub size: f32, pub letter_spacing: f32 }
pub struct LineMetrics { pub ascent: f32, pub descent: f32, pub line_gap: f32, pub x_height: f32 }

pub trait TextMeasurer {
    // M2의 `measure`, `line_metrics`. 새 메서드는 기본 본문이 있어 시험의 구현을 고치지 않아도 된다.
    /// FALLBACK: `line-height: normal`인 줄은 이것도 담는다. 기본은 `None`.
    fn fallback_metrics(&self, text: &str, font: &FontQuery) -> Option<LineMetrics>;
    /// BREAK: `text`를 한 번 shaping 했을 때 글자마다의 폭(커닝 포함, 합자는 첫 글자에). 기본은 글자마다 `measure`.
    fn char_widths(&self, text: &str, font: &FontQuery) -> Vec<f32>;
}
```

파일 사이의 이음매. LINES가 `inline.rs`를 아래 다섯 파일로 나누면서 만들고 임시 본문으로 채운다. **임시 본문의 결과를 시험이 못박지 않는다**(M2에서 임시 값을 적은 시험이 다음 패키지를 막았다): 시험에 넣는 것은 최종 동작뿐이고, 아직 틀린 것은 시험하지 않는다.

| 파일 | 하는 일 | 마지막으로 고치는 패키지 |
|---|---|---|
| `inline.rs` | `layout_inline`, `Breaker`: 줄을 채움 | BREAK |
| `inline/run.rs` | `Run`: 인라인 하위 트리를 낱말과 곁다리로 편다 | BREAK |
| `inline/align.rs` | `Inlines`: 인라인 조상의 줄 높이와 기준선 | VALIGN |
| `inline/place.rs` | 줄 상자, 낱말, 조각, 마커를 놓음 | VALIGN |
| `inline/widths.rs` | `inline_widths`, `outer_widths` | BREAK |

```rust
// ---- text.rs ----
/// `after_letter`: 앞의 글이 낱말 중간에서 끝났는가(`capitalize`).
pub(crate) fn transform(text: &str, how: TextTransform, after_letter: bool) -> String;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bit<'a> { Word(&'a str), Space, Newline }
/// 글자 노드 하나를 조각으로. 보존하는 공백은 `Word`의 끝에 붙고, 접는 공백은 `Space` 하나다. 탭은 혼자 `Word("\t")`다.
pub(crate) fn split<'a>(text: &'a str, how: WhiteSpace, out: &mut Vec<Bit<'a>>);

// ---- linebreak.rs ----
/// 붙어 있는 두 글자 `a`와 `b` 사이에서 줄을 나눌 수 있는가. `before`는 `a`의 앞 글자, `after`는 `b`의 뒤 글자다(여는 따옴표와 `€(1`).
pub(crate) fn may_break(before: Option<char>, a: char, b: char, after: Option<char>, how: WordBreak) -> bool;

// ---- inline/run.rs ----
/// `Break(None)`은 보존된 줄바꿈, `Break(Some(clear))`는 `<br>`: `clear`는 `<br>`만 듣고, 줄 높이에 드는 인라인도
/// 앞의 것은 글자의 것, 뒤의 것은 `<br>`의 부모다. 앞뒤는 언제나 `can_break`다.
/// 탭은 글이 빈 `Text`다.
pub(super) enum Piece { Text(String), Atom(BoxId, f32), Break(Option<Clear>) }
pub(super) struct Word {
    pub(super) piece: Piece, pub(super) style: BoxStyleRef, pub(super) space_before: Option<BoxStyleRef>,
    /// `Inlines::all`에서 이 낱말을 바로 감싸는 인라인.
    pub(super) inline: usize,
    /// `space_before`의 폭.
    pub(super) space: f32,
    /// 공백이 앞 낱말과 한 글에 있는가, 낱말이 공백과(없으면 앞 낱말과) 한 글에 있는가. 폭은 글마다 1/64px로 올린다.
    pub(super) space_goes_on: bool, pub(super) goes_on: bool,
    /// 이 앞에서 줄이 끝날 수 있는가. `white-space`와 `may_break`가 정한다.
    pub(super) can_break: bool,
    /// 줄에 놓이기 전의 탭은 `width`가 공백 하나의 폭이다.
    pub(super) x: f32, pub(super) width: f32,
    /// `width` 가운데 끝에 있는 보존된 공백. 줄 끝을 넘어도 된다. 공백뿐인 낱말은 `width` 이상이다(`hang_after`).
    pub(super) hang: f32,
    /// 놓을 때 `inline`의 기준선이 줄의 기준선보다 얼마나 위인가.
    pub(super) rise: f32,
}
// 탭의 폭은 `add_words`와 `inline_widths`가 정한다. 탭 자리는 줄의 시작이 아니라 **블록 내용의 왼쪽 끝**부터 센다: `line.left + x`에서
// 다음 자리까지이고, 너무 가까우면(Chrome에서 0.9px 남았을 때) 그다음 자리다. 30px float 옆에서 탭 뒤의 글은 70.7이 아니라 40.7에 온다.
// `TextRun::text`에는 탭도 줄바꿈도 없다(글꼴에 있는
// 빈 네모가 그려진다). 탭의 `TextRun`은 글이 빈 채로 폭만 갖는다.
/// 낱말 사이에 있는 것 하나.
#[derive(Clone, Copy)]
pub(super) struct Aside {
    /// 바로 뒤 낱말의 번호.
    pub(super) word: usize,
    pub(super) what: What,
    /// 그 낱말 앞의 공백이 이것보다 앞에 있는가.
    pub(super) after_space: bool,
    /// 바로 뒤에 접혀 없어지는 공백이 더 있는가.
    pub(super) before_space: bool,
}
#[derive(Clone, Copy)]
pub(super) enum What {
    /// 인라인 상자의 시작과 끝. `edge`는 그쪽의 마진 + 테두리 + 패딩이고 줄에서 그만큼 자리를 차지한다.
    Open { node: NodeId, empty: bool, edge: f32 },
    Close { node: NodeId, edge: f32 },
    Out(BoxId),
}

// ---- inline/align.rs ----
pub(super) struct Inline {
    /// 기준선에서 위와 아래로, 안에 든 것은 빼고.
    above: f32, below: f32,
    pub(super) ascent: f32, pub(super) descent: f32,
    pub(super) space: f32, pub(super) offset: (f32, f32),
    /// 바깥 상자의 번호. 컨테이너(0)는 자기 자신이다.
    parent: usize,
    /// 안의 `top`과 `bottom`이 맞출 곳: 자기부터 바깥으로 가장 가까운, 그 두 값을 가진 상자나 컨테이너.
    group: usize,
    align: Align,
    /// 채우는 중인 줄에서 안에 든 것과 함께 차지하는 자리. 줄을 채우는 동안 커지기만 한다.
    room: Room,
    /// 놓는 중인 줄의 기준선보다 자기 기준선이 얼마나 위인가.
    pub(super) rise: f32,
}

// ---- table.rs ----
/// 표 격자의 `(min, max)` 폭. `content_widths`가 부른다. 배치하지 않는다.
/// 처음 계획과 달리 `height`가 없다(셀의 폭은 셀 자신의 높이만 본다). `ignores_percent`: 셀이나 flex 아이템 안의 표라서 열의 `%`를 세지 않는다.
pub(crate) fn table_widths<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, ignores_percent: bool, cx: &Cx<M>) -> ContentWidths;
/// `layout_flex`와 같은 자리에서 같은 뜻으로 부른다. content x, y, 폭은 정해져 있다.
/// 처음 계획과 달리 `with_captions`를 함께 받는다: flex 컨테이너가 준 높이라 캡션의 높이가 들어 있다.
pub(crate) fn layout_table<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, (limits, with_captions): (Limits, bool), pass: Pass, cx: &Cx<M>) -> Content;
// ---- block.rs ----
// `Given`에 한 필드가 는다. `Default`가 `None`이라 다른 곳은 그대로다.
//     /// 안의 `%` 높이의 기준(content 상자의 높이). 상자의 높이는 정하지 않는다. 있으면 `limits.size` 대신 자식의 `cb_height`가 된다.
//     pub basis: Option<f32>,
/// 표의 폭을 재야 하므로 `&mut`가 된다. `margins.rs`의 `leading`과 `least_size`도 따라 바뀐다.
pub(crate) fn box_size<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, cb_width: f32, given: Given, cx: &Cx<M>) -> BoxSize;
/// 놓은 상자의 내용(흐름 안의 자식, float, 줄)을 `dy`만큼 내린다. 셀의 `vertical-align`과 `<button>`이 쓴다.
pub(crate) fn align_content(tree: &mut BoxTree, id: BoxId, dy: f32);
// ---- table/collapse.rs ----
/// 모든 표의 붙은 테두리를 다투어 셀과 표의 `borders`를 채운다. 상자 트리를 만든 직후, 폭을 재기 전에 한 번.
/// 배치는 이미 듣는다: `LayoutBox::edges`가 `borders`가 있으면 스타일의 테두리 대신 쓰고, `block.rs`, `table.rs`, `table/columns.rs`가 셀에 그것을 부른다. 남은 것은 채우기와 페인트다.
pub(crate) fn collapse_borders<M: TextMeasurer>(tree: &mut BoxTree, cx: &Cx<M>);
```

약속(PLAN-M2.md 3.4절의 1~13에 이어서):

14. **표는 셀을 한 번 재고 한 번 놓는다.** 열의 폭은 `content_widths`만으로 정하고, 정해진 폭에서 셀마다 `layout_block`을 `Given { pass: MeasureContent, width, basis }`로 한 번(높이와 첫 기준선이 같이 나온다), `Place`에서 `Given { width, basis }`로 한 번 부른 뒤 `content.height`에 행의 높이를 적는다. `Memo::measured`는 쓰지 않는다. 그래서 약속 3의 상한(잰 상자 ≤ 상자 × 깊이)이 표에도 그대로다. starfish-rs는 셀을 세 번 배치하고 겹침을 깊이로 막는다. 여기서는 그 한도가 필요 없다.
15. **셀 안의 `%` 높이는 셀에 px `height`가 있거나 표에 정해진 높이가 있을 때만 푼다.** 행과 행 묶음의 `height`, 셀의 `%` `height`로는 풀지 않는다(auto). Chrome에서 측정: 안의 `height: 50%`가 셀 80px에서 40, `rowspan=2`인 셀에서도 40, 표 80px에서는 늘어난 셀의 절반(패딩과 간격이 없으면 40), 행이나 묶음만 80px이면 0. 셀의 `height`는 최소일 뿐이라 `Given::height`로 넘길 수 없다: `<td style="height:80px;padding:0"><img style="height:100%"></td>`는 이미지 80, 셀 85다. 그래서 `Given`에 `basis`를 더한다. 잴 때는 언제나 `None`이다(셀 안의 `%` 높이는 auto다. Chrome에서 측정). 놓을 때는 늘어난 높이인데, 셀에 px `height`가 있거나, 표에 `height`가 있고 행이 셀을 잰 높이보다 늘렸을 때만이다. 셀에 바로 든 이미지만 잴 때도 놓을 때도 셀의 px `height`를 본다(`Memo::cell_height`). `vertical-align`은 놓은 뒤 `align_content`로 한다.
16. **폭이 auto인 표는 블록이어도 가득 채우지 않는다.** `box_size`가 `table_widths(..).fit(남은 폭)`을 지정된 폭처럼 쓰고 나머지(auto 마진, 한도)는 블록과 같다. 지정한 폭도 `min`보다 작아지지 않는다.
17. **표 부분의 상자.** `Table`의 자식은 `Caption`, `Group`, `Row`와 위치 지정된 상자뿐이고 `Group`의 자식은 `Row`, `Row`의 자식은 `Cell`이다. 없는 것은 `Anonymous`로 만든다(CSS 2.1 §17.2.1). 열은 상자를 만들지 않고 DOM에서 읽는다. 행과 묶음의 배경은 셀마다 그 셀의 자리에만 칠한다(Chrome. starfish-rs는 셀 사이의 틈에도 칠한다, 측정). **캡션은 표의 테두리 밖에 있지만 상자는 `Table`의 자식이다:** `Table`의 `dimensions.content.height`는 캡션의 높이를 포함하고, 페인트는 맨 위에서 `Caption` 자식들의 높이를 뺀 사각형에 배경과 테두리를 그린다(`effects.rs`).
18. **조각은 그릴 것이 있거나**(배경, 그라디언트, 테두리, 그림자) **`absolute` 상자의 기준인 인라인에만 만든다**(`BoxTree::holders`. 줄이 없는 곳에서 시작해도 크기 0인 조각이 있다). 폭만 있는 것은 자리만 차지한다. 줄을 놓을 때 아직 닫히지 않은 인라인의 목록에서 만들고, 한 페이지에 500,000개를 넘으면 더 만들지 않는다(약 75 MB). 블록이 쪼갠 인라인의 처음과 끝은 상자를 만들 때 남긴 빈 `InlineBox`(`ends`)로 안다. DOM에서 앞뒤를 찾으면 블록 10만 개가 쪼갠 `<b>` 하나에서 제곱이 된다. 가운데 조각은 약속 7처럼 DOM의 조상에서 온다.
19. **`own_context`에 `Overflow::Hidden`, 표와 셀이 더해진다.** `<html>`과, `<html>`이 `visible`일 때의 `<body>`는 뺀다. `Overflow::Hidden`인 flex 아이템의 자동 최소 크기는 0이다. `page_height()`는 잘려서 보이지 않는 것을 세지 않는다. `overflow`가 `Hidden`인 inline-block의 기준선은 아래 마진 변이다(`atom_baseline`. Chrome에서 높이 30px인 것이 든 줄이 35px, `visible`이면 30px).
20. **낱말을 쪼갤 때 다시 재지 않는다.** 나눌 수 있는 자리마다의 폭은 낱말 전체를 한 번 잰 `char_widths`의 합이다. 줄마다 남은 글을 다시 재면 글자 수의 제곱이다.
21. **나누지 않은 자리는 보이지 않는다.** 공백 없이 이어지고 같은 줄에 놓인, 같은 글자 노드의 조각들은 놓을 때 `TextRun` 하나로 합치고 폭도 합친 글로 한 번 잰다. 탭은 합치지 않는다(폭을 잃는다). 그러지 않으면 `starfish-rs`, `inline-blocks`, `top-right`가 두 줄이 되어 M1·M2의 벡터 넷(`demo`, `e2m1`, `e2m2`, `e2m5`)이 깨지고, `-` 너머의 커닝을 잃는다(측정: 16px 굵은 글자의 `x-Y`가 26.2px, 나누면 28.5px).
22. **글이 없는 인라인도 좌우의 `edge`가 0이 아니면 줄을 만든다**(Chrome: `padding: 5px`나 `margin-left: 5px`인 빈 `<span>`은 한 줄, 위아래 테두리뿐이면 0). `takes_a_line`도 그렇게 답한다.
23. **원자 상자는 `Inline`이 없다.** 이미지와 inline-block의 `vertical-align: top`·`bottom`은 감싼 인라인의 `group`에 맞춘다. 놓을 높이는 `Word::rise`에 있다.
24. **`CenterBlocks`·`RightBlocks`는 놓는 쪽이 듣는다.** 블록 반복이 자식의 가로 마진을 나눌 때(`share_margins`) 부모의 `text_align`이 그 둘이면, `auto` 마진이 없는 자식의 남는 폭을 왼쪽 마진에 절반이나 전부 준다. 폭이 auto라 가득 찬 블록은 옮길 것이 없고, 안쪽 블록은 상속으로 듣는다(측정). `<table align=center>`는 양쪽 auto 마진이다.
25. **1/64px.** `sizes::resolve`(와 그것을 쓰는 함수들)가 돌려주는 px와 `used_line_height`는 0 쪽으로 자른 1/64의 정수배다(`sizes::cut`). 백분율은 **곱하고 나서 나눈다**: `cut(basis * p / 100.0)`. `p / 100.0`을 먼저 하면 225의 13 %가 29.25가 아니라 그 바로 아래가 되어 1/64px이 더 잘린다(Chrome과 다르던 303가지가 모두 이것이다, 리뷰의 측정). `Calc`는 `%` 몫과 px의 합을 한 번만 자른다. 새로 길이를 푸는 곳(표의 열, `calc()`, `vertical-align`, `text-indent`)은 `resolve`를 지나게 한다. **Chrome이 자르는 방향은 하나가 아니다**(CUT의 측정): 스타일의 길이, 백분율, `line-height`의 배수(가장 가까운 1/64px로 맞춘 글자 크기에 곱한다), 남은 자리의 절반, 이미지의 다른 변은 0 쪽으로; `line-height`의 길이와 백분율, flex에서 더해 가는 자리는 가장 가까운 1/64로; 줄에 놓인 글마다의 폭은 위로. 글자 크기는 1/100px로 자르고(어센트와 디센트), 폭을 잴 때만 그것을 다시 1/64px로 자른다.

`may_break`가 답할 것(Chrome 159에서 앞뒤 글자를 `a`, `1`, `가`로 바꿔 가며 측정):

| 앞 글자 | 뒤에서 나누는가 |
|---|---|
| `-` | 나눔. 다음이 숫자면 앞이 라틴 글자나 숫자일 때만(`a-|1`, `1-|2`; `100%-5`와 `가-1`은 안 나눔). `--width` → `-|-|width` |
| `?`, `–`(U+2013), `…` | 나눔. 닫는 문장 부호 앞은 아님 |
| `—`(U+2014) | 앞뒤 모두 |
| U+00AD, U+200B | 나눔. 앞의 것은 거기서 나누면 `-`가 보인다 |
| `! % ) , . / : ; ] | }` | 다음이 한글·한자·가나일 때만. 라틴 글자나 숫자 앞에서는 안 나눔 |
| `( [ { $ + \` | 안 나눔. 앞이 한글·한자·가나면 그 **앞에서** 나눔 |
| 한글·한자·가나 | 서로의 사이와 라틴 글자·숫자의 옆. `、。」）々`의 앞과 `「（`의 뒤는 아님 |

## 4. 작업 패키지

규칙은 PLAN-M2.md 4.1절과 같다. 브랜치는 `m2b/<id>`, PR 하나씩. `G`는 `tool/gate-m2.sh`에 `tool/m2b-pages.txt`의 페이지를 더한 것이다. 줄 수는 코드 + 테스트의 추정이다. 테스트 이름은 `8866dd1`의 것이고, 새 필드 이름에 맞춰 고치는 것은 기대값을 바꾸는 것이 아니다.

**모든 패키지의 PR에는 적대적인 입력의 시험이 있다**(6.3절의 표에서 자기 줄). M2에서 이것이 없던 PR이 가장 많이 되돌아왔다.

### 웨이브 0

**CUT** (약 120줄) — 길이를 1/64px로
- 소유: `crates/layout/src/{sizes,inline}.rs`와 값이 바뀌는 시험, `tests/vectors/**`, `tool/{ref-golden,gate-m2}.sh`
- 의존: PR #42, #43
- 내용: 약속 25. 1.3절의 시험판에서 백분율의 계산 순서만 바꾼다(약속 25). 디스플레이 벡터 셋(`demo`, `e2m1`, `bgpx`)과 `demo-layout.txt`는 우리 출력으로 다시 만들고, `m2-pages.txt`에 그 셋이 `cut`임을 적어 `ref-golden.sh`가 덮어쓰지 않게 한다. 새 벡터와 starfish-rs 벡터의 좌표가 1/16px 안에서 같은지를 게이트가 한 번 더 본다. 1/64의 배수가 아닌 값을 적은 시험 여섯(`crates/{engine,layout,paint}`)의 기대값을 고친다
- 새 테스트: 225의 13 % = 29.25, 음수, `33.333%`, 큰 값(2¹⁸ 위에서는 `f32`가 1/64을 담지 못한다)
- 확인: M2의 골든 59쪽의 **그림이 그대로**

### 웨이브 1

**TOOL2** (약 550줄, 대부분 페이지) — 기준
- 소유: `tool/**`, `tests/{fixtures,golden}/m2b/**`
- 의존: 없음
- 내용: `tool/m2b-pages.txt`, 6.2절의 페이지 22개와 손으로 쓴 네 쪽(1.2절), 골든의 글자가 모두 DejaVu Sans에 있는지 보는 검사, Chrome 골든, `gate-m2.sh`와 `chrome-diff.sh`가 두 목록을 다 읽게. 초안이 `/home/bwikbs/.cache/rattle-review/m2b-plan/m/drafts/`에 있다. **어떤 패키지도 자기 페이지가 저장소에 있기 전에는 시작하지 않는다**
- 확인: M2의 게이트가 그대로 통과; 새 페이지는 `skip`으로 두고 여는 패키지가 푼다

**STYLE2** (약 950줄) — 새 필드 전부와 간단한 속성의 파싱. 임계 경로의 첫째
- 소유: `crates/style/src/{computed,properties,effects,cascade,lib,ua,values}.rs`, `crates/style/tests/m2b.rs`; 컴파일을 위해 `crates/layout/src/{sizes,boxtree}.rs`(`Length::Calc`를 푸는 갈래와 `Display`의 새 값을 블록으로 잇는 갈래만), `crates/paint/src/{effects,lib}.rs`(변마다 자기 색의 `FillRect`), `crates/engine/src/dump.rs`, `crates/layout/src/{measure,lib,inline,block,intrinsic,flex,absolute}.rs`와 `crates/layout/tests/{inline,flex,vectors}.rs`(아래의 뼈대에 필요한 줄만)
- 의존: CUT
- 내용: 3.3절의 타입과 필드, 덤프, `Units`(뷰포트는 800 × 600으로 둔다), `font`, 변마다의 테두리, `font-size` 낱말, `z-index` 등 한 낱말짜리 속성 전부, 모든 지원 속성의 `inherit`·`initial`·`unset`(이름마다의 표 대신 필드를 부모나 초기값에서 옮기는 함수 하나), `--*`는 버린다, 파선 등의 모양은 `Solid`로, UA 시트에서 셀렉터가 필요 없는 것. `<sub>`·`<sup>`의 `font-size: smaller`(`<small>`과 `font-size` 낱말은 PR #43에 있다), `<center>`의 `CenterBlocks`. **뼈대를 먼저 병합해 웨이브 2가 시작하게 한다:** `ComputedStyle`의 필드와 초기값, `Length::Calc`, `LineMetrics::x_height`(FONT2 전에는 0), `FontQuery`의 새 필드, `TextMeasurer`의 기본 메서드 둘. 이것을 실제로 넣어 보니 위에 적은 파일들이 컴파일되지 않거나 조용히 틀린다(측정). `matches!(l, Length::Percent(_))`는 `inline.rs`, `boxtree.rs`에 있고 모두 `has_percent()`로 바꾼다. `sizes::resolve_if_known`도 `Calc`를 모르는 기준에서 `None`으로 푼다
- 테스트: `font_shorthand_*`(7), `border_side_*`(4), `border_style_none_side_has_no_width`, `visibility_*`(4), `white_space_values_and_inherit`, `text_transform_values_and_inherit`, `border_spacing_*`, `border_collapse_values`, `vertical_align_values_and_ua_defaults`. 새로: 크기 512바이트, 모든 속성 × 전역 낱말 셋의 표
- 확인: `G bside`; M1·M2의 벡터가 그대로

**TREE** (약 550줄) — HTML 트리
- 소유: `crates/html/**`, `crates/dom/src/lib.rs`
- 의존: 없음
- 내용: WHATWG "in table"·"in table body"·"in row"·"in cell"·"in caption"·"in column group", 표 앞으로 내보내기, `<pre>`·`<textarea>` 뒤의 줄바꿈, `insert_before`. 양자 채택(adoption agency)은 지금대로
- 새 테스트: 생략한 끝 태그의 표, 표 안의 글과 `<div>`, 표 안의 표, `<table><form>`, 셀 밖의 `</table>`, 512겹, 여는 `<td>` 10만 개
- 확인: 1.2절의 비교를 다시 해서 트리가 다른 페이지가 162에서 줄어든 수를 PR에 적는다(페이지는 저장소에 넣지 않는다)

### 웨이브 2

**SELECT** (약 950줄) — 셀렉터
- 소유: `crates/css/src/{selector,parser,model}.rs`, `crates/css/src/lib.rs`(`pub use` 줄), `crates/style/src/{matching,lib,ua,hints}.rs`, `crates/style/tests/selectors.rs`
- 의존: STYLE2
- 내용: 3.2절, 3.3절의 형제 공유와 `+`·`~`. 링크의 모양을 `hints.rs`에서 UA의 `:link`로 옮기고, `[hidden]`과 `<dialog>`. `align=`은 `hints.rs`에서 `LeftBlocks` 등으로
- 테스트: `attr_*`(4), `pseudo_*`(css 크레이트의 21 가운데 여기 있는 것), `sibling_combinators`, `of_type_and_last_pseudos`, `is_attr_keys_the_cache`, `where_zero_specificity_loses`. 새로: 공유하는 페이지와 공유를 끈 페이지의 스타일이 같음(무작위 3,000개)
- 확인: `G sel`

**LINES** (약 850줄) — 줄 배치를 나누고 공백과 인라인의 자리
- 소유: `crates/layout/src/{inline,text,linebreak,boxtree,margins,lib}.rs`, `crates/layout/src/inline/**`, `crates/layout/tests/{inline,text}.rs`
- 의존: STYLE2, TREE(`G ws`의 `<pre>`)
- 내용: **첫 커밋은 `inline.rs`를 옮기기만 한다**(행동의 차이 0, 리뷰어가 `git diff --color-moved`로 본다). 그다음 `white-space`, 탭, `text-transform`, `text-indent`, `Open`·`Close`의 `edge`(자리만 차지하고 그리지 않는다), `LayoutBox::ends`와 쪼갠 인라인의 양 끝(약속 18), 약속 19와 22, 닫힌 `<details>`(첫 `<summary>` 말고는 상자를 만들지 않는다. 맨 글자는 셀렉터로 숨길 수 없다). `may_break`는 언제나 `false`인 임시 본문
- 테스트: `pre_*`(6), `nowrap_*`(2), `tab_advances_to_tab_stop_in_pre`, `text_indent_shifts_first_line_only`, `text_transform_uppercase_in_box`, `inline_box_fragment_per_line_and_padding_takes_space`의 폭 부분. 새로: `lines_measure_as_they_are_placed`에 새 속성을 섞은 무작위 페이지
- 확인: `G ws`, `G spacing`의 뒤 넷

**FONT2** (약 600줄) — 고정폭, 이탤릭, 자간
- 소유: `crates/font/**`, `crates/layout/src/measure.rs`, `crates/paint/src/{display,raster,decoration,effects,lib}.rs`(`effects.rs`는 `emit_box`의 인자만), `crates/engine/src/{lib,dump,images}.rs`(`images.rs`는 시험의 `load_fonts` 둘만), `crates/cli/src/main.rs`
- 의존: STYLE2
- 내용: 3.4절의 글꼴. 사용자 영역의 글자. 뒤의 패키지가 빌드를 깨지 않게 미리 두는 것 둘: `emit_box`의 `tree`, `FontPaths::fallback`(쓰지 않는다. `load_fonts`를 부르는 시험이 `dump.rs`와 `images.rs`에 있다). `FontDb`의 인자가 바뀌는 호출 63곳
- 테스트: `letter_spacing_widens_word_width`. 새로: 네 면의 메트릭, 기울인 윤곽의 상자, `letter_spacing`과 합자, 고정폭 파일이 없을 때
- 확인: `G mono`, `G spacing`; 두 빌드의 글리프가 바이트까지 같음

### 웨이브 3

**FALLBACK** (약 220줄) — DejaVu에 없는 글자. FONT2 바로 뒤
- 소유: `crates/font/**`, `crates/layout/src/{measure.rs,inline/align.rs,inline.rs}`, `crates/paint/src/lib.rs`, `crates/engine/src/lib.rs`, `crates/cli/src/main.rs`
- 의존: FONT2, LINES
- 내용: 리뷰어의 시험판(`crates/font`에 31줄)을 옮긴다: `shape`이 글을 면이 바뀌는 곳에서 잘라 따로 shaping 한다. 글자마다 자기 면(굵기와 고정폭으로 고른 것), 보통 면, 대체 면의 순서로 찾는다: 보통 면에는 있고 고정폭 면에는 없는 글자가 2,743개다. 비용은 라틴 낱말 20만 개에 0.19 → 0.21초와 4 MB다(리뷰의 측정, 받아들인다)
  - **찾는 순서**(`FALLBACK_PATHS`, 처음 있는 것 하나): `/usr/share/fonts/truetype/nanum/NanumGothic.ttf`(Debian·Ubuntu), `/usr/share/fonts/nanum/NanumGothic.ttf`와 `/usr/share/fonts/nanum-gothic-fonts/NanumGothic.ttf`(Fedora), `/usr/share/fonts/TTF/NanumGothic.ttf`(Arch), `/usr/share/fonts/truetype/noto/NotoSansKR-Regular.ttf`, `/usr/share/fonts/truetype/unfonts-core/UnDotum.ttf`, `/usr/share/fonts/truetype/baekmuk/gulim.ttf`, 끝으로 `/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf`(한자와 가나만, 한글 없음). 앞의 것일수록 한글이 확실하다. 이 PC에는 마지막 것만 있다. 앞의 일곱 경로는 배포판의 관례를 적은 것이고 확인하지 못했다. 사용자 폴더는 뒤지지 않는다(환경 변수에 기대지 않는다, PLAN.md 7절 9)
  - **명령행**: `--font-fallback PATH`. 적었는데 읽을 수 없으면 오류, 안 적었는데 없으면 조용히 지금처럼 빈 네모. 이 PC에서 한글을 보려면 `--font-fallback ~/.local/share/fonts/D2Coding-Ver1.3.2-20180524.ttf`다
  - **줄 높이**: `line-height: normal`인 줄에는 대체 면의 `extent`도 들어간다: 그 면 자신의 `normal` 줄 높이(`line_gap`까지)를 기준선의 위와 아래로 나눈 것이다. 줄은 위의 최댓값 + 아래의 최댓값이다. `ascent`와 `descent`만 보면 `line_gap`이 있는 글꼴에서 틀린다: D2Coding 16px은 14, 4, `line_gap` 1이라 19가 되지만 옳은 값은 15 + 5 = 20이다. Droid는 17 + 4 = 21이다. Chrome에서 확인: DejaVu Sans 16px(19px)에 D2Coding을 섞으면 20, Droid Sans Fallback은 21, Noto Sans CJK는 24다. 리뷰의 "24px"은 글꼴이 Noto라서이고, 맞출 것은 수가 아니라 이 규칙이다. `line-height`를 적은 줄은 바뀌지 않는다
  - **바뀌지 않는 것**: DejaVu에 있는 글자뿐인 페이지는 대체 글꼴이 있든 없든 덤프와 그림이 같다. 골든과 벡터의 글자는 모두 그렇다(TOOL2의 검사)
- 시험은 한글 글꼴이 없는 PC에서도 돈다: 보통 면에 DejaVu Sans **Mono**, 대체 면에 DejaVu Sans를 넣고 Mono에 없는 글자(`U+05D0`)를 쓴다. 섞인 글의 면과 `cluster`, 줄 높이(`line_gap`이 0이 아닌 면으로도 하나), 밑줄, 대체 면에도 없는 글자, 깨진 파일, 경로가 없을 때. 한글 그림의 골든은 만들지 않는다
- 라이선스: 글꼴 파일은 저장소에 넣지 않으므로 `NOTICE`가 바뀌지 않는다
- 확인: `cargo test -p starfish_font`; 골든 전부를 `--font-fallback` 있고 없고 두 번


**TABLE** (약 1,000줄) — 표의 상자와 배치. 임계 경로는 아니지만 가장 크다
- 소유: `crates/layout/src/{table,boxtree,block,margins,intrinsic,lib}.rs`, `crates/layout/tests/table.rs`, `crates/style/src/{ua,hints}.rs`, `crates/paint/src/effects.rs`(약속 17의 캡션과 행의 배경)
- 의존: LINES(`boxtree.rs`), TREE, SELECT(`ua.rs`), FONT2(`emit_box`의 `tree`)
- 내용: 약속 14~17과 24. 자동 배치는 `8866dd1`의 `distribute`·`preferred`(CSS Tables 3 §4)를 옮기고, 셀을 세 번 배치하는 부분은 옮기지 않는다. `borders`는 아직 `None`이고 붙은 테두리는 간격 0으로만 듣는다. 표현 속성 `border`, `cellpadding`, `cellspacing`, `width`, `height`, `bgcolor`, `align`(표는 마진, 셀은 `CenterBlocks` 등), `valign`, `nowrap`
- 테스트: `table_*`(30 가운데 `caption_side_bottom`을 뺀 것), `nested_table_in_cell`, `block_img_in_table_cell_measures_tight`. 새로: 잰 셀의 수(약속 14), 약속 15의 일곱 경우, `<center>` 안의 블록·표·안쪽 블록, 512겹(두 빌드), 약속 11의 스택
- 확인: `G table1`, `G table3`, `G center`

**ORDER2** (약 820줄) — 자르기, `z-index`, `visibility`
- 소유: `crates/raster/**`, `crates/paint/src/{order,display,raster}.rs`, `crates/layout/src/flex.rs`(약속 19의 한 줄), `crates/engine/src/dump.rs`
- 의존: FONT2(`display.rs`), LINES(`own_context`)
- 내용: 3.4절의 `Clip`과 순서, 칠하기 예산에 자르기를 넣고, 좁고 곧은 불투명 그라디언트에 행마다 약 15 ns를 더함(지금은 픽셀마다 1 ns뿐이라 너무 적게 센다), **불투명한 `FillRect`도 예산에 센다**(`raster.rs`의 `cost()`가 0으로 세어, `border: 5000px solid red`인 상자 2,000개가 7초, 색이 섞인 2만 개가 83초다. STYLE2의 측정), 둥근 이미지(약 70줄: 자르기가 있으면 그림 앞뒤에 `set_clip` 한 번씩이다. 깨진 이미지의 테두리는 각진 채로 둔다)
- 테스트: `overflow_goes_by_the_axis`(스크롤을 뺀 부분). 새로: 컨테이닝 블록이 밖인 `absolute`, `fixed`, 레이어 안의 자르기, 둥근 자르기 둘, 음수 `z-index`와 배경, 512겹
- 확인: `G over`, `G zidx`, `G rimg`

### 웨이브 4

**VALUES** (약 900줄) — `calc()`, 뷰포트 단위, `@media`
- 소유: `crates/css/src/{media,parser,lib}.rs`, `crates/style/src/{values,vars,cascade,properties,effects,lib}.rs`, `crates/engine/src/lib.rs`
- 의존: SELECT(같은 `parser.rs`와 `lib.rs`), FALLBACK(`engine/src/lib.rs`)
- 내용: `media.rs`, `style_page`와 `Media`의 배선, `<style media>`, `values.rs`의 함수들. `parser.rs`의 `--*` 세 규칙(3.3절), `cascade()`의 `units`와 `VarCache`. `vars.rs`는 `None`을 돌려주는 틀만
- 테스트: `calc_*`(8), `media_*`(css의 9와 style의 3). 새로: 괄호 32겹의 한도, 0으로 나누기, `1e38 * 1e38`
- 확인: `G calc`, `G media`

**INLINEBOX** (약 800줄) — 인라인 상자를 그림. 임계 경로
- 소유: `crates/layout/src/{inline.rs,inline/place.rs}`, `crates/layout/tests/inline.rs`, `crates/paint/src/{order,effects,display}.rs`(투명한 조각에는 `opacity`가 필요한데 `emit_box`는 받지 않는다)
- 의존: LINES, ORDER2, TABLE(`effects.rs`와 셀 안의 시험), FALLBACK(`inline.rs`)
- 내용: 약속 18, `ends`와 모서리, 투명하고 `relative`인 인라인의 조각(낱말과 같은 길), 줄 맞춤과 조각. 조각의 세로 자리는 글꼴의 상자(`ascent + descent`)에 패딩과 테두리를 더한 것이고 줄 높이와 상관없다
- 테스트: `inline_box_fragment_per_line_and_padding_takes_space`, `inline_box_edges_survive_relayout_in_table_cell`, `split_inline_has_start_edge_first_and_end_edge_last`, `inline_decoration_moves_with_vertical_align`은 VALIGN으로
- 확인: `G ibox`, `G iblk`

### 웨이브 5

**BREAK** (약 600줄) — 줄을 나누는 곳
- 소유: `crates/layout/src/{linebreak.rs,inline.rs,measure.rs,inline/run.rs,inline/widths.rs,inline/place.rs}`, `crates/paint/src/lib.rs`(`char_widths`), `crates/layout/tests/break.rs`
- 의존: INLINEBOX
- 내용: 3.5절의 표, `word-break`, `overflow-wrap`(`anywhere`만 최소 폭을 줄인다), 약속 20과 21. M1·M2의 골든과 벡터는 하나도 바뀌지 않아야 한다(그 페이지들에서 `-` 뒤로 나뉘는 줄이 없음을 PR에서 확인하고, 있으면 Chrome 골든으로 바꾼다)
- 테스트: `word_break_break_all_splits_word`, `overflow_wrap_break_word_breaks_overlong`, `break_all_rules_and_a_space_in_a_span`, `cjk_*`(5). 새로: 위 표를 그대로, 나누지 않은 `x-Y`의 폭과 덤프 한 줄, 나눈 `x-`와 `Y`
- 확인: `G brk`; 손으로 쓴 네 쪽 전부

**VARS** (약 500줄) — `var()`
- 소유: `crates/style/src/{vars,cascade,properties,effects}.rs`, `crates/style/tests/vars.rs`
- 의존: VALUES
- 내용: 3.3절. 틀린 결과의 `unset`, 물려받은 것과 같은 값을 담지 않기
- 테스트: `var_cycles_names_empty_nested_and_keywords`, `css_wide_keywords_on_custom_properties`. 새로: 두 배로 부푸는 30단계, 순환, 한도의 경계
- 확인: `G vars`

**PSEUDO** (약 500줄) — 생성된 내용
- 소유: `crates/style/src/{generate,lib,matching,ua}.rs`, `crates/style/tests/generated.rs`
- 의존: SELECT, VALUES(`lib.rs`)
- 내용: 3.3절의 생성. 바꿔 끼우는 요소(`img`, `input`, `br` …)에는 만들지 않는다. 글은 하나에 64 KiB, 페이지에 4 MiB까지
- 테스트: `pseudo_*`(style의 17 가운데 `url()`과 여기 없는 의사 요소를 뺀 것), `q_before_after_use_quotes`
- 확인: `G gen`

### 웨이브 6

**VALIGN** (약 450줄) — 세로 맞춤
- 소유: `crates/layout/src/{inline.rs,inline/align.rs,inline/place.rs}`, `crates/layout/tests/valign.rs`
- 의존: BREAK(`inline.rs`), INLINEBOX
- 내용: 약속 23, `group`과 `rise`(오늘 `inline.rs:3519-3782`의 식). `top`·`bottom`은 다른 것이 정한 줄 높이에 맞춘 뒤 줄을 늘린다
- 테스트: `sup_raised_and_sub_lowered`, `img_vertical_align_middle_centered_on_x_height`, `vertical_align_top_and_bottom_align_to_line_box`, `raised_box_makes_line_taller`, `nested_inline_ancestor_shifts_accumulate`, `text_top_and_text_bottom`, `percentage_vertical_align_and_following_line_shift`, `inline_decoration_moves_with_vertical_align`
- 확인: `G valign`(레퍼런스가 Chrome과 1~3px 다르다. Chrome을 따른다). Chrome의 `ex`는 정수 px로 반올림된다(14px에서 7.66이 아니라 8, TOOL2의 측정). `middle`도 정수로 맞춘 x 높이를 쓴다(기울임과 8px 미만은 빼고)

**COLLAPSE** (약 450줄) — 붙은 테두리
- 소유: `crates/layout/src/{table.rs,table/collapse.rs}`, `crates/layout/tests/table.rs`, `crates/paint/src/effects.rs`
- 의존: TABLE, INLINEBOX(`effects.rs`)
- 내용: CSS 2.1 §17.6.2의 다툼(넓은 것, 다음은 셀 > 행 > 묶음 > 표. 모양은 하나뿐이라 보지 않는다). 이긴 선의 절반씩이 두 셀의 테두리 폭이 되고 홀수 픽셀은 왼쪽·위 셀이 갖는다. 선은 이긴 셀이 한 번만 그린다
- 확인: `G table2`

**FORM** (약 600줄) — 폼 컨트롤
- 소유: `crates/style/src/{controls,generate,ua,hints}.rs`(`controls.rs`의 `make_controls`가 이 패키지의 입구다), `crates/{style,layout}/tests/form.rs`, `crates/layout/src/block.rs`
- 의존: PSEUDO, TABLE(`ua.rs`, `align_content`)
- 내용: UA 시트(`input`, `button`, `select`, `textarea`, `fieldset`, `legend`: 13.333px, 1px `#767676`, 단추 배경 `#efefef`)와 글: `value`, 없으면 회색 `placeholder`, `password`는 `•`, `submit`·`reset`의 기본 글, `select`는 고른 `option`, 빈 입력란에는 줄 높이를 만들 U+200B. `size`·`cols`·`rows`의 폭과 높이. 체크된 상자는 배경 `#0075ff`. 레이아웃은 한 곳만 고친다: `<button>`과 단추인 `<input>`의 내용이 상자보다 낮으면 `align_content`로 가운데에 둔다(1.2절에서 5 %)
- 새 테스트: `type`마다 하나, `hidden`, 사용자의 `border: 0`과 `padding`이 이김
- 확인: `G form`(상자만 비교한다)

구현이 아닌 일: **V-GATE**(병합마다), **V-M2B**(끝에 6절 전부와 README, 그리고 1절의 측정을 우리 그림으로 다시).

### 4.1 파일 소유의 겹침

같은 웨이브 안에서 겹치는 파일은 없다. 이어받는 순서:

| 파일 | 순서 |
|---|---|
| `style/src/lib.rs` | STYLE2 → SELECT → VALUES → PSEUDO |
| `style/src/{properties,effects,cascade}.rs` | STYLE2 → VALUES → VARS |
| `style/src/{ua,hints}.rs` | STYLE2(`ua`) → SELECT → TABLE → PSEUDO(`ua`) → FORM |
| `style/src/matching.rs` | SELECT → PSEUDO |
| `css/src/{parser,lib}.rs` | SELECT → VALUES |
| `layout/src/{sizes,intrinsic,flex,absolute}.rs` | CUT(`sizes`) → STYLE2 → TABLE(`intrinsic`), ORDER2(`flex`) |
| `layout/src/{block,margins}.rs` | STYLE2(`block`), LINES(`margins`) → TABLE → FORM(`block`) |
| `layout/src/boxtree.rs`, `lib.rs` | STYLE2 → LINES → TABLE |
| `layout/src/inline.rs` | CUT → STYLE2 → LINES → FALLBACK → INLINEBOX → BREAK → VALIGN |
| `layout/src/inline/place.rs` | LINES → INLINEBOX → BREAK → VALIGN |
| `layout/src/inline/align.rs` | LINES → FALLBACK → VALIGN |
| `layout/src/measure.rs` | STYLE2 → FONT2 → FALLBACK → BREAK |
| `layout/src/table.rs` | TABLE → COLLAPSE |
| `font/**`, `cli/src/main.rs` | FONT2 → FALLBACK |
| `paint/src/lib.rs` | STYLE2 → FONT2 → FALLBACK → BREAK |
| `paint/src/display.rs`, `raster.rs` | FONT2 → ORDER2 → INLINEBOX(`display`) |
| `paint/src/effects.rs` | STYLE2 → FONT2 → TABLE → INLINEBOX → COLLAPSE |
| `paint/src/order.rs` | ORDER2 → INLINEBOX |
| `engine/src/lib.rs` | FONT2 → FALLBACK → VALUES |
| `engine/src/dump.rs` | STYLE2 → FONT2 → ORDER2 |

`docs/PLAN.md`와 이 문서는 오케스트레이터만 고친다.

## 5. 순서

### 5.1 웨이브

| 웨이브 | 패키지 | 다 되면 빠진 것이 없는 페이지(1.4절) |
|---|---|---:|
| 0 | CUT | 10 % |
| 1 | TOOL2, STYLE2, TREE | 10 % |
| 2 | SELECT, LINES, FONT2 | 22 % |
| 3 | FALLBACK, TABLE, ORDER2 | 31 % |
| 4 | VALUES, INLINEBOX, (빈자리 하나) | 39 % |
| 5 | BREAK, VARS, PSEUDO | 53 % |
| 6 | VALIGN, COLLAPSE, FORM | 74 % |
| 7 | V-M2B | |

```
CUT ─► STYLE2 ─┬► LINES ─┬► TABLE ──┬► INLINEBOX ─► BREAK ─► VALIGN ─► V-M2B
               │         ├► ORDER2 ─┤       └► COLLAPSE ─────────────┤
               ├► FONT2 ─┴► FALLBACK ─► VALUES ─┬► VARS ─────────────┤
               └► SELECT ─► (TABLE, VALUES)     └► PSEUDO ─► FORM ───┘
TREE ─► (LINES의 게이트, TABLE)
```

패키지 18개, 약 11,400줄(M2는 18개, 13,500줄), 동시에 셋까지. 임계 경로는 CUT → STYLE2 → LINES → TABLE → INLINEBOX → BREAK → VALIGN의 일곱이다(약 4,800줄). 웨이브는 장벽이 아니다. FALLBACK을 FONT2 바로 뒤에 두면서 VALUES가 한 웨이브 뒤로 갔다(둘 다 `engine/src/lib.rs`를 고친다). `var()`와 `@media`를 더 일찍 보고 싶으면 둘을 맞바꾸면 되고, 다른 것은 바뀌지 않는다.

일정이 밀리면 뺄 순서: VALIGN(74 % 가운데 3점. BREAK 뒤로 옮긴 까닭도 이것이다), BREAK의 CJK, COLLAPSE. FONT2, TABLE, LINES, SELECT는 빼지 않는다. 처음 계획의 BORDER는 이미 뺐다(2.2절).

### 5.2 M3와의 순서

**M2B를 먼저 하고, M3의 네트워크 쪽을 옆에서 같이 한다.**

- 링크된 시트가 있는 페이지는 59 %(기사 71, 문서 58, 작업 44)다. 그런데 지금 `<link>`를 읽어도 나아지지 않는다: 시트가 이 PC에 있는 124쪽 가운데 시트만 더해 빠진 것이 없어지는 페이지는 **0쪽**, M2B까지 하면 76쪽이다. 시트가 불러오는 것이 `var()`, 셀렉터, `@media`이기 때문이다. 거꾸로 M2B만 하고 `<link>`가 없으면 74 %가 아니라 37 %다. 둘 다 있어야 하고, M2B가 먼저다.
- 기사의 시트는 모두 원격에 있다. M3에서 HTTPS가 빠져 있으므로 M3 뒤에도 실제 웹 페이지는 대부분 시트 없이 보인다. M3가 바로 여는 것은 로컬 파일(문서 53 %)이다.

| M3의 일(rs §6.3) | 언제 | 겹치는 파일 |
|---|---|---|
| R3-a URL, R3-b base64, R3-d 인코딩 판별 | 웨이브 4의 빈자리, 또는 그 전에라도 자리가 나면 | 없음(새 크레이트) |
| R3-c 로더, R3-f HTTP | 그다음, M2B와 나란히 | 없음 |
| R3-e `<link>`, `@import`, 이미지를 로더로 | VALUES 뒤(`Media`, `media_matches`가 필요). M2B의 마지막 웨이브와 나란히 | `engine/src/lib.rs`(VALUES 뒤로 M2B는 고치지 않는다), `css/src/parser.rs`(`@import`) |

R3-e의 파일 부분(약 250줄)까지 되면 문서 페이지가 온전히 보인다.

## 6. 검증

### 6.1 통과 조건

공통 완료 기준은 M2와 같다: `cargo test --workspace`, `tool/rattle.sh test <크레이트>`, `tool/check-dialect.sh`, `tool/diff-builds.sh`, 지금까지의 모든 골든. M2B의 골든은 **전부 Chrome 159의 그림**이고 디스플레이 벡터는 만들지 않는다: 6.2절에서 보듯 레퍼런스가 스물두 쪽 가운데 여섯에서만 Chrome과 같고, 자르기의 명령이 서로 달라 옮길 수 없다. 레퍼런스는 식과 시험의 출처다.

글자는 투명하게 하고 상자의 배경으로 자리를 본다. 글자의 모양 자체(기울임, 고정폭, 자간)는 손으로 쓴 네 쪽을 레퍼런스의 그림과 비교해 본다(조건은 글자 영역 안에서만 채널 차 48까지, 추정. 줄바꿈이 다른 곳은 글을 고쳐 피한다).

### 6.2 페이지

`8866dd1`과 Chrome의 차이는 모두 측정이다. 조건의 기본은 "다른 픽셀 0"이다. **실제 목록과 조건은 `tool/m2b-pages.txt`다.** 아래 표에 없는 것: `cut`, `kw`(낱말로 된 값), `sel2`, `mono13`(크기를 적지 않은 고정폭 글자의 13px), `clipsize`, `foster`, `cols`, `ua`, `glyphs`(글자의 모양, 레퍼런스의 그림), `fallback`과 `monofall`(대체 글꼴), 손으로 쓴 네 쪽. `wait:패키지`가 붙은 페이지는 이유만 알리고 세지 않으며, 통과하면 게이트가 실패한다. 그 패키지가 낱말을 지운다.

**둥근 모서리의 한도는 48이 아니라 80이고 모서리의 영역 안에만 준다**: M2의 `radius`도 Chrome과 최대 73 다르다(측정). 검사하지 못하는 것: 한글과 한자의 줄바꿈, `<legend>`, 굵은 대체 글꼴.

| 이름 | 보는 것 | 여는 패키지 | 레퍼런스와 Chrome | 조건 |
|---|---|---|---|---|
| `bside` | 한 변의 테두리, 변마다의 색 | STYLE2 | 폭을 적지 않은 `border-bottom-style: solid`에서 3px 다름 | ≤ 40픽셀(색이 만나는 대각선이 30이다) |
| `sel` | 셀렉터 전부 | SELECT | 같음 | 0 |
| `ws` | `white-space` 5종, 탭(뒤에 배경이 있는 `<b>`), `<pre>` | LINES, TREE | `<pre>` 뒤의 줄바꿈이 남아 20px 다름. `pre-wrap`의 줄 끝 공백 | 0 |
| `spacing` | 자간, 대소문자, 들여쓰기 | FONT2 | 자간 뒤의 배경 폭이 조금 다름 | 0 |
| `mono` | 고정폭과 이탤릭의 폭 | FONT2 | 같음 | 0 |
| `calc`, `vars` | 값 | VALUES, VARS | 같음 | 0 |
| `media` | 질의 여섯 | VALUES | `(hover: none)`이 거짓 | 0 |
| `table1` | 자동 폭, 묶음, 간격, 세로 맞춤 | TABLE | 행의 배경을 셀 사이의 틈에도 칠함 | 0 |
| `table4` | 셀 안의 `%` 높이(약속 15) | TABLE | 표만, 행만 높이가 있을 때가 서로 뒤바뀜 | 0 |
| `center` | `<center>`, `align` 안의 블록과 표 | TABLE | 블록과 표를 하나도 옮기지 않음 | 0 |
| `table3` | 표 안의 표, 익명 상자, `inline-table` | TABLE | 같음 | 0 |
| `table2` | 붙은 테두리, `table-layout: fixed` | COLLAPSE | 모서리 6픽셀 | ≤ 12픽셀 |
| `over` | 자르기, 둥근 자르기, 문맥 | ORDER2 | 스크롤바를 그림 | 둥근 모서리만 ≤ 80 |
| `rimg` | 둥근 이미지, 둥근 상자 안의 이미지 | ORDER2 | 모서리 205픽셀, 최대 40 | 둥근 모서리만 ≤ 80 |
| `zidx` | `z-index`, `visibility` | ORDER2 | 같음 | 0 |
| `ibox` | 조각, 모서리, 투명도, `relative` | INLINEBOX | 줄 끝에서 잘린 쪽의 모서리도 둥글게 함 | 둥근 모서리만 ≤ 80 |
| `iblk` | 블록이 쪼갠 인라인 | INLINEBOX | 이미지 옆 56픽셀 | 0 |
| `gen` | `::before`, `::after`, clearfix | PSEUDO | `content: " *"`의 앞 공백을 잃음 | 0 |
| `valign` | 여덟 낱말과 길이 | VALIGN | 줄마다 1~3px 어긋남 | 0 |
| `form` | 컨트롤의 상자 | FORM | 모양이 다름 | 0. 체크 상자와 라디오는 칠한 픽셀의 수만 Chrome의 절반에서 두 배까지(`--control`) |
| `brk` | 3.5절의 표 | BREAK | `-`에서 나누지 않음 | 0 |

### 6.3 시간과 메모리, 적대적인 입력

`cap.sh 3G`, 두 빌드. 상한이고 첫 측정 뒤 V-M2B가 조인다. M2의 표(6.4절)도 그대로 지킨다.

| 패키지 | 입력 | 시간 | 메모리 |
|---|---|---:|---:|
| 모두 | 1절의 385쪽: 멈춤도 죽음도 없음(오늘 385쪽 모두 정상 종료, 가장 느린 것 1.8초, 측정) | 각 5초 | 1 GB |
| STYLE2 | 서로 다른 `style=`를 가진 요소 10만 개(오늘 1.1초, 401 MB) | 2초 | 450 MB(늘어난 필드 약 18 MB) |
| TREE | 닫지 않은 `<td>`, `<tr>`, `<table>` 각 10만 개 | 2초 | 400 MB |
| SELECT | 규칙 2만 개 × 요소 2만 개(오늘 0.5초); 형제 10만 개에 `:nth-last-of-type(2n+1)`과 `a ~ b ~ c`; `:not(:not(…))` 1만 겹 | 3초 | 500 MB |
| LINES | `<pre>` 하나에 5 MB; 낱말 20만 개(오늘 1.4초, 347 MB); 줄바꿈 10만 개 | 4초 | 700 MB |
| VALUES | `calc(` 10만 겹; 항 10만 개; `@media` 5,000개에 규칙 하나씩 | 1초 | 200 MB |
| VARS | `--a1: var(--a0) var(--a0)`를 40단계; 순환 1만 개; 512겹이 저마다 `--x`를 정함; `* { --a: … }` 50개와 요소 10만 개(목록을 줄이지 않으면 557 MB) | 3초 | 300 MB |
| TABLE | 셀 10만 개; `colspan=1000 rowspan=65534`인 셀 1만 개; 표 512겹; 한 행에 셀 5만 개 | 5초 | 600 MB |
| ORDER2 | `overflow: hidden`과 둥근 모서리 512겹 안에 상자 1만 개; 800 × 20,000인 둥근 상자 안에 둥근 카드 1만 개(순진하게 만들면 약 210초); `z-index`가 다른 상자 10만 개 | 4초 | 500 MB |
| FALLBACK | 면이 글자마다 바뀌는 1 MB의 글(`a가a가…`); 한글 5 MB | 5초 | 1 GB |
| INLINEBOX | 배경이 있는 `<b>` 400겹 안에 1만 줄(약속 18의 한도); 블록 10만 개가 쪼갠 `<b>` 하나 | 4초 | 700 MB |
| PSEUDO | 1 MB짜리 속성을 `attr()`로 1만 요소에 | 2초 | 400 MB |
| BREAK | 공백 없는 1 MB 낱말에 `break-all`과 폭 1px; 한자 1 MB | 5초 | 1 GB |

레퍼런스는 셀 10만 개에 5.0초와 1.06 GB를 쓴다(측정). 재귀가 새로 생기는 곳은 셀 → `layout_block`뿐이고, 512겹 시험을 Rattle의 기본 빌드로도 돌린다(약속 11).

### 6.4 방언

새로 쓰는 구문은 `Rc`로 이은 목록을 따라가는 고리, `Option<Box<구조체>>` 필드, `char` 범위의 `matches!`, `&mut Document`를 받는 스타일 계산이고 두 컴파일러에서 확인했다(측정). `sin`·`cos`는 필요 없다. 금지 목록은 그대로다.

## 7. 위험과 결정

### 7.1 소유자가 정할 것

1. **길이를 1/64px로 자를지** (기본: 자르고, 맨 먼저 한다). 9줄로 Chrome과 같은 무작위 페이지가 60 %에서 86 %가 되고 M2의 그림은 바뀌지 않는다(1.3절). 대신 "디스플레이 벡터가 starfish-rs와 비트까지 같다"를 세 쪽에서 잃는다. 하지 않으면 M2B의 골든 가운데 소수 좌표가 있는 것에 1px 허용을 주어야 한다.
2. **폼 컨트롤을 넣을지** (기본: 넣는다). 화면이 바뀌는 페이지가 32 %이고 빼면 74 %가 55 %가 된다. 보이기만 하고 입력은 없다.
3. **grid와 인라인 SVG를 언제 할지** (기본: grid는 M4에 두고, SVG를 M2B 다음의 첫 후보로 올린다). 남는 것 가운데 SVG가 가장 크다(기사의 25 %).
4. **M3와의 순서** (기본: 5.2절. 자리가 셋뿐이면 M2B가 먼저이고 M3의 새 크레이트는 빈자리에만).
5. **사람용 페이지 385개의 목록을 V-M2B에서 다시 쓸지** (기본: 이 PC에서만 다시 재고 저장소에는 수만 남긴다. 페이지의 내용과 이름은 남기지 않는다).

### 7.2 위험

- **`inline.rs`를 다섯 패키지가 차례로 고친다**(LINES, FALLBACK, INLINEBOX, BREAK, VALIGN). 1,000줄이 넘고 float·장식·마커의 규칙이 얽혀 있다. 그래서 LINES의 첫 커밋이 옮기기만 하고, 이음매(`Word`, `What`, `Inline`)를 여기서 정했다. 이음매를 바꾸는 PR은 3.5절을 같이 고친다.
- **`:hover`가 규칙을 살리면 전에 버려지던 선언이 듣는다.** 맞는 방향이지만 SELECT의 PR에서 여러 페이지가 한꺼번에 바뀐다. M2의 골든은 바뀌지 않아야 한다.
- **형제 공유가 틀리면 조용히 틀린다.** 구조 셀렉터가 들어오면 "같은 `Subject`면 같은 스타일"이 깨지기 쉽다. 공유를 끈 결과와 비교하는 무작위 시험이 SELECT의 완료 조건이다.
- **`Length::Calc`는 갈래를 빠뜨려도 컴파일되는 곳이 있다**(`_ =>`와 `matches!`, `if let Length::Px`). STYLE2는 레이아웃과 페인트에서 `Length::`가 나오는 줄을 모두 보고, 백분율로 다루던 곳에서 `Calc`도 백분율로 다루는지 PR에 적는다.
- **TABLE이 웨이브 3에 몰려 있다**: 레이아웃 다섯 파일과 페인트 하나를 갖고 INLINEBOX가 기다린다. 1,000줄을 넘으면 `<caption>`과 표현 속성을 COLLAPSE로 미룬다.
- 표의 자동 폭은 명세가 느슨하고 브라우저마다 다르다. 기준은 Chrome이고, 무작위 표 1,000개를 Chrome과 비교해 다른 비율을 PR에 적는다.
- 1절의 수는 Chrome에서 하나씩 뺀 것이라 우리 엔진의 남은 버그는 세지 않는다. V-M2B에서 같은 385쪽을 우리 그림으로 다시 잰다.
- C++ 엔진(LGPL)의 코드·주석·표를 옮기지 않는다. `may_break`의 표는 Chrome에서 잰 것이고, UA 시트의 값은 HTML 명세에서 가져온다.

## 8. 검증 결과

`ef17274`에서 쟀다(측정, 2026-12-29, Chrome 159).

### 8.1 1절의 385쪽

사라진 쪽은 없다(기사 124, 문서 186, 작업 75). 1.1절처럼 준비하고 로컬 그림의 경로만 절대 경로로 바꿔, rustc 빌드와 Chrome으로 폭 800, 높이 2,400px까지 비교했다. Chrome에는 네트워크를 끊고 이 엔진이 쓰는 글꼴(DejaVu Sans, DejaVu Sans Mono, D2Coding)만 보였다: 글꼴의 차이는 재지 않는다.

- 죽음 0, 시간 초과 0. 가장 느린 것 1.5초(한도 5초), 가장 큰 메모리 563 MB(한도 1 GB). 3쪽은 원래 UTF-8이 아니어서 UTF-8로 바꿔 쟀다. 원래 파일은 엔진이 읽지 않고 오류로 끝난다. 다른 인코딩을 적은 채 UTF-8이 된 4쪽은 Chrome이 글자를 잘못 읽었고, 모두 아래에서 맞지 않는 쪽으로 세였다(재는 방법의 잘못).
- **맞게 보임**: Chrome에서 보이는 낱말의 99 % 이상이 1.5px 안의 같은 자리에 있고, 둘레 1px 안에 비슷한 색이 없는(채널 차 80 초과) 픽셀이 1 % 미만. 1.1절의 0.05 %는 글자 가장자리의 농담만으로 넘는다: 모든 낱말이 제자리인 쪽도 거의 다 넘는다.

| | 전체 | 기사 | 문서 | 작업 |
|---|---:|---:|---:|---:|
| 맞게 보임 | 167 (43 %) | 38 | 101 | 28 |
| 1.1절의 기준(0.05 % 미만) | 3 | 1 | 0 | 2 |
| 바뀐 픽셀 5 % 미만 | 79 | 12 | 49 | 18 |
| 낱말의 가로 자리만 볼 때(99 %) | 284 | 88 | 148 | 48 |
| 아래 표의 앞 여섯 원인과 `sticky`, 입력란의 폭을 두 쪽에서 모두 뺐을 때 맞게 보임 | 308 (80 %) | 106 | 143 | 59 |

1.4절의 74 %는 표시된 기능이 다 있는 쪽의 비율이었고, quirks 모드와 깨진 이미지는 세지 않았다. 맞지 않는 218쪽에 든 원인(한 쪽에 여럿이 있다. "혼자"는 앞 여섯 원인 가운데 그것만 있고, 빼면 맞는 쪽):

| 원인 | 있는 쪽 | 맞지 않는 쪽 | 혼자 | |
|---|---:|---:|---:|---|
| 이미지가 없음(원격): Chrome은 아이콘과 `alt`를 그린다 | 132 | 99 | 19 | 알고 있음(PLAN-M2.md 1.2절) |
| 인라인 `<svg>` | 102 | 80 | 1 | 뺌 |
| `transform` | 98 | 75 | 0 | 뺌 |
| `<iframe>`, `<video>`, `<audio>`, `<object>`, `<canvas>`의 자리(300 × 150 등) | 79 | 72 | 3 | **새로 찾음** |
| **quirks 모드의 배치** | 92 | 62 | **40** | **새로 찾음**(2.4절에는 이름의 대소문자만 있다) |
| `display: grid` | 52 | 43 | 2 | 뺌 |
| `margin-inline`, `margin-block`, `padding-inline` 등 | 36 | 35 | – | **새로 찾음** |
| `<body link vlink>`의 색 | 32 | 23 | – | **새로 찾음**(글자색뿐이라 이 기준에는 거의 안 걸린다) |
| `text-align: justify` | 24 | 20 | – | **새로 찾음**(왼쪽 맞춤이 된다) |
| `background-clip: text` | 6 | 6 | – | **새로 찾음**(글 대신 배경 상자가 보인다) |

`–`는 따로 빼 보지 않은 것이다. "있는 쪽"은 페이지의 글에서 센 것이라 쓰이지 않는 선언도 든다. 원인마다 하나씩 되돌려 다시 그려 보지는 않았다.

**그 뒤에 QUIRKS로 맞게 보이는 쪽이 170에서 217이 됐다**(`bae7259` 기준: quirks 33 → 75 / 92, limited quirks 22 → 27 / 34, 그 밖 115 그대로 / 259). 맞다가 틀린 쪽은 없다. 남은 quirks 17쪽은 이미지와 SVG, 글꼴 등 위 표의 다른 원인으로 보인다(처음 어긋난 곳만 봤다).

**REST로 217에서 229가 됐다**(`39f85b9` 기준: 기사 40 → 46, 문서 136 → 142, 작업 41 그대로). 모두 표준 모드의 쪽이다. 맞다가 틀린 쪽도, 틀린 채로 눈에 띄게 나빠진 쪽(다른 픽셀이 1 %p 넘게 늘거나 제자리인 낱말이 2 %p 넘게 준 것)도 없다.

quirks 모드에서 달랐던 것(작은 쪽으로 확인): `<body>`와 셀의 첫 `<h1>`·`<p>`·`<ul>`의 위 마진과 셀의 마지막 아래 마진이 없어진다(`<h1>Head</h1>`이 13px 내려간다), 표가 글자 크기를 물려받지 않는다, 단위 없는 길이, 인라인의 `line-height`, `<body>` 안의 `%` 높이, 이미지만 든 셀의 높이. 트리 빌더는 이미 quirks를 알지만 스타일과 레이아웃에 넘기지 않았다(지금은 `Document::mode`). 그 밖에 빈 블록이 든 `<li>`의 높이가 달랐다(REST가 고쳤다).

### 8.2 6.3절의 표

입력 43개를 크기의 1 %, 10 %, 100 %로 두 빌드(rustc, Rattle `-O3`)에서 돌렸다. **41개가 두 빌드 모두 한도 안이다.** 죽은 것은 없다. 표에서 가장 가까이 간 것: 저마다 다른 `style=` 417 MB(한도 450), 한글 5 MB 2.0초(5초). 넘은 둘은 표보다 센 것이다:

| 입력 | rustc | Rattle `-O3` | 한도 |
|---|---:|---:|---:|
| `<table><tr><td>`를 **함께** 10만 번(하나씩 10만 개는 0.8초, 141 MB 안) | 21.6초, 469 MB | 21.1초, 511 MB | 2초, 400 MB |
| 규칙의 `content`에 1 MB의 글, `<p>` 1만 개(`attr()`로는 0.4초, 348 MB) | 1.5초, 538 MB | 1.6초, 532 MB | 2초, 400 MB |

첫째는 레이아웃의 시간이고 표의 수에 비례한다(1만 번 2.1초): 512겹에서 납작해진 표마다 바깥의 표들이 폭을 다시 재는 것으로 보인다(추정). 385쪽에는 이런 쪽이 없다.

### 8.3 그래서

M2B를 닫는 데 막는 것은 없다. 새로 찾은 것 가운데 많은 쪽을 고치는 것을 M3 앞에 패키지 둘로 한다. 둘 다 끝났다.

- **QUIRKS**: 위의 quirks 모드 배치. 혼자서 40쪽이다.
- **REST**: `<iframe>`, `<video>` 등의 자리, 논리 속성(`margin-inline` 등)과 `inset`, `<body link>`의 색, 빈 블록이 든 `<li>`. 남은 차이는 2.4절에 있다.

`text-align: justify`와 `background-clip: text`는 다음 묶음의 후보다.
