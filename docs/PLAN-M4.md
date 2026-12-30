# M4 계획

페이지 안의 `<svg>`를 그린다. 그다음이 웹 글꼴, 그다음이 grid다(소유자가 정한 순서. 뒤의 둘은 7절에 반쪽씩). 시작점은 `97ac1d4`, 레퍼런스는 starfish-rs의 `8866dd1`이고, 둘이 Chrome과 다르면 Chrome을 따른다.

- **(측정)** 은 2026-12-30에 이 PC에서 돌려 본 것이다. Chrome은 159 headless로, 여기서 새로 쓴 작은 페이지만 그렸다. 페이지의 수는 M2B 1.1절의 385쪽을 스크립트가 글로 훑은 것이다(그리지 않았다). **(추정)** 은 추정, **(읽음)** 은 코드를 읽은 것이다. 표시가 없는 것은 결정이다.
- 진행 규칙, 방언, 완료 기준은 PLAN.md 2.3절, 4.1절, 7절 그대로다.

## 1. 범위

### 1.1 무엇이 페이지에 있는가 (측정)

**PLAN-M3.md 8.6절의 102쪽은 `<svg`라는 글이 있는 쪽이다.** HTML 파서로 다시 세면:

| | 쪽 |
|---|---:|
| 글에 `<svg`가 있음 | 102 |
| 그 가운데 시트의 `url("data:…")`(29)나 `<img>`(1)에만 있음. 인라인 SVG가 아니다 | 30 |
| `<svg>` 요소가 있음 | **72** |
| 그 가운데 요소가 모두 `display: none` 등으로 숨었거나(20) 자리만 있고 도형이 없음(3) | 23 |
| 도형이 보이는 `<svg>`가 있음(기사 34, 문서 8, 작업 7) | **49** |

- "혼자" 틀리는 44쪽은 이 49쪽과 어긋나지 않는다. 다만 44쪽의 이름이 남아 있지 않고 다시 그리지 않았으므로, 그 안에 `data:` 때문인 쪽이 있는지는 모른다. 아래의 표는 49쪽을 분모로 한다.
- 숨었는지와 어느 선언이 걸리는지는 스크립트가 셀렉터(태그, id, class, 속성, `:not()`, `>`)와 `@media`를 800×600으로 읽어 정했다. `+`, `~`와 상태 셀렉터는 걸리지 않는 것으로 봤다. 요소 몇 개는 틀릴 수 있다.

49쪽에서 보이는 것이 쓰는 기능(쪽):

| 기능 | 쪽 | 기능 | 쪽 |
|---|---:|---|---:|
| `<path>` | 43 | `<use>`, `<symbol>` | 15 |
| 호(`A`, `a`) | 30 | 안의 `<svg>` | 5 |
| 2차 곡선(`Q`, `T`) | 2 | `transform` 속성 | 7 |
| `<rect>` / `<circle>` / `<ellipse>` | 16 / 13 / 2 | CSS `transform`이 안의 요소에 | 7 |
| `<line>` / `<polyline>` / `<polygon>` | 9 / 8 / 7 | CSS `transform`이 바깥 `<svg>`에 | 7 |
| 시트나 `style=`의 SVG 속성(`fill` 13, `stroke-width` 4) | 20 | `opacity` | 4 |
| 선(`stroke`) | 18 | `transform-origin` | 2 |
| 둥근 끝이나 이음 | 11 | `<mask>` / `<image>` / 선형 그라디언트 | 2 / 2 / 2 |
| `currentColor` | 17 | `<clipPath>` / `<text>` / `<marker>` / `<pattern>` | 각 1 |
| `evenodd` | 14 | `stroke-dasharray` / 도형의 `%` / 다른 파일의 `<use>` | 각 1 |
| `var()` | 8 | `<filter>`, `<foreignObject>`, 방사형 그라디언트 | 0 |
| `viewBox`가 없음 | 20 | `preserveAspectRatio` | 1 |

- 경로의 명령은 열 가지가 모두 나온다. 72쪽에서 `M` 64쪽, `h` 59, `l` 59, `c` 58, `s` 46, `a` 31, `q` 2, `t` 1(대소문자는 따로 센 것이고, 많은 쪽을 적었다).
- `transform` 속성의 함수: `translate` 8, `matrix` 3, `scale` 2(72쪽에서). CSS의 것: `translate`, `translateX`, `translateY`(px)와 `rotate(deg)`. `skew`는 0쪽이다.
- 크기의 단위: 수 33쪽, `px` 5, `em` 2, `%` 1, 없음 54(한 쪽에 여럿이 있다). `viewBox`가 `0 0`에서 시작하지 않는 것 8쪽.
- 한 페이지의 최대: `<svg>` 1,002개, SVG 요소 28,802개, 경로의 수 167,634개, 한 경로 4,156개(글로 15,496자), 보이는 도형 310개, 깊이 15.
- `<img>`의 SVG: 파일이 이 PC에 있거나 `data:`인 것 11쪽. 시트에 `data:` SVG가 있는 것은 68쪽인데, 엔진에 `url()` 배경이 없어 이 계획과 상관이 없다.

기능을 하나씩 더할 때 **49쪽 가운데 모두 갖추어지는 쪽**(측정):

| 묶음 | 더하는 것 | 갖춘 쪽 |
|---|---|---:|
| 바탕 | 채운 직선과 3차 곡선, `evenodd`, 기본 도형, `currentColor`, `rgba()`, `var()` | 6 |
| FILL | 호 8, 시트의 속성 15, `transform` 속성 18, `preserveAspectRatio` 19와 안쪽 CSS `transform`, `opacity` | **19** |
| STROKE | 선 24, 끝과 이음 27 | **27** |
| USE | `<use>`, `<symbol>`, 안의 `<svg>` | **34** |
| USE | 바깥 `<svg>`의 CSS `transform`(px과 deg) | **38** |
| 뺌 | `<mask>` +2, `<image>` +2, `transform-origin`과 `%` +2, 선형 그라디언트 +1, `<clipPath>` +1 | 46 |
| 뺌 | 한 쪽이 `stroke-dasharray`, `<marker>`, `<pattern>`, `<text>`, 도형의 `%`를 모두 씀; 다른 파일의 `<use>` 1; `param()` 1 | 49 |

STROKE와 USE를 바꾸면 USE 뒤가 25쪽이라 STROKE가 먼저다. `evenodd`를 빼면 9쪽, `opacity`를 빼면 2쪽을 잃는다(FILL~USE가 다 있을 때).

여기서 얻는 쪽은 **많아야 34쪽 남짓**(44 × 38 / 49, 추정)이다. 다른 원인이 겹친 쪽은 그 원인이 없어져야 맞는다.

### 1.2 넣는 것

1. 인라인 `<svg>`의 상자: 대체 요소의 크기, 비율, 기준선. `width`와 `height` 속성은 CSS의 힌트다.
2. `viewBox`, `preserveAspectRatio`(아홉 자리, `none`, `meet`, `slice`. 한 함수다).
3. `<path>`의 모든 명령, `<rect>`(`rx`, `ry`), `<circle>`, `<ellipse>`, `<line>`, `<polyline>`, `<polygon>`, `<g>`, `<a>`.
4. `fill`, `fill-rule`, `fill-opacity`, `stroke`, `stroke-width`, `stroke-linecap`, `stroke-linejoin`, `stroke-miterlimit`, `stroke-opacity`, `opacity`, `transform`, `display`, `visibility`, `color`: 속성, 시트, `style=` 모두 캐스케이드를 지난다.
5. `<use>`(`href`, `xlink:href`, 같은 문서의 `#id`), `<symbol>`, `<defs>`, 안의 `<svg>`.
6. 바깥 `<svg>`의 CSS `transform`: 그림에만, px과 deg만(결정 1).

`transform`의 함수는 `matrix`, `translate`, `translateX`, `translateY`, `scale`, `rotate`다. 목록에 다른 것이 있으면 Chrome이 오류를 볼 때처럼 전체를 버린다.

### 1.3 넣지 않는 것과 이유

- **`<mask>`, `<clipPath>`, 그라디언트, `<image>`, `<text>`, `<marker>`, `<pattern>`, `stroke-dasharray`, `transform-origin`.** 각각 0~2쪽을 더 갖추게 한다. `<mask>`와 `<clipPath>`는 레이어 하나씩을 더 잡아 한도도 새로 필요하다. 결정 2.
- **`<filter>`, `<foreignObject>`, `<switch>`, 방사형 그라디언트, `skew`, SMIL.** 보이는 쪽이 0이다. 레퍼런스의 `svg_filter.rs`(2,502줄)는 옮기지 않는다.
- **`<img>`와 배경의 SVG.** 11쪽 가운데 이 범위로 다 갖추는 것이 3쪽이고(6쪽은 `<mask>`), 글로 보아 그것만이 원인인 쪽은 0쪽이다. 결정 3.
- **HTML 요소의 `transform`.** PLAN.md 1절의 2D transform이 한다. 6번이 읽는 값을 그때 함께 쓴다.
- **캐시.** 같은 아이콘이 거듭 나와도 매번 푼다. 가장 많은 페이지가 도형 310개다.

### 1.4 알면서 두는 차이

- `<use>`의 복사본에 걸리는 셀렉터는 **원래 자리**로 정한다. Chrome에서는 복사본의 밖을 묻는 셀렉터가 걸리지 않는다: `<svg class=home><symbol id=s><path>`를 다른 곳에서 부르면 `.home path{}`가 Chrome에서는 걸리지 않고(측정) 우리에게는 걸린다. 부른 자리의 `.place path{}`는 둘 다 걸리지 않고, `symbol path{}`는 둘 다 걸린다. **가장 흔한 꼴은 `svg path { fill: red }`나 `svg * { .. }`이다**: 스프라이트의 아이콘이 우리에게는 빨갛고, Chrome에서는 `<use>`의 `fill`이다(USE의 검토에서 측정).
- 복사본 안의 `var()`와 `em`도 원래 자리의 것으로 푼다(측정, 9.4절).
- 곡선의 가장자리는 Chrome과 다르다(1.6절).
- 두 부분이 한 픽셀을 나누어 가져도 넓이가 맞다. 채움도 선처럼 `merged`를 거친다(9.5절). 한 쪽의 걸음 20,000,000을 다 쓴 뒤의 도형만 전처럼 틀린다: 규칙을 넓이의 합에 매기므로 255까지 다르다.
- 가로와 세로로 다르게 늘린 `<svg>`에서도 선은 사용자 공간에서 만들어 옮기므로 맞다. 1px 이하인 선은 Chrome이 더 옅게 그린다(9.3절).
- 안쪽 `<svg>`와 `<symbol>`은 픽셀에 맞추어 자르고, 회전한 것은 둘러싼 네모에서 자른다. Chrome은 반 픽셀도 섞고, 회전한 변에서 자른다(측정, 9.4절).
- 바깥 `<svg>`를 돌려도 배경과 테두리는 돌지 않고, 쌓임 맥락도 생기지 않는다.
- `x`, `r`, `d` 같은 기하 속성을 CSS로 적은 것(1쪽), `paint-order`, `vector-effect`는 읽지 않는다.
- `fill: url(#x)`는 `url(#x) 색`의 색이나 `none`이다. 그라디언트가 있는 도형은 비어 보인다.
- `<a>`에 적은 속성(`<a fill=red>`)은 듣지 않는다. 링크마다 속성을 더 찾는 값이 든다. `<g>`에 적으면 된다.
- 도형 밖의 글(`<svg>text</svg>`), `<title>`은 Chrome처럼 보이지 않는다(측정). `<text>`는 뺐으므로 보이지 않는다.

### 1.5 `<svg>`가 배치에 들어가는 방식 (모두 측정)

폭 400px인 블록 안. `V`는 `viewBox="0 0 40 20"`이다. 이 표가 BOX의 시험이다.

| `<svg>` | 크기 |
|---|---|
| 아무것도 없음 / `V`만 | 300×150 / **400×200**(폭을 채운다) |
| `width=50` / `width=50 V` / `height=50 V` / `height=50` | 50×150 / 50×25 / 100×50 / 300×50 |
| `50% × 50%` 높이가 `auto`인 블록, `V` / 없이 | 200×100 / 200×150 |
| `100% × 100% V`, 400×100 안 | 400×100 |
| `1em × 1em`, 글자 20px | 20×20 |
| `50×50 V`에 CSS `width:auto`, `height:auto`, 또는 둘 다 | 50×50. 속성이 원래 크기다 |
| `50×30`(`V`가 있든 없든)에 CSS `width:100px; height:auto` | 100×**60**. 비율도 속성의 것이다 |
| `50×30`, 폭 30 안에서 `max-width:100%` / `height:auto`도 | 30×30 / 30×18 |
| `V`만, `max-width:100px` / `max-height:100px` / `min-width:500px` | 100×50 / 200×100 / 500×250 |
| `V`만, inline-block이나 float나 셀 안 | **0×0**. 채울 폭이 없고 최대 폭에 0을 더한다 |
| 아무것도 없음, 또는 `width=100% V`, float 안 | 300×150 |
| `V`만 `position:absolute`(`left`와 `right`가 0이어도) / 네 변이 0이고 `V`가 없음 | 400×200 / 300×150 |
| 가로 flex에서 `V`만 / 옆에 45px인 글 | 400×200 / 355×177.5 |
| 가로 flex에서 `50×50`인데 20px만 남음 | 20×50 |
| 가로 flex, 높이 90인 줄, CSS `width:50px`, `V` | 50×90(늘어난다) |
| `V`만, `padding:3px; border:2px` | 테두리까지 400×205 |

- `display`는 `inline`이고 아래 끝이 글의 기준선에 놓인다. 그래서 줄에 혼자 있으면 블록이 4px 더 높다(16px DejaVu).
- 속성을 못 읽으면(`""`, `abc`, `30 px`, `30;`, `auto`, `inherit`) `100%`다. 음수면 없는 것과 같다. `+30`, `30PX`, `1e1`, `1in`, `10vw`, `calc(10px + 5px)`는 읽는다.
- `viewBox`는 쉼표나 공백으로 나눈 수 넷이다. 셋이나 다섯, `20px`, `0,,0`, 음수, `f32`를 넘는 수는 없는 것과 같다. 폭이나 높이가 0이면 비율이 없고 **아무것도 그리지 않는다**.
- 자르기: 바깥 `<svg>`는 내용 상자에서 자르고 `overflow:visible`이면 자르지 않는다. 바깥의 `x`와 `y`는 뜻이 없다. 안의 `<svg>`와 `<symbol>`도 자른다.

지금의 `replaced_size`가 표의 대부분을 이미 한다. 새로 필요한 것은 "비율만 있고 크기가 없으면 폭을 채운다"(`Natural::fills`) 하나다.

### 1.6 그리기에서 Chrome이 하는 것 (모두 측정)

| | Chrome |
|---|---|
| `fill`이 못 읽는 값이나 빈 값 | 물려받은 것 |
| 시트와 속성 | 시트가 이긴다. 속성의 특이성은 0이고 `*{}`에도 진다 |
| 바깥 HTML 요소의 `fill`, `stroke` | 물려받는다 |
| `d`의 잘못 | 그 앞까지 그린다. `1e39`와 2인 플래그도 잘못이다. `M`이 없으면 아무것도 그리지 않는다 |
| `points`의 잘못 / 홀수 개 | 아무것도 그리지 않음 / 마지막 하나를 버림 |
| 좌표 ±1e9, 1e10 | 맞게 채운다 |
| 붙여 쓴 플래그 `a20 20 0 0140 0`, 너무 작은 반지름 | 읽는다. 반지름을 늘린다 |
| 길이가 0인 선 | `M10 10Z`와 `h0`: 둥근 끝은 점, 네모 끝은 네모. `M`만 있으면 없음 |
| `stroke-width` 0 / 음수나 못 읽는 값 | 없음 / 물려받은 것 |
| `transform`의 끝에 잘못 | 전체를 버린다. `scale(0)`과 0인 행렬은 그리지 않는다 |
| CSS `transform`과 속성 | CSS가 이긴다. 안의 요소는 0,0을, 바깥 `<svg>`는 상자의 가운데를 돈다. 단위가 없는 CSS `translate(20,20)`은 무효 |
| 바깥 `<svg>`의 `transform` 속성 | CSS와 같다 |
| `<g opacity>` | 한 그림으로 섞는다. 도형 하나의 채움과 선도 그렇다 |
| `<use>` | 물려받는 속성과 `color`는 **부른 자리의 것**. `<symbol>`은 `x y width height`(없으면 100%)의 창. 같은 id면 첫째. `display:none`인 `<svg>` 안의 것도 되고, 스스로 `display=none`인 것은 안 된다. 자기를 품은 것은 그리지 않는다 |
| `<rect rx=10>` | `ry`도 10. 변의 반에서 멈춘다. 음수 폭과 `r=0`은 없음 |
| 모르는 요소 | 그 안의 것도 그리지 않는다 |

가장자리를 참 넓이(픽셀마다 32×32 표본)와 비교한 것(검정, 255 단계):

| 모양 | 가장 큰 차이 | 가장자리의 평균 |
|---|---:|---:|
| 반 픽셀에 걸친 `<rect>` | 4 | 2 |
| 직선으로 된 별(`evenodd`, `nonzero`) | 13 | 2 |
| 빗변이 긴 세모 | 25 | 8 |
| 0.5px 선 | 27 | 16 |
| 3차 곡선, 채움 / 2px 선 | 52 / 74 | 10 / 12 |
| 원(`r=9.7`) | 74 | 26 |

직선은 참 넓이에 가깝고, 곡선은 Chrome이 반의 반 픽셀쯤 어긋난다(적은 수의 선분으로 나누기 때문으로 보인다, 추정). 이것을 흉내 내지 않고 참 넓이를 그린다. 맞닿은 두 도형 사이의 비침은 Chrome과 같다(0.5에서 만나면 191, 측정).

## 2. 보안과 한도

페이지는 믿지 않는다. 서버가 보낸 HTML은 이미 8 MB까지다(`MAX_PAGE_HTML`).

### 2.1 이미 막는 것 (읽음)

- 요소의 깊이 512(`MAX_DEPTH`). 한 페이지의 셀렉터와 선언 50만 개.
- 그리는 시간 5초와 같은 양의 싼 그림, 열린 레이어 256 MB(`paint/src/raster.rs`의 `LIMITS`). **레이어의 한도는 `opacity`를 `PushLayer`로 그리면 그대로 걸린다.** 시간의 한도는 `cost()`가 `FillPath`를 알아야 걸린다.
- 이미지 한 변 20,000px(`MAX_DIMENSION`).

### 2.2 새 한도

| 무엇 | 한도 | 근거와 넘으면 |
|---|---:|---|
| 한 페이지에서 그리느라 읽는 속성의 글 | 16 MB. 요소마다 64바이트를 더한다 | `<use>`가 거듭 읽는 것을 셀 때마다 뺀다. 두 배씩 느는 `<use>`와 큰 경로의 거듭 부르기가 여기서 멈춘다. 가장 큰 페이지가 약 3 MB(추정: 요소 28,802개와 수 167,634개). 넘은 뒤의 도형은 없다 |
| 한 페이지의 펴진 선분 | 1,048,576개(16 MB) | 곡선과 선 두께가 만드는 것까지. 디스플레이 리스트의 메모리다 |
| 겹친 채움과 선의 둘레를 찾는 걸음 | 한 페이지에 20,000,000, 채움과 선이 함께 | 넘은 뒤의 도형은 조각 그대로 그린다(9.3절, 9.5절) |
| 레이어 | 픽셀 하나에 14ns로 세어 5초 | 800×600인 것 744개까지. 넘은 뒤의 것은 `opacity` 없이 그린다(9.5절) |
| `<g>`, `<svg>`, `<use>`의 깊이 | 모두 더해 512 | `<use>`의 사슬은 DOM의 깊이로 막히지 않는다. 걷는 함수의 재귀다 |
| 자기를 품은 `<use>` | 그리지 않음 | 열려 있는 대상의 목록에서 찾는다 |
| 곡선 하나의 선분 | 64 | 0.1px 안으로 나누고 거기서 멈춘다. 반지름 1,300px인 사분원까지 0.1px(추정) |
| 둥근 이음과 끝 하나 | 64 | 같음 |
| 수 | `f32`로 유한한 것 | `d`에서 넘으면 거기서 끝(Chrome). 행렬을 지나 유한하지 않게 된 도형은 없다 |
| 화면 밖의 선분 | 셈하기 전에 `f64`로 자름 | 왼쪽과 오른쪽 밖은 변으로 붙이고 위아래는 자른다. ±1e9인 네모도 맞게 채워지고, 선분 하나가 페이지의 폭과 높이보다 많은 칸을 지나지 않는다 |
| 한 번에 덮는 픽셀 | 4,194,304 | 큰 도형은 띠로 나눈다. 메모리는 약 20 MB. 이유는 3.2절 |
| `stroke-width`, 뾰족한 이음의 길이 | 따로 없음 | 결과를 위의 규칙으로 자른다 |
| `viewBox` | 따로 없음 | 행렬이 유한하지 않으면 그리지 않는다 |

- `stroke-dasharray`를 넣지 않으므로 점선의 개수에 대한 한도는 없다. 나중에 넣으면 조각마다 선분 한도에서 빼야 한다.
- id는 페이지마다 한 번 표로 만든다. `<use>`마다 문서를 훑으면 크기의 제곱이 된다. `<use>`가 없으면 만들지 않는다.
- 막지 못하는 것: 도형을 품은 DOM과 스타일의 시간과 메모리. PLAN-M3.md 8.6절의 `<p>` 8 MB와 같은 문제이고 같은 답이 필요하다.

## 3. 설계와 인터페이스

### 3.1 흐름

- **html, dom**: 바꾸지 않는다. SVG 안의 `/>`, `CDATA`, `<title>`은 이미 맞다(읽음). 이름은 소문자다: `viewbox`, `xlink:href`, `lineargradient`.
- **style**: 숨은 요소에도 스타일이 있으므로(읽음) `display:none`인 `<svg>` 안의 `<symbol>`을 그대로 쓸 수 있다. SVG 속성은 **요소가 스스로 적은 것만** `SvgStyle`에 담고 물려주지 않는다. 물려받기는 `paint`가 걸으면서 한다. `<use>`의 복사본이 부른 자리에서 물려받게 하는 가장 작은 길이다. `inherit`는 `None`이면 된다.
- **layout**: `is_replaced`에 `svg`를 더하고 `Natural`을 1.5절대로 낸다. 안의 요소에는 상자가 없다.
- **paint**: `<svg>`의 상자를 만나면 DOM을 걸으며 행렬과 물려받은 값을 들고 도형마다 `FillPath`를 낸다. 선도 채운 도형이다.
- **raster**: `FillPath`를 띠마다 `cover`로 덮개로 만들어 이미 있는 `fill_mask`로 칠한다.

### 3.2 지금 있는 것을 얼마나 쓰는가 (읽음)

- **글리프 래스터라이저의 `rasterize`는 그대로 쓰지 못한다.** 상자가 8,192 em²로 막혀 있고, 화면 밖을 자르지 않고, `evenodd`가 없고, 칸의 번호를 `f32`로 셈해 약 1,600만 픽셀부터 틀린다. 그 안의 `Accumulator::line`(선 하나가 지나는 칸마다의 넓이)은 그대로 쓴다. 새 함수 `cover`가 자르기, 줄마다 0에서 시작하는 합, 두 규칙을 더한다. `rasterize`는 한 바이트도 바뀌지 않는다.
- 넓이의 합 `s`에서 `nonzero`는 `min(|s|, 1)`, `evenodd`는 `1 - |s mod 2 - 1|`이다. 그래서 따로 정렬할 변의 목록이 없다. 합이 참 넓이가 되도록 도형이 먼저 `merged`를 거친다(9.5절).
- 선은 조각으로 만든다: 선분마다 네모, 이음마다 **바깥쪽의 쐐기만**, 끝마다 모자. 모두 같은 방향으로 돌면 맞닿은 변은 정확히 지워지고 겹친 안쪽은 1에서 막힌다. 이음마다 온전한 원을 놓으면 가장자리가 두 번 세어져 진해지므로 하지 않는다.
- `raster`의 `Mask`, `fill_mask`, `PushLayer`, `sin_cos`(`paint/src/raster.rs`. 행렬은 `style`이 만들므로 그리로 옮긴다)를 쓴다. 호를 3차 곡선으로 바꾸는 데 필요한 각은 `sin_cos`와 `sqrt`로만 얻는다: `atan2`는 방언에서 막혀 있으므로, 중심에서 두 끝으로 가는 단위 벡터를 90도가 넘지 않을 때까지 반으로 나눈다.
- 둥근 네모(`RoundRect`)와 `fill_gradient`는 쓰지 않는다. `transform`이 걸린 `<rect>`는 경로여야 하고, 같은 도형을 두 길로 그리면 두 번 맞추어야 한다.

### 3.3 시그니처

아래는 있는 타입을 대신하는 것을 넣은 작은 크레이트로 rustc 1.95와 `tool/rattle.sh test`를 통과했다(측정, 시험 셋). `check-dialect.sh`가 짚은 것은 `style` 밖에 둔 대역의 `Rc`뿐이다.

```rust
// crates/glyph
/// The covered part of each pixel of `area` (left, top, right, bottom), times 255, row by row.
pub struct Coverage { pub area: [i32; 4], pub data: Vec<u8> }
/// Fills closed contours, given as lines `[x0, y0, x1, y1]` in px. `None` if none of them is in `clip`,
/// if a value is not finite, or if `clip` has more than `MAX_COVER` pixels.
pub fn cover(lines: &[[f32; 4]], clip: [i32; 4], even_odd: bool) -> Option<Coverage>;

// crates/style
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SvgPaint { None, CurrentColor, Color(Rgba) }
pub enum LineCap { Butt, Round, Square }
pub enum LineJoin { Miter, Round, Bevel }
/// `a b c d e f` of `matrix()`.
pub type Matrix = [f32; 6];
/// What an element itself declares. `None` is what it inherits, which hangs on the `<use>` it is shown by.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SvgStyle {
    pub fill: Option<SvgPaint>, pub fill_opacity: Option<f32>, pub even_odd: Option<bool>,
    pub stroke: Option<SvgPaint>, pub stroke_opacity: Option<f32>,
    /// In user units.
    pub stroke_width: Option<f32>,
    pub cap: Option<LineCap>, pub join: Option<LineJoin>, pub miter_limit: Option<f32>,
    /// Not inherited.
    pub transform: Option<Matrix>,
}
// ComputedStyle: pub svg: Option<Rc<SvgStyle>>, not inherited

// crates/layout
pub struct ViewBox { pub x: f32, pub y: f32, pub width: f32, pub height: f32 }
/// A valid `viewBox`. One of its sides can be 0: then nothing is drawn, and there is no ratio.
pub fn view_box(value: &str) -> Option<ViewBox>;
// Natural: pub fills: bool    There is a ratio and no size: it is as wide as there is room.

// crates/paint
// PaintCmd: a shape of an `<svg>`: closed contours as lines on the page, cut to `clip`.
FillPath { lines: Vec<[f32; 4]>, even_odd: bool, color: Rgba, clip: Rect },
/// What may still be drawn on this page, and the first element of each id.
pub(crate) struct Budget<'a> { bytes: usize, lines: usize, ids: BTreeMap<&'a str, NodeId> }
pub(crate) fn emit_svg(b: &LayoutBox, doc: &Document, styled: &StyledTree, left: &mut Budget, out: &mut Vec<PaintCmd>);
pub(crate) enum Seg { Move((f32, f32)), Line((f32, f32)), Cubic((f32, f32), (f32, f32), (f32, f32)), Close }
pub(crate) type Contour = (Vec<(f32, f32)>, bool);
pub(crate) fn parse_path(d: &str) -> Vec<Seg>;
pub(crate) fn flatten(path: &[Seg], scale: f32, left: &mut Budget) -> Vec<Contour>;
pub(crate) fn outline(contours: &[Contour], stroke: &Stroke, left: &mut Budget) -> Vec<Contour>;
```

약속: (1) `SvgStyle`은 SVG 속성이 하나라도 걸린 요소에만 있다. 다른 요소는 포인터 하나만큼 커진다. (2) 이 속성들은 SVG 요소가 아니어도 읽는다: `<div style="fill:red">`이 안의 `<svg>`에 물려준다(1.6절). `emit_svg`는 바깥의 조상에서 시작값을 모은다. (3) 형제가 스타일을 나누는 비교에 들도록 SVG 속성을 `hints.rs`의 `attributes`에 더한다. (4) 색에 `fill-opacity`를 곱하고, `opacity`는 칠이 하나뿐인 도형이면 색에, 아니면 `PushLayer`로 간다. (5) `dump display`에 `FillPath`의 글자 하나를 더한다. 레퍼런스의 덤프와는 비교하지 않는다.

### 3.4 레퍼런스에서 옮길 것

| 레퍼런스 `8866dd1` | |
|---|---|
| `svg_path.rs`(874줄, 시험이 약 230): 토크나이저, 상태, `arc_to_cubics`, `parse_points` | **옮긴다.** 다르게 할 것: 삼각함수, `points`의 잘못은 전체를 버림, 2차 곡선은 3차로 |
| `svg_viewport.rs`(129줄): `fit`, `length` | **옮긴다.** 창의 크기를 `thread_local`에 두는 것은 방언에서 막혔으므로 인자로 넘긴다. `em`은 16이 아니라 요소의 글자 크기 |
| `display.rs`의 `walk_svg`, `walk_svg_use`, `SvgCtx` | 걷는 순서만 따른다. 속성과 `style=`을 글로 읽고 **시트를 보지 않는데**, 20쪽이 시트를 쓴다 |
| `inline.rs`의 E108-M9("비율만 있으면 줄을 채움") | 규칙이 같다. 우리 `replaced_size`에 넣는다 |
| 선(`tiny_skia::Stroke`) | 외부 크레이트다. 새로 쓴다 |
| `svg_filter.rs`, `smil.rs`, `<textPath>`, `<marker>`, `<pattern>`, `<mask>` | 옮기지 않는다. 쓰는 쪽이 0~2쪽 |

처음 SVG를 들인 커밋은 `42a58cc`(상자와 도형), `55c650b`(경로), `82eda91`(`<g>`, `transform`), `4ec1edd`(`<use>`)이고, 시험을 포함해 약 3,600줄이다.

## 4. 작업 패키지

**한 번에 하나만** 돌린다. 줄은 시험을 포함한 추정이다.

| 순서 | 패키지 | 줄 | 먼저 | 갖춘 쪽(49 가운데) |
|---:|---|---:|---|---:|
| 1 | BOX | 250 | – | 0. 다만 자리가 맞으므로 아이콘이 작은 쪽은 이것만으로도 맞을 수 있다(기준이 다른 픽셀 1 %다) |
| 2 | FILL | 1,100 | BOX | 19 |
| 3 | STROKE | 450 | FILL | 27 |
| 4 | USE | 400 | FILL, STROKE | 38 |
| 5 | V-M4 | 200 | 전부 | 검증 |

합계 약 2,400줄. BOX의 PR에서 385쪽을 한 번 그려(5절) 1.1절의 44쪽을 다시 정한다. 뒤의 패키지가 얻는 쪽을 그때부터 잴 수 있다.

**BOX.** 소유: `layout/src/{replaced,block,flex,intrinsic,absolute,lib}.rs`, `layout/src/inline/widths.rs`, `style/src/{hints,ua}.rs`, `paint/src/display.rs`(지금의 `emit_image`가 회색 틀을 그리지 않게).
- UA 시트에 `svg { overflow: hidden }`. `width`와 `height` 속성은 CSS의 길이로 읽어 힌트로 넣고, 못 읽으면 `100%`다. `natural`은 속성이 길이일 때만 크기로 본다(`em`은 요소의 글자 크기).
- 시험: `svg_box_sized_from_attrs_inline_replaced`, `svg_attrs_are_its_natural_size_under_css`, `svg_box_default_300x150`, `svg_box_from_viewbox_only`, `block_svg_negative_top_margin_centred`(`layout/src/lib.rs`). 새로: 1.5절의 표와 두 목록 전부.

**FILL.** 소유: `glyph/src/{lib,cover}.rs`(새 파일 하나), `style/src/{computed,properties,hints,svg}.rs`(`svg.rs`가 새것), `paint/src/{svg,svg_path}.rs`(새것), `paint/src/{lib,display,raster}.rs`, `engine/src/dump.rs`.
- 첫 커밋은 `cover`와 `FillPath`만, 둘째가 경로, 셋째가 걷기다. `cost()`의 값은 선분과 픽셀의 시간을 재서 정하고, 시간이 다 되면 그리지 않는다(`cheap`이 빈 목록).
- `all`과 `var()`가 새 속성에도 걸리게 `properties.rs`의 세 자리(`apply_declaration`, `apply_wide_keyword`, 복사하는 표)를 함께 고친다.
- 시험(`svg_path.rs`): `triangle_move_line_close`, `h_v_become_lineto`, `cubic`, `smooth_cubic_reflection`, `smooth_cubic_no_prev_uses_current`, `quad_and_smooth_quad_reflection`, `relative_to_absolute`, `implicit_repeat_move_becomes_line`, `number_quirks`, `arc_quarter_circle`, `arc_abutted_flags`, `arc_degenerate_zero_radius_is_line`, `arc_degenerate_same_point_skipped`, `malformed_parses_valid_prefix`, `empty_is_empty`, `points_basic`, `points_sign_separator`, `points_odd_trailing_dropped`; `view_boxes_fit`; `display.rs`의 `svg_rect_emits_red_fill_at_translated_coords`, `svg_viewbox_scales_transform`, `svg_color_formats_all_parse`, `svg_default_fill_is_black`, `svg_fill_opacity_folds_into_alpha`, `svg_inline_style_overrides_presentation_attr`, `svg_unknown_tag_skipped`, `svg_empty_path_emits_no_command`, `svg_g_transform_composes_into_shape`, `svg_nested_g_transform_composes`, `svg_g_fill_inherited_by_child`, `svg_child_overrides_g_fill`, `svg_inherit_keyword_takes_parent_value`; `lib.rs`의 `svg_path_fill_rule_evenodd_makes_center_hole`, `svg_path_arc_renders_curved`. 새로: 1.6절의 표에서 선과 `<use>`를 뺀 줄, 시트의 `fill`, 화면 밖으로 나간 도형이 안에서 같음, 띠의 경계에서 같음, 무작위 바이트로 죽지 않음.

**STROKE.** 소유: `paint/src/{stroke,svg}.rs`(`stroke.rs`가 새것), `style/src/{svg,properties,hints}.rs`.
- 끝과 이음의 셋씩, `stroke-miterlimit`(기본 4), 닫힌 윤곽, 길이가 0인 선. 두께는 사용자 공간에서 더하고 행렬로 옮긴다.
- 시험: `svg_fill_none_with_stroke_emits_stroke_only`, `svg_stroke_cap_and_join_parsed`, `svg_miterlimit_parsed_and_validated`, `svg_stroke_props_inherit_from_g`(점선을 뺀 줄), `svg_group_opacity_is_not_inherited_as_stroke_opacity`, `svg_polyline_strokes_legs`, `svg_polyline_round_cap_extends_past_endpoint`, `svg_miterlimit_bevels_sharp_join`. 새로: 모든 조각이 같은 방향, 직선 하나의 덮개가 네모의 덮개와 같음, 되돌아오는 선, 1.6절의 줄.

**USE.** 소유: `paint/src/svg.rs`, `display.rs`(id의 표).
- `<use>`, `<symbol>`, 안의 `<svg>`, 창마다 자르기, 바깥 `<svg>`의 `transform`(상자의 가운데를 돈다).
- 시험: `svg_use_instantiates_defs_target_at_offset`, `svg_symbol_renders_only_via_use`, `svg_use_xlink_href_resolves`, `svg_use_cycle_terminates`. 새로: 1.6절의 `<use>` 줄 전부, 두 배씩 느는 `<use>`, 부른 자리의 색.

**V-M4.** 소유: `tool/`의 새 스크립트와 `tests/golden/m4`. 구현하지 않은 에이전트가 5절 전부를 한다.

## 5. 검증

공통 기준은 M3와 같다(`cargo test`, `tool/rattle.sh test`, `check-dialect.sh`, `diff-builds.sh`, 지금까지의 모든 골든. `<svg>`가 없는 페이지는 한 바이트도 바뀌지 않는다). M4의 조건:

1. **Chrome 골든**(`tests/fixtures/m4`, `tool/m4-pages.txt`. 글자는 투명, `chrome-diff.sh`가 목록을 하나 더 읽게 한다):

   | 페이지 | 보는 것 | 허용 | 패키지 |
   |---|---|---|---|
   | `svgbox` | 1.5절의 크기. `<svg>`마다 배경색 | 다른 픽셀 0 | BOX |
   | `svgfill` | 1.6절의 규칙을 픽셀에 맞춘 네모로 | 다른 픽셀 0 | FILL |
   | `svgpath` | 여러 배율의 아이콘 꼴 경로, 호, `evenodd`, `opacity` | 아래 | FILL |
   | `svgstroke` | 끝과 이음, 원, 가는 선 | 아래 | STROKE |
   | `svguse` | `<use>`의 규칙을 픽셀에 맞춘 네모로, 90도 돌린 `<svg>` | 다른 픽셀 0 | USE |

2. **가장자리의 허용.** `pngdiff.py --far 80 --max-far-pixels 0`, 그리고 영역마다 `--ink-tolerance 0.03`. 앞의 것은 1.6절에서 Chrome이 참 넓이와 다른 최대(74)에 조금을 더한 것이고, 뒤의 것은 두께나 자리가 틀려도 80 안에 드는 것을 잡는다. 직선만 있는 도형은 `--far 32`로 따로 본다(최대 27). 다른 픽셀의 수는 두지 않는다: 원 하나의 가장자리 75픽셀 가운데 26픽셀이 32를 넘는다(측정). 이 값을 넘으면 값을 올리지 말고 원인을 찾는다.
3. **두 빌드가 같음.** `cover`와 `outline`은 `f32`와 `f64`의 사칙과 `sqrt`만 쓴다. `diff-builds.sh`가 새 페이지 모두를 바이트로 비교한다.
4. **적대적인 입력**(`cap.sh 1G`, 두 빌드, 너비 800. 시간과 메모리는 추정한 상한이고 V-M4가 조인다):

   | 패키지 | 입력 | 시간 | 메모리 |
   |---|---|---:|---:|
   | BOX | `width`와 `height`가 `1e38`, `NaN`, `-0`, `1e-45`; `viewBox`가 `0 0 1e-38 1e38`, `-3e38 0 3e38 1`; `<svg>` 10만 개 | 2초 | 400 MB |
   | FILL | 8 MB인 `d` 하나: `L`만, `A`만, `T`만, 수가 아닌 글만 | 6초 | 500 MB |
   | FILL | 화면을 꽉 채우는 도형 10만 개; 높이 20,000인 `<svg>`에 같은 것; 좌표 ±3e38; `matrix(1e38 …)` 겹치기 | 11초 | 500 MB |
   | FILL | `<g>` 100만 겹; `<g opacity=.5>` 500겹이 화면을 채움 | 6초 | 700 MB |
   | STROKE | `stroke-width` 1e38과 1e-45; `stroke-miterlimit` 1e38에 거의 접힌 선 10만 개; 점 100만 개에 둥근 이음 | 6초 | 500 MB |
   | USE | 자기, 부모, 서로를 부름; 단계마다 둘씩 부르는 40단계; 사슬 10만 개; 1 MB인 경로를 1만 번; `<svg>` 안의 `<svg>` 500겹을 거듭 부름, `opacity`가 있어도 | 6초 | 500 MB |

   6초와 11초는 그리는 한도(5초와 싼 그림 5초)에 나머지를 더한 것이다.
5. **385쪽.** 1.1절의 수를 다시 센다. 그 페이지들은 `http:` 주소를 적고 있으므로 **HTTP가 있는 빌드로는 네트워크를 끊지 않고 그려서는 안 된다.** 지금의 `main`이 그런 빌드다. 검증하는 사람은 우리 엔진과 Chrome 모두를 이렇게만 부른다:

   ```sh
   cap.sh 3G timeout 1500 bash alone.sh python3 pages.py ours links PROGRAM NAME
   # alone.sh: exec unshare --user --map-current-user --keep-caps --net -- bash -c 'ip link set lo up && exec "$@"' alone "$@"
   ```

   루프백만 있는 새 네트워크 이름공간이라 무엇을 불러도 이 PC를 떠나지 못한다. 이 PC의 루프백 서버도 거기서는 보이지 않는다. 먼저 `ip link`로 `lo`밖에 없는지를 남기고, `strace -f -e trace=%network`로 `http:`를 적은 쪽 열 개의 `connect`를 본다. **0을 돌려준 것은 모두 루프백으로 간 것이어야 하고, 나머지는 모두 실패해야 한다**(주소는 `ENETUNREACH`, 루프백의 TCP는 `ECONNREFUSED`). 모두 실패하지는 않는다: UDP는 상대가 없어도 이어지므로 127.0.0.53:53의 이름 찾기는 0이고(측정), 이름공간의 루프백에 머문다. **유닉스 소켓은 이름공간을 넘는다.** 그래서 Chrome은 세션 버스와 함께 `DBUS_SYSTEM_BUS_ADDRESS=disabled:`로도 띄우고, 자기 것이 아닌 유닉스 소켓에는 하나도 이어지지 않아야 한다. 우리 엔진도 같다: `/etc/nsswitch.conf`의 `hosts`에 `resolve`가 있으면 이름이 systemd-resolved를 거쳐 밖으로 나간다. 지금은 `files mdns4_minimal dns`라 `.local`로 끝나는 이름만 avahi로 가고, 그런 주소를 적은 쪽은 0이다(측정). 돌리기 전에 그 줄을 다시 본다. 그리는 스크립트는 `~/.cache/rattle-review/m3-verify`에, 세는 것은 `m4-plan`에 있다(`prep.mjs`, `extract3.py`, `cover5.py`, `cover7.py` 순서). 보고에는 쪽수만 적는다.

   통과: 전보다 나빠진 쪽이 없고(있으면 원인을 밝힌다), "`<svg>` 혼자"가 M4의 끝에 **4쪽**이 된다. BOX 뒤에 센 것: 맞는 쪽이 385쪽 가운데 238(전에는 227), `<svg>` 혼자 틀리는 쪽이 15(전에는 44)다. 마크업으로 보아 그 15쪽 가운데 FILL이 2, STROKE가 4, USE가 5쪽을 갖추고, 4쪽은 M4의 어떤 것으로도 갖추지 못한다. 시트의 `data:`에 있는 SVG만으로 틀리는 쪽은 0이다. `causes.py`의 `svg`는 시트 안의 글도 지우므로, 요소만 지우는 것으로 고쳐 센다.
6. **속도.** 385쪽의 시간과 메모리의 합이 5 % 넘게 늘지 않는다.

## 6. 소유자가 정할 것

1. **바깥 `<svg>`의 CSS `transform`** (기본: 넣는다, 약 40줄). 돌린 화살표 아이콘이고 갖춘 쪽이 34에서 38이 된다. 그림만 돌리므로 배경이 있는 아이콘은 틀린다. 아니오면 2D transform을 할 때 함께 한다.
2. **`<mask>`, `<image>`, 그라디언트, `<clipPath>`, `transform-origin`** (기본: 뺀다). 다 넣으면 38에서 46쪽이 되고 약 700줄이다(추정). 하나만 고르면 `<mask>`다: 인라인 2쪽에 `<img>`의 SVG 6쪽이 함께 걸려 있다.
3. **`<img>`의 SVG** (기본: 뺀다). 인라인이 끝난 뒤 약 200줄이지만(추정) `<mask>` 없이는 11쪽 가운데 3쪽만 맞는다. 서버에서 온 파일이면 시트와 `<use>`가 밖을 부르지 못하게 하는 규칙도 필요하다.
4. **가장자리의 허용** (기본: 5절 2번). Chrome의 곡선을 바이트로 맞추려면 Skia의 셈을 따라야 한다. 하지 않는다.
5. **한도의 값** (기본: 2.2절). 옵션은 만들지 않는다.

## 7. 그다음

### 7.1 웹 글꼴

**필요한 것(측정).** `@font-face`가 있는 쪽 59. 쓰이는 글꼴의 파일이 이 PC에 있는 쪽이 45이고(문서가 거의 전부) 25쪽은 `http:`나 `https:`의 것도 적는다. 45쪽 가운데:

| | 쪽 |
|---|---:|
| WOFF2밖에 없는 글꼴이 하나라도 있음 | 27 |
| WOFF나 TTF만 읽어도 모든 글꼴이 있음 | 18 |
| TTF만 읽어도 됨 | 4 |

`local()` 35쪽, `unicode-range` 9쪽, 굵기의 범위(가변 글꼴로 보인다) 13쪽, `data:` 1쪽. 한 쪽의 `@font-face`는 많아야 114개, 파일은 많아야 2.4 MB(TTF)다. 윤곽은 거의 TrueType이고 CFF는 WOFF2에만 24건 있다. 웹 글꼴 혼자 틀리는 쪽은 29다(PLAN-M3.md 8.6절).

**위험.** WOFF2에는 Brotli가 필요하고 그 사전이 122,784바이트다. `include_bytes!`는 방언에 없고, 원소 65,536개를 넘는 표는 재지 않았다(PLAN.md 2.3절). 둘째는 보안이다: 글꼴 바이트가 처음으로 페이지에서 온다. `ttf`, `otl`, `glyph`는 이 PC의 글꼴만 읽어 왔고, 압축이 풀리면 커지는 것에도 한도가 필요하다. 셋째, `FontDb`는 정해진 다섯 면만 안다. 글꼴을 이름으로 고르는 일은 배치의 모든 측정을 지난다.

**크기(추정).** 고르기와 `@font-face` 600줄, WOFF 150줄(`inflate`가 있다), Brotli 700줄과 사전, WOFF2의 `glyf` 되돌리기 300줄. 합계 약 1,800줄.

**먼저 정할 것.** (1) WOFF2를 넣는가. 넣지 않으면 45쪽 가운데 18쪽이다. (2) 사전을 어디서 가져오고 어떻게 담는가: RFC 7932의 부록 또는 google/brotli(MIT). 12만 바이트 상수가 두 컴파일러에서 되는지를 계획 전에 잰다. (3) 가변 글꼴은 기본 모양만 쓰는가. (4) CFF를 빼는가. (5) 글꼴 파일의 한도와, 다른 서버의 글꼴을 읽는 규칙.

### 7.2 grid

**필요한 것(측정).** `display: grid`가 시트나 `style=`에 있는 쪽 51(문서 31, 작업 17, 기사 3). 그 가운데:

| | 쪽 | | 쪽 |
|---|---:|---|---:|
| `grid-template-columns` | 47 | `grid-template-areas` | 8(`grid-template`의 것 1) |
| `min-content`, `max-content` | 29 | 이름으로 놓기 | 12 |
| `fr` | 27 | `span` / 음수 줄 | 5 / 3 |
| `minmax()` | 21 | `grid-auto-rows` | 7 |
| `grid-template-rows` | 12 | 이름 있는 줄 | 4 |
| `repeat(수)` / `auto-fill`, `auto-fit` | 6 / 3 | `grid-auto-flow: column` | 1 |
| `fit-content()` | 5 | `subgrid`, `dense`, masonry | 0 |

선언이 있는 쪽을 센 것이고 실제로 걸리는지는 보지 않았다. 혼자 틀리는 쪽은 20이다.

**위험.** 트랙의 크기를 정하는 셈이 아이템의 최소 폭과 최대 폭을 거듭 묻는다. 겹친 grid와 flex에서 시간이 겹마다 곱해지는 일은 표에서 이미 겪었다(PLAN-M3.md 8.7절). `Memo`를 처음부터 쓴다. `auto`와 `fr`이 섞인 때의 반올림(1/64px)은 레퍼런스가 Chrome과 다를 수 있어 표로 재야 한다.

**크기(추정).** 레퍼런스가 약 1,700줄이다(PLAN-M2B.md 2.2절). 우리는 약 1,500~2,000줄, 패키지 둘(트랙과 놓기, 이름과 정렬).

**먼저 정할 것.** (1) `subgrid`, `dense`, masonry를 뺀다(0쪽). (2) 트랙의 한도: `repeat(1000000, 1px)`와 `grid-row: 1000000`. Chrome의 한도를 재서 정한다. (3) grid 안의 표와 `absolute`를 어디까지 하는가. (4) 웹 글꼴보다 싸다: WOFF2를 넣지 않기로 하면 순서를 바꾸는 것도 답이다.

## 8. 위험

- **얻는 쪽이 M3의 표가 말한 것보다 적을 수 있다.** 102쪽이 아니라 49쪽이 분모이고, 44쪽 안에 시트의 `data:` SVG가 원인인 쪽이 있으면 이 계획으로는 맞지 않는다. BOX의 PR에서 다시 잰다.
- 선을 만드는 코드는 옮길 것이 없어 새로 쓴다. 가장 틀리기 쉬운 곳은 짧은 곡선의 안쪽 이음과 방향이다. STROKE의 시험이 직선, 원, 되돌아오는 선을 참 넓이와 비교한다.
- `Accumulator::line`을 글리프와 함께 쓴다. 고치면 모든 글자가 바뀌므로 **그 함수는 고치지 않는다**. 필요한 것은 `cover`에서 한다.
- 2.2절의 시간과 메모리는 코드가 없어 재지 못했다. 5절 4번이 처음 재는 것이다.

## 9. 결과

### 9.1 BOX

1.5절의 표와 목록, 그리고 그보다 많은 경우를 Chrome 159에서 재어 `layout/tests/embedded.rs`에 표로 두었다(348줄). `svgbox`는 다른 픽셀 0이다.

**계획과 다르게 한 것.**

- **음수인 `width`는 "없는 것"이 아니다.** 스타일에는 없는 것과 같지만 원래 크기로는 0이다. `<svg width=-5>`는 0×150, `width=-5 height=-5 V`는 0×0이다. 1.5절의 예에서 20×20인 것은 `height`와 비율 때문이다. 음수인 `%`는 정말로 없는 것과 같다.
- **"폭을 채운다"의 폭은 자리마다 다르다.** 블록과 줄 안에서는 블록의 폭, float 옆의 블록에서는 남은 폭, `position:absolute`에서는 `left`와 `right`를 뺀 폭이다(`left:50px`이면 350×175). 높이의 한도도 비율을 거쳐 폭에 걸린다. 그래서 `Natural::fills`만으로는 모자라고, `Natural::filled`가 그 폭을 넣고 `fill_limits`가 한도를 준다. 크기는 여전히 `replaced_size`만 정한다.
- **내용의 폭을 잴 때** 채우는 것은 0이지만, 폭에 `%`가 있으면 300이다. 높이는 비율을 따른다(`width=100%`에 `0 0 10 30`이면 300×900).
- **비율이 없는 것으로 보는 수**: 두 변이 모두 1e-6보다 작거나, 비율이 `f32`의 정상 범위 밖인 것(`0 0 1e-38 1e38`). 변이 1e-9보다 작거나 1e9보다 크면 비율만 남기고 줄여, 길이를 곱해도 유한하다.
- `viewBox`의 수는 SVG의 것이다. `0-5 40 20`과 `-1.5.5 40 20`은 맞고 `40.`과 끝의 쉼표는 틀렸다.
- `calc(10 + 5)`는 15px이다. `!important`가 붙은 값은 못 읽는 값이다.
- 1,024바이트보다 긴 `width`와 `height`는 못 읽는 값으로 본다. 8 MB의 `(`에 4.6초와 1 GB가 들었다.
- **음수인 `calc()`는 단위와 상관없이 음수일 때만 없는 것과 같다.** `calc(5px - 10px)`은 그렇고, `calc(1em - 20px)`이나 `min(1em, -5px)`은 음수가 되어도 폭을 0으로 정한다.
- flex 아이템의 `overflow:hidden`인 대체 요소는 컨테이너의 폭을 잴 때도 최소 폭이 없다. `<img>`, `<video>`, `<canvas>`에도 걸린다. `<iframe>`, `<object>`, `<embed>`는 Chrome처럼 최소 폭이 남고, 아이템 자신도 이제 그렇다(main에서는 줄어들었다). 둘 다 `cuts_picture`가 정한다.
- `<svg hidden>`은 Chrome처럼 자리를 차지한다. UA 시트의 `[hidden]`에서 뺐다.
- 0으로 줄어든 flex 아이템의 크기는 `-0.0`이 아니라 `0.0`이다. 비율로 얻은 다른 변의 부호가 rustc와 Rattle에서 달랐고, main의 비율 있는 `<img>`도 그랬다.
- 회색 틀은 지금도 `<img>`에만 그리므로 `paint`의 코드는 바꾸지 않았다.

**남긴 차이.** 모두 측정한 것이다.

- 속성의 `var()`와 `env()`: Chrome은 읽고, 우리에게는 `100%`다.
- 폭을 꽉 채운 float 옆에서 채우는 블록 `<svg>`: Chrome은 그 옆에 0×0으로 두고, 우리는 아래에 둔다.
- `calc(10px + 5%)`인 속성에 CSS `width:auto`: Chrome은 10.5px, 우리는 비율대로다.
- 크기의 상한이 Chrome은 2^25px이고 우리에게는 없다. `0 0 1 1e9`에서만 보인다.
- 비율로 얻은 변이 1/64px이나 2/64px 작을 수 있다(`width=33.4`에 3:7, CSS `auto`).
- `1e20:1e-20` 같은 비율과 두 변의 비율이 1e9를 넘는 것은 Chrome과 다를 수 있다.
- `display` 속성은 FILL의 것이라 아직 읽지 않는다. `<svg display=none>`이 자리를 차지한다.
- `<math hidden>`: Chrome은 보이고, 우리는 숨긴다.
- `flex-basis`가 있는 `<audio controls>`는 `overflow:visible`이어도 Chrome에서 최소 폭이 없다. 우리에게는 300px이고, main도 같다.

**적대적인 입력**(너비 800, `cap.sh 1G`, rustc / Rattle):

| 입력 | rustc | Rattle |
|---|---:|---:|
| 5.4절의 수와 `viewBox`를 섞은 `<svg>` 1,295개를 여섯 자리(블록, flex, 셀, float…)에. 가장 큰 것 | 0.7초, 321 MB | 0.7초, 325 MB |
| `<svg></svg>` 10만 개 | 0.9초, 337 MB | 0.9초, 384 MB |
| `<svg viewBox>` 10만 개 | 1.3초, 352 MB | 1.0초, 395 MB |
| `width`, `height`, `viewBox`가 있고 배경이 있는 것 10만 개 | 1.1초, 363 MB | 1.2초, 377 MB |
| 폭이 모두 다른 것 10만 개가 flex 한 줄에 | 1.2초, 155 MB | 0.6초, 170 MB |
| 셀마다 하나씩 10만 개(`main`은 3.7초, 408 MB) | **2.4초, 423 MB** | 2.0초, **414 MB** |
| 8 MB의 숫자, 0, 공백, `(`, `calc(`인 속성(flex 500겹 안에서도) | 0.2초, 30 MB | 0.2초, 35 MB |
| `<svg>` 안의 `<rect/>` 8 MB(`main`은 3.1초, 665 MB) | 0.9초, 179 MB | 0.7초, 177 MB |

5.4절의 BOX 줄은 모두 한도(2초, 400 MB) 안이다. 셀 10만 개는 그 줄에 없고 `main`에서도 넘는다. 두 빌드의 그림은 모두 같다. 첫 줄의 메모리는 거의 다 20,000px까지 긴 그림이다.

**385쪽**은 합친 뒤에 다시 세었다. 수는 5절의 5번에 있다.

### 9.2 FILL

`<path>`, `<rect>`, `<circle>`, `<ellipse>`, `<polyline>`, `<polygon>`의 채움을 `<g>`와 `<a>` 안에서도 그린다. 경우마다 Chrome 159의 색을 재어 시험과 `svgfill`로 두었다. `svgfill`은 다른 픽셀 0이고, `svgpath`와 `svgedge`는 5.2절의 허용 안이다.

**계획과 다르게 한 것.**

- **곡선은 0.1px이 아니라 0.025px 안으로 나눈다.** 0.1px이면 가장자리가 참 넓이와 41(255 가운데)까지 달랐고, 지금은 그 자리가 8이다. 한 곡선은 여전히 64개까지라 반지름 330px인 사분원까지 그렇고, 1,300px이면 0.1px이다.
- **골든이 하나 더 있다.** 직선만 있는 도형은 `--far 32`로 따로 보라고 했고(5.2절) 기준은 쪽마다 하나라서 `svgedge`로 나누었다.
- **`cover`는 `Accumulator::line`을 쓰지 않는다**(3.2절, 8절과 다르다). 그 함수는 `f32`로 셈해 두 가지가 틀린다. 걸음을 더해 가므로 1,000칸 뒤에는 0.01px쯤 어긋난다. 그리고 거의 곧추선 변에서 한 줄의 가운데가 다음 픽셀로 반올림되면 그 줄이 한 픽셀 옆으로 간다. `m3 2.87h5.73v9.5h-5.73z`는 왼쪽 변이 2.9999998로 돌아와 도형 밖의 픽셀이 검정이 되었다. 1/512px보다 적게 기운 변을 곧추세우는 것으로는 모자란다: x가 1,000이면 131줄에 1/300px 기운 변에서도 255 틀렸다. 그래서 `f64`로 줄마다 셈하는 `add_line`을 따로 두었다. 글자의 함수는 그대로다.
- **그림의 자리.** 테두리 상자의 왼쪽 위를 온 픽셀로 옮기고 그림도 함께 옮긴다. 크기의 소수는 버리지 않고, 안쪽 여백의 소수도 그대로 더한다. 자르는 것은 옮기지 않은 내용 상자를 반올림한 것이다.
- **`rx`와 `ry`**: 음수는 없는 것과 같아 다른 쪽을 따르지만, 못 읽는 값은 0이라 모서리가 각지고 `<ellipse>`는 없어진다.
- **`fill`의 `url(#x) 색`**은 색을 쓰고 색이 없으면 `none`이다. `context-fill`도 `none`이다.
- 속성의 값은 시트와 같은 말로 읽으므로 `var()`도 된다. `red;`와 `red !important`는 못 읽는 값이다. 기하 속성은 `calc()`까지 읽는다.
- `inherit`는 `None`이지만 `initial`은 값을 적어야 한다. 적지 않은 것이 물려받은 것이기 때문이다. `transform`만 물려주지 않으므로 `inherit`를 스타일에서 푼다.
- `transform` 속성은 CSS와 문법이 다르다(단위 없음, 쉼표를 빼도 됨, 대소문자를 가림). 따로 읽어 `matrix()`로 캐스케이드에 넣는다.
- 안의 요소의 `hidden`은 Chrome에서 듣지 않고, `<svg>` 안의 링크는 파랗지 않다. UA 시트에 한 줄씩 더했다.
- `viewBox`의 수를 읽는 함수는 `style::svg_number`가 되었다(`layout/src/replaced.rs`는 이 패키지의 파일이 아니다). `ua.rs`도 그렇다.
- `ComputedStyle`은 8바이트 커져 520바이트다. SVG의 값은 적은 요소에만 따로 있다.
- 시간의 한도: `FillPath`는 픽셀 하나에 7ns, 선분이 지나는 칸 하나에 12ns로 센다. Rattle이 rustc의 약 두 배 걸려 그쪽에 맞추었다.

**가장자리.** Chrome은 곡선을 참 넓이에서 77까지 벗어나 그린다. 같은 곡선을 짧은 선으로 적어 주면 대개 25 안이다(가장 큰 것 31). 우리는 잰 모양 43개 가운데 40개에서 6 안이고, 뾰족한 끝에서 30까지다. 그래서 남은 차이는 Chrome이 곡선을 나누는 방법의 것이다. `--ink-tolerance`는 넓이가 아니라 **색이 조금이라도 있는 픽셀의 수**를 세는데, Chrome은 아주 옅은 픽셀을 빼먹는다. 16px인 달(93과 89)과 24px인 하트(308과 292)는 3%를 넘어 `svgpath`에서 뺐다. 두 도형 모두 우리 넓이는 참 넓이와 0.3% 안이고, 다른 크기로는 들어 있다. 자기를 가로지르는 S 모양 하나도 뺐다. 두 부분이 한 픽셀을 나누어 가져 우리가 참 넓이와 97까지 달랐다. 이런 도형은 9.5절에서 넣었다. 재는 스크립트는 저장소에 없다.

**남긴 차이.** 모두 측정한 것이다.

- `border-radius`가 있는 `<svg>`: Chrome은 둥글게 자르고, 우리는 네모로 자른다.
- CSS의 `skewX()`, `scaleX()`, `translate(50%)`, `rotate(calc(..))`와 속성 `translate`, 그리고 `skewX`가 있는 `transform` 속성: Chrome은 듣고, 우리는 전체를 버린다.
- 함수가 16개를 넘거나 1,024바이트를 넘는 CSS `transform`: 우리는 전체를 버린다.
- 기하 속성의 `var()`, 그리고 `all`이 기하 속성까지 되돌리는 것(`<rect style="all:initial">`은 Chrome에서 사라진다). 기하 속성의 `vw`와 `vh`는 0이다.
- `fill: revert`는 못 읽는 값이다. 다른 속성도 그렇다.
- `<a fill>`은 듣지 않는다(1.4절). `<switch>`는 모르는 요소다. `overflow` 속성은 읽지 않는다.
- `<svg>` 밖의 `<g color=red>`나 `<g display=none>`: Chrome은 무시하고, 우리는 듣는다.
- `h1e38 -1e38`처럼 `f32`의 끝에 가까운 경로: Chrome은 그리지 않고, 우리는 그린다.
- `<g opacity>`인 레이어의 색은 2까지 다르다. HTML의 `opacity`도 1 다르다.
- `<a>` 안의 `<a>`: Chrome은 안쪽 것을 그리지 않고, 우리는 그린다.

**적대적인 입력**(너비 800, `cap.sh 1G`, rustc / Rattle). 5.4절의 줄마다 가장 나쁜 것이다. 모두 53가지를 쟀고 전부 한도 안이며, 두 빌드의 그림은 모두 같다.

| 입력 | rustc | Rattle |
|---|---:|---:|
| 8 MB인 `d`. `L`, `A`, `T`, `C`, `M`, 수만 있는 것 가운데 가장 느린 것 | 0.18초, 61 MB | 0.17초, 70 MB |
| 8 MB인 `d`가 `Z`뿐(가장 큰 메모리) | 0.27초, 133 MB | 0.16초, 118 MB |
| 8 MB인 `d`가 수가 아닌 글 | 0.09초, 29 MB | 0.10초, 38 MB |
| 8 MB인 `points` | 0.17초, 72 MB | 0.18초, 78 MB |
| 선 100만 개가 높이 20,000px을 오감 | 0.72초, 326 MB | 0.72초, 380 MB |
| 선 1만 개인 경로 100개가 높이 20,000px을 오감 | 3.52초, 330 MB | 2.63초, 365 MB |
| 같은 것, 거의 곧추선 선 | 6.13초, 330 MB | 4.97초, 336 MB |
| 짧은 선 100만 개가 5,240번째 줄에(Rattle의 `skip`은 5.69초) | 0.72초, 321 MB | 0.74초, 371 MB |
| 같은 것이 19,990번째 줄에, 너비 1(`skip`은 18.94초) | 0.17초, 69 MB | 0.19초, 67 MB |
| 화면을 꽉 채우는 `<rect>` 10만 개 | 3.40초, 78 MB | 5.67초, 75 MB |
| 높이 20,000인 `<svg>`에 같은 것 | 5.13초, 381 MB | 7.04초, 369 MB |
| 같은 곳에 큰 원 10만 개 | 4.31초, 360 MB | 6.70초, 377 MB |
| 좌표가 ±3e38인 도형 10만 개 | 3.36초, 74 MB | 5.79초, 74 MB |
| `matrix(1e38 …)` 500겹 | 0.20초, 59 MB | 0.15초, 66 MB |
| `<g>` 100만 겹 | 2.54초, 145 MB | 3.53초, 142 MB |
| `<g opacity=.5>` 500겹이 화면을 채움 | 1.87초, 270 MB | 2.85초, 274 MB |
| 같은 것, 높이 20,000 | 4.42초, 336 MB | 6.75초, 349 MB |
| 화면을 채우는 `<g opacity=.5>` 10만 개 | 4.94초, 194 MB | 6.74초, 188 MB |
| 1 kB인 CSS `transform`이 `<g>` 20만 개에(가장 큰 메모리) | 3.45초, 435 MB | 4.87초, 448 MB |
| HTML 400겹 안의 `<svg>` 4만 개 | 1.13초, 347 MB | 0.95초, 357 MB |
| HTML 400겹 안의 빈 `<svg>` 4 MB(`main`도 3.0초) | 3.05초, 340 MB | 2.76초, 427 MB |

처음에는 꽉 채우는 도형 10만 개가 rustc 12.9초, Rattle 26.4초까지 걸렸다. 픽셀의 값을 4에서 7로 올리고 덮개의 반복을 고쳐 지금이 되었다. CSS `transform`은 요소마다 다시 읽으므로 함수 16개와 1,024바이트까지다. 1 kB인 것이 `<g>` 20만 개에 걸리면 16초였다. `<svg>`마다 조상을 거슬러 오르는 걸음도 하나에 1바이트로 센다. 세지 않으면 400겹 안의 빈 `<svg>` 4 MB가 6초를 넘었다.

**속도.** `<svg>`가 없는 큰 쪽 셋(문단 4만 개, 링크 15만 개, 표 3만 줄)의 시간은 `main`과 4% 안이고 메모리는 같다.

**재지 않은 것.** 385쪽은 그리지 않았다. 갖춘 쪽이 19라는 1.1절의 추정은 확인하지 않았다.

### 9.3 STROKE

채운 도형 여섯에 `<line>`을 더한 일곱의 선을 그린다. `stroke`, `stroke-opacity`, `stroke-width`, `stroke-linecap`, `stroke-linejoin`, `stroke-miterlimit`를 속성과 CSS로 읽는다. 규칙은 Chrome 159의 색을 105가지로 재어 시험으로 두었다. 골든은 `svgstroke`(`--far 80`)와, 직선만 있는 도형을 따로 보는 `svgline`(`--far 32`)이다.

**계획과 다르게 한 것.**

- **`outline`은 펴진 선분이 아니라 경로를 받는다.** `outline(path: &[Seg], stroke: &Stroke, scale: f64, left: &mut Budget) -> Vec<[f64; 4]>`. 이음과 끝은 첫 조각이 아니라 곡선의 접선을 따라야 한다. 폭 30인 선에서 펴진 조각의 방향을 쓰면 끝이 눈에 띄게 기운다. 곡선 안의 이음은 `stroke-linejoin`과 상관없이 둥글다.
- **조각은 네모와 쐐기가 아니다**(3.2절). 경로의 두 옆을 따라 걸으면서, 모퉁이의 바깥쪽에는 이음을 더하고 안쪽에서는 모퉁이의 점 자체를 지난다. 모든 조각이 한 방향으로 돈다.
- **곡선은 선의 폭만 한 자가 곡선에 곧게 서서 지나가며 쓰는 자리를 덮는다.** 조각은 곡선의 한 점에서 다음 점까지이고, 두 점에 선 자 사이를 채운다. 곡선이 폭의 반보다 둥글면 자의 안쪽 끝은 뒤로 가고 두 자가 엇갈린다. 엇갈린 뒤의 세모는 거꾸로 돌므로 바로 도는 것을 더한다. 처음에는 조각마다 네모를 놓아, 폭 60에 반지름 5인 호의 안쪽이 가는 살 여럿이 되었다(잉크 1,450 가운데 1,142). 한 점에서 많이 꺾이면(뾰족한 끝) 안쪽에도 부채꼴을 놓는다. 이런 곡선은 옆이 더 길므로 더 잘게 나눈다. 끝은 마지막 조각이 아니라 곡선에 곧다: 반지름 40, 폭 20인 호의 끝이 Chrome과 82에서 52로, 반지름 20, 폭 40인 것이 235에서 51로 줄었고, 128을 넘는 픽셀은 없다.
- **조각을 그대로 `cover`에 주지 않는다.** 같은 방향으로 돌아도, 겹친 두 조각의 가장자리가 한 픽셀에 있으면 넓이가 두 번 세어져 진하다(1.4절의 둘째 것). 선에서는 이음마다 그렇다. 새 함수 `merged`가 위에서 아래로 훑어 모두가 함께 덮는 것의 둘레만 남긴다. 그러면 `cover`의 합이 참 넓이다. 스스로를 가로지르는 선도 맞다.
- **한도가 하나 더 있다**: `merged`의 걸음은 한 쪽에 20,000,000이다. 다 쓰면 그 뒤의 선은 조각 그대로 그린다. 모양은 같고, 겹친 가장자리가 진할 수 있다. 정렬과 교점까지 센다. 세지 않았을 때 5.4절의 거의 접힌 선 10만 개가 17초였다.
- 시작점으로 돌아오는 호(`A5 5 0 0 1 0 0`에서 0,0으로)는 길이가 0인 선이다. Chrome에서 끝 모양이 보인다.
- `stroke-miterlimit`는 1보다 작아도, 0이어도 된다(Chrome). 음수, `4px`, `400%`는 못 읽는 값이다. `miter-clip`과 `arcs`도 그렇다.
- `points`가 점 하나인 `<polygon>`은 길이가 0인 선이고 끝 모양이 있다. `<polyline>`은 없다.

**가장자리.** `exact.py`가 169개 그림을 참 넓이와 비교했다. 우리는 가장 많이 13(255 가운데) 다르고, 거의 모두 7 안이다. 돋보기 아이콘에서 나오는 40은 재는 방법의 것이다: 따로 그려져 섞이는 두 요소를 스크립트가 한 도형으로 센다. Chrome은 135까지 다르고, 한 그림에서는 255다. 폭이 넓거나 급히 꺾이는 곡선 46개를 따로 견주니(`tight.py`) 우리는 많아야 17 다르다.

**골든에서 뺀 것: 169개 가운데 78개.** 한도는 올리지 않았다. 78개 모두에서 우리가 Chrome보다 참 넓이에 가깝다.

| 쪽 | 만든 것 | 뺀 것 | 색의 차이로 | `--ink-tolerance`만으로 |
|---|---:|---:|---:|---:|
| `svgstroke` | 138 | 71 | 17 | 54 |
| `svgline` | 31 | 7 | 4 | 3 |

54개가 걸린 `--ink-tolerance`는 색이 조금이라도 있는 픽셀을 센다(9.2절). 선은 채운 도형보다 가장자리가 많고, Chrome은 아주 옅은 픽셀을 빼먹는다. 남은 것과 뺀 것은 이렇다(아이콘은 열둘):

| 크기, 폭 | 뺀 아이콘 |
|---|---|
| 16px, 2 | 가위표(134 다름), 돋보기, 하트, 집, 눈 |
| 16px, 1.5 | 메뉴(가로줄 셋) 말고 모두. 아래의 1px |
| 20px, 2 | 가위표, 돋보기, 종, 사람 |
| 20px, 1.5와 24px, 1.5 | 화살표, 체크, 가위표, 메뉴 말고 모두 |
| 24px, 2 | 화살표, 가위표, 돋보기, 하트, 집, 시계, 정보 |
| 48px, 2 | 하트 |
| 48px, 1.5 | 화살표, 체크, 가위표, 돋보기, 종, 사람 |
| 24px, 2, 픽셀 사이 | 체크, 메뉴, 종, 집 말고 모두 |
| 19px, 1.75 | 돋보기, 하트, 종, 집, 사람 |

열두 아이콘이 모두 어느 크기로든 남아 있고, 네 크기에 두 폭이 모두 있다. 돋보기는 48px 하나뿐이다. 그 밖에 폭이 1.2 이하인 곡선과 원, 0.5·1·1.3px인 기운 선, 픽셀 사이에 놓인 네모 둘, 별, 넓은 곡선 하나, 늘린 원, 그리고 아래의 구멍이 있는 원을 뺐다.

**남긴 차이.** 모두 측정한 것이다.

- **1px 이하인 선**: Chrome은 다른 방법으로 그려 옅다. 폭이 딱 1px인 16px 아이콘은 색의 합이 28%까지 적고, 폭 1px인 원은 106까지 다르다. 우리는 참 넓이다.
- **폭의 반보다 둥근 곡선이 반 바퀴를 넘게 돌거나 갑자기 꺾일 때**: Chrome은 가운데에 구멍을 남기고(255 다르다) 우리는 참 넓이대로 채운다. `<circle r=3.2 stroke-width=9>`, 반지름 5에 폭 60인 3/4 바퀴(984픽셀), 끝에서 급히 꺾이는 곡선이 그렇다. 반 바퀴까지는 128을 넘는 픽셀이 없다.
- 폭보다 둥근 작은 곡선이 아주 많은 경로는 더 잘게 나누는 만큼 선분의 한도에 먼저 닿는다. 반지름 1인 사분원이 폭 2이면 4만 개, 폭 60이면 7,000개, 폭 900이면 2,200개까지 그려진다.
- `revert`: 시트의 `stroke: revert`나 `fill: revert`가 Chrome에서는 속성의 값까지 버리지만, 우리에게는 못 읽는 값이라 속성의 값이 남는다. 선의 다른 속성도 그렇다(검토에서 잰 것).
- `stroke-width`의 `%`: Chrome은 `viewBox`로 셈하고, 우리는 못 읽는 값으로 본다.
- `stroke-dasharray`가 있는 선은 끊기지 않고 그려진다. 넣지 않기로 한 것이다(2.2절).
- 정확히 되돌아가는 선과 `stroke-miterlimit` 1e38: Chrome은 선 전체를 그리지 않고, 우리는 뾰족한 끝 없이 그린다.
- 1/4,096px보다 짧은 기운 선: Chrome의 끝 모양은 그 방향을 따르고, 우리 것은 가로다.
- `<path style="all:initial">`: Chrome에서는 `d`까지 없어진다(9.2절).
- 채움과 선과 `opacity`가 함께 있는 도형의 색은 2까지 다르다(9.2절의 레이어).
- 채움은 이때 `merged`를 거치지 않았다. 지금은 거친다(9.5절).

**적대적인 입력**(너비 800, `cap.sh 1G`, rustc / Rattle). 34가지를 쟀고 두 빌드의 그림은 모두 같다. 부하(load average)가 4~8일 때 모두 한도 안이었지만, **높이 20,000에 `opacity`가 있는 줄은 PC가 바쁘면 Rattle에서 11초를 넘는다**(아래).

| 입력 | rustc | Rattle |
|---|---:|---:|
| 거의 접힌 선 10만 개, `stroke-width`와 `stroke-miterlimit` 1e38 | 1.71초, 58 MB | 1.61초, 84 MB |
| 같은 것, 폭 5 | 0.30초, 52 MB | 0.26초, 71 MB |
| 같은 것, 폭 1e-45 | 0.11초, 52 MB | 0.10초, 60 MB |
| 점 100만 개, 둥근 이음(선분의 한도를 넘어 그리지 않는다) | 0.15초, 66 MB | 0.13초, 61 MB |
| 점 18만 개, 둥근 이음 | 0.07초, 37 MB | 0.07초, 44 MB |
| 아무 데나 있는 점 15,000개, 폭 900, 둥근 이음 | 0.53초, 63 MB | 0.47초, 84 MB |
| 아무 데나 있는 점 18만 개, 높이 20,000 | 0.98초, 347 MB | 0.89초, 411 MB |
| 높이 20,000을 오가는 선 18만 개 | 0.80초, 338 MB | 0.74초, 393 MB |
| 5,000번 오가는 경로 100개 | 0.29초, 38 MB | 0.28초, 56 MB |
| 폭 600인 점 3만 개 | 3.24초, 49 MB | 5.33초, 54 MB |
| `<line>` 10만 개, 높이 20,000 | 3.15초, 384 MB | 5.39초, 368 MB |
| 채움과 선과 `opacity`가 있는 도형 10만 개가 화면을 채움 | 4.29초, 98 MB | 6.54초, 88 MB |
| 같은 것, 높이 20,000 | 5.60초, 398 MB | 7.62초, 387 MB |
| 8 MB인 `d`가 `h0`, `Z`, `h1e-9`, `C`뿐 | 0.21초, 93 MB | 0.19초, 85 MB |
| 폭 900인 곡선 16,000개 | 0.80초, 90 MB | 0.76초, 101 MB |
| 폭 60에 반지름 5인 호, 경로 2만 개 | 0.60초, 39 MB | 0.55초, 45 MB |

그 줄의 시간은 레이어의 것이고 `main`보다 느리지 않다. 검토에서 `main`의 레이어와 나란히 재니 둘이 같았다: 부하 7~9에서 7.5~8.2초, 11~20에서 12~13초이고, 이 가지는 부하 26에서 16.3초였다.

`merged`는 새 선분을 늘 끝에 붙이고 순서는 정렬에 맡긴다. 제자리에 넣는 것과 견주면 열네 입력에서 그림이 같고 시간도 비슷했다.

**속도.** `<svg>`가 없는 쪽 넷(9.2절의 셋과 `article`)의 시간은 두 빌드 모두 `main`보다 많아야 4% 길고 메모리는 같다.

**재지 않은 것.** 385쪽은 그리지 않았다.

### 9.4 USE

`<use>`, `<symbol>`, 안의 `<svg>`와 바깥 `<svg>`의 `transform`을 그린다. 규칙은 Chrome 159의 색을 여섯 묶음으로 재어 시험으로 두었다. 골든은 `svguse`이고 다른 픽셀은 0이다.

**계획과 다르게 한 것.**

- **`color`와 `visibility`가 스스로 적은 것인지를 안다.** 계획은 부모와 다른지로 알려 했다(1.4절). `ComputedStyle`에 `own_color`와 `own_visible`을 더해, 부모와 같은 색을 적은 요소도 Chrome처럼 제 색을 지킨다. `inherit`, `unset`, `currentColor`, 못 푼 `var()`는 부른 자리의 것이고, `initial`과 `all: initial`은 제 것이다. `visibility`는 계획에 없었지만 Chrome에서 복사본이 부른 자리에서 물려받는다.
- **돌린 창도 자른다.** 계획은 자르지 않는다고 했다. 창의 네 모퉁이를 옮긴 것을 둘러싼 네모에서, 픽셀에 맞추어 자른다. 90도씩 돌리거나 뒤집은 것은 이것으로 맞다. 바깥 `<svg>`를 돌린 것도 그렇다.
- **자기를 품은 `<use>`와 깊이를 한 목록으로 본다.** 열려 있는 `<svg>`, `<g>`, `<a>`, `<symbol>`, `<use>`의 목록(`Budget.open`)에 대상이 있으면 그리지 않고, 목록이 512이면 더 들어가지 않는다. 잰 고리는 모두 Chrome과 같은 것이 보인다.
- **보이지 않는 것도 센다.** 요소가 아닌 마디까지 하나에 1바이트, 요소는 64바이트와 속성의 수 가운데 큰 것을 16 MB에서 뺀다. 세지 않으면 글 마디 100만 개를 품은 `<g>`나 속성이 60만 개인 요소를 거듭 부르는 값에 끝이 없다.
- `width`와 `height`를 CSS로 적은 것은 안의 `<svg>`, `<symbol>`, `<use>`에 듣지 않는다. Chrome도 속성만 듣는다(측정).
- `<use>`의 `width`가 못 읽는 값이거나 `auto`이거나 비어 있으면 0이라 아무것도 없다. `<symbol>`과 안의 `<svg>`의 것이 그러면 100%다.
- `href`가 비었거나 틀려도 `xlink:href`를 이긴다. id는 `<template>` 밖의 첫째이고, 그것이 `<div>`여도 그렇다.
- `<symbol>`의 `transform`, `x`, `y`도 듣는다. `overflow` 속성은 `<symbol>`에서 읽는다.

**남긴 차이.** 모두 측정한 것이다. 셀렉터의 것은 1.4절에 있다.

- 복사본 안의 `var()`와 `em`은 **원래 자리**의 것으로 푼다. Chrome은 부른 자리의 것이다.
- 창의 가장자리가 픽셀 사이에 있으면 픽셀에 맞춘다. Chrome은 섞는다(127까지 다르다).
- 90도씩이 아니게 돌린 창은 둘러싼 네모에서 자르므로 더 보인다. Chrome은 창의 변에서 자른다. 바깥 `<svg>`를 45도 돌린 것도 그렇다.
- 가로세로가 홀짝이 다른 바깥 `<svg>`를 90도 돌리면 가운데가 반 픽셀에 있어 가장자리가 64까지 다르다.
- `<use>`가 `transform`이 있는 `<svg>`를 바로 부르면 Chrome은 부른 자리의 창의 가운데를 돌고, 우리는 0,0을 돈다.
- `<use>`의 `x`와 `y`를 CSS로 적은 것은 읽지 않는다(1.4절). id의 `%20`과 `href` 안의 탭도 읽지 않는다.
- `overflow: auto`는 자른다. Chrome은 자르지 않는다. `<svg>`의 `overflow` 속성은 읽지 않는다.
- 바깥 `<svg>`의 `transform`이 그림을 페이지 아래로 옮겨도 페이지는 길어지지 않는다. 높이 40px인 `<svg>`에 `translate(0,30px)`이면 우리는 60px, Chrome은 70px이다(검토에서 측정).
- `<use>`, `<symbol>`, 안의 `<svg>`의 `display: contents`는 듣지 않는다. Chrome은 그런 `<use>`와 `<symbol>`을 그리지 않고, 안의 `<svg>`는 `x` 없이 그린다(검토에서 측정).
- 폭이 0이고 `viewBox`와 `overflow: visible`이 있는 `<symbol>`.
- 이름이 도형과 같은 HTML의 요소(`<div><rect id=r>`)도 `<use>`로 부르면 그린다. Chrome은 그리지 않는다.
- 레이어가 있으면 색이 2까지 다르다(9.2절).

**적대적인 입력**(너비 800, `cap.sh 1G`, rustc / Rattle, 부하 4~6). 29가지를 쟀고 두 빌드의 그림은 모두 같다. **굵은 줄은 이때 6초를 넘었고(지금은 아니다, 9.5절), 화면을 채우는 두 줄은 PC가 바쁘면 넘는다**(아래). 500 MB를 넘는 것은 없다.

| 입력 | rustc | Rattle |
|---|---:|---:|
| 자기, 부모, 서로를 부르는 것을 1만 번 | 0.40초, 109 MB | 0.31초, 108 MB |
| 한 단에 둘씩 40단 | 0.15초, 21 MB | 0.15초, 28 MB |
| 같은 것, 화면을 채움 | 3.30초, 22 MB | 5.57초, 27 MB |
| 같은 것, 높이 20,000(한도 11초) | 4.12초, 339 MB | 6.52초, 356 MB |
| 사슬 10만 개 | 0.35초, 61 MB | 0.25초, 64 MB |
| 1 MB 경로를 1만 번 | 0.38초, 37 MB | 0.37초, 52 MB |
| 겹친 `<svg>` 490개를 10만 번 | 0.23초, 58 MB | 0.16초, 61 MB |
| **같은 것, `<svg>`마다 `viewBox`와 `opacity`** | **7.13초**, 148 MB | **8.65초**, 160 MB |
| 화면을 채우는 `<symbol>`을 10만 번 | 3.64초, 67 MB | 5.57초, 68 MB |
| `<use>`가 있는 `<svg>` 10만 개 | 1.21초, 377 MB | 1.07초, 394 MB |
| `transform`이 있는 `<svg>` 7만 개 | 1.07초, 422 MB | 0.92초, 378 MB |
| 대상이 없는 `<use>` 100만 개 | 0.77초, 148 MB | 0.56초, 143 MB |
| 보이지 않는 마디 100만 개를 1만 번 | 0.61초, 129 MB | 0.65초, 142 MB |
| 속성이 60만 개인 `<rect>`를 10만 번 | 0.85초, 105 MB | 0.52초, 127 MB |

화면을 채우는 줄의 시간은 채우는 것이다. 다른 일이 도는 PC(부하 11~21)에서 다시 재니 `<symbol>`의 줄이 rustc 3.4~7.7초, Rattle 5.8~12.7초였다. 같은 네모 10만 개를 `<use>` 없이 적은 쪽을 그때 나란히 재니 `main`도 3.4~3.7초와 5.8~7.9초였다.

굵은 줄의 시간은 레이어의 것이다. `<use>` 없이 `opacity`가 있는 `<g>`를 490개씩 겹쳐 39만 개를 적은 쪽은 `main`에서도 8.2초와 9.9초이고, 이 가지도 같다. 다만 `<use>`로는 그런 쪽이 수십 KB와 부르는 줄만으로 된다. 레이어의 값을 바로잡아 풀었다(9.5절).

**스택.** 가장 깊은 걸음(512단)이 디버그 빌드에서 쓰는 스택 전체는 rustc 1,052 kB, Rattle 478 kB이다(`<use>`의 사슬, 단마다 레이어). 주 스레드는 8,192 kB이고, `cargo test`의 스레드 2,048 kB에서도 시험이 돈다.

**속도.** `<svg>`가 없는 쪽 넷의 시간은 두 빌드 모두 `main`과 2% 안으로 같고 메모리도 같다. 새 쪽 말고 모든 시험 쪽의 그림과 표시 목록은 `main`과 같다. 스타일의 덤프는 `svgfill`의 한 줄만 다르다: `<symbol>`이 `overflow: hidden`이다.

**재지 않은 것.** 385쪽은 그리지 않았다.

### 9.5 채움의 넓이와 레이어의 값

**채움도 `merged`를 거친다.** 규칙 둘을 한 함수가 본다. 1.4절에 적었던 도형(반대 방향으로 맞닿음, 한 변을 함께 가짐, 같은 방향인 가는 틀)은 참 넓이와 255까지 달랐고 지금은 1 안이다. 폭이 1인 `evenodd` 고리는 16px에서 55가 4로, 자기를 가로지르는 S는 76이 3으로, 별은 30이 1로 줄었다. 그 밖에 잰 채움의 숫자는 하나도 바뀌지 않았고 선의 그림도 같다.

- **아무 도형 3,000개**(정해진 몇 점 사이를 오가는 바늘. 선 9~120개)를 픽셀마다 1,024줄로 잰 참 넓이와 비교하니 두 규칙 모두 많아야 2.6 다르고, 도형 밖에는 색이 없다. 검토에서는 `evenodd`인 바늘이 16까지 다르고 밖에 옅은 색이 셋 있었다고 했다. 그 도형은 없어서 다시 만들지 못했다. 우리 도형은 32줄로 재면 10까지 다르고 밖에도 색이 있는 것으로 나온다. 그러니 재는 방법의 것으로 보인다(추정).
- `FillPath`의 `even_odd`는 남는다. 걸음을 다 쓰면 조각 그대로 그리므로 규칙이 필요하다.
- **걸음은 선과 함께 쓴다.** 20,000,000은 하트 16,875개, 점 200개를 아무 데나 이은 경로 304개, 또는 선 1만 개인 고리 96개다. 모두 써도 걸음의 시간은 0.4초를 넘지 않았으므로, 한도를 나누거나 빼는 도형을 두지 않았다.
- 창의 위아래에 있는 부분은 목록에 없다.
- **교점이 더하는 선분도 한 쪽의 1,048,576개에서 뺀다.** 그래서 큰 쪽의 도형이 `main`보다 일찍 빠진다. 별(점 다섯) 뒤의 네모는 `main`에서 약 17만 4천 개까지 보이고, 지금은 `nonzero`면 11만 6천 개, `evenodd`면 8만 개까지다. 더할 것이 남은 것보다 많으면 그 도형만 조각 그대로 그리고 나머지는 다음 도형에 남긴다.
- `svgpath`에 고리 둘과 S 둘, `svgedge`에 도형 다섯을 넣었다. `main`은 두 쪽 모두 통과하지 못한다. 20px과 33px인 고리와 기운 `evenodd` 틀은 `--ink-tolerance`에 걸려 뺐다. 셋 다 Chrome이 아주 옅은 픽셀을 다르게 세는 것이고, 우리는 참 넓이와 5 안이다. 9.2절의 달과 하트도 같은 이유라 빠진 채다.
- 좌표가 1e15부터인 기운 변은 `f64`로도 자리를 잃는다. 1e18인 세모는 창의 반이 아니라 80%를 채운다. `main`은 1e30에서 틀렸다. 1e12까지는 맞다.

**값**(너비 800, `cap.sh 1G`, 부하 2~3, 세 번 가운데 가장 짧은 것, `main` → 지금). 시간의 한도는 6초다.

| 입력 | rustc | Rattle |
|---|---:|---:|
| `L`만 8 MB, 아무 데나 있는 점 85만 개. 그리는 한도 5초에 가장 가까운 것 | 4.57 → 4.87초, 68 → 146 MB | 3.66 → 3.93초, 74 → 167 MB |
| 같은 것, `evenodd` | 4.57 → 4.89초 | 3.66 → 3.95초 |
| 화면을 오가는 선 100만 개 | 0.18 → 0.35초, 77 → 192 MB | 0.18 → 0.34초, 82 → 200 MB |
| 하트 2만 개 | 0.23 → 0.33초 | 0.21 → 0.31초 |
| 화면을 채우는 `<rect>` 10만 개 | 3.45 → 3.47초 | 5.56 → 5.60초 |

FILL 53가지, STROKE 34가지, USE 29가지를 다시 재니 모두 한도 안이고 두 빌드의 그림이 같다(부하 2~4). PC가 바쁠 때는 재지 않았다: 검토에서 7.0초가 나온 첫 줄은 그때 넘을 수 있다.

화면을 많이 채우는 두 쪽은 Rattle에서 6초에 닿거나 넘고, `main`도 그렇다. 검토에서 부하 15~18에 잰 것(`main` → 지금): 점 50개인 `evenodd` 부채 3,000개가 7.6 → 8.1초, 아무 데나 있는 점 100개를 부르는 `<use>` 1만 개가 6.8 → 7.9초. 비슷하게 새로 만든 쪽을 부하 6에 재니 6.02 → 6.05초와 5.45 → 5.71초이고, rustc는 4.90 → 4.57초와 3.39 → 3.55초다.

**레이어 하나의 값(`LAYER_COST`)은 8이 아니라 14다.** 꽉 찬 레이어의 픽셀 하나가 드는 ns:

| 크기, 겹 | rustc | Rattle |
|---|---:|---:|
| 800×600, 1 / 10 / 130겹 | 8.3 / 11.0 / 11.4 | 11.0 / 11.3 / 13.6 |
| 800×20,000, 1 / 4겹 | 11.6 / 11.6 | 13.4 / 14.3 |
| 100×100, 490겹 | 9.6 | 13.3 |
| 30×30, 1 / 300겹 | 5.3 / 7.5 | 7.2 / 9.9 |
| 9×9, 490겹 | 6.6 | 7.3 |

빈 픽셀은 1~6ns다. 1×1인 것은 하나에 0.2μs라 크기로 세지 않아도 된다. 800×600인 레이어는 1,302개가 아니라 744개까지 `opacity`를 지킨다. 바뀐 시험 쪽은 없다.

적대적인 입력(부하 2~8, 8일 때 → 14일 때):

| 입력 | rustc | Rattle |
|---|---:|---:|
| 9.4절의 굵은 줄: `opacity`가 있는 `<svg>` 490겹을 10만 번 | 7.13 → 4.08초 | 8.65 → 4.89초 |
| 800×600, 490겹, 1,000번 | 6.90 → 4.16초 | 8.37 → 4.99초 |
| 100×100, 490겹, 1만 번 | 6.05 → 3.49초 | 8.14 → 4.85초 |
| 30×30, 490겹, 3만 번 | 2.18 → 2.16초 | 2.82 → 2.85초 |
| 1×20,000, 400겹, 1,000번 | 5.50 → 3.47초 | 7.14 → 4.30초 |
| 800×20,000, 4겹, 100번 | 7.05 → 3.96초 | 8.91 → 4.94초 |
| HTML: `opacity` 512겹, 높이 20,000(PLAN-M2.md의 한도 10초) | 1.26 → 1.29초 | 1.44 → 1.47초 |
| HTML: 높이 20,000인 상자 1,000개. 저마다 글자, 배경이 있는 자식, `opacity`(같은 곳의 한도 15초) | 14.80 → 10.36초 | **20.07 → 16.80초** |
| HTML: 같은 상자에 그라디언트와 둥근 모서리 | 14.59 → 13.53초 | **17.59 → 16.52초** |

**굵은 두 줄은 아직 15초를 넘는다.** `main`에서도 넘었고 지금이 더 짧다. 레이어가 아닌 그리기의 시간이 남은 것으로 보인다(추정: 불투명한 채우기는 세지 않는다).

**속도.** `<svg>`가 없는 쪽 넷(9.3절)의 시간은 두 빌드 모두 `main`과 1.3% 안으로 같고 메모리도 같다.

**재지 않은 것.** 385쪽은 그리지 않았다.

### 9.6 검증 결과

구현하지 않은 사람이 `26ee1bd`로 돌렸다. **M4를 닫는 데 막는 것은 없다.** BOX는 `5cf58df`의 빌드다. 385쪽은 5절의 5번대로 네트워크를 끊고 rustc 빌드로 그렸고, 그 전에 `http:`를 적은 열 쪽의 `connect`를 두 빌드와 Chrome에서 보았다: 5번에 적은 것 말고는 없다.

**385쪽.** 죽거나 시간을 넘은 쪽은 없다.

| 맞게 보이는 쪽 | 전체 | 기사 124 | 문서 186 | 작업 75 |
|---|---:|---:|---:|---:|
| BOX | 238 | 55 | 137 | 46 |
| 지금 | **250** | 66 | 137 | 47 |

- 틀리다가 맞은 쪽 12, 맞다가 틀린 쪽 0, 틀린 채로 눈에 띄게 나빠진 쪽 0(PLAN-M2B.md 8.1절의 기준).
- **`<svg>` 요소만으로 틀리는 쪽은 15에서 0이 되었다.** 목표는 4였다. 그 4쪽은 마크업으로 센 것이다. 셋(`<mask>`, `%`나 `transform-origin`이 있는 바깥 `<svg>`의 `transform` 둘)은 남은 차이가 1% 기준보다 작고, 하나(다른 파일의 `<use>`)는 깨진 `href`를 잘못 센 것이다. CSS의 `transform`, `filter`, `mask`를 빼지 않고 다시 그려도 0이다. M4가 뺀 기능이 있는 쪽은 그 잘못 센 것까지 11이고, 어느 것도 `<svg>` 때문에 틀리지 않는다. 그러니 0은 "모두 그린다"가 아니라 "기준에 걸리지 않는다"이다.
- **시간과 메모리**(쪽마다 세 번 가운데 가장 작은 것, BOX → 지금): CPU의 합 96.7 → 96.9초(+0.2%), 가장 느린 쪽 2.36 → 2.30초. 메모리의 합 38.7 → 38.9 GB(+0.5%), 가장 큰 쪽 503 → 529 MB.
- `<use>`의 복사본에 닿으면 안 되는 셀렉터(1.4절)는 **0쪽**에 있다. `<use>`가 보이는 15쪽에서, 대상에 걸리는 SVG 속성의 규칙이 하나도 없다. 대상 안의 `var()`와 `em`도 0쪽이다. 고치려면 `<use>`의 대상마다 바깥이 없는 것처럼 한 번 더 캐스케이드해야 한다: `style/src/lib.rs`의 `cascade_tree`와 `paint/src/svg.rs`의 `show`에 약 80줄(추정). 지금은 할 이유가 없다.

**남은 135쪽이 틀리는 원인.** "혼자"는 다른 원인을 모두 빼고 그것만 남겼을 때 틀리는 쪽, "없애면"은 그대로인 쪽에서 그것만 뺐을 때 맞는 쪽이다. 뒤의 것이 그 기능을 넣었을 때 얻는 쪽에 가깝다(추정: 두 프로그램에서 함께 뺀 것이다).

| 원인 | 있는 쪽 | 혼자 | 없애면 |
|---|---:|---:|---:|
| 이미지가 없음 등 | 75 | 46 | 42 |
| 웹 글꼴 | 51 | 31 | 8 |
| `display: grid` | 43 | 20 | 5 |
| 글꼴에 없는 사용자 영역 글자(아이콘 글꼴로 보인다, 추정) | 15 | 10 | 4 |
| 폼 컨트롤 / `content: url()` | 94 / 40 | 7 / 7 | 11 / 0 |
| `rtl` / `justify` / `<img align>` | 47 / 19 / 7 | 4 / 4 / 4 | 4 / 3 / 4 |
| 새 색 함수 | 11 | 2 | 재지 않음 |
| `transform` / `<iframe>` 등 / `background-clip: text` / MathML | 67 / 52 / 6 / 2 | 각 1 | 0 / 0 / 재지 않음 / 재지 않음 |

| 함께 없애면 | 맞는 쪽 |
|---|---:|
| 웹 글꼴 + grid | 19 |
| 웹 글꼴 + `transform` / grid + `transform` | 20 / 5 |
| **웹 글꼴 + grid + `transform`** | **33** |
| 이미지 / 이미지 + 웹 글꼴 / 이미지 + grid | 42 / 50 / 50 |
| 이미지 + 웹 글꼴 + grid / 거기에 `transform`도 | 64 / 79 |

- **HTML의 `transform`이 14쪽에서 숨어 있었다.** 화면 밖으로 옮겨 둔 `position: fixed` 메뉴가 우리에게는 글을 덮는다: `<nav style="position:fixed;top:0;left:0;width:300px;height:100%;background:#eee;transform:translateX(-308px)">`. "혼자"로는 보이지 않는다. 그 규칙이 폼 컨트롤 옆에 있을 때만 걸려, 폼 컨트롤을 빼면 Chrome에서도 메뉴가 글을 덮기 때문이다(두 쪽에서 확인). 웹 글꼴만 넣으면 8쪽, 이것과 함께면 20쪽이다.
- **웹 글꼴**(Chrome이 정말로 쓴 면으로 셌다): 48쪽이 쓰고, 33쪽은 쓰는 면이 모두 페이지의 파일에 있고, 15쪽은 없는 면도 쓴다(3쪽은 없는 것만).

  | 읽는 형식 | WOFF2 | WOFF | TTF | WOFF2 + WOFF | WOFF2 + TTF | WOFF + TTF | 셋 다 |
  |---|---:|---:|---:|---:|---:|---:|---:|
  | 쓰는 48쪽 가운데 모든 면이 있는 쪽 | 27 | 5 | 4 | 32 | 31 | 6 | 33 |
  | 혼자 틀리게 하는 31쪽 가운데 | **26** | 1 | 1 | 27 | 27 | 1 | 27 |

  7.1절의 "WOFF2 없이 18쪽"은 선언을 센 것이고, 쓰는 것으로는 6쪽, 틀리는 쪽에서는 1쪽이다. **WOFF2가 없으면 얻는 것이 거의 없다.** CFF는 0쪽, `unicode-range`는 2쪽, 한 쪽이 쓰는 면은 많아야 7개다.
- **grid**: 선언은 52쪽에 있고 보이는 것은 25쪽이다. 혼자 틀리게 하는 20쪽이 쓰는 것: `fr` 19, `minmax()` 18, `min-content`나 `max-content` 11, 틈 11, 이름으로 놓기 8, 줄 번호 6, 행의 트랙 7, 영역 6, `grid-auto-rows` 5, 트랙의 `auto` 4, `auto-fill`이나 `auto-fit` 3, `repeat(수)` 2, 겹친 grid 7. **고정된 트랙만 쓰는 쪽은 0**이고 `span`, 음수 줄, `dense`, `subgrid`도 0이다.

**적대적인 입력**(너비 800, 부하 4~7, 1.5 GB까지 열 배씩). 5절 4번의 줄마다 앞의 스크립트를 쓰지 않고 새로 만든 23가지는 **모두 한도 안**이고 두 빌드의 그림이 같다. 줄마다 가장 나쁜 것:

| 줄 | 한도 | rustc | Rattle `-O3` |
|---|---:|---:|---:|
| BOX: 수와 `viewBox` / `<svg>` 10만 개 | 2초, 400 MB | 0.62초, 323 MB / 0.82초, 337 MB | 0.58초, 330 MB / 0.79초, 387 MB |
| FILL: 8 MB인 `d` | 6초, 500 MB | 3.97초, 130 MB | 3.23초, 135 MB |
| FILL: 도형 10만 개, 높이 20,000 | 11초, 500 MB | 4.36초, 388 MB | 7.08초, 371 MB |
| FILL: `<g>` 100만 겹 / `opacity` 500겹 | 6초, 700 MB | 2.26초, 145 MB / 0.94초, 41 MB | 3.54초, 143 MB / 0.99초, 50 MB |
| STROKE: 폭 1e38, 거의 접힌 선 10만 개 | 6초, 500 MB | 1.73초, 59 MB | 1.52초, 87 MB |
| USE: 단계마다 둘씩 40단계, 화면을 채움 | 6초, 500 MB | 3.23초, 24 MB | **5.58초**, 32 MB |
| USE: 1 MB인 경로를 1만 번 | 6초, 500 MB | 4.40초, 54 MB | 3.60초, 60 MB |
| USE: `opacity`가 있는 `<svg>` 500겹을 10만 번 | 6초, 500 MB | 4.30초, 142 MB | **5.26초**, 176 MB |

- 앞의 스크립트의 137가지(BOX 21, FILL 53, STROKE 34, USE 29)도 그림이 모두 같다. 넘은 것은 9.1절의 셀 10만 개(2.42초, 423 MB / 2.06초, 416 MB), 비교하려고 둔 `<img>` 10만 개(Rattle 417 MB), 화면을 채우는 `<symbol>` 10만 번(Rattle **6.08초**, 한도 6초)이다. 마지막 것은 채우는 시간이고 9.4절에 이미 있다.
- M4의 부분을 서로, 그리고 HTML(표, float, flex, `opacity`, `z-index`, 목록, 그림자)과 섞은 26가지: 11초와 700 MB로 보아 하나만 넘는다. 두 빌드의 그림은 모두 같다. 가장 큰 것은 `<li>` 안의 `<use>` 아이콘 8 MB(3.23초, 595 MB / 2.79초, 587 MB), 가장 느린 것은 점 1,000개인 도형을 돌려 부르는 `<use>`(6.82초 / 6.89초)다.
- **넘은 하나는 SVG의 것이 아니다**: `svg g.cN path{..}` 규칙 3만 개와 도형 3만 개(2 MB)가 rustc 8.8초, Rattle 25.5초다. 같은 꼴의 HTML(`div p.cN b`)이 9.7초와 26.9초이고 BOX도 같다. PLAN-M3.md 8.6절의 규칙 수와 요소 수의 곱이다. Rattle은 2만 개에서 3만 개로 갈 때 4.4배가 된다(rustc는 2.6배).

**아이콘 쪽 열 개**(메뉴, 스프라이트, 버튼, 막대와 선 그래프, 로고, 돌린 스피너, 글 속의 `em` 아이콘, 표, 어두운 테마, 아이콘 300개)는 모든 낱말이 제자리이고 1.4절과 9절에 없는 차이가 없다: 아이콘에서 80을 넘는 것은 가장자리의 몇 픽셀이고, 나머지는 글자와 둥근 모서리의 가장자리다. 아이콘 둘레에 흔히 적는 것 74가지도 하나씩 보았다. 다른 것 가운데 적혀 있지 않던 것:

- CSS의 `translate3d()`, `translateZ()`, `rotateZ()`가 든 `transform`은 목록 전체를 버린다. 속성 `rotate`와 `scale`도 듣지 않는다(속성 `translate`는 9.2절에 있다). `<svg>`가 보이는 쪽 가운데 0쪽이다.
- `<svg>`에 적은 `aspect-ratio`와 `zoom`: 듣지 않는다. 0쪽이다.

**시험하지 않은 것.** Rattle 빌드로 그린 385쪽, PC가 바쁠 때(부하 10이 넘을 때)의 적대적인 입력, 9.5절의 HTML 레이어 두 줄. 그림이 없는 쪽은 네트워크를 끊어 생긴 것이라 실제로 열 때와 다르다.
