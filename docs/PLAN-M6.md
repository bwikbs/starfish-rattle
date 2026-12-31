# M6 계획

CSS grid, 그리고 flex와 grid의 `order`를 넣는다. 까닭은 PLAN-M5.md 9.6절이다: 385쪽 가운데 272쪽이 맞고, grid만으로 12쪽, `order`만으로 2쪽이 더 맞게 된다. 시작점은 `039b8e6`, 레퍼런스는 starfish-rs의 `8866dd1`이고, 둘이 Chrome과 다르면 Chrome을 따른다.

- **(측정)** 은 2026-12-31에 이 PC에서 돌려 본 것이다. Chrome은 159 headless로, 여기서 새로 쓴 작은 페이지만 그렸다. 페이지의 수는 385쪽의 HTML과 CSS에 규칙을 맞추어 보는 스크립트로 셌다(폭 800, 그리지 않았다). **(V-M5)** 는 PLAN-M5.md 9.6절이 Chrome으로 센 것, **(추정)** 은 추정, **(읽음)** 은 코드를 읽은 것이다. 표시가 없는 것은 결정이다.
- 진행 규칙, 방언, 완료 기준은 PLAN.md 2.3절, 4.1절, 7절 그대로다.

## 1. 범위

### 1.1 무엇이 페이지에 있는가

`display: grid`가 글에 있는 쪽은 51이고, **grid가 보이는 쪽은 25**다(측정. V-M5도 25). 나머지 26쪽에서는 그 규칙에 맞는 요소가 없거나(거의 틀의 쓰지 않는 규칙) flex가 이긴다. 숨은 grid만 있는 쪽은 0이다.

| 이긴 값이 쓰는 것 (측정) | 25쪽 | 12쪽(V-M5) | | 25쪽 | 12쪽(V-M5) |
|---|---:|---:|---|---:|---:|
| `grid-template-columns` | 24 | 12 | `grid-template-rows` | 7 | 5 |
| `fr` | 23 | 12 | `grid-auto-rows`(모두 `min-content`) | 6 | 2 |
| `minmax()` / `minmax(0, ..)` | 19 / 14 | 12 / 8 | `auto` 트랙 / 고정 트랙 | 5 / 5 | 2 / 0 |
| 틈 | 16 | 7 | 이름 있는 줄 / `%` 트랙 | 3 / 2 | 2 / 1 |
| `min-content` / `max-content` | 12 / 6 | 둘에 7 | `auto-fit` / `auto-fill` | 2 / 1(빈 grid) | 둘에 3 |
| 이름으로 놓기 / 영역 | 9 / 6 | 7 / 5 | `justify-self` / `align-items` | 2 / 2 | 1 / 1 |
| 줄 번호(가장 큰 것 7) | 7 | 3 | `justify-items`, `align-content`, `fit-content()`, `repeat(수)`, 열로 흐르기 | 1씩 | 0, 0, 0, 1, – |

`subgrid`, `dense`, masonry, `span`, 음수 줄, `inline-grid`, 셀이나 float 안의 grid, `rtl`은 **0쪽**이다. V-M5의 수와 한두 쪽 다른 줄이 있는 것은 V-M5가 진 규칙의 값도 셌기 때문으로 본다(추정). V-M5의 `align-self` 2쪽은 다시 나오지 않았다: 그 선언은 flex의 자식에 걸린다.

**모양 (측정).** grid 69개, 한 쪽에 많아야 34개. 아이템은 가운데 값 3, 가장 많게 7,793. 열은 많아야 6, 적은 행은 많아야 3. grid가 grid에 겹친 깊이는 23쪽에서 1, 한 쪽씩 2와 6이고, flex와 섞이면 9까지다.

**아이템 (쪽, 측정).** 블록 17, flex 11, 빈 상자 8, grid 7, inline인 요소 7, 표 1, 맨글자 1. 이미지, 폼 컨트롤, `absolute`, float, `display: contents`가 아이템인 쪽은 0이다. 아이템에 걸린 것: 마진 16, `relative` 14, `min-width` 8, `z-index` 6, `min-height` 6, `max-width` 4, `overflow` 3, `auto` 마진 1, `order` 0.

**더해 가면 갖추는 쪽:**

| | 25쪽 (측정) | 12쪽 (V-M5) |
|---|---:|---:|
| 고정, `fr`, `minmax()`, `auto`, `%`, `repeat(수)`, 내용 크기, 틈, 자동 행 | 4 | 0 |
| + 줄 번호와 `span` | 10 | 2 |
| + 영역과 이름 | 17 | 8 |
| + 정렬과 `auto` 마진 | 21 | 9 |
| + `auto-fit`, `auto-fill` | 23 | **12** |
| + `fit-content()`, 열로 흐르기 | **25** | 12 |

12쪽이 어느 쪽인지는 남아 있지 않다. V-M5의 수에 맞는 묶음이 150가지라 그 열은 내가 다시 세지 못했고, 기능의 수가 어긋나지 않는지만 보았다.

**`order` (측정).** 글에 있는 쪽 55, 보이는 flex의 자식에 걸린 쪽 7, 그 가운데 **순서가 바뀌는 쪽 3**. 값은 0, 1, 2, 4, 99이고 grid에는 0쪽이다.

### 1.2 넣는 것

1. `order`: flex와 grid의 자리, 줄바꿈, 칠하는 순서.
2. `display: grid`와 `inline-grid`. 1.1절의 트랙 전부와 CSS Grid 1의 12절(트랙의 크기).
3. 놓기: 줄 번호, 음수 줄, `span`, 이름, 영역, 행이나 열로 자동(`dense` 없이). 첫 줄 앞과 마지막 줄 뒤의 암시 트랙.
4. 정렬: `justify-items`, `justify-self`, `align-content`, 묶음 속성 `place-*`. 있는 `justify-content`, `align-items`, `align-self`, `gap`을 grid도 읽는다. `auto` 마진, 늘이기, 첫 바탕줄.
5. 묶음 속성 `grid-area`, `grid-row`, `grid-column`, `grid-template`, `grid`, 옛 이름 `grid-gap`, `grid-row-gap`, `grid-column-gap`.

음수 줄, `span`, `inline-grid`, `place-*`는 보이는 grid에 걸린 쪽이 0이지만 넣는다. 25쪽 가운데 5쪽이 `span`을, 3쪽이 음수 줄을, 2쪽이 `place-*`를 글에 적었고(측정. 걸리지 않거나 다른 규칙에 진다), 같은 함수의 몇 줄이다.

### 1.3 넣지 않는 것과 이유

| 뺀 것 | 쪽 | 이유 |
|---|---:|---|
| `dense`, `subgrid`, masonry | 0 | `dense`가 붙은 `grid-auto-flow`는 `dense`를 뺀 것으로 읽는다 |
| `absolute`인 자식의 `grid-area` | 0 | 영역이 아니라 grid의 패딩 상자를 본다. 지금의 규칙 그대로다 |
| `last baseline`, 열의 바탕줄 | 0 | `end`와 `start`로 둔다 |
| 아이템인 이미지의 `stretch`를 `normal`과 가리기 | 0 | 둘 다 늘이지 않는다. 이미지가 아이템인 쪽이 없다 |
| `rtl`에서 열의 방향 | 0 | `rtl` 자체가 없다 |
| `safe` / `legacy` | 0 / 재지 않음 | 그 선언을 버린다. 지금 flex와 같다 |
| `@supports`, `@layer`, `@container` 안의 grid | **0** | 파서가 읽지 않는다. 읽지 않아도 25쪽 모두 grid가 보인다(측정) |
| `min(100%, 400px)`처럼 퍼센트와 길이를 섞는 함수 | 0 | 지금도 버린다 |

### 1.4 알면서 두는 차이

- 행의 템플릿이 없는 grid에서 Chrome은 음수 줄을 얼마를 적든 첫 줄의 바로 앞 하나로 본다: `grid-row: -1000`이면 행이 둘이다. 템플릿이 하나라도 있으면 그 수대로 만든다(둘 다 측정). 우리는 늘 그 수대로 만든다.
- 줄 번호와 `repeat()`가 10,000을 넘으면 Chrome과 다르다(2절).
- `<fieldset>`에 건 grid를 Chrome은 안의 상자로 옮겨 배치한다(측정). 우리는 지금 flex에 하는 대로 두고, 그것이 같은지는 재지 않았다. 쪽은 0이다.

### 1.5 Chrome의 규칙: 트랙의 크기 (모두 측정)

이 표들이 시험이다. `A`는 최소 폭 70, 최대 폭 100, `B`는 20과 40인 아이템이고 컨테이너는 300이다.

| 열 | 결과 | | |
|---|---|---|---|
| `auto auto` | 180 120 | 같은 것을 폭 100 / 50에 | 75 25 / 70 20 |
| `min-content max-content auto`에 A 셋 | 70 100 130 | `0fr 1fr` | 70 230 |
| `1fr 1fr`, 첫 아이템의 최소 폭 200 | 200 100 | 같은 것이 `minmax(0,1fr) 1fr` | 150 150 |
| `fit-content(80px / 50px / 200px) auto` | 80 / 70 / 100, 나머지 | `minmax(100px,50px) 1fr` | 100 200 |
| `minmax(auto,50px) auto` / 그 아이템의 `width: 90px` | 50 250 / 90 210 | `minmax(min-content,50px) auto` | 70 230 |
| `.2fr .3fr`, 내용이 작음 | 60 90 | `10% 90%`, 틈 10 | 30 270(넘친다) |
| `repeat(4, minmax(50px,100px))` | 75씩 | `calc(10% - 50px) auto` | 0 300 |

| 여러 트랙에 걸친 아이템 (최소 100, 최대 160) | 결과 |
|---|---|
| `auto auto` / `50px auto`에 최대 100인 것 / `min-content max-content` | 80 80 / 50 50 / 50 110 |
| `auto 1fr` / `1fr 2fr`에 최소 400인 것 | 0 300 / 100 200. **`fr`에 걸치면 자동 최소는 0이다** |
| `minmax(10px,30px) auto` / `minmax(10px,max-content) auto` / 같은 것과 `max-content` | 30 130 / 40 120 / 10 150 |
| 40과 10인 두 `auto` 위로 100 | 65 35. 남는 60을 똑같이 |

**아이템의 최소 기여**(`1fr 1fr`, 내용 200): `overflow: hidden`이나 `min-width: 0`이면 150 150, `min-width: 170px`이면 170 130, `width: 200px`이면 `overflow`와 상관없이 200 100, `max-width: 160px`이면 160 140, `width: 50%`이면 200 100이고 상자는 그 트랙의 절반이다. 마진, 테두리, 패딩은 더하고, 퍼센트인 마진과 패딩은 이때 0이다. 음수 마진은 뺀다. 이미지에 `max-width: 100%`면 최소가 0이다. 표와 `<input>`은 자기 폭이지만 `width: 100%`인 `<input>`은 0이다.

**1/64px로 자르는 법:**
- `fr`: `f32`로 계산하고 버린 나머지를 다음 `fr` 트랙으로 넘긴다. `fr = 남은 폭 / max(합, 1)`, `v = fr * 계수 + 나머지`, 크기는 `v`의 내림. 폭과 계수를 섞은 1,800가지에서 **모두 같다**. `f64`로 하면 1,052, 나머지를 버리면 304가지만 같다.
- 그 밖에 똑같이 나누는 것(`auto`를 늘이기, 상한까지 키우기, 걸친 아이템)은 정수로, 트랙마다 `남은 것 / 남은 트랙 수`다. 100을 셋으로 나누면 33.3281, 33.3281, 33.3438이고 뒤의 것이 크다.

**행과 정해지지 않은 높이:**

| | |
|---|---|
| `1fr 2fr`, 높이 `auto`, 내용 10과 30 | 15 30 |
| `auto 1fr auto`, `min-height: 100px`, 내용 10, 20, 30 | 10 60 30 |
| `1fr 1fr`, `max-height: 40px`, 내용 10과 50 | 10 50. 컨테이너만 40 |
| `50% 50%`, 높이 `auto`, 내용 10과 30 | 20 20. `auto`로 한 번 재어 얻은 40의 절반씩. **컨테이너는 40 그대로다** |
| `row-gap: 10%`, 같은 것 | 틈 4, 컨테이너는 40이고 넘친다 |
| `min-content 1fr`에 두 행에 걸친 100 | 10 90 |
| `min-content min-content`에 같은 것 | 45 55 |
| 자동 행 `20px 30px`, 템플릿 뒤 / 첫 줄 앞 | 처음부터 되풀이 / 거꾸로 되풀이 |
| 아이템의 `height: 50%`, 자동 행 | 행은 `auto`로 재고(10) 상자는 그 절반(5) |
| 늘어난 아이템 안의 `height: 50%` | 듣는다. `align-self: start`면 듣지 않는다 |

**줄어드는 grid(float, `inline-grid`)**: 최대 폭이 `1fr 3fr`에 A, B면 400(100과 300), `minmax(0,1fr) 2fr`면 300, `50% 50%`면 140을 얻은 뒤 70씩, `auto auto`에 `gap: 10%`면 140 그대로이고 틈 14를 뺀 88과 38이다. 좁은 자리에서는 최소 폭까지: `1fr 1fr`이 60에서 90(70과 20). `repeat(auto-fill, 50px)`은 한 번만 되풀이한다.

### 1.6 Chrome의 규칙: 놓기 (모두 측정)

| 열 셋, 행 둘 | |
|---|---|
| 순서 | 둘 다 정해진 것 → 행이 정해진 것 → 나머지. 뒤로 돌아가지 않는다 |
| 행만 정해진 것이 다 차면 | 열을 더 만든다 |
| `span 5` / 줄 5 / 줄 -1 | 암시 열로 다섯 / 다섯 / 넷 |
| `-5`(첫 줄 앞) | 열이 하나 앞에 생기고, **자동으로 놓는 것은 거기서부터** 찬다 |
| `3/1` / `2/2` / `span 2/3` / `span 2/span 3` | 1/3 / 2번 하나 / 1/3 / `span 2` |
| `0`, `1.5` | 선언이 없는 것 |
| 없는 이름, `grid-area: zz` | 마지막 줄의 다음 줄. 열과 행이 둘씩 는다 |
| `zz/span 2` / `span zz` / `2/span zz` | 다섯 번째 줄부터 둘 / 하나 / 2에서 5까지 |
| `x 2`, `x -1`, `x 3`(둘뿐), `x -3` | 둘째 / 마지막 / 마지막 줄 다음 / 첫 줄 앞 |
| `[foo-start] .. [foo-end]`에 `foo` / 영역 `a`에 `a-start`, `a-end` | 그 사이 / 그 줄 |
| `grid-area: 1/2/3`, `grid-row: a` / `grid-area: a` | 빠진 끝은, 시작이 이름이면 그 이름이고 아니면 `auto` |
| 이름의 대소문자 | **가린다.** 레퍼런스는 가리지 않는다 |
| 네모가 아닌 영역, 길이가 다른 줄 | 선언이 없는 것 |
| 영역이 템플릿보다 넓음 / 행의 템플릿이 없음 | 남는 것은 자동 트랙 |
| 겹치기 | 줄을 적으면 겹친다. 자동은 빈 칸만 |

`order`: 소수, `1px`은 없는 것이고 `calc(1 + 1)`과 `var()`는 된다. 넘는 수는 `i32`로 자른다. 같으면 문서의 순서다. 맨글자는 0. `row-reverse`와 줄바꿈은 정렬한 뒤의 것이다. **칠하는 순서도 `order`를 따르고, `z-index`가 그보다 먼저다. `absolute`인 자식은 `order`를 무엇으로 적어도 0이다.** flex와 grid가 같다.

### 1.7 Chrome의 규칙: 정렬과 아이템 (모두 측정)

| | |
|---|---|
| `normal`, `stretch` | 트랙을 채운다. `width`나 `max-width`가 있으면 거기까지고 앞에 붙는다 |
| `start`, `end`, `center`, `flex-*`, `self-*`, `left`, `right` | 내용의 최대 폭(트랙 안에서)이나 내용의 높이. 넘치면 `center`와 `end`는 앞으로도 넘친다 |
| `auto` 마진 | `*-self`보다 먼저다. 늘이지 않는다. 넘치면 0 |
| 마진 | 트랙 안쪽이고 합쳐지지 않는다. 퍼센트는 트랙의 폭에서 |
| `space-between` 등 | 트랙에 틈을 더한다. 걸친 아이템은 그 틈도 덮는다. 넘치면 `start`, `end`와 `center`는 앞으로 넘친다. 트랙이 하나면 `space-between`은 앞, `space-around`는 가운데 |
| `justify-content`가 `normal`, `stretch` / 그 밖 | `auto` 트랙이 늘어난다 / 늘지 않는다 |
| `auto-fill` | 틈까지 넣어 들어가는 만큼, 적어도 하나. 0px은 1px로 친다. `minmax(80px,1fr)`은 80으로 센다. `min-height`면 넘을 때까지 센다 |
| `auto-fit` | 빈 트랙은 0이고 **그 옆의 틈도 없어진다** |
| `auto-fill`에 `1fr`이나 `auto`가 함께 | 선언이 없는 것. `minmax(20px,1fr)`은 된다 |
| 표 | 트랙을 채운다. 자기 열보다 좁아지지 않는다 |
| 단추, `<input>`, `<select>` / `<textarea>`에 `width` | 트랙을 채운다 / 자기 폭 |
| 이미지, `<svg>`, `<iframe>`, `<canvas>` | 자기 크기로 앞에 붙는다. 비율만 있는 `<svg>`는 폭을 채운다 |
| 맨글자, inline인 요소, float | 한 덩어리가 아이템 하나. 빈칸만 있으면 없다. 사이의 주석은 나누지 않는다 |
| `z-index` | `static`인 아이템에도 듣는다. 아이템은 하나의 덩어리로 칠한다 |
| 바탕줄 | 한 행의 아이템끼리 맞추고 그만큼 행이 높아진다. 여러 행에 걸치면 첫 행에서 |
| `inline-grid`, flex 안의 grid의 바탕줄 | 첫 행의 첫 아이템의 것, 비었으면 아래 끝 |
| 컨테이너 | float 옆으로 들어가고 자기 마진은 밖과 합쳐진다. 아이템의 마진은 안에 남는다 |

## 2. 한도와 시간

**Chrome의 한도(측정):** 한 축에 10,000,000트랙이다. `grid-row: 20000000`은 그 줄이 되고 4.8초가 든다. `repeat(100000, .1px)`은 십만 열이다.

줄 번호는 페이지가 적으므로 아이템 하나로 큰 grid가 된다. 우리의 한도는 넷이고, 넘으면 자르고 넘어간다.

| 무엇 | 한도 | 넘으면 |
|---|---:|---|
| 줄 번호, `span`, 템플릿과 `auto-fill`의 트랙(한 축) | 10,000 | 거기까지 |
| 한 grid의 행에서 `span`의 합 | 1,000,000 | 그 뒤의 아이템은 `span 1` |
| 한 페이지가 잰 트랙과, 아이템을 놓으며 본 행의 합 | 20,000,000 | 그 뒤의 grid는 앞의 두 한도가 20이고, `auto-fill` 행의 수는 잴 때의 것이며, 첫 자리가 차 있는 아이템은 모두의 아래(행이 정해졌으면 오른쪽)로 간다 |
| grid 속성 하나의 값 | 64 KB(`vars.rs`의 `MAX_VALUE`) | 선언을 버린다 |

자동으로 생기는 행에는 한도가 없다. 아이템의 수를 넘지 못한다(실제로 7,793행인 쪽이 있을 수 있다).

**시간이 제곱이 되는 곳과 피하는 법.** 작은 시험 프로그램을 두 컴파일러로 돌렸다(측정. rustc / Rattle `-O3`, 답이 같다):

| 일 | 레퍼런스 | 우리 | 입력 | 시간 | 메모리 |
|---|---|---|---|---:|---:|
| 빈 칸 찾기 | 칸의 표를 한 칸씩 | 행마다 찬 열의 범위. 맞닿으면 합친다 | 자동 아이템 10만 | 0.00 / 0.00초 | 7 MB |
| | | | `span 1000 / span 10` 10만 | 0.06 / 0.02초 | 76 MB |
| | | | 높이 994~1,000인 것 1,000 | 0.05 / 0.03초 | 3 MB |
| | | | 줄을 적은 2만과 걸친 8만 | 0.05 / 0.05초 | 6 MB |
| 걸친 아이템 나누기 | 아이템마다 트랙 전부 | 걸친 트랙만 | 10만 아이템, 1만 트랙 | 0.00 / 0.00초 | 6 MB |
| `fr` 구하기 | 트랙이 하나 빠질 때마다 처음부터 | 내용 / 계수로 정렬해 한 번 | 10만 트랙 | 0.00 / 0.01초 | 5 MB |
| 한도만큼의 트랙 | – | – | 10,000트랙 grid 2,000개 | 0.48 / 0.52초 | 2 MB |

- 칸의 표 없이 찾는 법은 한 칸씩 찾는 것과 무작위 grid 3,000개에서 답이 모두 같다(측정). 어떤 행 `r`에서 모든 열이 막혔으면, 막은 것들이 있는 행 가운데 가장 위의 다음 행으로 바로 간다.
- **겹친 grid.** 지금 flex가 하는 대로 한다(읽음): 열은 `content_widths`만 묻고 이것은 아무것도 놓지 않으며 `Memo::widths`에 남는다. 그다음 아이템마다 그 열의 폭에서 높이를 `measure` 한 번, `Place` 한 번. `measure`의 답은 `Memo::measured`에 하나 남으므로 겹마다 같은 폭을 다시 물으면 안을 보지 않는다. 그래서 잰 상자는 많아야 상자 수 × 깊이이고 PLAN-M2.md 3.4절의 약속 그대로다. 새 캐시는 두지 않는다.
- 퍼센트인 행은 트랙만 두 번 셈한다. 아이템을 다시 재지 않는다.

## 3. 설계와 인터페이스

### 3.1 흐름

1. **스타일.** 트랙 목록, 줄, 영역은 `GridStyle` 하나에 두고 `Rc`로 든다. 없는 요소는 `None`이다.
2. **상자.** `boxtree`는 flex와 똑같이 자식을 블록으로 만든다. `is_flex`가 하던 일 가운데 "자식이 아이템이다"는 새 `holds_items`로 묻는다. `order`는 **여기서 자식을 안정 정렬**하는 것으로 끝난다: 배치와 칠하기가 모두 `children`의 순서를 따르므로 다른 곳은 고치지 않는다. `absolute`인 자식의 열쇠는 0이다.
3. **놓기** → **열**(`content_widths`로) → **아이템의 높이**(`measure`) → **행** → **정렬** → `Place`면 `layout_block`에 영역의 크기를 `containing`으로, 늘어난 크기를 `Given`의 `width`와 `height`로 준다.
4. 모든 트랙 셈은 1/64px의 정수(`i64`)다. `EPSILON`이 없고 1.5절의 나누는 법이 그대로 정수 나눗셈이다. `fr`만 `f32`다.

### 3.2 `ComputedStyle`의 자리

지금 정확히 520바이트라 빈자리가 없다(측정). `box_shadow`를 `Option<Rc<BoxShadow>>`로 바꾸면 16이 비고, `order: i32`와 `grid: Option<Rc<GridStyle>>`을 넣고 **512**다(측정. rustc). 고치는 곳은 `effects.rs`와 `properties.rs`의 세 줄, 읽는 곳 넷이다.

### 3.3 시그니처

```rust
// style/src/computed.rs
pub struct ComputedStyle { /* .. */ pub order: i32, pub grid: Option<Rc<GridStyle>> }
pub enum JustifyContent { Normal, /* 있는 여섯 */ }     // flex는 Normal을 FlexStart로 본다. `stretch`도 Normal

// style/src/grid.rs (새것)
pub enum Breadth { Length(Length), MinContent, MaxContent, Auto, Fr(f32) }
pub struct TrackSize { pub min: Breadth, pub max: Breadth, pub cap: Option<Length> }  // cap: `fit-content()`
pub struct TrackList {
    pub tracks: Vec<TrackSize>,
    pub names: Vec<(usize, String)>,         // 줄과 이름, 줄의 순서로
    pub repeat: Option<AutoRepeat>,          // `auto-fill`, `auto-fit`: 어느 트랙 앞에, 무엇을
}
pub enum GridLine { Auto, Number(i32), Span(u32), Name(String, i32), SpanName(String, u32) }
pub struct Area { pub name: String, pub columns: Range<u32>, pub rows: Range<u32> }
pub struct GridStyle {
    pub columns: TrackList, pub rows: TrackList,
    pub auto_columns: Vec<TrackSize>, pub auto_rows: Vec<TrackSize>,
    pub areas: Vec<Area>, pub by_column: bool,
    pub align_content: JustifyContent, pub justify_items: AlignItems,
    pub justify_self: AlignSelf, pub column: [GridLine; 2], pub row: [GridLine; 2],
}

// layout/src/grid.rs, grid/{place,tracks}.rs (새것)
pub(crate) fn layout_grid<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, limits: Limits, pass: Pass, cx: &Cx<M>) -> Content;
pub(crate) fn grid_widths<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, cx: &Cx<M>) -> ContentWidths;
fn place(items: &[Want], explicit: [u32; 2]) -> (Vec<[Range<u32>; 2]>, [u32; 2]);
fn size_tracks(tracks: &mut [Track], room: Room, gap: i64, items: &[Need]);   // Need: 범위, 최소, min-content, max-content

// layout/src/boxtree.rs
pub(crate) fn is_grid(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool;
pub(crate) fn holds_items(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool;   // flex나 grid
```

- `Display`에 `Grid`와 `InlineGrid`가 는다. `size_tracks`는 필요한 수를 미리 받으므로 클로저도 `dyn`도 없다. 범위의 목록, `Rc`에 든 스타일의 비교, 정렬은 위의 시험 프로그램이 두 컴파일러를 지났다(측정). 위의 시그니처를 그대로 컴파일해 보지는 않았다.
- 덤프의 스타일 줄에는 초깃값이 아닐 때만 `order`와 `grid`를 적는다. 있는 골든이 바뀌지 않는다. 배치의 덤프는 그대로다.
- **flex와 표에서 그대로 쓰는 것:** `content_widths`, `outer_widths`, `measure`, `width_limits`, `height_limits`, `gap`, `replaced_size`, `clips`, `cuts_picture`, 표의 최소 폭과 `captions_height`, `move_relative`. `flex.rs`의 `justified()`는 틈을 구하는 부분만 두 곳이 함께 쓴다. 아이템의 구조체는 나누지 않는다: flex의 것은 주축과 교차축이고 grid의 것은 영역이다.
- **`is_flex`를 부르는 곳(읽음):** `boxtree.rs` 445, 555, 1048, 1097, `inline/align.rs` 633, 640, `block.rs` 261, 614, `cascade.rs` 221, 309, `controls.rs` 251, `order.rs` 252는 `holds_items`가 되고, `boxtree.rs` 943, `block.rs` 156, 432, `flex.rs` 568, `intrinsic.rs` 67은 하나씩 본다. 빠뜨린 곳이 가장 있을 법한 잘못이다.

### 3.4 레퍼런스에서 옮길 것

| 파일 | 줄 | |
|---|---:|---|
| `layout/src/tracks.rs` | 360 | **옮긴다.** 단계와 시험이 명세 그대로다. 고칠 것: `&mut dyn FnMut`, 아이템마다 트랙 길이의 `Vec` 둘, `span`마다 아이템 전부를 거르기, `fr`을 되풀이로 찾기, 1/64px로 자르지 않음 |
| `layout/src/grid.rs` | 1,324 | 모양만 따른다. 틀린 것: 첫 줄 앞의 트랙이 없다, `auto-fit`의 빈 트랙에 틈이 남는다, 행의 틈의 퍼센트를 폭에서 얻는다, 바탕줄이 없다, 트랙이 1,000까지다. 느린 것: 칸의 표, 폭마다의 캐시. 0쪽인 masonry와 `subgrid`는 옮기지 않는다 |
| `style/src/grid.rs` | 493 | 파서를 옮긴다. 이름을 모으는 `thread_local`은 `String`으로, 소문자로 바꾸지 않는다 |

## 4. 작업 패키지

**한 번에 하나만** 돌린다. 줄은 시험을 포함한 추정이다. 맞는 쪽은 비교를 고친 뒤의 수다(5절 5번). 고치기 전으로는 7을 뺀다.

| 순서 | 패키지 | 줄 | 먼저 | 그때 맞는 쪽(지금 279. 추정) |
|---:|---|---:|---|---:|
| 1 | ORDER | 150 | – | **281** |
| 2 | TRACKS | 1,300 | ORDER | 283 |
| 3 | AREAS | 400 | TRACKS | **289** |
| 4 | ALIGN | 500 | TRACKS | **293** |
| 5 | V-M6 | 250 | 전부 | 검증 |

합계 약 2,600줄. 어디서 멈추어도 `main`은 옳다: 아직 읽지 않는 속성은 지금처럼 없는 선언이다. AREAS가 없을 때 이름으로 놓는 9쪽은 틀린 채로 다르게 틀린다.

**ORDER.** 소유: `style/src/{computed,properties,effects}.rs`, `layout/src/boxtree.rs`, `engine/src/dump.rs`.
- 첫 커밋은 `box_shadow`를 `Rc`로(그림이 그대로), 둘째가 `order`.
- 시험: `order_sorts_items_stably_along_the_main_axis`, `order_sets_paint_order_and_abs_children_count_as_zero`, `order_and_flex_flow`의 `order`. 새로: 1.6절의 `order` 전부, 넘는 수, 목록의 번호는 문서의 순서로 남는다.

**TRACKS.** 소유: `style/src/{grid,computed,properties,cascade,controls,lib}.rs`(`grid.rs`가 새것), `layout/src/{grid,boxtree,block,intrinsic,flex,lib}.rs`, `layout/src/grid/{place,tracks}.rs`, `layout/src/inline/{align,place}.rs`, `paint/src/order.rs`, `engine/src/dump.rs`.
- `display: grid`, 트랙, `repeat(수)`, 자동 행과 열, 틈, 줄 번호와 `span`, 행으로 자동 놓기, 늘이기와 자동 최소, 줄어드는 폭, 2절의 한도.
- 시험(style): `display_grid_and_inline_grid`, `track_lists`, `grid_template_columns_*` 열, `grid_template_rows_none`, `grid_column_{longhands,range,span}`, `grid_row_single_and_negative`, `grid_area_four_line_form`, `grid_props_not_inherited`. (layout): `flexible_tracks_hold_their_items`, `content_tracks_grow_to_their_limits`, `auto_tracks_hold_the_items_boxes`, `implicit_tracks`, `border_box_container_height_holds_the_padding`, `grid_fixed_2x2`, `grid_fr_thirds`, `grid_fr_thirds_with_column_gap`, `grid_px_then_fr_fills`, `grid_repeat_equals_fr`, `grid_percent_track`, `grid_gap_adds_spacing`, `grid_minmax_*` 셋, `grid_max_content_column_sized_to_item`, `grid_auto_column_max_content`, `grid_auto_placement_wraps_implicit_row`, `grid_auto_skips_explicitly_placed_cell`, `grid_fixed_row_no_room_adds_a_column`, `grid_explicit_column_span`, `grid_row_placement_explicit`, `grid_row_span_two`, `grid_implicit_row_auto_height`, `grid_container_auto_height`, `grid_nested`, `grid_inline_children_blockify_into_separate_cells`, `grid_item_keeps_inter_word_space`, `grid_item_with_its_own_height_is_not_stretched`, `grid_stretch_respects_max_size`, `grid_stretch_default_no_regression`, `grid_image_keeps_its_aspect_ratio`, `grid_item_backgrounds_paint_at_their_cells`, `grid_no_regression_non_grid_page`. 기대값은 Chrome과 다르면 Chrome의 것으로.
- 새로: 1.5절의 표 전부, 1.6절의 줄 번호, `every_box_is_placed_once`와 `deep_containers_take_linear_time`에 grid를, 1.7절의 아이템의 종류.

**AREAS.** 소유: `style/src/{grid,properties}.rs`, `layout/src/grid.rs`, `layout/src/grid/place.rs`.
- 영역, 이름 있는 줄, `grid-template`, `grid`. 시험: `grid_template_areas_basic`, `grid_template_areas_dot_and_none`, `grid_template_shorthand`, `grid_area_name_form`, `shorthands`, `grid_named_area_*` 셋, `grid_area_height_is_the_items_containing_block_height`. 새로: 1.6절의 이름의 줄 전부.

**ALIGN.** 소유: AREAS의 것에 `style/src/computed.rs`, `layout/src/{flex,grid}.rs`, `layout/src/grid/tracks.rs`.
- 정렬 속성 전부, `auto` 마진, 바탕줄, `auto-fill`과 `auto-fit`, `fit-content()`, 열로 흐르기. AREAS와 순서를 바꾸어도 된다. AREAS가 6쪽이라 먼저다.
- 시험: `grid_align_content_values`, `grid_justify_items_values`, `grid_justify_self_and_align_self`, `grid_align_props_not_inherited`, `grid_template_auto_{fill,fit}_parsed`, `grid_align_content_center_definite_height`, `grid_align_items_end_on_grid`, `grid_align_self_overrides_container`, `grid_auto_width_non_stretch_both_axes`, `grid_justify_align_items_center`, `grid_justify_content_*` 넷, `grid_justify_self_*` 둘, `grid_auto_fill_{count,exact}`, `grid_auto_fit_collapse`, `grid_fit_content_caps_column`, `abs_children_of_flex_and_grid_sit_where_a_sole_item_would`(`grid-area`를 뺀 것). 새로: 1.7절의 표 전부.
- 옮기지 않는 시험: `grid_auto_flow_dense_flag`, `grid_dense_backfill`, `grid_sparse_no_backfill`(뒤의 것은 새로 쓴 표에 있다).

**V-M6.** 소유: `tool/`의 새 스크립트와 `tests/golden/m6`. 구현하지 않은 에이전트가 5절 전부를 한다.

## 5. 검증

공통 기준은 M5와 같다(`cargo test`, `tool/rattle.sh test`, `check-dialect.sh`, `diff-builds.sh`, 지금까지의 모든 골든. `grid`와 `order`가 없는 페이지는 한 바이트도 바뀌지 않는다). M6의 조건:

1. **Chrome 골든**(`tests/fixtures/m6`, `tool/m6-pages.txt`). 배경색이 있는 상자뿐이고 자리는 정수 픽셀이다. 모두 **다른 픽셀 0**이다.

   | 페이지 | 보는 것 | 패키지 |
   |---|---|---|
   | `order` | flex의 방향, 줄바꿈, 겹친 상자의 순서 | ORDER |
   | `tracks` | 1.5절. 걸친 아이템, 행, 겹친 grid와 flex, 표 | TRACKS |
   | `places` | 1.6절의 줄과 이름 | TRACKS, AREAS |
   | `align` | 1.7절 | ALIGN |

2. **무작위로 Chrome과 비교**(`tool/m6-random.py`). 트랙 1~5개(모든 종류), 틈, 아이템 0~12개(크기, 마진, `span`, 줄, `overflow`, `order`), 높이와 폭이 있거나 없거나, grid나 flex를 한 겹 안에. 정수와 소수 폭. Chrome의 `getBoundingClientRect`와 `starfish dump layout`의 자리를 1/64px까지 견준다. 3,000쪽에서 1.3절과 1.4절의 것 말고 다른 쪽 **0**. 씨앗을 적어 둔다.
3. **적대적인 입력**(`cap.sh 1G`, 두 빌드, 너비 800. 모두 6초와 700 MB, 추정한 상한이다. V-M6가 조인다):

   | 한도 | 입력 |
   |---|---|
   | 줄 번호 | `grid-row: 1000000`, `-1000000`, `99999999999`, 그런 grid 10만 개 |
   | 템플릿 | `repeat(100000, 1px)`, `repeat(auto-fill, .01px)`, 이름이 1만 개, 그런 grid 1만 개 |
   | `span` | `span 100000`인 아이템 10만 개, 열과 행 둘 다 |
   | 아이템 | 한 grid에 10만 개, 자동 / 한 행 / 한 열 / 1만 트랙에 걸침 |
   | `fr` | `grid-auto-rows: 1fr`에 높이가 모두 다른 10만 개, 높이는 정해져 있음 |
   | 겹치기 | grid 500겹, 겹마다 `1fr`, `auto`, `min-content`. grid와 flex를 번갈아. 겹마다 높이 `50%`. 잎이 둘씩인 것 |
   | 합 | 1만 트랙인 grid를 500겹으로 20줄 |
   | `order` | 자식 10만 개가 거꾸로, `i32`의 끝 |
   | 값 | `1e39fr`, `calc()`의 무한과 NaN, `minmax(1e39px, -1px)`, 영역 문자열 1 MB |

4. **속도.** grid가 없는 쪽의 시간과 메모리의 합이 1% 넘게, 385쪽의 합이 5% 넘게 늘지 않는다.
5. **385쪽.** 네트워크를 끊고 PLAN-M4.md 5절 5번대로만 그린다. 엔진과 Chrome 모두 `alone.sh` 안에서만 부른다.

   ```sh
   cap.sh 3G timeout 1500 bash alone.sh python3 pages.py ours links PROGRAM NAME
   ```

   **비교를 먼저 고친다.** 지금은 Chrome에 DejaVu만 주므로 Arial인 글 칸이 179px이고 우리는 185px이다(PLAN-M5.md 9.6절). 그렇다고 PC의 글꼴을 주면 글자가 모두 달라진다. 대신 **글자는 DejaVu Sans 그대로이고 평균 폭과 가장 넓은 폭의 수만 Liberation Sans의 것인 `Arial`** 을 Chrome에만 하나 더 준다. `OS/2`의 `xAvgCharWidth`와 `head`의 `xMin`, `xMax`, 그리고 `name`만 바꾼다(보통과 굵은 것). 재어 보았다(측정):

   | | DejaVu만 | 그 `Arial`도 | PC의 글꼴 |
   |---|---:|---:|---:|
   | `<input>` / `size=10` / `size=30` | 179 / 109 / 249 | **185 / 105 / 265** | 185 / 105 / 265 |
   | 굵은 칸 / 20px인 칸 | 201 / 257 | **187 / 273** | 187 / 273 |
   | `monospace` / `DejaVu Sans`인 칸 / `<textarea>` | 178 / 179 / 182 | 178 / 179 / 182 | 178 / 179 / 182 |
   | 글 48줄(크기 넷, 굵기와 기울기, 가족 넷)의 그림 | – | **한 픽셀도 같다** | 다르다 |

   이것이 진짜 차이를 숨기지 않는 까닭: 칸의 폭을 무시하거나 우리 쪽에 맞추지 않고, Chrome이 자기 규칙으로 PC에서와 같은 폭을 낸다. 우리가 틀리면 그대로 틀리게 보인다. 검증하는 사람은 다음을 남긴다.
   - 글꼴은 스크립트가 그 자리에서 만들고 저장소에 넣지 않는다. 위의 표를 먼저 되풀이한다.
   - **M6 앞의 `039b8e6`을 고친 비교로 다시 센다.** 272가 279쯤이 되어야 한다. 판정이 바뀐 쪽마다 글 칸이 있는지 보고, 없는데 바뀌었거나 맞던 쪽이 틀리게 되었으면 멈추고 원인을 밝힌다.
   - 뒤의 모든 수를 그 279와 견준다. PLAN-M5.md의 수와 섞지 않는다.

   통과: 전보다 나빠진 쪽이 없고(있으면 원인을 밝힌다), 맞는 쪽이 ORDER 뒤에 281, 끝에 **293**쯤이다. grid가 보이는 25쪽 가운데 틀린 쪽마다 남은 원인을 센다. 이름과 글은 적지 않고 수만 적는다.

## 6. 소유자가 정할 것

1. **`dense`** (기본: 넣지 않는다). 0쪽이다. 넣으면 약 30줄이고, 되돌아가는 자리를 찾는 시간에 한도가 하나 더 필요하다(추정).
2. **트랙의 한도 10,000** (기본: 그대로). 하루의 분마다 한 행인 시간표(1,440)가 들어간다. 레퍼런스는 1,000, Chrome은 천만이다.
3. **`absolute`인 자식의 `grid-area`** (기본: 넣지 않는다). 0쪽이고 약 60줄이다(추정). 보통 문서보다 앱의 화면에서 쓴다.
4. **`box_shadow`를 `Rc`로** (기본: 한다). 520바이트의 한도를 올리지 않는 가장 작은 방법이다. 그림자가 있는 요소만 할당이 하나 는다.
5. **비교용 `Arial`** (기본: 만든다). 고르지 않으면 7쪽은 우리 탓이 아닌데 틀린 것으로 남는다.

## 7. 그다음

**다음은 이미지가 없을 때의 `alt` 글이다.** PLAN-M5.md 9.6절은 이미지가 없는 44쪽을 네트워크 탓으로 보았는데, 그 가운데 37쪽은 우리가 Chrome처럼 대신 그리는 것만으로 맞게 된다(9.5절). 줄은 시험을 뺀 추정이고, 쪽은 9.5절의 "없애면 맞는 쪽"이라 상한이다.

| 넣을 것 | 쪽 | 줄 | 필요한 것 |
|---|---:|---:|---|
| 없는 이미지의 상자: `alt` 글, 16px 아이콘, 테두리 | **37** | 150 | 없음 |
| `content: url()`과 `<img>`의 SVG 파일 | 5 + 2 | 250 | 있는 `<svg>` 그리기를 파일에도 |
| `<img align>` / `justify` | 4 / 4 | 60 / 100 | 없음 |
| 새 색(`oklch()`, `color-mix()` 등) | 4 | 200 | 색 공간 바꾸기 |
| `::marker`, 안쪽 기호, quirks 모드에서 목록 밖의 `<li>` | 2 + 2 | 120 | 없음 |
| `monospace`의 `ch`(9.5절) | 1 | 10 | 크기를 풀 때 글꼴 가족 |
| `rtl` | 4 | 800 | 따로 한 마일스톤 |

`rtl`을 뺀 여섯 줄이 약 890줄이고 292쪽에서 **350쪽쯤**이 된다(겹치는 쪽을 뺀 추정). 9.5절의 느린 쪽 둘은 고쳤다.

우리가 무엇을 만들어도 맞게 되지 않는 것: 진짜 그림이 있어야 하는 쪽(지금의 비교는 네트워크가 없다), `<iframe>`과 `<video>`의 1쪽, 비교의 탓인 5쪽(9.5절).

## 8. 위험

- **293은 추정이다.** 12쪽은 두 프로그램에서 grid를 **뺀** 그림으로 센 것이다. 넣은 뒤에 그 안의 글과 상자에서 다른 차이가 새로 보일 수 있다. 12쪽이 어느 쪽인지도 모른다. 그래서 TRACKS와 AREAS 뒤에도 25쪽만 한 번씩 센다.
- **페이지의 준비한 사본에는 스크립트가 없다.** 스크립트가 채우는 grid는 빈 것으로 셌다.
- 기능을 센 스크립트는 우리가 쓴 간단한 CSS 맞추기다. 폭 800에서만 보았고, 385쪽 가운데 큰 한 쪽은 속성을 줄여 셌다(grid는 없다).
- 한 아이템이 `fr`과 다른 트랙에 함께 걸친 것, 퍼센트인 행과 `min-height`가 만난 것은 재지 않은 조합이 많다. 무작위 비교가 그것을 찾는다.
- 2절의 시간은 놓기와 트랙의 셈만의 것이다. 아이템 10만 개를 재고 칠하는 시간은 flex와 비슷할 것으로 본다(추정).
- `is_flex`를 바꾸는 곳이 여섯 파일에 있다. 한 곳을 빠뜨려도 컴파일되고 드문 페이지에서만 보인다.

## 9. 결과

### 9.1 ORDER

**계획과 다른 것**

- **칠하는 순서가 Chrome과 다른 때가 있다. 고치지 않았다.** `z-index`가 같은 두 상자(`relative`, `absolute`, `z-index`, `opacity`)가 겹치면 우리는 명세대로 `order`로 정렬한 문서의 순서로 칠한다. Chrome은 두 상자가 **같은 컨테이너의 아이템이거나 그 아이템의 바로 아래 자식일 때만** `order`를 보고, 더 깊거나 컨테이너가 다르면 문서의 순서로 둔다(측정). 그 비교는 셋 이상이면 앞뒤가 맞지 않는다: `i`(order 2), 두 겹 안의 `u`, `b`(order 1)가 겹치면 `u`가 사이에 있어서 `i`가 `b`의 아래에 남는다. 이 규칙으로 쓴 삽입 정렬이, 사이에 다른 쌓이는 상자가 없는 두 상자 784가지와 세 상자 1,000가지를 모두 맞힌다. 따라 하려면 칠하기에 문서의 순서와 컨테이너를 따로 들어야 하고, 3.1절 2번의 "정렬은 한 번"과 맞지 않는다. 소유자가 정한다.
- 열린 `<details>`가 flex면 `<summary>`의 `order`만 듣는다. Chrome에서는 나머지가 상자 하나에 들어 있어 아이템이 아니다(측정).
- 페이지의 이름은 `flexorder`다. `order`는 M2의 페이지가 쓰고 있고 게이트는 이름으로 찾는다.
- `auto`는 틀린 값이다. 그것 말고는 `z-index`의 읽기를 그대로 쓴다. 그래서 `1.0`과 `1e3`이 통과하고 2^24를 넘는 가까운 두 수가 같아지는 것도 같다.

**`children`의 순서를 보는 곳이 그대로 맞는 까닭**(읽음. 줄마다 Chrome과 같은지도 보았다)

| 곳 | 까닭 |
|---|---|
| 목록의 번호 | 정렬하기 전에 문서의 순서로 센다. CSS 카운터는 없다 |
| `holders`(`boxtree.rs`, `absolute.rs`, `clip.rs`) | inline인 요소와 그것을 보는 `absolute`는 늘 한 아이템 안에 있고, 정렬은 아이템을 통째로 옮긴다. `find_held`는 문서를 본다 |
| `absolute`인 자식의 자리 | 저마다 혼자인 아이템처럼 놓이므로 순서와 상관없다 |
| 글, `<br>` | 정렬하기 전에 이름 없는 아이템으로 묶이고 열쇠는 0이다. 컨테이너의 `order`를 받지 않는다 |
| `::before`, `::after` | 문서의 요소이므로 다른 아이템과 같다 |
| 표 | flex 컨테이너의 자식에는 표 고치기가 돌지 않는다. 아이템인 표는 표 상자가 자기 `order`를 든다 |
| 페이지의 높이, 배경, `<body>` 찾기 | 가장 아래를 찾거나 이름으로 찾는다 |
| 목록 표시, `text-transform` | 블록인 `<li>` 안만 본다. 아이템마다 낱말이 끊긴다 |

**Chrome과 같은지**(정수 픽셀)

- `flexorder` 쪽은 다른 픽셀이 0이다.
- 작은 쪽 51개에서 5개가 다르고, 모두 `order`를 빼도 다르다: 열린 `<details>`의 내용이 저마다 아이템인 것, flex인 `<fieldset>`의 `<legend>`, flex인 `<html>`(2), `display: contents`.
- 무작위 쪽 480개(씨앗 1과 2, 461개에서 `order`가 문서를 바꾼다)에서 194개가 다르다. 142개는 아이템을 정렬된 순서로 **손으로 적고 `order`를 지워도** 다르다. **나머지 52개는 `order`가 있어야 다르다.** 모두 위의 칠하는 순서로 본다: 컨테이너마다 `position: relative`를 주어 Chrome의 비교가 늘 한 컨테이너 안에서 일어나게 하면 0개다.

**적대적인 입력**(너비 800, `cap.sh 1G`, 부하 8). 두 빌드의 그림이 같다. 아이템은 모두 100,000개다(마지막 줄은 500겹 200개).

| 입력 | 전 rustc | rustc / Rattle `-O3` | 메모리 |
|---|---:|---:|---:|
| 거꾸로, 한 행 / 줄바꿈 | 0.55 / 0.54초 | 0.53 / 0.43초, 0.55 / 0.46초 | 148 / 164 MB |
| 거꾸로, 열 | 1.05초 | 1.03 / 0.91초 | 347 / 393 MB |
| 아무렇게나, `relative`로 겹침 | 0.58초 | 1.12 / 1.08초 | 151 / 175 MB |
| `i32`의 두 끝과 그 밖 | 0.55초 | 0.59 / 0.52초 | 149 / 167 MB |
| `calc()`의 무한과 NaN | 0.62초 | 0.74 / 0.60초 | 149 / 167 MB |
| 겹친 flex, 겹마다 `order: -1` | 3.31초 | 1.57 / 1.33초 | 320 / 322 MB |

**`order`가 없는 쪽**: 덤프와 그림이 `main`과 한 바이트도 다르지 않다. flex 상자 100,000개의 쪽 셋에서 15번의 가장 짧은 CPU 시간이 전의 97~102%이고 메모리는 1 MB 안에서 같다(부하 8이라 1%를 가리지는 못한다). `box_shadow`를 `Rc`로 옮긴 커밋만으로도 두 빌드의 605가지 출력이 모두 같았다.

385쪽은 그리지 않았다.

### 9.2 TRACKS

**계획과 다른 것** (모두 Chrome 159에서 잼)

- **똑같이 나누는 법은 트랙마다가 아니라 "묶음"마다다.** 크기가 같고 아이템의 경계가 사이에 없는 이웃 트랙을 Chrome은 하나로 셈하고, 그 묶음이 받은 것을 나중에 나눈다. 우리도 그렇게 한다. 그래서 1만 트랙인 grid도 셈은 아이템 수만큼이다.
- 나누는 순서는 상한까지는 모자란 것이 적은 묶음부터, 상한 너머는 일부만 받으면 트랙의 순서, 모두 받으면 앞의 순서 그대로다. `fr`의 합은 트랙의 순서로 `f32`에 더하고, 넘치는 트랙은 큰 것부터 뺀다.
- `max-height`에 걸린 grid는 행을 처음 잰 대로 둔다. `fr`이나 퍼센트가 행이나 틈에 있을 때만 다시 셈한다.
- `absolute`인 자식에 자리가 없으면, grid가 그 자식의 컨테이닝 블록일 때는 **패딩의** 모서리, 아니면 내용의 모서리다.
- quirks 모드의 `<body>`가 grid면 행이 쪽의 높이를 채운다. flex 행과 같다.
- 속성 하나의 한도는 64 KB가 아니라 **1,024바이트와 크기 128개**다. 규칙이 걸리는 요소마다 목록을 따로 들기 때문이다. `repeat()`은 펴지 않으므로 수에 들지 않는다. 넘으면 선언을 버린다.
- **자리를 찾는 일에도 한도가 있다**(`MAX_WORK`, `shortcut:`). 높은 아이템은 한 자리를 볼 때마다 제 행을 모두 보므로, 319 KB인 쪽이 60초를 넘겼다. 본 행을 트랙과 함께 페이지마다 세고(2절), 넘으면 찾지 않고 끝에 놓는다. 겹치지 않고, 행은 `span`만큼만 는다. 한 칸짜리 아이템 10,000개는 30,000이라 한도의 1/600이다.
- `repeat(2.0, ..)`을 받는다. Chrome은 버린다. 토큰이 `f32`만 들고 있어 `2`와 가리지 못하고, `z-index: 1.0`과 `order`도 같다.
- 트랙 목록은 `Vec<(번, 크기들)>`이다. 3.3절의 `cap`, 이름, 영역, 정렬의 자리는 쓰는 패키지가 넣는다.

**`is_flex`를 묻던 곳**

| 곳 | 이제 | 까닭 |
|---|---|---|
| `boxtree` 자식 만들기, 맨글자 묶기, `order` | `holds_items` | 자식이 아이템이다 |
| `boxtree` `find_held` | `holds_items` | inline인 요소도 아이템이면 블록이라 `transform`을 듣는다 |
| `boxtree` `after_block`, `sizes_table` | `holds_items` | 아이템마다 `text-indent`가 있고, 안의 표의 퍼센트 열은 폭에 들지 않는다 |
| `boxtree` `is_auto_high` | `holds_items` | 퍼센트 높이는 영역의 것이다 |
| `boxtree` `own_context` | `holds_items` | 마진이 합쳐지지 않고 float 옆으로 간다 |
| `boxtree` `reads_height` | flex만 | grid의 열은 높이를 보지 않는다 |
| `block` 내용 놓기, `intrinsic` 폭 | 따로 | `layout_grid`, `grid_widths` |
| `block` 단추의 가운데, 마지막 바탕줄 | `holds_items` | 자기 배치가 정한다 |
| `block` quirks의 `<body>` 높이 | flex 행과 grid | 위 |
| `flex` 아이템에 정해진 높이를 주기 | `holds_items` | 나눠 줄 행이 있다 |
| `inline/align` 바탕줄, 자르기 | `holds_items` | 첫 바탕줄이다. ALIGN 전에는 늘 아래 끝 |
| `cascade` 밑줄, `controls` `<legend>`, `paint/order` | `holds_items` | flex와 같다 |

새 값 `InlineGrid`는 inline인 `display`를 세는 세 곳에도 들어갔다(`boxtree`, `cascade`, `inline/place`).

**Chrome과 같은지**

- `tracks`, `places` 쪽은 다른 픽셀이 0이다. `layout/tests/grid.rs`의 표 168줄의 수는 모두 Chrome에서 뽑았다.
- 무작위 쪽(`tool/m6-random.py`, 1/64px, 씨앗 1~9000): **9,000쪽에서 18쪽이 다르다.** 고치면서 본 1~3000에서 4, 그 뒤 처음 본 3001~6000에서 9, 6001~9000에서 5다. 하나씩 줄여 본 까닭:

  | 쪽 | 까닭 |
  |---:|---|
  | 6 | flex 아이템 셋의 `flex: 1`이 1/64px 다르다. grid 안의 일이 아니다 |
  | 6 | 줄바꿈하는 flex **열**의 최대 폭. float에 넣어도 다르다 |
  | 1 | 같은 flex 열이 아이템이면 Chrome은 `max-height`에 걸린 행을 다시 셈한다 |
  | 5 | **Chrome이 빈 자리를 건너뛴다.** 줄 번호로 3행이나 그 아래에 놓인 한 행짜리가 더 높은 아이템 옆에 있으면, 그 위에 들어가지 않는 자동 아이템을 한 행 이상 아래에 놓는다. 검토에서 `span 3`부터 1,200가지에 184가지였고, 자동 아이템만 있으면 600가지에 0이다. 명세대로 둔다 |

- `scrolling=no`가 없으면 스크롤바가 생겼다 없어진 쪽에서 Chrome의 퍼센트 마진이 좁은 폭의 것으로 남는다. 비교의 탓이었다.

**적대적인 입력**(너비 800, `cap.sh 1G`, 부하 3). 44가지에서 두 빌드의 그림이 같고 모두 6초와 700 MB 안이다. 큰 것만:

| 입력 | rustc / Rattle `-O3` | 메모리 |
|---|---:|---:|
| grid 10만 개, 저마다 `grid-row: 1000000` | 1.45 / 1.39초 | 361 / 414 MB |
| 아이템 10만 개, 자동 / 1만 열에 걸침 | 1.00 / 0.96초, 1.16 / 0.97초 | 319 / 392 MB |
| 아이템 10만 개, 양쪽 `span 100000` | 0.59 / 0.49초 | 168 / 162 MB |
| `1fr` 행, 높이가 다른 10만 개 | 1.11 / 1.00초 | 348 / 399 MB |
| 500겹, 여덟 가지(`1fr`, `min-content`, flex와 번갈아, `50%` 등) | 저마다 0.02초 | 12 / 16 MB |
| 놓기: 행마다 빈칸 하나, `span 3000` / 한 행 위로 `span 5000` 200개 | 0.39 / 0.35초, 0.09 / 0.09초 | 185 / 27 MB |
| 놓기: 200행짜리 5,000개를 거꾸로 / `span 10000` 100개인 grid 2,000개 | 1.12 / 1.24초, 2.44 / 1.71초 | 36 / 469 MB |
| 500겹 200개, 겹마다 둘, `1fr` 행 | 2.81 / 1.99초(`main` 3.68초) | 498 / 432 MB |

**grid가 없는 쪽**: 덤프와 그림이 `main`과 한 바이트도 다르지 않다. 쪽 넷(flex, 블록, 글, 표 상자 10만 개쯤)에서 가장 짧은 CPU 시간이 전의 97~102%이고 메모리는 1 MB 안에서 같다.

**남은 것**: 정렬, `auto` 마진, 바탕줄(ALIGN), 이름과 영역(AREAS). 그때까지 그 선언은 없는 것이고 아이템은 늘 영역을 채운다. grid인 `<fieldset>`의 `<legend>`는 아이템이 된다(flex와 같은 차이, 1.4절). 385쪽은 그리지 않았다.

### 9.3 AREAS

**계획과 다른 것** (모두 Chrome 159에서 잼)

- **속성 하나의 한도를 1,024바이트에서 16 KB로 올리고, 크기 128개라는 한도는 없앴다.** 이름을 단 15분 간격 하루는 1.5 KB, 5분 간격은 3.7 KB쯤이라 예전 한도에 걸린다. 이제 선언을 한 번 읽어 규칙의 요소가, `style=`이면 글이 같은 요소가 `Rc`로 나눠 갖는다(`VarCache::grid`). 단위의 크기가 요소마다 다르면 다시 읽고, 그것은 `var()`가 쓰는 쪽마다의 16 MB(`MAX_SPENT`)에서 뺀다. 다 쓰면 그 뒤의 grid 선언은 없는 것이고 `var()`가 있는 선언은 `unset`이다. **30열짜리 `style=`이 저마다 다르면 9,900행쯤(4.6 MB)에서 다 쓴다.** 글이 같으면 10만 행도 괜찮다.
- `repeat()` 안의 이름이 붙는 줄은 값 하나에 모두 10만까지다(`MAX_NAMED`, `shortcut:`). 넘으면 선언을 버린다. 그 줄은 값이 틀려도 위의 16 MB에서 뺀다. 검토에서 17 KB인 쪽이 3.85초였다.
- 이름은 읽을 때 줄 번호의 차례로 펴 두고, 놓을 때 이분 탐색한다. 줄이 1만이어도 아이템마다 몇 걸음이다.
- 한 줄에 같은 이름이 둘이거나 영역의 가장자리와 같아도 한 번만 센다. `none`은 줄의 이름이 된다. `2 span a`는 틀리고 `a 2 span`은 맞다.
- 영역만 있고 크기가 없는 행과 열은 `grid-auto-rows`와 `grid-auto-columns`로 재고, 그 뒤의 암시 트랙과는 다른 "묶음"이다(1/64px에서 드러난다).
- `grid: auto-flow ..`는 읽고 `dense`는 무시한다(1.3절). **`grid: .. / auto-flow ..`는 아직 틀린 값이다.** 앞의 선언이 남는다. 열로 흐르기와 함께 ALIGN의 것이다.
- **남겨 둔 차이:** `2.0`과 `1e0`을 정수로 받고(9.2절), `span calc(0)`은 버린다(Chrome은 `span 1`로 본다). `revert`와 `revert-layer`는 다른 속성에서처럼 없는 선언이라 앞의 것이 남는다.
- `red` 같은 색 이름도 줄과 영역의 이름이다. 그래서 `css`에 `parse_words`를 더했다.

**TRACKS의 버그 하나를 고쳤다.** 높이가 `auto`인 grid의 행을 그 행들이 만든 높이로 한 번 더 재면서, `minmax(auto, 93px)`인 행이 93px에 못 미칠 수 있었다. Chrome처럼 `min-height`로 자리가 남거나 행이 높이에 달렸을 때만 다시 잰다.

**Chrome과 같은지**

- 새 쪽 `areas`와 `places`, `tracks`, `flexorder`는 다른 픽셀이 0이다.
- 무작위 쪽(이름과 영역을 넣음), 씨앗 1~3000과 10001~13000: **6,000쪽에서 22쪽이 다르다.** 이름이 까닭인 것은 없다.

  | 쪽 | 까닭 |
  |---:|---|
  | 10 | 줄바꿈하는 flex 열(9.2절) |
  | 6 | `flex: 1`의 1/64px(9.2절) |
  | 5 | Chrome이 빈 자리를 건너뛴다(9.2절). 행을 번호로 적으면 같아진다 |
  | 1 | **새로 찾은 것.** `0fr 3fr 0.2fr`에 걸친 아이템을 계수로 나눈 몫이 1/64px 다르다. 이름과 상관없다. `f32`로 바꿔도 800가지에서 다른 것이 167에서 139로 줄 뿐이라 그대로 두었다 |

**적대적인 입력**(너비 800, `cap.sh 1G`). 두 빌드의 그림이 같고 모두 6초와 700 MB 안이다. 큰 것만:

| 입력 | rustc / Rattle `-O3` | 메모리 |
|---|---:|---:|
| grid 10만 개에 이름 1,700개(16 KB) / `repeat(1,1px)` 1,250번 | 2.57 / 2.03초, 3.23 / 2.74초 | 361 / 414 MB |
| grid 10만 개에 1 MB짜리 영역 문자열(버린다) / 4,000행 | 1.46 / 1.47초, 2.22 / 1.71초 | 363 / 419 MB |
| 아이템 10만 개, `repeat(10000, [a] 1px)`에 `a 9999` / 없는 이름 | 1.09 / 0.94초, 0.52 / 0.39초 | 319 / 392 MB |
| grid 10만 개, 저마다 다른 영역 | 2.95 / 1.82초 | 557 / 527 MB |
| 500겹 200개, 이름 | 4.01 / 2.63초(`main` 2.62초, 이름 없이) | 605 / 436 MB |
| 크기 128개인 속성 넷, 저마다 색이 다른 grid 10만 개 | 2.80 / 2.11초(`main`은 1 GB를 넘겨 죽는다) | 361 / 414 MB |
| `repeat(9999,[a] 1px)` 9번과 `repeat(1,..)` 900번에 틀린 끝, 글자 크기가 번갈아인 2,000개(고치기 전 66.8초) | 0.15 / 0.19초 | 43 / 46 MB |
| 16 KB까지인 값 21가지, 맞는 것과 틀린 것, 글자 크기가 번갈아인 2만 개: 가장 느린 것(`grid-area: a/a/..`) | 3.37 / 2.56초 | 326 / 339 MB |

**남은 것**: 정렬, `auto-fill`과 `auto-fit`, `fit-content()`, 열로 흐르기(ALIGN). 385쪽은 그리지 않았다.

### 9.4 ALIGN

**계획과 다른 것** (모두 Chrome 159에서 잼)

- `auto-fill`의 개수를 셀 때 퍼센트 크기는 `max-*`가 아니라 알려진 크기나 `min-*`에 대해 풀고, 퍼센트 gap은 크기를 알 때만 센다. `min-height`를 채우는 개수는 1/64px로 자른 뒤 올린다. 빈 `auto-fit` 트랙은 gap까지 없다.
- 바탕줄은 행의 크기를 재기 전과 뒤에 두 번 맞춘다. 스크롤되거나 잘리는 아이템의 바탕줄은 제 상자 안으로 당긴다. 높이가 행의 퍼센트이고 행의 크기를 미리 알 수 없으면 바탕줄이 없다.
- 열로 흐르기는 가로와 세로를 바꿔 같은 `place`를 부른다. 한도도 같은 `MAX_WORK`다.
- `fit-content()`가 한도까지 차고 남은 자리는 다른 트랙이 나눠 갖는다. 열보다 좁은 표는 열의 너비로 놓는다. `first baseline`은 `baseline`이고, flex에서도 이제 그렇다.
- **열의 바탕줄**은 `start`이고 `safe`, `legacy`, `last baseline`은 틀린 값이다(1.3절).
- **flex도 바뀌는 것 셋**(모두 Chrome과 같아진다): `justify-content: stretch`와 `align-*: self-start/self-end`가 이제 맞는 값이다. 가운데에 놓는 `absolute` 자식을 1/64px로 자르는 방법을 고쳤다. `main`도 틀렸고, grid가 없는 쪽에서도 1/64px 움직일 수 있다.
- 무작위 쪽이 찾은 버그: 퍼센트 `min-height`에서 `auto-fill`의 행이 늘면 `end`와 `center`가 늘기 전의 높이로 놓였다. 마지막 높이로 다시 놓는다.

**Chrome과 같은지**

- 새 쪽 `align`과 `areas`, `places`, `tracks`, `flexorder`는 다른 픽셀이 0이다. `layout/tests/grid.rs`의 330줄은 모두 Chrome의 숫자다.
- 무작위 쪽(정렬, `auto-fill`, `fit-content()`, 열로 흐르기를 넣음), 씨앗 1~3000과 70001~73000: **6,000쪽에서 21쪽이 다르다.**

  | 쪽 | 까닭 |
  |---:|---|
  | 4 | 줄바꿈하는 flex 열(9.2절) |
  | 4 | Chrome이 빈 자리를 건너뛴다(9.2절) |
  | 4 | `flex: 1`의 1/64px(9.2절), 계수로 나눈 1/64px(9.3절) |
  | 7 | **새것.** 퍼센트이거나 늘어나는 높이가 제 바탕줄을 옮기는 아이템: `height: 50%; display: flex; align-items: center`. 처음 잴 때는 그 높이를 모른다. 다시 재면 겹마다 두 배가 되어 그대로 두었다(`shortcut:`) |
  | 2 | **새것.** `auto-fill`이나 `auto-fit`이 채울 크기를 grid의 폭을 정할 때는 모른다: 내용에 맞춘 폭과 퍼센트 `min-width`나 `max-width`, 또는 나중에 정해지는 높이와 열로 흐르기(`shortcut:`) |

- 씨앗 10001~13000과 20001~23000에는 까닭이 둘 더 있다. 템플릿이 없는 grid에서 이름을 단 `span`이 첫 줄 앞으로 가는 것(1.4절), 그리고 그런 자리에서 생기는 1/64px이다.
- **남겨 둔 차이:** `overflow: hidden`인 아이템의 바탕줄을 flex는 당기지 않는다. grid 안의 체크박스를 Chrome은 늘이고 우리는 안 늘인다. `style=`의 끝에서 닫지 않은 `[a`를 Chrome은 닫힌 것으로 보고 우리는 선언을 버린다(AREAS부터). 뒤집은 flex에서 `place-content: end`는 반대쪽 끝으로 간다(`main`의 `justify-content: end`처럼). `align-*: first end`를 Chrome은 `end`로 받고 우리는 버린다.

**적대적인 입력** 182쪽(너비 800, `cap.sh 1G`). 두 빌드의 그림이 같고, 가장 느린 것이 4.38초, 가장 큰 것이 607 MB다. ALIGN에서 큰 것만:

| 입력 | rustc / Rattle `-O3` | 메모리 |
|---|---:|---:|
| 500겹 200개, 바탕줄과 `1fr` 행 / `auto-fit` / `fit-content()` | 3.52 / 2.46초, 3.33 / 2.31초, 3.00 / 2.30초 | 447 / 434 MB, 449 / 436 MB, 503 / 434 MB |
| grid 10만 개에 16 KB짜리 `auto-fill`, 너비가 1,000가지 | 2.80 / 1.97초 | 436 / 378 MB |
| 200칸 너비로 열부터 흐르는 grid 100개, 2,000칸 | 2.34 / 2.04초 | 479 / 444 MB |
| 바탕줄 1,000개가 저마다 1,000행에 걸친 grid 100개 | 2.09 / 2.26초 | 182 / 210 MB |
| 바탕줄 10만 개, 행 하나 / 10만 행 | 0.52 / 0.50초, 1.12 / 1.09초 | 113 / 144 MB, 319 / 397 MB |
| 8,000행에 걸친 아이템 100개, 열부터 흐르는 grid 1,000개(고치기 전 11.45초) / 바탕줄로 400겹(12.02초) | 0.54 / 0.53초, 0.31 / 0.24초 | 60 / 61 MB, 41 / 46 MB |
| 8,000열에 걸친 아이템 100개, grid 1,000개(`main`은 9.44초) | 0.51 / 0.48초 | 60 / 61 MB |

**아이템이 걸친 트랙도 이제 `MAX_WORK`에 센다**(검토에서 찾음). grid 하나 안에서는 `MAX_SPANS`가 막아서, 두 축 모두 끝까지 채워도 0.1초가 안 된다. 보통 쪽은 한도 2,000만에서 멀다: 픽스처는 1,554까지, 30열 500행에 행마다 전체에 걸친 머리가 있는 표가 91,530이다.

**남은 것**: M6의 검증. flex의 `align-content`는 없다. 385쪽은 그리지 않았다.

### 9.5 검증 결과

구현하지 않은 사람이 `8d60b7d`로 돌렸다. **M6를 닫는 데 막는 것은 없다.** 다만 1 MB가 안 되는 쪽이 6초를 넘는 길을 둘 찾았고 둘 다 M6의 것이다(아래. 그 뒤에 고쳤다). 페이지는 네트워크를 끊고 rustc 빌드로 그렸고, 그 전에 두 엔진의 `connect`를 다시 보았다: 어긴 것은 0이다.

**385쪽.** 292쪽이 맞다(기사 73, 문서 165, 작업 54). `039b8e6`은 279였다. 맞게 된 쪽 13, 틀리게 된 쪽 0. grid가 보이는 25쪽 가운데 11쪽이 맞다.

- **293이 아니라 292인 까닭.** grid만 모자라던 12쪽 가운데 하나가 아직 틀리다. 첫 열이 `9ch`인데 우리는 `ch`를 글꼴과 상관없이 DejaVu Sans의 것으로 풀고, 그 열은 `monospace`다. 낱말 다섯이 4px 밀린다. `<div style="font:13px monospace;width:9ch">`가 Chrome은 70.44px, 우리는 74.44px이다. `style/src/values.rs`의 `shortcut:`이다. grid의 배치는 맞다.
- grid가 보이는데 틀린 14쪽에서, 그것만 없애면 맞는 것: 없는 이미지 4, 새 색 4(한 쪽은 `clamp()`로도), `justify` 1, `::marker` 1, 웹 글꼴이나 `text-wrap` 1, `background-clip: text` 1, `ch` 1. 하나는 모른다.

**남은 93쪽이 틀리는 원인**(PLAN-M5.md 9.6절과 같은 방법. 한 쪽이 두 줄에 들 수 있다)

| 없애면 맞는 쪽 | 쪽 |
|---|---:|
| 이미지가 없음. 없애지 않고 Chrome이 놓는 `alt` 글을 넣어도 **37** | 44 |
| `content: url()`의 SVG 파일 / `rtl` / `<img align>` / `justify` / 새 색 | 5 / 4 / 4 / 4 / 4 |
| `<img>`의 SVG / 폼 컨트롤 / 웹 글꼴 / `::marker` | 2 / 2 / 2 / 2 |
| quirks 모드에서 목록 밖의 `<li>`: Chrome은 기호를 안쪽에 둔다 | 2 |
| `clamp()` / 그림자 여럿이나 안쪽 / MathML / `text-wrap` / `ch` / `background-clip: text` | 저마다 1 |
| 둘이나 셋이 함께여야 하는 것 / 다른 것까지 모두 없애야 하는 것(`text-fill-color`, `radial-gradient`) | 3 / 2 |
| 비교의 탓: 두 프로그램에 준 글꼴에 없는 한자 4, 높이가 1px인 빈 쪽 1 | 5 |

- 앞의 것 가운데 이미지를 빼고 좋은 묶음: `content: url()`, `<img align>`, `justify`, 새 색, `rtl`이 21쪽, `::marker`까지 24쪽.
- 한자가 있는 글꼴(Droid Sans Fallback)을 두 쪽에 주면 그것만으로 4쪽, 다른 원인까지 없애면 8쪽이 맞게 되고 틀리게 되는 쪽은 2다.
- 원인을 끝내 모르는 쪽이 2다.

**무작위 3,000쪽**(씨앗 110001~113000): **22쪽이 다르다.** 줄인 쪽에서 원인을 하나씩 빼 보아 모두 9.2~9.4절의 것임을 보았다. 새것은 없다.

| 쪽 | 까닭 |
|---:|---|
| 9 | 줄바꿈하는 flex 열 |
| 4 | `auto-fill`, `auto-fit`이 채울 크기를 grid의 폭을 정할 때 모른다 |
| 4 | `flex: 1`과 `fr` 계수의 1/64px(2 / 2) |
| 3 | 제 높이가 바탕줄을 옮기는 아이템 |
| 2 | Chrome이 빈 자리를 건너뛴다. 줄 번호로 바꾸어 써도 같다 |

ALIGN이 열어 둔 90270은 `auto-fill`, 90319는 바탕줄이다.

**적대적인 입력**(1.5 GB까지 열 배씩, 부하 6~10). 5.3절의 줄마다 만든 24가지는 두 빌드의 그림이 같고 적힌 크기에서 모두 안이다: 가장 느린 것이 1.61 / 2.02초, 가장 큰 것이 363 / 414 MB. 열 배인 쪽은 7~32 MB이고 여럿이 1.5 GB를 넘겨 죽는다. 섞은 28가지(표, float, inline-block, flex, `var()`, `absolute`, 웹 글꼴, 폼, 보통 grid 24,000개)는 27이 안이고, 넘은 하나는 아래의 첫째다. 겹친 grid만 400가지에서 느린 것은 0이다.

**느린 쪽 둘.** 고쳤다(rustc / Rattle `-O3`, `edfa6da`와 그 뒤, 부하 3~10). 메모리는 277 MB까지다.

| 쪽 | 크기 | 전 | 지금 |
|---|---:|---:|---:|
| `<p>` 10만 개가 저마다 `repeat(1,0)` 1,480번인 grid | 324 KB | 13.5 / 11.5초 | 2.1 / 1.5초 |
| 같은 것 30만 개 | 910 KB | 35.8 / 44.4초 | 5.1 / 3.8초 |
| 열로 흐르고 `repeat(auto-fill,1px)` 행인 grid 400겹, 잎의 글이 96 KB | 103 KB | 13.3 / 13.2초 | 0.4 / 0.4초 |
| 같은 것, 잎의 글이 880 KB | 869 KB | 100초 넘음 | 3.4 / 3.0초 |

- 첫째: 템플릿의 조각은 한도(`limit`)만큼만 본다. 빈 조각은 없으므로 그 뒤의 것은 어차피 잘린다. 한도 뒤의 `FEW`는 100에서 20이 되었고(100이면 grid 안의 30만 개가 14초다), 크기가 다른 트랙은 다섯 배로 센다.
- 둘째: 놓을 때 행의 수가 바뀌어 아이템을 다시 재면 그 글과 상자를 `grid_work`에 센다. 그렇게 다시 잰 grid가 밖에 하나 있을 때마다 16배다. 한도를 넘으면 grid는 잴 때의 행의 수를 그대로 쓴다. 그래서 상자마다 몇 번만 잰다. **이런 grid를 네 겹(글이 5 KB), 글이 100 KB면 세 겹만 겹쳐도 한도에 걸린다. 그러면 안쪽 것의 행이 Chrome보다 적고, 그 뒤의 grid는 모두 20칸까지다.** 한 겹에서는 글 1 MB가 한도의 4분의 3이다. 보통의 grid는 다시 재지 않아 멀다: 카드 3,000장이 30만, 500 × 30 표가 8만이다(검토에서 잼).
- 픽스처의 출력은 모두 `main`과 같고, 무작위 3,000쪽에서 다른 22쪽도 그대로다. 변형 95가지(880 KB인 글, 910 KB인 grid까지)에서 두 빌드의 그림이 같고, 하나만 빼고 6초와 472 MB 안이다. 그 하나: grid 안에서 저마다 글자 하나와 10 × 10 트랙이 있는 grid 218,000개가 7.1 / 6.1초다. 전에도 7.5초였고, 템플릿이 없어도 4.6초다.
- **M6의 것이 아닌, 새로 본 것:** 폭이 0이고 높이가 1px인 float 30만 개(873 KB)가 35초다. grid가 없어도 그렇다.
- M6의 것이 아닌 것: 높이가 있는 flex 열을 100겹 쌓고 96 KB인 글을 넣으면 5.7초다. `039b8e6`은 6.4초다.

**속도**(쪽마다 세 번 가운데 가장 작은 것, 번갈아, 부하 3~7). 모두 한도 안이다.

| CPU의 합 / 메모리의 합 | `039b8e6` | 지금 | |
|---|---:|---:|---:|
| 385쪽 | 98.1초 / 39.2 GB | 98.5초 / 39.3 GB | +0.36% / +0.25% |
| grid가 보이지 않는 360쪽 | 90.3초 / 37.0 GB | 90.2초 / 37.1 GB | -0.10% / +0.22% |
| grid가 보이는 25쪽 | 7.9초 / 2.2 GB | 8.3초 / 2.2 GB | +5.6% / +0.7% |

가장 느린 쪽은 2.45초에서 2.52초, 가장 큰 쪽은 628 MB 그대로다.

**쪽 열 개**(틀, 카드, 폼, 사진, 계기판, 달력, 가운데, flex 속의 grid, 붙는 바닥글, 값 표). 815개 낱말이 모두 1.5px 안에 있다. 다른 것은 글자의 가장자리, 폼 컨트롤의 모양(둥근 모서리, `<select>`의 색과 화살표), 옅은 그림자의 가장자리뿐이고 grid의 것은 없다.

**1.3, 1.4, 9절에 없던 차이**(모두 grid 밖): `display: flow-root`를 읽지 않아 float를 감싸지 못한다. `list-style-position: inside`가 없다. `color-scheme: dark`인 쪽의 바탕이 희다.

**시험하지 않은 것.** Rattle 빌드로 그린 385쪽. 없는 이미지의 37쪽은 Chrome이 놓은 크기를 우리에게 주어 센 것이라 상한이다.
