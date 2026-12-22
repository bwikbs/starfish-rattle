# starfish-rs 분석 — Rattle 포팅 계획용

- 대상: `refs/starfish-rs` @ `8866dd1` (2026-12-22, 커밋 668개, Epic 1–132). 이 문서의 모든 경로는 그 저장소 루트 기준이다.
- 방법: 소스·문서·`Cargo.toml`/`Cargo.lock` 읽기, `git archive`로 옛 커밋을 임시 폴더에 풀어 줄 수 세기, 글꼴 파일 표 직접 파싱. **빌드와 테스트는 돌리지 않았다.** 따라서 "이 코드가 이 PNG를 낸다"는 식의 문장은 코드 읽기에 근거한 것이고, 실행으로 확인한 것이 아니다.
- 줄 수: `.rs` 파일의 물리적 줄 수. "코드"는 `#[cfg(test)] mod … { }` 블록과 `tests/` 디렉터리, `#[cfg(test)] mod x;`로 선언된 파일을 뺀 값이고 "테스트"는 그 나머지다(스크립트로 중괄호 들여쓰기를 따라 셌으므로 ±1 % 오차 가능).
- **추정**이라고 적은 것은 코드에서 직접 확인하지 못한 추론이다. Rattle 쪽 크기 추정은 전부 "Rust로 쓴다면 몇 줄"이며 증명 의무에 드는 줄은 넣지 않았다.

## 0. 한눈에

| 항목 | 값 |
|---|---|
| 전체 Rust | 170,670줄 = 코드 112,527 + 테스트 61,848 (`#[test]` 3,083개) |
| 그 밖 | JS shim 11,473줄(`crates/js/src/**/*.js`, `include_str!`), 글꼴 12개(`crates/paint/assets/*.ttf`, 4.9 MB), 고친 Boa 사본 177,474줄(`third_party/boa_*`) |
| 외부 크레이트 | `Cargo.lock` 333개 중 워크스페이스 12개를 뺀 321개. 직접 의존은 21개(§3) |
| Epic 1 완료 커밋 | `31d09d3` (2026-06-05): Rust 6,755줄 = 코드 4,365 + 테스트 2,418, 테스트 170개, 외부 의존 `tiny-skia`, `fontdue` 둘뿐 |
| Epic 2 / 3 완료 | `1a56606`: 11,850줄(코드 7,322) / `a905b2d`: 13,538줄(코드 8,015) |
| 골든 | `tests/golden/demo.png` 800×240, `docs/examples/demo.html`을 `--width 800`으로 렌더한 것. CI가 `cmp`로 바이트 비교(`.github/workflows/ci.yml:52-58`) |

가장 중요한 사실 네 가지:

1. **DOM은 이미 arena + index다.** `Rc<RefCell<>>`/`Weak`로 엮인 그래프는 `dom`·`html`·`css`에 하나도 없고, `style`·`layout`·`paint`의 `Rc`는 전부 캐시·공유용이다(§2). 공유 소유 그래프는 `js`(Boa GC)에만 있다.
2. **글리프 래스터라이저는 손으로 쓴 297줄**(`crates/paint/src/glyph.rs`, fontdue 알고리즘의 포팅)이고, 사각형은 정수 픽셀로 반올림해 채운다. 그래서 데모 골든 경로에서 `tiny-skia`가 하는 일은 "픽셀 버퍼 + 불투명 사각형 채우기 + PNG 저장"뿐이다.
3. **텍스트는 `rustybuzz`로 shaping한다.** 골든의 "starfish"에는 `fi` 합자가 있고 커닝도 들어간다. 골든을 픽셀 단위로 맞추려면 GSUB 합자와 GPOS 쌍 커닝이 필요하다(§3.2).
4. **Epic 1 커밋의 코드는 오늘의 골든을 내지 못한다.** 그때는 마진 상쇄가 없고(`31d09d3`의 `crates/layout/src/block.rs:1` "No margin collapsing") UA 마진이 px 고정이며 글자를 하나씩 fontdue로 그렸다. 첫 마일스톤의 크기는 Epic 1 커밋으로 가늠하되, 동작은 오늘 트리의 데모 경로를 따라야 한다(§4.3).

## 1. 모듈 맵

### 1.1 의존 순서

`crates/*/Cargo.toml`의 `[dependencies]` 그대로다. 화살표는 "오른쪽이 왼쪽에 의존".

```
층 0   dom            css            net
        │              │              │   (net: url, ureq, base64, encoding_rs, cookie_store, ring, tungstenite)
층 1   html ◄─dom      │              │
        │              │              │
층 2   style ◄─ dom, css              │   (+ unicode-bidi)
        │                             │
층 3   layout ◄─ dom, css, style      │   (+ unicode-bidi, unicode-properties)
        │                             │
층 4   js ◄─ dom, html, css, style, layout, net     (선택 기능 `js`; + boa_engine, boa_gc, encoding_rs, getrandom, serde_json, ring)
        │
층 5   paint ◄─ dom, html, css, style, layout, net, [js]   (+ tiny-skia, fontdb, rustybuzz, image)
        │
층 6   engine ◄─ css, style, layout, net, paint            (라이브러리 이름 `starfish`)
        │
층 7   capi ◄─ engine        cdp ◄─ engine (+ base64, serde_json, tungstenite)
        │
층 8   cli ◄─ engine, net, paint, [cdp]                    (+ minifb, serde_json)
```

- `dom`, `css`, `html`, `engine`, `capi`는 외부 의존이 없다.
- `js`가 `paint`보다 아래에 있어서, 스크립트가 페인트 쪽 기능을 써야 할 때는 `thread_local`에 함수 객체를 꽂는 역방향 주입을 쓴다: `starfish_js::set_canvas_rasterizer`, `set_text_measurer`, `set_image_sizer`, `set_sheet_collector`, `set_smil_sampler` 등(`crates/js/src/lib.rs:45-51`). `style`도 같은 식으로 글꼴 단위를 받는다(`crates/style/src/lib.rs:123-133`, `crates/layout/src/measure.rs:96`). Rattle에는 `thread_local`도 trait object도 없거나 비싸므로 이 주입들은 **명시적 인자**로 바꿔야 한다.
- `js` 없이도 빌드된다: `cargo build -p starfish-cli --no-default-features`(`docs/design/E104-M5.md`). 그때 `crates/paint/src/nojs.rs`(233줄)가 `starfish_js`라는 이름으로 대역을 선다(`crates/paint/src/lib.rs:27-30`). 이 최소 빌드도 같은 골든을 낸다(`ci.yml:92-96`). **Rattle 포트의 1차 목표는 이 최소 빌드에 해당한다.**

### 1.2 크레이트별 합계

| 크레이트 | 코드 | 테스트 | `#[test]` | 워크스페이스 의존 | 외부 의존 |
|---|---:|---:|---:|---|---|
| `dom` | 3,875 | 1,623 | 68 | – | – |
| `html` | 2,247 | 1,545 | 87 | dom | – |
| `css` | 7,527 | 2,530 | 182 | – | – |
| `style` | 22,740 | 11,515 | 716 | dom, css | unicode-bidi |
| `layout` | 13,822 | 11,204 | 503 | dom, css, style | unicode-bidi, unicode-properties |
| `paint` | 24,724 | 20,883 | 823 | dom, html, css, style, layout, net, js? | tiny-skia, fontdb, rustybuzz, image |
| `net` | 2,427 | 1,620 | 82 | – | url, ureq, base64, encoding_rs, cookie_store, ring, tungstenite? |
| `js` | 24,111 | 9,133 | 468 | dom, html, css, style, layout, net | boa_engine, boa_gc, encoding_rs, getrandom, serde_json, ring? |
| `engine` | 6,773 | 822 | 124 | css, style, layout, net, paint | – |
| `cdp` | 1,954 | 242 | 3 | engine | base64, serde_json, tungstenite |
| `cli` | 2,073 | 701 | 26 | engine, net, paint, cdp? | minifb, serde_json |
| `capi` | 254 | 30 | 1 | engine | – |
| **합계** | **112,527** | **61,848** | **3,083** | | |

`engine/src/shell_tests.rs`와 `shell_mock_tests.rs`(합쳐 약 3,100줄)는 `shell.rs:1505-1511`에서 `#[cfg(test)] #[path = …]`로 붙는 테스트 파일인데, 집계 스크립트가 `#[path]`를 따라가지 못해 위 표에서 "코드"로 잡혔다. 실제 `engine` 코드는 3,700줄 안팎이다(추정).

### 1.3 `dom` — arena DOM (코드 3,875)

| 파일 | 코드 | 테스트 | 내용 |
|---|---:|---:|---|
| `src/lib.rs` | 2,075 | 707 | `NodeId`, `Node`, `NodeKind`, `Element`, `Attr`, `Document`와 트리 연산, 직렬화, Canvas 명령 타입(`CanvasOp`), 선택·스크롤·shadow root 부가 상태 |
| `src/editing.rs` | 853 | 294 | `contenteditable` / `execCommand` (E101) |
| `src/forms.rs` | 285 | 192 | 폼 컨트롤 상태 `ControlState` (E114) |
| `src/select.rs` | 346 | 236 | `<select>` 선택 상태 |
| `src/sanitize.rs` | 268 | 172 | input 값 정제 |
| `src/memory.rs` | 48 | 22 | `MemoryReport` 구현 |

다른 크레이트가 쓰는 인터페이스(`crates/dom/src/lib.rs`):

```rust
pub struct NodeId(u32);                         // :26  index()/from_index()
pub struct Node { pub kind: NodeKind, parent, first_child, last_child, prev_sibling, next_sibling: Option<NodeId> }  // :52
pub enum NodeKind { Document, Doctype(Doctype), Element(Element), Text(String), Comment(String),
                    ProcessingInstruction(String, String), ShadowRoot(ShadowMode), DocumentFragment }               // :71
pub struct Element { pub name: String, pub attrs: Vec<Attr>, pub state: Option<Box<ControlState>> }                  // :106
pub struct Attr { pub name: String, pub value: String }                                                             // :116
impl Document {
    pub fn new() -> Document;                                             // :496
    pub fn root(&self) -> NodeId;                                         // :820
    pub fn create_element(&mut self, name: &str) -> NodeId;               // :1011
    pub fn create_text(&mut self, data: &str) -> NodeId;                  // :1029
    pub fn append_child(&mut self, parent: NodeId, child: NodeId);        // :1064
    pub fn insert_before(..); pub fn detach(&mut self, id: NodeId);       // :1127, :1085
    pub fn kind(&self, id: NodeId) -> &NodeKind;                          // :1177
    pub fn parent / first_child / next_sibling / last_child / prev_sibling(&self, id) -> Option<NodeId>;  // :1181-1197
    pub fn children(&self, id: NodeId) -> Vec<NodeId>;                    // :1202
    pub fn tag_name(&self, id: NodeId) -> Option<&str>;                   // :1215
    pub fn get_attribute(&self, id: NodeId, name: &str) -> Option<&str>;  // :1223
    pub fn set_attribute(&mut self, id: NodeId, name: &str, value: &str); // :1245
    pub fn element_index(..) / is_root_element(..) / is_empty_element(..) // :1660-1754, 구조 의사 클래스용
    pub fn serialize(&self, id: NodeId) -> String;                        // :1974, 테스트가 쓰는 S-식 출력
}
```

Epic 1 시점의 `dom`은 `lib.rs` 하나 258줄이었다.

### 1.4 `html` — 파서 (코드 2,247)

| 파일 | 코드 | 테스트 | 내용 |
|---|---:|---:|---|
| `src/tokenizer.rs` | 529 | 381 | 문자 단위 토크나이저. `Token { Doctype, StartTag, EndTag, Character(char), Comment, Eof }`(`:11`), 모드 `Data/RawText/RcData`(`:33-39`) |
| `src/tree_builder.rs` | 905 | 76 | 삽입 모드 열거(`:11`), void 요소, 자동 닫기, 문서 모드 판정(`doctype_mode` `:99`), SVG 이름 보정, 선언적 shadow root |
| `src/entities.rs` | 421 | 0 | 문자 참조 표(`NAMED_ENTITIES` `:10`, `LEGACY_ENTITIES` `:245`) |
| `src/xml.rs` | 376 | 143 | XML/XHTML 파서 (E107) |
| `src/lib.rs` | 16 | 945 | 재수출과 트리 모양 테스트 48개 |

공개 인터페이스: `pub fn parse(html: &str) -> Document`(`tree_builder.rs:853`), `parse_in_mode(html, context: Option<&str>, mode: DocumentMode) -> Document`(`:864`), `parse_xml(text: &str) -> Document`(`xml.rs:19`), `pub mod tokenizer`.

`Tokenizer<'a>`는 입력 `&'a str`을 빌리는 수명 인자 하나만 쓴다(`tokenizer.rs:43-54`). WHATWG 사양의 전체 상태 기계가 아니라 "실용 부분집합"이다(파일 머리말).

### 1.5 `css` — 토크나이저·파서·모델 (코드 7,527)

| 파일 | 코드 | 테스트 | 내용 |
|---|---:|---:|---|
| `src/tokenizer.rs` | 460 | 228 | `Token` 22종(`:9`), `Tokenizer<'a>::next_token`(`:93`) |
| `src/parser.rs` | 3,465 | 0 | 규칙·선언·셀렉터·at-rule(`@media`, `@supports`, `@layer`, `@container`, `@scope`, `@font-face`, `@keyframes`, `@property`, `@counter-style`, `@import`, 중첩) 파싱. 진입점 `parse(css) -> Stylesheet`(`:52`) |
| `src/model.rs` | 492 | 0 | `Stylesheet`, `Rule`, `Declaration`, `Value`, `Component`, `Rgba`, at-rule 블록 타입 |
| `src/selector.rs` | 511 | 0 | `Selector`, `SelectorPart`, `Compound`, `Combinator`, `PseudoClass`(45종), `PseudoElement`, `Nth`, `Specificity` |
| `src/color.rs` | 2,033 | 532 | `parse_color(&str) -> Option<Rgba>`(`:46`), CSS Color 4 전체(`oklch`, `lab`, `color-mix`, 상대 색, 시스템 색, 이름 148개), 직렬화 |
| `src/math.rs` | 518 | 30 | `calc()` 지정값 직렬화와 타입 검사 (E109) |
| `src/lib.rs` | 48 | 1,740 | `parse_stylesheet(css: &str) -> Stylesheet`(`:36`), `parse_component_values(s: &str) -> Vec<Component>`(`:43`), 테스트 128개 |

파싱은 실패하지 않는다(나쁜 규칙은 버림, `lib.rs:5-7`).

### 1.6 `style` — cascade와 계산값 (코드 22,740)

| 파일 | 코드 | 테스트 | 내용 |
|---|---:|---:|---|
| `src/properties.rs` | 7,952 | 949 | `apply_declaration`(`:461`): 속성 이름 문자열에 대한 거대한 `match`. 속성 이름 284개(추정: match 팔 집계) |
| `src/computed.rs` | 3,230 | 0 | `ComputedStyle`(`:1984-2492`, 필드 약 190개)과 값 타입 124개(`Length`, `Display`, `LineHeight`, …), 초기값·상속 |
| `src/lib.rs` | 2,307 | 8,277 | `StyledTree`, `Viewport`, `style_tree*`, 재스타일, 애니메이션·전환 샘플링, 테스트 555개 |
| `src/cascade.rs` | 1,624 | 298 | 출처·레이어·특이도 정렬, 매칭 캐시, `cascade_shared`(`:750`), `cascade_pseudo`(`:1249`) |
| `src/serialize.rs` | 1,474 | 28 | `getComputedStyle` 직렬화 (E108) |
| `src/matching.rs` | 798 | 440 | `matches(doc, element, selector) -> bool`(`:30`), 의사 클래스, 폼 유효성 |
| `src/calc.rs` | 798 | 347 | `calc()`/수학 함수 트리 `MathExpr` |
| `src/shorthands.rs` | 694 | 22 | 단축 속성 표 |
| `src/counters.rs` | 679 | 133 | CSS 카운터, `@counter-style`, 목록 마커 서식 |
| `src/grammar.rs` | 578 | 70 | `el.style` 값 문법 검사 (E113) |
| `src/restyle_mutation.rs` | 483 | 0 | 변이 후 증분 재스타일 (E103) |
| `src/grid.rs` | 440 | 54 | grid 템플릿 값 |
| `src/hints.rs` | 347 | 47 | HTML 표현 속성 힌트(`width=`, `bgcolor=` 등) |
| `src/interpolate.rs` | 291 | 189 | 애니메이션 보간 |
| `src/rule_index.rs` | 290 | 154 | 규칙 색인과 조상 Bloom 메모 (E91) |
| `src/ua.rs` | 187 | 15 | UA 스타일시트 문자열(`UA_CSS` `:7-152`)과 quirks 추가분 |
| `src/memory.rs` 185, `gradient.rs` 180, `media.rs` 97, `selection.rs` 52, `container.rs` 32, `supports.rs` 22 | | | 보조 |

공개 인터페이스(`crates/style/src/lib.rs`):

```rust
pub struct Viewport { pub width: f32, pub height: f32, pub container_inline: f32, pub container_block: f32,
                      pub prefs: MediaPrefs, pub font: FontUnits }                                   // :93
pub struct StyledTree { styles: HashMap<NodeId, Rc<ComputedStyle>>, before/after/marker/…: HashMap<NodeId, Box<(ComputedStyle, String)>>, … }  // :250
impl StyledTree { pub fn computed(&self, id: NodeId) -> &ComputedStyle;                              // :356
                  pub fn get(&self, id: NodeId) -> Option<&ComputedStyle>;                           // :361
                  pub fn pseudo(&self, id: NodeId, side: PseudoElement) -> Option<&(ComputedStyle, String)>; } // :367
pub fn style_tree(doc: &Document, author_sheets: &[Stylesheet]) -> StyledTree;                       // :527 (800×600)
pub fn style_tree_vp(doc: &Document, author_sheets: &[Stylesheet], vp: Viewport) -> StyledTree;      // :535
pub fn set_font_units(f: Rc<dyn Fn(&ComputedStyle) -> FontUnits>);                                   // :131
pub use matching::matches; pub use computed::{ComputedStyle, Length, Display, …}                     // :39-72
```

### 1.7 `layout` — 박스 트리와 배치 (코드 13,822)

| 파일 | 코드 | 테스트 | 내용 |
|---|---:|---:|---|
| `src/inline.rs` | 3,968 | 637 | 줄 나누기, 줄 상자, bidi 재배열, `vertical-align`, 대체 요소 크기, `text-overflow`, `::first-line`. 진입점 `layout_inline`(`:1852`) |
| `src/block.rs` | 1,840 | 502 | 블록 폭·높이, `layout_block_children`(`:907`), inline-block(`:669`), float 배치(`:1235`), 절대 위치(`:1416`) |
| `src/boxtree.rs` | 1,701 | 217 | `LayoutBox`(`:130`), `BoxKind`(`:25`), `BoxStyleRef`(`:107`), 박스 생성(`build_box_tree` `:1484`), 공백 처리(`collapse_ws` `:337`), 익명 블록, 마커 |
| `src/grid.rs` | 1,083 | 242 | CSS Grid |
| `src/table.rs` | 1,044 | 244 | 표 레이아웃, 테두리 상쇄 |
| `src/flex.rs` | 722 | 612 | Flexbox(`layout_flex` `:157`) |
| `src/lib.rs` | 544 | 7,137 | `layout()`(`:210`), `relayout()`(`:386`), 테스트 340개 |
| `src/form.rs` | 489 | 436 | 폼 컨트롤 고유 크기와 라벨 |
| `src/tracks.rs` 315, `float.rs` 304, `intrinsic.rs` 251, `responsive.rs` 232, `multicol.rs` 231, `cache.rs` 227, `rects.rs` 205, `margins.rs` 197, `pin.rs` 181, `measure.rs` 175, `dimensions.rs` 66, `memory.rs` 47 | | | 트랙 크기, float 문맥, 고유 폭, `srcset`, 다단, 측정 캐시, 변환 사각형, **마진 상쇄**, sticky/fixed, 측정 trait, 기하 타입 |

공개 인터페이스:

```rust
pub fn layout(doc: &Document, styled: &StyledTree, viewport_width: f32,
              measurer: &dyn TextMeasurer, images: &dyn ImageSource) -> LayoutBox;       // lib.rs:210
pub struct Rect { pub x, y, width, height: f32 }                                          // dimensions.rs:6
pub struct EdgeSizes { pub top, right, bottom, left: f32 }                                // :27
pub struct Dimensions { pub content: Rect, pub padding, border, margin: EdgeSizes }       // :37  + content_box/padding_box/border_box/margin_box
pub trait TextMeasurer { fn measure(&self, text: &str, font: &FontQuery) -> f32;
                         fn line_metrics(&self, font: &FontQuery) -> LineMetrics; … }     // measure.rs:73
pub struct FontQuery<'a> { pub family: &'a [String], pub style, pub weight, pub size: f32, pub letter_spacing, pub word_spacing,
                           pub features: &'a [([u8; 4], u32)], pub kerning, pub variations: &'a [([u8; 4], f32)] }   // :33
pub struct LineMetrics { pub ascent, descent, line_gap, x_height, avg_char_width, max_char_width: f32 }            // :10
pub trait ImageSource { fn intrinsic_size(&self, src: &str) -> Option<(f32, f32)>; … }    // :144
pub struct DefaultMeasurer; pub struct NoImages;                                          // 테스트용: 글자당 0.5em
```

### 1.8 `paint` — 디스플레이 리스트·래스터·글꼴·페이지 (코드 24,724)

| 파일 | 코드 | 테스트 | 내용 |
|---|---:|---:|---|
| `src/display.rs` | 6,239 | 8,114 | `PaintCmd`(30종)와 `build_display_list`(`:644`): 배경·테두리·텍스트·SVG·폼 컨트롤·필터 레이어를 명령으로 |
| `src/raster.rs` | 4,248 | 2,383 | `rasterize`(`:32`): 명령을 `tiny_skia::Pixmap`에. 레이어 합성, 필터, 그림자, 이미지 blit, Canvas 2D 재생 |
| `src/lib.rs` | 3,336 | 4,640 | `Page`(`:1159`)와 `render_*` 진입점, 시트 수집, 이벤트·입력·스크롤 |
| `src/svg_filter.rs` | 2,043 | 460 | SVG 필터 그래프 16종 (E100, 기능 `svg-filters`) |
| `src/smil.rs` | 1,511 | 313 | SMIL 애니메이션 |
| `src/font.rs` | 1,302 | 1,342 | `FontDb`(`:274`), 글꼴 매칭, shaping(`shape` `:633`), 줄 메트릭(`:1050`), 글리프 캐시 |
| `src/frames.rs` | 907 | 505 | `<iframe>` 문서 |
| `src/svg_path.rs` | 639 | 236 | SVG path 데이터 파서 |
| `src/selection.rs` 536, `image_store.rs` 402, `background.rs` 338, `border.rs` 323, `order.rs` 305, `glyph.rs` 297, `shift.rs` 270, `decoration.rs` 263, `paint_only.rs` 254, `nojs.rs` 233, `gradient.rs` 214, `border_image.rs` 170, `textsel.rs` 147, `incremental.rs` 118, `mutation.rs` 114, `svg_viewport.rs` 112, `select.rs` 108, `memory.rs` 93, `editing.rs` 87, `lru.rs` 86, `shape.rs` 29 | | | 선택 하이라이트, 이미지 디코드·캐시, 배경 레이어, 비균일 테두리, 칠하기 순서, **글리프 래스터**, 변환 굽기, 밑줄, 증분 프레임, 그라디언트 셰이더, LRU |
| `tests/*.rs` | 0 | 1,342 | 통합 테스트 9개 파일(HTTP 픽스처, 인코딩, 선택, Canvas, SMIL …) |

공개 인터페이스(`crates/paint/src/lib.rs`):

```rust
pub fn render_path(path: &Path, viewport_width: f32) -> Result<Pixmap, LoadError>;                   // :3244
pub fn render_url(url: &Url, viewport_width: f32) -> Result<Pixmap, LoadError>;                      // :3265
pub fn render_document(html: &str, base: &Url, viewport_width: f32, loader: &dyn ResourceLoader) -> Pixmap;  // :549
pub fn render_html(html: &str, viewport_width: f32, base_dir: &Path) -> Pixmap;                      // :3292
pub fn paint(layout_root: &LayoutBox, styled: &StyledTree, fonts: &FontDb, images: &ImageStore<'_>,
             doc: &Document, width: u32, height: u32) -> Pixmap;                                     // :3313
pub struct Page<'a> { … }  // :1159  load / load_live / render(viewport_width, at_seconds) -> (Pixmap, PageInfo) / 입력·스크롤·이벤트
pub use tiny_skia::Pixmap; pub use font::{FontDb, FontMeasurer, GlyphBitmap};
```

### 1.9 `net` — 로더 (코드 2,427)

| 파일 | 코드 | 테스트 | 내용 |
|---|---:|---:|---|
| `src/http.rs` | 427 | 585 | `HttpLoader`: `ureq::Agent`, 쿠키 통, 리다이렉트, 시간 제한, WPT 호스트 해석 |
| `src/loader.rs` | 383 | 71 | `ResourceLoader` trait(`:214`), `Resource`, `LoadError`, `LocalLoader`(file), `NetRequest`/`NetResponse` |
| `src/encoding.rs` | 281 | 130 | `decode_html`(BOM → Content-Type → `<meta charset>` → windows-1252), `decode_subresource` |
| `src/sse.rs` | 278 | 89 | EventSource |
| `src/csp.rs` | 276 | 147 | Content-Security-Policy |
| `src/websocket.rs` | 198 | 73 | WebSocket 클라이언트 (기능 `websocket`) |
| `src/router.rs` | 145 | 98 | 스킴별 분배 `RouterLoader` |
| `src/data.rs` | 120 | 115 | `data:` URL |
| `src/cache.rs` 95, `resolve.rs` 80, `blob_store.rs` 60, `framing.rs` 48, `lib.rs` 36 | | | 메모리 캐시, 입력 → base URL, `blob:`, X-Frame-Options |

핵심 인터페이스:

```rust
pub use url::Url;                                                              // lib.rs:11
pub trait ResourceLoader {
    fn fetch(&self, url: &Url) -> Result<Resource, LoadError>;                 // loader.rs:215 — 필수 메서드는 이것 하나
    fn post / request / cookies / set_cookie / prefetch / fetch_many …         // 기본 구현 있음
}
pub fn base_url_from_input(input: &str) -> Result<Url, …>; pub fn file_url_from_path(path: &Path) -> Result<Url, LoadError>;
pub fn decode_html(bytes: &[u8], content_type: Option<&str>) -> (String, &'static str);
```

### 1.10 `js`, `engine`, `cdp`, `cli`, `capi`

| 묶음 | 파일 수 | 코드 | 테스트 | 내용 |
|---|---:|---:|---:|---|
| `js/src/dom/*.rs` | 48 | 18,606 | 1,740 | DOM·웹 API 바인딩(node, members, event, canvas, range, observer, style, fetch, url, storage, …). 최대 파일 `node.rs` 2,252, `members.rs` 1,565 |
| `js/src/*.rs` (최상위) | 8 | 3,724 | 5,524 | `lib.rs`(`run_scripts` `:174`, `ScriptSession` `:243`), `frames.rs` 1,291, `inspect.rs`, `globals.rs`, `console.rs`, `collect.rs`, `tasks.rs` |
| `js/src/worker/` | 3 | 1,139 | 146 | Dedicated Worker(스레드별 Boa), structured clone |
| `js/src/idb/`, `crypto/` | 2 | 642 | 134 | 기능 `idb`, `webcrypto` |
| `js/src/**/*.js` | 25 | 11,473(JS) | – | JS로 쓴 shim(`html.js`, `svg_dom.js`, `fetch.js`, `canvas.js`, …), `include_str!`로 내장 |
| `js/tests/` | 7 | 0 | 1,589 | 통합 테스트 |
| `engine` | 10 | 6,773 | 822 | `WebView`(`webview.rs:140`), 셸 상태 기계(`shell.rs` 1,514), 접근성 트리(`a11y.rs` 698), 팝업, 클립보드 |
| `cdp` | 6 | 1,954 | 242 | Chrome DevTools Protocol 서버(`Server` `lib.rs:25`) |
| `cli` | 11 | 2,073 | 701 | `main.rs` 339(명령행), `window.rs`(minifb), `bench.rs`, `wpt/`(실행기 1,409) |
| `capi` | 2 | 254 | 30 | C ABI(`include/starfish.h` 101줄), `unsafe` 51곳 |

`js`의 문서 공유 방식: 스크립트가 도는 동안 `Document`를 `Rc<RefCell<Document>>`에 넣고(`crates/js/src/lib.rs:380`), 끝나면 되찾는다(`:170` 주석). 워크스페이스 전체에서 `Rc<RefCell<Document>>`는 12곳, 전부 `js` 안이다.

## 2. 핵심 자료구조와 포팅 난이도

### 2.1 Rust 관용구 집계 (`crates/<c>/src`, 테스트 포함)

| 크레이트 | `Rc<` | `RefCell<` | `Weak<` | `dyn ` | `thread_local!` | `unsafe` | `macro_rules!` | `include_*!` | 수명 인자 | `as` 수치 변환 | 클로저(대략) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| dom | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 7 | 42 | 204 |
| html | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 7 | 0 | 111 |
| css | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 9 | 52 | 197 |
| style | 34 | 6 | 0 | 9 | 8 | 0¹ | 6 | 1 | 27 | 86 | 1,201 |
| layout | 8 | 4 | 0 | 112 | 2 | 0 | 0 | 0 | 56 | 112 | 1,056 |
| paint | 36 | 27 | 0 | 38 | 6 | 1 | 0 | 14 | 113 | 788 | 1,913 |
| net | 2 | 3 | 0 | 4 | 0 | 0² | 0 | 0 | 3 | 2 | 232 |
| js | 61 | 83 | 0 | 43 | 13 | 23 | 0 | 25 | 5 | – | – |
| engine | 13 | 16 | 0 | 12 | 0 | 0 | 0 | 0 | 8 | – | – |
| capi | 0 | 0 | 0 | 0 | 0 | 51 | 0 | 0 | 2 | – | – |

¹ `grep unsafe`가 잡은 6곳은 CSS 키워드 `unsafe`다. ² 9곳은 CSP 키워드 `'unsafe-inline'`.

읽는 법:

- **`Weak`는 0개다.** 부모를 가리키는 역참조는 전부 `NodeId` 정수다.
- **proc macro는 `js`에만 있다**(Boa의 `Trace` 43, `Finalize` 47, `JsData` 28). 나머지 크레이트의 derive는 `Clone` 388, `Debug` 353, `PartialEq` 311, `Copy` 224, `Eq` 145, `Default` 95, `Hash` 14뿐이다. Rattle에서는 이 표준 derive를 손으로 써야 한다(`ComputedStyle`의 `PartialEq`/`Clone`은 필드 190개).
- **`macro_rules!`는 6곳**, 전부 `style`의 지역 헬퍼다(`properties.rs:2101-2121`, `shorthands.rs:9`, `lib.rs:2262`). build script는 없다.
- **`static mut`, `union`, `asm!`는 없다.** `unsafe`는 `cli/src/main.rs:38`의 `mallopt` 한 곳과 `capi`, `js`뿐이다.
- **trait object**: `&dyn TextMeasurer` 52곳, `&dyn ImageSource` 45곳(둘 다 layout 함수의 인자로 끝까지 내려감), `dyn ResourceLoader` 58곳. 구현체는 각각 2개(`FontMeasurer`/`DefaultMeasurer`), 2개(`ImageStore`/`NoImages`), 6개쯤이다. 제네릭 인자나 `enum` 분기로 바꾸기 쉽다.
- **클로저와 반복자 체인이 매우 많다**(style 1,201, layout 1,056, paint 1,913). `impl Fn` 인자, `std::array::from_fn`, `.iter().map().filter().collect()`가 관용적으로 쓰인다. Rattle에 고차 함수가 약하면 가장 손이 많이 가는 부분은 자료구조가 아니라 이것이다.
- **`as` 변환과 색인**: `paint` 788곳·색인 1,400곳, `css` 색인 570곳. 전부 증명 의무다. Rust의 `f32 as i32`/`as u8`은 포화 변환이고 NaN은 0이 된다는 의미를 그대로 옮겨야 픽셀이 맞는다(§7).
- **`HashMap`**: style 99곳, paint 59곳. 키는 대부분 `NodeId`이므로 `Vec`로 바꿀 수 있다. `f32`를 키로 쓸 때는 `to_bits()`를 쓴다(`font.rs:78-114`).

### 2.2 DOM 트리 — 쉬움

- 소유: `Document { nodes: Vec<Node>, root: NodeId, … }`(`dom/src/lib.rs:398-400`). 노드는 arena에서 자라기만 하고 id는 무효화되지 않는다(`:29-31`).
- 링크: `Node`에 `parent`, `first_child`, `last_child`, `prev_sibling`, `next_sibling`이 `Option<NodeId>`로 들어 있다(`:52-59`). `append_child`는 O(1).
- 부가 상태는 `Document`의 `HashMap<NodeId, …>` 옆 표다: `canvas_ops`, `shadow_roots`, `scroll_offsets`, `text_selections`, `template_contents` 등(`:400-460`). Epic 1 범위에서는 `nodes`와 `root`만 있으면 된다.
- 재귀 직렬화·복사는 깊이 512에서 자른다(`MAX_DOM_DEPTH` `:49`).
- 포팅: 그대로 옮기면 된다. `Element.name`과 `Attr`이 `String`이라 노드마다 힙 할당이 있다는 점만 Rattle의 소유 규칙에 맞추면 된다.

### 2.3 CSSOM — 쉬움 (소유 트리)

- `Stylesheet { id: SheetId, rules: Vec<Rule>, imports, font_faces, media_blocks, keyframes, supports_blocks, layer_blocks, layer_order, container_blocks, scope_blocks, property_rules, counter_style_rules }`(`css/src/model.rs`). at-rule 블록은 종류별 `Vec`에 따로 담기고 `source_index`/`at_ordinal`로 원래 순서를 되살린다.
- `Rule { selectors: Vec<Selector>, declarations: Vec<Declaration> }`.
- `Declaration { name: String, value: Value, important: bool }`(`model.rs:444`), `Value { raw: String, components: Vec<Component> }`(`:455`).
- `Component`는 8종뿐이다: `Keyword(String)`, `Number(f32)`, `Dimension { value: f32, unit: String }`, `Color(Rgba)`, `Function { name: String, raw_args: String }`, `Comma`, `Str(String)`, `Raw(String)`(`:466-483`). **함수 인자는 문자열 그대로 두고 쓰는 쪽에서 다시 파싱한다.** 값 타입이 얕아서 파서는 단순하지만, 해석 비용이 `style/src/properties.rs`(7,952줄)로 넘어간다.
- `Selector { parts: Vec<SelectorPart>, specificity }`, `SelectorPart = Compound | Combinator`, `Compound { tag, universal, ids, classes, attrs, pseudos, pseudo_element }`(`selector.rs`). 재귀는 `PseudoClass::Not(Box<Compound>)`, `Is/Where(Vec<Selector>)`, `Has(Vec<RelativeSelector>)`뿐이다.
- `SheetId`는 전역 `AtomicU64`로 발급한다(`model.rs:6-10`). Rattle에서는 호출자가 번호를 넘기게 바꾼다.
- `Rc`/`RefCell`/trait object 없음.

### 2.4 계산 스타일 — 구조는 쉽고 양이 많음

- `ComputedStyle`(`style/src/computed.rs:1984-2492`)은 필드 약 190개의 평평한 구조체다. `Vec`(배경 레이어, 그림자, 변환, 필터, 글꼴 패밀리)와 `Option<Box<…>>`(드문 값)를 품어서 `Copy`가 아니다.
- `Length`는 `Px(f32) | Percent(f32) | Auto | Calc { px, percent } | Math(Rc<MathExpr>) | …`(`:8-24`). `Rc<MathExpr>`가 값 타입 안의 유일한 `Rc`다.
- `StyledTree`는 `HashMap<NodeId, Rc<ComputedStyle>>` 옆 표다(`style/src/lib.rs:253`). `Rc`는 같은 입력으로 cascade된 요소끼리 한 할당을 나눠 쓰려는 것이고(E96-M4, `:251-252`), `Rc::ptr_eq`로 프레임 재사용을 빠르게 판정한다(`:298-300`). 의사 요소(`::before` 등)는 종류별 `HashMap<NodeId, Box<(ComputedStyle, String)>>`다.
- 포팅: `Vec<ComputedStyle>` + `NodeId → 색인` 표로 바꾸면 된다. Epic 1 시점에는 필드 30개였다(§4.2). `Rc` 공유는 성능 최적화이므로 처음에는 버린다.
- 캐시들(`CascadeCache` `cascade.rs:347-380`, `AncestorMemo` `rule_index.rs:136`, `HasMemo` `matching.rs:15`)은 `RefCell`과 원시 포인터 키(`*const RelativeSelector`)를 쓴다. 전부 "바이트 동일" 최적화이므로(README Epic 11) 포팅 대상에서 뺀다.

### 2.5 박스 트리 — 중간 (깊은 소유 트리 + 재귀)

- `LayoutBox`(`layout/src/boxtree.rs:130`)는 `children: Vec<LayoutBox>`를 직접 소유하는 재귀 구조체다. 필드 36개 중 핵심은 `kind: BoxKind`, `style: BoxStyleRef`, `text: Option<String>`, `dimensions: Dimensions`, `children`이고 나머지는 Epic 56 이후 기능의 부가 정보다.
- 박스 트리와 프래그먼트 트리가 **따로 없다.** 레이아웃이 같은 `LayoutBox`의 `dimensions`를 채우고, 인라인 레이아웃은 `LineBox`와 `TextRun` 자식을 만들어 넣는다. 좌표는 페이지 절대 좌표다(`lib.rs:206-209`).
- 스타일은 복사하지 않고 `BoxStyleRef::{Node(NodeId), Anonymous(NodeId), Generated { origin, side }}`로 가리킨다(`:107-111`). `style_of`는 `Cow<ComputedStyle>`를 돌려준다(`:1677`).
- `BoxKind` 13종: `BlockContainer, InlineBox, InlineBlock, AnonymousBlock, TextRun, LineBox, Marker, Image, Svg, FormControl, Media, Canvas, Embed`(`:25`).
- 레이아웃은 박스 깊이만큼 재귀한다. CLI는 그래서 256 MiB 스택의 스레드에서 돈다(`cli/src/main.rs:44-52`).
- 포팅: 소유 트리를 그대로 두거나 `Vec<LayoutBox>` arena + 자식 범위로 바꾼다. 어려운 점은 자료구조보다 `&mut LayoutBox`를 재귀로 넘기면서 `&StyledTree`, `&Document`, `&dyn TextMeasurer`, 캐시를 함께 들고 다니는 함수 시그니처(인자 8–10개, `#[allow(clippy::too_many_arguments)]`)다.

### 2.6 디스플레이 리스트와 픽셀 버퍼 — Epic 1 범위는 쉬움

- `PaintCmd`(`paint/src/display.rs`)는 평평한 `Vec<PaintCmd>`다. 30종 가운데 Epic 1에 필요한 것은 `FillRect { rect, color, radius, blend }`와 `GlyphRun { origin, text, font_size, weight, style, family, color, ascent, … }` 둘이다. 레이어는 `PushLayer`/`PopLayer`, `PushClip`/`PopClip`, `PushTransform`/`PopTransform` 쌍으로 표현한다(스택 기계). 재귀는 `Tiles { image: Box<PaintCmd> }`와 `PushSvgMask { mask_cmds: Vec<PaintCmd> }`뿐이다.
- 순서: `build_display_list`(`display.rs:644`) → `shift::bake_transforms` → `rasterize`(`lib.rs:3323-3325`).
- 픽셀 버퍼는 `tiny_skia::Pixmap`: 미리 곱한(premultiplied) RGBA8 `Vec<u8>`, 행 우선. 흰색으로 채운 뒤 그린다. 크기는 `round(viewport_width) × round(페이지 높이)`, 각 1 이상 20,000 이하(`lib.rs:80-91`).
- 글리프는 tiny-skia를 거치지 않고 `blit_coverage`가 직접 src-over 한다(`raster.rs:4201-4241`, 정수 연산 `c*a/255`).
- 균일한 실선 테두리는 `FillRect` 4개로 나간다(`display.rs:5774-5781`). 그렇지 않은 테두리만 `PaintCmd::Border` → `border.rs`(tiny-skia 경로)로 간다.

### 2.7 글꼴 DB — `RefCell` 캐시 7개

`FontDb`(`paint/src/font.rs:274-310`)는 `fontdb::Database`와 `RefCell<HashMap/Lru>` 7개(면 사실, shape 캐시, 글리프 캐시, 윤곽 캐시, 해석 캐시 등)다. 레이아웃과 페인트가 같은 `&FontDb`를 쥐기 때문에 내부 가변성을 쓴다. Rattle에서는 캐시를 빼거나 `&mut`로 넘긴다. 캐시는 결과를 바꾸지 않는다.

## 3. 외부 크레이트

### 3.1 직접 의존 전부

"크기"는 `~/.cargo/registry`에 있는 해당 버전의 `.rs` 줄 수(테스트·예제 제외)다. "Rattle 추정"은 최소 구현을 Rust로 쓴다고 볼 때의 줄 수다(추정).

| 크레이트 (버전) | 쓰는 곳 | 용도와 실제 사용 API | 크기 | 계획 | Rattle 추정 |
|---|---|---|---:|---|---:|
| `tiny-skia` 0.11.4 (+`tiny-skia-path`) | `paint/src/raster.rs`, `border.rs`, `gradient.rs`, `decoration.rs`, `svg_filter.rs`, `frames.rs`, `display.rs:25`(Transform만), `font.rs:1125`; `cdp/src/page.rs:96` | `Pixmap`(new 44곳, `fill`, `data`/`data_mut`, `pixel`, `pixels_mut`, `save_png` 2, `encode_png` 1, `draw_pixmap` 11), `Paint`, `fill_rect` 6, `fill_path` 25, `stroke_path` 5, `Mask` 16, `PathBuilder` 18(`quad_to`, `cubic_to`), `Shader`(LinearGradient, RadialGradient, Pattern 4), `Transform` 56, `BlendMode` 19종(`raster.rs:1032-1054`), `Stroke`/`StrokeDash`/`LineCap`/`LineJoin`, `FilterQuality`, `FillRule` | 21,638 | (a) 단계별로 손으로 | E1: 150 / E2: 1,500–2,500 / 전부: 6,000–8,000 |
| `png` 0.17 (tiny-skia 경유), `flate2`/`miniz_oxide`/`fdeflate`/`crc32fast` | `Pixmap::save_png` (`cli/src/main.rs:305`) | PNG 인코드 | 12,674 + 16,440 | (a) | 250–300 |
| `fontdb` 0.23 | `paint/src/font.rs:13-16`, `shape.rs:7` | `Database::new`, `load_system_fonts`(`:316`), `load_font_source`, `set_*_family`(`:348` 부근), `query`, `faces`, `with_face_data`, `push_face_info`(`:435`), `ID` | 1,381 (+`fontconfig-parser` 1,681, `memmap2` 3,889) | (a) 고정 표로 | 200–300 |
| `rustybuzz` 0.20.1 | `paint/src/font.rs:909-995` | `Face::from_slice`, `set_variations`, `UnicodeBuffer::new`/`push_str`/`guess_segment_properties`, `shape(&face, &features, buffer)`, `glyph_infos`/`glyph_positions`, `Feature`, `Variation` | 29,264 | (a) 라틴 최소 shaper, 나머지 (c) | 600–900 |
| `ttf-parser` 0.25 (rustybuzz가 재수출) | `paint/src/font.rs`, `glyph.rs:11` | `Face::parse`, `units_per_em`, `ascender`, `descender`, `line_gap`, `x_height`, `glyph_index`, `glyph_hor_advance`, `glyph_bounding_box`, `global_bounding_box`, `is_italic`, `is_oblique`, `raw_face().table(OS/2)`(`font.rs:538-556`), `outline_glyph`(`glyph.rs:266`), `number_of_glyphs`, `OutlineBuilder` trait | 23,196 | (a) TrueType 부분집합 | 700–900 |
| `image` 0.25 (`png` 0.18, `zune-jpeg`, `gif`, `image-webp`, `moxcms` …) | `paint/src/image_store.rs:335-348` | `ImageReader::new(Cursor).with_guessed_format()`, `into_decoder`, `DynamicImage::from_decoder`, `to_rgba8`. 테스트는 `RgbaImage`로 픽스처 생성 | 37,189 + 디코더들 | E2: (a) PNG·JPEG / GIF·WebP·BMP (c) | PNG 800–1,000, JPEG 800–1,200(+점진 600) |
| `fontdue` 0.9 (dev) | `paint/src/glyph.rs` 테스트, `font.rs:1291` | `glyph.rs`가 fontdue와 바이트 동일한지 비교 | 5,074 | (b) 버림 | 0 |
| `unicode-bidi` 0.3.18 | `layout/src/inline.rs:11, 1375, 1449, 1577`; `style/src/lib.rs:1382` | `BidiInfo::new(text, Some(level))`, `has_rtl`, `Level::ltr/rtl`, 재배열 | 5,814 | E1–5 (b) LTR만 / E6 (c) | UAX #9: 800 + 표 |
| `unicode-properties` 0.1.4 | `layout/src/boxtree.rs:973` | `GeneralCategory`(`::first-letter` 구두점, E115) | 3,456 | (c) | 범위 표 200 |
| `url` 2.5 (+`idna`, `percent-encoding`, `form_urlencoded`) | `net/src/lib.rs:11`로 재수출, 전 크레이트 | `Url::parse` 203곳, `join` 27, `scheme` 46, `as_str` 41, `path` 27, `origin` 16, `host_str` 13, `fragment`/`set_fragment` 18, `port*` 13, `query` 6, `from_file_path` 6, `to_file_path`, `from_directory_path`, `set_*` | 6,515 + 3,768 | E3 (a) | 600–800 (IDNA 제외) |
| `ureq` 3.3 (+`ureq-proto`, `rustls`, `rustls-webpki`, `ring`, `webpki-roots`, `http`, `httparse`) | `net/src/http.rs`, `sse.rs` | `Agent::config_builder`/`with_parts`, `http::Request::builder`, `agent.run`, `SendBody`, `tls::{TlsConfig, RootCerts, Certificate}`, `unversioned::resolver::Resolver`(WPT 호스트), 오류 매핑 | 15,260 + 10,076 + 47,631 + 10,081 + 25,644 | E3: 평문 HTTP/1.1 (a), HTTPS (b)/(c) | HTTP 500–700; TLS는 범위 밖 |
| `base64` 0.22 | `net/src/data.rs:11`, `csp.rs:261`, `cdp/src/page.rs:6` | `STANDARD.decode`/`encode` | 6,967 | (a) | 80 |
| `encoding_rs` 0.8 | `net/src/encoding.rs:5`, `js/src/dom/{encoding,blob,fetch}.rs` | `Encoding::for_label`, `UTF_8`/`UTF_16LE`/`UTF_16BE`/`WINDOWS_1252`/`X_USER_DEFINED`, `decode`, `Decoder` | 137,100(대부분 표) | UTF-8 + windows-1252 + UTF-16 (a), 한중일 (c) | 200 |
| `cookie_store` 0.22 (+`cookie`, `time`) | `net/src/http.rs:11, 34, 175`, `sse.rs:14` | `CookieStore`, `RawCookie`, `Cookie::parse` | 3,942 + 5,257 | (c) (Epic 3의 비목표였음) | – |
| `ring` 0.17 | `net/src/csp.rs:243-260`(`digest::{SHA256, SHA384, SHA512}`), `js/src/crypto/mod.rs:12-14`(기능 `webcrypto`) | CSP 해시, WebCrypto | 25,644 | (b) | SHA-2만이면 250 |
| `tungstenite` 0.28 | `net/src/websocket.rs`, `cdp/src/socket.rs` | WebSocket 클라이언트·서버 | 5,238 | (b) | – |
| `tiny_http` 0.12 (dev) | `net`, `paint` 테스트 | HTTP 픽스처 서버 | 3,698 | (b) | – |
| `boa_engine`/`boa_gc` 0.22 (+`boa_ast`, `boa_parser`, `boa_interner`, `boa_string`, `boa_macros`, `regress` 45,052, `icu_*`, `temporal_rs`, `num-bigint` …) | `js` 전체 | `Context`, `ObjectInitializer` 33, `JsArray` 18, `GcRefCell` 34, `Attribute` 28, `class::*` 12, `JsPromise`, `JsArrayBuffer`, `Source`, `HostHooks`, `job::*` | 사본만 177,474 | (c) Epic 4 전체 | 별도 프로젝트 |
| `getrandom` 0.3 | `js/src/globals.rs:272, 280`, `crypto/mod.rs:277` | `crypto.getRandomValues` | 2,502 | (b) | – |
| `serde_json` 1 | `cdp`(6곳), `cli/src/wpt`(5곳), `js/src/inspect.rs`, `dom/animation.rs` | `json!`, `Value` | 18,662 | (b); 결과 파일이 필요하면 쓰기만 (a) | 150 |
| `minifb` 0.29 (x11) | `cli/src/window.rs:5` | 창 | 11,719 | (b) | – |

`Cargo.lock`의 나머지 300개는 위의 전이 의존이다(ICU 20개, `windows-*`/`wasm-*`/`web-sys` 20여 개, `futures-*`, `syn`/`quote`/`proc-macro2`, `rand*`, `zerovec`/`yoke` 등). Epic 1–3 범위에서 직접 호출되는 것은 없다.

### 3.2 텍스트: 글리프가 나오는 길

```
ComputedStyle(font-family, size, weight, style)
  → FontQuery                                         layout/src/measure.rs:33
  → FontDb::resolve_id        (fontdb::Database::query; 캐시)        paint/src/font.rs:457-523
  → FontDb::shape(text, q)    (rustybuzz; 글리프 id, x_advance, x/y_offset, cluster)   font.rs:633, 909-986
       ├─ 측정: advance_width = Σ x_advance           font.rs:1029      ← 레이아웃의 TextMeasurer
       └─ 그리기: draw_glyph_run                       raster.rs:2638-2686
            → rasterize_indexed_glyph (캐시)          font.rs:1096
            → glyph::rasterize(face, glyph_id, px)    glyph.rs:249-295  ← 손으로 쓴 래스터라이저
            → blit_coverage(pixmap, bmp, gx, gy, color)  raster.rs:4201
```

**글꼴 파일이 오는 곳**

1. 내장 12개: `crates/paint/assets/`의 DejaVu Sans/Serif/Sans Mono(Regular·Bold), Liberation Serif(4종), Noto Sans Arabic, Noto Sans Devanagari. `include_bytes!`로 바이너리에 들어간다(`font.rs:26-41`).
2. 설치된 글꼴: `FontDb::new()`가 `db.load_system_fonts()`를 부른다(`font.rs:314-316`). 렌더 경로는 항상 이 생성자를 쓴다(`paint/src/lib.rs:340`). 테스트만 `FontDb::vendored_only()`를 쓴다(`font.rs:331`).
3. 웹 글꼴: `@font-face`의 `src`를 `ResourceLoader`로 받아 `add_face`(`font.rs:415`), 기능 `web-fonts`.

generic 패밀리는 내장 글꼴에 고정된다: `sans-serif` → DejaVu Sans, `serif` → DejaVu Serif, `monospace` → DejaVu Sans Mono, `cursive` → Liberation Serif, `fantasy` → DejaVu Sans(`font.rs:348` 부근). 이름이 어디에도 없으면 `Family::SansSerif`로 떨어진다(`:509`).

**데모가 쓰는 글꼴은 `DejaVuSans.ttf` 하나다.** `demo.html`은 `font-family: sans`인데 `sans`는 generic 키워드가 아니고(`font.rs:216-221`) 그런 이름의 패밀리도 없으므로 기본 sans로 간다(추정: 이 PC에 "sans"라는 패밀리가 없다는 전제). `h1`은 `font-weight: normal`, `.tag`는 굵기 지정이 없어서 Bold 면은 쓰이지 않는다(E108 때 그렇게 바뀜: `git diff 31d09d3 HEAD -- docs/examples/demo.html`).

**Rattle에서 글꼴을 읽는 법**: `include_bytes!`가 없으므로 실행 시 파일에서 읽는다. 후보 경로는 (1) 저장소에 복사해 둔 `assets/DejaVuSans.ttf`, (2) `/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf`. 이 PC에서 둘은 md5가 같다(`6d5eb3d5b2ed190cab2be8a39e8877a5`). 경로는 명령행 인자나 실행 파일 기준 상대 경로로 준다. 라이선스 파일(`LICENSE-DejaVu.txt`)도 같이 옮긴다.

**데모 텍스트를 재현하는 최소 구성**

| 조각 | 필요한 것 | 근거 |
|---|---|---|
| TrueType 파서 | 표 디렉터리, `head`(unitsPerEm 2048, indexToLocFormat 1), `hhea`(ascender 1901, descender −483, lineGap 0, numberOfHMetrics), `maxp`, `hmtx`, `cmap` format 4(BMP)와 12, `loca`, `glyf`(단순 + 합성 글리프, 2차 곡선), `OS/2`(xAvgCharWidth, 굵기·기울임 비트) | DejaVuSans.ttf의 표 목록을 직접 파싱해 확인. `glyf` 557 KB, CFF 없음 |
| 줄 메트릭 | `ascent = round(ascender × size / upem)`, `descent = round(−descender × …)`, `line_gap = max(round(…), 0)` | `font.rs:1050-1058`. 16px → 15 + 4 = 19, 28px → 26 + 7 = 33 |
| shaping | GSUB LookupType 4 format 1(합자: `ff`, `fi`, `fl`, `ffi`, `ffl`), GPOS LookupType 2 format 2(클래스 기반 쌍 커닝). 스크립트 `latn`의 기본 LangSys, 기능 `liga`·`kern` | DejaVuSans.ttf의 GSUB/GPOS를 직접 파싱: `latn` 기본 기능은 GSUB `ccmp`[3,4], `liga`[18] 등, GPOS `kern`[14,15], `mark`, `mkmk`. ASCII 글리프가 첫 글리프 coverage에 드는 것은 lookup 18(`f`), lookup 14(`-ABCDFGHJKLOPQRSTUVWXYZefknorvwxy`), lookup 3(`i`, `j`)뿐 |
| 래스터 | `glyph.rs` 그대로: 곡선 평탄화(`FLATTEN_PX = 40`, `FLATTEN_ERROR = 3`), 부호 있는 면적 누적, 4개씩 합산 | `glyph.rs:1-9, 17-18, 232-244` |
| 합성 | 글리프 원점을 정수 픽셀로 반올림한 뒤 coverage로 src-over | `raster.rs:2679-2682, 4201-4241` |

주의할 점:

- `ccmp` lookup 3은 `i`/`j` 뒤에 결합 부호가 올 때 점 없는 글리프로 바꾸는 연쇄 문맥 치환이다(추정: type 6 format 2이고 첫 글리프가 `i`, `j`). ASCII만 있는 텍스트에서는 발동하지 않는다고 보고 뺐다. 검증 에이전트가 참조 바이너리로 확인할 항목이다.
- rustybuzz는 `kern` 기능이 GPOS에 있으면 GPOS를 쓰고 `kern` 표(DejaVu Sans에 16 KB로 따로 있음)는 쓰지 않는다(추정: HarfBuzz 동작). 최소 shaper는 GPOS만 구현한다.
- 레이아웃은 **단어 단위**로 측정하고(`inline.rs`의 `PlacedItem::Word`, `:45-59`) 단어마다 `TextRun`/`GlyphRun`이 하나씩 나간다. 따라서 shaping도 단어 단위이고 공백을 건너는 커닝은 없다(추정: `collect_words` 구조에서).
- 기울임 합성과 4 MB가 넘는 글꼴은 다른 경로(`outline_bitmap`, tiny-skia로 채움)를 탄다(`font.rs:1111-1115`). 내장 글꼴은 전부 4 MB 미만이다.
- 아랍어·데바나가리·결합 부호·가변 글꼴·CJK 대체는 Epic 6·10·87의 범위이므로 미룬다.

### 3.3 PNG 인코더

`Pixmap::save_png`는 미리 곱한 값을 되돌린 RGBA 8비트를 `png` 크레이트 기본 설정으로 쓴다(추정: tiny-skia 0.11.4 구현). 손으로 쓰는 최소 인코더는 시그니처 + `IHDR` + `IDAT`(zlib 머리말, 압축 없는 stored 블록 또는 고정 허프만, Adler-32) + `IEND`, 청크마다 CRC-32. **파일 바이트는 참조와 달라지므로 비교는 디코드한 픽셀로 한다**(§7). 압축 없이 쓰면 800×240이 약 770 KB다. 고정 허프만 + 짧은 LZ77을 넣으면 150줄쯤 더 든다.

## 4. 에픽 범위

### 4.1 Epic 1–5 요약

| 에픽 | 완료 커밋 | 범위 | 누적 Rust 줄 | 테스트 수 |
|---|---|---|---:|---:|
| 1 정적 파이프라인 | `31d09d3` (06-05) | HTML → DOM, CSS 파서, cascade, 블록 + 인라인 배치, PNG | 6,755 | 170 |
| 2 CSS 범위 + 이미지 | `1a56606` (06-05) | text-decoration, 목록 마커, inline-block, float/clear, position, flexbox, `<img>`, linear-gradient, border-radius, box-shadow, opacity | 11,850 | 296 |
| 3 네트워크 | `a905b2d` (06-06) | URL, `ResourceLoader`, `file://`, `<link rel=stylesheet>`, HTTP(S), `data:`, 캐시 | 13,538 | 350 |
| 4 JavaScript | `30d3a7d` (06-06) | Boa, `<script>` 실행, DOM 바인딩, 이벤트·타이머, 정지 상태까지 실행 후 렌더 | 16,813 | 414 |
| 5 Grid와 변환 | `9ca8365` (06-07) | CSS Grid(트랙, `fr`, 배치, 정렬, 영역 이름), 2D `transform` | 19,535 | 495 |

커밋별 크레이트 줄 수(테스트 포함):

| 커밋 | dom | html | css | style | layout | paint | net | js | cli |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `31d09d3` E1 | 338 | 1,171 | 1,711 | 1,413 | 1,289 | 769 | – | – | 64 |
| `1a56606` E2 | 338 | 1,209 | 1,733 | 2,568 | 3,684 | 2,249 | – | – | 69 |
| `a905b2d` E3 | 338 | 1,209 | 1,733 | 2,568 | 3,684 | 2,809 | 1,100 | – | 97 |
| `30d3a7d` E4 | 563 | 1,209 | 1,733 | 2,636 | 3,684 | 2,982 | 1,100 | 2,809 | 97 |
| `9ca8365` E5 | 563 | 1,209 | 1,733 | 3,550 | 5,086 | 3,388 | 1,100 | 2,809 | 97 |
| `8866dd1` 현재 | 5,498 | 3,792 | 10,057 | 34,255 | 25,026 | 45,607 | 4,047 | 33,244 | 2,774 |

Epic 4는 `Document`를 `Rc<RefCell<…>>`로 공유하게 만든 지점이다(`docs/ROADMAP-epic4.md` "Architectural crux"). Epic 5의 변환은 레이아웃에 영향을 주지 않고 오프스크린 레이어를 행렬로 되그리는 방식이다(`docs/ROADMAP-epic5.md` E5-M3).

### 4.2 Epic 1 — 정확한 범위 (`31d09d3`)

파일별 코드/테스트 줄:

| 파일 | 코드 | 테스트 | | 파일 | 코드 | 테스트 |
|---|---:|---:|---|---|---:|---:|
| `dom/src/lib.rs` | 258 | 81 | | `layout/src/boxtree.rs` | 206 | 13 |
| `html/src/tokenizer.rs` | 378 | 157 | | `layout/src/block.rs` | 156 | 0 |
| `html/src/tree_builder.rs` | 386 | 0 | | `layout/src/inline.rs` | 181 | 0 |
| `html/src/lib.rs` | 11 | 242 | | `layout/src/dimensions.rs` | 61 | 23 |
| `css/src/tokenizer.rs` | 312 | 133 | | `layout/src/measure.rs` | 35 | 22 |
| `css/src/parser.rs` | 493 | 0 | | `layout/src/lib.rs` | 101 | 497 |
| `css/src/selector.rs` | 200 | 0 | | `paint/src/display.rs` | 132 | 83 |
| `css/src/color.rs` | 93 | 0 | | `paint/src/font.rs` | 106 | 75 |
| `css/src/model.rs` | 65 | 0 | | `paint/src/raster.rs` | 100 | 36 |
| `css/src/lib.rs` | 25 | 396 | | `paint/src/lib.rs` | 91 | 110 |
| `style/src/properties.rs` | 427 | 0 | | `paint/tests/golden.rs` | 0 | 41 |
| `style/src/computed.rs` | 155 | 0 | | `cli/src/main.rs` | 65 | 0 |
| `style/src/cascade.rs` | 100 | 39 | | | | |
| `style/src/lib.rs` | 101 | 470 | | **합계** | **4,365** | **2,418** |
| `style/src/matching.rs` | 94 | 0 | | | | |
| `style/src/ua.rs` | 33 | 0 | | | | |

크레이트별: css 1,188 / style 910 / html 775 / layout 740 / paint 429 / dom 258 / cli 65.

**HTML** (당시 `tree_builder.rs`):
- 삽입 모드 7개: `Initial, BeforeHtml, BeforeHead, InHead, AfterHead, InBody, AfterBody`.
- `html`/`head`/`body` 자동 생성, void 요소 14개(`area base br col embed hr img input link meta param source track wbr`), `p`/`li`/`dt`/`dd`/`option` 자동 닫기, 텍스트 합치기.
- 토크나이저: Data, 태그, 속성, 주석, DOCTYPE, RawText(`script`, `style`), RcData(`textarea`, `title`), 문자 참조는 수치와 이름 붙은 것의 최소 집합.
- 하지 않는 것: adoption agency, 표의 foster parenting, 전체 모드 격자.

**UA 시트가 아는 요소** (당시 `ua.rs`):
- block: `html body div p section article header footer nav main aside h1–h6 ul ol li dl dd blockquote pre table figure figcaption address hr form`
- inline: `span a b i em strong small code label abbr cite q sub sup u s mark br`
- inline-block: `img button input select textarea`
- none: `head title meta link style script base`
- 기본값: `body { margin: 8px }`, `p { margin: 16px 0 }`, `h1`–`h6`의 px 마진·글꼴 크기·굵게, `ul, ol { margin: 16px 0; padding-left: 40px }`, `b, strong { font-weight: bold }`

**CSS 문법**:
- 토큰 20종(오늘보다 `BadUrl`, `UrlBody`가 없음).
- 셀렉터: 타입, `*`, `#id`, `.class`, 자손(공백), 자식(`>`), 쉼표 목록. 특이도 `(a, b, c)`. 속성·의사 클래스·형제 결합자 없음.
- at-rule은 건너뜀(`parser.rs`의 `skip_at_rule`). `!important` 지원.
- 색: `#rgb`/`#rrggbb`, `rgb()`/`rgba()`, 이름 16개쯤.
- 단위: `px`, `em`, `rem`, `%`, 테두리 굵기 키워드 `thin`/`medium`/`thick`.

**속성 29개**: `display`(block, inline, inline-block, none), `width`, `height`, `margin`(+4변), `padding`(+4변), `border`, `border-width`(+4변), `border-style`(none, solid), `border-color`, `color`, `background-color`, `background`(색만), `font-size`, `font-weight`, `line-height`, `text-align`(left, right, center, justify), `font-family`.

**cascade**: 출처 순서 UA-normal < author-normal < author-important < UA-important, 특이도, 소스 순서, 상속, 초기값. 저자 시트는 `<style>` 요소의 텍스트만(`paint/src/lib.rs`의 `extract_css`).

**레이아웃**: 박스 생성(익명 블록 규칙, 공백 접기), 블록 폭·위치·높이, **마진 상쇄 없음**, `box-sizing` 없음, 인라인은 단어 단위 줄 나누기와 `text-align`, 줄 높이.

**페인트**: `PaintCmd`는 `FillRect { rect, color }`와 `GlyphRun { origin, text, font_size, weight, color, ascent }` 둘. 글꼴은 내장 DejaVu Sans Regular/Bold(굵기 ≥ 600이면 Bold)를 `fontdue`로 글자 하나씩 래스터(커닝·합자 없음). tiny-skia는 `Pixmap::new`, `fill(Color::WHITE)`, 안티에일리어싱 끈 `fill_rect`, `save_png`만.

**CLI**: `starfish render <input.html> -o <out.png> [--width N]`, 기본 폭 800.

### 4.3 첫 마일스톤 = "오늘의 골든과 같은 결과를 내는 Epic 1 조각"

Epic 1 커밋의 `docs/examples/demo.png`는 640×332이고 그 뒤로 다시 만들지 않았다(`docs/HANDOFF.md` §1 "저장소의 `docs/examples/demo.png`는 Epic 1 시절 파일이라 기준이 아닙니다"). 오늘의 골든 800×240을 내려면 Epic 1 범위에 아래 동작을 더해야 한다. 전부 오늘 트리에서 데모가 지나는 코드다.

| 더할 것 | 오늘의 구현 | 줄(코드) | Epic 1 대비 |
|---|---|---:|---|
| em 기준 UA 마진(`h1 { margin: .67em 0; font-size: 2em }`, `p { margin: 1em 0 }`) | `style/src/ua.rs:81-83` | 시트 문자열 | px 고정이었음 |
| 마진 상쇄(부모–첫 자식, 형제, 부모–마지막 자식) | `layout/src/margins.rs` | 197 | 없었음 |
| 줄 메트릭을 글꼴에서, 정수 픽셀로 | `paint/src/font.rs:1050-1058`, `layout/src/inline.rs:27-33` | ~40 | fontdue 값 그대로 |
| shaping(합자 + 커닝)으로 측정과 그리기 | `paint/src/font.rs:633-1034` | ~400 (+ shaper) | 글자별 advance 합 |
| 글리프 래스터 | `paint/src/glyph.rs` | 297 | fontdue 호출 |
| 사각형 가장자리를 정수 픽셀로 | `paint/src/raster.rs:1116-1135` | 20 | 반올림 없음 |
| 테두리 박스를 정수 픽셀에 맞춘 뒤 4변으로 | `paint/src/display.rs:5757-5781` | 30 | 반올림 없음 |
| 캔버스 배경 전파(`body`의 배경이 페이지 전체로) | `paint/src/display.rs:670-716` | ~60 | 박스만 칠함 |
| 페이지 높이 = 루트 마진 박스 높이 반올림 | `paint/src/lib.rs:96-107, 2975-2979` | ~20 | 같음 |

손으로 따져 본 데모의 세로 배치(코드 읽기로 계산, 실행 확인 아님): `body` 마진 16과 `h1` 마진 18.76(= 0.67 × 28)이 상쇄되어 `h1`이 y = 18.76에서 시작, 줄 높이 33, 다음 마진 max(18.76, 10), `.card`는 테두리 4 + 패딩 12 + (마진 16 + 줄 19) × 2 + 마진 16 + 패딩 12 + 테두리 4 = 118, 그 뒤 마진 16, 줄 19, 마지막 마진 16이 `body`의 16과 상쇄 → 239.52 → 반올림 **240**. 골든의 높이와 맞는다. `.card` 폭은 (800 − 32) × 0.6 = 460.8.

**크기 추정** (Rust 줄, 테스트 제외, 추정):

| 묶음 | 줄 |
|---|---:|
| Epic 1 코드 그대로 | 4,365 |
| − 외부 크레이트가 하던 일을 손으로: TrueType 파서 800, 최소 shaper 700, 글리프 래스터 300, 글꼴 표·메트릭 250, 픽셀 버퍼·사각형 150, PNG 인코더 280 | +2,480 |
| + 위 표의 동작(마진 상쇄, 캔버스 배경, 반올림, em UA 값) | +500 |
| **첫 마일스톤 합계** | **약 7,300** |
| 옮길 수 있는 Epic 1 테스트 | 170개(2,418줄) |

오늘 트리에서 데모가 지나가는 파일은 css·style·layout·paint의 큰 파일 대부분이지만(예: `properties.rs` 7,952줄 중 데모가 쓰는 팔은 30개 남짓), 파일 단위로 잘라낼 수 있는 구조가 아니다. **포팅 기준 소스로는 Epic 1 커밋의 파일을 뼈대로 삼고, 위 표의 아홉 가지만 오늘 트리에서 가져오는 쪽을 권한다.**

### 4.4 Epic 2 — 범위와 오늘의 구현 위치

Epic 1 → 2에서 늘어난 코드는 2,957줄이다(layout +1,378, paint +763, style +776, 그 밖 +40).

| 마일스톤 | 기능 | 당시(`1a56606`) 파일 | 오늘의 파일 (코드 줄) |
|---|---|---|---|
| E2-M1 | `text-decoration`(underline, line-through, overline), 목록 마커(`list-style-type`: disc, circle, square, decimal, none; outside), inline-block | `style/properties.rs`, `layout/{boxtree, inline, block}.rs`, `paint/display.rs` | `paint/decoration.rs` 263, `style/counters.rs` 679, `layout/boxtree.rs`의 Marker, `layout/block.rs:669` `layout_inline_block` |
| E2-M2 | `float`/`clear`, `position: relative/absolute/fixed`, `top/right/bottom/left` | `layout/float.rs` 93, `layout/block.rs` | `layout/float.rs` 304, `block.rs:1235` `place_float`, `:1416` `layout_absolutes`, `pin.rs` 181 |
| E2-M3 | `display: flex`, `flex-direction`, `flex-wrap`, `justify-content`, `align-items`, `align-self`, `flex-grow/shrink/basis`, `flex`, `gap`/`row-gap`/`column-gap` | `layout/flex.rs` 594 | `layout/flex.rs` 722 |
| E2-M4 | `<img>`: PNG/JPEG 디코드, 고유 크기, `width`/`height`, 문서 기준 상대 `src` | `paint/image_store.rs` 74 | `paint/image_store.rs` 402, `layout/inline.rs:1162` `replaced_size`, `raster.rs:2699` `blit_image` |
| E2-M5 | `background-image: linear-gradient()`, `border-radius`, `box-shadow`, `opacity` | `paint/raster.rs` 469, `paint/display.rs` 420 | `style/gradient.rs` 180, `paint/gradient.rs` 214, `raster.rs:1055` 둥근 사각형, `:1581` 그림자, `:1757-1818` box blur, `PushLayer`/`PopLayer` |

Epic 2에서 추가된 속성 26개: `background-image`, `border-radius`, `box-shadow`, `opacity`, `text-decoration`, `text-decoration-line`, `list-style`, `list-style-type`, `position`, `float`, `clear`, `top`, `right`, `bottom`, `left`, `flex-direction`, `flex-wrap`, `justify-content`, `align-items`, `align-self`, `flex-grow`, `flex-shrink`, `flex-basis`, `flex`, `row-gap`, `column-gap`, `gap`. HTML 쪽은 `<img>`의 `src`/`width`/`height`와 `<ul>`/`<ol>`/`<li>` 마커가 실제로 쓰이게 된 것이 전부다.

Epic 2부터 tiny-skia의 경로 채우기(안티에일리어싱), 선형 그라디언트 셰이더, 마스크, 레이어 합성이 필요해진다. Rattle 포트에서 가장 큰 새 조각은 **안티에일리어싱 경로 래스터라이저**와 **PNG/JPEG 디코더**다.

### 4.5 Epic 3 — 범위와 오늘의 구현 위치

Epic 2 → 3에서 늘어난 코드는 693줄(net 565 신규, paint +100, cli +28).

| 마일스톤 | 기능 | 당시(`a905b2d`) 파일 | 오늘의 파일 (코드 줄) |
|---|---|---|---|
| E3-M1 | URL 모델, `ResourceLoader` trait, `file://`와 로컬 경로, base 대비 상대 URL 해석, `<link rel="stylesheet">`를 `<style>`과 문서 순서로 합침, 이미지 로딩을 로더로 | `net/{loader 126, resolve 42, lib 26}.rs` | `net/loader.rs` 383, `resolve.rs` 80, `paint/lib.rs:117-337` 시트 수집 |
| E3-M2 | HTTP(S): 문서·CSS·이미지, 리다이렉트, 상태·content-type, 시간 제한, CLI가 URL을 받음 | `net/{http 132, router 56}.rs` | `net/http.rs` 427, `router.rs` 145 |
| E3-M3 | `data:` URL(base64·utf8), 메모리 캐시, 404·깨진 리소스에서 계속 렌더, charset 기초 | `net/{data 115, cache 68}.rs` | `net/data.rs` 120, `cache.rs` 95, `encoding.rs` 281(E98에서 확장) |

Epic 3의 비목표(로드맵): 쿠키, 인증, 캐시 헤더, HTTP/2, `@import`, `<base>`, CORS, 스트리밍 파싱. 오늘 트리에 있는 쿠키·CSP·WebSocket·SSE·blob은 Epic 98·102의 것이다.

Rattle `std`가 프로세스를 못 띄우는 것은 Epic 3와 무관하지만, **소켓이 되는지는 확인이 필요하다**. 안 되면 Epic 3는 `file://` + `data:`까지만이다. HTTPS는 TLS 스택 전체(rustls + ring + webpki 약 83,000줄)가 필요하므로 범위 밖으로 둔다.

## 5. 테스트 자산

### 5.1 골든과 데모

| 파일 | 내용 |
|---|---|
| `docs/examples/demo.html` | 26줄. `<style>` 하나, `h1`, `.card`(테두리 4px, 패딩 12px, 폭 60 %) 안의 `p` 둘과 `span.tag`, 바깥 `p` 하나 |
| `tests/golden/demo.png` | 800×240 RGBA, md5 `6e5a3306adcc6e666f802d91c991f74e`. 마지막 갱신 `b95ba1c`(E108-M7) |
| `docs/examples/demo.png` | 640×332, Epic 1 시절 파일. **기준이 아니다** |
| `crates/paint/tests/fixtures/{demo, page}.html`, `tests/golden.rs` | 폭 200으로 렌더해 크기와 표본 픽셀 3개, 텍스트 영역에 흰색 아닌 픽셀이 있는지 확인(글꼴과 무관한 검사) |
| `docs/examples/*.html` | 에픽별 예제 80개쯤(총 160 파일). 최소 빌드에서 44개가 기본 빌드와 바이트 동일(`docs/design/E104-M5.md`) |

참조 출력을 만드는 명령(CI와 같음, `.github/workflows/ci.yml:52-54`):

```sh
cargo build                      # 또는 JS 없이: cargo build -p starfish-cli --no-default-features
./target/debug/starfish render docs/examples/demo.html --width 800 -o demo-ci.png
cmp demo-ci.png tests/golden/demo.png
```

- `render <url|path> -o <out.png> [--width N] [--timeout S] [--at SECONDS] [--color-scheme light|dark] [--reduced-motion] [--pointer fine|coarse|none] [--dpr N]`(`cli/src/main.rs:61-69`). 폭 기본 800. 높이는 내용 높이(인자 없음).
- `--no-default-features` 빌드는 Boa를 컴파일하지 않으므로 훨씬 가볍다. 스크립트 없는 페이지의 결과는 같다(`ci.yml:92-96`). 다만 `net`(ureq, rustls, ring)과 `minifb`(x11)는 여전히 빌드된다.
- 주의: `cargo test`는 `target/debug/starfish`를 다시 빌드하지 않는다(`docs/HANDOFF.md` §1).
- 툴체인: rustc/cargo 1.95.0(MSRV 1.91, Boa 때문).

### 5.2 WPT

- `tests/wpt/lists/{testharness 142, reftest 92, crashtest 91, testdriver 14}/*.res`: C++ starfish(`bfb7295`)의 목록. 줄마다 `http://web-platform.test:8000/…` URL, `#` 줄은 건너뜀. 테스트 수는 testharness 4,529, reftest 8,967, crashtest 1,436, testdriver 1,324.
- `tests/wpt/baseline/<kind>/<list>.json`: 목록별 결과(`kind`, `outcome`, `ms`, `subtests`, `url`). 회귀 판정 기준.
- `tests/wpt/features/{indexeddb, webcrypto}.res`: 기능 빌드용.
- WPT 자체는 저장소에 없다. `tools/wpt/fetch.sh`가 고정 커밋 `1c48107720ef32bd1192d19d92ed5f80c9b625d0`을 `target/wpt`에 받는다(네트워크 필요). 이 PC에는 `~/workspace/work_lwe/work1/starfish/third_party/wpt`에 사본이 있다고 한다(`docs/HANDOFF.md` §0).
- 실행: `starfish wpt run <list.res> --jobs 6 [--port-offset N]`이 `python3`로 `wpt serve`를 띄우고(`cli/src/wpt/serve.rs:55`), 테스트마다 자식 프로세스 `starfish render --wpt`를 띄운다(`cli/src/wpt/mod.rs:217`). reftest는 800×600 창으로 테스트와 참조를 각각 렌더해 픽셀 비교(`<meta name=fuzzy>` 허용, `cli/src/wpt/reftest.rs:1-7`). testharness는 콘솔의 `WPTR` 줄을 읽는다. 전체 약 1시간.
- **Rattle은 프로세스를 못 띄우므로 이 실행기를 그대로 옮길 수 없다.** reftest는 바깥 스크립트가 Rattle 바이너리를 테스트와 참조에 대해 한 번씩 실행하고 PNG를 비교하면 된다. HTTP 서버 대신 WPT 체크아웃의 파일 경로를 주려면 `/resources/…` 같은 절대 경로 참조를 풀어 줄 수단이 필요하다. testharness는 JS가 있어야 한다.

통과 수:

| 시점 | testharness | reftest | crashtest | 합계 | testdriver | 출처 |
|---|---|---|---|---|---|---|
| Epic 97 | 14.0 % | 45.7 % | – | 42.4 % | – | `docs/HANDOFF.md` §0 |
| Epic 108 전체 실행 (12-18) | 2,758 / 4,529 (60.9 %) | 6,878 / 8,967 (76.7 %) | 1,435 / 1,436 | 11,071 / 14,932 (74.1 %) | 319 / 1,324 | `docs/WPT.md:351-365` |
| `8866dd1`의 baseline JSON | 3,226 / 4,529 (71.2 %) | 7,901 / 8,967 (88.1 %) | 1,435 / 1,436 | 12,562 / 14,932 (84.1 %) | 394 / 1,324 | `tests/wpt/baseline/**/*.json`을 직접 집계 |

마지막 줄은 문서에 적힌 수가 아니라 커밋된 JSON에서 `outcome == "pass"`를 센 값이다. Epic 1–2와 관련 깊은 reftest 목록(같은 집계): `css_CSS2` 2,766 / 2,936, `css_css-flexbox` 480 / 517, `css_css-backgrounds` 298 / 321, `css_css-text` 460 / 607, `css_css-sizing` 265 / 288, `css_css-ui` 500 / 500, `html` 394 / 471.

`docs/PARITY.md`는 C++ starfish의 `docs/Spec.md` 대비 199행(done 35, partial 96, none 68; Epic 96 시점 집계)이다. `tools/parity/run.sh`가 `tools/parity/probes/*.html` 9개를 렌더해 `PARITY …` 줄을 찍는다.

### 5.3 단위 테스트

| 크레이트 | `#[test]` | 형태 | 그대로 옮길 수 있나 |
|---|---:|---|---|
| `html` | 87 | 토크나이저: 입력 → 토큰 열(`tokenizer.rs` 28개). 트리: `parse(html)` → `doc.serialize(root)` S-식 문자열 비교(`lib.rs` 48개, 예 `:24-41`) | **예.** 문자열 입출력 벡터 |
| `css` | 182 | 토크나이저 20개(`tokenizer.rs:479-`), 파서·셀렉터·특이도 128개(`lib.rs`), 색 33개(`color.rs`) | **예.** 입력 문자열 → 구조체 필드·`Rgba` |
| `dom` | 68 | arena 연산, 직렬화, 폼 상태, 편집 | 핵심 32개(`lib.rs`)는 예 |
| `style` | 716 | `(html, css)` → `style_tree` → `computed(find(doc, "p")).필드` 비교(`lib.rs:2303-`) | **예**, html·css 파서가 선행. 값 타입 이름을 맞춰야 함 |
| `layout` | 503 | `(html, css)` → `layout(.., &DefaultMeasurer 또는 FixedMeasurer, &NoImages)` → `box_for(root, id).dimensions` 비교(`lib.rs`의 `mod tests`) | **예.** 측정기가 "글자당 0.5em" 또는 고정 폭이라 글꼴이 필요 없다 |
| `paint` | 823 | 디스플레이 리스트 명령 열 비교(픽셀 없음), `FontDb::vendored_only()`로 픽셀 표본, 글꼴 메트릭, fontdue와 바이트 비교 | 디스플레이 리스트 테스트는 예. 픽셀 테스트는 글꼴 스택이 선행. fontdue 비교는 참조 데이터를 미리 뽑아 두면 됨 |
| `net` | 82 | `data:` 파싱 13, URL 해석 7, CSP 8, 인코딩 6, HTTP 23(로컬 `tiny_http` 서버) | data·해석·인코딩은 예, HTTP는 서버 필요 |
| `js` | 468 | 스크립트를 돌리고 DOM·콘솔 확인 | Boa 없이는 불가 |
| `engine` | 124 | 셸 상태 기계, `WebView` | 범위 밖 |
| `cli`, `cdp`, `capi` | 30 | WPT 실행기, CDP 클라이언트, C 임베딩 | 범위 밖 |

Epic 1 커밋의 테스트 170개(css 46, style 38, layout 31, html 26, paint 24, dom 5)가 첫 마일스톤의 테스트 벡터로 알맞다. 단 layout·paint의 기대값 중 마진 상쇄 전 숫자는 오늘 트리의 대응 테스트에서 다시 가져와야 한다.

## 6. 포팅 순서 권고

원칙: starfish-rs가 에픽마다 쓰는 방식(`docs/HANDOFF.md` §3)을 따른다. **먼저 공용 타입과 함수 시그니처를 한 사람이 넣고**, 그 뒤 서로 다른 파일을 맡는 작업 패키지를 병렬로 돌린다. 줄 수는 Rust 기준 추정이고 괄호 안은 참고할 원본이다.

### 6.1 마일스톤 R1 — 골든과 같은 정적 조각

**층 0: 의존 없음. 지금 바로 시작할 수 있다.**

| WP | 내용 | 줄 | 원본 | 테스트 벡터 |
|---|---|---:|---|---|
| A | 기하·값 타입: `Rect`, `EdgeSizes`, `Dimensions`, `Rgba`, `Length`, `NodeId` | 150 | `layout/src/dimensions.rs`, `css/src/model.rs` | `dimensions.rs` 테스트 1 |
| B | PNG 인코더: CRC-32, Adler-32, zlib stored, `IHDR`/`IDAT`/`IEND` | 280 | 없음(사양) | 바깥 도구로 디코드해 왕복 확인 |
| C | 픽셀 버퍼: RGBA8, 흰색 채우기, 정수 사각형 채우기, coverage src-over | 150 | E1 `paint/src/raster.rs`, 오늘 `raster.rs:1116-1140, 4201-4241` | E1 `raster.rs` 테스트 3 |
| D | CSS 토크나이저 | 350 | E1 `css/src/tokenizer.rs`(312) | 11개(E1), 20개(오늘) |
| E | CSS 색: `#hex`, `rgb()`, 이름 | 150 | E1 `css/src/color.rs`(93) | 오늘 `color.rs` 테스트 중 해당분 |
| F | HTML 토크나이저 + 문자 참조 | 450 | E1 `html/src/tokenizer.rs`(378), 오늘 `entities.rs` | 11개(E1), 28개(오늘) |
| G | DOM arena | 300 | E1 `dom/src/lib.rs`(258) | 5개(E1) |
| H | TrueType 파서: 표 디렉터리, `head`, `hhea`, `maxp`, `hmtx`, `cmap` 4/12, `loca`, `glyf`, `OS/2` + 윤곽 순회 | 800 | 없음(사양). 인터페이스는 `ttf_parser::OutlineBuilder`와 `font.rs:538-556`이 쓰는 메서드 | 참조 바이너리에서 뽑은 글리프 id·advance·윤곽 |
| I | 글리프 래스터라이저 | 300 | `paint/src/glyph.rs`(297) | 참조에서 뽑은 (글리프, 크기) → coverage 바이트 |
| J | OpenType 레이아웃 최소판: Script/Feature/Lookup 목록, Coverage, ClassDef, GSUB 4, GPOS 2(format 1, 2), Extension | 700 | 없음(사양). 호출 모양은 `font.rs:909-986` | 참조에서 뽑은 문자열 → (글리프 id, advance) 열 |
| K | 셀렉터 모델 + 특이도 | 200 | E1 `css/src/selector.rs`(200) | E1 `css/src/lib.rs` 중 셀렉터분 |
| L | 파일 읽기·쓰기, 명령행 인자 | 100 | E1 `cli/src/main.rs`(65) | – |

H, I, J는 "윤곽 순회 콜백"과 "표 바이트 접근" 인터페이스만 먼저 정하면 서로 독립이다. I는 H 없이도 손으로 만든 윤곽으로 시험할 수 있다.

**층 1**

| WP | 내용 | 줄 | 선행 | 원본 |
|---|---|---:|---|---|
| M | HTML 트리 빌더 | 400 | F, G | E1 `html/src/tree_builder.rs`(386) |
| N | CSS 파서(규칙, 선언, 값 분류, `!important`, at-rule 건너뛰기) | 500 | D, E, K | E1 `css/src/parser.rs`(493) |
| O | 글꼴 파사드: 파일 로드, 줄 메트릭, `shape`, `advance_width`, 글리프 캐시 없이 | 250 | H, I, J | `paint/src/font.rs:537-560, 1029-1058` |
| P | `ComputedStyle`과 초기값·상속 | 200 | A | E1 `style/src/computed.rs`(155) |

**층 2**

| WP | 내용 | 줄 | 선행 | 원본 |
|---|---|---:|---|---|
| Q | 속성 적용: 단축 속성, 단위(`px`, `em`, `rem`, `%`), 키워드 | 500 | N, P | E1 `style/src/properties.rs`(427) |
| R | 셀렉터 매칭 | 100 | G, K | E1 `style/src/matching.rs`(94) |
| S | cascade + 스타일 트리 + UA 시트 | 300 | Q, R | E1 `style/src/{cascade, lib, ua}.rs`(234), 오늘 `ua.rs:81-83`의 em 값 |

**층 3**

| WP | 내용 | 줄 | 선행 | 원본 |
|---|---|---:|---|---|
| T | 박스 트리: 박스 생성, 익명 블록, 공백 접기 | 250 | S | E1 `layout/src/boxtree.rs`(206) |
| U | 블록 레이아웃 + 마진 상쇄 | 400 | T | E1 `layout/src/block.rs`(156) + 오늘 `margins.rs`(197) |
| V | 인라인 레이아웃: 단어 나누기, 줄 상자, `text-align`, 줄 높이 | 300 | T, 측정 인터페이스 | E1 `layout/src/inline.rs`(181), 오늘 `inline.rs:27-33` |

U와 V는 `LayoutBox`와 측정 인터페이스가 정해지면 병렬로 할 수 있다. 측정기는 처음에 `DefaultMeasurer`(글자당 0.5em, `layout/src/measure.rs:167-173`)로 두면 글꼴 스택(H–J, O) 없이 layout 테스트를 돌릴 수 있다.

**층 4**

| WP | 내용 | 줄 | 선행 | 원본 |
|---|---|---:|---|---|
| W | 디스플레이 리스트: 캔버스 배경, 배경, 테두리 4변, 글리프 런 | 250 | U, V | E1 `paint/src/display.rs`(132), 오늘 `display.rs:670-716, 5737-5781` |
| X | 래스터 구동: 명령 → 픽셀 버퍼, 글리프 런 그리기 | 150 | C, O, W | E1 `raster.rs`, 오늘 `raster.rs:2638-2686` |
| Y | 파이프라인 + CLI: `<style>` 수집, 페이지 높이, `render … -o … --width` | 200 | 전부 | E1 `paint/src/lib.rs`(91), `cli/src/main.rs`(65) |
| Z | 검증 도구(Rattle 밖): 참조 PNG와 픽셀 비교, 참조 바이너리에서 글리프·shaping 벡터 추출 | – | – | – |

R1 합계 약 7,300줄. 임계 경로는 `D → N → Q → S → T → U/V → W → Y`이고 글꼴 스택(H, I, J → O → X)은 완전히 따로 진행된다.

### 6.2 마일스톤 R2 — Epic 2

| WP | 내용 | 줄 | 선행 |
|---|---|---:|---|
| R2-a | 안티에일리어싱 경로 채우기(스캔라인 coverage; I의 누적기 재사용), 둥근 사각형, 클립 마스크 | 800–1,200 | C, I |
| R2-b | 레이어 스택과 `opacity` 합성 | 200 | C |
| R2-c | 선형 그라디언트 | 250 | R2-a |
| R2-d | box-shadow: box blur 3회 근사(`raster.rs:1757-1818`은 이미 손으로 쓴 코드) | 300 | R2-a |
| R2-e | inflate(RFC 1951) + zlib | 350 | 없음 — **바로 시작 가능** |
| R2-f | PNG 디코더(색 유형 0/2/3/4/6, 비트 깊이, 필터, 인터레이스) | 600 | R2-e |
| R2-g | JPEG 기본(baseline) 디코더 | 800–1,200 | 없음 — **바로 시작 가능** |
| R2-h | float 문맥과 clear | 350 | U |
| R2-i | 위치 지정(relative, absolute, fixed) | 400 | U |
| R2-j | flexbox | 700 | U, 고유 폭 |
| R2-k | inline-block, 목록 마커, text-decoration | 500 | V, W |
| R2-l | 이미지 저장소, 대체 요소 크기, 최근접 blit | 300 | R2-f/g, V |
| R2-m | Epic 2 속성 26개 | 600 | Q |

합계 약 6,000–7,500줄.

### 6.3 마일스톤 R3 — Epic 3

| WP | 내용 | 줄 | 선행 |
|---|---|---:|---|
| R3-a | URL: 파싱, 상대 해석, 퍼센트 디코드, 파일 경로 변환 | 700 | 없음 — **바로 시작 가능** |
| R3-b | base64 | 80 | 없음 — **바로 시작 가능** |
| R3-c | 로더(파일, `data:`, 분배기, 캐시). trait 대신 `enum` | 400 | R3-a, R3-b |
| R3-d | 인코딩 판별: BOM, `<meta charset>`, UTF-8 손실 디코드, windows-1252, UTF-16 | 250 | 없음 — **바로 시작 가능** |
| R3-e | `<link rel=stylesheet>` 수집과 이미지 로딩을 로더로 | 250 | R3-c, Y |
| R3-f | 평문 HTTP/1.1 GET: 요청, 상태 줄, 헤더, Content-Length, chunked, 리다이렉트 | 600 | R3-a, Rattle 소켓 |

합계 약 2,300줄. HTTPS는 뺀다.

### 6.4 바로 시작할 수 있는 것 모음

R1: A, B, C, D, E, F, G, H, I, J, K, L. R2: inflate, JPEG 디코더. R3: URL, base64, 인코딩 판별. 그리고 Rattle 밖의 검증 도구 Z.

### 6.5 미루거나 버리는 것

- **JS(Epic 4)**: `js` 24,111줄 + JS shim 11,473줄이 Boa API에 묶여 있다. Rattle용 JS 엔진은 별도 프로젝트 규모다. `paint/src/nojs.rs`가 보여 주듯 엔진의 나머지는 JS 없이 선다.
- **`engine`, `cdp`, `capi`, 창(`cli/src/window.rs`), WPT 실행기**: 프로세스·소켓·스레드·C ABI에 의존한다.
- **증분 경로**(`restyle_mutation`, `relayout`, `paint_only`, `incremental`)와 **모든 캐시**: 결과를 바꾸지 않는 최적화다(E11, E12, E94, E103).

## 7. 결정성과 호환성

픽셀 비교를 어렵게 하는 것과 쉽게 하는 것.

**쉽게 하는 것**

1. **사각형은 정수 픽셀이다.** `fill_rect`는 네 변을 `round()`한 뒤 안티에일리어싱 없이 채우고 최소 1픽셀을 보장한다(`raster.rs:1116-1135`). 테두리 박스도 먼저 정수로 맞춘다(`display.rs:5763-5765`). 데모에 반투명 가장자리는 글리프뿐이다.
2. **글리프 위치도 정수 픽셀이다.** `gx = round(pen_x + x_offset + left)`, `gy = round(baseline − y_offset − top)`(`raster.rs:2679-2681`). 서브픽셀 배치가 없다.
3. **힌팅이 없다.** `glyph.rs`는 윤곽만 쓰고 `fpgm`/`prep`/`cvt `를 읽지 않는다. 감마 보정도 LCD 서브픽셀도 없다.
4. **줄 메트릭은 정수 픽셀이다**(`font.rs:1054-1058`).
5. **generic 글꼴이 내장 글꼴에 고정**되어 있다(`font.rs:348` 부근).
6. **CI가 바이트 동일성을 지킨다.** 기본·최소·기능 빌드 셋 다 같은 골든과 `cmp`한다(`ci.yml`).

**어렵게 하는 것**

1. **PNG 파일 바이트.** 참조는 `png` 크레이트의 deflate 결과다. 손으로 쓴 인코더와 바이트가 같을 수 없다. **검증은 두 PNG를 디코드해 RGBA를 비교한다.** 데모는 불투명이라 premultiply 왕복 오차는 없다.
2. **글리프 coverage의 부동소수점 순서.** `glyph.rs`는 fontdue와 바이트가 같도록 연산 순서까지 맞춘 코드다: 누적 셀을 4개씩 SSE2와 같은 순서로 합산(`:232-244`), `(v * 255.9).abs() as u8`, `-0.0`을 구별하는 `fract`(`:22`), 1 ulp를 빼는 비트 조작 `f32::from_bits(v.to_bits().wrapping_sub(nudge))`(`:177`), "윤곽 단위에서 먼저 나누고 그다음 스케일"(`:200` 주석), 수직선을 먼저 누적(`:280-285`). Rattle에서 IEEE 754 단정밀도 연산이 같은 순서로, FMA 융합 없이 이뤄져야 하고 `f32 ↔ u32` 비트 재해석이 필요하다. 이 한 파일이 "부동소수점 연산은 증명 의무"라는 제약과 가장 세게 부딪힌다.
3. **Rust 변환 의미.** `f32 as i32`/`as u8`/`as usize`는 0 쪽으로 버림 + 포화, NaN → 0. `f32::round`는 0.5를 0에서 먼 쪽으로. 코드가 이 의미에 기대는 곳이 `paint`에만 788곳이다.
4. **`f32` 누적.** 펜 위치는 `pen_x += x_advance`로 쌓인다(`raster.rs:2685`). advance는 `pos.x_advance as f32 * scale + spacing`(`font.rs:991`), `scale = size / upem as f32`(`:929`). 단어 폭은 `Σ x_advance`(`font.rs:1029`). 합산 순서가 다르면 `.5` 경계에서 한 픽셀 어긋난다. 레이아웃 전체가 `f32`다(`layout`에 `f32` 863곳).
5. **shaping 범위.** 최소 shaper가 rustybuzz와 같은 결과를 내는 것은 "DejaVu Sans + ASCII + LTR"에서만 기대할 수 있다(§3.2). 다른 글꼴이나 결합 부호·아랍어·데바나가리가 나오면 글리프 열 자체가 달라진다.
6. **설치된 글꼴.** `FontDb::new()`는 시스템 글꼴을 읽는다(`font.rs:316`). (가) 내장 글꼴에 없는 패밀리 이름(`Arial`, `Noto Sans` 등)은 설치 여부에 따라 결과가 달라진다. `arial`/`helvetica` → Liberation Sans 같은 대체도 설치된 글꼴을 가리킨다(`font.rs:226-233`). UA 시트의 폼 컨트롤은 `font: 13.3333px Arial`이다(`ua.rs:120`). (나) 내장 글꼴에 없는 글자는 설치된 CJK 글꼴로 대체된다(`font.rs:61-74`). 한글이 든 페이지는 PC마다 다르다. (다) `DejaVu Sans`가 설치돼 있으면 fontdb가 시스템 사본을 고를 수 있다(추정: 시스템 면이 먼저 등록됨, `font.rs:314-346`). 이 PC에서는 내장 파일과 md5가 같아 문제가 없다. **참조 출력은 내장 글꼴만으로 해석되는 페이지로 한정한다.**
7. **안티에일리어싱 도형(Epic 2부터).** 둥근 모서리, 비균일 테두리, 그라디언트, 변환된 레이어는 tiny-skia의 경로 래스터와 셰이더 파이프라인을 탄다. 그 coverage와 색 보간을 픽셀 단위로 재현하기는 어렵다. WPT reftest처럼 허용 오차(fuzzy)로 비교하거나, 두 엔진이 같은 식으로 틀리는 reftest 쌍(테스트 vs 참조 페이지)으로 검증한다.
8. **그림자와 blur**는 손으로 쓴 box blur다(`raster.rs:1757-1818, 2308-2370`). 그대로 옮기면 같다. 단 그림자 모양 마스크는 tiny-skia 경로 채우기에서 나온다.
9. **이미지 디코드.** PNG는 무손실이라 같다. JPEG는 IDCT와 색 변환·업샘플링 구현에 따라 값이 ±1–2 달라진다(참조는 `zune-jpeg`).
10. **유니코드 표.** `to_uppercase`/`to_lowercase`(`text-transform`, `boxtree.rs:396-`), `char::is_whitespace`, `is_control`(`font.rs:596`) 같은 `std` 유니코드 함수. ASCII만 다루면 문제없다. 공백 접기는 ASCII 공백만 본다(`boxtree.rs:341`).
11. **`HashMap` 순회 순서.** `StyledTree`와 `Document`의 옆 표는 키로만 읽는 것으로 보이지만(추정), 순회 결과가 출력에 닿는 곳이 없는지는 확인하지 못했다. `Vec` 기반으로 옮기면 이 걱정이 없어진다.
12. **재귀 깊이.** 레이아웃은 박스 깊이만큼 재귀하고 CLI는 256 MiB 스택을 준다(`cli/src/main.rs:44-52`). DOM 직렬화는 512에서 자른다(`dom/src/lib.rs:49`).
13. **뷰포트.** `style_tree`의 기본 뷰포트는 800×600이고(`style/src/lib.rs:527`), `Viewport::from_width`는 높이를 폭 × 0.75로 둔다(`:226-235`). 렌더 경로가 미디어 쿼리와 `vh`에 어느 높이를 쓰는지는 따라가 보지 않았다(추정: `--width 800`이면 600). 출력 PNG의 높이는 내용 높이다. WPT 모드(`--wpt`)만 800×600 창을 잘라 낸다(`cli/src/main.rs:291-303`).
14. **시간.** `--at` 기본 0. 애니메이션·전환이 없으면 시각과 무관하다(`paint/src/lib.rs:557-560`).

## 8. 확인하지 못한 것

- 빌드·실행을 하지 않았다. §4.3의 "이 아홉 가지를 더하면 골든과 같아진다"는 코드 경로를 읽어 세운 가설이다. 데모가 지나는 경로에 표에 없는 동작(예: 인라인 상자의 세로 정렬, half-leading 계산, 단어 사이 공백 폭 처리)이 픽셀에 영향을 줄 수 있다. 참조 바이너리로 `LayoutBox` 좌표와 글리프 위치를 뽑아 대조하는 것이 첫 검증 작업이어야 한다.
- `ccmp` lookup 3·4가 ASCII 텍스트에서 발동하지 않는다는 것, rustybuzz가 `kern` 표 대신 GPOS만 쓴다는 것, shaping이 단어 단위라는 것은 추정이다.
- `tiny-skia`의 `save_png` 세부(필터, 압축 수준)는 크레이트 소스를 읽지 않았다.
- `properties.rs`의 속성 284개는 `match` 팔의 문자열을 센 값이다. 단축 속성과 별칭이 섞여 있다.
- Rattle `std`에 파일 입출력·소켓·`f32` 비트 재해석·해시맵이 있는지는 이 분석의 범위 밖이라 가정하지 않았다. 없으면 §6의 L, R3-f, I가 영향을 받는다.
