# M2 계획

[PLAN.md](PLAN.md)의 M2 행을 작업 패키지로 푼 것이다. 전제(0절), 크레이트 규약(2.3절), 완료 기준(4.1절), 리뷰 체크리스트(7절)는 그 문서의 것을 그대로 쓰고 여기에는 M2에서 더해지는 것만 적는다.

- 표기: `1a56606:<경로>`는 starfish-rs의 Epic 2 완료 커밋, "오늘"은 M1의 골든을 만든 `8866dd1`이다. 둘 다 `refs/starfish-rs`에서 `git show <커밋>:<경로>`로 본다. "rs §…"는 [`analysis/starfish-rs.md`](analysis/starfish-rs.md)다.
- 기준 코드: `main`(592fd76, PR #13 포함)에 PR #12(`fix/style-css`, 4837ba5)를 합친 것. 충돌 없이 합쳐지고, 합친 트리에서 `cargo test` 413개와 `tool/rattle.sh check`가 통과했다(2026-12-22 측정).
- **(측정)** 은 이 계획을 쓰면서 이 PC에서 돌려 본 것, **(추정)** 은 돌려 보지 않은 것이다.
- 3절의 시그니처는 본문을 `todo!()`로 둔 상태로 rustc 1.95.0 `cargo check`와 `tool/rattle.sh check`를 모두 통과했다(측정).

## 1. 범위

**규칙: 무엇을 지원하는지(속성과 값)는 `1a56606`에서, 그것이 어떻게 보이는지는 오늘의 starfish-rs에서 가져온다.** M1과 같은 방식이다. `1a56606`은 눈에 보이게 틀리기 때문이다(그림과 코드로 확인): 줄 상자마다 배경과 그림자를 다시 그리고, 폭이 auto인 float와 inline-block이 줄을 가득 채우고, 이미지가 기준선 위에 서지 않는다. 오늘 것은 6.2절의 배치 페이지 30개 가운데 25개에서 Chrome 159와 상자가 똑같다.

### 1.1 넣는 것

| 기능 | 속성과 값 | `1a56606`보다 나아지는 점(오늘의 동작) |
|---|---|---|
| 크기의 한도 | `box-sizing: content-box`, `border-box`; `min-width`, `min-height`: 길이, `%`, `auto`; `max-width`, `max-height`: 길이, `%`, `none` | 전부. `1a56606`에는 없는 속성이다. 오늘의 것이 시험 페이지 둘(블록·float·absolute와 flex)에서 Chrome과 픽셀까지 같다(측정) |
| 글자 장식 | `text-decoration`, `text-decoration-line`: `none`, `underline`, `overline`, `line-through`와 그 조합. 색·모양 낱말은 받되 무시 | 안쪽 인라인과 자식 블록으로 전파, 낱말 사이 공백에도 그림, 밑줄이 글자 획을 피함, 굵기 = 글자 크기의 1/10 |
| 목록 마커 | `list-style-type`, `list-style`: `disc`, `circle`, `square`, `decimal`, `none`. 바깥쪽만 | 점은 글리프가 아니라 도형으로, `<li><p>`에도 마커, `<ol start>`와 `<li value>` |
| inline-block | `display: inline-block` | shrink-to-fit 폭, 마지막 줄의 기준선 |
| float | `float: left`, `right`, `none`; `clear: left`, `right`, `both`, `none` | shrink-to-fit, 줄 중간의 float, 새 서식 문맥 상자가 float를 피하고 감쌈, clearance와 마진 상쇄, `clear`가 있는 float |
| 위치 | `position: static`, `relative`, `absolute`, `fixed`; `top`, `right`, `bottom`, `left` | 정적 위치, `left`+`right`와 `top`+`bottom`으로 늘어남, auto 마진 가운데 맞춤, `height: %` |
| flex | `display: flex`, `inline-flex`; `flex-direction` 4종; `flex-wrap: nowrap`, `wrap`; `justify-content` 6종; `align-items` 5종; `align-self` 6종; `flex-grow`, `flex-shrink`, `flex-basis`, `flex`; `row-gap`, `column-gap`, `gap` | 내용 폭 기준 크기, 자동 최소 크기, 한도에 걸린 아이템을 뺀 재분배(CSS Flexbox §9.7), auto 마진, 기준선 정렬, 여러 줄의 늘림 |
| 이미지 | `<img src width height>`: PNG, JPEG(baseline과 progressive). 문서 기준 상대 경로와 절대 경로 | `display: block`, float와 absolute 이미지, 패딩·테두리·배경, bilinear 확대·축소 |
| 배경 | `background`, `background-image`: `linear-gradient(<각도> 또는 to <변·모서리>, <색> <위치>?, …)` | 배경색과 함께 쓰기, 모서리 방향의 정확한 각도, px 위치, `rad`·`grad`·`turn`, 미리 곱한 색으로 섞기 |
| 모서리 | `border-radius`: 1~4개 값 | `%`, 반지름 합이 변보다 길 때의 축소 |
| 그림자 | `box-shadow`: 바깥 그림자 하나(x, y, blur, spread, 색) | 상자가 덮는 곳은 비움, 색을 안 적으면 글자색 |
| 투명도 | `opacity`: 수와 `%` | 쌓임 맥락(positioned와 같은 층에 그림) |

starfish-rs의 M2에 없지만 함께 넣는 것: 위 표의 크기 한도(7.1절), `style=` 속성과 표현 속성, UA 시트의 빠진 여백, 인라인 조상의 줄 높이, 1px보다 좁은 배경(모두 이미 알려진 결함), 그리고 줄 배치를 새로 쓰는 김에 `<br>`(10줄 남짓. M1과 `1a56606`은 무시한다).

### 1.2 넣지 않는 것

- **starfish-rs의 M2에도 없는 것:** 인라인 요소의 배경·테두리·패딩, `z-index`, `overflow`, `min-content` 같은 크기 낱말, `vertical-align`, `white-space`, `align-content`, `order`, `flex-wrap: wrap-reverse`, `list-style-position: inside`, `text-decoration-color`·`-style`·`-thickness`, 그림자 여러 개와 `inset`, `border-radius`의 `/`, radial·conic·repeating 그라디언트, `background-image: url()`, `object-fit`, 이미지의 둥근 모서리, `srcset`, SVG·GIF·WebP, `alt` 글자, 속성·구조 셀렉터. 1.1절에 없는 값은 무효로 보고 그 선언을 버린다.
- **알면서 두는 차이**(한 줄에 하나씩):
  - 길이를 1/64px로 자르지 않는다. Chrome은 자르므로 소수 줄 높이나 크기가 쌓이면 상자가 1px쯤 어긋난다(V-M2의 무작위 페이지에서 가장 흔한 원인. starfish-rs와 같다). 소수 폭에 글이 꼭 맞을 때 줄이 하나 더 생기기도 한다.
  - 한 변의 테두리(`border-left: …` 등)와 변마다 다른 모양·색, `letter-spacing`, 표, 폼 컨트롤의 생김새는 모른다([PLAN-M2B.md](PLAN-M2B.md)).
  - `<li>`의 첫 블록이 flex 컨테이너이면 첫 줄이 마커의 높이로 내려가지 않는다.
  - 앞 블록에서 삐져나온 float 옆의 flex 컨테이너는, 내용에 맞춘 상자 안에서 float 아래로 간다(그 폭에 둘을 더하지 않는다).
  - 배경이 없는 둥근 상자의 그림자는 모서리의 일부만 덮인 픽셀에서도 온전히 진하다(Chrome은 덮이지 않은 만큼만 칠한다. 불투명한 배경이 있으면 보이지 않는다).
  - 높이가 정해졌거나 한도가 있는 flex 컨테이너의 아이템은 첫 기준선이 자기 높이에 달려 있으면(안에서 가운데나 끝에 맞춘 flex) 늘어나거나 줄기 전의 기준선으로 잰다. 그래서 그 컨테이너가 든 줄과 `baseline`으로 맞춘 아이템의 자리가 다를 수 있다.
  - 내용 폭을 구할 때 줄바꿈하는 column을 한 줄로 본다: 높이가 정해져 두 줄이 되면 컨테이너가 Chrome보다 좁다(starfish-rs와 같다).
  - 줄바꿈하는 column에서 늘리지 않는 아이템의 폭은 컨테이너의 폭에 맞춘다(명세와 starfish-rs). Chrome은 자기 줄이 컨테이너보다 넓으면 그 줄의 폭에 맞춘다.
  - column에서 늘리지 않는 아이템의 폭은 자기 `height`만 보고 정한다: 안에 `%` 높이 이미지가 있고 아이템의 높이가 `flex-basis`나 줄어든 결과로 정해지면, 폭이 이미지의 폭과 다르다(basis 30px 안의 `height: 100%`인 40×20 이미지에서 40, Chrome 60).
  - 높이를 모르는 column에서 늘거나 준 아이템이 flex 컨테이너이면 그 안의 `%` 높이와 `%` `row-gap`은 바뀐 높이에서 푼다(Chrome은 auto로 본다).
  - 높이를 모르는 column의 아이템에 `%` `flex-basis`와 `height`가 같이 있으면 그 안의 `%` 높이는 `height`에서 푼다(Chrome은 auto로 본다).
  - `absolute`의 `align-self`는 flex 컨테이너 안의 정적 위치에서만 듣는다. Chrome은 블록 안에서도, `top`과 `bottom`이 둘 다 있을 때도 듣는다.
  - 위치 지정된 **인라인** 요소는 `absolute`의 컨테이닝 블록이 되지 않는다(가장 가까운 블록 쪽 조상을 쓴다).
  - `position: relative`이거나 투명한 인라인은 한 묶음이 아니라 낱말과 상자마다 따로 그린다. 그래서 안에서 겹친 것이 비치거나 순서가 Chrome과 다를 수 있다.
  - inline-block 바로 뒤의 공백에는 장식 선을 그리지 않는다.
  - 낱말 뒤 공백의 장식 선은 그 낱말의 높이와 투명도를 따른다. Chrome은 공백이 든 글의 것을 쓰므로, 글자 크기가 다르거나 투명한 인라인 뒤의 공백에서 윗줄, 가운뎃줄, 진하기가 다르다.
  - 장식 선의 양 끝은 픽셀에 맞추고, 글자 사이에 남은 1px보다 짧은 조각도 1px로 그린다. Chrome은 덮인 만큼만 옅게 칠한다.
  - 글자가 장식 선에 살짝만 닿아도 피한다. Chrome은 긋는다(측정: 10~13px에서 `É`와 윗줄, 10~11px에서 `,` `(` `[`와 밑줄). 그 밖의 틈의 끝은 Chrome과 최대 2px 다르다. 글자 위쪽이 정수 픽셀이 아니면 더 다르거나, 작은 글자의 `,`처럼 한쪽에만 틈이 있을 수 있다.
  - 장식 선의 사각형이 한 페이지에 2,097,152개를 넘으면, 그 뒤의 낱말에는 가장 안쪽 요소의 선만 그린다(메모리 한도. 장식 한 겹인 페이지는 바뀌지 않는다).
  - `position: relative`인 인라인의 밑줄은 글자와 함께 움직인다(명세대로다. Chrome은 윗줄과 가운뎃줄만 옮기고, 바깥 요소의 밑줄은 제자리에 둔다).
  - 장식을 선언한 요소가 33겹 이상이면 바깥의 32개만 그린다.
  - 한 페이지의 칠하기에는 예산이 있다(`raster.rs`의 `LIMITS.work`, 약 5초). 픽셀마다 잰 시간(ns)으로 센다: 레이어 8, 배경 하나뿐인 투명 레이어와 반투명 채우기 2, 둥근 상자와 고리 4, 그라디언트 20(각지고 불투명하고 가로나 세로면 1), 그림자 12(흐림이 닿는 곳까지), 이미지 50(제 크기면 8), 256px 이상의 글자 2. 둥근 상자, 그림자, 각지고 불투명하고 가로나 세로인 것이 아닌 그라디언트는 보이는 부분의 행과 열마다 100을, 고리는 350을 더한다: 마스크는 윤곽을 따라가므로 폭 1px에 높이 20,000px인 상자는 넓이로는 보이지 않는다. 불투명한 채우기와 보통 글자는 세지 않는다. 예산을 넘는 것은 싼 모양으로 그린다: 레이어는 `opacity` 없이, 둥근 상자는 각지게, 그라디언트는 첫 색으로, 반투명한 색은 불투명하게(알파가 128보다 작으면 그리지 않음), 그림자·이미지·큰 글자는 그리지 않는다. 그라디언트·둥근 모서리·그림자가 있는 카드 50장짜리 1200 × 20,000 페이지가 예산의 15 %를 쓴다.
  - 투명한 인라인 안의 겹친 글자는 겹친 만큼 진해진다(낱말마다 알파를 곱하므로).
  - 루트 배경 그라디언트는 캔버스에 한 번만 늘려 그린다(반복 없음).
  - `<li>`에 `display: block`을 직접 적어도 마커가 남는다(Chrome은 없앤다. 스타일에 `list-item`이 없어 구별하지 못한다).
  - `<div align>`와 `<p align>`은 글자만 옮기고 그 안의 블록은 옮기지 않는다(`<center>`도 같다). `<img align>`은 `left`와 `right`만 듣는다.
  - `type`의 `a`, `A`, `i`, `I`는 무시한다(`<ol>`은 십진수, `<ul>` 안의 `<li>`는 점).
  - `<font size>`는 언제나 px 표(10, 13, 16, 18, 24, 32, 48)이고 `<pre>`의 글자는 13px이 아니라 16px이다(고정폭 글꼴이 없다).
  - `<hr>`의 테두리는 입체가 아니라 실선이다.
  - `currentcolor`는 테두리와 `box-shadow`에서만 듣는다. `background`와 `background-color`의 색으로는 선언을 버리고, 그라디언트의 색으로는 다음 줄과 같다.
  - `linear-gradient`의 색 하나(`linear-gradient(red)`. `red 0 0`은 듣는다), 색 사이의 힌트(`red, 30%, blue`), `in oklab`, `calc()`나 `vw` 위치가 있거나 1024바이트가 넘으면 그릴 수 없는 이미지로 본다(다음 줄). 색 위치는 앞의 64개만 남긴다.
  - `background`의 이미지를 그릴 수 없으면(`url()`, radial·conic·repeating, 여러 층, 또는 상자를 꼭 채우지 않거나 읽지 못한 `linear-gradient`) 색만 남고, 색도 없으면 선언을 버려 앞에 적은 `background: red`가 남는다. `background-image`도 그런 이미지면 버린다. 인자가 틀린 `url()`이나 그라디언트를 가려내지 못해서 `linear-gradient(x) blue`도 파랑이 되고(Chrome은 버린다), `vw` 같은 모르는 단위의 위치가 있으면 선언을 버린다.
  - `linear-gradient`는 테두리 밑에서 반복하지 않는다. Chrome은 패딩 상자를 채우고 테두리 밑에는 그 반복을(`no-repeat`이면 아무것도 없이) 그린다. 비치는 테두리에서만 보인다.
  - 둥근 상자의 테두리는 고리 하나다. 폭이 0인 변이 있으면 이웃 변의 곡선이 그 변 쪽으로 끝까지 가늘어지며 이어진다(Chrome은 모서리의 대각선에서 자른다).
  - 불투명한 테두리가 있는 둥근 상자의 배경은 테두리 밑으로 들어가지 않으므로, 둘이 만나는 곡선 위의 픽셀에 뒤의 색이 최대 1/4 비친다(starfish-rs와 같다. Chrome은 비치지 않는다).
  - 둥근 모서리와 `circle` 마커의 안티에일리어싱은 정확한 넓이라서 가장자리 픽셀이 Chrome과 다르다(측정: 무작위 상자에서 채널 차 최대 98. 모양은 같다).
  - `circle` 마커의 크기가 다르다: 16px 글자에서 여기와 starfish-rs는 5px, Chrome은 약 6px이다(`marker_symbol`은 세 모양의 크기를 같게 둔다).
  - 마커: 글이 없는 `<li><p></p></li>`에서 `<p>`가 한 줄 높이를 갖는다(Chrome은 `<li>`만 그 높이이고 `<p>`는 0). `<li>` 안의 블록 앞에 float가 있으면 `<li>` 바깥의 float는 마커를 밀지 않는다. `<li>`에서 두 겹 이상 안쪽의 블록을 `margin: auto`로 가운데 두면 마커도 따라간다.
  - 흐린 그림자는 상자 흐림 세 번이고 반지름을 정수로 반올림한다. 차이는 blur가 작을 때 가장 크다(측정: 3px에서 채널 차 최대 37).
  - `border-color: inherit`는 부모의 테두리 색이 `currentcolor`여도 부모의 글자색이 된다(Chrome은 자기 글자색). `border-width: inherit`는 부모에 테두리 모양이 없으면 부모가 폭을 적었어도 3px이다. 스타일에 계산된 값만 남기 때문이다.
  - `display: inherit`는 부모가 블록화되기 전의 값을 받는다(`* { display: inherit }`이면 `<html>`과 `<body>`가 인라인이다. Chrome은 블록).
  - `rgb()`와 `hsl()`(`a` 붙은 것 포함) 말고 `hwb()`, `lab()`, `oklch()`, `color-mix()` 같은 색 함수와 시스템 색은 모른다. `rgb()`와 `hsl()` 안의 `calc()`와 `from`도 그렇다: 테두리에서는 글자색으로 그리고 그 밖에서는 선언을 버린다. 그래서 `a { color: oklch(…) }`인 링크는 UA의 파랑이다.
  - `inherit`, `initial`, `unset`은 UA 시트나 표현 속성이 정하는 속성(색, 배경, 글꼴, 여백, 패딩, 테두리, 폭과 높이, `display`, `float`, `text-align`, `text-decoration`, `list-style`)과 `background-image`, `border-radius`에서만 듣고, `box-shadow`는 `initial`과 `unset`만 듣는다. 그 밖의 속성(`line-height`, `position`, 크기 한도, flex, `font`, `all` 등. `flex: initial`은 듣는다)에서는 선언을 버린다. `revert`와 `revert-layer`는 `border`에서만 초기값으로 듣고(`<hr>`도 테두리가 없어진다) 나머지에서는 버린다.
  - `style="a{…} width: 5px"`는 현행 CSS Syntax처럼 규칙만 버리고 폭을 듣는다(Chrome 159는 둘 다 버린다).
  - 높은 낱말이 float 아래로 밀려난 줄은 그 자리의 좁은 띠로 다시 나누지 않는다.
  - float 옆에 남은 폭이 0이면 폭이 auto인 서식 문맥 상자는 float 아래로 간다(Chrome은 폭 0으로 그 자리에 두어 보이지 않는다. starfish-rs와 같다).
  - 내용이 높이를 정하는 서식 문맥 상자는 `min-height`까지만 보고 자리를 고르므로, 더 아래에 있는 float와 겹칠 수 있다.
  - float 옆에 들어가지 않는 서식 문맥 상자의 위 마진을 부모와 가를지는, 부모의 위 변에 걸린 float의 가로 자리와 내용이 정하지 않는 폭만으로 정한다(float의 높이와 `clear`는 보지 않는다). 앞에서 이미 자리가 정해진 float 때문에 밀려나는 상자의 마진은 부모와 상쇄된 채로 남는다.
  - 높이가 0인 float는 서식 문맥 상자를 밀어내지 않는다(Chrome은 때로 그 아래로 옮긴다).
  - 부모의 끝에 있고 `clear`가 있는 빈 상자는 실제로 밀려났을 때만 그 마진이 부모 안에 남는다(명세대로다. Chrome은 이미 float를 지난 자리에서도 남길 때가 있어 부모의 높이가 다르다).
  - 넘친 줄의 끝이나 float 아래로 내려간 줄 앞에 있는 빈 인라인과 absolute의 정적 위치는 Chrome과 다를 수 있다. 글 없이 absolute만 있는 블록의 정적 위치는 `text-align`과 float를 보지 않는다.
  - 인라인 안의 마지막 것인 `<br style="clear:both">`(`<i>…<br></i>`)도 float 아래로 내려간다. Chrome은 바로 뒤에 닫는 태그가 오면 `clear`를 무시한다(측정: 높이 50 대신 20. 명세에는 그런 예외가 없다).
  - 줄 끝 공백을 빼야만 들어가는 float가 다음 인라인의 첫머리에 있을 때 두 가지가 Chrome과 다르다: 아주 좁은 float 뒤에 `clear`가 있는 float가 오면(78px에 `w1AVTo <i>` 2px, `clear: left`인 15px, `w2x</i>`) Chrome은 둘 다 다음 줄로 보내고, 꼭 맞는 float 뒤에 작은 float가 하나 더 오면(80px, 오른쪽 맞춤, 15px 다음 3px) 둘 다 지금 줄에 둔다.
  - 음수 마진이 있는 inline-block 옆에서 줄이 바뀌는 자리는 Chrome과 다를 수 있다.
  - 폭이 0인 상자는 내용이 옆으로 넘쳐 보여도 그 상자의 높이를 페이지 높이에 넣지 않는다(Chrome은 넣는다).
  - `a<u> b</u>`에서 밑줄은 `b` 앞의 공백에 그리지 않는다(`trail`은 앞 낱말의 장식만 안다).
  - 가운데가 깨진 PNG(틀린 CRC, `IDAT` 사이의 다른 청크, 깨진 블록)는 깨진 데까지 보인다. Chrome은 데이터로 약 32 KB만큼 덜 보여서 작은 파일은 비어 있다.
  - baseline JPEG에서 스캔이 둘 이상인 성분은 첫 스캔을 보인다(Chrome은 마지막 것). 사양은 하나만 허락하고, 다 읽으면 한도 안의 파일이 20초를 넘긴다.
  - 덜 읽힌 progressive JPEG는 계수 그대로라 8×8 블록이 보인다(Chrome은 libjpeg의 block smoothing으로 부드럽게 한다. 다 읽힌 파일은 같다).
  - 끊긴 JPEG는 마지막으로 온전한 MCU 행까지 보인다. Chrome은 `EOI`가 없으면 끝의 MCU 행 하나를, progressive의 첫 스캔에서는 둘이나 셋을 더 비우고, 성분이 스캔마다 따로 오는 baseline은 아예 비운다.
  - 뒤쪽 스캔의 머리말이나 표가 깨진 progressive JPEG는 그때까지의 그림을 보인다(Chrome은 파일을 한꺼번에 받으면 비워 둔다).
  - JPEG의 기본 허프만 표는 없다. 표가 빠진 파일(MJPEG의 프레임)은 깨진 이미지다(Chrome은 기본표로 그린다).
  - 표본화 비율이 정수배가 아닌 JPEG, 성분이 둘인 JPEG, 높이가 `DNL`로 오는 JPEG는 지원하지 않는다.
  - `src`의 `file:` URL과 `//localhost/…`은 깨진 이미지다(Chrome은 연다). `<base href>`는 보지 않는다. 그 밖의 상대·절대 경로, `%` 이스케이프, `?`와 `#`은 Chrome과 같다(115가지로 측정. 하나, `a.png/.`만 여기서는 열린다).
  - 6.3절의 한도를 넘은 이미지는 깨진 이미지다(Chrome은 그린다).
  - 깨진 이미지는 아이콘이 없고, 크기를 적지 않으면 자리도 차지하지 않는다.
  - 높이가 정해진 float, `absolute`, inline-block의 내용 폭을 구할 때 그 안 이미지의 백분율 높이를 풀지 않는다. `<div style="float:left;height:69px"><img style="height:100%">`에서 상자가 이미지의 원래 폭에 맞춰진다(30×30 이미지에서 Chrome과 starfish-rs 69, 여기서는 30).
  - 블록인 이미지의 배경과 테두리를 블록의 층이 아니라 내용과 함께 인라인의 층에 그린다. 앞에서 넘친 이미지나 옆의 float와 겹칠 때만 보인다(starfish-rs와 같다).
  - `position: relative`인 인라인 안의 블록(`display: block`인 이미지도)은 함께 옮겨지지 않는다(starfish-rs와 같다).
  - 블록이 쪼갠 인라인의 글꼴이나 줄 높이가 더 크면, 그 앞의 줄은 커지지 않는다(`two words<span style="font-size:24px"><img style="display:block">`. starfish-rs와 같다).
  - 줄을 넘친 이미지나 inline-block 바로 뒤의 `<span><br></span>`은 그 줄을 끝낸다. Chrome은 `<br>`을 다음 줄로 보내 한 줄이 더 생긴다(`<span>`이 없으면 같다).
  - 비율로 구한 이미지의 변이 픽셀의 한가운데(.5)에 오면 1px 다를 수 있다(Chrome은 1/64px로 자른다).
  - 부모보다 넓은 float가 부모 밖으로 나온 자리 옆이나 그 뒤의 줄은 Chrome보다 위에 올 수 있다.

### 1.3 통과해야 하는 레퍼런스 테스트

`1a56606`의 테스트 296개 가운데 170개는 M1 것이다(164개는 같은 이름으로 저장소에 있고, 6개는 M1과 그 뒤에 일부러 바꾸거나 합친 것이다. 마지막 것은 Chrome을 따른 `auto_close_option`). 새것은 126개다.

| 원본 파일 | 새 테스트 | 옮길 패키지 |
|---|---:|---|
| `html/src/lib.rs` | 1 | 이미 있음(`nested_list_keeps_inner_items_inside_inner_list`) |
| `style/src/lib.rs` | 33 | STYLE 25, EFFECTS 8 |
| `layout/src/lib.rs` | 53 | BASE 1, INLINE 21, FLOAT 6, FIT 3, FLEX 22 |
| `paint/src/display.rs` | 14 | ORDER 4, FX 5, DECO 3, IMAGES 2 |
| `paint/src/lib.rs` | 17 | ORDER 3, FX 9, IMAGES 5 |
| `paint/src/image_store.rs` | 5 | IMAGES |
| `paint/src/raster.rs` | 3 | RASTER |

이름은 4.2절의 패키지마다 적었다. 테스트는 그것이 기대는 마지막 패키지에 두었다. 타입 이름이 달라 고치는 것(예: `Background::Color` → `background_color`)은 기대값을 바꾸는 것이 아니다. **기대값이나 뜻을 바꾸는 것은 여섯 개뿐이고**, 마지막 것 말고는 모두 오늘의 starfish-rs에서도 바뀐 것이다.

| 테스트 | 바꾸는 내용 |
|---|---|
| `li_with_block_child_has_no_marker` | 반대로: `<li><p>`에도 마커가 있고 `<p>`는 밀리지 않는다 |
| `underline_emits_fillrect_below_baseline` | 20px 글자의 선 높이 1.25 → 2 |
| `marker_emits_bullet_glyph` | 글리프가 아니라 도형 명령 |
| `marker_is_not_decorated` | 채우기 2개(마커 도형과 밑줄) |
| `resolve_relative_and_absolute` | `ImageStore`가 아니라 `engine::load_images`로 |
| `flex_shorthand_forms` | `flex: <수>`의 basis는 `Px(0.0)`이 아니라 `Percent(0.0)`(Chrome과 같고 오늘의 starfish-rs와 다르다, 3.2절) |

## 2. 레퍼런스 기준

### 2.1 두 커밋의 쓰임

| 커밋 | 쓰는 곳 | 실행 파일 |
|---|---|---|
| `8866dd1` | **그림과 디스플레이 리스트의 기준.** M1의 골든을 만든 커밋이고 M1 코드의 동작(마진 상쇄, 줄 메트릭, 픽셀 맞춤)과 같다 | `refs/starfish-rs-target/release/starfish`. 이것은 M1 커밋(`31d09d3`)이 아니라 `8866dd1`에서 빌드한 것이다. `demo.html`이 `tests/golden/demo.png`와 바이트까지 같다(측정) |
| `1a56606` | 테스트의 출처, 범위 확인. 그림의 기준으로는 쓰지 않는다 | 필요하면 아래처럼. 24초 걸리고, 저장소의 `docs/examples/e2m{1,2,3,5}.png`와 `e2m4-render.png`를 바이트까지 다시 만든다(측정) |

```sh
# 1a56606 (cap.sh = 메모리 상한을 거는 래퍼, cargo 캐시만으로 빌드됨)
git -C ../refs/starfish-rs archive 1a56606 | tar x -C out/ref-1a56606
( cd out/ref-1a56606 && cap.sh 3G cargo build --release --locked --offline -p starfish-cli -j4 --target-dir ../ref-target-1a )
```

`8866dd1`을 새로 빌드할 때는 기본 기능으로 한다. PLAN.md 6.1절의 `-p starfish-cli --no-default-features`는 이 커밋에서 컴파일되지 않는다(`set_test_rendered`가 `js` 기능 안에 있음, 측정). `starfish-paint`의 예제(`refdump`)는 `--no-default-features`로 된다(81초, 측정).

### 2.2 만들 골든과 덤프

| 산출물 | 입력 | 내용 |
|---|---|---|
| `tests/golden/m2/e2m{1..5}.png` | `docs/examples/`의 `e2m1.html`(폭 500), `e2m2.html`(500), `e2m3.html`(600), `e2m4/index.html`(500), `e2m5.html`(600). `1a56606`에서 복사 | `8866dd1`의 그림 |
| `tests/vectors/m2/e2m{1..5}-display.txt` | 같음 | 디스플레이 리스트. 다섯 페이지의 명령은 전부 3.6절의 `PaintCmd`로 옮겨진다(측정) |
| `tests/golden/m2/<이름>.png`, `tests/vectors/m2/<이름>-display.txt` | `tests/fixtures/m2/*.html`(6.2절) | 기능마다 작은 페이지. 폭 400 |
| `tests/fixtures/images/*` | PIL 12.1.1(libjpeg-turbo 2.1.5, zlib 1.3.1)과 파이썬 `zlib` | PNG·JPEG 파일과 기대 픽셀(`.rgba.z`). 6.3절 |

**재현성.** `tool/ref-golden.sh`가 위를 한 번에 만들고 `tests/golden/m2/MD5SUMS`와 대조한다. 결과를 바꿀 수 있는 것은 글꼴뿐이다: 페이지는 `font-family: sans-serif`나 `"DejaVu Sans"`만 쓰고(내장 글꼴로 해석됨, rs §7-6) 글자는 ASCII로 한정한다. 예외는 `e2m2`의 `—`(U+2014, M1 벡터에 있음)다. 첫 실행이 맞는지 볼 값:

```
b9c3189e90d3c549e76c0c11543c3d6a  e2m1.png   500x423
f32b3d3c714f1bd5689fad682b1744a9  e2m2.png   500x380
56457c486772961e07bc0e1f9b88d386  e2m3.png   600x338
08bc73092da2886fb3242d95b0621565  e2m4.png   500x206
28699685dfbfeab7ea0d8337864f23c5  e2m5.png   600x704
```

덤프 형식은 PLAN.md 부록 D에 이어진다(`f32`는 비트의 16진 8자리, 색은 `rrggbbaa`, 모서리는 TL TR BR BL의 가로 4개와 세로 4개):

| 줄 | 명령 |
|---|---|
| `F`, `T` | M1과 같다 |
| `R <x> <y> <w> <h> <모서리 8개> <색>` | `FillRound` |
| `O <바깥 x y w h> <모서리 8개> <안쪽 x y w h> <모서리 8개> <색>` | `FillRing` |
| `G <x> <y> <w> <h> <모서리 8개> <각도 또는 corner-tl·tr·br·bl> <n> <(색 위치) n개>` | `Gradient`. 위치는 `<8자리>px`, `<8자리>%`(백분율을 100으로 나눈 값), `-` |
| `S <x> <y> <w> <h> <모서리 8개> <색> <blur> <spread> <dx> <dy>` | `Shadow` |
| `I <x> <y> <w> <h> <가로 px> <세로 px>` | `Image`(번호 대신 고유 크기) |
| `L <opacity>`, `P` | `PushLayer`, `PopLayer` |

## 3. 인터페이스

PLAN.md 3절에 더해지거나 그것을 바꾸는 것만 적는다. 규칙은 같다: `pub`(그리고 여기 적힌 `pub(crate)`) 항목을 바꾸려면 이 문서를 먼저 고친다. 본문 자리의 `;`는 생략 표시다.

### 3.0 크레이트

| 크레이트 | 변화 | 의존 |
|---|---|---|
| `starfish_inflate` (`crates/inflate`) | 새로. raw DEFLATE만 | – |
| `starfish_jpeg` (`crates/jpeg`) | 새로 | – |
| `starfish_png` | 디코더 추가(`src/decode.rs`). zlib 머리말과 Adler-32는 여기서 본다 | +inflate |
| `starfish_raster` | `mask.rs`, `gradient.rs`, `image.rs` 추가, `fill_rect` 고침 | – |
| `starfish_css`, `starfish_style`, `starfish_layout`, `starfish_paint`, `starfish_font` | 아래 | 그대로 |
| `starfish_engine` | 이미지 읽기(`src/images.rs`) | +jpeg |

파일을 읽는 곳은 여전히 `engine`과 `cli`뿐이다. `ImageStore`는 픽셀만 담는 자료형이라 `paint`에 두고 디코더에 의존하지 않는다. inflate를 PNG에서 떼는 것은 두 사람이 동시에 일할 수 있고 증명 후보(PLAN.md 1.3절)로도 따로 다룰 수 있어서다. Rattle의 `examples/zlib`에 증명된 inflate가 있지만 `.rt`라서 rustc로 컴파일되지 않는다. 읽고 시험의 대조군으로 쓰되 옮기지 않는다.

### 3.1 `starfish_css`

```rust
/// `style=` 속성의 값처럼 `{}` 없이 적은 선언 목록. 실패하지 않는다: 잘못된 선언만 버린다.
pub fn parse_declarations(css: &str) -> Vec<Declaration>;

/// 값 하나를 `Value::components`와 같은 규칙으로 분류한다. 함수 인자(`raw_args`)를 다시 읽을 때 쓴다.
pub fn parse_components(css: &str) -> Vec<Component>;
```

### 3.2 `starfish_style`

`Display`에 두 값이 늘고 나머지 타입은 새것이다. M1의 필드는 그대로다(`background_color`도: `1a56606`처럼 색과 그라디언트를 한 `enum`으로 합치지 않는다. 둘을 함께 쓸 수 있어야 하고 M1의 페인트가 그대로 돈다).

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display { Block, Inline, InlineBlock, Flex, InlineFlex, None }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position { Static, Relative, Absolute, Fixed }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Float { None, Left, Right }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clear { None, Left, Right, Both }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexDirection { Row, RowReverse, Column, ColumnReverse }

impl FlexDirection {
    pub fn is_row(self) -> bool;
    pub fn is_reverse(self) -> bool;
}

/// `wrap-reverse`는 무효값으로 버린다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexWrap { Nowrap, Wrap }

/// `start`·`left`는 `FlexStart`, `end`·`right`는 `FlexEnd`로 읽는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JustifyContent { FlexStart, FlexEnd, Center, SpaceBetween, SpaceAround, SpaceEvenly }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignItems { Stretch, FlexStart, FlexEnd, Center, Baseline }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignSelf { Auto, Stretch, FlexStart, FlexEnd, Center, Baseline }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListStyleType { Disc, Circle, Square, Decimal, None }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxSizing { ContentBox, BorderBox }

/// 비트 집합. `Default`는 `NONE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextDecorationLine(u8);

impl TextDecorationLine {
    pub const NONE: TextDecorationLine = TextDecorationLine(0);
    pub const UNDERLINE: TextDecorationLine = TextDecorationLine(1);
    pub const OVERLINE: TextDecorationLine = TextDecorationLine(2);
    pub const LINE_THROUGH: TextDecorationLine = TextDecorationLine(4);
    /// `f`의 선 가운데 하나라도 있는가.
    pub fn contains(self, f: TextDecorationLine) -> bool;
    pub fn insert(&mut self, f: TextDecorationLine);
    pub fn is_none(self) -> bool;
}

/// 장식을 만든 상자 하나. 선은 그 상자의 색과 글자 크기로 그린다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decoration { pub line: TextDecorationLine, pub color: Rgba, pub font_size: f32 }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GradientLine {
    /// CSS 도(0 = 위쪽, 90 = 오른쪽, 시계 방향). 언제나 유한하다.
    Angle(f32),
    /// `to top right` 등. 각도는 상자의 비율로 정해지므로 페인트가 푼다(CSS Images 3 §3.4.1).
    Corner { right: bool, bottom: bool },
}

/// `pos`는 `Px`나 `Percent`만 갖는다. `None`은 위치를 적지 않은 것.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop { pub color: Rgba, pub pos: Option<Length> }

/// `stops`는 둘 이상.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearGradient { pub line: GradientLine, pub stops: Vec<GradientStop> }

/// 바깥 그림자 하나(px). `blur >= 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxShadow { pub offset_x: f32, pub offset_y: f32, pub blur: f32, pub spread: f32, pub color: Rgba }
```

`ComputedStyle`에 더하는 필드(주석은 초기값):

```rust
// 크기 (상속 안 함)
pub box_sizing: BoxSizing,              // ContentBox
pub min_width: Length,                  // Auto (flex 아이템에서는 자동 최소 크기, 그 밖에는 0)
pub min_height: Length,
pub max_width: Length,                  // Auto (`none`)
pub max_height: Length,
// 배치 (상속 안 함)
pub position: Position,                 // Static
pub float: Float,                       // None
pub clear: Clear,                       // None
pub top: Length,                        // Auto (아래 셋도)
pub right: Length,
pub bottom: Length,
pub left: Length,
// flex 컨테이너와 아이템 (상속 안 함)
pub flex_direction: FlexDirection,      // Row
pub flex_wrap: FlexWrap,                // Nowrap
pub justify_content: JustifyContent,    // FlexStart
pub align_items: AlignItems,            // Stretch
pub align_self: AlignSelf,              // Auto
pub flex_grow: f32,                     // 0.0
pub flex_shrink: f32,                   // 1.0
pub flex_basis: Length,                 // Auto
pub row_gap: Length,                    // Px(0.0)
pub column_gap: Length,                 // Px(0.0)
// 그리기 (상속 안 함)
pub background_image: Option<Rc<LinearGradient>>,   // None
pub border_radius: [Length; 4],         // TL, TR, BR, BL. Px(0.0)
pub box_shadow: Option<BoxShadow>,      // None
pub opacity: f32,                       // 1.0
/// 이 요소가 선언한 선. 상속하지 않는다.
pub text_decoration_line: TextDecorationLine,       // NONE
/// 이 요소의 글자에 걸리는 장식 전부, 바깥 상자부터. 물려받은 것 + 자기 것. cascade가 끝난 뒤 채운다.
pub decorations: Option<Rc<Vec<Decoration>>>,       // None
// 상속함
pub list_style_type: ListStyleType,     // Disc
```

- `decorations`는 `style_tree`가 요소마다 채운다: 부모의 것을 물려받고, `text_decoration_line`이 비어 있지 않으면 자기 것을 뒤에 더한다. **`float`, `absolute`, `fixed`, `inline-block`, `inline-flex` 요소는 물려받지 않는다**(CSS Text Decoration 3 §2.1). 다만 부모가 `flex`나 `inline-flex`이면 `inline-block`과 `inline-flex`는 블록화되므로 물려받는다. `float`와 `absolute`, `fixed`는 그때도 끊는다(Chrome 159에서 측정). 색은 그 요소의 `color`다.
- `flex: 1`처럼 basis를 적지 않은 줄임 속성의 `flex_basis`는 Chrome처럼 `Percent(0.0)`이다(`1a56606`은 `Px(0.0)`). `flex: 1 1 0`과 `flex: 1 0px`는 `Px(0.0)`이다. 백분율 basis는 기준 높이가 정해지지 않으면 `content`로 본다. 높이 없는 column에 한 줄 아이템과 `flex: 1; min-height: 0`인 두 줄 아이템이 있으면 Chrome은 컨테이너 60px, 아이템 40px이고, `0px`이면 20px과 0이다(줄 높이 20px, 측정).
- `display`는 지정한 값 그대로다. float나 absolute의 블록화(CSS 2.1 §9.7)는 레이아웃이 `Level`로 한다. 정적 위치를 정할 때 원래 값이 필요하기 때문이다.
- `Rc`는 여전히 `crates/style`에서만 이름을 쓴다(`check-dialect.sh`). 다른 크레이트는 `as_deref()`로 빌려 읽고 필요하면 `LinearGradient`를 복제한다.
- 크기: `ComputedStyle`은 136바이트에서 약 330바이트가 된다(추정). 서로 다른 스타일마다 하나이므로(같은 형제는 나눠 갖는다) 1만 요소에 많아야 2 MB가 는다. 이 이상 늘면 그리기 필드를 `Option<Rc<…>>` 하나로 묶는다.

- `box-shadow`의 색을 안 적으면 `color`인데, `color`는 cascade가 끝나야 정해진다. 그래서 `effects.rs`에 갈고리가 둘 있다. STYLE이 둘 다 부르고 EFFECTS가 본문을 채운다.

```text
/// cascade가 끝나야 값이 정해지는 것. `Default`에서 시작한다.
pub(crate) struct Pending { pub shadow_is_current_color: bool }
/// `name`이 그리기 속성이면 적용한다.
pub(crate) fn apply(style: &mut ComputedStyle, name: &str, value: &Value, em: f32, rem: f32, pending: &mut Pending);
/// `finish_borders` 다음에 부른다.
pub(crate) fn finish(style: &mut ComputedStyle, pending: &Pending);
```

`style=`와 표현 속성(ATTR 패키지, `crates/style/src/hints.rs`):

- cascade에서의 자리: 표현 속성은 저자 origin, 특이도 (0, 0, 0), 모든 저자 규칙보다 앞. `style=`는 저자 origin, 특이도 `(u32::MAX, 0, 0)`. 새 `Origin`은 필요 없다. `a[href]`(파랑, 밑줄)는 속성 셀렉터가 생길 때까지 UA origin의 특이도 (0, 1, 1)로 같은 길을 쓴다.
- 표현 속성은 값을 **숫자나 색으로 읽은 뒤** CSS 글자로 다시 적어 `parse_declarations`에 넣는다. 원문을 붙이지 않는다(`bgcolor="red;position:fixed"`). `<font face>`만은 글자로 적지 않고 `font-family` 선언 하나의 값으로 바로 넣는다: 그 값은 언제나 글꼴 목록으로만 읽힌다. 색은 HTML의 "legacy colour value" 규칙이라 이름이 아닌 것도 색이 된다(`chucknorris` → `#c00000`, 시스템 색과 `currentcolor`도).
- 형제 공유(PR #12): `Subject`에 `style`과 그 요소에서 뜻이 있는 표현 속성의 `(이름, 값)` 목록을 넣어 비교한다. 공유를 끄지는 않는다. `href`는 있는지만 본다. 스타일은 `StyledTree` 안에서 `Rc`로 나눠 갖는다.
- `FontFamilies`는 `source_order`로 캐시한다. `style=`와 표현 속성의 `font-family`에는 그 번호가 없으므로 캐시를 거치지 않는다.

### 3.3 `starfish_layout`: 공개 부분

```rust
/// 초기 컨테이닝 블록. `position: fixed`와 위치 지정된 조상이 없는 `absolute`의 기준이다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport { pub width: f32, pub height: f32 }

impl Viewport {
    /// 높이는 `width * 0.75`(800 → 600). starfish-rs와 같다.
    pub fn from_width(width: f32) -> Viewport;
}

/// 디코드한 이미지의 고유 크기(px). `NodeId::index()`로 색인한다. 없으면 깨진 이미지다.
#[derive(Debug, Clone, Default)]
pub struct ImageSizes { sizes: Vec<Option<(f32, f32)>> }

impl ImageSizes {
    pub fn new() -> ImageSizes;
    pub fn set(&mut self, node: NodeId, width: f32, height: f32);
    pub fn get(&self, node: NodeId) -> Option<(f32, f32)>;
}

/// M1의 `viewport_width: f32`가 `Viewport`로 바뀌고 `images`가 더해졌다.
pub fn layout<M: TextMeasurer>(
    doc: &Document, styled: &StyledTree, viewport: Viewport, images: &ImageSizes, measurer: &M,
) -> BoxTree;

/// 도형으로 그리는 마커(`Disc`, `Circle`, `Square`)의 `(offset, 한 변)`. 그 밖은 `None`.
/// `offset = floor(round(ascent) * 2 / 3)`, 한 변은 `floor((offset + 1) / 2)`. 왼쪽 끝은 `줄 왼쪽 - offset - 7`.
pub fn marker_symbol(kind: ListStyleType, ascent: f32) -> Option<(f32, f32)>;
```

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxKind {
    BlockContainer, InlineBox, AnonymousBlock, TextRun, LineBox,    // M1과 같다
    /// `inline-block`, `inline-flex`. 배치가 끝난 트리에서 `LineBox`의 자식으로 남는다.
    InlineBlock,
    /// 목록 마커. 첫 `LineBox`의 첫 자식이고 `text`는 `"•"` `"◦"` `"▪"` `"1."` 가운데 하나.
    Marker,
    /// `src`가 있는 `<img>`. 자식이 없다. 고유 크기는 `ImageSizes`에서 `style.node()`로 찾는다.
    Image,
}

/// 상자가 부모의 배치에 끼어드는 방식. 익명 상자가 부모의 `float`·`position`을 물려받아 보이는 일을 막는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Block,
    Inline,
    /// `float`가 `none`이 아니고 `Positioned`가 아님.
    Float,
    /// `position: absolute`/`fixed`(`float`보다 먼저다, CSS 2.1 §9.7).
    Positioned,
}

#[derive(Debug, Clone)]
pub struct LayoutBox {
    pub kind: BoxKind,
    pub style: BoxStyleRef,
    pub text: Option<String>,
    pub dimensions: Dimensions,
    pub children: Vec<BoxId>,
    pub baseline: f32,
    // --- M2 ---
    pub level: Level,
    /// `TextRun`: 같은 줄의 다음 낱말이나 원자 상자까지의 공백 폭. 줄 끝이면 0. 장식 선이 이만큼 더 간다.
    pub trail: f32,
    /// `trail`에 걸리는 장식의 수: `ComputedStyle::decorations`의 앞에서부터.
    pub trail_decorations: usize,
}

impl LayoutBox {
    /// `level`은 `BlockContainer`와 `AnonymousBlock`이면 `Block`, 나머지는 `Inline`으로 시작한다.
    pub fn new(kind: BoxKind, style: BoxStyleRef) -> LayoutBox;
    /// `level == Level::Inline`.
    pub fn is_inline_level(&self) -> bool;
}
```

배치가 끝난 트리의 모양: 블록의 자식은 `Level::Block`들이거나 `LineBox`들이고, 어느 쪽이든 `Float`와 `Positioned` 상자가 섞일 수 있다. `LineBox`의 자식은 `Marker`(있으면 처음), `TextRun`, `InlineBlock`, `Image`, 그리고 줄에 있던 `Float`·`Positioned`다. `InlineBox`는 M1처럼 남지 않는다. **`page_height()`는 넘친 것까지 센다:** 루트의 마진 상자의 아래 변과, 트리의 모든 상자 가운데 폭과 높이가 0보다 큰 테두리 상자의 아래 변 중 가장 낮은 것이다. `position: fixed` 상자는 그 하위 트리까지 뺀다. **위치 지정된 조상이 없는 `absolute` 상자**도, 그 하위 트리에서 세는 상자의 오른쪽 변이 모두 0 이하이면(화면 왼쪽 밖이라 스크롤해서 갈 수 없음) 하위 트리째 뺀다. 하나라도 0을 넘으면 모두 센다. 흐름 안의 상자, float, `relative`, 위치 지정된 조상이 있는 `absolute`는 왼쪽 밖에 있어도 센다(Chrome에서 13가지로 측정. `left: -100px; width: 50px`인 `absolute`에서 Chrome 20, starfish-rs 130. 페이지 `offleft`). `height: 10px`인 상자에서 넘친 글이나 absolute 상자가 잘리지 않는다. starfish-rs(`layout/src/lib.rs:131` `page_extent`)와 Chrome이 그렇고, M1은 루트의 마진 상자만 세어 페이지를 자른다(측정: 넘친 `<p>` 셋에서 57 대신 10). BASE가 고친다.

### 3.4 `starfish_layout`: 파일 사이의 이음매

레이아웃 패키지들이 서로 다른 파일을 동시에 고치므로 이 함수들도 계약이다. BASE가 전부 만들고 아래 "임시 본문"으로 채워 병합한다.

```rust
// ---- lib.rs ----
/// 배치 함수가 함께 넘기는 읽기 전용 입력. M1의 `styled`, `m` 인자를 대신한다.
pub(crate) struct Cx<'a, M: TextMeasurer> {
    pub doc: &'a Document,
    pub styled: &'a StyledTree,
    pub images: &'a ImageSizes,
    pub viewport: Viewport,
    pub m: &'a M,
}

// ---- boxtree.rs ----
/// 생성된 상자마다 하나(`BoxTree::memo`, `BoxId`로 색인. 배치가 만든 줄과 낱말에는 없다).
#[derive(Debug, Clone, Default)]
pub(crate) struct Memo {
    pub widths: Option<ContentWidths>,
    /// `measure`가 마지막에 받은 것과 그 결과.
    pub measured: Option<(MeasureKey, Measured)>,
    /// `Positioned`: 정적 위치의 점이 상자의 어디인가(0 = 왼쪽·위, 0.5 = 가운데, 1 = 오른쪽·아래). flex만 0이 아닌 값을 쓴다.
    pub static_align: [f32; 2],
}

/// 자기 서식 문맥을 갖는가: 루트, `Level`이 `Block`이 아닌 것, `InlineBlock`, `Image`, flex 컨테이너.
/// 이런 상자는 float를 피해 놓이고, 안의 float를 감싸고, 자식과 마진을 상쇄하지 않는다. (flex 아이템은 부르는 쪽이 안다.)
pub(crate) fn own_context(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool;

/// 하위 트리의 `content` 원점을 옮긴다(재귀 없음). `Positioned` 상자의 정적 위치도 같이 옮긴다.
pub(crate) fn translate(tree: &mut BoxTree, id: BoxId, dx: f32, dy: f32);

// ---- sizes.rs ----
/// 한 축의 크기와 한도를 content 상자의 px로 바꾼 것. `box-sizing`은 여기서만 본다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Limits { pub size: Option<f32>, pub min: f32, pub max: f32 }

impl Limits {
    /// `max`로 자르고 그다음 `min`으로 올린다(`min`이 이긴다).
    pub(crate) fn clamp(self, v: f32) -> f32;
}

/// `pb`는 그 축의 패딩 + 테두리. `basis`가 `None`이면 백분율은 없는 것이다(크기 `None`, 최소 0, 최대 무한대).
pub(crate) fn width_limits(style: &ComputedStyle, basis: Option<f32>, pb: f32) -> Limits;
pub(crate) fn height_limits(style: &ComputedStyle, basis: Option<f32>, pb: f32) -> Limits;

// ---- block.rs ----
/// 배치의 두 모드. **`Place`는 상자마다 정확히 한 번**, 그 상자를 놓는 부모의 `Place`가 부른다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Pass {
    #[default]
    Place,
    /// 크기와 기준선만. 상자를 만들거나 `children`을 바꾸지 않고, flex 컨테이너는 아이템을 놓지 않는다. 위치는 뜻이 없다.
    Measure,
    /// `Measure`와 같되 이 상자의 `height`, `min-height`, `max-height`를 무시한다. 자식에게는 `Measure`를 넘긴다.
    MeasureContent,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Given {
    pub pass: Pass,
    /// `width` 대신 쓸 content 폭(shrink-to-fit, flex). 한도는 이미 적용된 값이다.
    pub width: Option<f32>,
    /// `height` 대신 쓸 content 높이. 안의 백분율에도 정해진 높이로 보인다.
    pub height: Option<f32>,
    /// 컨테이닝 블록의 높이. 백분율 높이의 기준이고 모르면 `None`(= auto).
    pub cb_height: Option<f32>,
    /// M1의 `meet`: 위 변에서 만나는 마진. 자기 서식 문맥을 갖는 상자는 `None`이고 `floats` 대신 자기 것을 쓴다.
    pub meet: Option<Strut>,
}

/// 배치한 결과 가운데 `dimensions`에 없는 것. 기준선은 테두리 상자의 위 변부터.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Laid { pub below: Strut, pub first: Option<f32>, pub last: Option<f32> }

/// 줄 묶음이나 flex 컨테이너의 내용. 기준선은 content 상자의 위 변부터.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Content { pub height: f32, pub first: Option<f32>, pub last: Option<f32> }

/// 상자 하나(`Image` 포함)를 배치한다. `width`와 한도, 가로 auto 마진, `height`와 한도를 여기서 푼다.
pub(crate) fn layout_block<M: TextMeasurer>(
    tree: &mut BoxTree, id: BoxId, containing: Dimensions, given: Given, floats: &mut FloatContext, cx: &Cx<M>,
) -> Laid;

/// 폭이 내용에 맞는 상자(float, inline-block, absolute)를 배치한다. `width: auto`는
/// `fit(available - 자기 가로 마진·테두리·패딩)`. 가로 마진은 지정값(auto는 0)으로 되돌린다.
pub(crate) fn layout_fitted<M: TextMeasurer>(
    tree: &mut BoxTree, id: BoxId, containing: Dimensions, available: f32, given: Given, cx: &Cx<M>,
) -> Laid;

/// content 높이와 테두리 상자 위 변부터의 첫 기준선.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Measured { pub height: f32, pub first: Option<f32> }

/// 결과를 정하는 것 전부. `cb_width`와 `cb_height`는 컨테이닝 블록(flex 컨테이너)의 content 크기다: 백분율 패딩은 그 폭에서 푼다.
/// `MeasureContent`는 컨테이닝 블록의 높이를 보지 않으므로 `cb_height`를 `None`으로 둔다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MeasureKey { pub pass: Pass, pub width: f32, pub cb_width: f32, pub cb_height: Option<f32> }

/// 상자를 content 폭 `key.width`로 재어 본다. `Memo::measured`와 `key`가 같으면 그 결과를 돌려준다. flex만 부른다.
/// `key.pass`는 `Measure`(자기 높이와 한도를 적용)나 `MeasureContent`(무시)다.
pub(crate) fn measure<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, key: MeasureKey, cx: &Cx<M>) -> Measured;

// ---- inline.rs ----
/// `container`(content의 x, y, 폭이 정해진 블록)의 인라인 자식을 줄로 나눈다. `Pass::Place`면 `children`이 `LineBox`로
/// 바뀌고(M1과 같다), 아니면 높이와 기준선만 돌려준다. float는 높이에 넣지 않는다.
pub(crate) fn layout_inline<M: TextMeasurer>(
    tree: &mut BoxTree, container: BoxId, cb_height: Option<f32>, pass: Pass, floats: &mut FloatContext, cx: &Cx<M>,
) -> Content;

/// 인라인 자식들의 `(min, max)` 폭. 줄을 만들지 않는다. `content_widths`가 부른다.
pub(crate) fn inline_widths<M: TextMeasurer>(tree: &mut BoxTree, container: BoxId, cx: &Cx<M>) -> (f32, f32);

// ---- replaced.rs ----
/// `<img>`의 content 크기(CSS 2.1 §10.3.2, §10.4, §10.6.2). 비율이 있으면 한도도 비율을 지키며 적용한다.
/// `natural`이 `None`이면 깨진 이미지(비율 없음, 0 × 0). `cb_width`가 `None`이면 내용 폭을 재는 중이다.
pub(crate) fn replaced_size(
    style: &ComputedStyle, natural: Option<(f32, f32)>, cb_width: Option<f32>, cb_height: Option<f32>,
) -> (f32, f32);

// ---- float.rs ----
/// 블록 서식 문맥 하나의 float들(마진 상자, 페이지 좌표).
#[derive(Debug, Default)]
pub(crate) struct FloatContext { floats: Vec<(bool, Rect)> }

impl FloatContext {
    /// 띠 `[y, y + height)`에서 `left..right` 가운데 쓸 수 있는 구간 `(왼쪽, 오른쪽)`. 높이 0은 한 점으로 본다.
    pub(crate) fn band(&self, y: f32, height: f32, left: f32, right: f32) -> (f32, f32);
    /// `clear`가 가리키는 쪽 float들의 가장 낮은 아래 변. 적어도 `y`.
    pub(crate) fn clearance(&self, clear: Clear, y: f32) -> f32;
    /// `y`보다 아래에 있는 가장 가까운 아래 변.
    pub(crate) fn next_bottom(&self, y: f32) -> Option<f32>;
    /// 가장 낮은 위 변. 적어도 `y`(뒤의 float는 앞의 것보다 위로 가지 않는다).
    pub(crate) fn lowest_top(&self, y: f32) -> f32;
    pub(crate) fn add(&mut self, left: bool, margin_box: Rect);
}

/// 이미 배치한 float `id`의 자리만 정한다: `clear`를 보고, `containing`의 content 영역에서 `y`(페이지 좌표)나 그 아래
/// 들어가는 첫 띠로 옮긴 뒤 `floats`에 더한다. 배치는 부르는 쪽이 `layout_fitted`로 한 번만 한다.
pub(crate) fn place_float(
    tree: &mut BoxTree, id: BoxId, styled: &StyledTree, containing: Dimensions, y: f32, floats: &mut FloatContext,
);

// ---- intrinsic.rs ----
/// content 상자의 min-content, max-content 폭(CSS Sizing 3 §5.1). `min <= max`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ContentWidths { pub min: f32, pub max: f32 }

impl ContentWidths {
    /// `min(max(min, available), max)` (CSS 2.1 §10.3.5).
    pub(crate) fn fit(self, available: f32) -> f32;
}

/// `id`의 자기 `width`를 무시한 내용 폭. 배치를 하지 않고 생성된 트리만 읽으며 `Memo::widths`에 남긴다.
pub(crate) fn content_widths<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, cx: &Cx<M>) -> ContentWidths;

// ---- flex.rs ----
/// flex 컨테이너의 내용. `id`의 content x, y, 폭은 정해져 있다. `limits`는 content 높이다: 정해졌으면 `size`(한도를
/// 이미 적용한 값), 아니면 `None`과 최소·최대. `Given::height`가 있으면 `{ Some(그 값), 0, 무한대 }`,
/// `Pass::MeasureContent`면 `{ None, 0, 무한대 }`. `Place`에서만 아이템을 `layout_block`으로 놓고,
/// 절대 위치 자식의 정적 위치와 `static_align`을 남긴다.
pub(crate) fn layout_flex<M: TextMeasurer>(
    tree: &mut BoxTree, id: BoxId, limits: Limits, pass: Pass, cx: &Cx<M>,
) -> Content;

// ---- absolute.rs ----
/// 흐름 배치가 끝난 트리에서 `Level::Positioned` 상자를 문서 순서로 배치한다. 그때까지 그 상자의
/// `dimensions.content`는 `(정적 위치 x, y, 0, 0)`이다. `absolute` 안의 `absolute`도 여기서 만난다.
pub(crate) fn layout_absolutes<M: TextMeasurer>(tree: &mut BoxTree, cx: &Cx<M>);

/// `position: relative`의 이동량. 그 밖에는 `(0, 0)`. `left`가 `right`를, `top`이 `bottom`을 이긴다.
pub(crate) fn relative_offset(style: &ComputedStyle, cb_width: f32, cb_height: Option<f32>) -> (f32, f32);
```

약속:

1. **놓기(`Place`)는 상자마다 한 번이다.** 상자를 만들거나 `children`을 줄로 바꾸는 것은 `Place`뿐이고, 재는 것은 언제나 그보다 먼저다. 그래서 `margins::leading`, `takes_a_line`, `content_widths`, `inline_widths`가 읽는 하위 트리는 언제나 아직 놓이지 않은 것, 곧 생성된 그대로이고, 버려진 줄 상자가 아레나에 쌓이지 않는다. `layout_inline`은 `Place`일 때 자식이 이미 `LineBox`면 `debug_assert!`로 멈춘다(두 컴파일러의 디버그 빌드에서 동작, 측정).
2. **재는 것은 flex만 한다.** 내용의 **폭**은 `content_widths`만 쓴다(배치하지 않는다). 내용의 **높이**는 `measure`만 쓴다. `Measure` 중의 flex 컨테이너는 아이템의 크기만 구하고 놓지 않는다. `MeasureKey::cb_width`는 row에서도 column에서도 언제나 컨테이너의 content 폭(`dimensions.content.width`)이고, `Place`에서 `layout_block`에 넘기는 `containing`의 폭과 같다. flex가 아이템마다 하는 일은 다음이 전부다.

   | 컨테이너 | `measure`(많아야 한 번) | `Place`(한 번) |
   |---|---|---|
   | row | `Pass::Measure`로, 한도까지 적용한 최종 폭과 컨테이너의 정해진 높이에서. 아이템의 자기 높이와 한도가 기준선을 옮기기 때문이다. **`Place` 중이고** `nowrap`이고 교차 크기가 정해져 있고 늘리는 아이템일 때만 재지 않는다(기준선은 놓은 결과에서) | 같은 폭. 늘리는 아이템은 줄 높이를 `height`로, 아니면 `None` |
   | column | 늘거나 줄 것이 있으면 `Pass::MeasureContent`로, 없으면 `Pass::Measure`로(아래). 폭은 자기 `width`가 있으면 그것, 늘리고 `nowrap`이면 컨테이너 폭, 아니면 `fit`. 셋 다 한도를 적용한 뒤. 기준 크기와 자동 최소 크기가 이 값 하나를 같이 쓴다 | 같은 폭. `wrap`이고 늘리는 아이템만 줄의 폭으로. 높이는 아래 |

   - column이 `Pass::Measure`로 재는 때는 컨테이너의 높이가 정해지지 않았고 한도도 없으며(`limits`가 `{ None, 0, 무한대 }`) 아이템의 기준 크기가 자기 `height`(없으면 내용)일 때다. 늘거나 줄 것이 없어 최종 높이가 아이템을 혼자 놓았을 때의 높이와 같으므로, 자기 높이와 한도까지 적용해 재면 기준선도 맞다. `cb_height`는 두 `pass`에서 모두 `None`이다.
   - column이 최종 높이를 `height`로 넘기는 때는 다음 가운데 하나일 때다. 안의 백분율은 넘긴 높이를 정해진 것으로 본다(CSS Flexbox §9.8).
     - 컨테이너의 높이가 정해졌다.
     - 아이템의 기준 크기가 정해졌다: px `flex-basis`이거나, `flex-basis: auto`와 정해진 `height`.
     - 아이템이 이미지다.
     - 아이템이 flex 컨테이너이고, 최종 높이가 **아이템을 혼자 놓았을 때의 높이**(자기 `height`, 없으면 잰 높이를 자기 한도로 자른 것)와 다르다. 잰 높이와 비교하지 않는다: 자기 `height`가 있는 아이템이 내용 높이로 놓이면 잰 값과 같아서 놓치게 된다.

     그 밖에는 `None`으로 놓고, 놓은 뒤 `dimensions.content.height`에 최종 높이를 적는다. 안의 백분율 높이는 auto로 남는다.
   - `Measure` 중에는 정해진 교차 크기로 늘리는 아이템도 잰다. 재지 않으면 첫 기준선이 없어서 `inline-flex`가 든 줄의 높이가 잰 것과 놓은 것이 달라진다.
   - 줄바꿈하는 column에서 두 폭이 달라도 다시 재지 않는다. `fit` 폭은 내용이 한 줄에 다 들어가는 폭이거나 쓸 수 있는 폭 전부이므로, 더 넓혀도 줄 수가 줄지 않는다.
   - 컨테이너의 `min-height`와 `max-height`는 `layout_block`이 풀어 `limits`로 넘긴다(`min-height: 100%`와 가운데 맞춤, 줄이 늘어날 공간, 줄어들 공간이 모두 이것을 본다).
3. **비용.** 아이템 하나를 놓을 때 그 하위 트리를 많아야 한 번 재고, 한 번 재는 일은 하위 트리의 상자를 한 번씩만 지난다. 그러므로 잰 상자의 수는 (상자 수 × 깊이) 이하이고 놓은 수는 상자 수와 같다. `Memo::measured`는 이 상한에 필요하지 않고, 같은 조건일 때(거의 언제나) 한 번으로 줄여 줄 뿐이다. 열쇠에서 `pass`나 `cb_width`, `cb_height`를 빼면 틀린 값을 돌려준다. 폭까지 계산하는 비용 모형으로 확인했다(측정): 512겹에서 깊이마다 아이템 1·2·3개, 2갈래 11단계와 3갈래 7단계의 꽉 찬 트리, `wrap` column, 가운데 맞춘 column과 row의 교대에서 놓은 수는 모두 정확히 1이고, 잰 수는 메모 없이 최대 0.50 × 상자 수 × 깊이, 메모가 있으면 상자 수 이하다. 리뷰어의 독립된 원형도 같은 결과(최대 0.51)이고, 이 절의 규칙으로 무작위 페이지 3,000개를 배치해 Chrome과 비교하니 10개만 달랐다(리뷰의 측정. 위 규칙 가운데 `limits`, row의 `Measure`, 재는 중의 기준선, 최종 높이의 비교를 빼면 63개).
4. **float도 한 번 배치한다.** 부르는 쪽이 `layout_fitted`로 크기를 정한 뒤, 그 폭을 보고 어느 줄에 놓을지 고르고 `place_float`로 옮긴다. starfish-rs는 글자 옆의 float를 두 번 배치해 24겹에 20초가 넘는다(측정).
5. **상대 이동은 놓는 쪽이 한다.** `layout_block`은 `position: relative`를 적용하지 않는다. 자식을 제자리에 놓은 쪽(블록 반복, 줄, flex)이 마지막에 `translate(relative_offset(..))`를 부른다. float 문맥과 다음 형제는 옮기기 전의 자리를 본다.
6. **`Positioned` 상자는 흐름에서 배치하지 않는다.** 만난 쪽이 `Place`일 때 `dimensions`를 `content = (정적 위치, 0, 0)`으로 두고 넘어간다. 인라인 요소였으면 줄의 현재 위치, 블록이었으면 줄에 뭔가 있을 때 그 줄 아래의 왼쪽 끝, 없으면 줄의 위치다. flex 컨테이너의 자식이면 `justify-content`와 `align-self`가 정하는 점과 `static_align`이다: 가운데면 content 상자의 가운데와 0.5. `layout_absolutes`는 크기를 안 뒤 `x - 마진 상자 폭 * static_align[0]`에 놓는다.
7. **인라인의 조상은 DOM에서 찾는다.** 블록 때문에 쪼개진 인라인은 상자 트리에 남지 않으므로(PR #2), 낱말과 원자 상자의 인라인 조상은 `style.node()`에서 `container`의 요소까지 `parent`를 따라간다. 조상마다 줄 높이와 상대 이동의 누적을 한 번만 계산해 둔다.
8. **`containing.content.height`는 y 커서다.** `layout_block`과 `layout_fitted`는 상자의 마진 상자를 `containing.content.y + containing.content.height`에 놓는다. 컨테이닝 블록의 높이는 여기가 아니라 `Given::cb_height`로 넘긴다.
9. **`Given::width`를 주면 가로 마진은 지정값이고 `auto`는 0이다.** 남는 폭을 마진에 나누지 않는다. auto 마진을 나누는 것(flex, absolute)은 폭을 준 쪽이 한다.
10. **재는 동안 쓰인 `dimensions`는 임시값이다.** `layout_block`이 돌아온 직후 그 상자의 크기만 읽을 수 있고, 다음 `Measure`나 `Place`가 덮어쓴다. 위치는 뜻이 없다.
11. **재귀하는 함수에 `ComputedStyle`을 값으로 두지 않는다**(`style_of`가 돌려주는 `Cow`와 복제도). inline-block 509겹이 rustc 디버그 테스트의 2 MB 스택을 넘겼다(측정). 스타일을 읽는 일은 재귀하지 않는 함수로 떼어 낸다(`size_box`, `break_lines`처럼).
12. **빈 `<li>`도 한 줄을 차지한다:** 마커만 있는 줄이 생기고, `takes_a_line`도 그렇게 답한다.
13. **flex 컨테이너의 `<br>`은 옆의 글과 함께 익명 아이템 하나가 된다**(Chrome과 같다). 혼자 있는 `<br>`도 아이템이다.

같이 쓰는 함수(BASE가 만들었다):

| 함수 | 하는 일 |
|---|---|
| `sizes::edges(style, cb_width)` | 패딩, 테두리, 마진을 px로 푼 `Dimensions`. auto 마진과 `content`는 0 |
| `absolute::move_relative(tree, id, cb_width, cb_height, styled)` | 약속 5의 이동. `Place`에서만, 상자를 제자리에 놓은 뒤 마지막에 |
| `absolute::set_static_position(tree, id, x, y)` | 약속 6의 정적 위치를 남긴다. `Place`에서만 |
| `float::place_out_of_flow(tree, id, cb, y, given, floats, cx)` | `Float`를 배치해 자리를 주거나 `Positioned`의 정적 위치를 왼쪽 끝에 남긴다. `y`는 `cb`의 content 위 변부터 |

`FloatContext`는 위 변의 마진이 아직 열려 있어 다음 마진과 함께 움직일 float들(`Adjoining`)도 기억한다. `block.rs`와 `margins.rs`만 쓴다. FIT와 FLEX는 상자마다 `FloatContext::default()`를 넘기면 되고 이것을 알 필요가 없다.

임시 본문(BASE): `layout_inline`은 M1의 줄 나누기에 원자 상자를 낱말처럼 끼우고(아래 변을 기준선에) `Float`는 배치해 지금 줄의 `y`에 놓는다. `inline_widths`와 `content_widths`는 `(0, f32::INFINITY)`(그러면 `fit`이 `1a56606`처럼 가득 채운다). `layout_flex`는 자식을 위에서 아래로 쌓고, `layout_absolutes`는 정적 위치에 `layout_fitted`를 부르고, `replaced_size`는 고유 크기를 돌려준다. `panic!`이나 `todo!()`를 남기지 않는다. `sizes.rs`, `float.rs`, `own_context`, `measure`는 임시가 아니라 완성본이다.

### 3.5 `starfish_raster`, `starfish_font`

```rust
/// 모서리가 둥근 사각형. 반지름은 TL, TR, BR, BL 순서이고 가로 `rx`, 세로 `ry`가 따로다.
/// 한 변의 두 반지름 합이 변보다 길면 넷을 같은 비율로 줄인다(CSS Backgrounds 3 §5.5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundRect { pub x: f32, pub y: f32, pub width: f32, pub height: f32, pub rx: [f32; 4], pub ry: [f32; 4] }

/// 8비트 coverage. `coverage.len() == width * height`, 왼쪽 위가 페이지의 `(x, y)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mask { pub x: i32, pub y: i32, pub width: usize, pub height: usize, pub coverage: Vec<u8> }

impl Mask {
    /// `shape`에서 `hole`을 뺀 영역. 픽셀 값은 넓이를 255로 반올림한 것이다. 마스크는 `shape`를 `clip`(왼쪽, 위,
    /// 오른쪽, 아래)으로 자른 영역이고, 비면 `None`. 유한하지 않은 값이나 0 이하의 크기도 `None`.
    pub fn new(shape: &RoundRect, hole: Option<&RoundRect>, clip: [i32; 4]) -> Option<Mask>;
    /// 상자 그림자. `shape`는 옮기고 spread만큼 키운 상자, `blur`는 CSS 값(px), `clip`은 `Pixmap::clip()`.
    /// `border_box`가 완전히 덮는 픽셀은 0. 마스크는 흐림이 닿는 만큼 `clip`보다 크다.
    pub fn shadow(shape: &RoundRect, blur: f32, border_box: &RoundRect, clip: [i32; 4]) -> Option<Mask>;
    /// 구멍 없는 `new`와 같되, 반지름을 `new`의 `hole`처럼 줄이지 않는다. 테두리 안쪽을 채우는 배경에 쓴다(FX).
    pub fn inside(shape: &RoundRect, clip: [i32; 4]) -> Option<Mask>;
}

/// 디코드한 이미지와, 줄여 그릴 때 쓰는 절반 크기들(1 × 1까지). straight RGBA8.
#[derive(Debug, Clone)]
pub struct Image { levels: Vec<(u32, u32, Vec<u8>)> }

impl Image {
    /// 크기가 0이거나 `rgba.len() != width * height * 4`면 `None`.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Option<Image>;
    pub fn width(&self) -> u32;
    pub fn height(&self) -> u32;
}

/// 그라디언트의 한 점. `at`은 선 위의 비율이고 앞의 것보다 작지 않다. 색은 straight RGBA.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop { pub at: f32, pub color: [u8; 4] }

impl Pixmap {
    /// 왼쪽 위가 페이지의 `(x, y)`인 투명한 버퍼. 그리는 메서드는 M1 것까지 모두 **페이지 좌표**를 받아 `clip()`으로 자른다.
    /// `Pixmap::new(w, h)`는 `(0, 0)`에서 시작한다. `pixel`과 `data`는 버퍼 좌표 그대로다.
    pub fn new_at(x: i32, y: i32, width: u32, height: u32) -> Option<Pixmap>;
    /// 그릴 수 있는 영역(왼쪽, 위, 오른쪽, 아래). M2에서는 버퍼 전체다.
    pub fn clip(&self) -> [i32; 4];
    /// 마스크를 `color`로 src-over. coverage 255인 픽셀은 `fill_rect`와, 나머지는 `blit_coverage`와 같은 식.
    pub fn fill_mask(&mut self, mask: &Mask, color: [u8; 4]);
    /// `from`에서 `to`로 가는 선형 그라디언트를 `mask` 안에 칠한다. 색은 픽셀 중심에서, 미리 곱한 값으로 섞는다.
    pub fn fill_gradient(&mut self, mask: &Mask, from: (f32, f32), to: (f32, f32), stops: &[Stop]);
    /// `dest`(x, y, 폭, 높이)의 변을 반올림한 사각형에 이미지를 늘려 src-over. 크기가 같으면 그대로, 다르면 bilinear.
    pub fn draw_image(&mut self, image: &Image, dest: (f32, f32, f32, f32));
    /// `layer`를 그것이 시작하는 자리에 `opacity`(0~1)로 src-over.
    pub fn composite(&mut self, layer: &Pixmap, opacity: f32);
}
```

수식(차이 열은 따로 적지 않으면 측정):

| 연산 | 식 | starfish-rs와의 차이 |
|---|---|---|
| 둥근 모서리 | 모서리마다 κ = 0.5522848의 3차 곡선을 선분으로 평탄화하고 넓이를 부호 있는 누적으로 구한다(`crates/glyph`의 방법). `1a56606`의 `append_rounded_rect`와 같은 점 | 곡선 위 픽셀에서만 채널 차 최대 30(6.1절) |
| 그라디언트 | `t = 0.5 + ((p - 중심) · 방향) / 길이`, 양쪽 색을 **미리 곱한** `f32`로 섞고 `c + dst * (1 - a)`를 반올림 | ≤ 2. 곱하지 않고 섞으면 46까지 벌어진다 |
| 레이어 합성 | `round(c * o + dst * (1 - a * o / 255))` (`c`, `a`는 레이어의 미리 곱한 값) | 1,200개 중 3개가 1 |
| 그림자 | `Mask::shadow` → `fill_mask`: coverage 마스크 → 상자 흐림 3번(반지름 `min(round(blur / 2), 128)`: Chrome에서 256px보다 큰 blur는 256px과 같아 보인다) → 상자가 완전히 덮는 픽셀을 비움. 오늘 `raster.rs:1581-1632, 1706-1850`. 마스크는 `clip`보다 사방으로 반지름의 3배 넓다(`shadow`가 스스로 넓힌다) | 각진 상자는 0. 둥근 상자는 모서리 픽셀만(6.1절). 페이지의 변에 걸린 흐린 그림자는 일부러 다르다: starfish-rs는 흐리기 전에 마스크를 페이지로 잘라 Chrome과 최대 81 다르고, 넓히면 8이다(`shadedge`) |
| 이미지 | 오늘 `raster.rs:2699-2829, 4176-4199`와 `image_store.rs:29-51`: 목적지가 원본의 절반 이하이면 절반 크기에서 시작해 bilinear | 0 (추정, 같은 식) |
| 좁은 사각형 | `fill_rect`의 변을 `round()` 대신 `floor(v + 0.5)`로, `x + w <= 0`이나 `y + h <= 0`이면 그리지 않음 | 일부러 다르다. Chrome과 44가지 조합이 모두 같아진다(지금은 `x = -0.4, w = 0.3`과 `x = -0.5, w = 0.9`가 다름. 식을 `f32`로 계산해 대조함, 측정) |

```rust
pub use starfish_ttf::PathSeg;

/// 글자 크기의 상한(px). 더 큰 글자는 이 크기로 그린다.
pub const MAX_FONT_PX: f32 = 4096.0;

impl FontDb {
    /// 글꼴 단위의 윤곽과 `size / units_per_em`. 윤곽이 없으면 `None`. 밑줄이 글자를 피하는 데 쓴다.
    pub fn glyph_outline(&self, face: FaceId, glyph_id: u16, size: f32) -> Option<(Vec<PathSeg>, f32)>;
}
```

### 3.6 `starfish_paint`

```rust
/// 모서리 반지름 TL, TR, BR, BL(px): 가로 `x`, 세로 `y`. 변보다 길면 명령을 내는 쪽이 `RoundRect`와 같은 식으로
/// 미리 줄인다: starfish-rs의 디스플레이 덤프에 줄인 값이 있다.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Corners { pub x: [f32; 4], pub y: [f32; 4] }

impl Corners {
    /// 모서리마다 두 반지름 중 하나라도 0 이하면 각진 모서리다. 넷 다 그런가.
    pub fn is_square(&self) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageId(u32);

/// 페이지의 이미지. 디코드는 engine이 하고 paint는 픽셀만 안다.
#[derive(Debug, Default)]
pub struct ImageStore { images: Vec<Image>, of_node: Vec<Option<ImageId>> }

impl ImageStore {
    pub fn new() -> ImageStore;
    pub fn add(&mut self, image: Image) -> ImageId;
    /// `<img>` 요소 `node`가 `id`를 보인다. 같은 이미지를 여러 요소가 쓸 수 있다.
    pub fn assign(&mut self, node: NodeId, id: ImageId);
    pub fn of_node(&self, node: NodeId) -> Option<ImageId>;
    pub fn get(&self, id: ImageId) -> &Image;
    /// 레이아웃에 줄 고유 크기.
    pub fn sizes(&self) -> ImageSizes;
}

#[derive(Debug, Clone, PartialEq)]
pub enum PaintCmd {
    FillRect { rect: Rect, color: Rgba },                                                                    // M1
    GlyphRun { origin: (f32, f32), text: String, font_size: f32, weight: FontWeight, color: Rgba, ascent: f32 },  // M1
    /// 둥근 사각형(각지면 `FillRect`를 쓴다).
    FillRound { rect: Rect, corners: Corners, color: Rgba },
    /// `outer`에서 `inner`를 뺀 고리: 둥근 테두리, `circle` 마커. `inner`가 비면 구멍이 없다.
    FillRing { outer: Rect, outer_corners: Corners, inner: Rect, inner_corners: Corners, color: Rgba },
    Gradient { rect: Rect, corners: Corners, gradient: LinearGradient },
    /// `rect`는 테두리 상자. 상자가 덮는 곳에는 그리지 않는다.
    Shadow { rect: Rect, corners: Corners, color: Rgba, blur: f32, spread: f32, offset: (f32, f32) },
    Image { dest: Rect, image: ImageId },
    /// 여기부터 짝이 맞는 `PopLayer`까지를 한 장으로 그려 `opacity`로 합성한다.
    PushLayer { opacity: f32 },
    PopLayer,
}

/// M1의 인자에 `images`가 더해졌다. 세 함수 모두 `fonts` 바로 뒤다.
pub fn build_display_list(
    tree: &BoxTree, doc: &Document, styled: &StyledTree, fonts: &FontDb, images: &ImageStore, canvas: (f32, f32),
) -> Vec<PaintCmd>;
pub fn rasterize(cmds: &[PaintCmd], width: u32, height: u32, fonts: &FontDb, images: &ImageStore) -> Pixmap;
pub fn paint(
    tree: &BoxTree, doc: &Document, styled: &StyledTree, fonts: &FontDb, images: &ImageStore, width: u32, height: u32,
) -> Pixmap;
```

**그리는 순서**(`crates/paint/src/order.rs`, 오늘 `order.rs`에서 `z-index`·`overflow`를 뺀 것. CSS 2.1 부록 E):

1. 쌓임 맥락 = 루트, `opacity < 1`인 상자, `position: fixed`. 상자 자신 → 흐름 안의 블록(배경·테두리) → float(각각 통째로) → 인라인(글자, `InlineBlock`·`Image`·flex 아이템은 각각 통째로) → 그 안의 `relative`·`absolute`와 쌓임 맥락을 문서 순서로.
2. `relative`·`absolute` 상자는 1의 처음 네 단계를 통째로 그리되, 그 안의 위치 지정된 상자는 바깥 맥락의 목록에 문서 순서로 들어간다.
3. `opacity < 1`인 맥락은 전부 `PushLayer`/`PopLayer`로 감싼다. 루트의 `opacity`는 캔버스 배경도 감싼다. 투명한 **인라인** 요소는 상자가 없으므로 줄의 자식마다 처리한다: 인라인 조상들의 `opacity`를 곱한 값을 낱말과 장식에는 색의 알파에 곱하고, `InlineBlock`과 `Image`는 그 값의 `PushLayer`로 감싼다. (Chrome은 반투명, starfish-rs는 불투명으로 그린다. 측정.)
4. `AnonymousBlock`과 `LineBox`는 아무것도 그리지 않는다(부모의 스타일이 보일 뿐이다).

**상자 하나**: 그림자 → 배경 → 테두리. 배경은 색, 그 위에 그라디언트. 둥근 상자의 테두리는 `FillRing` 하나이고 안쪽 반지름은 가로·세로 테두리 폭을 뺀 것이다. 불투명한 테두리가 있는 둥근 상자의 배경은 안쪽(패딩 상자)에만 칠한다. 각진 상자는 M1 그대로다. 캔버스 배경은 색이나 그라디언트가 있는 첫 요소(루트, 아니면 `body`)에서 온다.

**글자**: 밑줄과 윗줄 → `GlyphRun` → 가운뎃줄. `t = max(1, font_size / 10)`(장식을 만든 상자의 크기), 높이 `max(1, floor(t))`, 위치는 줄 위쪽(content.y)에서 밑줄 `ascent + max(1, ceil(t / 2))`, 윗줄 `-floor(t)`, 가운뎃줄 `2 * ascent / 3 - t / 2`(`ascent`는 가운뎃줄만 장식을 만든 상자의 크기로 구한 것). 줄 위쪽과 이 거리를 **따로** `floor(v + 0.5)`로 반올림해 더한다(Chrome과 같다. starfish-rs는 합을 반올림해 가운뎃줄이 1px 다를 수 있다). 밑줄·윗줄은 글자 윤곽과 만나는 곳을 좌우 `min(t, 13)`씩 비운다(오늘 `decoration.rs`). `/`, `\`, `_`, 한글과 한자 등 CJK 글자, 일부 기호(`†`, `●`, 그림 문자 등)에서는 비우지 않는다. 밑줄과 윗줄의 규칙이 같다(Chrome 159에서 U+1FFFF까지 모두, 그 뒤는 표본으로 측정. starfish-rs는 CJK만 뺀다).

**마커**: `Disc`는 `FillRound`, `Circle`은 1px `FillRing`, `Square`는 `FillRect`. 위치는 `x = round(content.x)`, `y = round(content.y + floor(3 * (round(ascent) - offset) / 2))`. `Decimal`은 `GlyphRun`이고 오른쪽에 공백 하나를 둔다.

**이미지**: `Image` 상자는 배경·테두리를 그린 뒤 content 상자에 `Image` 명령. 깨진 이미지는 content 상자가 비지 않았을 때만 안쪽에 1px `#808080` 테두리.

**래스터**: 레이어는 `Pixmap::new_at`으로 그 안에서 그려지는 영역을 페이지로 자른 만큼만 만든다. 좌표는 페이지 것 그대로다. 살아 있는 레이어의 합이 256 MiB를, 또는 한 페이지의 칠하기 예산(1.2절)을 넘으면 그 레이어는 만들지 않고 바로 그린다(투명도가 빠진다. `shortcut:` 주석). `opacity: 0`은 통째로 건너뛴다.

**각도 → 방향**: `sin`, `cos`는 두 빌드에서 마지막 비트가 달라 쓸 수 없다(toolchain.md 3.4). `paint`가 도를 90°의 배수와 나머지로 나눠 `f64` 다항식(`+ - *`만)으로 구한다. 11차·12차 테일러로 오차가 3e-8 이하이고 두 빌드의 비트가 같다(측정). 모서리 방향은 `sqrt`만 쓴다.

### 3.7 `starfish_inflate`, `starfish_png`, `starfish_jpeg`

```rust
/// 왜 멈췄는가. 어느 경우든 `data`는 그때까지 푼 것이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// 마지막 블록까지 읽었다.
    Done,
    /// `limit` 바이트를 채웠다.
    Full,
    /// 입력이 중간에 끝났다.
    Truncated,
    /// RFC 1951에 어긋난다.
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inflated {
    pub data: Vec<u8>,
    /// 읽은 입력 바이트 수(마지막 바이트의 남은 비트는 버린다).
    pub used: usize,
    pub end: End,
}

/// raw DEFLATE(RFC 1951) → 바이트. `limit`보다 많이 만들지 않는다. 처음부터 `limit`만큼 할당하지 않는다.
pub fn inflate(input: &[u8], limit: usize) -> Inflated;
```

```rust
/// straight RGBA8, 행 우선. `rgba.len() == width * height * 4`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image { pub width: u32, pub height: u32, pub rgba: Vec<u8> }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// 서명이 PNG가 아니다.
    NotPng,
    /// `IHDR`이나 `PLTE`가 없거나 깨졌거나 사양에 없는 조합이다.
    BadHeader,
    /// `width * height > max_pixels`.
    TooLarge,
    /// 한 행도 풀지 못했다.
    NoPixels,
}

/// 색 유형 0·2·3·4·6, 비트 깊이 1~16, `tRNS`, Adam7. 중간에 끊긴 파일은 풀린 행까지 그리고 나머지는 투명하다.
/// 어떤 입력에도 panic 하지 않는다.
pub fn decode_rgba8(data: &[u8], max_pixels: u64) -> Result<Image, DecodeError>;

/// IHDR만 읽어 폭과 높이. 없거나 0이면 `None`. 디코드 전에 한 페이지의 픽셀 수를 세는 데 쓴다.
pub fn dimensions(data: &[u8]) -> Option<(u32, u32)>;
```

```rust
/// `starfish_png::Image`와 같은 모양(두 크레이트는 서로 모른다). 알파는 255이고, 파일이 끊겨서 없는 부분만 0(투명).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image { pub width: u32, pub height: u32, pub rgba: Vec<u8> }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// `FF D8`로 시작하지 않는다.
    NotJpeg,
    /// 프레임이나 표가 깨졌다.
    BadHeader,
    /// 산술 부호화, 무손실, 12비트, 계층형.
    Unsupported,
    /// `width * height > max_pixels`.
    TooLarge,
    /// 스캔이 하나도 없거나 온전한 행이 하나도 없다.
    NoPixels,
}

/// baseline·extended(허프만, 8비트)와 progressive. 1·3·4 성분, 표본화 비율 1~4, 재시작 표식, Adobe `APP14`.
/// 스캔이 중간에 끊기면 그때까지의 계수로 그린다. 어떤 입력에도 panic 하지 않는다.
pub fn decode_rgba8(data: &[u8], max_pixels: u64) -> Result<Image, DecodeError>;

/// 프레임 머리말만 읽어 폭과 높이. 없거나 0이면 `None`. 디코드 전에 한 페이지의 픽셀 수를 세는 데 쓴다.
pub fn dimensions(data: &[u8]) -> Option<(u32, u32)>;
```

- 끊기거나 깨진 파일: Chrome처럼 풀린 데까지 보인다(starfish-rs는 PNG를 통째로 버린다, 측정). 머리말이 깨졌거나 한 줄도 못 풀었을 때만 `Err`다. PNG에서 CRC가 틀린 `IDAT`는 거기서 끝난 것으로 본다.
- 끊긴 JPEG에서 없는 부분은 Chrome과 PNG 디코더처럼 투명하다(알파 0). 모든 성분의 (progressive는 첫 DC 스캔의) MCU 행이 온전한 데까지가 있는 부분이고, 다음 MCU 행이 있어야 거를 수 있는 끝의 행은 뺀다. 한 행도 없으면 `NoPixels`다. 측정: Chrome은 파일이 `EOI` 없이 끝날 때만 투명하게 두고, 표식이 일찍 나와서 끊긴 스캔의 나머지는 회색에 알파 255다.
- PNG는 이미지가 다 풀렸는지를 `end`가 아니라 `data.len()`으로 판단한다: `limit`을 채운 뒤의 입력이 끊기거나 깨져도 `Truncated`나 `Invalid`다. `Full` 뒤의 `used`는 아무것도 뜻하지 않는다. Adler-32의 자리로는 `Done`일 때만 쓴다.
- PNG 16비트는 `(v * 255 + 32895) >> 16`으로 8비트로. 색 정보(`gAMA`, `iCCP`)와 EXIF 방향은 무시한다.
- JPEG의 수: 정수 IDCT(CONST_BITS 13), 삼각 필터 업샘플링, BT.601 정수 변환. Chrome과 PIL은 같은 픽셀을 내므로(측정) 그것을 목표로 한다. starfish-rs는 그것과 최대 3 다르다. 명세(ITU T.81)로 쓰되, 픽셀과 깨진 데이터의 처리는 libjpeg-turbo 2.1.5의 코드를 따라 Rust로 고쳐 썼다. 따른 파일은 `NOTICE`와 코드의 주석에, IJG의 조건은 `crates/jpeg/README.ijg`에 있다.

### 3.8 `starfish_engine`, `starfish_cli`

```rust
use std::path::Path;

/// 이미지 하나의 한도: 파일 바이트와 픽셀 수.
pub const MAX_IMAGE_FILE: u64 = 64 * 1024 * 1024;
pub const MAX_IMAGE_PIXELS: u64 = 40_000_000;
/// 한 페이지의 한도: 읽은 바이트의 합과, 디코드를 시도한 픽셀 수의 합. **실패한 이미지도 센다.**
pub const MAX_PAGE_FILES: u64 = 256 * 1024 * 1024;
pub const MAX_PAGE_PIXELS: u64 = 100_000_000;

/// 문서의 `<img src>`를 문서 순서로 읽어 디코드한다. 같은 `src`는 한 번만. 실패한 것은 깨진 이미지로 남는다.
/// `base`는 상대 경로의 기준 폴더이고, `None`이면 아무것도 읽지 않는다.
pub fn load_images(doc: &Document, base: Option<&Path>) -> ImageStore;

/// M1의 인자에 `base`가 더해졌다(`dump`도).
pub fn render(html: &str, css: Option<&str>, viewport_width: f32, base: Option<&Path>, fonts: &FontDb) -> Pixmap;
pub fn dump(
    stage: DumpStage, html: &str, css: Option<&str>, viewport_width: f32, base: Option<&Path>, fonts: &FontDb,
) -> String;
```

- 형식은 확장자가 아니라 첫 바이트로 안다(`89 50 4E 47`, `FF D8`). 실패는 조용하다: 깨진 이미지가 되고 오류를 내지 않는다.
- 읽는 순서: `std::fs::metadata`로 **보통 파일**인지와 크기 → `File::open(..).take(MAX_IMAGE_FILE + 1)`로 읽기 → 넘으면 버리기. 앞의 것은 `/dev/zero`와 FIFO를, 뒤의 것은 보통 파일이고 길이가 0이라면서 끝나지 않는 `/proc/self/pagemap`을 막는다(두 빌드에서 넷 다 거절, 측정). 확인한 뒤 열기 전에 파일이 FIFO로 바뀌면 열기가 끝없이 기다리므로 `O_NONBLOCK`으로 열고, 보통 파일인지와 길이는 **연 파일의 `metadata()`**로 다시 본다. 장치는 여는 것만으로 일이 생길 수 있어 열기 전의 확인도 남긴다.
- 디코드 순서: `dimensions`로 픽셀 수를 알아내 페이지의 합에 **먼저 더하고** 디코드한다. 깨진 이미지가 디코드하는 척 시간과 메모리만 쓰는 일도 한도에 든다. 읽은 바이트도 실패와 상관없이 센다.
- `cli`는 `Path::new(&input).parent()`를 `base`로 넘긴다. 사용법은 그대로다. `viewport`는 `engine`이 `Viewport::from_width`로 만든다.

## 4. 작업 패키지

### 4.1 규칙

PLAN.md 4.1절의 2~7을 그대로 쓴다. 브랜치는 `m2/<id>`, PR 하나씩. 공통 완료 기준도 같다: `cargo test --workspace`, `tool/rattle.sh test <크레이트>`, `tool/check-dialect.sh`, `tool/diff-builds.sh`, 데모 골든과 차이 0. 아래의 "확인"은 거기에 더하는 것이다. `G`는 `tool/gate-m2.sh`(TOOL이 만든다): `G e2m3`은 rustc 빌드로 그 페이지를 그려 6.1절의 조건으로 골든과 비교하고, 디스플레이 덤프를 벡터와 `diff`한다. `G <이름>`은 `tests/fixtures/m2/<이름>.html`에 같은 일을 한다. 어느 패키지가 어느 페이지를 처음 통과시키는지는 6.2절의 표에 있고, 그 뒤의 패키지는 통과한 페이지를 깨뜨리지 않는다.

**공유 스타일 속성은 STYLE이 처음에 전부 더한다.** `ComputedStyle`의 필드, 초기값, 상속, 덤프는 STYLE이 끝내고 그 뒤로 `computed.rs`는 아무도 고치지 않는다. 그리기 속성의 **파싱**만 EFFECTS가 나중에 채운다.

### 4.2 패키지

줄 수는 코드 + 테스트의 추정이다. 테스트 이름은 `1a56606`의 것이다.

#### 웨이브 1

**STYLE** (약 1,000줄) — 스타일의 새 필드 전부, 배치·글자·크기 속성과 `opacity`의 파싱
- 소유: `crates/style/src/{computed,properties,lib,cascade,ua}.rs`, `crates/style/src/effects.rs`(틀만), `crates/style/tests/m2.rs`; 컴파일을 위해 `crates/layout/src/boxtree.rs`(`Display`의 새 두 값을 `BlockContainer`와 `InlineBox`로 잇는 갈래만), `crates/engine/src/dump.rs`(새 필드 출력)
- 의존: PR #12
- 내용: 3.2절. `cascade.rs`에는 `effects::finish` 호출과 `decorations` 계산만, `ua.rs`에는 `ul`·`ol`의 `list-style-type`만 더한다. `background`, `background-color`, `background-image`, `border-radius`, `box-shadow`는 `effects::apply`로 넘기고, 틀은 M1의 배경색 처리만 옮겨 담는다. 잘못된 값이 하나라도 있으면 선언 전체를 버린다(M1의 규칙. `1a56606`은 관대하다). 음수 `flex-grow`·`flex-shrink`·`gap`·`flex-basis`와 음수 최소·최대는 무효
- 테스트 25: `text_decoration_underline`, `text_decoration_line_combines`, `text_decoration_none`, `text_decoration_shorthand_ignores_color_style`, `list_style_type_values`, `list_style_shorthand_type`, `ua_list_style_defaults`, `list_style_inherits_to_li`, `text_decoration_not_inherited`, `position_values`, `position_bogus_stays_static`, `float_values`, `clear_both`, `offset_lengths_incl_negative_and_percent`, `positioning_not_inherited`, `display_flex_and_inline_flex`, `flex_direction_and_bogus_default`, `flex_wrap_wrap_and_wrap_reverse_deferred`, `justify_content_values`, `align_items_and_self`, `flex_longhands`, `flex_shorthand_forms`, `gap_shorthand_and_longhands`, `flex_props_not_inherited`, `opacity_clamps`. 새로: 크기 한도의 값, `decorations`의 전파와 끊김, `inf`와 `1e999px`
- 확인: `cargo test -p starfish_style`; 데모의 디스플레이 덤프가 그대로

**RASTER** (약 850줄) — 마스크, 그라디언트, 이미지, 레이어 합성, 좁은 사각형
- 소유: `crates/raster/**`
- 의존: 없음
- 내용: 3.5절의 `Mask`, `Image`, `Pixmap` 메서드와 `fill_rect`의 고침. M1의 `fill_rect`와 `blit_coverage`도 버퍼의 시작점과 `clip()`을 따르게 한다. `crates/paint`의 `round_half_up`은 그대로 둔다(글리프가 쓴다)
- 테스트 3: `blit_downscale_samples_correct_color`, `rounded_rect_corner_is_transparent_through`, `box_blur_spreads_alpha`. 새로: `new_at` 버퍼에 그려 합친 것이 바로 그린 것과 같음, 정수 좌표의 각진 마스크가 `fill_rect`와 같음, 반지름 축소, 고리의 넓이, `x`·`w` 44가지 조합의 표, 유한하지 않은 값, 페이지 밖, 반투명 그라디언트가 미리 곱해 섞임, 레이어 합성식의 표
- 확인: `cargo test -p starfish_raster`; `tool/rattle.sh test raster`

**TOOL** (약 700줄, 대부분 페이지와 스크립트) — 기준과 비교 도구
- 소유: `tool/**`, `tests/{fixtures,golden,vectors}/**`, `docs/examples/**`
- 의존: 없음
- 내용: `ref-golden.sh`, `gate-m2.sh`(페이지마다 6.1절의 조건을 표로), `chrome-diff.sh`(6.2절. `--write`로 Chrome 기준 골든을 만듦), `gen-images.py`(6.3절), `refdump.rs`에 페이지 하나의 디스플레이 덤프와 이미지 읽기(2.2절의 형식), `pngdiff.py --far D --max-far-pixels N`(채널 차가 D를 넘는 픽셀이 N개 이하), `diff-builds.sh`가 `docs/examples`와 `tests/fixtures/m2`도 돌게. `check-dialect.sh`는 고칠 것이 없다
- 확인: `tool/ref-golden.sh`가 2.2절의 md5를 냄; `bash -n tool/*.sh`; `pngdiff.py`의 새 옵션이 통과와 실패를 모두 보임

#### 웨이브 2

**BASE** (약 1,000줄) — 레이아웃의 뼈대. 임계 경로의 두 번째
- 소유: `crates/layout/**`; 호출부를 맞추기 위해 `crates/paint/src/{lib,display}.rs`, `crates/engine/src/{lib,dump}.rs`
- 의존: STYLE
- 내용: 3.3절과 3.4절. 상자 생성(`Level`, `InlineBlock`, `Image`, 마커, flex 자식의 블록화와 익명 아이템, 블록 사이 공백), `ImageSizes`, `Viewport`, `Cx`, `Given`과 `Pass`, `sizes.rs`(폭·높이·한도를 푸는 한 곳), `own_context`, `translate`, `relative_offset`, 완전한 `FloatContext`와 `place_float`, 블록 반복에서 float를 배치하고 놓기, 나머지는 임시 본문. 스켈레톤을 먼저 병합해 웨이브 3이 시작하게 한다
  - `layout_block`이 `Image`도 받는다: `replaced_size`로 크기를 정하고 가로 auto 마진은 폭이 정해진 블록과 똑같이 나눈다(`display: block; margin: 0 auto`)
  - 폭이 한도에 걸리면 한도의 값을 지정된 폭으로 보고 마진을 다시 푼다(CSS 2.1 §10.4). 그래야 `max-width`와 `margin: auto`가 가운데로 간다
  - `Float`·`Positioned`는 앞뒤에 인라인 형제가 있으면 그 인라인 묶음에 들고, 블록 사이에 있으면 블록의 자식으로 남는다
  - 마커는 첫 줄이 될 곳에 넣는다: 자식이 모두 인라인이면 맨 앞, 아니면 첫 블록이 보통 블록(`Display::Block`, 목록 항목이 아님)인 동안 그 안으로. 그런 곳이 없으면 넣지 않는다(오늘 `boxtree.rs:1010-1048`). 번호는 `<ol start>`와 `<li value>`를 따른다
  - `src`가 없는 `<img>`는 상자가 없다. `<br>`은 지금처럼 자식 없는 `InlineBox`다
- 테스트 1: `relative_shifts_paint_only_sibling_reserved`. 새로: `Level`의 표(`display` × `float` × `position`), 익명 블록과 float의 묶임, `Limits`의 표(`box-sizing` × 최소 × 최대 × 백분율과 기준 없음), 재기만 하면 트리가 그대로임, `FloatContext`의 띠, `clear`가 있는 float, `page_height()`가 넘친 글과 absolute는 세고 `fixed`와 화면 왼쪽 밖의 absolute는 세지 않음
- 확인: `cargo test --workspace`(M1의 레이아웃 테스트는 호출만 바뀐다); 데모 골든 차이 0

**ATTR** (약 800줄) — `style=`, 표현 속성, UA 여백, 형제 공유
- 소유: `crates/style/src/{lib,cascade,matching,ua,hints}.rs`, `crates/style/tests/attributes.rs`, `crates/css/src/{lib,parser,color}.rs`
- 의존: STYLE, TOOL(게이트)
- 내용: 3.1절과 3.2절 끝. 표현 속성: `img`의 `width`·`height`·`border`·`hspace`·`vspace`·`align`(left, right → float), `body`의 `bgcolor`·`text`, `div`·`p`·`h1`~`h6`의 `align`, `font`의 `color`·`size`·`face`, `ul`·`ol`·`li`의 `type`. `width`와 `height`는 HTML의 "치수 읽기"(`100`, `100px`, `50%`; `inf`와 음수는 무시). UA: `blockquote, figure { margin: 1em 40px }`, `dl, pre { margin: 1em 0 }`(+`listing`, `xmp`, `plaintext`), `dd { margin-left: 40px }`, `hr { margin: .5em auto; border: 1px solid gray }`, `u, ins`와 `s, strike, del`의 선, 목록 안 목록의 여백 0과 `circle`·`square`. `pre`의 공백 보존은 하지 않는다
- 새 테스트: cascade 순서 여섯 단계, `!important`와 `style=`, 값 끼워 넣기 시도, 형제가 `style`이나 `width`만 다를 때 스타일이 섞이지 않음, 요소 1만 개에 서로 다른 `style=`를 0.5초 안에
- 확인: `cargo test -p starfish_style -p starfish_css`; `G quote`; `dimensions_match_viewport_and_height`(`<body style='x'>`)가 그대로 통과

**INFLATE** (약 450줄) — RFC 1951
- 소유: `crates/inflate/**`
- 의존: TOOL(벡터)
- 내용: 3.7절. 정규 허프만 표(길이 15까지), 겹치는 복사, 과잉·부족 부호표의 거부(거리 부호 하나짜리는 허용)
- 새 테스트: 세 가지 블록, `zlib`의 압축 수준 0·1·6·9로 만든 벡터, 모든 위치에서 자른 입력, 한 비트씩 뒤집은 입력, `limit` 경계, 1 GB로 부푸는 1 MB 입력이 `limit`에서 멈춤
- 확인: `cargo test -p starfish_inflate`; `tool/rattle.sh test inflate`

#### 웨이브 3

**INLINE** (약 1,000줄) — 줄 배치
- 소유: `crates/layout/src/{inline,replaced}.rs`, `crates/layout/tests/{inline,images}.rs`
- 의존: BASE, ATTR(`width=`)
- 내용
  - 원자 상자(`InlineBlock`, `Image`), float를 피하는 띠, 줄 중간의 float(먼저 배치하고, 지금 줄의 남은 폭에 들어가면 이 줄, 아니면 다음 줄), 마커의 위치, `trail`, 인라인 `relative`. `Pass::Measure`에서는 상자를 만들지 않는다
  - **약속 11을 지킨다.** `layout_inline`은 inline-block과 float를 거쳐 재귀한다. 낱말의 스타일을 읽고 줄을 나누는 일은 `layout_fitted`를 부르지 않는 함수에 둔다. `deep_boxes_of_each_kind`(rustc 디버그)가 잡는다
  - `<br>`은 줄을 끝낸다. 줄에 `<br>`만 있어도 한 줄이다. `inline_widths`도 거기서 끊는다
  - **줄 높이에는 낱말의 인라인 조상이 모두 들어간다**(약속 7). 내용 없는 인라인도 줄에 다른 것이 있으면 들어간다: 수집할 때 `InlineBox`마다 폭 0의 여는 항목을 넣어 앞줄에 남긴다(Chrome. 없으면 다음 줄). 여는 항목뿐이면 줄이 아니다. 여는 항목은 접힌 공백의 앞인지 뒤인지를 기억한다: `a <b> b</b>`의 공백은 `<b>` 앞에, `a<b> b</b>`의 공백은 안에 있다. 지금은 공백에 걸리는 장식(`trail_decorations`)이 이것으로 정해지고, 나중에 패딩의 자리도 그렇다. Chrome이 그렇고 starfish-rs는 빼먹는다(측정, `emptyinl`)
  - 기준선: inline-block은 `Laid::last`, inline-flex는 `Laid::first`, 없으면 아래 마진 변. 이미지는 아래 마진 변
  - `replaced_size`는 오늘 `inline.rs:1162-1218`에서 `aspect-ratio`를 뺀 것. 깨진 이미지에는 비율이 없다
- 테스트 21: `inline_block_occupies_its_size_on_a_line`, `two_inline_blocks_side_by_side_then_wrap`, `inline_block_wraps_when_exceeding_container`, `ul_li_produces_disc_markers`, `marker_positioned_left_of_content`, `ol_produces_decimal_markers`, `list_style_none_hides_marker`, `nested_ol_numbers_restart_per_list`, `li_with_block_child_has_no_marker`(바꿈), `text_align_center_shifts_text_and_inline_block_equally`, `img_intrinsic_size_no_attrs`, `img_both_attrs_used_verbatim`, `img_one_attr_scales_preserving_aspect`, `img_height_attr_scales_width`, `img_broken_no_attrs_is_zero_box`, `img_css_width_overrides_attr`, `img_inline_flows_in_line_with_text`, `img_display_block_on_own_line`, `img_without_src_produces_no_box`, `left_float_shortens_following_lines`, `right_float_reduces_line_end`. 새로: 조상 줄 높이, 블록으로 쪼개진 인라인의 줄 높이, `trail`과 그 장식 수, 글자 옆 float 512겹, 잰 높이가 놓은 높이와 같음
- 확인: 레이아웃 덤프로 `e2m1`의 상자 y가 벡터와 같음

**FLOAT** (약 700줄) — clear, 서식 문맥, 마진
- 소유: `crates/layout/src/{block,margins}.rs`, `crates/layout/tests/float.rs`
- 의존: BASE
- 내용: 오늘 `block.rs:907-1190`(세로쓰기와 재사용 갈래는 빼고), `:1200-1230` `beside_floats`; `margins::leading`이 안으로 내려갈 때의 폭과 `beside_floats`가 필요로 하는 폭은 원본과 달리 `width_limits`로 푼다(`max-width: 100px` 안의 `margin-top: 50%`는 50px, `min-width: 180px`인 상자는 200px에서 50px float 아래로. Chrome이 그렇고 starfish-rs는 틀림, 측정); `leading`에 clearance, `own_context` 상자, `min-height`(0이 아니면 위아래 마진이 통하지 않음), `takes_a_line`에 원자 상자와 `<br>`. `own_context` 상자는 float를 피해 놓이고 안의 float를 높이로 감싼다. 자식의 백분율 높이에 넘길 `cb_height`
- 테스트 6: `two_left_floats_second_drops_down`, `two_wide_left_floats_second_drops_below`, `single_float_wider_than_cb_places_at_left`, `clear_both_drops_below_float`, `non_cleared_sibling_overlaps_float_band`, `float_does_not_advance_parent_height_no_regression_inflow`. 새로: 마진과 clearance, 위의 두 예, float 2,000개가 1초 안
- 확인: `cargo test -p starfish_layout`

**ORDER** (약 850줄) — 그리는 순서, 새 명령, 레이어, 이미지 저장소
- 소유: `crates/paint/src/{lib,display,raster,order,images}.rs`, `crates/engine/src/{lib,dump}.rs`
- 의존: BASE, RASTER, ATTR(시험 페이지의 `style=`)
- 내용: 3.6절의 타입 전부와 `order.rs`. `PaintCmd`의 새 명령은 래스터까지 다 그린다(명령을 **내는** 것 가운데 그라디언트·둥근 모서리·그림자·마커는 FX, 장식은 DECO). 레이어와 투명한 인라인, 이미지와 깨진 이미지, 덤프의 새 줄. `engine`은 빈 `ImageStore`를 넘기고 `render`·`dump`의 인자를 3.8절대로 바꾼다. 스켈레톤을 먼저 병합한다
- 테스트 7: `inline_block_paints_its_background`, `paint_order_inflow_then_float_then_positioned`, `inflow_only_display_list_unchanged`, `opacity_brackets_subtree_with_push_pop`, `opacity_half_black_over_white_is_grey`, `nested_opacity_multiplies`, `solid_block_no_regression_after_migration`. BASE의 임시 본문으로 충분한 것만이다. 새로: `opacity` 안의 positioned, 레이어 한도, 512겹 `opacity`, 투명한 인라인 안의 inline-block
- 확인: 데모의 디스플레이 덤프가 M1 벡터와 같음; `G neg`; W3의 마지막이면 6.2절의 W3 페이지(INLINE, FLOAT도 같다)

#### 웨이브 4

**FIT** (약 900줄) — 내용 폭과 절대 위치
- 소유: `crates/layout/src/{intrinsic,absolute}.rs`, `crates/layout/tests/{fit,position}.rs`
- 의존: INLINE(`inline_widths`, `replaced_size`), FLOAT, ORDER(게이트)
- 내용: `content_widths`의 규칙
  - `inline::outer_widths`를 블록에도 쓰고 결과를 `Memo::widths`에 남긴다. 블록 자식이 있는 상자의 `inline_widths`는 `(0, ∞)`를 돌려주므로 그 앞에서 갈라진다
  - 자식의 기여 = `width_limits(style, None, pb)`의 크기나 내용 폭을 그 한도로 자른 것 + 테두리·패딩 + px 마진. 백분율은 크기도 한도도 마진도 없는 것으로 본다. `Positioned`와 `Marker`는 0
  - 블록 수준 `Image`는 `replaced_size(.., None, None)`의 폭이 최소이자 최대다. `width`나 `max-width`가 백분율이면 최소는 0이다(`img { max-width: 100% }`가 좁은 상자에서 줄 수 있게. Chrome과 같고, starfish-rs는 `width: 100%`에서 틀림, 측정). 인라인 이미지도 같은 규칙으로 `inline_widths`가 센다
  - 최소 폭은 자식 중 최대. 최대 폭은 **붙어 있는 float를 더한다**: 왼쪽·오른쪽 합을 따로 두고, `clear`는 그쪽 합을 지우며, 인라인 내용과 자기 문맥을 갖는 블록은 합에 더하고, 보통 블록은 합과 비교해 큰 쪽. Chrome에서 확인한 아홉 가지 값: 70, 50, 80, 60, 40, 50, 46, 50, 40(6.2절 `floatsum`). 오늘의 starfish-rs는 더하지 않아 틀린다
  - row flex는 아이템의 합 + gap(최소 폭은 `nowrap`일 때만 합), column은 최대
  - `layout_absolutes`: 오늘 `block.rs:1416-1690`에서 anchor와 ratio를 뺀 것. 정적 위치는 약속 6의 `static_align`으로. 기준은 가장 가까운 위치 지정된 상자의 패딩 상자, `fixed`는 `viewport`
- 테스트 3: `absolute_within_relative_parent`, `absolute_no_positioned_ancestor_uses_viewport`, `fixed_positioned_against_viewport`. 새로: 위 아홉 값, `inset: 0`에 해당하는 네 변, auto 마진, 정적 위치 네 가지, absolute 안의 absolute
- 확인: `G e2m2`와 6.2절에서 FIT이 여는 페이지

**PNG** (약 700줄) — PNG 디코더
- 소유: `crates/png/**`
- 의존: INFLATE, TOOL(벡터)
- 내용: 3.7절. `IDAT`는 `2 * 기대한 바이트 수 + 64 KiB`쯤에서 그만 읽는다. 출력이 없는 블록만 이어지면 `limit`이 막지 못해 64 MiB에 5~6초가 든다
- 새 테스트: 색 유형과 깊이의 유효한 조합 15가지 × 인터레이스 여부, 필터 0~4, `tRNS` 세 종류, 나뉜 `IDAT`, 자기가 만든 파일(`encode_rgba8`)의 왕복, 6.3절의 깨진 파일
- 확인: `cargo test -p starfish_png`; `tool/rattle.sh test png`

**EFFECTS** (약 400줄) — 그라디언트·모서리·그림자의 파싱
- 소유: `crates/style/src/effects.rs`, `crates/style/tests/effects.rs`
- 의존: STYLE(갈고리), ATTR(`parse_components`)
- 내용: `background` 줄임 속성은 색과 `linear-gradient` 하나를 받고, 빠진 쪽은 초기값으로. 그라디언트가 상자를 꼭 채우면 함께 적은 것은 무시한다: 백분율·낱말·0인 위치, 모든 반복, `scroll`·`local`, 크기 `auto`·`cover`·`contain`·`100%`(Chrome의 그림과 같다, 측정. px 위치는 그림을 옮긴다). 그 밖의 위치와 크기, `fixed`, 초기값(`padding-box border-box`)이 아닌 origin·clip, 여러 층, 다른 이미지, 읽지 못한 그라디언트면 색만 취하고, 색이 없으면 선언을 버린다(저자가 앞에 적은 대체 배경이 남는다). 각도 단위 넷, 모서리, 색 위치 두 개(`red 20px 40px`)는 점 둘로. 색 하나뿐이거나 모르는 값이 있으면 읽지 못한 것이다. `background-image`에서는 그 선언을 버린다. `box-shadow`의 기본색은 `finish`에서
- 테스트 8: `gradient_to_right_two_stops`, `gradient_angle_deg`, `gradient_default_direction_to_bottom`, `gradient_with_rgba_and_percent_stops`, `background_solid_no_regression`, `border_radius_shorthand_forms`, `box_shadow_forms`, `visual_effects_not_inherited`
- 비용: 그라디언트는 요소마다 다시 읽고 따로 갖는다. 스타일을 나누지 않는 10만 요소에서 `dump style`이 색 하나면 0.4초와 132 MB, 1 KB 그라디언트면 4.3초와 334 MB다(측정. 한도가 4 KB일 때는 11초). 그래서 1024바이트와 색 위치 64개가 한도다(이 PC의 저장소들에서 한 줄로 적힌 그라디언트 868가지는 모두 300바이트 이하). 더 줄이려면 `cascade.rs`에서 `font-family`처럼 선언마다 한 번만 읽어 나눠 갖는다
- 확인: `cargo test -p starfish_style`

#### 웨이브 5

**FLEX** (약 950줄) — flexbox. 임계 경로의 끝
- 소유: `crates/layout/src/flex.rs`, `crates/layout/tests/flex.rs`
- 의존: FIT, INLINE, ORDER(게이트)
- 내용: 오늘 `flex.rs:157-722`에서 `order`, `align-content`(초기값 `normal` = 줄 늘림만), `wrap-reverse`, `aspect-ratio`(이미지의 비율은 남김), rtl을 뺀 것. 재고 놓는 순서는 원본이 아니라 3.4절의 약속 2를 따른다. 자동 최소 크기는 row에서 `content_widths`의 최소, column에서 `measure`의 높이이고 어느 쪽도 지정한 크기를 넘지 않는다(`min-*`이 `auto`일 때만). 절대 위치 자식의 `static_align`. 기준 높이가 정해지지 않은 column에서 백분율 `flex_basis`(`flex: 1`의 `0%`도)는 `content`로 본다(3.2절)
- **약속 11을 지킨다.** 컨테이너나 아이템의 스타일을 `Cow`로 든 채 `measure`나 `layout_block`을 부른 시험 본문은 `deep_boxes_of_each_kind`에서 스택이 넘쳤다(rustc 디버그, 측정). 필요한 값만 꺼내 두고 스타일은 놓는다
- 알려진 한계: 늘어나는 아이템의 첫 기준선이 자기 높이에 달려 있으면(예: 이미지로 시작하는 flex) 잰 기준선과 놓은 기준선이 다르다. 늘어난 높이는 재고 나서야 알고, 다시 재면 겹칠 때마다 비용이 두 배가 된다. 그래서 `random_pages_measure_as_they_are_placed`는 아이템을 늘리지 않는다
- 테스트 22: `flex_three_items_split_equally`, `flex_three_items_split_with_gap`, `flex_grow_1_vs_2`, `flex_shrink_proportional`, `flex_shrink_zero_keeps_size`, `justify_content_center`, `justify_content_space_between`, `justify_content_space_around`, `justify_content_space_evenly`, `align_items_center_cross`, `align_items_stretch_default`, `align_self_override`, `flex_direction_column_stacks`, `flex_direction_row_reverse`, `flex_direction_column_reverse_auto_height`, `flex_direction_column_reverse_explicit_height`, `flex_direction_row_reverse_unaffected`, `flex_wrap_second_line`, `nested_flex`, `flex_basis_explicit_vs_auto`, `inline_flex_lays_out_children`, `flex_no_regression_normal_block`. 새로: 3.4절의 네 경우(`min-height: 100%`와 가운데 맞춤, 높이가 정해진 flex 옆의 기준선, 재는 중의 `inline-flex`, 내용 높이까지 준 column 아이템), flex 아이템인 이미지, 자동 최소 크기(높이 100px 안의 `height: 200px` 둘이 50px씩), auto 마진, 한도에 걸린 아이템, 6.4절의 깊은 페이지(두 빌드)
- 확인: `G e2m3`과 6.2절에서 FLEX가 여는 페이지

**FX** (약 750줄) — 배경·모서리·그림자·마커를 명령으로
- 소유: `crates/paint/src/{display,effects,raster,lib}.rs`; `crates/raster/src/mask.rs`(아래 고리만)
- 의존: ORDER, EFFECTS, INLINE
- 내용: 3.6절의 "상자 하나", "마커", 각도 → 방향, 그라디언트의 위치 풀기(오늘 `paint/src/gradient.rs:23-45`)
  - 고리의 안쪽 반지름은 줄이지 않는다(CSS). 지금 `Mask::new`는 구멍의 반지름도 줄여서, 테두리가 반지름보다 두껍고 남은 높이가 작으면 구멍이 바깥 호를 뚫는다: 100×60 상자에 `border-radius: 30px; border-width: 35px 1px 1px`이면 아래 모서리의 1px 선이 사라진다(Chrome은 그린다)
- 테스트 14: `marker_emits_bullet_glyph`(바꿈), `decimal_marker_emits_number_glyph`, `gradient_div_emits_gradient_rect_not_fillrect_bg`, `box_shadow_emitted_before_background`, `rounded_bg_emits_fillrect_with_radius`, `gradient_to_bottom_varies_top_to_bottom`, `gradient_to_right_varies_left_to_right`, `rounded_corner_is_background_through`, `box_shadow_paints_dark_pixels_at_offset`, `box_shadow_blur_is_a_gradient`, `rounded_border_no_bg_interior_is_canvas`, `rounded_border_opaque_bg_interior_is_bg`, `thick_border_on_small_box_no_panic`, `huge_box_shadow_blur_does_not_panic`. 새로: `sin_cos` 표(0, 45, 90, 180, 270, 음수, 1e9)
- 확인: `G e2m5`와 6.2절에서 FX가 여는 페이지

**JPEG-A** (약 950줄) — baseline
- 소유: `crates/jpeg/**`
- 의존: TOOL(벡터)
- 내용: 표식, 허프만, IDCT, 업샘플링, 색 변환, 재시작 표식, 1·3·4 성분. progressive는 `Unsupported`
- 새 테스트: 6.3절의 baseline 벡터, 깨진 파일
- 확인: `cargo test -p starfish_jpeg`; `tool/rattle.sh test jpeg`

#### 웨이브 6

**DECO** (약 500줄) — 글자 장식
- 소유: `crates/paint/src/{decoration,display,lib}.rs`, `crates/font/src/lib.rs`
- 의존: FX(같은 `display.rs`), INLINE(`trail`), FIT(게이트)
- 내용: 3.6절의 "글자", 3.5절의 `glyph_outline`. 획 피하기는 평탄화한 윤곽이 선의 띠와 만나는 구간(오늘 `decoration.rs`의 `crossing`)
- 테스트 3: `underline_emits_fillrect_below_baseline`, `combined_decoration_emits_three_rects`, `marker_is_not_decorated`(둘은 바꿈). 새로: `g`·`p`·`j`에서 끊김, 부모의 큰 글자, 상자 둘의 겹침
- 확인: `G e2m1`, `G deco`

**IMAGES** (약 550줄) — 파일에서 화면까지
- 소유: `crates/engine/**`, `crates/cli/src/main.rs`, `NOTICE`
- 의존: PNG, JPEG-A, ORDER, FIT
- 내용: 3.8절. `raster::Image::new`는 절반 크기들을 만들려고 이미지를 다 읽으므로, 40 Mpx라고 적은 작은 파일도 거기서 213 MB와 0.4초가 든다. 그런 이미지도 한 페이지의 한도에 온전히 센다
- 테스트 12: `decoded_img_emits_imageblit`, `broken_img_emits_placeholder_border`(둘은 `crates/engine`의 덤프로 본다), `decodes_2x2_png`, `missing_file_is_none_and_cached`, `non_image_file_is_none`, `resolve_relative_and_absolute`(바꿈), `intrinsic_size_via_trait`, `img_upscaled_pixels_match_source`, `broken_img_render_does_not_panic`, `img_huge_attr_render_does_not_hang`, `img_inf_attr_falls_back_to_intrinsic`, `img_intrinsic_render_height_grows`. 새로: 같은 `src` 1,000개가 한 번만 디코드됨, `/dev/zero`, `/proc/self/pagemap`, 폴더, FIFO, 한도 넷, 깨진 이미지도 한도에 듦
- 확인: `G e2m4`, `G images`, `G boximg`, `G opinl`, `G boxedimg`

**JPEG-B** (약 450줄) — progressive
- 소유: `crates/jpeg/**`
- 의존: JPEG-A
- 내용: 계수 버퍼(`i16`), DC·AC의 처음과 정밀화 스캔, EOB 런. 스캔 수는 100까지, 넘으면 거기서 그린다(한도는 progressive에만 있다. baseline은 새 성분이 있는 스캔만 읽는다)
  - 허프만 표는 스캔이 쓰는 것만 있으면 된다: DC 스캔에는 AC 표가, AC 스캔에는 DC 표가 없을 수 있고, DC 정밀화 스캔은 표를 쓰지 않는다. `read_parts`는 지금 둘 다 요구한다
  - 역 DCT는 스캔 안이 아니라 모든 스캔 뒤에 한 번 한다
  - 메모리: 성분 넷인 40 Mpx는 계수 320 MB, 표본 160 MB, RGBA 160 MB이고 여기에 파일이 더해진다. 700 MB를 넘지 않게 블록 행마다 변환해 그리거나, 끝난 성분의 계수를 바로 놓는다
  - 파일이 끊겨서 없는 부분은 baseline에서도 투명하다(알파 0, 3.7절)
- 새 테스트: progressive 벡터가 같은 그림의 baseline과 같음, 스캔 중간에서 끊긴 파일(없는 부분의 알파 0), 스캔 10만 개짜리 파일, 표가 하나뿐인 스캔, 성분 넷인 40 Mpx의 메모리
- 확인: `cargo test -p starfish_jpeg`

구현이 아닌 일: **V-REF**(검증자, TOOL 직후) — `tool/ref-golden.sh`를 돌려 골든과 벡터를 커밋. **V-GATE**(검증자, 병합마다) — 공통 완료 기준. **V-M2**(검증자, 끝) — 6절 전부와 README의 기능 목록.

### 4.3 파일 소유의 겹침

같은 웨이브 안에서 겹치는 파일은 없다. 웨이브를 넘어 이어받는 파일:

| 파일 | 순서 |
|---|---|
| `style/src/{lib,cascade,ua}.rs` | STYLE → ATTR |
| `style/src/effects.rs` | STYLE(틀과 갈고리) → EFFECTS |
| `layout/src/{inline,replaced}.rs` | BASE(틀) → INLINE |
| `layout/src/{block,margins}.rs` | BASE → FLOAT |
| `layout/src/{intrinsic,absolute}.rs` | BASE(틀) → FIT |
| `layout/src/flex.rs` | BASE(틀) → FLEX |
| `layout/src/{lib,boxtree,float,sizes}.rs` | STYLE(`boxtree`의 `match` 갈래 하나) → BASE. 그 뒤로 고치지 않는다 |
| `paint/src/display.rs` | BASE(호출부) → ORDER → FX → DECO |
| `paint/src/lib.rs` | BASE(호출부) → ORDER → FX → DECO (`mod` 줄과 테스트 도우미) |
| `paint/src/raster.rs` | ORDER → FX |
| `engine/src/dump.rs` | STYLE → BASE → ORDER |
| `engine/src/lib.rs` | BASE → ORDER → IMAGES |
| `jpeg/**` | JPEG-A → JPEG-B |

`docs/PLAN.md`와 이 문서는 오케스트레이터만 고친다.

## 5. 웨이브와 임계 경로

| 웨이브 | 패키지 | 시작 조건 |
|---|---|---|
| 0 | PR #12 병합 | – |
| 1 | STYLE, RASTER, TOOL | 웨이브 0 |
| 2 | BASE, ATTR, INFLATE | STYLE; STYLE·TOOL; TOOL |
| 3 | INLINE, FLOAT, ORDER | BASE의 스켈레톤과 ATTR; BASE; BASE·RASTER·ATTR |
| 4 | FIT, PNG, EFFECTS | INLINE·FLOAT·ORDER; INFLATE; ATTR |
| 5 | FLEX, FX, JPEG-A | FIT; ORDER·EFFECTS·INLINE; TOOL |
| 6 | DECO, IMAGES, JPEG-B | FX·FIT; PNG·JPEG-A·FIT; JPEG-A |
| 7 | V-M2 | 전부 |

패키지 18개, 약 13,500줄(테스트와 페이지 포함), 동시에 셋까지. 웨이브는 장벽이 아니다: 의존이 병합되고 자리가 비면 다음 것을 시작한다. 레이아웃과 상관없는 INFLATE, PNG, JPEG-A, JPEG-B는 빈자리를 메우는 데 쓴다.

```
STYLE ─► BASE ─► INLINE ─► FIT ─► FLEX ─────────────► V-M2
  │         ├──► FLOAT ─┤                              ▲
  │         └──► ORDER ─┴────► FX ─► DECO ─────────────┤
  └► ATTR ─► (INLINE, ORDER) ─► EFFECTS ┘               │
RASTER ─► ORDER                                        │
TOOL ─► INFLATE ─► PNG ─┬─► IMAGES ────────────────────┘
TOOL ─► JPEG-A ─────────┘   (+ FIT)      JPEG-A ─► JPEG-B
```

임계 경로는 STYLE → BASE → INLINE → FIT → FLEX의 다섯이다(약 4,850줄). 여섯 번째 웨이브가 있는 것은 `display.rs`를 ORDER → FX → DECO가 차례로 고치기 때문이다. 가장 위험한 것은 BASE다: 여섯 패키지(INLINE, FLOAT, ORDER, FIT, FLEX, FX)가 그 이음매 위에 선다.

## 6. 검증

### 6.1 통과 조건

PLAN.md M2 행의 잠정값(채널 차 ≤ 2, 0.5 %)은 둥근 모서리에서 지킬 수 없다. 정확한 넓이와 starfish-rs(tiny-skia의 4×4 표본)를 비교하면 모서리 넷짜리 상자 하나에서 100~200픽셀이 2를 넘고 최대 30이다. 그런데 starfish-rs와 Chrome도 서로 그만큼(최대 63) 다르다(측정). tiny-skia의 표본 방식을 약 900줄로 옮기는 대신 조건을 이렇게 정한다. 페이지마다의 조건은 `tool/m2-pages.txt`에 있고 그것이 기준이다. **모서리 한도**는 페이지의 둥근 모서리마다(고리는 안팎을 따로) `1.5 * r + 10`을 더한 것이다(`r`은 큰 쪽 반지름, 축소한 뒤). 화면의 비율로 정하면 작은 페이지에서 지킬 수 없다: `radius`는 정확한 넓이로도 0.86 %다.

| 페이지 | 조건(골든과 비교, `pngdiff.py`) | 디스플레이 덤프 |
|---|---|---|
| `e2m2`, `e2m3`, 텍스트와 사각형뿐인 페이지 | 다른 픽셀 0 | 벡터와 같음 |
| `bgalpha` | 채널 차 ≤ 3(반투명한 색을 섞는 반올림. 래스터 크레이트로 그린 값이 3이다) | 같음 |
| `marker`, `olist` | 둥근 마커의 5×5 밖은 0, 안은 ≤ 48 | 같음 |
| `e2m1` | 마커 점 셋(`39,134`~`43,138`, `39,153`~`43,157`, `39,172`~`43,176`) 밖은 0 | 같음 |
| `e2m4` | 다른 픽셀 0. 안 되면 이미지 안에서만 채널 차 ≤ 1 | 같음 |
| `e2m5`, 둥근 모서리·그라디언트·그림자 페이지 | 채널 차 > 2인 픽셀 ≤ 모서리 한도, 최대 48 | 같음 |
| Chrome에서 만든 골든(6.2절) | 다른 픽셀 0. `boximg`는 이미지 안에서만 채널 차 ≤ 2(맞는 필터는 1, 최근접은 8, 1px 밀리면 7), `shadedge`는 ≤ 8(상자 흐림 세 번과 Chrome의 흐림의 차이. 래스터 크레이트로 그린 값이 8이다), `opinl`은 투명한 두 상자 안에서만 ≤ 1(3.5절의 합성식이 Chrome과 1 다르다) | 비교하지 않음 |
| M1의 데모 | 다른 픽셀 0 | 같음 |

3.5절의 식을 그대로 옮긴 모의 계산과 골든을 비교한 값(측정, 글자 제외):

| 페이지 | 모서리 한도 | 채널 차 > 2인 픽셀 | 최대 |
|---|---:|---:|---:|
| `e2m5` | 480 | 218 | 21 |
| `radius` | 703 | 513 | 39 |
| 각진 상자의 흐린 그림자 | 0 | 0 | 0 |

두 빌드는 모든 페이지에서 덤프와 PNG가 바이트까지 같아야 한다(`diff-builds.sh`). 덤프가 벡터와 다른데 그림이 통과하면 통과가 아니다.

### 6.2 Chrome 비교

`tool/chrome-diff.sh <이름>…`: `google-chrome --headless=new --screenshot`(창 크기 = 골든 크기, 배율 1)으로 찍어 골든과 우리 그림을 각각 비교한다. 배치 페이지의 글자는 투명하게 해서 글자 윤곽의 차이를 뺀다. CI가 아니라 V-M2와 "레퍼런스가 틀렸다"고 주장하는 PR에서 쓴다.

`tests/fixtures/m2/`의 페이지. 이 계획이 쓴 사본이 `/home/bwikbs/.cache/rattle-review/m2-plan/img/pr/*.html`에 있다. TOOL이 거기서 가져와 저장소에 둔다.

`style=`를 쓰므로 모두 ATTR 뒤에 열린다. "여는 패키지"는 그 페이지가 기대는 것 가운데 마지막이고, `W3`은 INLINE, FLOAT, ORDER 가운데 마지막으로 병합되는 PR이다.

| 무리 | 이름 | 여는 패키지 | starfish-rs(8866dd1)와 Chrome |
|---|---|---|---|
| float | `clearm` | W3 | 같음 |
| | `inlfloat`, `encl`, `misc` | FIT | 같음(`misc`는 `right`·`bottom`, absolute 안의 absolute, 넘친 블록도) |
| | `bfcfloat` | FLEX | 같음 |
| | `floatclear` | W3 | **starfish-rs가 틀림**: `clear: left`인 float가 앞의 float 옆에 남는다. Chrome 골든 |
| | `floatsum`, `floatsum2` | FIT | **starfish-rs가 틀림**: shrink-to-fit에서 float를 더하지 않아 아래로 떨어진다. Chrome 골든 |
| 크기 | `boxsize` | FIT | 같음(차이 0) |
| | `boxflex` | FLEX | 같음(차이 0) |
| | `offleft` | FIT | 페이지 높이(3.3절). **starfish-rs가 틀림**: 화면 왼쪽 밖의 absolute를 센다. Chrome 골든 |
| 인라인 | `strut`, `rel`, `brclear` | W3, W3, FIT | 같음 |
| | `ib`, `ibpct` | FIT | 같음 |
| | `emptyinl` | W3 | **starfish-rs가 틀림**: 내용 없는 인라인이 줄 높이에서 빠진다. Chrome 골든 |
| | `inlrel` | – | 조금 다름. 우리는 둘 다와 다르다(1.2절). 게이트에서 뺀다 |
| 위치 | `abs1`, `abs2`, `fixed` | FIT | 같음(`fixed`는 창 높이 = 폭 × 0.75로 찍어 위 300행을 비교) |
| flex | `flexbase`, `flexshrink`, `flexcol`, `flexwrap`, `flexauto`, `flexbl`, `flexnest`, `flexabs`, `flexfloat`, `flexmeas`, `flexrev` | FLEX | 같음 |
| 순서 | `order` | W3 | 같음 |
| | `opz` | FIT | 채널 차 1 |
| 목록·UA | `marker` | FX | 상자는 같고 글자 윤곽만 다름 |
| | `quote` | ATTR | 위와 같음. `<pre>`(고정폭 글꼴)와 `<hr>`(입체 테두리)는 지우고 쓴다 |
| | `attrs` | FX | 같음. 투명한 마커도 명령으로 나오므로 덤프는 FX 뒤에 맞는다. 그림은 INLINE 뒤에 |
| | `olist` | FX | 글자와 마커의 윤곽만 다름 |
| 그리기 | `radius`, `gradcanvas` | FX | 모서리의 안티에일리어싱만 다름(`radius`는 최대 72) |
| | `shad`, `grad` | FX | 1.2절에서 뺀 값(그림자 둘, `inset`, 중간점, `url()`)을 지우고 쓴다. 흐린 그림자는 최대 15 다르다 |
| | `bgalpha`, `fxmisc` | FX | 채널 차 3, 2 |
| | `shadedge` | FX | **starfish-rs가 틀림**: 페이지의 변에 걸리거나 그 밖에 있는 상자의 흐린 그림자가 최대 81 다르다. Chrome 골든 |
| 글자 장식 | `deco` | DECO | 거의 같음. inline-block 옆 공백만 다르므로 그것을 지우고 쓴다 |
| 이미지 | `boximg` | IMAGES | **starfish-rs가 틀림**: `width: 100%`인 이미지가 float를 가득 채운다. Chrome 골든 |
| | `opinl` | IMAGES | **starfish-rs가 틀림**: 투명한 인라인 안의 이미지와 inline-block이 불투명하다. Chrome 골든 |
| | `boxedimg` | IMAGES | 깨진 이미지만 다름: Chrome은 아이콘을 그리고 크기 없는 것에도 자리를 준다(아래가 1px 밀림) |
| 배경 | `bgpx` | FIT | 같음 |
| | `neg` | ORDER | 1px보다 좁고 음수 자리. **starfish-rs가 틀림**. Chrome 골든 |

Chrome 골든은 `chrome-diff.sh --write`로 한 번 만들어 커밋한다. 디스플레이 벡터는 없다.

앞으로 "레퍼런스가 틀렸다"고 판정하는 기준: 명세가 정한 동작이고 Chrome이 명세를 따르며 PR 설명에 두 그림이 있을 때. 그 밖에는 starfish-rs를 따른다. 축소한 이미지의 필터는 Chrome과 크게 다르지만(최대 120) 명세가 정하지 않으므로 starfish-rs를 따른다. M1에서 이미 다르게 정한 것(음수의 .5를 위로, 길 잃은 `}`)은 유지한다.

### 6.3 이미지 벡터와 한도

`tool/gen-images.py`(PIL, 난수 고정)가 만든다. JPEG의 기대 픽셀은 PIL의 디코드 결과다.

| 무리 | 파일 | 조건 |
|---|---|---|
| PNG | 유효한 색 유형·깊이 조합, Adam7, `tRNS`, `IDAT` 여럿 | 픽셀이 같음 |
| JPEG | 4:4:4, 4:2:2, 4:2:0, 회색, CMYK, 재시작 표식, progressive(67×45) | 채널 차 ≤ 1, 안 되면 starfish-rs의 거리(최대 3, 2를 넘는 것 0.1 %)까지 |
| 화면 | `images.html`: 위 파일들을 제 크기로, 늘려서, 줄여서 | PNG는 골든과 0. JPEG는 디코드 차이만큼 |

| 한도 | 값 | 넘으면 |
|---|---|---|
| 파일 크기 | 64 MiB, 보통 파일만. 읽는 양을 `take`로 자른다 | 깨진 이미지 |
| 이미지 하나 | 40,000,000픽셀(RGBA 160 MB). 할당 전에 머리말로 검사 | `TooLarge` |
| 한 페이지의 합 | 디코드를 시도한 100,000,000픽셀과 읽은 256 MiB. 문서 순서로, 실패한 것도 센다 | 그 뒤 이미지는 깨짐 |
| inflate 출력 | 행 크기로 계산한 정확한 바이트 수 | 거기서 멈추고 그 앞까지 씀 |
| 허프만 부호 | 15비트(PNG), 16비트(JPEG). 넘치는 표는 거부 | 깨진 데이터 |
| progressive JPEG 스캔 수 | 100 | 그때까지의 계수로 그림 |

깨진 입력 시험(세 디코더 모두, 두 빌드 모두): 모든 위치에서 자르기, 모든 비트 뒤집기(1 KB 이하 파일), 머리말의 폭·높이를 0·1·2³¹−1로, 길이 필드를 `0xFFFFFFFF`로, 정해진 씨앗의 무작위 바이트 1만 개. 조건은 panic과 멈춤이 없고 `rgba.len()`이 맞는 것이다.

### 6.4 메모리와 시간

`cap.sh 3G` 안에서, `-O3` Rattle 빌드와 rustc 릴리스 빌드 둘 다. 값은 상한이다 **(추정 — 첫 측정 뒤 V-M2가 조인다)**.

| 입력 | 시간 | 최대 메모리 |
|---|---:|---:|
| `e2m1`~`e2m5` 각각 | 0.5초 | 100 MB |
| 요소 1만 개(float, inline-block, flex 아이템을 섞음) | 2초 | 340 MB(배치는 19 MB 이하이고 나머지는 높이 약 20,000px인 그림) |
| 512겹: row flex, column flex, **`flex-wrap: wrap` column**, 가운데 맞춘 column과 row의 교대(아이템 1개와 3개씩), inline-block, `absolute`, 글자 옆 float | 각 2초 | 340 MB(위와 같은 이유) |
| 낱말 1만 개가 flex 512겹 안에 있음 | 3초 | 300 MB |
| `opacity` 512겹, 800 × 20,000 페이지 | 10초 | 700 MB |
| 페이지만 한(800 × 20,000) 상자 1,000개: `opacity`, 그라디언트, 둥근 모서리, 그림자, 이미지, 4000px 글자, 또는 그것들을 섞은 것(칠하기 예산, 1.2절) | 15초 | 400 MB |
| 폭 1px, 높이 20,000px인 둥근 상자나 고리 10,000개(같은 예산. 약 3초와 4초로 쟀다) | 15초 | 400 MB |
| 100 × 60 상자의 `blur` 100px 그림자 1,000개, 800 × 600 페이지 | 10초 | 100 MB |
| 40 Mpx PNG 하나(채널당 8비트. 바쁜 기계에서 3~5초, 16비트는 6~9초로 쟀고 한도에 넣지 않는다), 40 Mpx progressive JPEG 하나 | 각 5초 | 700 MB |
| 100 Mpx 어치 이미지 | 15초 | 1.3 GB |

starfish-rs는 줄바꿈하는 column 20겹과 글자 옆 float 24겹에서 20초를 넘긴다(측정). 여기서는 `Pass`의 규칙이 막으므로 캐시를 더해 통과시키는 것은 고친 것이 아니다.

재귀가 깊어지는 곳(`layout_block` → flex → `layout_block`)은 스택이 넘치면 메시지 없이 죽는다(toolchain.md 3.5). 512겹 시험을 Rattle의 기본 빌드로도 돌린다.

### 6.5 방언

이 계획이 쓰는 구문은 작은 프로그램으로 시험했고 두 컴파일러의 출력이 같았다(측정): 제네릭 필드를 빌린 문맥 구조체와 `&mut` 재귀, `Option<Rc<구조체>>`의 `as_deref`, 비트 집합의 연관 상수, `const`에서 만든 지그재그 표, `u64` 비트 버퍼, `std::array::from_fn`, `f32::total_cmp`, `BTreeMap::entry`, 레이어 스택의 `last_mut`, `Path::parent`·`join`, `fs::metadata`, `Read::take`, `debug_assert!`. 새로 피할 것은 `sin`·`cos`(3.6절)뿐이고 `dyn`, `HashMap`, `RefCell` 금지는 그대로다. 그래서 `ImageSource`를 트레이트 대신 `ImageSizes` 값으로, 캐시를 `BoxTree::memo`로 바꿨다.

## 7. 위험과 결정

### 7.1 소유자가 정할 것

1. **인라인 요소의 배경·테두리·패딩과 `overflow`를 M2에 넣을지.** 기본은 빼고 M2 다음의 첫 묶음으로 한다. 넣으려면 **웨이브 2 전에** 정해야 한다(INLINE과 ORDER가 각각 두 패키지로 나뉜다, 약 700줄과 200줄). `box-sizing`과 최소·최대 크기는 넣는 것으로 바꿨다: 약 200줄이고, 폭과 높이를 푸는 곳이 `sizes.rs` 하나라 나중에 넣으면 BASE, INLINE, FIT, FLEX를 모두 다시 열어야 한다. 이것도 웨이브 2 전에는 되돌릴 수 있다.
2. **안티에일리어싱의 통과 조건** (기본: 6.1절). 픽셀까지 같게 하려면 tiny-skia(BSD-3)의 경로 래스터를 옮겨야 하고, 그래도 Chrome과의 거리는 줄지 않는다.
3. **페이지가 읽을 수 있는 이미지 경로** (기본: starfish-rs처럼 절대 경로와 `..`을 허용하고 보통 파일만 읽는다). 믿을 수 없는 HTML을 다룰 계획이면 문서의 폴더 안으로 제한하는 편이 낫다. 두 줄 차이다.

한도 값(6.3절), progressive JPEG를 넣는 것, 끊긴 이미지를 보이는 것은 기본값으로 정했고 따로 묻지 않는다. 일정이 밀리면 뺄 순서는 JPEG-B, DECO의 획 피하기, ATTR의 `font`다.

### 7.2 위험

- **BASE의 이음매가 틀리면 여섯 패키지가 멈춘다.** 그래서 스켈레톤을 먼저 병합하고 임시 본문으로 M1의 테스트를 통과시킨다. 이음매를 바꾸는 PR은 이 문서의 3.4절을 같이 고친다.
- **뒤로 미룬 것이 다시 쓰기를 부르지 않게 하는 준비.** 지금 쓰이는 것만 코드에 둔다: `own_context()` 한 곳(`overflow: hidden`이 조건 하나로 들어간다), 그리는 모든 메서드가 따르는 `Pixmap::clip()`과 `Mask::new`의 `clip`(지금은 레이어의 영역이고, 나중에 좁히는 메서드 하나면 `overflow`가 된다), 수집 단계의 여는 항목(빈 인라인의 줄 높이). 다음은 M2에서 죽은 코드가 되므로 적어만 둔다.
  - 인라인 상자를 그리려면 닫는 항목을 더하고, 여는 항목과 닫는 항목의 폭을 패딩·테두리로 하고, 줄마다 걸친 요소의 `InlineBox` 조각을 `LineBox`의 자식으로 남긴다. 조각은 **그릴 것이 있는 요소만**, 줄을 만들 때 DOM의 조상에서 만든다. 상자 생성에서 쪼개진 조각을 모두 감싸면 내용이 있는 것만 남겨도 깊이 × 글자 묶음만큼 생긴다(PR #2가 없앤 비용).
  - 쪼개진 인라인의 첫 조각과 마지막 조각(왼쪽·오른쪽 테두리가 있는 곳)은 그때 표시를 더해야 안다.
- **마진 상쇄와 float가 만나는 곳**이 레이아웃에서 가장 틀리기 쉽다. starfish-rs의 이 부분은 여러 번 고쳐진 코드다. FLOAT는 새로 설계하지 말고 오늘의 순서를 그대로 옮긴다.
- **그림자의 비용은 상자 수 × 페이지 크기다.** 6.4절의 시험을 넘는 페이지는 막지 않는다(M1의 글리프와 달리 화면 안의 일이다).
- `render`와 `layout`의 인자가 바뀌어 M1 테스트의 호출 70여 곳이 바뀐다. BASE와 ORDER의 PR에서 호출 말고 기대값이 바뀌었는지를 리뷰어가 본다.
- PIL이 없는 PC에서는 이미지 벡터를 다시 만들 수 없다. 만든 것을 커밋하므로 시험은 돈다.
- C++ 엔진(LGPL)의 코드·주석·표를 옮기지 않는다. JPEG의 양자화·허프만 기본표는 파일에 들어 있으므로 필요 없다.
