# M2 계획

[PLAN.md](PLAN.md)의 M2 행을 작업 패키지로 푼 것이다. 전제(0절), 크레이트 규약(2.3절), 완료 기준(4.1절), 리뷰 체크리스트(7절)는 그 문서의 것을 그대로 쓰고 여기에는 M2에서 더해지는 것만 적는다.

- 표기: `1a56606:<경로>`는 starfish-rs의 Epic 2 완료 커밋, "오늘"은 M1의 골든을 만든 `8866dd1`이다. 둘 다 `refs/starfish-rs`에서 `git show <커밋>:<경로>`로 본다. "rs §…"는 [`analysis/starfish-rs.md`](analysis/starfish-rs.md)다.
- 기준 코드: `main`(499637c)에 PR #12(`fix/style-css`)와 #13(`fix/html-ua`)을 합친 것. 두 브랜치는 충돌 없이 합쳐지고, 합친 트리에서 `cargo test` 404개, `tool/rattle.sh test` 전부, `diff-builds.sh` 20항목이 통과했다(2026-12-22 측정).
- **(측정)** 은 이 계획을 쓰면서 이 PC에서 돌려 본 것, **(추정)** 은 돌려 보지 않은 것이다.
- 3절의 시그니처는 본문을 `todo!()`로 둔 상태로 rustc 1.95.0 `cargo check`와 `tool/rattle.sh check`를 모두 통과했다(측정).

## 1. 범위

**규칙: 무엇을 지원하는지(속성과 값)는 `1a56606`에서, 그것이 어떻게 보이는지는 오늘의 starfish-rs에서 가져온다.** M1과 같은 방식이다. `1a56606`은 눈에 보이게 틀리기 때문이다(그림과 코드로 확인): 줄 상자마다 배경과 그림자를 다시 그리고, 폭이 auto인 float와 inline-block이 줄을 가득 채우고, 이미지가 기준선 위에 서지 않는다. 오늘 것은 6.2절의 배치 페이지 25개 가운데 22개에서 Chrome 159와 상자가 똑같다.

### 1.1 넣는 것

| 기능 | 속성과 값 | `1a56606`보다 나아지는 점(오늘의 동작) |
|---|---|---|
| 글자 장식 | `text-decoration`, `text-decoration-line`: `none`, `underline`, `overline`, `line-through`와 그 조합. 색·모양 낱말은 받되 무시 | 안쪽 인라인과 자식 블록으로 전파, 낱말 사이 공백에도 그림, 밑줄이 글자 획을 피함, 굵기 = 글자 크기의 1/10 |
| 목록 마커 | `list-style-type`, `list-style`: `disc`, `circle`, `square`, `decimal`, `none`. 바깥쪽만 | 점은 글리프가 아니라 도형으로, `<li><p>`에도 마커, `<ol start>`와 `<li value>` |
| inline-block | `display: inline-block` | shrink-to-fit 폭, 마지막 줄의 기준선 |
| float | `float: left`, `right`, `none`; `clear: left`, `right`, `both`, `none` | shrink-to-fit, 줄 중간의 float, 새 서식 문맥 상자가 float를 피하고 감쌈, clearance와 마진 상쇄 |
| 위치 | `position: static`, `relative`, `absolute`, `fixed`; `top`, `right`, `bottom`, `left` | 정적 위치, `left`+`right`와 `top`+`bottom`으로 늘어남, auto 마진 가운데 맞춤, `height: %` |
| flex | `display: flex`, `inline-flex`; `flex-direction` 4종; `flex-wrap: nowrap`, `wrap`; `justify-content` 6종; `align-items` 5종; `align-self` 6종; `flex-grow`, `flex-shrink`, `flex-basis`, `flex`; `row-gap`, `column-gap`, `gap` | 내용 폭 기준 크기, 자동 최소 크기, 한도에 걸린 아이템을 뺀 재분배(CSS Flexbox §9.7), auto 마진, 기준선 정렬, 여러 줄의 늘림 |
| 이미지 | `<img src width height>`: PNG, JPEG(baseline과 progressive). 문서 기준 상대 경로와 절대 경로 | `display: block`, float와 absolute 이미지, 패딩·테두리·배경, bilinear 확대·축소 |
| 배경 | `background`, `background-image`: `linear-gradient(<각도> 또는 to <변·모서리>, <색> <위치>?, …)` | 배경색과 함께 쓰기, 모서리 방향의 정확한 각도, px 위치, `rad`·`grad`·`turn`, 미리 곱한 색으로 섞기 |
| 모서리 | `border-radius`: 1~4개 값 | `%`, 반지름 합이 변보다 길 때의 축소 |
| 그림자 | `box-shadow`: 바깥 그림자 하나(x, y, blur, spread, 색) | 상자가 덮는 곳은 비움, 색을 안 적으면 글자색 |
| 투명도 | `opacity`: 수와 `%` | 쌓임 맥락(positioned와 같은 층에 그림) |

starfish-rs의 M2에 없지만 함께 넣는 것: `style=` 속성과 표현 속성, UA 시트의 빠진 여백, 인라인 조상의 줄 높이, 1px보다 좁은 배경(모두 이미 알려진 결함), 그리고 줄 배치를 새로 쓰는 김에 `<br>`(10줄 남짓. M1과 `1a56606`은 무시한다).

### 1.2 넣지 않는 것

- **starfish-rs의 M2에도 없는 것:** 인라인 요소의 배경·테두리·패딩, `z-index`, `overflow`, `box-sizing`, `min-width` 계열, `vertical-align`, `white-space`, `align-content`, `order`, `flex-wrap: wrap-reverse`, `list-style-position: inside`, `text-decoration-color`·`-style`·`-thickness`, 그림자 여러 개와 `inset`, `border-radius`의 `/`, radial·conic·repeating 그라디언트, `background-image: url()`, `object-fit`, 이미지의 둥근 모서리, `srcset`, SVG·GIF·WebP, `alt` 글자, 속성·구조 셀렉터. 1.1절에 없는 값은 무효로 보고 그 선언을 버린다.
- **알면서 두는 차이:** 위치 지정된 **인라인** 요소는 `absolute`의 컨테이닝 블록이 되지 않는다(가장 가까운 블록 쪽 조상을 쓴다). `position: relative`인 인라인은 옮겨 그리되 그리는 순서는 그대로다. inline-block 바로 뒤의 공백에는 장식 선을 그리지 않는다. 루트 배경 그라디언트는 캔버스에 한 번만 늘려 그린다(반복 없음).

### 1.3 통과해야 하는 레퍼런스 테스트

`1a56606`의 테스트 296개 가운데 170개는 M1 것이다(165개는 같은 이름으로 저장소에 있고, 5개는 M1에서 일부러 바꾸거나 합친 것이다). 새것은 126개다.

| 원본 파일 | 새 테스트 | 옮길 패키지 |
|---|---:|---|
| `html/src/lib.rs` | 1 | 이미 있음(`nested_list_keeps_inner_items_inside_inner_list`) |
| `style/src/lib.rs` | 33 | STYLE 24, EFFECTS 9 |
| `layout/src/lib.rs` | 53 | BASE 1, INLINE 19, FLOAT 8, FIT 3, FLEX 22 |
| `paint/src/display.rs` | 14 | ORDER 7, FX 4, DECO 3 |
| `paint/src/lib.rs` | 17 | ORDER 3, FX 9, IMAGES 5 |
| `paint/src/image_store.rs` | 5 | IMAGES |
| `paint/src/raster.rs` | 3 | RASTER |

이름은 4.2절의 패키지마다 적었다. 타입 이름이 달라 고치는 것(예: `Background::Color` → `background_color`)은 기대값을 바꾸는 것이 아니다. **기대값이나 뜻을 바꾸는 것은 다섯 개뿐이고**, 모두 오늘의 starfish-rs에서도 바뀐 것이다.

| 테스트 | 바꾸는 내용 |
|---|---|
| `li_with_block_child_has_no_marker` | 반대로: `<li><p>`에도 마커가 있고 `<p>`는 밀리지 않는다 |
| `underline_emits_fillrect_below_baseline` | 20px 글자의 선 높이 1.25 → 2 |
| `marker_emits_bullet_glyph` | 글리프가 아니라 도형 명령 |
| `marker_is_not_decorated` | 채우기 2개(마커 도형과 밑줄) |
| `resolve_relative_and_absolute` | `ImageStore`가 아니라 `engine::load_images`로 |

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
| `G <x> <y> <w> <h> <모서리 8개> <각도 또는 corner-tl·tr·br·bl> <n> <(색 위치) n개>` | `Gradient`. 위치는 `<8자리>px`, `<8자리>%`, `-` |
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

- `decorations`는 `style_tree`가 요소마다 채운다: 부모의 것을 물려받고, `text_decoration_line`이 비어 있지 않으면 자기 것을 뒤에 더한다. **`float`, `absolute`, `fixed`, `inline-block`, `inline-flex` 요소는 물려받지 않는다**(CSS Text Decoration 3 §2.1). 색은 그 요소의 `color`다.
- `display`는 지정한 값 그대로다. float나 absolute의 블록화(CSS 2.1 §9.7)는 레이아웃이 `Level`로 한다. 정적 위치를 정할 때 원래 값이 필요하기 때문이다.
- `Rc`는 여전히 `crates/style`에서만 이름을 쓴다(`check-dialect.sh`). 다른 크레이트는 `as_deref()`로 빌려 읽고 필요하면 `LinearGradient`를 복제한다.
- 크기: `ComputedStyle`은 136바이트에서 약 290바이트가 된다(추정, 새 필드만 152바이트로 측정). 요소마다 하나이므로 1만 요소에 1.5 MB다. 이 이상 늘면 그리기 필드를 `Option<Rc<…>>` 하나로 묶는다.

`style=`와 표현 속성(ATTR 패키지, `crates/style/src/hints.rs`):

- cascade에서의 자리: 표현 속성은 저자 origin, 특이도 (0, 0, 0), 모든 저자 규칙보다 앞. `style=`는 저자 origin, 특이도 `(u32::MAX, 0, 0)`. 새 `Origin`은 필요 없다. `a[href]`(파랑, 밑줄)는 속성 셀렉터가 생길 때까지 UA origin의 특이도 (0, 1, 1)로 같은 길을 쓴다.
- 표현 속성은 값을 **숫자나 색으로 읽은 뒤** CSS 글자로 다시 적어 `parse_declarations`에 넣는다. 원문을 붙이지 않는다(`bgcolor="red;position:fixed"`).
- 형제 공유(PR #12): `Subject`에 `style`과 그 요소에서 뜻이 있는 표현 속성의 `(이름, 값)` 목록을 넣어 비교한다. 공유를 끄지는 않는다.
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

배치가 끝난 트리의 모양: 블록의 자식은 `Level::Block`들이거나 `LineBox`들이고, 어느 쪽이든 `Float`와 `Positioned` 상자가 섞일 수 있다. `LineBox`의 자식은 `Marker`(있으면 처음), `TextRun`, `InlineBlock`, `Image`, 그리고 줄에 있던 `Float`·`Positioned`다. `InlineBox`는 M1처럼 남지 않는다. `page_height()`는 그대로 루트의 마진 상자다(루트는 float를 감싸지만 넘친 absolute는 세지 않는다. starfish-rs와 같다).

### 3.4 `starfish_layout`: 파일 사이의 이음매

레이아웃 패키지 다섯이 서로 다른 파일을 동시에 고치므로 이 함수들도 계약이다. BASE가 전부 만들고 아래 "임시 본문"으로 채워 병합한다.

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
    /// 줄로 바뀌기 전의 자식. 다시 배치할 때 `layout_inline`이 여기서 시작한다.
    pub items: Option<Vec<BoxId>>,
    pub widths: Option<ContentWidths>,
    /// `(content 폭, height: auto로 배치한 content 높이)`: 마지막으로 잰 것 하나.
    pub auto_height: Option<(f32, f32)>,
}

/// 하위 트리의 `content` 원점을 옮긴다(재귀 없음). `Positioned` 상자의 정적 위치도 같이 옮긴다.
pub(crate) fn translate(tree: &mut BoxTree, id: BoxId, dx: f32, dy: f32);

// ---- block.rs ----
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Given {
    /// `width` 대신 쓸 content 폭(shrink-to-fit, flex).
    pub width: Option<f32>,
    /// `height` 대신 쓸 content 높이(stretch된 flex 아이템, 위아래 inset이 있는 absolute).
    pub height: Option<f32>,
    /// 컨테이닝 블록의 높이. 백분율 높이의 기준이고 모르면 `None`(= auto).
    pub cb_height: Option<f32>,
    /// M1의 `meet`: 위 변에서 만나는 마진. `None`이면 자식과 상쇄하지 않는 상자
    /// (루트, float, inline-block, flex 아이템, absolute)이고, 자기 float 문맥을 가지며 float를 감싼다.
    pub meet: Option<Strut>,
}

/// 블록 하나를 배치하고 아래 변에서 만나는 마진을 돌려준다. `meet`가 `None`이면 `floats`를 쓰지 않는다.
pub(crate) fn layout_block<M: TextMeasurer>(
    tree: &mut BoxTree, id: BoxId, containing: Dimensions, given: Given, floats: &mut FloatContext, cx: &Cx<M>,
) -> Strut;

/// 자기만의 배치를 하는 상자(float, inline-block, absolute)를 배치한다. `width: auto`는
/// `fit(available - 자기 가로 마진·테두리·패딩)`. 가로 마진은 지정값(auto는 0)으로 되돌린다.
pub(crate) fn layout_fitted<M: TextMeasurer>(
    tree: &mut BoxTree, id: BoxId, containing: Dimensions, available: f32, given: Given, cx: &Cx<M>,
);

// ---- inline.rs ----
/// M1의 `layout_inline`에 `floats`와 `cx`가 더해졌다. `Memo::items`가 있으면 그것을 자식으로 삼는다.
/// 줄 높이의 합을 돌려준다(float는 넣지 않는다).
pub(crate) fn layout_inline<M: TextMeasurer>(
    tree: &mut BoxTree, container: BoxId, cb_height: Option<f32>, floats: &mut FloatContext, cx: &Cx<M>,
) -> f32;

/// 인라인 자식들의 `(min, max)` 폭. 줄을 만들지 않는다. `content_widths`가 부른다.
pub(crate) fn inline_widths<M: TextMeasurer>(tree: &mut BoxTree, container: BoxId, cx: &Cx<M>) -> (f32, f32);

// ---- replaced.rs ----
/// `<img>`의 content 크기(CSS 2.1 §10.3.2, §10.6.2). `natural`이 `None`이면 깨진 이미지(비율 없음, 0 × 0).
pub(crate) fn replaced_size(
    style: &ComputedStyle, natural: Option<(f32, f32)>, cb_width: f32, cb_height: Option<f32>,
) -> (f32, f32);

/// `Image` 상자의 크기와 마진·테두리·패딩을 채운다. 위치는 부르는 쪽이 정한다.
pub(crate) fn layout_replaced<M: TextMeasurer>(
    tree: &mut BoxTree, id: BoxId, cb_width: f32, cb_height: Option<f32>, cx: &Cx<M>,
);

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

/// float `id`를 `containing`의 content 영역 안, `y`(페이지 좌표) 이하에 놓고 `floats`에 더한다.
pub(crate) fn place_float<M: TextMeasurer>(
    tree: &mut BoxTree, id: BoxId, containing: Dimensions, cb_height: Option<f32>, y: f32,
    floats: &mut FloatContext, cx: &Cx<M>,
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
/// flex 컨테이너의 자식을 배치하고 content 높이를 돌려준다. `id`의 content x, y, 폭은 정해져 있다.
/// `height`는 정해진 content 높이. 절대 위치 자식은 정적 위치만 남긴다.
pub(crate) fn layout_flex<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, height: Option<f32>, cx: &Cx<M>) -> f32;

/// 위에서부터 첫 기준선까지(마진 상자 기준). 줄이 없으면 테두리 상자의 아래 변.
pub(crate) fn first_baseline(tree: &BoxTree, id: BoxId) -> f32;

// ---- absolute.rs ----
/// 흐름 배치가 끝난 트리에서 `Level::Positioned` 상자를 문서 순서로 배치한다. 그때까지 그 상자의
/// `dimensions.content`는 `(정적 위치 x, y, 0, 0)`이다. `absolute` 안의 `absolute`도 여기서 만난다.
pub(crate) fn layout_absolutes<M: TextMeasurer>(tree: &mut BoxTree, cx: &Cx<M>);

/// `position: relative`의 이동량. 그 밖에는 `(0, 0)`. `left`가 `right`를, `top`이 `bottom`을 이긴다.
pub(crate) fn relative_offset(style: &ComputedStyle, cb_width: f32, cb_height: Option<f32>) -> (f32, f32);
```

약속:

1. **상대 이동은 놓는 쪽이 한다.** `layout_block`은 `position: relative`를 적용하지 않는다. 자식을 제자리에 놓은 쪽(블록 반복, 줄, `place_float`, flex)이 마지막에 `translate(relative_offset(..))`를 부른다. float 문맥과 다음 형제는 옮기기 전의 자리를 본다.
2. **`Positioned` 상자는 흐름에서 배치하지 않는다.** 만난 쪽이 `dimensions`를 `content = (정적 위치, 0, 0)`으로 두고 넘어간다. 인라인 요소였으면 줄의 현재 위치, 블록이었으면 줄에 뭔가 있을 때 그 줄 아래의 왼쪽 끝, 없으면 줄의 위치다.
3. **다시 배치할 수 있어야 한다.** 같은 상자에 `layout_block`을 폭을 바꿔 여러 번 불러도 마지막 결과만 남는다. `layout_inline`은 처음에 생성된 자식을 `Memo::items`로 옮겨 두고 언제나 거기서 시작한다.
4. **비용이 깊이의 지수가 되지 않는다.** starfish-rs는 폭을 재려고 두 번 배치하고 캐시로 막는다. 여기에는 캐시가 없으므로 (가) `content_widths`는 배치하지 않고 `Memo::widths`에 남기며, (나) flex가 아이템의 auto 높이를 알려고 하는 배치는 `Memo::auto_height`의 폭이 같으면 건너뛰고, (다) 높이가 정해진 뒤의 재배치는 그 높이를 보는 아이템(자신이 flex이거나 자식에 `%` 높이가 있음)만 한다. 그러면 중첩 flex가 깊이의 제곱에 그친다. 512겹 시험이 이것을 지킨다(6.4절).

임시 본문(BASE): `layout_inline`은 M1의 줄 나누기에 원자 상자를 낱말처럼 끼우고(아래 변을 기준선에) `Float`·`Positioned`는 놓기만 한다. 그래야 ORDER가 INLINE을 기다리지 않는다. `inline_widths`는 `(0, f32::INFINITY)`. `place_float`는 `containing`의 왼쪽 위에 놓는다. `content_widths`는 `{ min: 0, max: f32::INFINITY }`(그러면 `fit`이 `1a56606`처럼 가득 채운다). `layout_flex`는 자식을 위에서 아래로 쌓는다. `layout_absolutes`는 정적 위치에 `layout_fitted`를 부른다. `layout_replaced`는 고유 크기를 그대로 쓴다. `panic!`이나 `todo!()`를 남기지 않는다.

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
    /// `shape`에서 `hole`을 뺀 영역. 픽셀 값은 넓이를 255로 반올림한 것이다. 마스크는 `shape`를 사방으로 `margin`
    /// 넓혀 `page`(폭, 높이)로 자른 영역이고, 비면 `None`. 유한하지 않은 값이나 0 이하의 크기도 `None`.
    pub fn new(shape: &RoundRect, hole: Option<&RoundRect>, margin: u32, page: (u32, u32)) -> Option<Mask>;
    /// 반지름 `radius`의 상자 흐림을 가로·세로 세 번. 0이면 그대로.
    pub fn blur(&mut self, radius: u32);
    /// `shape`가 완전히 덮는 픽셀(coverage 255)을 0으로.
    pub fn cut(&mut self, shape: &RoundRect);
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
    /// 마스크를 `color`로 src-over. coverage 255인 픽셀은 `fill_rect`와, 나머지는 `blit_coverage`와 같은 식.
    pub fn fill_mask(&mut self, mask: &Mask, color: [u8; 4]);
    /// `from`에서 `to`로 가는 선형 그라디언트를 `mask` 안에 칠한다. 색은 픽셀 중심에서, 미리 곱한 값으로 섞는다.
    pub fn fill_gradient(&mut self, mask: &Mask, from: (f32, f32), to: (f32, f32), stops: &[Stop]);
    /// `dest`(x, y, 폭, 높이)의 변을 반올림한 사각형에 이미지를 늘려 src-over. 크기가 같으면 그대로, 다르면 bilinear.
    pub fn draw_image(&mut self, image: &Image, dest: (f32, f32, f32, f32));
    /// `layer`를 `(x, y)`에 `opacity`(0~1)로 src-over.
    pub fn composite(&mut self, layer: &Pixmap, x: i32, y: i32, opacity: f32);
}
```

수식(차이 열은 따로 적지 않으면 측정):

| 연산 | 식 | starfish-rs와의 차이 |
|---|---|---|
| 둥근 모서리 | 모서리마다 κ = 0.5522848의 3차 곡선을 선분으로 평탄화하고 넓이를 부호 있는 누적으로 구한다(`crates/glyph`의 방법). `1a56606`의 `append_rounded_rect`와 같은 점 | 곡선 위 픽셀에서만 채널 차 최대 30(6.1절) |
| 그라디언트 | `t = 0.5 + ((p - 중심) · 방향) / 길이`, 양쪽 색을 **미리 곱한** `f32`로 섞고 `c + dst * (1 - a)`를 반올림 | ≤ 2. 곱하지 않고 섞으면 46까지 벌어진다 |
| 레이어 합성 | `round(c * o + dst * (1 - a * o / 255))` (`c`, `a`는 레이어의 미리 곱한 값) | 1,200개 중 3개가 1 |
| 그림자 | coverage 마스크 → 상자 흐림 3번(반지름 `round(blur / 2)`, 페이지의 긴 변으로 제한) → `cut` → `fill_mask`. 오늘 `raster.rs:1581-1632, 1706-1850` | 각진 상자는 0 (추정) |
| 이미지 | 오늘 `raster.rs:2699-2829, 4176-4199`와 `image_store.rs:29-51`: 목적지가 원본의 절반 이하이면 절반 크기에서 시작해 bilinear | 0 (추정, 같은 식) |
| 좁은 사각형 | `fill_rect`의 변을 `round()` 대신 `floor(v + 0.5)`로, `x + w <= 0`이나 `y + h <= 0`이면 그리지 않음 | 일부러 다르다. Chrome과 44가지 조합이 모두 같아진다(지금은 `x = -0.4, w = 0.3`과 `x = -0.5, w = 0.9`가 다름. 식을 `f32`로 계산해 대조함, 측정) |

```rust
pub use starfish_ttf::PathSeg;

impl FontDb {
    /// 글꼴 단위의 윤곽과 `size / units_per_em`. 윤곽이 없으면 `None`. 밑줄이 글자를 피하는 데 쓴다.
    pub fn glyph_outline(&self, face: FaceId, glyph_id: u16, size: f32) -> Option<(Vec<PathSeg>, f32)>;
}
```

### 3.6 `starfish_paint`

```rust
/// 모서리 반지름 TL, TR, BR, BL(px): 가로 `x`, 세로 `y`. 줄이는 일은 래스터가 한다.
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
3. `opacity < 1`인 맥락은 전부 `PushLayer`/`PopLayer`로 감싼다. 루트의 `opacity`는 캔버스 배경도 감싼다. 인라인 요소의 `opacity`는 그 낱말과 장식의 색 알파에 곱한다(조상 인라인의 것도).
4. `AnonymousBlock`과 `LineBox`는 아무것도 그리지 않는다(부모의 스타일이 보일 뿐이다).

**상자 하나**: 그림자 → 배경 → 테두리. 배경은 색, 그 위에 그라디언트. 둥근 상자의 테두리는 `FillRing` 하나이고 안쪽 반지름은 가로·세로 테두리 폭을 뺀 것이다. 불투명한 테두리가 있는 둥근 상자의 배경은 안쪽(패딩 상자)에만 칠한다. 각진 상자는 M1 그대로다. 캔버스 배경은 색이나 그라디언트가 있는 첫 요소(루트, 아니면 `body`)에서 온다.

**글자**: 밑줄과 윗줄 → `GlyphRun` → 가운뎃줄. `t = max(1, font_size / 10)`(장식을 만든 상자의 크기), 높이 `max(1, floor(t))`, 위치는 줄 위쪽(content.y)에서 밑줄 `ascent + max(1, ceil(t / 2))`, 윗줄 `-floor(t)`, 가운뎃줄 `2 * ascent / 3 - t / 2`를 더해 `floor(y + 0.5)`. 밑줄·윗줄은 글자 윤곽과 만나는 곳을 좌우 `min(t, 13)`씩 비운다(오늘 `decoration.rs`).

**마커**: `Disc`는 `FillRound`, `Circle`은 1px `FillRing`, `Square`는 `FillRect`. 위치는 `x = round(content.x)`, `y = round(content.y + floor(3 * (round(ascent) - offset) / 2))`. `Decimal`은 `GlyphRun`이고 오른쪽에 공백 하나를 둔다.

**이미지**: `Image` 상자는 배경·테두리를 그린 뒤 content 상자에 `Image` 명령. 깨진 이미지는 content 상자가 비지 않았을 때만 안쪽에 1px `#808080` 테두리.

**래스터**: 레이어의 크기는 그 안에서 그려지는 영역을 페이지로 자른 것이다. 살아 있는 레이어의 합이 256 MiB를 넘으면 그 레이어는 만들지 않고 바로 그린다(투명도가 빠진다. `shortcut:` 주석). `opacity: 0`은 통째로 건너뛴다.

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
```

```rust
/// `starfish_png::Image`와 같은 모양(두 크레이트는 서로 모른다). 알파는 언제나 255.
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
    /// 스캔이 하나도 없다.
    NoPixels,
}

/// baseline·extended(허프만, 8비트)와 progressive. 1·3·4 성분, 표본화 비율 1~4, 재시작 표식, Adobe `APP14`.
/// 스캔이 중간에 끊기면 그때까지의 계수로 그린다. 어떤 입력에도 panic 하지 않는다.
pub fn decode_rgba8(data: &[u8], max_pixels: u64) -> Result<Image, DecodeError>;
```

- 끊기거나 깨진 파일: Chrome처럼 풀린 데까지 보인다(starfish-rs는 PNG를 통째로 버린다, 측정). 머리말이 깨졌거나 한 줄도 못 풀었을 때만 `Err`다. PNG에서 CRC가 틀린 `IDAT`는 거기서 끝난 것으로 본다.
- PNG 16비트는 `(v * 255 + 32895) >> 16`으로 8비트로. 색 정보(`gAMA`, `iCCP`)와 EXIF 방향은 무시한다.
- JPEG의 수: 정수 IDCT(CONST_BITS 13), 삼각 필터 업샘플링, BT.601 정수 변환. Chrome과 PIL은 같은 픽셀을 내므로(측정) 그것을 목표로 한다. starfish-rs는 그것과 최대 3 다르다. 명세(ITU T.81)와 공개된 알고리즘 설명으로 쓰고 libjpeg의 코드를 옮기지 않는다. 옮기게 되면 `NOTICE`에 IJG 고지를 넣는다.

### 3.8 `starfish_engine`, `starfish_cli`

```rust
use std::path::Path;

/// 이미지 파일 하나의 최대 크기(바이트)와 픽셀 수, 한 페이지가 디코드하는 픽셀 수의 합.
pub const MAX_IMAGE_FILE: u64 = 64 * 1024 * 1024;
pub const MAX_IMAGE_PIXELS: u64 = 40_000_000;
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
- 읽기 전에 `std::fs::metadata`로 **보통 파일**인지와 크기를 본다. `<img src="/dev/zero">`나 FIFO가 멈추거나 메모리를 다 쓰게 하지 않으려는 것이다(Rattle 빌드에서도 `is_file`과 `len`이 맞게 나온다, 측정).
- `cli`는 `Path::new(&input).parent()`를 `base`로 넘긴다. 사용법은 그대로다. `viewport`는 `engine`이 `Viewport::from_width`로 만든다.

## 4. 작업 패키지

### 4.1 규칙

PLAN.md 4.1절의 2~7을 그대로 쓴다. 브랜치는 `m2/<id>`, PR 하나씩. 공통 완료 기준도 같다: `cargo test --workspace`, `tool/rattle.sh test <크레이트>`, `tool/check-dialect.sh`, `tool/diff-builds.sh`, 데모 골든과 차이 0. 아래의 "확인"은 거기에 더하는 것이다. `G`는 `tool/gate-m2.sh`(TOOL이 만든다): `G e2m3`은 rustc 빌드로 그 페이지를 그려 6.1절의 조건으로 골든과 비교하고, 디스플레이 덤프를 벡터와 `diff`한다. `G <이름>`은 `tests/fixtures/m2/<이름>.html`에 같은 일을 한다.

**공유 스타일 속성은 STYLE이 처음에 전부 더한다.** `ComputedStyle`의 필드, 초기값, 상속, 덤프는 STYLE이 끝내고 그 뒤로 `computed.rs`는 아무도 고치지 않는다. 그리기 속성의 **파싱**만 EFFECTS가 나중에 채운다.

### 4.2 패키지

줄 수는 코드 + 테스트의 추정이다. 테스트 이름은 `1a56606`의 것이다.

#### 웨이브 1

**STYLE** (약 950줄) — 스타일의 새 필드 전부와 배치·글자 속성의 파싱
- 소유: `crates/style/src/{computed,properties,lib}.rs`, `crates/style/src/effects.rs`(틀만), `crates/style/tests/m2.rs`; 컴파일을 위해 `crates/layout/src/boxtree.rs`(`Display`의 새 두 값을 `BlockContainer`와 `InlineBox`로 잇는 갈래만), `crates/engine/src/dump.rs`(새 필드 출력)
- 의존: PR #12, #13
- 내용: 3.2절. `properties.rs`는 `background`, `background-color`, `background-image`, `border-radius`, `box-shadow`, `opacity`를 `effects::apply(style, name, comps, em, rem)`로 넘긴다. 틀은 M1의 배경색 처리만 옮겨 담는다. 잘못된 값이 하나라도 있으면 선언 전체를 버린다(M1의 규칙. `1a56606`은 관대하다). 음수 `flex-grow`·`flex-shrink`·`gap`·`flex-basis`는 무효
- 테스트 24: `text_decoration_underline`, `text_decoration_line_combines`, `text_decoration_none`, `text_decoration_shorthand_ignores_color_style`, `list_style_type_values`, `list_style_shorthand_type`, `ua_list_style_defaults`, `list_style_inherits_to_li`, `text_decoration_not_inherited`, `position_values`, `position_bogus_stays_static`, `float_values`, `clear_both`, `offset_lengths_incl_negative_and_percent`, `positioning_not_inherited`, `display_flex_and_inline_flex`, `flex_direction_and_bogus_default`, `flex_wrap_wrap_and_wrap_reverse_deferred`, `justify_content_values`, `align_items_and_self`, `flex_longhands`, `flex_shorthand_forms`, `gap_shorthand_and_longhands`, `flex_props_not_inherited`. 새로: `decorations`의 전파와 끊김, `inf`와 `1e999px`
- 확인: `cargo test -p starfish_style`; 데모의 디스플레이 덤프가 그대로

**RASTER** (약 850줄) — 마스크, 그라디언트, 이미지, 레이어 합성, 좁은 사각형
- 소유: `crates/raster/**`
- 의존: 없음
- 내용: 3.5절의 `Mask`, `Image`, `Pixmap` 메서드와 `fill_rect`의 고침. `crates/paint`의 `round_half_up`은 그대로 둔다(글리프가 쓴다)
- 테스트 3: `blit_downscale_samples_correct_color`, `rounded_rect_corner_is_transparent_through`, `box_blur_spreads_alpha`. 새로: 정수 좌표의 각진 마스크가 `fill_rect`와 같음, 반지름 축소, 고리의 넓이, `x`·`w` 44가지 조합의 표, 유한하지 않은 값, 페이지 밖, 반투명 그라디언트가 미리 곱해 섞임, 레이어 합성식의 표
- 확인: `cargo test -p starfish_raster`; `tool/rattle.sh test raster`

**TOOL** (약 700줄, 대부분 페이지와 스크립트) — 기준과 비교 도구
- 소유: `tool/**`, `tests/{fixtures,golden,vectors}/**`, `docs/examples/**`
- 의존: 없음
- 내용: `ref-golden.sh`, `gate-m2.sh`, `chrome-diff.sh`(6.2절), `gen-images.py`(6.3절), `refdump.rs`에 페이지 하나의 디스플레이 덤프와 이미지 읽기(2.2절의 형식), `pngdiff.py --far D --max-far-pixels N`(채널 차가 D를 넘는 픽셀이 N개 이하), `diff-builds.sh`가 `docs/examples`와 `tests/fixtures/m2`도 돌게. `check-dialect.sh`는 고칠 것이 없다
- 확인: `tool/ref-golden.sh`가 2.2절의 md5를 냄; `bash -n tool/*.sh`; `pngdiff.py`의 새 옵션이 통과와 실패를 모두 보임

#### 웨이브 2

**BASE** (약 1,000줄) — 레이아웃의 뼈대. 임계 경로의 두 번째
- 소유: `crates/layout/**`; 호출부를 맞추기 위해 `crates/paint/src/{lib,display}.rs`, `crates/engine/src/{lib,dump}.rs`
- 의존: STYLE
- 내용: 3.3절과 3.4절 전부. 상자 생성(`Level`, `InlineBlock`, `Image`, 마커, flex 자식의 블록화와 익명 아이템, 블록 사이 공백), `ImageSizes`, `Viewport`, `Cx`, `Given`, `translate`, `relative_offset`, 완전한 `FloatContext`, 나머지는 임시 본문. 스켈레톤(시그니처와 임시 본문)을 먼저 병합해 웨이브 3이 시작하게 한다
  - `Float`·`Positioned`는 앞뒤에 인라인 형제가 있으면 그 인라인 묶음에 들고, 블록 사이에 있으면 블록의 자식으로 남는다
  - 마커는 첫 줄이 될 곳에 넣는다: 자식이 모두 인라인이면 맨 앞, 아니면 첫 블록이 보통 블록(`Display::Block`, 목록 항목이 아님)인 동안 그 안으로. 그런 곳이 없으면 넣지 않는다(오늘 `boxtree.rs:1010-1048`). 번호는 `<ol start>`와 `<li value>`를 따른다
  - `src`가 없는 `<img>`는 상자가 없다
- 테스트 1: `relative_shifts_paint_only_sibling_reserved`. 새로: `Level`의 표(`display` × `float` × `position`), 익명 블록과 float의 묶임, 다시 배치해도 같은 결과, `FloatContext`의 띠
- 확인: `cargo test --workspace`(M1의 레이아웃 테스트는 호출만 바뀐다); 데모 골든 차이 0

**ATTR** (약 800줄) — `style=`, 표현 속성, UA 여백, 형제 공유
- 소유: `crates/style/src/{lib,cascade,matching,ua,hints}.rs`, `crates/style/tests/attributes.rs`, `crates/css/src/{lib,parser}.rs`
- 의존: STYLE
- 내용: 3.1절과 3.2절 끝. 표현 속성: `img`의 `width`·`height`·`border`·`hspace`·`vspace`·`align`(left, right → float), `body`의 `bgcolor`·`text`, `div`·`p`·`h1`~`h6`의 `align`, `font`의 `color`·`size`·`face`, `ul`·`ol`·`li`의 `type`. `width`와 `height`는 HTML의 "치수 읽기"(`100`, `100px`, `50%`; `inf`와 음수는 무시). UA: `blockquote, figure { margin: 1em 40px }`, `dl, pre { margin: 1em 0 }`(+`listing`, `xmp`, `plaintext`), `dd { margin-left: 40px }`, `hr { margin: .5em auto; border: 1px solid gray }`, `u, ins`와 `s, strike, del`의 선, 목록 안 목록의 여백 0과 `circle`·`square`. `pre`의 공백 보존은 하지 않는다
- 새 테스트: cascade 순서 여섯 단계, `!important`와 `style=`, 값 끼워 넣기 시도, 형제가 `style`이나 `width`만 다를 때 스타일이 섞이지 않음, 요소 1만 개에 서로 다른 `style=`를 0.5초 안에
- 확인: `cargo test -p starfish_style -p starfish_css`; `dimensions_match_viewport_and_height`(`<body style='x'>`)가 그대로 통과

**INFLATE** (약 450줄) — RFC 1951
- 소유: `crates/inflate/**`
- 의존: 없음(벡터는 `gen-images.py`가 오기 전이면 직접 만든 짧은 것)
- 내용: 3.7절. 정규 허프만 표(길이 15까지), 겹치는 복사, 과잉·부족 부호표의 거부(거리 부호 하나짜리는 허용)
- 새 테스트: 세 가지 블록, `zlib`의 압축 수준 0·1·6·9로 만든 벡터, 모든 위치에서 자른 입력, 한 비트씩 뒤집은 입력, `limit` 경계, 1 GB로 부푸는 1 MB 입력이 `limit`에서 멈춤
- 확인: `cargo test -p starfish_inflate`; `tool/rattle.sh test inflate`

#### 웨이브 3

**INLINE** (약 950줄) — 줄 배치
- 소유: `crates/layout/src/{inline,replaced}.rs`, `crates/layout/tests/{inline,images}.rs`
- 의존: BASE; 테스트에 ATTR(`width=`)
- 내용: 원자 상자(`InlineBlock`, `Image`), float를 피하는 띠, 줄 중간의 float(지금 줄에 들어가면 이 줄, 아니면 다음 줄), `<br>`, 마커의 위치, `trail`, 인라인 `relative`. **줄 높이에는 낱말의 인라인 조상도 모두 들어간다**(컨테이너까지의 사슬. 조상마다 한 번 계산해 둔다). 기준선: inline-block은 마지막 줄, inline-flex는 `first_baseline`, 줄이 없으면 아래 마진 변, 이미지는 아래 마진 변. `replaced_size`는 오늘 `inline.rs:1162-1218`에서 min/max와 `aspect-ratio`를 뺀 것. `inline_widths`: 최대는 줄바꿈 없는 폭, 최소는 가장 긴 붙은 묶음
- 테스트 19: `inline_block_occupies_its_size_on_a_line`, `two_inline_blocks_side_by_side_then_wrap`, `inline_block_wraps_when_exceeding_container`, `ul_li_produces_disc_markers`, `marker_positioned_left_of_content`, `ol_produces_decimal_markers`, `list_style_none_hides_marker`, `nested_ol_numbers_restart_per_list`, `li_with_block_child_has_no_marker`(바꿈), `text_align_center_shifts_text_and_inline_block_equally`, `img_intrinsic_size_no_attrs`, `img_both_attrs_used_verbatim`, `img_one_attr_scales_preserving_aspect`, `img_height_attr_scales_width`, `img_broken_no_attrs_is_zero_box`, `img_css_width_overrides_attr`, `img_inline_flows_in_line_with_text`, `img_display_block_on_own_line`, `img_without_src_produces_no_box`. 새로: 조상 줄 높이(`strut` 페이지), `trail`과 그 장식 수, 두 번 배치
- 확인: 레이아웃 덤프로 `e2m1`의 상자 y가 벡터와 같음; `G`는 ORDER 뒤에 `ib`, `strut`

**FLOAT** (약 800줄) — float, clear, 서식 문맥
- 소유: `crates/layout/src/{float,block,margins}.rs`, `crates/layout/tests/float.rs`
- 의존: BASE
- 내용: 오늘 `block.rs:907-1190`(세로쓰기와 재사용 갈래는 빼고), `:1200-1230` `beside_floats`, `:1235-1303` `place_float`; `margins::leading`에 clearance와 자기 문맥 상자, `takes_a_line`에 새 상자들. 자기 문맥을 갖는 상자: `Level`이 `Block`이 아닌 것, `InlineBlock`, flex 컨테이너, flex 아이템, 블록 수준 `Image`, 루트. 그런 상자는 float를 피해 놓이고 안의 float를 높이로 감싼다. 자식 높이 `%`에 넘길 `cb_height`
- 테스트 8: `left_float_shortens_following_lines`, `right_float_reduces_line_end`, `two_left_floats_second_drops_down`, `two_wide_left_floats_second_drops_below`, `single_float_wider_than_cb_places_at_left`, `clear_both_drops_below_float`, `non_cleared_sibling_overlaps_float_band`, `float_does_not_advance_parent_height_no_regression_inflow`. 줄을 보는 처음 둘은 INLINE이 병합된 뒤 통과한다. 새로: 마진과 clearance, float 2,000개가 1초 안
- 확인: `G clearm`, `G bfcfloat`, `G encl`(ORDER와 INLINE 뒤)

**ORDER** (약 900줄) — 그리는 순서, 새 명령, 레이어, 이미지 저장소
- 소유: `crates/paint/src/{lib,display,raster,order,images}.rs`, `crates/engine/src/{lib,dump}.rs`
- 의존: BASE, RASTER
- 내용: 3.6절의 타입 전부와 `order.rs`. `PaintCmd`의 새 명령은 래스터까지 다 그린다(명령을 **내는** 것 가운데 그라디언트·둥근 모서리·그림자·마커는 FX, 장식은 DECO). 레이어, 이미지와 깨진 이미지, 인라인 `opacity`, 덤프의 새 줄. `engine`은 빈 `ImageStore`를 넘기고 `render`·`dump`의 인자를 3.8절대로 바꾼다. 스켈레톤을 먼저 병합한다
- 테스트 10: `decimal_marker_emits_number_glyph`, `inline_block_paints_its_background`, `paint_order_inflow_then_float_then_positioned`, `inflow_only_display_list_unchanged`, `decoded_img_emits_imageblit`, `broken_img_emits_placeholder_border`, `opacity_brackets_subtree_with_push_pop`, `opacity_half_black_over_white_is_grey`, `nested_opacity_multiplies`, `solid_block_no_regression_after_migration`. 새로: `opacity` 안의 positioned, 레이어 한도, 512겹 `opacity`
- 확인: 데모의 디스플레이 덤프가 M1 벡터와 같음; `G order`, `G opz`

#### 웨이브 4

**FIT** (약 900줄) — 내용 폭과 절대 위치
- 소유: `crates/layout/src/{intrinsic,absolute}.rs`, `crates/layout/tests/{fit,position}.rs`
- 의존: INLINE(`inline_widths`), FLOAT
- 내용: `content_widths`의 규칙
  - 자식의 기여 = 자기 `width: <px>`이거나 그 내용 폭 + 테두리·패딩 + px 마진(auto와 `%`는 0). `Positioned`와 `Marker`는 0
  - 최소 폭은 자식 중 최대. 최대 폭은 **붙어 있는 float를 더한다**: 왼쪽·오른쪽 합을 따로 두고, `clear`는 그쪽 합을 지우며, 인라인 내용과 자기 문맥을 갖는 블록은 합에 더하고, 보통 블록은 합과 비교해 큰 쪽. Chrome에서 확인한 아홉 가지 값: 70, 50, 80, 60, 40, 50, 46, 50, 40(6.2절 `floatsum`). 오늘의 starfish-rs는 더하지 않아 틀린다
  - row flex는 아이템의 합 + gap(최소 폭은 `nowrap`일 때만 합), column은 최대
  - `layout_absolutes`: 오늘 `block.rs:1416-1690`에서 anchor·ratio·static_align을 뺀 것. 기준은 가장 가까운 위치 지정된 상자의 패딩 상자, `fixed`는 `viewport`
- 테스트 3: `absolute_within_relative_parent`, `absolute_no_positioned_ancestor_uses_viewport`, `fixed_positioned_against_viewport`. 새로: 위 아홉 값, `inset: 0`에 해당하는 네 변, auto 마진, 정적 위치 네 가지, absolute 안의 absolute
- 확인: `G e2m2`, `G floatsum`(Chrome 기준 골든), `G abs1`, `G abs2`, `G ibpct`

**PNG** (약 700줄) — PNG 디코더
- 소유: `crates/png/**`
- 의존: INFLATE
- 내용: 3.7절
- 새 테스트: 색 유형과 깊이의 유효한 조합 15가지 × 인터레이스 여부, 필터 0~4, `tRNS` 세 종류, 나뉜 `IDAT`, 자기가 만든 파일(`encode_rgba8`)의 왕복, 6.3절의 깨진 파일
- 확인: `cargo test -p starfish_png`; `tool/rattle.sh test png`

**EFFECTS** (약 450줄) — 그라디언트·모서리·그림자·투명도의 파싱
- 소유: `crates/style/src/effects.rs`, `crates/style/tests/effects.rs`
- 의존: STYLE, ATTR(`parse_components`)
- 내용: `background` 줄임 속성은 색과 `linear-gradient` 하나를 받고, 빠진 쪽은 초기값으로. 그 밖의 것(`url()`, 위치, 반복)이 섞이면 색만 취한다(M1의 동작). 각도 단위 넷, 모서리, 색 위치 두 개(`red 20px 40px`)는 점 둘로. 색 하나뿐이거나 모르는 값이 있으면 선언을 버린다. `box-shadow`의 기본색은 `color`이므로 cascade 끝에서 정한다
- 테스트 9: `gradient_to_right_two_stops`, `gradient_angle_deg`, `gradient_default_direction_to_bottom`, `gradient_with_rgba_and_percent_stops`, `background_solid_no_regression`, `border_radius_shorthand_forms`, `box_shadow_forms`, `opacity_clamps`, `visual_effects_not_inherited`
- 확인: `cargo test -p starfish_style`

#### 웨이브 5

**FLEX** (약 950줄) — flexbox. 임계 경로의 끝
- 소유: `crates/layout/src/flex.rs`, `crates/layout/tests/flex.rs`
- 의존: FIT, INLINE
- 내용: 오늘 `flex.rs:157-722`에서 `order`, `align-content`(초기값 `normal` = 줄 늘림만), `wrap-reverse`, min/max, `aspect-ratio`(이미지의 비율은 남김), rtl을 뺀 것. 3.4절의 약속 4
- 테스트 22: `flex_three_items_split_equally`, `flex_three_items_split_with_gap`, `flex_grow_1_vs_2`, `flex_shrink_proportional`, `flex_shrink_zero_keeps_size`, `justify_content_center`, `justify_content_space_between`, `justify_content_space_around`, `justify_content_space_evenly`, `align_items_center_cross`, `align_items_stretch_default`, `align_self_override`, `flex_direction_column_stacks`, `flex_direction_row_reverse`, `flex_direction_column_reverse_auto_height`, `flex_direction_column_reverse_explicit_height`, `flex_direction_row_reverse_unaffected`, `flex_wrap_second_line`, `nested_flex`, `flex_basis_explicit_vs_auto`, `inline_flex_lays_out_children`, `flex_no_regression_normal_block`. 새로: 자동 최소 크기, auto 마진, 512겹 중첩이 2초 안(두 빌드)
- 확인: `G e2m3`, 6.2절의 flex 페이지 아홉 개

**FX** (약 700줄) — 배경·모서리·그림자·마커를 명령으로
- 소유: `crates/paint/src/{display,effects,raster,lib}.rs`
- 의존: ORDER, EFFECTS, INLINE
- 내용: 3.6절의 "상자 하나", "마커", 각도 → 방향, 그라디언트의 위치 풀기(오늘 `paint/src/gradient.rs:23-45`)
- 테스트 13: `marker_emits_bullet_glyph`(바꿈), `gradient_div_emits_gradient_rect_not_fillrect_bg`, `box_shadow_emitted_before_background`, `rounded_bg_emits_fillrect_with_radius`, `gradient_to_bottom_varies_top_to_bottom`, `gradient_to_right_varies_left_to_right`, `rounded_corner_is_background_through`, `box_shadow_paints_dark_pixels_at_offset`, `box_shadow_blur_is_a_gradient`, `rounded_border_no_bg_interior_is_canvas`, `rounded_border_opaque_bg_interior_is_bg`, `thick_border_on_small_box_no_panic`, `huge_box_shadow_blur_does_not_panic`. 새로: `sin_cos` 표(0, 45, 90, 180, 270, 음수, 1e9)
- 확인: `G e2m5`, `G radius`, `G gradcanvas`

**JPEG-A** (약 950줄) — baseline
- 소유: `crates/jpeg/**`
- 의존: 없음(벡터는 TOOL)
- 내용: 표식, 허프만, IDCT, 업샘플링, 색 변환, 재시작 표식, 1·3·4 성분. progressive는 `Unsupported`
- 새 테스트: 6.3절의 baseline 벡터, 깨진 파일
- 확인: `cargo test -p starfish_jpeg`; `tool/rattle.sh test jpeg`

#### 웨이브 6

**DECO** (약 500줄) — 글자 장식
- 소유: `crates/paint/src/{decoration,display,lib}.rs`, `crates/font/src/lib.rs`
- 의존: FX(같은 `display.rs`), INLINE(`trail`)
- 내용: 3.6절의 "글자", 3.5절의 `glyph_outline`. 획 피하기는 평탄화한 윤곽이 선의 띠와 만나는 구간(오늘 `decoration.rs`의 `crossing`)
- 테스트 3: `underline_emits_fillrect_below_baseline`, `combined_decoration_emits_three_rects`, `marker_is_not_decorated`(둘은 바꿈). 새로: `g`·`p`·`j`에서 끊김, 부모의 큰 글자, 상자 둘의 겹침
- 확인: `G e2m1`, `G deco`

**IMAGES** (약 500줄) — 파일에서 화면까지
- 소유: `crates/engine/**`, `crates/cli/src/main.rs`, `NOTICE`
- 의존: PNG, JPEG-A, ORDER, INLINE
- 내용: 3.8절
- 테스트 10: `decodes_2x2_png`, `missing_file_is_none_and_cached`, `non_image_file_is_none`, `resolve_relative_and_absolute`(바꿈), `intrinsic_size_via_trait`, `img_upscaled_pixels_match_source`, `broken_img_render_does_not_panic`, `img_huge_attr_render_does_not_hang`, `img_inf_attr_falls_back_to_intrinsic`, `img_intrinsic_render_height_grows`. 새로: 같은 `src` 1,000개가 한 번만 디코드됨, `/dev/zero`, 폴더, FIFO, 한도 셋
- 확인: `G e2m4`; `G images`

**JPEG-B** (약 450줄) — progressive
- 소유: `crates/jpeg/**`
- 의존: JPEG-A
- 내용: 계수 버퍼(`i16`), DC·AC의 처음과 정밀화 스캔, EOB 런. 스캔 수는 100까지, 넘으면 거기서 그린다
- 새 테스트: progressive 벡터가 같은 그림의 baseline과 같음, 스캔 중간에서 끊긴 파일, 스캔 10만 개짜리 파일
- 확인: `cargo test -p starfish_jpeg`

구현이 아닌 일: **V-REF**(검증자, TOOL 직후) — `tool/ref-golden.sh`를 돌려 골든과 벡터를 커밋. **V-GATE**(검증자, 병합마다) — 공통 완료 기준. **V-M2**(검증자, 끝) — 6절 전부와 README의 기능 목록.

### 4.3 파일 소유의 겹침

같은 웨이브 안에서 겹치는 파일은 없다. 웨이브를 넘어 이어받는 파일:

| 파일 | 순서 |
|---|---|
| `style/src/lib.rs` | STYLE → ATTR |
| `style/src/effects.rs` | STYLE(틀) → EFFECTS |
| `layout/src/{inline,replaced}.rs` | BASE(틀) → INLINE |
| `layout/src/{block,margins,float}.rs` | BASE → FLOAT |
| `layout/src/{intrinsic,absolute}.rs` | BASE(틀) → FIT |
| `layout/src/flex.rs` | BASE(틀) → FLEX |
| `layout/src/{lib,boxtree}.rs` | STYLE(`match` 갈래 하나) → BASE. 그 뒤로 고치지 않는다 |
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
| 0 | PR #12, #13 병합 | – |
| 1 | STYLE, RASTER, TOOL | 웨이브 0 |
| 2 | BASE, ATTR, INFLATE | STYLE (INFLATE는 아무 때나) |
| 3 | INLINE, FLOAT, ORDER | BASE의 스켈레톤; ORDER는 RASTER도 |
| 4 | FIT, PNG, EFFECTS | INLINE·FLOAT; INFLATE; ATTR |
| 5 | FLEX, FX, JPEG-A | FIT; ORDER·EFFECTS; – |
| 6 | DECO, IMAGES, JPEG-B | FX; PNG·JPEG-A·ORDER; JPEG-A |
| 7 | V-M2 | 전부 |

패키지 18개, 약 13,500줄(테스트와 페이지 포함), 동시에 셋까지. 웨이브는 장벽이 아니다: 의존이 병합되고 자리가 비면 다음 것을 시작한다. 이음매가 없는 INFLATE, PNG, JPEG-A, JPEG-B는 빈자리를 메우는 데 쓴다.

```
STYLE ─► BASE ─► INLINE ─► FIT ─► FLEX ─────────────► V-M2
            └──► FLOAT ─┘                              ▲
            └──► ORDER ──────► FX ─► DECO ─────────────┤
RASTER ─────────┘   ATTR ─► EFFECTS ─┘                  │
INFLATE ─► PNG ─┬─► IMAGES ────────────────────────────┘
JPEG-A ─────────┘   (+ ORDER, INLINE)    JPEG-A ─► JPEG-B
```

임계 경로는 STYLE → BASE → INLINE → FIT → FLEX의 다섯이다(약 4,750줄). 여섯 번째 웨이브가 있는 것은 `display.rs`를 ORDER → FX → DECO가 차례로 고치기 때문이다. 가장 위험한 것은 BASE다: 다섯 패키지가 그 이음매를 기다린다.

## 6. 검증

### 6.1 통과 조건

PLAN.md M2 행의 잠정값(채널 차 ≤ 2, 0.5 %)은 둥근 모서리에서 지킬 수 없다. 정확한 넓이와 starfish-rs(tiny-skia의 4×4 표본)를 비교하면 모서리 넷짜리 상자 하나에서 100~200픽셀이 2를 넘고 최대 30이다. 그런데 starfish-rs와 Chrome도 서로 그만큼(최대 63) 다르다(측정). tiny-skia의 표본 방식을 약 900줄로 옮기는 대신 조건을 이렇게 정한다.

| 페이지 | 조건(골든과 비교, `pngdiff.py`) | 디스플레이 덤프 |
|---|---|---|
| `e2m2`, `e2m3`, 텍스트와 사각형뿐인 페이지 | 다른 픽셀 0 | 벡터와 같음 |
| `e2m1` | 마커 점 셋(`39,134`~`43,138`, `39,153`~`43,157`, `39,172`~`43,176`) 밖은 0 | 같음 |
| `e2m4` | 다른 픽셀 0. 안 되면 이미지 안에서만 채널 차 ≤ 1 | 같음 |
| `e2m5`, 둥근 모서리·그라디언트·그림자 페이지 | 채널 차 > 2인 픽셀 ≤ 0.25 %, 최대 40 | 같음 |
| M1의 데모 | 다른 픽셀 0 | 같음 |

두 빌드는 모든 페이지에서 덤프와 PNG가 바이트까지 같아야 한다(`diff-builds.sh`). 덤프가 벡터와 다른데 그림이 통과하면 통과가 아니다.

### 6.2 Chrome 비교

`tool/chrome-diff.sh <이름>…`: `google-chrome --headless=new --screenshot`(창 크기 = 골든 크기, 배율 1)으로 찍어 골든과 우리 그림을 각각 비교한다. 배치 페이지의 글자는 투명하게 해서 글자 윤곽의 차이를 뺀다. CI가 아니라 V-M2와 "레퍼런스가 틀렸다"고 주장하는 PR에서 쓴다.

`tests/fixtures/m2/`의 페이지. 이 계획이 쓴 사본이 `/home/bwikbs/.cache/rattle-review/m2-plan/img/pr/`에 있다(`gen.py`). TOOL이 거기서 가져와 저장소에 둔다.

| 무리 | 이름 | starfish-rs(8866dd1)와 Chrome |
|---|---|---|
| float | `clearm`, `bfcfloat`, `inlfloat`, `encl` | 같음 |
| | `floatsum`, `floatsum2` | **starfish-rs가 틀림**: shrink-to-fit에서 float를 더하지 않아 아래로 떨어진다. 골든을 Chrome에서 만든다 |
| 인라인 | `ib`, `ibpct`, `strut`, `rel` | 같음 |
| | `inlrel` | 조금 다름. 우리는 둘 다와 다르다(1.2절). 게이트에서 뺀다 |
| 위치 | `abs1`, `abs2`, `fixed` | 같음(`fixed`는 창 높이 = 폭 × 0.75로 찍어 위 300행을 비교) |
| flex | `flexbase`, `flexshrink`, `flexcol`, `flexwrap`, `flexauto`, `flexbl`, `flexnest`, `flexabs`, `flexfloat` | 같음 |
| 순서 | `order`, `opz` | 같음 |
| 목록·UA | `marker`, `quote` | 상자는 같고 글자 윤곽만 다름. `quote`에서 `<pre>`(고정폭 글꼴)와 `<hr>`(입체 테두리)는 지우고 쓴다 |
| 그리기 | `radius`, `gradcanvas` | 모서리의 안티에일리어싱만 다름 |
| | `shad`, `grad` | 1.2절에서 뺀 값(그림자 둘, `inset`, 중간점, `url()`)을 지우고 쓴다. 흐린 그림자는 최대 6(둥근 상자 23) 다르다 |
| 글자 장식 | `deco` | 거의 같음. inline-block 옆 공백만 다르므로 그것을 지우고 쓴다 |
| 배경 | `bgpx`, `neg` | `neg`(1px보다 좁고 음수 자리)는 **starfish-rs가 틀림**. 골든을 Chrome에서 만든다 |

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
| 파일 크기 | 64 MiB, 보통 파일만 | 깨진 이미지 |
| 이미지 하나 | 40,000,000픽셀(RGBA 160 MB). 할당 전에 머리말로 검사 | `TooLarge` |
| 한 페이지의 합 | 100,000,000픽셀. 문서 순서로 센다 | 그 뒤 이미지는 깨짐 |
| inflate 출력 | 행 크기로 계산한 정확한 바이트 수 | 거기서 멈추고 그 앞까지 씀 |
| 허프만 부호 | 15비트(PNG), 16비트(JPEG). 넘치는 표는 거부 | 깨진 데이터 |
| JPEG 스캔 수 | 100 | 그때까지의 계수로 그림 |

깨진 입력 시험(세 디코더 모두, 두 빌드 모두): 모든 위치에서 자르기, 모든 비트 뒤집기(1 KB 이하 파일), 머리말의 폭·높이를 0·1·2³¹−1로, 길이 필드를 `0xFFFFFFFF`로, 정해진 씨앗의 무작위 바이트 1만 개. 조건은 panic과 멈춤이 없고 `rgba.len()`이 맞는 것이다.

### 6.4 메모리와 시간

`cap.sh 3G` 안에서, `-O3` Rattle 빌드와 rustc 릴리스 빌드 둘 다. 값은 상한이다 **(추정 — 첫 측정 뒤 V-M2가 조인다)**.

| 입력 | 시간 | 최대 메모리 |
|---|---:|---:|
| `e2m1`~`e2m5` 각각 | 0.5초 | 100 MB |
| 요소 1만 개(float, inline-block, flex 아이템을 섞음) | 2초 | 300 MB |
| flex 512겹, inline-block 512겹, `absolute` 512겹 | 2초 | 200 MB |
| `opacity` 512겹, 800 × 20,000 페이지 | 10초 | 700 MB |
| `blur` 100px 그림자 1,000개, 800 × 600 | 10초 | 100 MB |
| 40 Mpx PNG 하나, 40 Mpx progressive JPEG 하나 | 각 5초 | 700 MB |
| 100 Mpx 어치 이미지 | 15초 | 1.3 GB |

재귀가 깊어지는 곳(`layout_block` → flex → `layout_block`)은 스택이 넘치면 메시지 없이 죽는다(toolchain.md 3.5). 512겹 시험을 Rattle의 기본 빌드로도 돌린다.

### 6.5 방언

이 계획이 쓰는 구문은 작은 프로그램으로 시험했고 두 컴파일러의 출력이 같았다(측정): 제네릭 필드를 빌린 문맥 구조체와 `&mut` 재귀, `Option<Rc<구조체>>`의 `as_deref`, 비트 집합의 연관 상수, `const`에서 만든 지그재그 표, `u64` 비트 버퍼, `std::array::from_fn`, `f32::total_cmp`, `BTreeMap::entry`, 레이어 스택의 `last_mut`, `Path::parent`·`join`, `fs::metadata`, `Read::take`. 새로 피할 것은 `sin`·`cos`(3.6절)뿐이고 `dyn`, `HashMap`, `RefCell` 금지는 그대로다. 그래서 `ImageSource`를 트레이트 대신 `ImageSizes` 값으로, 캐시를 `BoxTree::memo`로 바꿨다.

## 7. 위험과 결정

### 7.1 소유자가 정할 것

1. **starfish-rs의 M2에 없지만 흔한 것을 넣을지** (기본: 넣지 않고 M2 다음의 첫 묶음으로). 실제 페이지에서 가장 눈에 띄는 것은 인라인 요소의 배경·테두리·패딩(`<span class="badge">`), `box-sizing: border-box`, `max-width`, `overflow: hidden`이다. 넣는다면 인라인 상자가 약 700줄, 나머지가 합쳐 약 600줄이고 INLINE과 BASE의 이음매가 바뀌므로 **웨이브 2 전에** 정해야 한다.
2. **안티에일리어싱의 통과 조건** (기본: 6.1절). 픽셀까지 같게 하려면 tiny-skia(BSD-3)의 경로 래스터를 옮겨야 하고, 그래도 Chrome과의 거리는 줄지 않는다.
3. **페이지가 읽을 수 있는 이미지 경로** (기본: starfish-rs처럼 절대 경로와 `..`을 허용하고 보통 파일만 읽는다). 믿을 수 없는 HTML을 다룰 계획이면 문서의 폴더 안으로 제한하는 편이 낫다. 두 줄 차이다.

한도 값(6.3절), progressive JPEG를 넣는 것, 끊긴 이미지를 보이는 것은 기본값으로 정했고 따로 묻지 않는다. 일정이 밀리면 뺄 순서는 JPEG-B, DECO의 획 피하기, ATTR의 `font`다.

### 7.2 위험

- **BASE의 이음매가 틀리면 다섯 패키지가 멈춘다.** 그래서 스켈레톤을 먼저 병합하고 임시 본문으로 M1의 테스트를 통과시킨다. 이음매를 바꾸는 PR은 이 문서의 3.4절을 같이 고친다.
- **마진 상쇄와 float가 만나는 곳**이 레이아웃에서 가장 틀리기 쉽다. starfish-rs의 이 부분은 여러 번 고쳐진 코드다. FLOAT는 새로 설계하지 말고 오늘의 순서를 그대로 옮긴다.
- **그림자의 비용은 상자 수 × 페이지 크기다.** 6.4절의 시험을 넘는 페이지는 막지 않는다(M1의 글리프와 달리 화면 안의 일이다).
- `render`와 `layout`의 인자가 바뀌어 M1 테스트의 호출 70여 곳이 바뀐다. BASE와 ORDER의 PR에서 호출 말고 기대값이 바뀌었는지를 리뷰어가 본다.
- PIL이 없는 PC에서는 이미지 벡터를 다시 만들 수 없다. 만든 것을 커밋하므로 시험은 돈다.
- C++ 엔진(LGPL)의 코드·주석·표를 옮기지 않는다. JPEG의 양자화·허프만 기본표는 파일에 들어 있으므로 필요 없다.
