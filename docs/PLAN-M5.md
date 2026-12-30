# M5 계획

페이지의 글꼴(`@font-face`. WOFF2, WOFF, TrueType)을 읽고, HTML 상자의 `transform`을 넣는다. 둘을 함께 하는 까닭은 PLAN-M4.md 9.6절이다: 글꼴만 넣으면 8쪽, 둘을 넣으면 20쪽이 맞게 되고, WOFF2 없이는 거의 0쪽이다. grid는 그다음이고 계획을 따로 쓴다. 시작점은 `36985d5`, 레퍼런스는 starfish-rs의 `8866dd1`이고, 둘이 Chrome과 다르면 Chrome을 따른다.

- **(측정)** 은 2026-12-30에 이 PC에서 돌려 본 것이다. Chrome은 159 headless로, 여기서 새로 쓴 작은 페이지만 그렸다. 글꼴은 스크립트가 네모로 그린 것이라 어느 면이 쓰였는지 글자의 폭으로 안다. 페이지의 수는 M2B 1.1절의 385쪽의 글과 글꼴 파일을 스크립트가 센 것이다(그리지 않았다). **(추정)** 은 추정, **(읽음)** 은 코드를 읽은 것이다. 표시가 없는 것은 결정이다.
- 진행 규칙, 방언, 완료 기준은 PLAN.md 2.3절, 4.1절, 7절 그대로다.

## 1. 범위

### 1.1 글꼴: 무엇이 페이지에 있는가 (측정)

| | 쪽 |
|---|---:|
| `@font-face`가 있음(한 쪽에 많게는 114개) | 59 |
| 그 면을 정말로 씀(Chrome으로 48, 스크립트로 51) | **48** |
| 쓰는 면이 모두 페이지의 파일에 있음: 세 형식 다 / WOFF2 + WOFF / WOFF2만 / WOFF만 / TTF만 | **33** / 32 / 27 / 5 / 4 |
| 웹 글꼴 혼자 틀리게 하는 31쪽 가운데 갖추는 쪽: WOFF2 / 거기에 WOFF / 거기에 TTF | 26 / 27 / 27 |

| 쓰는 면의 기능 | 쪽 | | 쪽 |
|---|---:|---|---:|
| 사용자 영역 글자만 씀(아이콘 글꼴) | 14 | 한 목록에 페이지의 가족이 둘 / 다섯 | 많아야 13 / 1 |
| `local()`이 앞에 있음 | 27 | `unicode-range`(Chrome이 센 것) | 2 |
| `data:`인 글꼴 | 0 | 굵기의 범위(그 파일은 여기 없다) | 12 |
| 굵은 글을 600보다 가는 면으로 / 기울인 글을 곧은 면으로 | 11 / 4 | 가변(`fvar`), CFF, 묶음(`ttcf`) | **0** |
| `font-feature-settings` 속성 / `font-variation-settings` | 7 / 1 | `size-adjust`, `ascent-override` 등 | **0** |
| 단위 `ch` / `ex`(그 면과 만나는지는 보지 않음) | 6 / 5 | `font-stretch` 서술자 | 13 |

`font-display`는 쓰는 165면에서 없음 122, `swap` 33, `fallback` 7, `block` 2, `optional` 1이다.

파일(서로 다른 62개. WOFF2 58, WOFF 3, TTF 1):

| | 가운데 | 가장 큼 |
|---|---:|---:|
| 파일 | 44,988 B | 743,128 B |
| 푼 크기 | 100,972 B | 743,128 B(압축한 것은 365,886 B, 비율 3.4) |
| 글리프 / 한 글리프의 점 / 합성의 깊이 / 표 | 902 / – / – / – | 3,453 / 590 / 3 / 18 |
| 한 쪽의 합: 파일 / 푼 것 / 면 | 132,576 B / 246,764 B / – | 743,128 B / 1,897,760 B / 7 |

- WOFF2 58개는 모두 `glyf`와 `loca`를 변환했고 `hmtx`를 변환한 것은 없다. 그러니 변환을 푸는 일은 뺄 수 없다.
- **글자를 놓는 규칙은 지금 것으로 충분하다.** 쓰는 글의 낱말 28,151개를 이 PC의 HarfBuzz로 두 번 놓았다: Chrome이 켜는 기능 모두, 그리고 우리가 하는 `liga`와 `kern`만. 글리프도 폭도 다른 낱말이 0이다. `liga`는 21쪽, `kern`은 10쪽에서 무엇을 바꾸므로 둘은 있어야 한다. GSUB에 `ccmp`(20쪽), `locl`(28), `calt`(7)가 있지만 이 글에서는 아무것도 하지 않는다.
- `USE_TYPO_METRICS`가 켜진 파일 2개는 `hhea`와 값이 같다. `hhea`가 0인 것은 없다.
- 글꼴의 규칙과 낱말을 센 스크립트가 60초 안에 끝내지 못한 1쪽은 낱말과 1.2절의 `will-change`를 세는 데서 빠졌다. 다른 수는 385쪽 전부다.

### 1.2 `transform`: 무엇이 페이지에 있는가 (측정)

보이는 HTML 상자에 걸린 것은 53쪽, 767상자다.

| 하는 일 | 쪽 | 상자 | 글이나 자식이 있는 상자에서, 쪽 |
|---|---:|---:|---:|
| **옮기기만** | **30** | **485** | **28** |
| 배율, 뒤집기 | 20 | 60 | 2 |
| 90도씩 돌리기 / 다른 행렬 / `scale(0)` | 2 / 2 / 1 | 208 / 3 / 2 | 1 / 1 / 1 |
| 아무것도 안 함 / 3D | 5 / 0 | 9 / 0 | – |

- 함수: `translateX` 20쪽, `translateY` 11, `translate` 3, `translate3d` 2, `scale` 20, `scaleY` 1, `rotate` 4, `skew` 1. 단위: `calc()` 18쪽, `px` 8, `%` 6, `em` 1. **지금의 `transform_of`는 `%`와 `calc()`를 읽지 않는다**(읽음). 속성 `translate`, `rotate`, `scale`은 0쪽, `transform-origin`은 1쪽이다.
- 무엇이 보이는 31쪽을 갖추는 것: **옮기기만 27**, 배율과 90도까지 30, 모든 행렬 31. 20쪽의 배율 가운데 14쪽은 `<input>`의 `scale(1.5)`다. 폼 컨트롤은 다른 원인이다.
- `position: fixed`에 걸린 것이 27쪽이고 25쪽이 옮기기다. 9.6절의 14쪽(화면 밖에 둔 메뉴)이 이것이다. 옮긴 상자 안에 `fixed`가 있는 쪽 1, `static`인데 `absolute`를 품은 쪽 2.
- `transform`이 없이 `will-change: transform`만 있는 쪽 6, `perspective` 1.
- 바깥 `<svg>`는 7쪽이고 M4가 이미 한다.

### 1.3 넣는 것

1. `@font-face`: 가족, 굵기(범위도), 기울기, `unicode-range`, `src`의 `url()`과 `format()`. 파일은 TrueType, WOFF, WOFF2.
2. 면을 고르는 규칙(1.6절), 한 글자씩 다음 가족으로 넘어가기, 그 면의 줄 높이.
3. `transform`: **옮기기.** `translate`, `translateX`, `translateY`, `translate3d`, `translateZ`(z는 버린다), 옮기기뿐인 `matrix`를 `px`, `em`, `%`, `calc()`로. 다른 함수가 나오면 **그 앞까지의 옮기기만** 한다. 쌓임 맥락과 컨테이닝 블록은 `none`이 아닌 올바른 `transform`이면 생긴다.
4. 그 앞에, 글꼴을 읽는 코드를 적대적인 파일에 맞게 조인다(2절).

글꼴은 다 갖춘 쪽이 48 가운데 33, 옮기기는 31 가운데 27이다. 맞는 쪽은 250에서 **270**이 될 것으로 본다(9.6절의 20. 추정).

### 1.4 넣지 않는 것과 이유

| 뺀 것 | 쪽 | 이유 |
|---|---:|---|
| 돌리기, 배율, 기울이기 | 4 | 따로 그린 그림을 옮겨 놓는 층이 필요하다. 배율의 14쪽은 폼 컨트롤이라 이것으로 맞지 않는다 |
| 가짜 굵기 | 11 | 폭은 그대로다(측정). 글자가 한 변에 0.4~0.6px 가늘게 보인다. 6절 1번 |
| 가변 글꼴의 축 | 0 | 12쪽이 범위를 적었지만 파일이 없다. `fvar`가 있는 파일은 기본 모양으로 그린다 |
| CFF, `ttcf`, `embedded-opentype`, SVG 글꼴 | 0 | 그 `src`를 건너뛴다 |
| `local()` | 27 | 없는 것으로 본다. 다음 `url()`로 간다. Chrome도 이 PC에 없는 이름이면 그렇다 |
| `size-adjust`, `*-override`, `font-stretch`로 고르기, 글꼴 기능 속성 | 0, 13, 7 | 앞의 것은 0쪽이고, 뒤의 둘이 고르거나 바꾸는 것이 있는지는 세지 않았다 |
| `ccmp`, `calt`, `locl`, `mark` | 0 | 1.1절 |
| `will-change`, `perspective`, 속성 `translate` | 6, 1, 0 | 맥락만 만든다. 그 때문에 틀리는 쪽을 알지 못한다 |

### 1.5 알면서 두는 차이

- `ex`와 `ch`는 DejaVu의 수로 남는다. 스타일이 글꼴보다 먼저 정해지기 때문이다. Chrome은 `OS/2`의 x 높이와 `0`의 폭을 쓴다(측정).
- 옮긴 거리가 정수가 아니면 Chrome은 상자의 가장자리를 섞는다: `translate(0.5px)`인 빨간 네모의 양 끝 열이 절반의 색이다(측정). 우리는 상자를 픽셀에 맞춘다.
- Chrome은 `name`, `OS/2`, `post` 가운데 하나가 없는 파일을 버린다(측정). 우리는 쓰는 표만 있으면 받는다.
- 어느 면에도 없는 글자를 Chrome은 목록의 첫 면의 0번 글리프로 그린다(측정). 우리는 사용자 영역 글자면 지금처럼 그리지 않는다.
- `Origin`을 보내지 않으므로, 그것을 보고서야 `Access-Control-Allow-Origin`을 붙이는 서버의 글꼴은 쓰지 못한다.
- `vertical-align: middle`에 드는 x 높이의 힌팅은 DejaVu의 규칙이라 반 픽셀 다를 수 있다(읽음).
- `@supports`와 `@layer` 안의 `@font-face`는 우리 파서가 그 블록을 읽지 않으므로 없는 것이다. `@media`는 된다.

### 1.6 Chrome이 면을 고르는 방식 (모두 측정)

이 표가 FACE의 시험이다.

| 있는 것 → 원하는 것 | 쓰는 것 |
|---|---|
| 300, 400, 500, 700, 900 → 100~350 / 400 / 450, 500 / 550~700 / 800, 900 | 300 / 400 / 500 / 700 / 900 |
| {300, 700} → 500 이하 / 550 이상 | 300 / 700 |
| {400, 700} → 500 / {400, 600} → 550 / {500, 700} → 100 | 400 / 600 / 500 |
| {200, 300} → 200 이하 / 그 위 | 200 / 300 |
| 굵기의 범위 `100 900`과 정확한 700 → 700 | 정확한 것. 순서와 상관없다 |
| 기울인 400과 곧은 700 → 기울인 700 | 기울인 400. 기울기가 굵기보다 먼저다 |
| 같은 규칙이 둘 | 나중 것. 거기에 없는 글자나 읽지 못한 파일이면 앞의 것 |
| `unicode-range`가 겹침 / 밖의 글자 / 잘못 적음 | 나중 것 / 다음 가족 / 모든 글자 |

- 이름은 대소문자를 가리지 않는다. 페이지의 `DejaVu Sans`는 시스템의 것을 이긴다. 따옴표 없는 `serif`는 늘 시스템의 것이고, `font-family: monospace`인 `@font-face`는 쓰이지 않는다.
- 없는 글자는 목록을 끝까지 간다. `sans-serif` 뒤에 적은 페이지의 가족도 그 글자를 준다. 그다음이 대체 글꼴이다.
- `src`는 앞에서부터다. `format()`이 `truetype`, `woff`, `woff2`(따옴표가 없어도), 또는 없으면 읽고, `nope`나 둘을 적은 것은 건너뛴다. 이름과 내용이 달라도 **내용으로 읽는다**: `woff2`라고 적은 TrueType도 된다. 잘못된 `src`가 앞의 옳은 `src`를 지우지 않는다. 가족이나 `src`가 없으면 규칙이 없는 것이다. 굵기를 잘못 적으면 `normal`이다.
- **줄 높이**는 `hhea`이고(800, -200, 0이면 글자 크기와 같다), `USE_TYPO_METRICS`가 켜졌거나 `hhea`가 모두 0이면 `OS/2`의 typo다. win은 보지 않는다. 음수인 줄 간격은 0이다. 줄의 바탕은 목록에서 **범위에 빈칸이 드는 첫 면**의 것이다. 그 면에 빈칸의 글리프가 없어도 된다. 범위가 `U+61`뿐인 면은 `a`가 있는 줄만 키운다. 다음 가족이 그린 글자도 `line-height: normal`인 줄을 키운다(24px 줄에 44px인 면의 글자 하나면 44px).
- `font-display`가 무엇이든 불러온 면을 쓴다. 1.5초 늦은 서버의 글꼴도 `load`까지 오면 쓴다. 실패하면 다음 `src`, 그다음 가족이고 높이도 그 가족의 것이다.
- WOFF2의 전체 길이가 파일과 1바이트라도 다르거나, 원래 크기를 틀리게 적었으면 버린다. 체크섬은 보지 않는다.

**어디에서 읽어도 되는가**(측정):

| 페이지 | 글꼴 | Chrome |
|---|---|---|
| 파일 | 옆, 아래 폴더, **위 폴더**, 절대 주소인 파일 | 쓴다 |
| 파일 | `http:`, 머리말 없음 / `Access-Control-Allow-Origin: *`나 `null` | 안 쓴다 / 쓴다 |
| 서버 | 같은 서버. 타입이 `text/html`이거나 없어도 | 쓴다. **404에 딸려 온 글꼴은 안 쓴다** |
| 서버 | 다른 서버(포트만 달라도), 머리말 없음 / `*`나 페이지의 출처 | 안 쓴다 / 쓴다 |
| 서버 | 넘겨주기로 한 번이라도 다른 서버를 거침 | 그때부터 답마다 `*`가 있어야 쓴다 |
| 서버 | `file:` | 안 쓴다 |
| 다른 서버의 시트가 부름 | 시트 옆 / 페이지의 서버 | 안 쓴다 / 쓴다. **시트가 아니라 페이지의 출처로 본다** |

### 1.7 Chrome이 옮긴 상자를 다루는 방식 (모두 측정)

이 표가 MOVE의 시험이다.

| | |
|---|---|
| 퍼센트 | **자기 테두리 상자**의 폭과 높이. `translateX(calc(-100% - 8px))`는 폭 114인 상자를 122 왼쪽으로 |
| 둘을 적음 | 더한다. `translate(5px,6px) translate(100%)` |
| 전체가 없는 것 | `translate(5)`, `translate(5px 6px)`, `translate(5px,)`, `translateX(5px,6px)`, `matrix()`에 `px`, 뒤에 다른 글. `TRANSLATEx(5PX)`는 옳다 |
| `-webkit-transform` | 같은 속성이다. 나중 것이 이긴다 |
| 움직이지 않는 상자 | `inline`인 요소(블록을 품어도), `<col>`. inline-block, 이미지, float, 셀, 행, 행 묶음, 표, 캡션, `li`, flex의 자식, `body`, `html`은 움직인다 |
| 흐름 | 바뀌지 않는다. 뒤의 상자는 원래 자리를 본다 |
| 안의 `absolute`와 **`fixed`** | 그 상자의 패딩 상자가 컨테이닝 블록이다. `translate(0)`, `scale(1)`도 그렇고 `none`과 잘못 적은 것은 아니다. inline에 적은 것도 아니다 |
| 쌓임 | 맥락이고 `z-index: 0`인 자리다. 그 상자를 덮는 뒤의 블록보다 위, 뒤의 `relative`보다 아래. **`static`이면 `z-index`는 듣지 않는다**(flex의 자식은 듣는다). 안의 `-1`과 `99`는 나가지 못한다 |
| 자르기 | 바깥의 `overflow: hidden`은 옮긴 뒤의 자리를 자른다. 상자 자신의 것은 상자와 함께 옮긴다. 안의 `absolute`와 `fixed`도 이 상자를 자르는 것에 잘린다 |
| 페이지의 높이 | 옮긴 뒤의 자리로 센다. 아래로 700이면 700 길고, 위로 옮기면 흐름의 끝까지만 준다. 옮긴 `fixed`는 세지 않고, 옮긴 상자 안의 `fixed`는 센다. 잘린 것과 빈 상자는 세지 않는다 |

배경이 뷰포트로 번지는 `body`를 옮기면 배경은 그대로 온 화면이다.

## 2. 보안과 한도

글꼴은 이제 페이지가 고른 파일이다. 지금까지는 이 PC의 다섯 파일만 읽었다.

### 2.1 지금 코드에서 적대적인 글꼴이 깨는 곳

`ttf`, `otl`, `glyph`, `font`를 모두 읽었다. **패닉, 끝나지 않는 반복, 깊은 재귀는 찾지 못했다**(읽음): 모든 읽기가 `get`이고, 합성은 32겹에서 멈추고(`ttf/src/glyf.rs:6`), `otl`은 lookup이 lookup을 부르지 않으며, 곡선을 나누는 반복(`glyph/src/lib.rs`의 `flatten`)은 점이 만나면 끝난다. 문제는 **시간과 메모리**다. 아래의 시간은 rustc `-O`다.

| 어디 | 무엇이 | 얼마나 |
|---|---|---|
| `glyph/src/lib.rs:32,41,310` | 가로세로 90 em인 글자. 5,516 B인 글꼴이면 된다 | 182px에서 16,380×16,380칸, **글자 하나에 1.2초**(측정), 버퍼 1.3 GB(셈) |
| `paint/src/raster.rs:245` | `cost()`가 256px보다 작은 글을 0으로 센다. 그리는 시간의 한도가 위의 글자를 막지 못한다 | 글자마다 되풀이(읽음) |
| `ttf/src/glyf.rs:10` | 점 131,072개인 글리프. 플래그를 되풀이해 4,856 B로 만든다 | 글자 하나에 2.0 ms(측정. 네모 하나인 `x`는 0.5 µs) |
| `font/src/lib.rs:300`, `paint/src/lib.rs:35` | 그 글리프가 `x`이면, 줄의 높이를 물을 때마다 윤곽을 다시 읽는다. 배치에는 시간의 한도가 없다 | 물을 때마다 2.0 ms(측정). 인라인 상자 1만 개면 20초 넘게(추정) |
| `paint/src/decoration.rs:33,151` | 밑줄이 있는 글리프마다 윤곽을 쥐고 있다 | 글리프마다 2.6 MB(측정한 크기). 서로 다른 글자 1,000개면 2.6 GB(추정) |
| `otl/src/common.rs:40-52` | `feature_lookups`가 일감으로 세지지 않는다. `liga`가 lookup 32,000개를 적으면 낱말마다 모으고 정렬한다 | 낱말마다 0.35 ms(측정. 보통은 0.5 µs) |
| `otl/src/common.rs:57`, `gsub.rs:16-19` | 스크립트 65,535개를 훑는 것과, 종류가 다른 lookup을 지나는 것도 세지 않는다 | 낱말마다(읽음) |
| `ttf/src/lib.rs:155,162-176` | 낱말마다 `GSUB`와 `GPOS`를 65,535개까지인 표의 목록에서 찾는다 | 낱말마다(읽음) |

같은 표를 겹쳐 가리키는 TrueType은 해가 없다(읽음): 표는 자리만 적어 두고 파일을 베끼지 않는다.

### 2.2 고치는 방법: 한 번 보고 통째로 버린다

글자마다 막지 않는다. 면을 받을 때 **모든 글리프의 윤곽을 한 번씩** 읽고(`Face::check`), 하나라도 한도를 넘으면 그 파일은 없는 것이다. Chrome도 이상한 글꼴을 통째로 버린다. 6,253글리프인 DejaVu Sans가 8.7 ms다(측정). 지금의 `MAX_SIDE` 등은 그대로 두 번째 울타리다.

이 PC의 TrueType 258개에서 가장 큰 것: 한 글리프의 선분 1,200개, 윤곽의 길이 62 em, 상자 11.1 em², 한 면의 선분 317만 개(측정). 이것과 1.1절의 표가 근거다.

| 무엇 | 한도 | 넘으면, 근거 |
|---|---|---|
| 한 글리프의 점 | 8,192 | 면을 버림. 페이지 590, 이 PC 1,200 |
| 글리프의 윤곽 길이 / 상자 | 256 em / 64 em² | 면을 버림. 62 / 11.1 |
| 합성의 깊이 | 32 | 있는 것. 페이지 3 |
| 한 쪽의 면이 읽는 점의 합 | 8,388,608 | 그 뒤의 면을 버림. 가장 큰 한 면이 317만 |
| 표 / lookup / 기능 | 64 / 1,024 / 1,024 | 면을 버림 / 그 표를 안 씀. 페이지 18 |
| 파일 하나 / 푼 크기 | 8 MB / 16 MB | 면을 버림. 743 KB / 743 KB |
| 한 쪽의 합: 받은 것 / 푼 것 | 16 MB / 32 MB | 그 뒤의 면을 버림. 743 KB / 1.9 MB |
| 한 쪽의 `@font-face` | 255 | 그 뒤의 규칙을 버림. 페이지 114. 번호가 한 바이트다 |
| 한 면의 `src` / 한 목록의 페이지 가족 | 8 / 8 | 그 뒤를 안 봄. 페이지 5 |
| `unicode-range`의 범위 | `MAX_PAGE_PARTS`에서 하나씩 뺌 | 있는 한도를 나눠 쓴다 |
| Brotli의 창 | 24비트까지. 큰 창의 확장(첫 바이트의 아래 일곱 비트가 `0x11`)은 거절 | RFC 7932. 창을 따로 잡지 않고 출력에서 베낀다 |
| Brotli의 부호표 | 만드는 칸의 합 16,777,216 | 멈춤. 거의 아무것도 내지 않는 블록이 표 768개씩을 만들 수 있다 |
| WOFF2 `glyf`를 되짓는 크기 | 푼 크기의 한도 안 | 짧은 흐름이 큰 표를 만들 수 있으므로 쓸 때마다 본다 |
| 모든 글꼴의 시간 | 정하지 않음. 위의 한도로 2초 안(추정) | inflate가 푼 것으로 124 MB/s다(측정: 759,720 B에 6.1 ms) |

- **비율의 한도는 두지 않는다.** 푼 크기의 한도가 같은 일을 하고, 적힌 크기만큼만 풀며 다르면 버린다.
- **WOFF2의 표는 겹칠 수 없다**: 자리를 적지 않고 차례로 놓인다. WOFF의 표는 자리를 적으므로 겹칠 수 있지만, 푼 크기의 합이 한도다. 같은 이름의 표가 둘이면 버린다. `loca`는 `glyf` 바로 뒤여야 한다.
- 글을 그리는 시간: `cost()`에서 256px의 예외를 **페이지의 면에는** 두지 않는다. `글자 수 × (크기² × 그 면의 가장 큰 상자 + 점의 수)`에 잰 상수를 곱한다.
- **한 페이지의 글꼴 시간**(추정): 푼 것 470 KB(가운데)~1.9 MB(가장 큼)에 rustc로 50 ms, Rattle로 100 ms 아래다. C 라이브러리로는 가운데 5~8 ms, 많아야 37 ms(측정).

### 2.3 무엇을 불러도 되는가

`Loader::get`의 규칙(`Rights`)은 그대로 쓰고 시트의 것을 넘긴다: 서버의 페이지는 파일과 사설 주소에 닿지 못한다. 거기에 `Kind::Font`가 더하는 것은 1.6절의 표다.

- `file:`은 `rights.files`면 된다. 이름의 끝은 보지 않는다.
- `http:`는 상태가 200대이고, 페이지와 출처(호스트와 포트)가 같거나, `Access-Control-Allow-Origin`이 `*`나 페이지의 출처여야 한다. 넘겨주기로 다른 출처를 거치면 그 답부터 하나하나 본다. 그 뒤에 페이지의 출처를 적은 것도 받는 점이 Chrome보다 느슨하다.
- 시간은 있는 10초와 30초다.

## 3. 설계와 인터페이스

### 3.1 흐름

1. **css**가 `@font-face`를 `Stylesheet::font_faces`에 담는다. `@media`는 규칙과 똑같이 거른다.
2. **engine**의 `sheets.rs`가 주소를 그 시트의 자리에서 풀고 시트의 `Rights`와 함께 둔다.
3. 스타일이 정해진 뒤, 배치하기 전에 **쓰이는 면만** 부른다. 요소마다의 글자(와 빈칸)를 `(Families, 굵기, 기울기, 글자)`로 모아 `FontDb::wanted`에 묻고, 그 면을 부르고, 다시 묻는다. 한 번 물을 때마다 면 하나가 `Ready`나 `Failed`가 되므로 끝난다. Chrome도 쓰이는 것만 부른다.
4. **layout**과 **paint**는 지금처럼 `FontDb`에 묻는다. `TextMeasurer`와 `FontQuery`는 바뀌지 않는다.
5. **style**은 옮기기를 길이 둘로 두고, **layout**이 `layout_absolutes` 뒤에 상자들을 한 번 훑으며 더한 거리만큼 옮긴다. 배치한 뒤에 옮겨도 안의 `absolute`와 `fixed`가 함께 가므로 결과가 같다. 그리는 명령은 새로 없다.

### 3.2 `FontDb`에 페이지의 면이 드는 방식

- `FontSpec`의 `mono: bool`이 `families: Families`가 된다. 가족의 번호 여덟과, 그 가운데 몇이 시스템의 이름보다 앞인지를 담은 `Copy`다. 지금 `is_mono`를 부르는 한 곳(`paint/src/lib.rs:72`)이 `fonts.families(목록)`을 부르면 나머지는 저절로 된다. `font_of`를 부르는 세 곳은 모두 이미 `FontDb`를 쥐고 있다(읽음).
- `FaceId`에 `Page(u8)`가 는다. `face_for`, `find`, `metrics_of`, `fallback_metrics`가 이 면을 안다. `FaceId::Page`는 가족에 기울인 면이 있었으면 **다시 기울이지 않는다**.
- `render`와 `dump`가 `&FontDb` 대신 `&mut FontDb`를 받아 페이지마다 `set_page_faces`로 갈아 끼운다. 다섯 면을 베끼거나 `Rc`를 들이는 것보다 작다.
- `x_height`는 `check`가 한 번 구해 면에 적어 둔다.

### 3.3 시그니처

아래는 작은 크레이트로 rustc와 Rattle(`-O3`도)을 통과했고, 고르는 규칙은 몸까지 넣어 1.6절의 굵기 표와 같은 답을 냈다(측정). `FontSpec`은 24바이트다.

```rust
// crates/css                Stylesheet: pub font_faces: Vec<FontFace>
pub struct FontFace {
    pub family: String,
    /// From and to.
    pub weight: (u16, u16),
    pub italic: bool,
    /// Empty for all characters.
    pub ranges: Vec<(u32, u32)>,
    /// The `url()`s whose `format()` can be read, in order.
    pub sources: Vec<String>,
}

// crates/ttf
/// What the glyphs of a sound face take at most.
pub struct Extent { pub points: usize, pub area: f32 }
/// Reads every glyph once. `None` if one of them, or all of them, are more than any real font has.
pub fn check(&self, points_left: &mut usize) -> Option<Extent>;      // of Face

// crates/font
pub enum PageFace { Waiting, Ready(Face, Extent), Failed }
pub enum FaceId { Regular, Bold, Mono, MonoBold, Fallback, Page(u8) }
/// Which fonts a `font-family` names, in what a `FontSpec` holds of it.
#[derive(Copy, Ord, ..)]
pub struct Families { pub mono: bool, page: [u8; 8], first: u8 }
pub struct FontSpec { pub families: Families, pub weight: u16, pub italic: bool, pub size: f32, pub letter_spacing: f32 }
impl FontDb {
    pub fn set_page_faces(&mut self, rules: Vec<FontFace>);
    pub fn put_page_face(&mut self, at: usize, face: PageFace);
    pub fn families(&self, list: &[String]) -> Families;              // in place of `is_mono`
    /// The face that has to be read before it is known what draws `c`.
    pub fn wanted(&self, c: char, font: &FontSpec) -> Option<usize>;
}

// crates/brotli (new)       pub fn decode(input: &[u8], limit: usize) -> Option<Vec<u8>>;
// crates/woff (new)         /// The TrueType file in a WOFF or WOFF2, or `data` itself.
                             pub fn to_sfnt(data: Vec<u8>, limit: usize) -> Option<Vec<u8>>;
// crates/http               Response: pub allow_origin: Option<String>
// crates/engine             Kind::Font
pub fn render(html: &str, css: Option<&str>, viewport_width: f32, loader: Option<&mut Loader>, fonts: &mut FontDb) -> Pixmap;

// crates/style              ComputedStyle, not inherited:
/// `Some` for any `transform` but `none`: how far its translations move the box.
pub translate: Option<[Length; 2]>,
```

약속: (1) `translate`와 M4의 `SvgStyle::transform`은 같은 선언에서 나온다. **바깥 `<svg>`의 상자는 layout이 옮기지 않는다.** 그림을 옮기는 것은 M4의 코드이고 둘 다 하면 두 번 옮긴다. (2) `transform`이 걸리는 상자인지는 한 함수가 답하고 `absolute.rs`, `boxtree.rs`(`page_bottom`, `find_held`), `order.rs`, `clip.rs`가 그것을 쓴다. (3) `dump`의 글꼴 칸은 페이지의 면일 때만 하나 는다. 지금의 덤프와 골든은 한 바이트도 바뀌지 않는다.

### 3.4 Brotli의 사전 (측정)

- 122,784바이트의 사전은 **어떤 꼴로도 두 컴파일러를 통과한다.** PLAN.md의 65,536 걱정은 사라졌다.

  | 꼴 | 소스 | rustc 디버그 / `-O` | Rattle 앞 / `-O3` 뒤 | 프로그램이 느는 크기 |
  |---|---:|---:|---:|---:|
  | 빈 프로그램 | – | 0.17 / 0.17초, 98 MB | 0.02 / 0.20초, 61 MB | – |
  | **바이트 문자열 21개(낱말의 길이마다)** | 198 KB | 0.17 / 0.20초, 101 MB | 0.04 / 0.12초, 61 MB | 123 KB |
  | 바이트 문자열 하나, 1,280줄 | 198 KB | 0.16 / 0.18초, 99 MB | 0.03 / 0.13초, 63 MB | 123 KB |
  | 80바이트 조각의 목록 | 209 KB | 0.23 / 0.27초, 111 MB | 0.06 / 0.14초, 65 MB | 184 KB |
  | 수의 배열 `[u8; N]` | 608 KB | 0.43 / 0.46초, 142 MB | 0.15 / 0.14초, 69 MB | 123 KB |

  첫 꼴로 한다. 낱말의 자리를 셈하는 표가 필요 없다. `include_bytes!`는 방언에 없고, UTF-8이 아니므로 `include_str!`도 안 된다.
- **어디서 오는가**: 네트워크 없이 이 PC의 `libbrotlicommon.so.1`(Ubuntu의 libbrotli1 1.2.0)에서 `BrotliGetDictionary`로 꺼냈다. MIT, Copyright (c) 2009, 2010, 2013-2015 by the Brotli Authors(`/usr/share/doc/libbrotli1/copyright`). `NOTICE`에 한 항목과 라이선스 글을 넣고, 파일의 첫 줄에 출처와 RFC 7932 부록 A를 적는다. 꺼내는 스크립트는 `tool/`에 둔다.
- **맞는지**: 시험이 길이와 CRC-32 `5136cb04`를 본다. RFC 7932가 부록 A에 적은 값으로 알고 있다. 네트워크 없이 쓴 계획이라 RFC의 글과 다시 맞추어 보지는 못했다: BROTLI의 리뷰어가 본다. 셈은 있는 `starfish_png::crc32`로 한다(시험에서만 의존).

### 3.5 레퍼런스에서 옮길 것

| 레퍼런스 `8866dd1` | |
|---|---|
| `css/src/parser.rs`의 `parse_font_face`, `fold_font_face` | **옮긴다.** 다르게 할 것: 굵기의 범위, `unicode-range`, 잘못된 `src`(1.6절) |
| `paint/src/font.rs`의 `add_face`, `resolve_id` | 시험만. 고르기는 외부 크레이트 `fontdb`가 하고, 범위와 글자마다 넘어가기가 없다 |
| `paint/src/lib.rs`의 `load_font_faces` | 순서만. 선언한 면을 모두 부르고 WOFF는 건너뛴다. CORS가 없다 |
| WOFF, WOFF2, Brotli | **없다.** 규격에서 새로 쓴다 |
| `paint/src/shift.rs`의 `bake_transforms`, `compose_transform` | 옮기지 않는다. 그리는 명령을 옮기므로 페이지의 높이와 `absolute`가 따로 맞아야 한다. 배치에서 옮기면 한 번이다 |
| `style/src/properties.rs`의 `parse_transform` | 함수의 이름과 인자의 수만 |

## 4. 작업 패키지

**한 번에 하나만** 돌린다. 줄은 시험을 포함한 추정이고 사전은 뺐다.

| 순서 | 패키지 | 줄 | 먼저 | 그때 맞는 쪽(지금 250. 추정) |
|---:|---|---:|---|---:|
| 1 | HARDEN | 350 | – | 250 |
| 2 | FACE | 1,000 | HARDEN | 250~251. TTF와 WOFF만으로는 거의 없다 |
| 3 | BROTLI | 600 | – | 같음 |
| 4 | WOFF2 | 450 | FACE, BROTLI | **258** |
| 5 | MOVE | 400 | – | **270** |
| 6 | V-M5 | 200 | 전부 | 검증 |

합계 약 3,000줄. MOVE는 혼자서는 0쪽이라 글꼴 뒤에 둔다. 어디서 멈추어도 `main`은 옳다: FACE까지만 있으면 WOFF2인 `src`는 지금처럼 다음 것으로 넘어간다.

**HARDEN.** 소유: `ttf/src/{lib,glyf}.rs`, `otl/src/{common,gsub,gpos}.rs`, `font/src/lib.rs`(x 높이), `paint/src/raster.rs`(`cost`에 넣을 셈만).
- `Face::check`와 2.2절의 글꼴 한도. `feature_lookups`와 lookup마다 일감에서 뺀다. 면의 `GSUB`와 `GPOS`의 자리를 `parse`가 적어 둔다.
- 그림은 한 바이트도 바뀌지 않는다. 시험: 있는 `bounds_the_work_for_nested_components`, `overlapping_tables_do_not_run_for_long`에, 2.1절의 줄마다 하나씩. 이 PC의 TrueType이 모두 `check`를 통과하는지는 검증할 때 스크립트로 본다.

**FACE.** 소유: `css/src/{lib,model,parser,font_face}.rs`(`font_face.rs`가 새것), `font/src/{lib,page}.rs`(`page.rs`가 새것), `woff/**`(새 크레이트. WOFF 1만), `http/src/{lib,response}.rs`(머리말 하나), `engine/src/{lib,loader,sheets,dump,fonts}.rs`(`fonts.rs`가 새것), `paint/src/{lib,display,decoration,effects,raster}.rs`, `cli/src/main.rs`.
- 첫 커밋은 `Families`(그림이 그대로), 둘째가 고르기, 셋째가 부르기다.
- 시험(css): `font_face_basic_url`, `font_face_format_hint`, `font_face_multiple_src_entries`, `font_face_weight_and_style`, `font_face_weight_keyword_bold`, `font_face_missing_family_dropped`, `font_face_missing_src_dropped`, `font_face_alongside_rules_and_other_at_rules`, `font_face_blockless_recovers`. (font): `add_face_registers_and_resolves`, `add_face_resolves_case_insensitively`, `add_face_bad_bytes_returns_false_and_falls_back`, `add_face_weight_picks_bold`, `add_face_style_picks_italic`, `add_face_measure_equals_paint`. 새로: 1.6절의 두 표 전부. 서버의 줄은 `loader.rs`의 시험처럼 루프백에서.

**BROTLI.** 소유: `brotli/**`(새 크레이트. `lib.rs`, `prefix.rs`, `dictionary.rs`), `NOTICE`, `tool/brotli-dictionary.py`.
- RFC 7932 전부: 접두 부호, 문맥, 거리의 고리, 사전과 변환 121개. 비트를 읽는 방식은 `inflate`를 따른다. 새로: 시험의 압축한 바이트는 이 PC의 node 24(`zlib.brotliCompressSync`)로 만든다. 한 바이트씩 바꾼 것과 자른 것.

**WOFF2.** 소유: `woff/src/{lib,glyf}.rs`, `css/src/font_face.rs`(`woff2`를 받는 한 줄).
- 머리말, 표의 목록, `glyf`와 `loca` 되짓기(합성, 겹침의 비트, 상자의 비트). `hmtx`의 변환은 규격이 허락하므로 함께 읽는다(약 40줄, 0쪽). 새로: 같은 글꼴의 TrueType과 글리프마다 윤곽이 같음.

**MOVE.** 소유: `style/src/{computed,properties,svg}.rs`, `layout/src/{absolute,boxtree,lib}.rs`, `paint/src/{order,clip}.rs`, `engine/src/dump.rs`.
- 시험: `transform_translate_two_and_axis`, `transform_translate_percent`, `transform_none_and_bad_fn`, `transform_not_inherited`(style), `transform_translate_moves_pixels`, `transform_does_not_affect_layout`, `no_transform_render_byte_identical`(paint), `translate_matrix_is_origin_independent`(display). 새로: 1.7절의 표 전부. 깊이 겹친 옮긴 상자가 상자 수에 비례하는 시간이다.

**V-M5.** 소유: `tool/`의 새 스크립트와 `tests/golden/m5`. 구현하지 않은 에이전트가 5절 전부를 한다.

## 5. 검증

공통 기준은 M4와 같다(`cargo test`, `tool/rattle.sh test`, `check-dialect.sh`, `diff-builds.sh`, 지금까지의 모든 골든. `@font-face`와 `transform`이 없는 페이지는 한 바이트도 바뀌지 않는다). M5의 조건:

1. **저장소의 글꼴.** 우리가 만든 것만 둔다. `tool/make-fonts.py`가 글자마다 네모 하나인 TrueType `Box`를 처음부터 쓴다. 다른 글꼴에서 온 것이 없으므로 저장소의 MIT 그대로이고 `name`에도 그렇게 적는다. 95글자에 5,516 B, 세 글자에 768 B이고 Chrome이 받는다(측정). 네모가 픽셀에 맞으므로 골든의 다른 픽셀을 0으로 둘 수 있다. WOFF는 파이썬의 `zlib`, WOFF2는 node 24의 Brotli로 싼다. 변환하지 않은 `glyf`로 648 B이고 Chrome이 받았다(측정). **변환한 `glyf`를 쓰는 쪽은 아직 없다**: WOFF2 패키지가 스크립트에 더하고 먼저 Chrome으로 본다.
2. **Chrome 골든**(`tests/fixtures/m5`, `tool/m5-pages.txt`):

   | 페이지 | 보는 것 | 허용 | 패키지 |
   |---|---|---|---|
   | `faces` | 1.6절의 굵기, 기울기, 범위, 넘어가기, 줄 높이 | 다른 픽셀 0 | FACE |
   | `sources` | `src`의 순서, 깨진 파일, WOFF, 아이콘 글자 | 다른 픽셀 0 | FACE |
   | `woff2` | 같은 페이지를 WOFF2로. 합성 글리프 | 다른 픽셀 0 | WOFF2 |
   | `move` | 1.7절의 자리, 쌓임, 자르기, 높이. 정수 픽셀로만 | 다른 픽셀 0 | MOVE |

3. **Brotli를 다른 풀이기와 비교.** 검증하는 사람이 이 PC의 `libbrotlidec`로 푼 것과 바이트로 비교한다: node가 싼 저장소의 글과 프로그램(품질 0~11, 창 10~24), 이 PC의 자유 글꼴인 WOFF2(Lato: OFL, Roboto Slab: Apache-2.0), 그리고 385쪽의 WOFF2 58개. 뒤의 것은 같은지의 수만 적는다. 되지은 `glyf`는 Chrome이 그린 것과 같은 페이지로 본다.
4. **적대적인 입력**(`cap.sh 1G`, 두 빌드, 너비 800. 시간과 메모리는 추정한 상한이고 V-M5가 조인다):

   | 한도 | 입력 | 시간 | 메모리 |
   |---|---|---:|---:|
   | 점, 상자, 길이 | 2.1절의 두 글꼴로 182px인 글자 1만 개와 인라인 상자 10만 개. 한도 **바로 아래**인 글꼴로 같은 것 | 2초 / 11초 | 500 MB |
   | 윤곽을 쥐기 | 서로 다른 글리프 6만 개가 한 합성을 가리키고 모두 밑줄 | 6초 | 500 MB |
   | 표, lookup, 기능 | 표 65,535개. lookup 32,000개. 겹친 하위 표. 글자 하나인 낱말 10만 개 | 6초 | 500 MB |
   | 합성 | 자기를 부름, 32겹, 겹마다 둘씩 | 2초 | 200 MB |
   | 파일, 푼 크기, 합 | 8 MB를 넘는 파일. 1 KB가 16 MB가 되는 WOFF와 WOFF2. 그런 면 255개. 크기를 틀리게 적은 것 | 6초 | 500 MB |
   | Brotli | 1바이트를 내며 표 768개를 만드는 블록을 되풀이해 8 MB. 큰 창. 사전 밖의 낱말. 자른 것 | 2초 | 200 MB |
   | WOFF2 `glyf` | 점의 수만 큰 흐름, 음수로 가는 자리, 겹친 `loca`, 표가 둘 | 2초 | 200 MB |
   | 규칙 | `@font-face` 10만 개. 범위 50만 개. 가족 32개인 목록을 낱말 10만 개에 | 6초 | 500 MB |
   | 서버 | 끝없이 보냄, 늦음, 서로 넘겨주기, 다른 출처, 시트를 거쳐 파일과 사설 주소 부르기 | 30초 | 200 MB |
   | MOVE | 옮긴 상자 10만 겹과 형제 10만 개. `1e39px`, `calc()`의 무한. 겹마다 `fixed` | 6초 | 700 MB |

5. **385쪽.** 네트워크를 끊고 PLAN-M4.md 5절 5번대로만 그린다. 엔진과 Chrome 모두 `alone.sh` 안에서만 부른다.

   ```sh
   cap.sh 3G timeout 1500 bash alone.sh python3 pages.py ours links PROGRAM NAME
   ```

   먼저 `lo`밖에 없는지 남기고, `http:`인 글꼴을 적은 쪽 열 개의 `connect`를 본다. 통과: 전보다 나빠진 쪽이 없고(있으면 원인을 밝힌다), 맞는 쪽이 WOFF2 뒤에 **258**, MOVE 뒤에 **270**쯤이다. 모자라면 그 쪽들의 원인을 센다. 특히 11쪽의 가짜 굵기를 본다. 파일이 없는 15쪽은 Chrome도 끊긴 채로 그리므로 견줄 수 있다. 이름, 글, 글꼴의 이름은 적지 않고 수만 적는다.
6. **속도.** 글꼴이 없는 쪽의 시간과 메모리의 합이 1% 넘게, 385쪽의 합이 5% 넘게 늘지 않는다.

## 6. 소유자가 정할 것

1. **가짜 굵기** (기본: 넣지 않고 V-M5가 센다). 11쪽이 굵은 면 없이 굵은 글을 쓴다. Chrome은 윤곽을 한 변에 20px에서 0.37px, 40px에서 0.61px 불린다(측정). 약 80줄이다(추정). 그 때문에 틀리는 쪽이 있으면 그때 넣는다.
2. **돌리기와 배율** (기본: 뺀다). 넣으면 갖춘 쪽이 27에서 31이 되고 약 500줄이다(추정). 90도와 뒤집기만이면 30이다.
3. **사전 122,784바이트를 저장소에** (기본: 둔다, MIT, `NOTICE`에 적음). 실행 파일이 123 KB 는다. 두지 않으면 WOFF2가 없고 얻는 쪽도 거의 없다.
4. **다른 서버의 글꼴** (기본: Chrome처럼 `Access-Control-Allow-Origin`을 요구한다). 느슨하게 하면 더 많은 글꼴이 보이지만 Chrome과 달라진다. `https:`가 없으므로 어차피 드물다.
5. **한도의 값** (기본: 2.2절). 옵션은 만들지 않는다. 한 글꼴이 8 MB를 넘는 한중일 글꼴은 버려진다.

## 7. 그다음

grid. 셋을 다 하면 33쪽이다(9.6절). V-M5의 385쪽이 그 계획의 출발점이다.

## 8. 위험

- **270은 추정이다.** 9.6절의 수는 두 프로그램에서 글꼴과 `transform`을 함께 뺀 그림으로 센 것이다. 넣은 뒤에 글자의 모양, 가짜 굵기, 반 픽셀이 새로 보일 수 있다. 그래서 WOFF2 뒤에 한 번 센다.
- Chrome의 글자는 FreeType과 Skia가 그린다. 힌팅이 든 글꼴에서 DejaVu와 다르게 나오는지는 재지 않았다.
- WOFF2의 `glyf` 되짓기는 규격만 보고 쓰고, 변환한 저장소의 글꼴을 우리 스크립트로 만든다. 둘이 같은 잘못을 하지 않도록 Chrome과 58개의 실제 파일로 본다.
- `&mut FontDb`는 `render`와 `dump`를 부르는 시험을 모두 조금씩 고치게 한다.

## 9. 결과

### 9.1 HARDEN

`Face::check`가 있고, 아직 아무도 부르지 않는다. 한도마다 바로 아래와 바로 위의 시험이 있다.

**계획과 다른 것**

- **한 글리프의 점은 8,192가 아니라 16,384다.** 진짜 글꼴 Handjet의 `.notdef`가 10,615개다(측정. 이 PC의 다른 프로젝트에 든 파일). 합성의 부분도 하나씩 세고, `outline_glyph`도 같은 수에서 멈춘다.
- **상자는 기울인 것으로 센다**: `(폭 + 높이 / 4) × 높이`. 계획의 상자로는 폭 0.02 em에 높이 64 em인 글자가 1.3 em²이지만, 기울이면 1,025 em²다. 길이와 상자는 곡선의 제어점으로 재므로 참값보다 작지 않다.
- **lookup과 기능에 1,024의 한도를 두지 않았다.** NotoSerifTibetan은 lookup이 1,164개다. 스크립트, 기능, lookup, 하위 표, 합자를 하나 볼 때마다 일감에서 빼고, 오래 걸리는 것은 더 뺀다: 합자의 하위 표 16, 맞은 글리프 넷마다 1, 첫 글리프가 있는 커닝 표 4 더. 낱말의 일감은 합자가 `1,024 + 1,024 × 글리프(20까지) + 64 × 글리프`, 커닝이 `256 + 96 × 글리프`다(전에는 둘 다 `16,384 + 1,024 × 글리프`). 설치된 글꼴은 많아야 합자에 낱말마다 113과 글리프마다 50, 커닝에 글리프마다 19를 쓴다(측정).
- **아이콘 글꼴**: 이름 5,000개가 모두 `mi-`로 시작하는 글꼴 넷(이름의 길이를 달리해 만든 것)에서 하나도 잃지 않는다. 첫 판의 `1,024 + 256 × 글리프`는 리뷰어의 글꼴에서 3,521개 가운데 109개, 4,694개 가운데 415개를 잃었다. 10,000개면 33개를 잃고, `main`은 잃지 않는다.
- 그래서 `overlapping_tables_do_not_run_for_long`의 10,000이 1,000이 되었다. 목록을 세면 10,000개인 lookup은 합자에 닿기 전에 멈추는 것이 맞다.
- **점의 합은 점과 선분 가운데 많은 쪽으로 센다.** 점 하나인 윤곽은 선분이 셋이고, 밑줄이 그것을 모두 쥔다. 점으로만 세면 곧은 글과 기울인 글에 976 MB였다.
- 표 64개의 한도는 `parse`에 있다(`TooManyTables`). x 높이도 `check`가 아니라 `parse`가 구한다: `check`는 면을 바꾸지 못하고, 시스템의 면도 덕을 본다.
- **`cost`에 넣을 셈은 넣지 않았다.** 아래 FACE의 첫 항목 때문이다.

**이 PC의 글꼴**: TrueType 350개가 모두 `check`를 통과한다. 가장 큰 것은 한 글리프의 점 1,854, 길이 62 em, 기울인 상자 12.4 em², 한 면의 합 3,234,352(92 ms), 표 21이다. 이 350개와, 이 PC의 다른 폴더에 있는 `.ttf`까지 서로 다른 2,242개가 윤곽, 글자를 놓은 자리, 그림에서 `main`과 한 비트도 다르지 않다. 그 가운데 읽히는 1,998개에서 `check`가 버리는 것은 26개다: 다른 프로젝트가 일부러 깨뜨린 22개, 아주 큰 글자를 시험하는 3개, 그리고 멀쩡한데 제어점까지의 기울인 상자가 94 em²인 하나.

**망가뜨린 글꼴**: 글꼴 1,585개(이 PC의 것과 손으로 만든 것)를 바이트마다, 칸마다, 잘라서 바꾼 718,579개(오버플로가 패닉인 빌드). 541,637개가 읽히고 `check`가 받은 503,018개로 글자를 놓고 16px와 182px로 그렸다. **패닉은 없다.** 이것과 별도로 1,500개를 두 컴파일러의 프로그램으로 그려 모두 같은 그림이거나 같은 거절이었다.

**적대적인 입력**(너비 800, 부하 3~10, rustc / Rattle `-O3`). 글꼴은 `--font`로 주었다. `check`가 버리는 글꼴은 뒤의 칸이 없다.

| 입력 | 전 | 후 |
|---|---:|---:|
| 점 131,072인 `x`, 인라인 상자 100,000 | 60초 넘음 / 60초 넘음 | 버림 |
| 점 16,384인 `x`, 같은 것 | 26.5초 / 25.5초 | 1.2초 / 1.1초, 412 MB |
| 90 em인 글자, 182px로 100개 | 9.3초 / 9.4초 | 버림 |
| 한도 바로 아래의 상자와 점, 182px로 100개 | 1.1초 / 1.1초 | 같음(그때의 부하로 0.9초 / 1.0초) |
| 표 65,535, 한 글자 낱말 100,000 | 19.9초 / 22.9초 | 버림 |
| `liga`에 lookup 27,000 / 기능 20,000 / 하위 표 10,000, 같은 글 | 8.3 / 4.5 / 15.2초, Rattle 5.3 / 19.5 / 19.5초 | 1.4 / 1.3 / 1.9초, Rattle 1.3 / 2.1 / 2.1초 |
| 겹친 커닝 표, 두 글자 낱말 100,000 | 21.6초 / 29.1초 | 1.2초 / 1.1초, 365 MB |
| 마지막만 틀린 64글리프 합자 20,000개, 200글자 낱말로 500 KB | 60초 넘음(리뷰어) | 1.7초 / 1.5초 |
| 범위 65,535개인 커닝 표 300 × 400개, 같은 글 | – | 2.7초 / 5.0초(첫 판은 13~21초 / 25~36초, 리뷰어) |
| 위의 둘과 다른 느린 표 넷, 1, 8, 20, 200글자 낱말로 500 KB(1글자는 200 KB) | – | 많아야 5.3초 / 5.3초 |
| 밑줄 친 글리프 1,000개, 저마다 점 65,535 / 한도 바로 아래, 기울인 것도 | 2 GB에서 죽음 | 버림 / 1.1초 / 1.7초, 338 MB |
| 밑줄 친 글리프 60,000개, 기울인 것도 | 2.4초 / 2.0초, 482 MB | 같음 |
| 겹마다 둘씩인 합성, 100,000글자 | 60초 넘음 | 버림 |

`check`는 가장 느린 것에 0.47초다: 부분을 흩어 놓은 16 MB의 글꼴 둘, 점 400만~540만(리뷰어가 잼). 30 MB에 820만이면 0.8~0.9초다. 작은 파일로 만든 것은 0.14초다. 점의 합은 한 쪽의 것이므로 면이 255개여도 늘지 않는다. 글리프 65,535개가 모두 빈 면 255개는 0.2초다.

**FACE가 알아야 할 것**

- **그리는 시간을 면의 가장 큰 글리프로 세면(2.2절의 셈) 보통 페이지의 글이 사라진다.** 점에 75 ns, 픽셀에 4 ns로 세면 점 590개에 2 em²인 면은 16px에서 글자 하나가 46 µs라, 5초가 108,000글자에 끝난다. 386 KB인 보통 글은 배치까지 모두 0.9초, 글자마다 2.3 µs다(측정). 그리는 글자들의 점과 상자로 세거나, 보통 크기의 면은 세지 않아야 한다.
- **점 하나는 75 ns가 아니라 370 ns까지 든다**(리뷰어가 잼: 곡선 밖의 점 16,384개, upem 16,384, 16px인 글자 하나에 6 ms). 그런 글자 20,000개에 밑줄을 그으면 60초가 넘는다.
- 상자가 64 em²인 글자는 2,048px에서 1.3 GB를 잡는다(셈). 시간의 한도로는 막히지 않는다. 글자 하나의 픽셀에도 한도가 필요하다.
- 한도 바로 아래의 글자 10,000개를 182px로 그리면 약 75초다(100개로 셈). 256px보다 작은 글은 `cost`가 0으로 센다.
- `hhea`의 값으로 줄의 위와 아래가 음수가 될 수 있다. `FontMetrics`의 주석은 음수가 없다고 한다. `main`도 그렇다. 1.6절과 함께 FACE가 정한다.

**남은 것**

- 일감은 글의 길이에 비례한다. 가장 느린 표(글리프 여덟인 합자 20,000개)로 8글자 낱말 500 KB가 5.3초 / 4.7초이므로 1 MB는 6초를 넘는다. 아이콘을 잃지 않으려고 이렇게 두었다. 한 쪽의 일감을 세야 막히고, 그것은 FACE의 일이다.
- `GSUB`와 `GPOS`의 자리를 `parse`가 적어 두는 것은 시험이 속도를 보지 않는다. 64개의 한도로도 이미 작다.

### 9.3 BROTLI

`starfish_brotli::decode`가 있고, 아직 아무도 부르지 않는다. 풀이기 659줄(빈 줄 빼고)과 시험 162줄로, 계획의 600줄보다 많다. 시험의 흐름을 만드는 `tool/brotli-vectors.py`가 따로 487줄이다: node의 싸개가 쓰지 않는 것(문맥의 방식 전부, 블록 종류 256개, 변환 121개 전부)을 만들 싸개가 필요했다.

**계획과 다르거나 새로 정한 것**

- **부호표의 한도에 문맥 지도의 칸도 센다.** 지도 17,408칸을 몇 바이트로 적는 블록이 따로 느릴 수 있다. 16 MB로 풀리는 글꼴과, 저장소의 파일을 이은 6 MB를 node로 싼 20개는 많아야 1,390,166칸을 쓴다(한도의 8%, 측정).
- 이 한도 때문에 `libbrotlidec`가 받는 것을 거절하는 때가 있다. 1바이트짜리 압축 블록만 이으면 약 236,000개까지다(셈).
- 사전의 파일에 변환과 UTF-8 문맥의 표도 넣었다. 셋 다 `libbrotlicommon`에서 나온다. 길이와 블록 수의 표는 손으로 쓰고 라이브러리의 표와 같은 답을 내는지 `made-lengths`로 본다.
- 한도를 넘는 블록은 머리말에서 거절한다. 메모리는 나온 바이트만큼만 는다.
- 시험의 흐름은 한 파일 `tests/vectors/brotli.txt`(99 KB, 90개)이다. 줄마다 `libbrotlidec`가 맞다고 한 것이고, 틀린 27개는 그 오류의 번호까지 맞다.

**RFC의 글이 없어 실험으로 정한 것**: 마지막 블록이 메타데이터여도 된다. 블록이 리터럴로 끝나면 그 명령의 복사는 읽지 않고 거리도 없다. 고리에서 0 이하가 된 거리는 틀린 것이다. 나머지는 아는 대로 썼고 첫 비교에서 모두 같았다.

**`libbrotlidec` 1.2.0과의 비교**(오버플로가 패닉인 빌드. 앞의 세 줄은 두 컴파일러의 프로그램도 같은 답)

| 무엇 | 흐름 | 다름 |
|---|---:|---:|
| 저장소의 파일 아홉에 하나와 프로그램 둘, 품질 0~11, 창 10, 18, 24 | 1,764 | 0 |
| 900 KB까지의 글꼴 20개, 품질 0~11, 창 10, 17, 24, 글꼴 방식 | 720 | 0 |
| `/usr/share/fonts`에서 15 MB까지의 파일 전부(링크도 셈), 품질 7 | 1,196 | 0 |
| 우리 싸개가 아무렇게나 고른 것 | 3,000 | 0 |
| 바이트나 비트를 바꾼 것, 자른 것, 아무 비트 | 1,300,000 | 0 |

마지막 줄에서 약 198,000개는 둘 다 받았다. 패닉은 없다. 바꾼 흐름 200,000개는 두 컴파일러의 결과도 같다.

**적대적인 입력**(8 MB, 한도 16 MB, 부하 약 10, rustc / Rattle `-O3`)

| 입력 | 시간 | 메모리 |
|---|---:|---:|
| 1바이트를 내며 표 768개인 블록(칸이 하나씩. 받음) | 0.14 / 0.20초 | 10 MB |
| 같은 것에 가장 큰 표 / 256칸을 약 30비트로 | 0.14 / 0.12초, 0.18 / 0.19초 | 12 MB |
| 앞으로 옮기는 문맥 지도 | 0.31 / 0.35초 | 10 MB |
| 메타데이터 블록 8백만 개 | 0.07 / 0.06초 | 10 MB |
| 리터럴마다 블록이 바뀜 | 0.40 / 0.38초 | 23 MB |
| 15비트인 부호만 | 0.08 / 0.07초 | 15 MB |
| 아무것도 내지 않는 낱말만 | 0.15 / 0.19초 | 10 MB |
| 19바이트가 두 바이트씩의 복사로 16 MB | 0.34 / 0.25초 | 19 MB |

**속도**: DejaVu Sans(759,720 B)를 품질 11에서 9.1 ms / 7.6 ms, 같은 때의 `inflate`는 6.3 ms / 4.5 ms다. 앞선 측정까지 넣어도 푼 바이트마다 `inflate`의 2.5배 안이다.

**남은 것**

- 사전이 RFC의 부록 A와 같은지는 CRC-32로만 보았다. 그 값도 계획이 기억한 것이다. 리뷰어가 RFC의 글과 맞춘다.
- 진짜 WOFF2 파일(Lato, Roboto Slab, 385쪽의 58개)은 풀어 보지 않았다. WOFF2 패키지와 V-M5가 한다.
