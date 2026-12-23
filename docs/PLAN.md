# starfish-rattle 계획

- 무엇: Rust 브라우저 엔진 starfish-rs를 Rattle로 다시 구현하는 일의 로드맵과, 구현 에이전트 여럿이 서로 묻지 않고 동시에 시작할 수 있는 계약(크레이트 경계, 공개 인터페이스, 작업 패키지).
- 근거 문서: [`analysis/rattle.md`](analysis/rattle.md), [`analysis/starfish-rs.md`](analysis/starfish-rs.md), [`analysis/starfish-cpp.md`](analysis/starfish-cpp.md). 아래에서 "rattle §1.7", "rs §4.3", "cpp §5.6"처럼 가리킨다. 분석 내용은 다시 적지 않는다.
- 원본 표기: `31d09d3:<경로>`는 starfish-rs의 Epic 1 완료 커밋, "오늘 `<경로>`"는 `8866dd1`이다. 둘 다 `refs/starfish-rs`에서 `git show <커밋>:<경로>`로 본다.
- **(추정)**·**(미확인)** 은 분석 문서가 확인하지 못했다고 밝힌 것이다. 그 가정에 기대는 단계 옆에 그대로 옮겼고, 각각을 일찍 깨뜨려 볼 시험을 §6.3에 모았다.
- **컴파일러는 있다.** 부트스트랩이 끝나 `/home/bwikbs/workspace/work_lwe/work3/refs/rattle/rattle/build/rattle`이 생겼다(4단계와 5단계 산출물이 바이트 단위로 같다. 컴파일러 자체를 덮는 정리는 없다). 그래서 모든 패키지의 완료 기준은 둘이다: `cargo test` 통과, **그리고** 진짜 컴파일러로 `--unproved` 컴파일.
- 컴파일러를 부르는 길은 `tool/rattle.sh` 하나다. 명령은 `check [크레이트]`, `build [-O3]`, `test [크레이트]`이고 `#[test]`도 Bazel 없이 돈다(완료 기준 (c)는 유효하다). Rattle은 §3의 시그니처 14개 크레이트를 모두 받았다. **`toolchain.md`의 측정이 rattle.md나 이 문서와 다르면 측정이 이긴다.** 오케스트레이터가 해당 절(주로 §2.3, §6.5)을 고친다.
- 3절의 시그니처는 본문을 `todo!()`로 채운 상태로 rustc 1.95.0 `cargo check`를 통과한 것이다(계획 작성 시 임시 폴더에서 확인). Rattle 컴파일러로는 돌려 보지 않았다(계획 단계에서는 컴파일러를 실행하지 않기로 했다). 웨이브 1의 스켈레톤 컴파일이 그 첫 확인이다(§4.1-3).

## 0. 고정된 전제

| 항목 | 결정 |
|---|---|
| 언어 | Rattle의 Rust 방언(`.rs`, edition 2024, 외부 크레이트 0, `unsafe`·FFI 0). 같은 소스를 두 컴파일러로 본다: stable rustc 1.95.0의 `cargo test`(시험), `tool/rattle.sh`를 거친 `rattle build --unproved`(진짜 빌드) |
| 도구 체인 | `tool/rattle.sh`(표준 라이브러리를 한 번 빌드하고 워크스페이스 크레이트를 검사·빌드·시험), `docs/analysis/toolchain.md`(rattle §7의 미확인 항목을 잰 결과). 둘 다 도구 체인 에이전트 소유 |
| 포팅 원본 | starfish-rs(MIT). C++ 엔진(LGPL-2.1+)은 동작 확인용으로 읽기만 하고 코드·주석·표를 옮기지 않는다(cpp §5.6) |
| 첫 마일스톤 | `docs/examples/demo.html` → 800×240 PNG, starfish-rs의 `tests/golden/demo.png`와 비교 |
| 글꼴 | 실행 시 파일에서 읽는다(`include_bytes!` 없음). 기본 경로 `/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf`(starfish-rs 내장 파일과 md5 동일) |
| 범위 밖 | JS, TLS, 창, CDP, C API |
| 역할 | 구현자 → 리뷰어 → 검증자. 이 문서는 계획만 한다 |

## 1. 로드맵

| 마일스톤 | 범위 | 끝났다는 증거 |
|---|---|---|
| **M0** | 저장소 틀(P0)과 도구 체인(`tool/rattle.sh`) | `cargo check --workspace`가 빈 워크스페이스에서 통과, `tool/rattle.sh`가 표준 라이브러리를 빌드 |
| **M1a** | 데모 페이지가 구조상 맞게 그려진다. rustc 빌드와 Rattle 빌드 둘 다 | §1.1의 M1a 명령이 모두 통과 |
| **M1b** | 데모 페이지가 골든과 픽셀 단위로 같고, 두 빌드의 출력이 바이트 단위로 같다 | §1.1의 M1b 명령이 통과 |
| **M2** | Epic 2: text-decoration, 목록 마커, inline-block, float/clear, position, flexbox, `<img>`(PNG·JPEG 디코드), linear-gradient, border-radius, box-shadow, opacity (rs §4.4, §6.2) | `1a56606`의 테스트 296개 중 해당분이 `cargo test`로 통과. starfish-rs `docs/examples`의 Epic 2 예제를 양쪽에서 렌더해 `pngdiff`: 사각형·텍스트만 있는 페이지는 차이 0, 안티에일리어싱 도형이 있는 페이지는 채널 차 ≤ 2인 픽셀만, 그 수 ≤ 0.5 %(잠정. rs §7-7의 이유로 픽셀 동일은 목표가 아니다). 작업 패키지와 확정한 조건: [PLAN-M2.md](PLAN-M2.md). **끝남**(2026-12-23, 독립 검증 V-M2: 게이트 59/59) |
| **M2B** | 보통 웹 페이지가 M2 뒤에 가장 눈에 띄게 틀리는 것: 셀렉터·`@media`·`var()`·`calc()`, 고정폭 글꼴과 이탤릭, `white-space`, 인라인 상자, 한 변의 테두리, `overflow`·`z-index`, 표, 생성된 내용, 폼의 생김새, 줄바꿈 규칙, 한글 대체 글꼴 | Chrome 골든 22쪽과 시간·메모리 한도. 순위의 근거, 작업 패키지, M3와의 순서: [PLAN-M2B.md](PLAN-M2B.md) |
| **M3** | Epic 3에서 TLS를 뺀 것: URL, 로더(`file:`, `data:`), `<link rel=stylesheet>`, 인코딩 판별, 평문 HTTP/1.1 (rs §4.5, §6.3) | `a905b2d`의 해당 테스트 통과. 로컬 HTTP 서버(바깥 스크립트)에서 받은 페이지의 PNG가 파일로 읽은 것과 같음 |
| **MP** (증명) | Bazel 도입 뒤 크레이트별 안전성 증명, 잎 크레이트의 `.rt` 승격(§1.3) | 최종 보고서의 증명 표(§1.3) |
| **M4 이후** | Epic 5(grid, 2D transform), WPT reftest를 바깥 스크립트로 돌리기(rs §5.2) | 그때 계획 |

M2와 M3는 서로 독립이고(공유 파일: `style`의 속성 표, `engine`의 시트 수집뿐) MP와도 독립이다. Rattle 빌드는 따로 떼어 둔 마일스톤이 아니라 M1부터 모든 마일스톤의 통과 조건이다. 뺀 것: JS(Epic 4), HTTPS, 쿠키, 창, CDP, C API, WPT testharness, 증분 경로와 모든 캐시(rs §6.5).

### 1.1 M1

**범위.** HTML 토크나이저·트리 빌더(삽입 모드 7개), CSS 토크나이저·파서(타입·`*`·`#id`·`.class`·자손·자식 셀렉터, `!important`, at-rule은 건너뜀), cascade(UA + `<style>`), 속성 29개(rs §4.2), 블록 레이아웃과 마진 상쇄, 단어 단위 인라인 레이아웃, 디스플레이 리스트(사각형, 글리프 런), TrueType 파서, 합자·커닝만 하는 shaper, 글리프 래스터, 픽셀 버퍼, PNG 인코더, CLI.

**하지 않는 것.** 속성·의사 클래스 셀렉터, at-rule, `<link>`와 이미지, float·position·flex·표, 인라인 박스의 테두리·패딩, `vertical-align`, bidi, 줄바꿈 규칙(공백에서만 나눔), 이탤릭, 글꼴 대체와 시스템 글꼴 탐색(`font-family`는 파싱만 하고 면은 굵기로 고른다), quirks 모드, 캐시. `HashMap`도 쓰지 않는다(§2.3).

**M1a 통과 조건** (저장소 루트에서, 순서대로 전부 exit 0):

```sh
cargo test --workspace
tool/check-dialect.sh                      # 출력 없음
cargo build --release -p starfish_cli
tool/rattle.sh build                       # 워크스페이스 전체를 --unproved로. 하위 명령의 철자는 스크립트를 따른다(§6.5)
RB=<tool/rattle.sh가 만든 starfish 실행 파일>
mkdir -p out/cargo out/rattle
for V in cargo:target/release/starfish rattle:$RB; do
  ${V#*:} render docs/examples/demo.html --width 800 -o out/${V%%:*}/demo.png || exit 1
  #   stdout: wrote out/<cargo|rattle>/demo.png (800x240)
  python3 tool/pngdiff.py out/${V%%:*}/demo.png tests/golden/demo.png \
    --probe 0,0=f0f4f8 --probe 799,239=f0f4f8 --probe 600,100=f0f4f8 \
    --probe 16,71=e07b39 --probe 508,188=e07b39 --probe 20,75=ffffff --probe 300,180=ffffff \
    --region 13,19,175,49 --region 28,101,311,125 --region 29,136,490,160 --region 11,203,399,227 \
    --ink-tolerance 0.25 || exit 1
done
```

`pngdiff` 명령의 뜻: 크기가 같고(800×240), 표본 픽셀 7개의 색이 맞고, 골든과 다른 픽셀이 네 텍스트 영역 안에만 있고, 영역마다 잉크 픽셀 수가 골든의 0.75~1.33배다. 영역과 표본은 골든을 직접 읽어 정했다(텍스트 줄의 경계 상자에 위아래 4, 왼쪽 4, 오른쪽 20픽셀 여유. 골든의 잉크는 전체의 3.52 %). 즉 M1a는 "상자는 픽셀까지 맞고 글자는 제자리에 비슷한 양으로 있다"이다.

**M1b 통과 조건** (M1a에 더해):

```sh
python3 tool/pngdiff.py out/cargo/demo.png tests/golden/demo.png --max-diff-pixels 0
cmp out/cargo/demo.png out/rattle/demo.png                 # 같은 소스, 같은 인코더: 파일 바이트가 같다
tool/diff-builds.sh target/release/starfish $RB            # dump 네 단계와 PNG, 모든 fixture (§6.5)
diff <(target/release/starfish dump display docs/examples/demo.html --width 800) \
     <(grep '^[FT] ' tests/vectors/demo-display.txt)       # 벡터가 있을 때(§6.2)
```

목표는 차이 0이다. 0이 안 되면 M1b를 닫지 않고, 다음을 모두 만족할 때만 "M1b′(허용 오차)"로 보고한다: 다른 픽셀이 전부 텍스트 영역 안, 채널 차 ≤ 8, 개수 ≤ 960(0.5 %), 그리고 원인이 어느 연산인지 적혀 있다.

### 1.2 이후 마일스톤의 작업 목록

M2와 M3의 패키지는 rs §6.2, §6.3의 표를 그대로 출발점으로 쓴다. M1이 끝나기 전에 시작해도 되는 것(M1 크레이트와 파일이 겹치지 않는 새 크레이트): inflate + PNG 디코더(`crates/png`에 파일 추가이므로 WP-PNG 뒤), JPEG 디코더(`crates/jpeg`), URL(`crates/url`), base64·인코딩 판별(`crates/net`). 이들의 인터페이스는 M2·M3 계획에서 정한다.

### 1.3 증명이 들어오는 곳

단계 구분은 rattle §6.1을 따른다: 0 = `--unproved`, 1 = 방언의 안전성 증명(사람이 쓰는 것 없음), 2 = `#[never_panics]`, 3 = `#[total]`, 4 = 기능 계약.

1. M1~M3 동안은 전부 0단계다. 대신 크레이트를 약 1,000줄 이하로 유지하고(rattle §3.2), 입출력과 `println!`은 `engine`의 `load_fonts`와 `cli`에만 둔다. 나머지 크레이트는 순수 함수다.
2. MP-1: Bazelisk 설치(§8 결정 2) → 크레이트마다 `BUILD.bazel` → 1단계 시도. 통과하지 못하는 크레이트는 `proved = False`, 모듈 단위면 `unproved = [..]`(rattle §6.3).
3. MP-2: 아래 후보를 `.rs`에서 `.rt` + 계약으로 옮긴다. 옮길 함수만 작은 `.rt` 모듈로 떼고, rustc용 쌍둥이는 rattle §5.2의 `cfg(rustc_host)` 기법으로 둔다 **(추정 — false `cfg`의 `mod`가 파일을 찾지 않는지 미확인. `toolchain.md`에 측정이 없으면 MP-2의 첫 일로 한 모듈에서 시험)**.

| 크레이트 | `.rt` 후보 | 목표 단계 | 이유 |
|---|---|---|---|
| `starfish_png` | `crc32`, `adler32`, stored 블록 분할, 청크 조립 | 4 (`crc32`·`adler32`는 명세 fold와 같음), 나머지 3 | 명세가 작다. `refs/rattle/rattle/examples/zlib`이 본보기 |
| `starfish_raster` | `Pixmap`의 불변식 `data.len() == width * height * 4`(ghost), `fill_rect`·`blit_coverage`의 색인 | 2~3 | 정수 연산과 범위 자르기뿐 |
| `starfish_css` | `tokenizer`의 `next_token`(위치가 늘거나 `Eof`), `color::parse_hex` | 3, `parse_hex`는 4 | 바이트 스캐너(rattle §6.3) |
| `starfish_html` | `tokenizer`의 `next_token` | 2~3 | 같음 |
| `starfish_dom` | arena 불변식(모든 링크 < `nodes.len()`), `append_child` | 2 | `tests/programs/set`의 "불변식 + 모델" 형태 |
| `starfish_ttf` | 빅엔디언 읽기, 표 디렉터리, `cmap`·`hmtx` 조회 | 2 (임의 바이트에 panic 없음) | 신뢰할 수 없는 입력 |
| `starfish_otl` | Coverage·ClassDef 조회, `substitute`, `position` | 2 | 같음 |
| `starfish_layout` | `BoxTree` arena 불변식 | 1~2 | |
| `starfish_glyph`, `starfish_font`, `starfish_style`, `starfish_layout`(배치), `starfish_paint`, `starfish_engine`, `starfish_cli` | 없음 | 1, 안 되면 0 | float 기하·큰 상태 기계·IO(rattle §6.3) |

**최종 보고서의 표기 규칙.** 크레이트마다 한 줄: `크레이트 | 줄 수 | 빌드(rustc / rattle --unproved / bazel) | 증명 단계 | 근거(명령과 결과) | unproved 모듈`. "증명됨"은 Bazel 증명 빌드의 verdict가 있는 크레이트·함수에만 쓴다(`proved = False`가 아니고 `unproved` 목록에 없는 것). 2단계 이상은 `.rt` 파일의 `#[never_panics]`/`#[total]`/`ensures`가 붙은 함수 이름을 나열한다. 그 밖은 전부 "`--unproved` 전용 — Rattle의 보증 없음"으로 적고, 표 위에 단계별 줄 수 비율을 한 줄로 적는다. `cargo test` 통과와 골든 일치는 "시험됨"이지 "증명됨"이 아니다. 보고서 머리에 한 줄을 둔다: 컴파일러 자체는 어떤 정리로도 덮이지 않았다(4·5단계 산출물이 같다는 것은 고정점일 뿐이다).

## 2. M1의 크레이트 경계

### 2.1 목록

| 크레이트 (디렉터리) | 하는 일 | 워크스페이스 의존 | starfish-rs와의 관계 |
|---|---|---|---|
| `starfish_dom` (`crates/dom`) | arena DOM | – | 같음 |
| `starfish_css` (`crates/css`) | 토크나이저, 색, 셀렉터·시트 모델, 파서 | – | 같음 |
| `starfish_html` (`crates/html`) | 토크나이저, 트리 빌더 | dom | 같음 |
| `starfish_style` (`crates/style`) | 계산 스타일, 매칭, cascade, UA 시트 | dom, css (테스트: html) | `StyledTree`가 `Vec` 기반 |
| `starfish_layout` (`crates/layout`) | 박스 트리, 블록·인라인 배치, 마진 상쇄 | dom, style (테스트: html, css) | **박스 트리를 arena로 다시 설계**, `&dyn TextMeasurer` → 제네릭 |
| `starfish_png` (`crates/png`) | PNG 인코더 | – | 새로 씀(`png` 크레이트 대체) |
| `starfish_raster` (`crates/raster`) | 픽셀 버퍼, 사각형, coverage 합성 | – | 새로 씀(`tiny_skia::Pixmap` 대체) |
| `starfish_ttf` (`crates/ttf`) | TrueType 표 파서, 윤곽 | – | 새로 씀(`ttf-parser` 대체) |
| `starfish_glyph` (`crates/glyph`) | 윤곽 → coverage 마스크 | – | `paint/src/glyph.rs`를 크레이트로 |
| `starfish_otl` (`crates/otl`) | GSUB 합자, GPOS 쌍 커닝 | – | 새로 씀(`rustybuzz` 대체, 라틴 최소판) |
| `starfish_font` (`crates/font`) | 면 관리, shaping, 줄 메트릭, 글리프 래스터 호출 | ttf, glyph, otl | `paint/src/font.rs`의 `FontDb`에서 캐시·fontdb를 뺀 것 |
| `starfish_paint` (`crates/paint`) | 디스플레이 리스트, 래스터 구동 | dom, css, style, layout, font, glyph, raster (테스트: html) | `html` 의존과 파이프라인을 `engine`으로 옮김 |
| `starfish_engine` (`crates/engine`) | `<style>` 수집, `render`, PNG 인코드, 글꼴 파일 읽기, `dump` | dom, html, css, style, layout, font, raster, paint, png | starfish-rs `paint::render_html`에 해당 |
| `starfish_cli` (`crates/cli`, 실행 파일 `starfish`) | 명령행 | engine, font | 같음 |

```
층 0   dom   css   png   raster   ttf   glyph   otl
층 1   html◄dom    style◄dom,css        font◄ttf,glyph,otl
층 2   layout◄dom,style
층 3   paint◄layout,style,font,raster(+dom,css,glyph)
층 4   engine◄paint,html,png(+나머지)
층 5   cli◄engine(+font)
```

공유 타입은 starfish-rs와 같은 곳에 둔다: `NodeId`는 dom, `Rgba`는 css, `FontWeight`는 style, `Rect`는 layout, `GlyphBitmap`은 glyph. 층 0의 글꼴·래스터 크레이트는 서로의 타입을 쓰지 않도록 원시 타입(`[u8; 4]`, `&[u8]`, `u16`)만 주고받는다.

### 2.2 워크스페이스 배치

```
starfish-rattle/
├── Cargo.toml  .gitignore  LICENSE  NOTICE          # P0 (부록 A)
├── crates/<이름>/{Cargo.toml, src/lib.rs, …}         # 패키지 주인이 디렉터리째 만든다
├── docs/{PLAN.md, analysis/{rattle,starfish-rs,starfish-cpp,toolchain}.md, examples/demo.html}
├── tests/{golden/demo.png, fixtures/*.html, vectors/*.txt}
├── tool/rattle.sh                                    # 도구 체인 에이전트
├── tool/{pngdiff.py, check-dialect.sh, ref-setup.sh, refdump.rs, diff-builds.sh}   # WP-TOOL
└── out/                                              # 산출물 (git 무시)
```

- 루트 `Cargo.toml`은 `members = ["crates/*"]`라서 크레이트를 더해도 루트 파일을 고칠 일이 없다. 패키지끼리 파일이 겹치지 않으므로 병합 충돌이 없다.
- 크레이트의 `Cargo.toml`은 스스로 완결된다(`*.workspace = true` 없음, 부록 A의 틀). 패키지 이름 = 크레이트 이름 = 밑줄 식별자(`starfish_dom`). 그래야 `use starfish_dom::Document;`가 rustc와 Rattle에서 같다(rattle §3.2).
- **구성원 하나가 깨지면 워크스페이스 전체가 `cargo`를 못 돈다**(없는 경로 의존, `lib.rs` 없는 디렉터리 — 계획 작성 중 실제로 확인). 그래서 (1) 패키지마다 자기 브랜치/worktree(`wp/<id>`)에서 일하고, (2) 크레이트 디렉터리는 `Cargo.toml`과 `src/lib.rs`를 한 커밋에 같이 만들고, (3) 통합 브랜치에는 `cargo check --workspace`와 `tool/rattle.sh`의 전체 컴파일이 통과하는 상태만 병합한다.
- `tool/rattle.sh`는 크레이트 목록과 순서를 `crates/*/Cargo.toml`의 `path` 의존에서 읽어야 한다(부록 C의 표와 같아야 한다). 그래야 크레이트를 더하는 패키지가 `tool/`을 건드리지 않는다. 스크립트가 손으로 쓴 목록을 갖고 있다면 그 목록은 도구 체인 에이전트가 부록 C대로 맞춘다.
- `Cargo.lock`은 M1 동안 git에 넣지 않는다(외부 의존이 없어 내용이 없고, 크레이트가 늘 때마다 바뀌어 충돌만 만든다).

### 2.3 크레이트 작성 규약

구현자는 커밋 전에 전부 확인한다. `tool/check-dialect.sh`가 기계로 잡는 것은 ⚙로 표시했다(부록 B). 근거는 rattle §1, §5.2이고 `docs/analysis/toolchain.md`가 있으면 먼저 읽는다(측정이 이긴다). 이 목록은 컴파일러가 **받아 주지만 뜻이 다른** 것을 막으려는 것이다. 컴파일러가 거부하는 것은 `tool/rattle.sh`가 알려 준다.

**쓰지 않는 것 (rustc는 받지만 Rattle 방언이 거부하거나, 받아도 M1에서는 금지)**

- [ ] ⚙ 외부 크레이트. `[dependencies]`에는 `path = "../x"`뿐이다.
- [ ] ⚙ `unsafe`, `extern "C"`, `static mut`, `union`, `asm!`, `core::arch`, `include_bytes!`, proc macro, `build.rs`, `std::process::Command`, `std::env::set_var`.
- [ ] ⚙ `dyn`, `Arc`, `RefCell`, `Cell`, `thread_local!`, `OnceLock`, `LazyLock`. 구조체 필드에 클로저를 담지 않는다. 다형성은 제네릭 인자나 `enum`으로.
- [ ] ⚙ `HashMap`, `HashSet`: 순회 순서가 rustc와 다르다(시드 고정 hasher). `NodeId`·`BoxId`가 키면 `Vec` 색인, 그 밖에는 정렬된 `Vec`나 `BTreeMap`.
- [ ] ⚙ `cfg(test)` 말고 다른 `cfg`. Rattle은 모르는 조건을 false로 보고 코드를 조용히 지운다.
- [ ] ⚙ `std::vec`, `std::slice`, `std::alloc`, `std::io`, `std::fs`, `std::os`의 glob import(`use std::io::*`). 검사 없는 함수가 내 함수 대신 잡힌다. `SliceIndex`를 스코프에 두지 않는다.
- [ ] ⚙ `mul_add`와 초등함수(`sin`, `cos`, `tan`, `powf`, `exp`, `ln` …): 마지막 비트가 Rust와 다를 수 있다. M1에서 쓰는 float 연산은 `+ - * /`, `abs sqrt floor ceil round trunc min max clamp copysign to_bits from_bits is_nan is_finite is_sign_negative`뿐이다.
- [ ] 반복자 `impl`에서 `next` 말고 다른 메서드를 override 하지 않는다. `impl Iterator`를 반환해 함수 경계 너머로 어댑터 체인을 넘기지 않는다(`Vec`로 모은다).
- [ ] 제네릭 매개변수에 기대는 상수, 상수를 가진 트레이트, `impl Trait for dyn ..`, `impl PartialEq<str> for ..`, `clone_from` 호출, 이름이 `gen`인 식별자, `let`에 담는 `format_args!`.
- [ ] 포맷 문자열은 리터럴만. `{:?}`와 `f32` 출력은 rustc와 같다고 측정됐다(toolchain §2). `dump`는 그래도 `to_bits()`를 16진으로 찍는다(참조 벡터 형식).
- [ ] `fn main() -> std::process::ExitCode` (`u8` 반환은 rustc가 거부). `ExitCode::SUCCESS`/`FAILURE`만 쓴다.

**조용히 다른 것이 잡히는 곳 (경고가 없다 — rattle §1.7 "메서드 조회 함정")**

- [ ] `s.deref()`와 `T: Deref<Target = str>`은 쓰지 않는다. `&String`을 `&str` 자리에 넘기는 것은 된다(toolchain §2, 측정).
- [ ] 라이브러리 타입에 내 트레이트를 구현하지 않는다. 내 트레이트 메서드 이름이 라이브러리 메서드와 겹칠 수 있으면(`to_string`, `read`, `write`, `close`, `is`, `get`, `index`, `at`, `try_push`) `Trait::method(&x)`로 부른다. M1의 트레이트는 `TextMeasurer` 하나이고 내 타입에만 구현한다.
- [ ] `Clone`이 없는 라이브러리 타입의 참조에 `.clone()`/`.to_owned()`를 부르지 않는다(참조가 복사된다). `Box`의 `as_ref`/`as_mut`를 쓰지 않는다.
- [ ] 텍스트·슬라이스를 받는 클로저 매개변수에는 타입을 적는다: `|w: &str|`.
- [ ] `rows[i][j]`의 색인 식이 `rows`를 바꾸면 색인을 먼저 `let`으로 뽑는다.

**런타임 차이 (rustc 릴리스 빌드와 다르다)**

- [ ] 정수 overflow·0 나눗셈·범위 밖 shift·잘못된 색인은 릴리스에서도 abort 한다. 입력에서 온 값의 산술은 `checked_*`/`saturating_*`/`wrapping_*`로 뜻을 적는다. `usize` 뺄셈 앞에는 크기 비교, 나눗셈 앞에는 0 검사. 글꼴·HTML·CSS 바이트에서 읽은 오프셋으로 자를 때는 `get(a..b)`.
- [ ] `const`·`static` 안의 산술과 캐스트는 된다(toolchain §2, 측정). 원소 65,536개를 넘는 표는 만들지 않는다(미측정).
- [ ] `f32 as i32`/`as u8`/`as usize`는 0 쪽 버림 + 포화, NaN → 0이라는 Rust의 뜻에 기대도 된다(방언이 같다). 정수끼리의 `as`는 잘라낸다.
- [ ] 깊은 재귀는 메시지 없는 SIGTRAP이다. 입력 깊이에 비례하는 재귀에는 한도를 둔다(HTML 중첩 512, 합성 글리프 32, 마진 상쇄 64).
- [ ] panic은 abort이고 소멸자가 돌지 않는다. 라이브러리 함수는 입력 때문에 panic 하지 않는다(`unwrap`은 불변식이 보장할 때만).

**써도 되는 std** (Rattle 라이브러리 `3237c1496`에서 정의를 확인한 것): `Vec`·슬라이스의 `get get_mut first last len is_empty push pop insert remove truncate resize extend_from_slice with_capacity swap retain drain split_at split_at_mut chunks chunks_exact windows iter iter_mut sort_by sort_by_key copy_within fill to_vec concat join contains starts_with`; 반복자의 `map filter filter_map flat_map enumerate zip rev take_while skip_while peekable step_by fold sum count last position rposition any all find max_by min_by collect`; `&str`·`String`의 `chars char_indices bytes as_bytes as_str len is_empty push push_str trim trim_start trim_end trim_matches split split_once rsplit_once split_whitespace split_ascii_whitespace strip_prefix strip_suffix starts_with ends_with find rfind to_ascii_lowercase make_ascii_lowercase eq_ignore_ascii_case to_owned to_string parse repeat`, `String::from_utf8_lossy`; `char`의 `is_ascii_* to_digit from_u32 len_utf8`; `Option`·`Result`의 `map map_or and_then ok_or_else unwrap_or unwrap_or_default is_some_and is_none_or take replace as_deref as_deref_mut filter zip`; 정수의 `checked_* saturating_* wrapping_* abs_diff from_be_bytes to_be_bytes leading_zeros count_ones next_multiple_of div_ceil clamp`; `std::mem::{take, replace, swap}`; `std::fs::{read, read_to_string, write}`, `std::env::args`, `std::process::ExitCode`, `println!`/`eprintln!`(cli에서만). 이 목록에 없는 메서드는 `tool/rattle.sh`의 컴파일이 가려 준다. 없다고 나오면 직접 쓴다(`grep -Rnw "fn NAME" refs/rattle/rattle/library/{core,alloc,std}/src`로 미리 볼 수 있다. `-R` 필수).

**출처와 라이선스**

- [ ] starfish-rs에서 옮긴 파일의 첫 줄: `// Ported from starfish-rs <경로> @ <커밋> (MIT, Copyright (c) 2026 bwikbs).` `crates/glyph`에는 fontdue 0.9.3(`Copyright (c) 2019 Joe C (mooman219)`, MIT), `crates/ttf`에서 `ttf-parser` 0.25를 따라 쓴 부분에는 `Copyright (c) 2018 Yevhenii Reizner`(MIT OR Apache-2.0), `crates/otl`에서 `rustybuzz` 0.20을 따라 쓴 부분에는 `Copyright (c) HarfBuzz developers`(MIT)를 덧붙인다. 세 크레이트의 소스는 `~/.cargo/registry/src/*/{ttf-parser-0.25.1,rustybuzz-0.20.1,fontdue-0.9.3}`에 있다.
- [ ] `refs/starfish-cpp`의 코드·주석·표를 옮기지 않는다. 표(문자 참조, 색 이름, UA 기본값)는 WHATWG·CSS 명세에서 가져온다. 주석과 커밋 메시지에 C++ 함수를 "옮겼다"고 쓰지 않는다. 참고했다면 `동작 확인: starfish-cpp <파일:줄>`.

## 3. 공개 인터페이스

아래가 M1의 계약이다. `pub` 항목의 이름·필드·시그니처를 바꾸려면 구현자가 고치지 말고 이 문서를 먼저 고친다(리뷰어가 §7에서 대조한다). 비공개 필드는 구현자 재량이고 여기 적힌 것은 예시다. 주석은 동작 계약이다. 블록에서 본문 자리의 `;`는 생략 표시다(스켈레톤에서는 `{ todo!() }`). Rattle 컴파일러가 여기 적힌 시그니처를 거부하면(스켈레톤 단계에서 드러난다) 구현자는 우회하지 말고 오케스트레이터에게 알리고, 오케스트레이터가 이 절을 고쳐 모든 패키지에 알린다.

### 3.1 `starfish_dom`

`31d09d3:crates/dom/src/lib.rs`와 같고, 옆 표를 `Vec`로 두기 위한 `NodeId::index`/`from_index`, `Document::len`, 그리고 `last_child`/`prev_sibling`이 더해졌다.

```rust
/// `Document::nodes` 색인. 그 `Document` 안에서만 유효하고, 노드는 지워지지 않으므로 무효화되지 않는다.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeId(u32);

impl NodeId {
    pub fn index(self) -> usize;
    /// `i`는 `Document::len()` 미만이어야 한다(옆 표를 `Vec`로 둘 때만 쓴다).
    pub fn from_index(i: usize) -> NodeId;
}

#[derive(Debug)]
pub struct Node {
    pub kind: NodeKind,
    parent: Option<NodeId>,
    first_child: Option<NodeId>,
    last_child: Option<NodeId>,
    prev_sibling: Option<NodeId>,
    next_sibling: Option<NodeId>,
}

#[derive(Debug)]
pub enum NodeKind {
    Document,
    Doctype(Doctype),
    Element(Element),
    Text(String),
    Comment(String),
}

#[derive(Debug)]
pub struct Doctype { pub name: String }

/// `name`과 속성 이름은 소문자.
#[derive(Debug)]
pub struct Element { pub name: String, pub attrs: Vec<Attr> }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr { pub name: String, pub value: String }

pub struct Document { nodes: Vec<Node>, root: NodeId }

impl Document {
    /// `Document` 루트 노드(`NodeId` 0) 하나만 있는 문서.
    pub fn new() -> Document;
    pub fn root(&self) -> NodeId;
    /// 노드 수(항상 1 이상). `NodeId::index()`의 상한.
    pub fn len(&self) -> usize;

    // 생성: 떨어진(detached) 노드를 돌려준다. 이름은 소문자로 바꿔 저장한다.
    pub fn create_element(&mut self, name: &str) -> NodeId;
    pub fn create_text(&mut self, data: &str) -> NodeId;
    pub fn create_comment(&mut self, data: &str) -> NodeId;
    pub fn create_doctype(&mut self, name: &str) -> NodeId;

    /// `child`(떨어진 노드)를 `parent`의 마지막 자식으로 붙인다. O(1).
    pub fn append_child(&mut self, parent: NodeId, child: NodeId);
    /// 부모에서 떼어 낸다(안의 것도 함께). 떼어져 있으면 아무 일도 하지 않는다. 서식 요소의 끝 태그(§3.2)가 쓴다.
    pub fn detach(&mut self, child: NodeId);
    /// `parent`의 마지막 자식이 `Text`면 `s`를 덧붙이고 `true`.
    pub fn append_text(&mut self, parent: NodeId, s: &str) -> bool;

    pub fn node(&self, id: NodeId) -> &Node;
    pub fn node_mut(&mut self, id: NodeId) -> &mut Node;
    pub fn kind(&self, id: NodeId) -> &NodeKind;
    pub fn parent(&self, id: NodeId) -> Option<NodeId>;
    pub fn first_child(&self, id: NodeId) -> Option<NodeId>;
    pub fn last_child(&self, id: NodeId) -> Option<NodeId>;
    pub fn prev_sibling(&self, id: NodeId) -> Option<NodeId>;
    pub fn next_sibling(&self, id: NodeId) -> Option<NodeId>;
    /// 자식을 문서 순서로 모은다(할당함).
    pub fn children(&self, id: NodeId) -> Vec<NodeId>;

    /// 요소면 태그 이름.
    pub fn tag_name(&self, id: NodeId) -> Option<&str>;
    /// `name`(소문자)인 첫 속성의 값.
    pub fn get_attribute(&self, id: NodeId, name: &str) -> Option<&str>;

    /// 테스트용 S-식 직렬화. 형식은 starfish-rs `31d09d3:crates/dom/src/lib.rs`의 `serialize_into`와 글자 단위로 같다.
    pub fn serialize(&self, id: NodeId) -> String;
}
```

### 3.2 `starfish_html`

토크나이저는 `31d09d3`의 것에 오늘 `crates/html/src/tokenizer.rs`의 RawText/RcData 전환(`scan_rawtext`, `:477`)을 더한다. `31d09d3`에는 이 전환이 없어서 `<style>` 안의 `<`가 태그로 읽힌다. 트리 빌더는 `31d09d3`의 삽입 모드 7개 그대로다.

SVG 안에서는 `<style>`도 보통 요소라서 RawText/RcData로 바뀌지 않고, 대신 `<![CDATA[..]]>`를 글자로 읽는다(`foreignObject`·`desc`·`title` 바로 안에서도 그렇다. `has_cdata`). 태그가 SVG 안인지는 열린 요소를 아는 트리 빌더가 정해 태그 하나를 처리할 때마다 토크나이저의 `in_svg`에 적는다(`<p>` 같은 HTML 태그는 SVG를 끝내고, `foreignObject`·`desc`·`title` 안은 다시 HTML이다). 토크나이저만 따로 쓰면 `in_svg`는 늘 false다. 이름 있는 문자 참조는 HTML 표준의 표 전체(2,125개, `references.rs`)를 쓴다.

서식 요소(`b`, `i`, `a`, `font` 등)는 표준의 adoption agency 알고리즘과 활성 서식 목록을 그대로 따른다: `<b><p>x</b>y</p>`에서 `b`는 문단 앞에서 끝나고 문단 안에 사본이 생기며, 블록과 함께 닫힌 서식은 다음 글자에서 다시 열린다. 한도가 둘 있다. 목록은 `MAX_DEPTH`개까지이고, 사본의 크기 합은 입력의 16배 + 1 MB까지다(넘으면 다시 열지 않는다). 본문 글자의 NUL은 버리고 그 밖에서는 U+FFFD로 바꾼다.

```rust
pub mod tokenizer {
    use starfish_dom::Attr;

    /// 태그·속성 이름은 소문자로 내보낸다. `Character`는 글자마다 하나.
    #[derive(Debug, PartialEq, Eq)]
    pub enum Token {
        Doctype { name: String },
        StartTag { name: String, attrs: Vec<Attr>, self_closing: bool },
        EndTag { name: String },
        Character(char),
        Comment(String),
        Eof,
    }

    pub struct Tokenizer<'a> { input: &'a str, pos: usize, pending: Option<char>, pub(crate) in_svg: bool, pub(crate) has_cdata: bool, .. }

    impl<'a> Tokenizer<'a> {
        pub fn new(input: &'a str) -> Tokenizer<'a>;
        /// 다음 토큰. 끝에서는 `Token::Eof`를 계속 돌려준다. 어떤 입력에도 panic 하지 않는다.
        /// `script`/`style` 시작 태그를 낸 뒤에는 RawText, `textarea`/`title` 뒤에는 RcData(문자 참조만 푼다)로
        /// 스스로 바뀌어 대응하는 끝 태그까지를 글자 토큰으로 낸다. `noembed`/`noframes`도 RawText다. `in_svg`이면 바뀌지 않는다.
        pub fn next_token(&mut self) -> Token;
    }
}

pub use starfish_dom::{Document, NodeId};

/// HTML → DOM. 실패하지 않는다. 요소 중첩 깊이는 `MAX_DEPTH`에서 자른다(더 깊은 요소는 형제로 붙인다).
pub fn parse(html: &str) -> Document;

pub const MAX_DEPTH: usize = 512;
```

### 3.3 `starfish_css`

`31d09d3:crates/css/src/*`와 같다. 달라진 것은 `color`가 공개 모듈이 된 것과 `parse_color` 하나다.

동작은 두 가지가 starfish-rs와 일부러 다르다(둘 다 CSS Syntax 3과 Chrome 159가 그렇다). 하나, 규칙 사이에 남은 `}`나 `;`를 건너뛰지 않고 다음 규칙의 셀렉터 부분으로 읽어, 그 규칙이 무효가 되어 버려진다(`p{a:b}} q{c:d} r{e:f}`에서 `q`가 사라진다, §5.5.3). 둘, 최상위에서 규칙 사이의 `<!--`와 `-->`는 건너뛴다. 규칙과 블록 안에서는 보통 토큰이라 셀렉터나 선언을 무효로 만든다.

```rust
pub mod tokenizer {
    /// CSS Syntax 3 토큰의 실용 부분집합(22종).
    #[derive(Debug, Clone, PartialEq)]
    pub enum Token {
        Ident(String),
        Function(String),
        AtKeyword(String),
        Hash(String),
        Str(String),
        Number(f32),
        Percentage(f32),
        Dimension { value: f32, unit: String },
        Delim(char),
        Whitespace,
        Colon,
        Semicolon,
        Comma,
        /// `<!--`
        Cdo,
        /// `-->`
        Cdc,
        LeftBrace,
        RightBrace,
        LeftParen,
        RightParen,
        LeftBracket,
        RightBracket,
        Eof,
    }

    pub struct Tokenizer<'a> { input: &'a str, pos: usize }

    impl<'a> Tokenizer<'a> {
        pub fn new(input: &'a str) -> Tokenizer<'a>;
        /// 다음 토큰이 시작할 바이트 오프셋(파서가 `Value.raw`를 잘라 낼 때 쓴다).
        pub fn pos(&self) -> usize;
        /// 주석을 건너뛰고 다음 토큰. 끝에서는 `Token::Eof`를 계속 돌려준다. panic 하지 않는다.
        pub fn next_token(&mut self) -> Token;
    }
}

pub mod color {
    use crate::model::Rgba;
    /// `#` 뒤의 3/4/6/8자리 16진수.
    pub fn parse_hex(body: &str) -> Option<Rgba>;
    /// CSS Color 4의 색 이름 148개(+`transparent`). 소문자 입력.
    pub fn named(name: &str) -> Option<Rgba>;
    /// `rgb()`/`rgba()`의 괄호 안 텍스트. 쉼표로 나눈 것과 공백으로 나눈 것.
    pub fn parse_rgb(raw_args: &str) -> Option<Rgba>;
    /// `hsl()`/`hsla()`의 괄호 안 텍스트. 쉼표로 나눈 것과 공백으로 나눈 것(`/ 알파`), `deg`·`grad`·`rad`·`turn`, `none`.
    pub fn parse_hsl(raw_args: &str) -> Option<Rgba>;
    /// 위 넷을 묶은 진입점: `"#f0f4f8"`, `"red"`, `"rgb(1, 2, 3)"`.
    pub fn parse_color(s: &str) -> Option<Rgba>;
}

pub mod model {
    /// 소스 순서의 규칙 목록. at-rule은 M1에서 버린다.
    #[derive(Debug)]
    pub struct Stylesheet { pub rules: Vec<Rule> }

    #[derive(Debug)]
    pub struct Rule {
        pub selectors: Vec<crate::selector::Selector>,
        pub declarations: Vec<Declaration>,
    }

    /// `name`은 소문자.
    #[derive(Debug)]
    pub struct Declaration { pub name: String, pub value: Value, pub important: bool }

    /// `raw`가 원문(양끝 공백·주석·`!important` 제거), `components`는 그 분류.
    #[derive(Debug)]
    pub struct Value { pub raw: String, pub components: Vec<Component> }

    #[derive(Debug, PartialEq)]
    pub enum Component {
        Keyword(String),
        Number(f32),
        /// `50%`는 `unit == "%"`. 단위는 소문자.
        Dimension { value: f32, unit: String },
        Color(Rgba),
        Function { name: String, raw_args: String },
        Comma,
        Str(String),
        Raw(String),
    }

    /// 미리 곱하지 않은(straight) RGBA.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Rgba { pub r: u8, pub g: u8, pub b: u8, pub a: u8 }
}

pub mod selector {
    #[derive(Debug)]
    pub struct Selector { pub parts: Vec<SelectorPart>, pub specificity: Specificity }

    /// 소스 순서로 Compound, Combinator, Compound, … (항상 Compound로 시작하고 끝난다).
    #[derive(Debug)]
    pub enum SelectorPart { Compound(Compound), Combinator(Combinator) }

    #[derive(Debug, PartialEq, Eq)]
    pub enum Combinator { Descendant, Child }

    #[derive(Debug)]
    pub struct Compound {
        pub tag: Option<String>,
        pub universal: bool,
        pub ids: Vec<String>,
        pub classes: Vec<String>,
    }

    /// (id 수, class 수, 타입 수). 사전식 비교.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Specificity { pub a: u32, pub b: u32, pub c: u32 }
}

pub use color::parse_color;
pub use model::{Component, Declaration, Rgba, Rule, Stylesheet, Value};
pub use selector::{Combinator, Compound, Selector, SelectorPart, Specificity};

/// CSS → `Stylesheet`. 실패하지 않는다: at-rule은 건너뛰고 잘못된 규칙·선언은 버린다.
pub fn parse_stylesheet(css: &str) -> Stylesheet;
```

### 3.4 `starfish_style`

`31d09d3:crates/style/src/*`의 타입 그대로다. `StyledTree`는 `HashMap<NodeId, _>` 대신 `Vec<Option<_>>`다. UA 시트는 HTML 표준 Rendering 절에서 가져온다. `display: block`인 요소는 표를 뺀 전부이고(`31d09d3`의 목록에 `menu dir dt hgroup listing plaintext xmp fieldset legend center details summary search`를 더했다. `<select>` 안에서만 뜻이 있는 `option`과 `optgroup`은 뺐다), 표준이 숨기는 `template datalist noembed noframes rp` 등은 `display: none`이다. 셀렉터가 속성을 모르는 동안 `<dialog>`는 `open`이 있어도 숨기고 닫힌 `<details>`는 내용을 보인다. 속성 셀렉터가 생기면 `dialog:not([open])`과 `details:not([open])`으로 바꾼다. 마진과 글자 크기는 em 값이다: `body { margin: 8px }`, `p { margin: 1em 0 }`, `h1 { margin: .67em 0; font-size: 2em; font-weight: bold }`, `h2 { .83em; 1.5em }`, `h3 { 1em; 1.17em }`, `h4 { 1.33em }`, `h5 { 1.67em; .83em }`, `h6 { 2.33em; .67em }`, `ul, ol, menu, dir { margin: 1em 0; padding-left: 40px }`. `em`은 그 요소 자신의 `font-size`에 대해 푼다(`font-size` 선언을 먼저 적용, `31d09d3:crates/style/src/cascade.rs`).

```rust
use starfish_css::{Selector, Stylesheet};
use starfish_dom::Document;

pub use starfish_css::Rgba;
pub use starfish_dom::NodeId;

/// `em`/`rem`은 계산 시점에 `Px`가 된다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length { Px(f32), Percent(f32), Auto }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display { Block, Inline, InlineBlock, None }

/// `Solid`만 그린다. `hidden`은 `None`, 나머지 선 종류는 `Solid`로 접는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderStyle { None, Solid }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign { Left, Right, Center, Justify }

/// `normal` 400, `bold` 700.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontWeight(pub u16);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeight { Normal, Number(f32), Px(f32) }

#[derive(Debug, Clone, PartialEq)]
pub struct ComputedStyle {
    pub display: Display,
    pub width: Length,
    pub height: Length,
    pub margin_top: Length,
    pub margin_right: Length,
    pub margin_bottom: Length,
    pub margin_left: Length,
    pub padding_top: Length,
    pub padding_right: Length,
    pub padding_bottom: Length,
    pub padding_left: Length,
    pub border_top_width: f32,
    pub border_right_width: f32,
    pub border_bottom_width: f32,
    pub border_left_width: f32,
    pub border_style: BorderStyle,
    pub border_color: Rgba,
    pub color: Rgba,
    pub background_color: Rgba,
    pub font_size: f32,
    pub font_weight: FontWeight,
    pub line_height: LineHeight,
    pub text_align: TextAlign,
    /// 상속이 목록을 복사하지 않도록 공유한다. `Rc`를 쓰는 곳은 여기뿐이다.
    pub font_family: Rc<Vec<String>>,
}

impl ComputedStyle {
    /// 모든 속성이 초기값인 스타일(`display: inline`, `font_size: 16.0`, 검정, 투명 배경 …).
    pub fn initial() -> ComputedStyle;
}

/// 요소마다 계산 스타일 하나. `NodeId::index()`로 색인하는 `Vec`이다(starfish-rs의 `HashMap`+`Rc` 대신).
#[derive(Debug, Default)]
pub struct StyledTree { styles: Vec<Option<ComputedStyle>> }

impl StyledTree {
    /// 스타일이 없는 노드(요소가 아님)면 panic.
    pub fn computed(&self, id: NodeId) -> &ComputedStyle;
    pub fn get(&self, id: NodeId) -> Option<&ComputedStyle>;
}

/// UA 시트 + `author_sheets`(주어진 순서)로 모든 요소를 cascade 한다. 실패하지 않는다.
pub fn style_tree(doc: &Document, author_sheets: &[Stylesheet]) -> StyledTree;

/// `element`(요소 노드)가 `selector`에 맞는가.
pub fn matches(doc: &Document, element: NodeId, selector: &Selector) -> bool;
```

매칭은 문서 순서로 내려가며 한다. 셀렉터의 compound마다 id, class, 태그 중 처음 있는 것으로 색인해 두고(`matching.rs`의 `Matcher`), 요소는 자기 id·class·태그에 걸린 compound만 검사한다. 왼쪽 compound가 부모나 조상에서 맞았는지는 부모의 표시에서 읽는다. 열린 요소마다 compound 하나에 2비트(이 요소에서 맞음, 조상에서 맞음)이고, 깊은 문서에서 요소마다 곱해지는 메모리는 이것뿐이어야 한다.

바로 앞 형제와 태그·id·class가 모두 같은 요소는 매칭과 cascade를 다시 하지 않고 그 형제의 스타일을 복사한다(`lib.rs`의 `style_tree`). **이 공유는 요소의 스타일이 부모와 태그·id·class만으로 정해지는 동안에만 옳다.** 속성 셀렉터, 형제 셀렉터(`+`, `~`), 구조 셀렉터(`:first-child`, `:nth-child()`, `:empty` 등)나 상태 셀렉터, `style=` 속성, `width=` 같은 표현 속성 중 하나라도 더하는 변경은 같은 커밋에서 그것을 비교 대상(`Subject`)에 넣거나 공유를 꺼야 한다. 색인은 이 조건과 무관하다.

### 3.5 `starfish_layout`

starfish-rs와 다른 점 셋. (1) `LayoutBox`가 자식을 직접 소유하는 재귀 구조체가 아니라 **`BoxTree` arena의 원소**이고 자식은 `Vec<BoxId>`다. 깊은 트리의 재귀 drop과 `&mut` 재귀 중 형제·자손 읽기를 없애고, 색인 불변식 하나로 증명할 수 있게 하려는 것이다(rattle §1.6, §1.8). (2) `&dyn TextMeasurer` 대신 제네릭 `M: TextMeasurer`. (3) `FontQuery`는 필드 셋뿐이다.

```rust
use starfish_dom::Document;
use starfish_style::{ComputedStyle, FontWeight, StyledTree};

pub use starfish_dom::NodeId;

// ---- dimensions.rs ----
/// 페이지 절대 좌표의 사각형(px).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub width: f32, pub height: f32 }

impl Rect {
    pub fn expanded_by(&self, edge: &EdgeSizes) -> Rect;
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EdgeSizes { pub top: f32, pub right: f32, pub bottom: f32, pub left: f32 }

/// `content`가 절대 좌표의 content 사각형. `margin`은 지정값을 푼 것(상쇄 결과가 아니다).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Dimensions { pub content: Rect, pub padding: EdgeSizes, pub border: EdgeSizes, pub margin: EdgeSizes }

impl Dimensions {
    pub fn padding_box(&self) -> Rect;
    pub fn border_box(&self) -> Rect;
    pub fn margin_box(&self) -> Rect;
}

// ---- measure.rs ----
/// 정수 픽셀 메트릭. `Normal` 줄 높이는 `ascent + descent + line_gap`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineMetrics { pub ascent: f32, pub descent: f32, pub line_gap: f32 }

impl LineMetrics {
    pub fn normal_line_height(&self) -> f32;
}

/// 면과 크기를 정하는 데 필요한 것. `family`는 M1에서 해석하지 않는다(면은 `weight`로만 고른다).
#[derive(Debug, Clone, Copy)]
pub struct FontQuery<'a> { pub family: &'a [String], pub weight: FontWeight, pub size: f32 }

impl<'a> FontQuery<'a> {
    pub fn of(style: &'a ComputedStyle) -> FontQuery<'a>;
}

/// 레이아웃이 텍스트 폭과 줄 메트릭을 묻는 창구. `dyn`으로 쓰지 않는다(제네릭 인자).
pub trait TextMeasurer {
    /// `text`(공백 없는 단어 하나, 또는 `" "`)의 advance 폭(px).
    fn measure(&self, text: &str, font: &FontQuery) -> f32;
    fn line_metrics(&self, font: &FontQuery) -> LineMetrics;
}

/// 테스트용: 글자당 `0.5 * size`, 메트릭은 `size`의 0.8 / 0.2 / 0.2.
pub struct DefaultMeasurer;

impl TextMeasurer for DefaultMeasurer {
    fn measure(&self, text: &str, font: &FontQuery) -> f32;
    fn line_metrics(&self, font: &FontQuery) -> LineMetrics;
}

// ---- boxtree.rs ----
/// `BoxTree` 안의 색인.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BoxId(u32);

impl BoxId {
    pub fn index(self) -> usize;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxKind {
    /// 블록 레벨 박스. 자식이 전부 블록이거나 전부 `LineBox`다.
    BlockContainer,
    /// `display: inline`/`inline-block` 요소. 레이아웃이 끝난 트리에는 남지 않는다(줄로 펼쳐짐).
    InlineBox,
    /// 인라인 자식 묶음을 감싸는 익명 블록.
    AnonymousBlock,
    /// 텍스트. 레이아웃 뒤에는 `LineBox`의 자식인 단어 조각 하나.
    TextRun,
    /// 인라인 레이아웃이 만든 한 줄.
    LineBox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxStyleRef {
    /// 스타일 있는 요소(`TextRun`은 부모 요소).
    Node(NodeId),
    /// 익명 박스·줄: 박스 모델 속성은 초기값, 글꼴·색은 이 요소의 것.
    Anonymous(NodeId),
}

impl BoxStyleRef {
    pub fn node(&self) -> NodeId;
}

#[derive(Debug, Clone)]
pub struct LayoutBox {
    pub kind: BoxKind,
    pub style: BoxStyleRef,
    /// `TextRun`일 때만 `Some`.
    pub text: Option<String>,
    pub dimensions: Dimensions,
    pub children: Vec<BoxId>,
    /// `LineBox`: 줄 위쪽에서 기준선까지. 그 밖에는 0.
    pub baseline: f32,
}

impl LayoutBox {
    pub fn new(kind: BoxKind, style: BoxStyleRef) -> LayoutBox;
    pub fn is_inline_level(&self) -> bool;
}

/// 박스 arena. 박스는 지워지지 않는다(인라인 레이아웃이 버린 박스는 도달 불가능한 채 남는다).
#[derive(Debug, Clone)]
pub struct BoxTree { boxes: Vec<LayoutBox>, root: BoxId }

impl BoxTree {
    pub fn root(&self) -> BoxId;
    pub fn len(&self) -> usize;
    pub fn get(&self, id: BoxId) -> &LayoutBox;
    pub fn get_mut(&mut self, id: BoxId) -> &mut LayoutBox;
    pub fn push(&mut self, b: LayoutBox) -> BoxId;
    /// 루트에서 도달 가능한 박스를 전위 순서로.
    pub fn preorder(&self) -> Vec<BoxId>;
    /// `style.node() == node`이고 `LineBox`가 아닌 첫 박스(전위 순서). 테스트용.
    pub fn box_for(&self, node: NodeId) -> Option<BoxId>;
    /// 페이지 높이: 루트 마진 박스의 `y + height`.
    pub fn page_height(&self) -> f32;
}

// ---- lib.rs ----
/// 박스 트리를 만들고 폭 `viewport_width`의 초기 컨테이닝 블록에 배치한다.
/// 루트 요소가 없으면 박스 하나(`Anonymous(doc.root())`, 크기 0)짜리 트리.
pub fn layout<M: TextMeasurer>(doc: &Document, styled: &StyledTree, viewport_width: f32, measurer: &M) -> BoxTree;

// ---- inline.rs (WP-LAYOUT-B가 맡는 파일. `layout_inline`이 두 패키지의 이음매다) ----

/// 사용 줄 높이(px).
pub fn used_line_height(style: &ComputedStyle, lm: &LineMetrics) -> f32;

/// `container`(content의 x, y, width가 정해진 블록)의 인라인 자식을 줄로 나눈다.
/// 끝나면 `container.children`은 `LineBox`들이고, 각 `LineBox`의 자식은 단어마다 하나인 `TextRun`이다.
/// 줄 높이의 합을 돌려준다.
pub(crate) fn layout_inline<M: TextMeasurer>(tree: &mut BoxTree, container: BoxId, styled: &StyledTree, m: &M) -> f32;
```

배치 규칙(구현자가 원본에서 읽어 옮길 것의 요약):

- **폭·위치·높이**: `31d09d3:crates/layout/src/block.rs` 그대로(content-box, `box-sizing` 없음).
- **마진 상쇄**: 오늘 `crates/layout/src/margins.rs`의 `Strut`(양수 최대 + 음수 최소)와 `leading`(위쪽에서 만나는 마진을 박스 트리에서 미리 읽음), 오늘 `block.rs:1020-1030, 1100-1130, 1168-1190`의 적용 순서. float·clear·`independent`의 갈래는 M1에 없으므로 뺀다. 상쇄를 끊는 것은 테두리, 패딩, 줄 상자, 지정된 높이다. **루트 박스는 자식과 상쇄하지 않는다**(자식의 마진이 루트의 content 높이에 들어간다). `Dimensions.margin`은 지정값이고 상쇄 결과는 `content.y`에만 나타난다.
- **인라인**: `31d09d3:crates/layout/src/inline.rs`의 단어 수집(`collect_words`)과 탐욕적 줄 나누기. 여기에 오늘 것 셋을 더한다. 줄 높이 `Normal` = `lm.normal_line_height()`(오늘 `inline.rs:27-33`), 맞는지 판정은 `cursor + space + word <= avail + 1.0 / 64.0`(오늘 `FITS`), 기준선은 `above = lm.ascent + floor((line_height - lm.ascent - lm.descent) / 2)`(오늘 `above_baseline`). 줄의 높이는 그 줄 조각들의 `[baseline - above, baseline + line_height - above]` 범위를 합친 것이고, `TextRun.dimensions.content`는 `{ x, y: 줄 위 + baseline - ascent, width: 측정 폭, height: ascent + descent }`다. 단어마다 `measure`를 한 번 부르고 공백은 `measure(" ", ..)`로 잰다 **(추정: shaping이 단어 단위이고 공백을 건너는 커닝이 없다, rs §3.2)**.
- **데모의 기대값**(rs §4.3의 손 계산, 골든의 픽셀과 맞음): `h1` 테두리 상자 y = 18.76, 줄 높이 33; `.card` 테두리 상자 x = 16, y = 70.52, 폭 492.8, 높이 118; `page_height()` = 239.52.

### 3.6 `starfish_png`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    /// 폭이나 높이가 0.
    EmptyImage,
    /// `rgba.len() != width * height * 4` (곱이 넘치는 경우 포함).
    SizeMismatch,
}

/// 8비트 RGBA(미리 곱하지 않은 값, 행 우선) → PNG 파일 바이트.
/// 색 유형 6, 비트 깊이 8, 인터레이스 없음, 행마다 필터 0, zlib stored 블록(압축 없음).
/// 같은 입력에는 항상 같은 바이트를 낸다.
pub fn encode_rgba8(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, EncodeError>;

/// PNG 청크용 CRC-32 (IEEE 802.3, 반사, 초기값·최종 XOR 0xFFFF_FFFF).
pub fn crc32(bytes: &[u8]) -> u32;

/// zlib용 Adler-32.
pub fn adler32(bytes: &[u8]) -> u32;
```

파일 바이트는 참조 구현과 다르다(압축하지 않으므로 800×240이 약 770 KB). 비교는 언제나 디코드한 픽셀로 한다.

### 3.7 `starfish_raster`

색 인자는 `[r, g, b, a]`(straight)다. `Rgba`를 쓰지 않는 것은 css에 의존하지 않기 위해서다. 합성 식은 `31d09d3:crates/paint/src/raster.rs`의 `src_over_pixel`(오늘 `raster.rs:4201-4241`과 같음), 사각형의 변 규칙은 오늘 `raster.rs:1116-1140`이다. `src_over_pixel`은 글리프에만 쓴다. 반투명 **사각형**은 tiny-skia 0.11.4와 다르다고 측정됐으므로(무작위 20만 건) `fill_rect`는 차이가 0인 식을 쓴다: `s = (c*a + 127)/255`(알파는 `s = a`), `dst = s + (dst*(255-a) + 255)/256`.

```rust
/// 미리 곱한(premultiplied) RGBA8 픽셀 버퍼, 행 우선. `data.len() == width * height * 4`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixmap { width: u32, height: u32, data: Vec<u8> }

impl Pixmap {
    /// 투명 검정으로 채운 버퍼. 폭·높이가 0이거나 `width * height * 4`가 `usize`를 넘으면 `None`.
    pub fn new(width: u32, height: u32) -> Option<Pixmap>;
    pub fn width(&self) -> u32;
    pub fn height(&self) -> u32;
    pub fn data(&self) -> &[u8];
    pub fn data_mut(&mut self) -> &mut [u8];
    /// `(x, y)`의 미리 곱한 `[r, g, b, a]`. 범위 밖이면 `None`.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]>;

    /// 전체를 `color`(straight `[r, g, b, a]`)로 덮어쓴다.
    pub fn fill(&mut self, color: [u8; 4]);

    /// 안티에일리어싱 없는 사각형 src-over. `w <= 0 || h <= 0`이면 아무것도 안 한다.
    /// 변: `l = round(x)`, `t = round(y)`, `r = max(round(x + w), l + 1)`, `b = max(round(y + h), t + 1)`,
    /// 그 뒤 버퍼 범위로 자른다. NaN·무한대는 아무것도 그리지 않는다.
    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [u8; 4]);

    /// 8비트 coverage 마스크(`cov_width * cov_height`, 행 우선)를 `(gx, gy)`에 `color`로 src-over.
    /// 픽셀마다 `a = cov * color.a / 255`(정수 나눗셈), 버퍼 밖은 자른다.
    /// `coverage.len() < cov_width * cov_height`이면 아무것도 안 한다.
    pub fn blit_coverage(&mut self, coverage: &[u8], cov_width: usize, cov_height: usize, gx: i32, gy: i32, color: [u8; 4]);

    /// PNG용: 미리 곱한 값을 되돌린 straight RGBA8 사본(`a == 255`와 `a == 0`은 그대로).
    pub fn to_straight_rgba(&self) -> Vec<u8>;
}
```

### 3.8 `starfish_ttf`

```rust
/// 글꼴 단위(font unit), y는 위쪽이 +.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSeg {
    MoveTo { x: f32, y: f32 },
    LineTo { x: f32, y: f32 },
    QuadTo { x1: f32, y1: f32, x: f32, y: f32 },
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceError {
    /// sfnt 머리말이 TrueType(0x00010000 / `true`)이 아님.
    BadMagic,
    /// 표 디렉터리나 필수 표가 파일 범위를 벗어남.
    Truncated,
    /// 필수 표(`head`, `hhea`, `maxp`, `hmtx`, `cmap`, `loca`, `glyf`)가 없음.
    MissingTable([u8; 4]),
    /// 필수 표의 값이 쓸 수 없음(예: `unitsPerEm == 0`, 지원하는 `cmap` 하위 표 없음).
    BadTable([u8; 4]),
}

/// TrueType(`glyf`) 글꼴 한 면. 파일 바이트를 소유한다(수명 인자 없음).
/// `parse`가 성공한 뒤의 모든 메서드는 깨진 데이터에도 panic 하지 않는다.
pub struct Face { data: Vec<u8> }

impl Face {
    pub fn parse(data: Vec<u8>) -> Result<Face, FaceError>;
    pub fn units_per_em(&self) -> u16;
    /// `hhea`의 값(글꼴 단위). `descender`는 음수.
    pub fn ascender(&self) -> i16;
    pub fn descender(&self) -> i16;
    pub fn line_gap(&self) -> i16;
    pub fn number_of_glyphs(&self) -> u16;
    /// `cmap` format 12(있으면 우선) 또는 4. 없는 글자와 글리프 0은 `None`.
    pub fn glyph_index(&self, c: char) -> Option<u16>;
    /// `hmtx`의 advance(글꼴 단위). `glyph_id >= number_of_glyphs()`면 `None`.
    pub fn glyph_hor_advance(&self, glyph_id: u16) -> Option<u16>;
    /// 윤곽. 윤곽이 없는 글리프(공백)나 깨진 데이터는 `None`.
    /// 세그먼트 열은 `ttf-parser` 0.25의 `Face::outline_glyph`가 `OutlineBuilder`에 부르는 것과 같다
    /// (합성 글리프는 변환을 적용해 펼친다, 깊이 한도 32).
    pub fn outline_glyph(&self, glyph_id: u16) -> Option<Vec<PathSeg>>;
    /// 표의 원시 바이트(`b"GSUB"`, `b"GPOS"` …).
    pub fn table(&self, tag: [u8; 4]) -> Option<&[u8]>;
}
```

`ttf-parser`는 OS/2의 USE_TYPO_METRICS 비트가 서 있으면 `hhea` 대신 typo 값을 쓴다. DejaVu Sans에서 `hhea` 값(1901 / −483 / 0)이 참조와 같은 줄 메트릭을 낸다는 것은 손 계산으로만 맞춰 본 것이다 **(추정 — `tests/vectors/metrics.txt`로 확인)**. CFF, 가변 글꼴, 힌팅, `kern` 표, `OS/2`는 읽지 않는다.

### 3.9 `starfish_glyph`

오늘 `crates/paint/src/glyph.rs`를 그대로 옮긴다. 그 파일의 `OutlineBuilder` 구현이 `Outline`의 공개 메서드가 되고, `rasterize`는 `Face` 대신 다 모은 `Outline`을 받는다. 연산 순서가 결과의 일부다(rs §7-2): 평탄화 기준 `FLATTEN_PX = 40`, `FLATTEN_ERROR = 3`, 수직선 먼저 누적, 네 칸씩 합산, `(v * 255.9).abs() as u8`, `-0.0`을 구별하는 `fract`, 1 ulp를 빼는 `from_bits(to_bits().wrapping_sub(n))`. 식을 "정리"하지 않는다. 3차 곡선(`curve_to`)은 옮기지 않는다(CFF 없음).

```rust
/// 글리프 하나의 8비트 coverage 마스크와 펜 원점(기준선) 기준 위치.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphBitmap {
    pub width: usize,
    pub height: usize,
    /// 마스크 왼쪽 변의 x (오른쪽이 +).
    pub left: i32,
    /// 기준선에서 마스크 위쪽 변까지(위쪽이 +).
    pub top: i32,
    /// px 단위 advance: `px / units_per_em * advance_units`.
    pub advance: f32,
    /// `width * height`개, 행 우선.
    pub coverage: Vec<u8>,
}

/// 글꼴 단위의 윤곽을 선분으로 모은다(곡선은 평탄화). 내부는 비공개.
pub struct Outline { units_per_em: f32 }

impl Outline {
    pub fn new(units_per_em: u16) -> Outline;
    pub fn move_to(&mut self, x: f32, y: f32);
    pub fn line_to(&mut self, x: f32, y: f32);
    pub fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32);
    pub fn close(&mut self);
}

/// `outline`을 em당 `px` 픽셀로 래스터한다. `px <= 0`이거나 선분이 없으면 빈 마스크
/// (`width == 0`; 이때도 `advance`는 채운다 — 단 `px <= 0`이면 0).
/// 결과는 starfish-rs `crates/paint/src/glyph.rs`(= fontdue 0.9.3)와 바이트 단위로 같아야 한다.
pub fn rasterize(outline: Outline, px: f32, advance_units: u16) -> GlyphBitmap;
```

### 3.10 `starfish_otl`

```rust
/// `cluster`는 원문에서 그 글리프가 시작하는 바이트 오프셋.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphInfo { pub glyph_id: u16, pub cluster: u32 }

/// 글꼴 단위. `x_offset`은 오른쪽이 +, `y_offset`은 위쪽이 +.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GlyphPosition { pub x_advance: i32, pub x_offset: i32, pub y_offset: i32 }

/// GSUB 치환을 제자리에서 적용한다. M1: 스크립트 `latn`(없으면 `DFLT`)의 기본 LangSys,
/// 기능 `liga`, LookupType 4(합자)와 7(Extension → 4). 합자의 `cluster`는 첫 구성 글리프의 것.
/// 깨졌거나 지원하지 않는 표는 건너뛴다(panic 하지 않는다).
pub fn substitute(gsub: &[u8], glyphs: &mut Vec<GlyphInfo>);

/// GPOS 위치 조정을 `positions`에 더한다(`positions.len() == glyphs.len()`, 호출 전에 `hmtx` advance로 채워 둔다).
/// M1: `latn`/`DFLT` 기본 LangSys, 기능 `kern`, LookupType 2(쌍 조정 format 1·2)와 9(Extension → 2).
/// 길이가 다르거나 표가 깨졌으면 아무것도 하지 않는다.
pub fn position(gpos: &[u8], glyphs: &[GlyphInfo], positions: &mut [GlyphPosition]);
```

- `substitute` 뒤에 호출자가 글리프마다 `hmtx` advance를 다시 읽어 `positions`를 채우고 `position`을 부른다.
- lookup은 기능이 가리키는 것들을 **lookup 색인 순서로** 적용한다. 쌍 조정에서 두 번째 글리프의 값 형식이 0이 아니면 다음 쌍은 그 뒤 글리프에서 시작하고, 0이면 두 번째 글리프가 다음 쌍의 첫 글리프가 된다.
- **(추정, rs §3.2)** DejaVu Sans의 `ccmp` lookup은 ASCII 텍스트에서 발동하지 않는다. rustybuzz는 GPOS에 `kern`이 있으면 `kern` 표를 쓰지 않는다. `clig`·`calt`·`rlig`·`locl`·`mark`·`mkmk`도 ASCII에서는 결과를 바꾸지 않는다. 이 가정 전체를 `tests/vectors/shape-regular.txt`의 전수 쌍 시험(§6.2)이 확인한다. 틀리면 그 lookup 유형을 여기에 더한다.

### 3.11 `starfish_font`

```rust
pub use starfish_glyph::GlyphBitmap;
pub use starfish_ttf::FaceError;

/// 기본 Regular 면. starfish-rs가 내장한 파일과 md5가 같다(`6d5eb3d5b2ed190cab2be8a39e8877a5`).
pub const DEFAULT_REGULAR_PATH: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
pub const DEFAULT_BOLD_PATH: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceId { Regular, Bold }

/// px 단위. `x_advance`에는 커닝이 들어 있다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapedGlyph {
    pub face: FaceId,
    pub glyph_id: u16,
    pub x_advance: f32,
    pub x_offset: f32,
    pub y_offset: f32,
    pub cluster: usize,
}

/// 정수 픽셀로 반올림한 줄 메트릭. 둘 다 양수.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics { pub ascent: f32, pub descent: f32, pub line_gap: f32 }

/// 면 둘(Regular, 선택적 Bold). 캐시도 내부 가변성도 없다.
pub struct FontDb { regular: starfish_ttf::Face, bold: Option<starfish_ttf::Face> }

impl FontDb {
    /// 파일 입출력은 호출자가 한다(`starfish_engine::load_fonts`).
    pub fn from_bytes(regular: Vec<u8>, bold: Option<Vec<u8>>) -> Result<FontDb, FaceError>;
    /// `weight >= 600`이고 Bold 면이 있으면 `Bold`, 아니면 `Regular`.
    pub fn face_for(&self, weight: u16) -> FaceId;
    /// `text` 전체를 LTR 한 런으로 shaping 한다: cmap(없는 글자는 글리프 0) → GSUB → hmtx → GPOS.
    /// `scale = size / units_per_em as f32`, `x_advance = units as f32 * scale` (이 순서로 계산).
    pub fn shape(&self, text: &str, weight: u16, size: f32) -> Vec<ShapedGlyph>;
    /// `shape(..)`의 `x_advance`를 앞에서부터 차례로 더한 값(`0.0`에서 시작).
    pub fn advance_width(&self, text: &str, weight: u16, size: f32) -> f32;
    /// `ascent = round(ascender * scale)`, `descent = round(-descender * scale)`, `line_gap = max(round(line_gap * scale), 0)`.
    pub fn line_metrics(&self, weight: u16, size: f32) -> FontMetrics;
    /// 윤곽을 감싸는 상자 `[left, bottom, right, top]`(펜 기준 px, y는 위쪽이 +, 곡선의 제어점 포함). 윤곽이 없으면 `None`. 페인트가 페이지 밖 글리프를 래스터 전에 거르는 데 쓴다.
    pub fn glyph_box(&self, face: FaceId, glyph_id: u16, size: f32) -> Option<[f32; 4]>;
    pub fn rasterize_indexed_glyph(&self, face: FaceId, glyph_id: u16, size: f32) -> GlyphBitmap;
}
```

오늘 `crates/paint/src/font.rs:909-1034, 1050-1058`의 식을 따른다. `FontDb`는 캐시가 없으므로 `&self`만으로 충분하다. 글리프 하나를 그릴 때마다 윤곽을 다시 읽고 래스터 한다(데모는 글자 약 130개).

### 3.12 `starfish_paint`

```rust
use starfish_dom::Document;
use starfish_layout::{BoxTree, FontQuery, LineMetrics, Rect, TextMeasurer};
use starfish_style::{FontWeight, Rgba, StyledTree};

pub use starfish_font::{FontDb, GlyphBitmap};
pub use starfish_raster::Pixmap;

/// 페이지 좌표의 그리기 명령. 좌표는 f32 그대로이고 반올림은 래스터가 한다. 색은 straight RGBA.
#[derive(Debug, Clone, PartialEq)]
pub enum PaintCmd {
    FillRect { rect: Rect, color: Rgba },
    /// `origin`은 content 영역의 왼쪽 위. 기준선은 `origin.1 + ascent`.
    GlyphRun { origin: (f32, f32), text: String, font_size: f32, weight: FontWeight, color: Rgba, ascent: f32 },
}

/// `FontDb`를 레이아웃의 `TextMeasurer`로: 레이아웃이 재는 폭 == 페인트가 걷는 펜.
pub struct FontMeasurer<'a>(pub &'a FontDb);

impl TextMeasurer for FontMeasurer<'_> {
    fn measure(&self, text: &str, font: &FontQuery) -> f32;
    fn line_metrics(&self, font: &FontQuery) -> LineMetrics;
}

/// 전위 순서로 모든 박스의 배경 → 테두리(4변), 그 뒤에 전위 순서로 모든 텍스트(CSS 2 부록 E). 맨 앞에 캔버스 배경
/// (`canvas` = 픽셀 버퍼의 (폭, 높이)).
pub fn build_display_list(tree: &BoxTree, doc: &Document, styled: &StyledTree, fonts: &FontDb, canvas: (f32, f32)) -> Vec<PaintCmd>;

/// 흰색 `width × height` 버퍼에 명령을 순서대로 그린다. 버퍼를 만들 수 없으면 1×1.
pub fn rasterize(cmds: &[PaintCmd], width: u32, height: u32, fonts: &FontDb) -> Pixmap;

/// `build_display_list` + `rasterize`.
pub fn paint(tree: &BoxTree, doc: &Document, styled: &StyledTree, fonts: &FontDb, width: u32, height: u32) -> Pixmap;
```

- **캔버스 배경**(CSS Backgrounds 3 §2.11.2, 오늘 `display.rs:668-716`): 루트 요소의 배경색이 투명이 아니면 그 색, 아니면 루트가 `html`일 때 `body`의 배경색으로 `FillRect { rect: (0, 0, canvas.0, canvas.1) }`를 맨 먼저 낸다. 배경을 넘겨준 요소의 박스는 자기 배경을 다시 칠하지 않는다.
- **배경**은 테두리 상자에 칠한다. **테두리**(오늘 `display.rs:5757-5781`): 테두리 상자의 네 변을 먼저 `round()` 한 뒤(음수의 .5는 0 쪽으로: -0.5 → 0. Chrome과 같고 오늘 starfish-rs와 다르다) 위·아래·왼쪽·오른쪽 순서로 `FillRect` 넷(폭 0인 변과 투명한 색은 생략).
- **텍스트**: `TextRun`마다 `GlyphRun` 하나. `origin`은 content 사각형의 `(x, y)`, `ascent`는 `fonts.line_metrics(..).ascent`.
- **글리프 런 그리기**(오늘 `raster.rs:2638-2686`): `baseline = origin.1 + ascent`, `pen_x = origin.0`에서 시작해 `fonts.shape(text, weight, size)`의 글리프마다 `gx = (pen_x + x_offset + left as f32).round() as i32`, `gy = (baseline - y_offset - top as f32).round() as i32`에 `blit_coverage`, 그 뒤 `pen_x += x_advance`. 여기의 `round()`도 음수의 .5를 0 쪽으로 보낸다.

### 3.13 `starfish_engine`

```rust
use starfish_dom::Document;

pub use starfish_font::FontDb;
pub use starfish_raster::Pixmap;

/// 픽셀 버퍼 한 변의 상한.
pub const MAX_DIMENSION: u32 = 20_000;

/// 글꼴 파일을 읽어 `FontDb`를 만든다. `bold`가 `None`이거나 읽지 못하면 Regular만 쓴다.
/// Regular를 읽지 못하거나 파싱하지 못하면 사람이 읽을 메시지를 `Err`로.
pub fn load_fonts(regular: &str, bold: Option<&str>) -> Result<FontDb, String>;

/// 각 `<style>` 요소의 텍스트를 문서 순서로. 잇지 않고 하나씩 시트로 읽는다: 닫지 않은 주석이나 블록은 그 요소에서 끝난다.
pub fn extract_css(doc: &Document) -> Vec<String>;

/// HTML → 픽셀. `css`가 있으면 문서의 `<style>` 뒤에 오는 저자 시트로 더한다.
/// 버퍼 크기는 `clamp(round(viewport_width)) × clamp(round(page_height))`, 각 1 이상 `MAX_DIMENSION` 이하.
/// 실패하지 않는다.
pub fn render(html: &str, css: Option<&str>, viewport_width: f32, fonts: &FontDb) -> Pixmap;

/// `Pixmap` → PNG 파일 바이트.
pub fn encode_png(pixmap: &Pixmap) -> Vec<u8>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DumpStage { Dom, Style, Layout, Display }

/// 파이프라인의 중간 결과를 결정적인 텍스트로(한 줄에 항목 하나, `f32`는 `to_bits()`의 16진 8자리).
/// 같은 소스의 rustc 빌드와 Rattle 빌드를 `diff`로 비교하는 데 쓴다.
pub fn dump(stage: DumpStage, html: &str, css: Option<&str>, viewport_width: f32, fonts: &FontDb) -> String;
```

`dump`의 `Display` 단계 형식은 부록 D의 `F`/`T` 줄과 같다(참조 벡터와 바로 `diff` 하려는 것). 나머지 단계의 형식은 구현자 재량이되 `Dom`은 `Document::serialize`를 쓴다.

### 3.14 `starfish_cli`

```
starfish render <input.html> -o <out.png> [--width N] [--font PATH] [--font-bold PATH]
starfish dump <dom|style|layout|display> <input.html> [--width N] [--font PATH] [--font-bold PATH]
```

- `--width` 기본 800. `--font` 기본 `starfish_font::DEFAULT_REGULAR_PATH`, `--font-bold` 기본 `DEFAULT_BOLD_PATH`(없으면 Regular만).
- `render`는 성공하면 stdout에 `wrote <out.png> (<W>x<H>)` 한 줄을 찍고 종료 코드 0. `dump`는 결과를 stdout에 찍는다.
- 인자 오류, 읽기·쓰기 실패, 글꼴 오류는 stderr에 `starfish: <메시지>`를 찍고 종료 코드 1. 출력 디렉터리는 만들지 않는다.
- 소스는 `31d09d3:crates/cli/src/main.rs`의 구조 그대로다(`fn main() -> ExitCode`, `run(args) -> Result<(), String>`).

## 4. 작업 패키지

### 4.1 진행 규칙

1. **P0**(오케스트레이터, 5분): 부록 A의 루트 파일을 통합 브랜치에 커밋한다. 그 뒤로 루트 파일은 아무도 고치지 않는다.
2. 패키지마다 통합 브랜치에서 `wp/<id>`를 따서 자기 소유 파일만 고친다.
3. **스켈레톤 먼저.** 크레이트 주인은 첫 15분 안에 §3의 블록을 그대로 옮기고 본문을 `todo!()`로 채운 크레이트를 `cargo check -p <크레이트>`와 `tool/rattle.sh`의 그 크레이트 컴파일이 둘 다 통과하는 상태로 내놓는다(§3의 시그니처를 진짜 컴파일러에 처음 넣어 보는 자리다). 오케스트레이터가 바로 병합한다. 그 크레이트에 의존하는 패키지는 이때부터 시작할 수 있다. 표의 **I**(인터페이스만)는 스켈레톤만 있으면 컴파일된다는 뜻이고, **X**(구현 필요)는 그 패키지의 구현이 병합되어야 내 테스트가 통과한다는 뜻이다.
4. 스켈레톤 병합을 운영하기 번거로우면 "스켈레톤 병합"을 "구현 병합"으로 읽으면 된다. 표와 순서는 그대로이고 임계 경로만 길어진다.
5. **공통 완료 기준**: (a) `cargo test -p <크레이트>` 통과, (b) `tool/rattle.sh`로 그 크레이트가 `--unproved` 컴파일됨(오류 0), (c) `toolchain.md`가 Bazel 없는 테스트 실행이 된다고 적었으면 `tool/rattle.sh`로 그 크레이트의 `#[test]`도 통과, (d) `tool/check-dialect.sh` 출력 없음, (e) `pub` 항목이 §3과 같음, §2.3 체크리스트 확인, 파일 첫 줄의 출처 표기. 표의 "추가 기준"은 여기에 더하는 것이다.
6. **rustc는 받는데 Rattle이 거부하면** 자기 크레이트의 코드를 고친다(같은 뜻의 더 평범한 식으로). `refs/rattle`은 고치지 않는다. 고친 이유를 그 줄에 한 줄 주석으로 남기고(`// rattle: <무엇을 거부했나>`) 도구 체인 에이전트에게 알려 `toolchain.md`에 쌓는다. **둘 다 받는데 결과가 다르면**(테스트나 `dump`의 차이) 그것은 §2.3의 "조용히 다른 것이 잡히는 곳"이다. 원인을 찾아 §2.3에 한 줄 더한다.
7. `tests/vectors/`가 필요한 시험은 크레이트의 `tests/vectors.rs`(통합 테스트 파일)에 둔다. 벡터가 오기 전의 1단계 기준은 `cargo test -p <크레이트> --lib`, 온 뒤의 2단계 기준은 `cargo test -p <크레이트>` 전체다. 벡터 파일이 없으면 그 시험은 건너뛰지 말고 실패한다.

### 4.2 패키지

줄 수는 코드 + 테스트의 추정이다. "가져올 테스트"의 수는 해당 파일의 `#[test]` 개수다.

| ID | 소유 파일 | 옮길 원본 | 의존 | 줄 | 가져올 테스트 | 추가 기준 |
|---|---|---|---|---:|---|---|
| **P0** | `Cargo.toml`, `.gitignore`, `LICENSE`, `NOTICE` | 부록 A | – | 40 | – | – |
| **WP-TOOL** | `tool/{pngdiff.py, check-dialect.sh, ref-setup.sh, refdump.rs, diff-builds.sh}`, `docs/examples/demo.html`, `tests/golden/demo.png`, `tests/fixtures/**` (`tool/rattle.sh`는 건드리지 않는다) | 오늘 `docs/examples/demo.html`, `tests/golden/demo.png`; `31d09d3:crates/paint/tests/fixtures/{demo,page}.html`; 스크립트는 §6과 부록 B, D | – | 500 | – | `pngdiff.py`가 골든 자신과는 exit 0, 한 픽셀 바꾼 사본과는 exit 1, 크기 다른 파일과는 exit 2. `md5sum tests/golden/demo.png` = `6e5a3306…`. `bash -n tool/*.sh` |
| **WP-DOM** | `crates/dom/**` | `31d09d3:crates/dom/src/lib.rs`(258) | – | 350 | 같은 파일 5개 | `serialize` 출력이 원본과 글자 단위로 같음(html 테스트가 기댄다) |
| **WP-CSS-A** | `crates/css/{Cargo.toml, src/lib.rs, src/model.rs, src/selector.rs, src/parser.rs}` (스켈레톤에 `tokenizer.rs`, `color.rs`의 틀 포함) | `31d09d3:crates/css/src/{lib,model,selector,parser}.rs`(25 + 65 + 200 + 493) | X: WP-CSS-B | 800 + 400 | `31d09d3:crates/css/src/lib.rs` 35개 | 새 테스트: `margin: .67em 0`이 `Dimension { 0.67, "em" }`, `Number(0.0)`; 데모의 `<style>` 전체가 규칙 5개 |
| **WP-CSS-B** | `crates/css/src/{tokenizer.rs, color.rs}` | `31d09d3:crates/css/src/{tokenizer,color}.rs`(312 + 93) | I: WP-CSS-A 스켈레톤 | 420 + 230 | `31d09d3` `tokenizer.rs` 11개; 오늘 `crates/css/src/color.rs`의 33개 중 hex·`rgb()`·기본 이름만 쓰는 것 | 임의 바이트열(잘린 문자열, 닫히지 않은 주석)에서 `next_token`이 끝난다 |
| **WP-HTML** | `crates/html/**` | `31d09d3:crates/html/src/{tokenizer,tree_builder,lib}.rs`(378 + 386 + 11); 오늘 `tokenizer.rs`의 `TokenizerMode`와 `scan_rawtext`(`:33-50, 85-95, 185-205, 477-530`) | X: WP-DOM | 850 + 450 | `31d09d3` `tokenizer.rs` 11개, `lib.rs` 15개; 오늘 `tokenizer.rs`의 `rawtext_*`·`rcdata_*`·`self_closing_script_stays_data_mode` 9개 | 새 테스트: 600겹 중첩 입력에서 panic 없고 깊이 ≤ 512; 데모의 `<style>` 텍스트가 원문과 같음 |
| **WP-PNG** | `crates/png/**` | 없음(PNG 사양, RFC 1950·1951) | – | 280 + 120 | 새로: `crc32(b"123456789") == 0xCBF43926`, `adler32(b"Wikipedia") == 0x11E60398`, 65,535바이트를 넘는 데이터가 stored 블록 여럿으로, 오류 2종, 청크 구조(길이·이름·CRC) 다시 읽기 | 병합 뒤 검증자가 `pngdiff.py`로 인코드 결과를 원본 픽셀과 대조 |
| **WP-RASTER** | `crates/raster/**` | `31d09d3:crates/paint/src/raster.rs`의 `blit_coverage`, `src_over_pixel`; 오늘 `raster.rs:1116-1140` | – | 200 + 120 | `31d09d3` `raster.rs` 3개(버퍼를 보는 부분) | 새 테스트: 변 반올림(70.52 → 71, 0.5 → 1), 최소 1픽셀, 음수 좌표와 버퍼 밖 자르기, NaN, 빈 마스크 |
| **WP-TTF** | `crates/ttf/**` | 없음(OpenType 사양). 윤곽 순서는 `ttf-parser-0.25.1/src/tables/glyf.rs` | – | 800 + 250 | 새로: 손으로 만든 최소 글꼴 바이트, DejaVuSans.ttf의 상수(upem 2048, 1901 / −483 / 0); 2단계: `face-regular.txt` 전부 | 길이 0~64의 임의 바이트와 임의 위치에서 자른 DejaVuSans.ttf에서 `parse`와 모든 메서드가 panic 없음 |
| **WP-GLYPH** | `crates/glyph/**` | 오늘 `crates/paint/src/glyph.rs`(297) | – | 300 + 150 | 원본 2개는 fontdue 비교라 못 가져온다 → 새로: 축에 맞춘 사각형(손 계산), 빈 윤곽, `px <= 0`; 2단계: `face-regular.txt`의 `O` 줄을 넣어 `glyph-regular.txt`와 바이트 일치 | – |
| **WP-OTL** | `crates/otl/**` | 없음(OpenType 사양의 공통 표, GSUB, GPOS). 적용 순서는 `rustybuzz-0.20.1` | – | 700 + 250 | 새로: 손으로 만든 GSUB(합자 하나), GPOS(쌍 format 1, 2), Extension; 2단계: DejaVuSans.ttf의 표 + `face-regular.txt`의 `C`·`A` 줄로 `shape-regular.txt`의 `P` 줄 전수 재현 | 임의 바이트에서 panic 없음 |
| **WP-FONT** | `crates/font/**` | 오늘 `crates/paint/src/font.rs:909-1034, 1050-1058`; 구조는 `31d09d3:crates/paint/src/font.rs` | X: WP-TTF, WP-GLYPH, WP-OTL | 250 + 150 | `31d09d3` `font.rs` 7개(값은 오늘 식으로); 새로: 16px → 15 / 4 / 0, 28px → 26 / 7 / 0; 2단계: `metrics.txt`, `shape-regular.txt`의 `S` 줄, `glyph-regular.txt` | WP-OTL이 늦으면 `substitute`·`position`이 아무것도 안 하는 상태로도 M1a에는 충분하다 |
| **WP-STYLE** | `crates/style/**` | `31d09d3:crates/style/src/{computed,properties,cascade,matching,ua,lib}.rs`(910); UA 값은 §3.4 | X: WP-DOM, WP-CSS-A/B; 테스트 X: WP-HTML | 950 + 520 | `31d09d3` `lib.rs` 37개, `cascade.rs` 1개(UA px 기대값은 em 값으로 다시 계산) | 새 테스트: 데모에서 `h1.margin_top == Px(0.67 * 28.0)`, `body.margin_top == Px(16.0)`, `.tag.color == #2e8b57` |
| **WP-LAYOUT-A** | `crates/layout/{Cargo.toml, src/lib.rs, src/dimensions.rs, src/measure.rs, src/boxtree.rs, src/block.rs, src/margins.rs}` (스켈레톤에 `inline.rs`의 틀 포함) | `31d09d3:crates/layout/src/{dimensions,measure,boxtree,block,lib}.rs`; 오늘 `margins.rs`와 §3.5에 적은 `block.rs` 구간, `lib.rs:131-137` | I: WP-STYLE; 테스트 X: WP-STYLE, WP-HTML, WP-CSS, WP-LAYOUT-B | 750 + 400 | `31d09d3` `dimensions.rs` 1, `measure.rs` 2, `boxtree.rs` 1, `lib.rs` 27개 중 블록 배치를 보는 것(마진 상쇄로 바뀌는 기대값은 다시 계산); 오늘 `margins.rs` 3개와 `lib.rs`의 `stacking_collapses_margins` | 새 테스트: 줄 메트릭이 16px → 15 / 4 / 0, 28px → 26 / 7 / 0인 고정 측정기로 데모를 배치하면 §3.5의 기대값(오차 1e-3) |
| **WP-LAYOUT-B** | `crates/layout/src/inline.rs`, `crates/layout/tests/inline.rs` | `31d09d3:crates/layout/src/inline.rs`(181); 오늘 `inline.rs:27-33, 568, 3561-3565`와 `Aligner::line`(`:3690` 이하)의 기준선 정렬 부분 | I: WP-LAYOUT-A 스켈레톤; 테스트 X: WP-LAYOUT-A, WP-STYLE, WP-HTML, WP-CSS | 300 + 250 | `31d09d3` `lib.rs` 27개 중 줄 나누기·`text-align`·공백을 보는 것(`tests/inline.rs`로) | 새 테스트: `avail + 1/64` 경계, 글꼴 크기가 섞인 줄의 높이와 기준선 |
| **WP-PAINT** | `crates/paint/**` | `31d09d3:crates/paint/src/{display,raster,lib}.rs`; 오늘 `display.rs:668-716, 5757-5781`, `raster.rs:2638-2686` | I: WP-FONT, WP-RASTER, WP-LAYOUT-A; 테스트 X: 그 셋 + WP-LAYOUT-B, WP-STYLE, WP-HTML, WP-CSS | 450 + 250 | `31d09d3` `display.rs` 4개, `raster.rs` 3개(글리프를 보는 부분), `lib.rs` 9개 중 페인트를 보는 것 | 새 테스트: 캔버스 배경이 첫 명령이고 `body` 배경이 두 번 나오지 않음; 테두리 넷의 좌표가 정수 |
| **WP-ENGINE** | `crates/engine/**`, `crates/cli/**` | `31d09d3:crates/paint/src/lib.rs`(`extract_css`, `clamp_dimension`, `render_html`), `31d09d3:crates/cli/src/main.rs`, `31d09d3:crates/paint/tests/golden.rs` | X: 전부 | 400 + 150 | `31d09d3` `paint/src/lib.rs` 9개 중 파이프라인을 보는 것, `tests/golden.rs` 1개(폭 200의 구조 검사) | 새 테스트: `render`가 데모에서 800×240; `dump`의 네 단계가 두 번 불러 같은 문자열. Rattle로 빌드한 `starfish`가 §6.5의 스모크 표를 통과. M1a·M1b 판정은 검증자가 한다 |

구현 패키지가 아닌 일: **도구 체인**(진행 중, 따로 맡은 에이전트) — `tool/rattle.sh`, `docs/analysis/toolchain.md`. **V-REF**(검증자) — 참조 빌드와 벡터 생성(§6.1, §6.2), `tests/vectors/**` 커밋. WP-TOOL이 끝나면 바로 한다. **V-GATE**(검증자) — 병합마다 `cargo test --workspace`, `tool/rattle.sh`의 전체 컴파일, `tool/check-dialect.sh`; WP-ENGINE 뒤로는 `tool/diff-builds.sh`; 끝에 §1.1의 명령.

### 4.3 웨이브

| 웨이브 | 시작 조건 | 패키지 | 인원 |
|---|---|---|---:|
| 0 | – | P0 (도구 체인은 이미 진행 중) | 오케스트레이터 |
| 1 | P0 커밋. `tool/rattle.sh`가 아직 없으면 스켈레톤은 `cargo check`만으로 병합하고, 스크립트가 오는 즉시 Rattle 컴파일을 돌린다 | WP-DOM, WP-CSS-A, WP-PNG, WP-RASTER, WP-TTF, WP-GLYPH, WP-OTL, WP-TOOL | 8 |
| 2 | 웨이브 1의 스켈레톤 병합 | WP-CSS-B, WP-HTML, WP-STYLE, WP-FONT | 4 |
| 3 | WP-STYLE 스켈레톤 | WP-LAYOUT-A | 1 |
| 4 | WP-LAYOUT-A, WP-FONT 스켈레톤 | WP-LAYOUT-B, WP-PAINT | 2 |
| 5 | WP-PAINT, WP-HTML 스켈레톤 | WP-ENGINE | 1 |

웨이브 1은 워크스페이스 의존이 없는 것 전부다. 스켈레톤이 15분씩 걸린다고 보면 마지막 패키지도 한 시간 남짓 뒤에 시작하고, 그때는 16개 패키지가 모두 동시에 진행 중일 수 있다(최대 16명, 웨이브 1만 보면 8명).

### 4.4 임계 경로

```
WP-CSS-A/B ─► WP-STYLE ─► WP-LAYOUT-A (+B) ─► WP-PAINT ─► WP-ENGINE ─► M1a
WP-DOM ─► WP-HTML ─┘(테스트)                     ▲
WP-TTF, WP-GLYPH, WP-OTL ─► WP-FONT ────────────┘            V-REF 벡터 ─► M1b
```

테스트가 통과하는 순서는 css → style → layout → paint → engine이고, 이 줄이 M1a까지의 시간을 정한다. 가장 큰 덩어리는 WP-STYLE(`properties.rs`)과 WP-LAYOUT-A(마진 상쇄)다. 글꼴 줄(TTF·GLYPH·OTL → FONT)은 따로 가다가 WP-PAINT에서 만난다. M1b는 여기에 V-REF의 벡터가 더 필요하다: 글리프 coverage와 shaping이 참조와 바이트 단위로 같아야 한다.

## 5. 아홉 가지 차이

rs §4.3의 표: Epic 1 커밋의 코드에 더해야 오늘의 골든이 나오는 것. 번호는 그 표의 순서다. 이 아홉 가지로 충분하다는 것 자체가 **(추정 — rs §8)** 이므로 V-REF의 `demo-display.txt` 대조(§6.2)가 M1b의 첫 확인이다.

| Δ | 내용 | 패키지 | M1a에 필요 | 없으면 |
|---|---|---|---|---|
| 1 | em 기준 UA 마진(`h1 { margin: .67em 0; font-size: 2em }` 등) | WP-STYLE | 예 | 세로 위치와 높이가 틀림 |
| 2 | 마진 상쇄(부모–첫 자식, 형제, 부모–마지막 자식) | WP-LAYOUT-A | 예 | 높이가 240이 아님 |
| 3 | 줄 메트릭을 글꼴에서, 정수 픽셀로 | WP-FONT(`line_metrics`), WP-LAYOUT-B(줄 높이, 기준선) | 예 | 줄 높이가 19 / 33이 아님 |
| 4 | shaping(합자 + 커닝)으로 재고 그리기 | WP-OTL, WP-FONT(`shape`), WP-PAINT(글리프 런) | 아니오 | 글자가 몇 픽셀 옆으로 밀리고 `fi`가 두 글자 |
| 5 | 글리프 래스터 | WP-GLYPH(+ WP-TTF의 윤곽) | 글자가 그려지는 데까지만. coverage의 바이트 일치는 M1b | – |
| 6 | 사각형의 변을 정수 픽셀로 | WP-RASTER(`fill_rect`) | 예 | 상자 경계가 한 픽셀 어긋남 |
| 7 | 테두리 상자를 정수 픽셀에 맞춘 뒤 4변으로 | WP-PAINT | 예 | 테두리 모서리가 어긋남 |
| 8 | 캔버스 배경 전파(`body` 배경이 페이지 전체로) | WP-PAINT | 예 | `body` 마진 바깥이 흰색 |
| 9 | 페이지 높이 = 루트 마진 박스 높이의 반올림(M2에서 넘친 내용까지, PLAN-M2.md 3.3) | WP-LAYOUT-A(`page_height`), WP-ENGINE(`render`) | 예 | – |

M1b에만 필요한 것: Δ4 전체, Δ5의 바이트 일치(연산 순서, `ttf-parser`와 같은 윤곽 세그먼트 열). 표에 없지만 같은 성격인 것: 기준선의 half-leading 내림(§3.5 — 데모는 leading이 0이라 드러나지 않는다), RawText 토크나이저 모드(§3.2 — 데모의 `<style>`에는 `<`가 없다).

## 6. 검증 계획

### 6.1 참조 출력

`refs/`는 읽기만 한다. 사본을 `out/ref-src`에 두고 산출물은 `out/ref-target`에 쓴다. 빌드가 무겁다(ureq·rustls·ring·minifb가 같이 빌드된다 — rs §5.1).

```sh
cd /home/bwikbs/workspace/work_lwe/work3/starfish-rattle
tool/ref-setup.sh ../refs/starfish-rs 8866dd1
#   git clone → out/ref-src, 그 커밋 checkout,
#   crates/paint/src/lib.rs의 `mod display;`를 `pub mod display;`로(가시성만 바꾸는 한 줄),
#   tool/refdump.rs를 out/ref-src/crates/paint/examples/refdump.rs로 복사
( cd out/ref-src && cargo build --locked -p starfish-cli --no-default-features \
    --target-dir ../ref-target )
mkdir -p out/ref
out/ref-target/debug/starfish render out/ref-src/docs/examples/demo.html --width 800 -o out/ref/demo.png
cmp out/ref/demo.png tests/golden/demo.png        # 기대: 출력 없음(바이트 동일)
```

`cmp`가 다르면 이 PC의 참조 빌드가 골든을 재현하지 못한다는 뜻이다(예: `sans`라는 이름의 시스템 글꼴이 잡힘 — rs §3.2의 **추정**). 그때는 골든이 아니라 원인을 먼저 조사한다. 다른 페이지의 참조 PNG도 같은 실행 파일로 만든다. 단 내장 글꼴만으로 해석되는 페이지로 한정한다(rs §7-6).

### 6.2 참조 벡터

```sh
( cd out/ref-src && cargo run --locked -p starfish-paint --no-default-features \
    --example refdump --target-dir ../ref-target -- ../../tests/vectors )
```

`tool/refdump.rs`(WP-TOOL이 쓴다)는 starfish-rs의 공개 API만 부른다: `FontDb::vendored_only()`, `shape`, `line_metrics`, `rasterize_indexed_glyph`, `starfish_layout::layout`, 그리고 위에서 공개한 `display::build_display_list`. `ttf-parser`는 `rustybuzz::ttf_parser`로 쓴다. 파일 형식은 부록 D. `display` 공개 패치가 인자 문제로 쓸 수 없으면 `demo-display.txt`를 빼고 `demo-layout.txt`만 만든다(공개 API만으로 된다).

| 파일 | 내용 | 쓰는 곳 |
|---|---|---|
| `face-regular.txt`, `face-bold.txt` | upem·메트릭, U+0020~007E·U+00A0·U+2014의 `cmap`, 그 글리프와 합자 글리프의 advance와 윤곽 | WP-TTF, WP-GLYPH(윤곽 입력), WP-OTL(`cmap`·advance 입력) |
| `glyph-regular.txt` | 위 글리프의 16, 28, 32, 13px coverage 마스크 | WP-GLYPH, WP-FONT |
| `metrics.txt` | 두 면, 10~40px의 줄 메트릭 | WP-FONT |
| `shape-regular.txt` | `S`: 데모의 모든 단어(16px, 28px). `P`: U+0021~007E의 두 글자 조합 8,836개와 `ff fi fl ffi ffl` 중, shaping 결과가 "`cmap` + `hmtx`"와 다른 것 전부 | WP-OTL, WP-FONT. `P`에 없는 조합은 조정이 없어야 한다 |
| `demo-display.txt` | 데모(폭 800)의 디스플레이 리스트 | M1b 게이트, WP-ENGINE |
| `demo-layout.txt` | 데모의 박스 트리와 좌표 | 진단용(트리 모양이 달라 게이트로 쓰지 않는다) |

### 6.3 가정을 일찍 깨뜨려 보는 시험

| 가정 (출처) | 시험 | 언제 |
|---|---|---|
| 이 PC의 참조 빌드가 골든을 바이트까지 재현한다 (rs §3.2, §7-6) | §6.1의 `cmp` | V-REF 첫 단계 |
| 아홉 가지 차이로 충분하다 (rs §8) | `demo-display.txt`와 `dump display`의 `diff` | WP-ENGINE 직후 |
| `ccmp`는 ASCII에서 발동하지 않고, 커닝은 GPOS만 쓴다 (rs §3.2) | `shape-regular.txt`의 `P` 전수 시험 | WP-OTL 2단계 |
| shaping은 단어 단위다 (rs §3.2) | `demo-display.txt`의 `T` 줄이 단어마다 하나인지 | V-REF |
| `hhea` 메트릭이 참조와 같다 (§3.8) | `metrics.txt` | WP-FONT 2단계 |
| 윤곽 세그먼트 열이 `ttf-parser`와 같다 (§3.8) | `face-regular.txt`의 `O` 줄 | WP-TTF 2단계 |
| `.67em`이 토큰 하나로 읽힌다 | WP-CSS-A의 새 테스트 | 웨이브 1 |
| §3의 시그니처와 §2.3의 std 목록을 Rattle이 받는다 (rattle §1, 소스만 읽음) | 스켈레톤의 `tool/rattle.sh` 컴파일 | 웨이브 1의 첫 15분 |
| Rattle 빌드가 rustc 빌드와 같은 결과를 낸다 (rattle §7.2-9, 12, 13) | §6.5의 스모크와 `tool/diff-builds.sh` | WP-ENGINE 직후 |
| rattle §7의 나머지 미확인 항목 | `docs/analysis/toolchain.md`의 측정 | 도구 체인 에이전트 |

### 6.4 PNG 비교

`tool/pngdiff.py A.png B.png [옵션]` — 파이썬 표준 라이브러리(`zlib`, `struct`)만 쓰는 디코더다(8비트, 색 유형 2·6, 인터레이스 없음, 필터 0~4). PIL에 기대지 않는다. 이 PC에는 PIL 12.1.1이 있으므로 `--self-check`를 주면 PIL의 디코드와 같은지 대조하고, PIL이 없으면 그 옵션만 건너뛴다. 둘 다 못 쓰는 환경의 대안은 `cmp <(pngtopnm A.png) <(pngtopnm B.png)`(완전 일치 판정만, 데모처럼 불투명한 그림에 한해).

| 옵션 | 뜻 |
|---|---|
| `--max-diff-pixels N` | RGBA가 다른 픽셀이 N개 이하 |
| `--max-channel-delta D` | 채널 차의 최댓값이 D 이하 |
| `--probe X,Y=rrggbb` (반복) | **A**의 그 픽셀 색 |
| `--region X0,Y0,X1,Y1` (반복, 양 끝 포함) | 다른 픽셀은 영역 안에만 있어야 한다 |
| `--ink-tolerance T` | 영역마다 잉크(그 영역의 최빈색이 아닌 픽셀) 수의 비 A/B가 `1-T`와 `1/(1-T)` 사이 |
| `--write-diff out.ppm` | 다른 픽셀을 표시한 그림 |

출력은 `size`, `differing_pixels N (P%)`, `max_channel_delta`, `diff_bbox`, `outside_regions`, 영역별 `ink` 줄. 종료 코드 0 통과, 1 불합격, 2 읽기 실패나 크기 불일치. 옵션이 없으면 `--max-diff-pixels 0`이다.

### 6.5 Rattle 빌드

컴파일러는 `tool/rattle.sh`로만 부른다(직접 `rattle build`를 조립하지 않는다 — 표준 라이브러리 `.rti`의 위치와 인자 순서를 스크립트가 쥐고 있다). 이 계획이 스크립트에 기대하는 것은 셋이다. 철자는 스크립트의 사용법이 정하고, 아래의 이름은 가정이다.

| 하는 일 | 이 문서에서 부르는 이름 | 쓰는 곳 |
|---|---|---|
| 크레이트 하나(와 그 의존)를 `--unproved`로 컴파일, 오류가 있으면 exit ≠ 0 | `tool/rattle.sh check <크레이트>` | 스켈레톤, 패키지 완료 기준 (b) |
| 워크스페이스 전체를 빌드해 `starfish` 실행 파일을 만든다 | `tool/rattle.sh build` → `$RB` | M1a, M1b, V-GATE |
| 크레이트의 `#[test]`를 Rattle 빌드로 실행 | `tool/rattle.sh test <크레이트>` | 완료 기준 (c). Bazel 없이 되는지는 `toolchain.md`가 답한다(rattle §4.3-3은 **추정**) |

`#[test]`를 Rattle로 돌릴 수 없다고 측정되면 완료 기준 (c)는 빠지고, Rattle이 만든 코드의 시험은 아래 2~3번이 전부다. 그 사실을 최종 보고서에 적는다.

1. **패키지마다**: 스켈레톤과 완료 시점에 `check`. 층 0 크레이트는 혼자 컴파일되고, 그 위는 의존 크레이트의 스켈레톤이 있으면 된다.
2. **스모크**(WP-ENGINE, 실패하는 첫 줄이 원인을 가리킨다):

   | 명령 | 확인하는 것 |
   |---|---|
   | `$RB; echo $?` → stderr에 사용법, `1` | `ExitCode`, `eprintln!`, `env::args` |
   | `$RB dump dom tests/fixtures/page.html` | `fs::read_to_string`, `println!`의 flush |
   | `$RB dump style …`, `dump layout …`, `dump display …` | 글꼴 파일 읽기, float |
   | `$RB render docs/examples/demo.html --width 800 -o out/rattle/demo.png` | 파일 쓰기, 전체 |

3. **`tool/diff-builds.sh <A> <B>`**(WP-TOOL이 쓴다. 인자는 두 `starfish` 실행 파일): `docs/examples/demo.html`과 `tests/fixtures/*.html` 각각에 대해 `dump`의 네 단계를 두 실행 파일로 뽑아 `diff`, `render` 결과를 `cmp`(같은 소스, 같은 인코더이므로 **PNG 파일 바이트가 같아야 한다**). 차이가 처음 나타나는 단계가 원인이 있는 크레이트다. 분류는 rattle §7.2의 번호로: 메서드 조회(9), float 초등함수·포맷(12), 해시 순서(13). 뒤의 둘은 §2.3이 막아 두었으므로 차이가 나면 먼저 규약 위반을 찾는다.
4. 통합 브랜치의 게이트는 `cargo test --workspace && tool/rattle.sh build && tool/diff-builds.sh target/release/starfish $RB`다. `cargo test`는 빠른 1차 검사이고 판정은 Rattle 빌드로 한다.

## 7. 리뷰 체크리스트

리뷰어는 패키지마다 아래를 본다. 앞의 넷은 기계로 한다.

1. `cargo test -p <크레이트>`, `tool/rattle.sh`의 그 크레이트 컴파일(되면 테스트도), `tool/check-dialect.sh`를 직접 돌린다. `// rattle:` 주석이 붙은 우회는 뜻이 원래 식과 같은지 본다.
2. **인터페이스**: `grep -nE '^\s*pub ' crates/<x>/src/*.rs`를 §3과 대조한다. §3에 없는 `pub`, 바뀐 시그니처·필드·derive는 반려한다(문서를 먼저 고치게 한다).
3. **소유 파일**: `git diff --stat <통합 브랜치>...`에 그 패키지의 소유 파일만 있다. 루트 파일과 남의 크레이트를 건드리지 않았다.
4. **LGPL**: `grep -RnE 'Frame(Block|Inline|Box)|LayoutUnit|MarginInfo|computeContentWidth|StyleResolver|HTMLConstructionSite' crates/`가 비어 있다. 주석·커밋 메시지에 C++ 코드를 옮겼다는 말이 없다. 표의 출처가 명세다.
5. **방언 위반 중 기계가 못 잡는 것**(§2.3): `&String`을 `&str` 자리에 넘김, 타입 없는 텍스트 클로저 매개변수, `next` 말고 다른 반복자 메서드 override, 라이브러리 타입에 대한 트레이트 구현, `.clone()`을 `Clone` 없는 라이브러리 타입의 참조에, 상수식 안의 연산·캐스트, 포맷 문자열이 리터럴이 아님, 목록에 없는 std 메서드를 확인 없이 씀(PR 설명에 `grep` 결과가 있어야 한다).
6. **abort 할 산술**: 입력에서 온 값의 `+ - *`, `usize` 뺄셈, `as u32`/`as usize`로 좁히기 전의 범위, 나눗셈의 분모(`units_per_em`, 폭, 높이), `width * height * 4`, shift 폭, 슬라이스 색인(`[a..b]`가 글꼴·HTML·CSS 바이트에서 온 값이면 `get`). 특히 `ttf`, `otl`, `png`, `raster`, 두 토크나이저.
7. **재귀**: 입력 깊이를 따르는 재귀에 한도가 있다(§2.3).
8. **float**: `glyph`는 원본과 식의 모양·연산 순서가 같다(정리했으면 반려). 다른 크레이트에 `mul_add`와 초등함수가 없다. `f32` 누적의 순서(펜 위치, 단어 폭의 합)가 §3의 계약과 같다.
9. **결정성**: 출력에 닿는 순회가 전부 `Vec` 순서다. 주소·시간·환경 변수에 기대는 것이 없다.
10. **테스트**: 표의 "가져올 테스트"가 실제로 옮겨졌다(이름으로 대조). 기대값을 바꾼 테스트에는 이유가 한 줄 있다. `pub fn`마다 테스트가 하나 이상 있다. 신뢰할 수 없는 입력을 받는 함수에 깨진 입력 테스트가 있다. `#[ignore]`가 없다.
11. **출처 표기**: 파일 첫 줄의 원본 경로와 커밋이 맞다(§2.3).
12. **범위**: M1에 없는 기능, 캐시, 쓰이지 않는 옵션을 넣지 않았다.

## 8. 위험과 소유자가 정할 것

**결정이 필요한 것** (괄호 안이 이 계획이 가정한 기본값)

1. **새 저장소의 라이선스** (소유자가 MIT로 정함, 2026-12-22; `Copyright (c) 2026 bwikbs`). 포팅 원본이 MIT이고 C++는 읽기만 하므로 MIT 고지 유지가 유일한 의무다. Rattle 표준 라이브러리(Apache-2.0)와 링크하는 데 문제가 없다(cpp §5.7). C++ 코드를 한 파일이라도 번역해 넣으면 이 결정이 무너진다.
2. **Bazelisk 설치** (기본: M1b가 끝난 뒤 MP를 시작할 때 사용자 디렉터리에 설치, 그 전에는 안 함). 증명 검사와 증분 증명 루프는 Bazel 없이는 안 된다(rattle §4.4). 비용은 디스크 약 10 GB, 모듈마다 논리·표준 라이브러리 재검사 약 5분. `toolchain.md`가 "`#[test]`를 Bazel 없이는 못 돌린다"고 답하면 설치를 M1a 직후로 당긴다(Rattle이 만든 코드의 단위 시험이 그것뿐이므로).
3. **컴파일러의 한계나 버그를 만나면** (기본: `refs/rattle`은 고치지 않고 우리 코드에서 우회, `toolchain.md`에 기록). 우회가 §3의 인터페이스를 바꿔야 할 만큼 크면 그때 소유자에게 묻는다.
4. **`docs/analysis/starfish-cpp.md`를 공개 저장소에 커밋할지** (기본: 머리말의 LGPL 인용 고지를 둔 채 커밋). 그 문서는 C++ 저장소의 식별자와 짧은 주석을 인용하고, 대상 커밋의 공개 여부를 확인하지 않았다고 스스로 적고 있다(cpp §5.1).
5. **DejaVu 글꼴을 저장소에 넣을지** (기본: 넣지 않고 시스템 경로에서 읽는다). 넣으면 다른 PC에서도 시험이 재현되지만 글꼴 라이선스 파일이 따라온다.
6. **방언 `.rs`를 "Rattle로 구현"으로 볼지** (기본: 본다. `.rt`는 §1.3의 후보에만). Rattle 저장소는 방언을 언어의 일부로 다룬다(rattle §7.4).
7. **레이아웃 수치형** (기본: `f32` 유지). C++ 분석은 1/64 고정소수점을 권하지만(cpp §3.2) 그러면 starfish-rs의 골든과 픽셀을 맞출 수 없다. MP에서 다시 본다.

**위험** (결정이 아니라 알고 있을 것)

- **컴파일러 자체는 증명되지 않았다.** 4·5단계가 같다는 것은 자기 자신을 같은 모양으로 다시 만든다는 뜻일 뿐이다. 그래서 `--unproved` 빌드의 근거는 rustc 빌드와의 출력 대조(§6.5)이고, MP의 증명도 "이 컴파일러가 낸 verdict"라는 단서가 붙는다.
- 이 계획은 `tool/rattle.sh`의 하위 명령과 산출물 위치를 모른 채 썼다(§6.5의 이름은 가정). 스크립트가 크레이트 하나만 컴파일하는 길을 주지 않으면 완료 기준 (b)는 "전체 빌드가 통과"로 읽는다.
- 글리프 coverage의 바이트 일치는 `f32` 연산 순서에 달려 있다. rustc에서는 원본을 그대로 옮기면 되지만, Rattle 컴파일러가 같은 순서로 FMA 없이 계산하는지는 **(미확인)** 이고 `toolchain.md`의 float 측정과 §6.5의 `cmp`로 드러난다.
- 메서드 조회 함정은 경고가 없다(rattle §7.2-9). 방어는 §2.3의 규약과 §6.5의 단계별 `diff`뿐이다.
- `shape`의 최소 구현이 참조와 같은 것은 "DejaVu Sans + ASCII(와 U+2014) + LTR"에서만 기대할 수 있다. 그 밖의 텍스트는 M1의 보증 밖이다.
- Rattle 실행 파일은 x86-64 Linux 전용이다. Tizen·ARM 타깃은 없다(rattle §7.4).
- 분석 문서는 rustc 1.99를 전제로 한 지시와 달리 이 PC가 1.95.0임을 적고 있다. 이 계획은 1.95.0 기준이다.
- starfish-rs 안에 C++에서 온 표현이 있는지는 감사하지 않았다(cpp §5.7). UA 시트 값을 명세에서 다시 가져오게 한 것(§3.4)이 그 대비다.

## 부록 A. P0 파일

`Cargo.toml`:

```toml
[workspace]
resolver = "3"
members = ["crates/*"]
```

`.gitignore`:

```
/target
/out
Cargo.lock
```

`LICENSE`: MIT 본문, `Copyright (c) 2026 bwikbs`. `NOTICE`: starfish-rs(MIT, `Copyright (c) 2026 bwikbs`)에서 옮긴 코드라는 것, `crates/glyph`의 fontdue 0.9.3(MIT), `crates/ttf`의 ttf-parser 0.25(MIT OR Apache-2.0), `crates/otl`의 rustybuzz 0.20(MIT), `tests/golden/demo.png`와 `docs/examples/demo.html`의 출처, DejaVu 글꼴은 배포하지 않고 시스템에서 읽는다는 것.

크레이트 `Cargo.toml`의 틀(예: `crates/html`):

```toml
[package]
name = "starfish_html"
version = "0.0.0"
edition = "2024"
license = "MIT"
publish = false

[dependencies]
starfish_dom = { path = "../dom" }
```

`starfish_cli`만 `[[bin]] name = "starfish"`, `path = "src/main.rs"`를 더한다. 테스트 전용 의존은 `[dev-dependencies]`에 같은 형식으로 적는다.

## 부록 B. `tool/check-dialect.sh`가 찾는 것

§2.3에서 ⚙로 표시한 것. 정규식과 이유는 스크립트에만 적는다(여기에 복사하면 어긋난다). `Rc`는 `crates/style`에서만 허용한다(§3.4). 여러 줄에 걸친 경로·속성·호출도 잡도록 파일 전체를 `perl`로 찾으므로 `perl` 5가 있어야 한다. 주석은 보지 않고 문자열 안은 본다. 그리고 `crates/*/Cargo.toml`의 의존 절에 `path =`가 없는 항목, `build =`, `proc-macro`가 있으면 실패한다.

## 부록 C. 크레이트 순서와 직접 의존 (`tool/rattle.sh`가 내야 하는 것)

`rattle build`에는 매니페스트가 없어서 크레이트를 `NAME=ROOT[,DEP]...`로 의존 순서대로 넘긴다(rattle §4.2). M1의 표는 아래와 같고 각 `Cargo.toml`의 `[dependencies]`와 같아야 한다(`[dev-dependencies]`는 테스트 빌드에만). 모든 크레이트는 여기에 `core,std`를 더한다. 직접 의존만으로 되는지 전이 의존까지 넘겨야 하는지는 **(미확인 — `toolchain.md`)** 이다.

| 순서 | 크레이트 | 루트 | 직접 의존 | 테스트 전용 |
|---:|---|---|---|---|
| 1 | `starfish_dom` | `crates/dom/src/lib.rs` | – | – |
| 2 | `starfish_css` | `crates/css/src/lib.rs` | – | – |
| 3 | `starfish_png` | `crates/png/src/lib.rs` | – | – |
| 4 | `starfish_raster` | `crates/raster/src/lib.rs` | – | – |
| 5 | `starfish_ttf` | `crates/ttf/src/lib.rs` | – | – |
| 6 | `starfish_glyph` | `crates/glyph/src/lib.rs` | – | – |
| 7 | `starfish_otl` | `crates/otl/src/lib.rs` | – | – |
| 8 | `starfish_html` | `crates/html/src/lib.rs` | dom | – |
| 9 | `starfish_style` | `crates/style/src/lib.rs` | dom, css | html |
| 10 | `starfish_font` | `crates/font/src/lib.rs` | ttf, glyph, otl | – |
| 11 | `starfish_layout` | `crates/layout/src/lib.rs` | dom, style | html, css |
| 12 | `starfish_paint` | `crates/paint/src/lib.rs` | dom, css, style, layout, font, glyph, raster | html |
| 13 | `starfish_engine` | `crates/engine/src/lib.rs` | dom, html, css, style, layout, font, raster, paint, png | – |
| 14 | `starfish_cli` | `crates/cli/src/main.rs` | engine, font | – |

## 부록 D. 벡터 파일 형식

UTF-8 텍스트, 한 줄에 레코드 하나, 필드는 공백 하나로 구분, `#`으로 시작하는 줄은 주석. `f32`는 `to_bits()`의 16진 8자리(`41800000` = 16.0), 정수는 10진, 텍스트는 UTF-8 바이트의 16진(빈 텍스트는 `-`), 색은 `rrggbbaa`.

| 파일 | 레코드 |
|---|---|
| `face-*.txt` | `H <upem> <ascender> <descender> <line_gap> <num_glyphs>` / `C <코드포인트 16진> <glyph_id>` / `A <glyph_id> <advance>` / `O <glyph_id> <n> <세그먼트 n개>` — 세그먼트는 `M x y`, `L x y`, `Q x1 y1 x y`, `Z` |
| `glyph-regular.txt` | `G <size> <glyph_id> <width> <height> <left> <top> <advance> <coverage 16진 또는 ->` |
| `metrics.txt` | `M <weight> <size> <ascent> <descent> <line_gap>` |
| `shape-regular.txt` | `S <size> <텍스트> <n> <글리프 n개>`, `P <size> <텍스트> <n> <글리프 n개>` — 글리프는 `<glyph_id> <cluster> <x_advance> <x_offset> <y_offset>`(px, `f32`) |
| `demo-display.txt` | `# canvas <폭> <높이>` / `F <x> <y> <w> <h> <색>` / `T <x> <y> <font_size> <weight> <ascent> <색> <텍스트>` / 그 밖의 명령은 `X <이름>` |
| `demo-layout.txt` | `B <깊이> <종류> <x> <y> <w> <h> <텍스트>` (content 사각형) |
