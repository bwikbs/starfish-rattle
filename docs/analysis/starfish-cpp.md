# Starfish C++ 분석 — Rattle 포팅 참고 문서

- 대상: `refs/starfish-cpp`, 커밋 `6a578894a596a4312e85d139c798bae99b779c8a`(2026-12-21, “Keep table parts clean when a child gets no box”). 원격 `https://github.com/Samsung/starfish`.
- 용도: Rattle로 브라우저 엔진을 다시 구현할 때 “원본 C++는 X를 어떻게 하는가”를 찾아보는 문서. 직접 포팅 원본은 starfish-rs이고, 이 문서는 rs가 얇거나 불분명하거나 틀린 곳에서 참고할 C++ 동작을 정리한다.
- 인용 표기: `경로:줄`은 모두 `refs/starfish-cpp` 기준 상대 경로다. 줄 번호는 위 커밋 기준이다.
- **“추정”** 이라고 적힌 문장은 코드를 읽어 확인한 것이 아니라 정황으로 판단한 것이다.
- 이 문서에 인용된 식별자와 짧은 코드 주석은 LGPL-2.1-or-later인 Starfish에서 온 것이다(5절). 문서를 읽고 동작을 이해하는 것과 코드를 옮기는 것은 라이선스 결과가 다르다 — 5.6절을 먼저 읽을 것.
- 작성 방식: 1·3·4·5절은 직접 조사했고, 2절(2A·2B·2C)은 영역별로 나누어 병렬 조사한 뒤 인용 줄 번호를 스크립트로 대조했다(대조 방법과 한계는 문서 끝 “검증 범위” 참고). 빌드나 실행은 하지 않았다 — 모든 내용은 정적 읽기 결과다.

목차

1. 구조: 모듈 지도와 HTML → 픽셀 흐름
2. 참고할 알고리즘
   - 2A. HTML 파싱 · CSS 파싱 · 선택자 매칭 · 캐스케이드 (A1–A4)
   - 2B. 프레임 트리와 레이아웃 (B1–B9)
   - 2C. 스태킹 컨텍스트 · 페인트 · 캔버스/폰트 백엔드 (C1–C5)
3. starfish-rs와의 차이
4. 테스트 자산
5. 라이선스 조건

과제 목록의 항목이 어느 소절에 있는지:

| 찾는 것 | 소절 |
|---|---|
| HTML 토크나이저 / 트리 빌더 | A1 |
| CSS 토크나이저·파서, 단축 속성 전개, 값 표현, 단위 해석 | A2 |
| 선택자 매칭 | A3 |
| 캐스케이드·상속·계산값·스타일 공유 | A4 |
| 블록 레이아웃과 마진 병합 | B2 |
| 인라인 레이아웃(줄바꿈·라인 박스·baseline·white-space·텍스트 측정·bidi) | B3 |
| float / clear | B4 |
| positioned 레이아웃 | B5 |
| flexbox | B6 |
| grid / table | B7 / B8 |
| 스태킹 컨텍스트와 페인트 순서 | C1 |
| 페인팅 기본 요소(배경·테두리·텍스트·이미지·클리핑·opacity) | C2 |
| 캔버스·폰트 백엔드 | C3, C4 |

---

# 1. 구조

## 1.1 소스 배치와 크기

줄 수는 `.cpp/.h/.inc` 합계(주석·공백 포함)다. `src/` 전체는 약 55.5만 줄, 그중 `src/core` 44.1만 줄, `src/platform` 5.9만 줄.

### `src/core/` — 엔진 본체

| 디렉터리 | 줄 수 | 내용 |
|---|---:|---|
| `dom/` (최상위) | 61,828 | `Node`, `Element`, `Document`, HTML 요소 클래스 134개 `.cpp`, 이벤트, Range, MutationObserver 등 |
| `dom/parser/` | 16,149 | **HTML 토크나이저·트리 빌더**(WebKit/Blink 계보). `HTMLTokenizer.cpp` 1,838 · `HTMLTreeBuilder.cpp` 3,359 · `HTMLConstructionSite.cpp` 1,127 · `HTMLElementStack.cpp` 730 · `HTMLFormattingElementList.cpp` 282 · `HTMLEntityNames.inc` 2,274 |
| `dom/builder/` | 980 | `HTMLDocumentBuilder` — 리소스 로드와 파서를 잇는 접착층 |
| `dom/canvas/` | 31,720 | `<canvas>` 2D/WebGL DOM 바인딩(정적 렌더러에는 불필요) |
| `dom/svg/` | 17,055 | SVG DOM |
| `dom/xml/`, `xml/` | 786 / 1,619 | XML 문서 파서 |
| `style/` | 89,290 | **CSS 전부**: 파서(`CSSParser.cpp` 5,149 / `.h` 2,594), 값 파서(`CSSStyleValueParser.cpp` 8,558), 선언/단축 속성(`CSSStyleDeclaration.cpp` 7,234, `CSSStyleValuePair.cpp` 2,100), 속성 이름 트라이(`CSSStyleLookupTrie.cpp` 3,171), 선택자 매칭(`StyleSelectorMatching.cpp` 2,464), 리졸버(`Style.cpp` 2,736 / `Style.h` 4,349), 속성 적용(`StylePropertyApplier.cpp` 5,745), 계산 스타일(`ComputedStyle.h` 6,002 / `.cpp` 3,893), `calc()`(`CalcData.cpp` 1,210), 그라디언트·색 보간·미디어 쿼리·카운터 스타일, UA 시트(`UserAgentStyleSheet.css` 472줄) |
| `layout/` (최상위) | 49,174 | **프레임(박스) 트리·레이아웃·페인트**: `Frame.h/.cpp` 2,696/2,657 · `FrameBox.cpp` 5,726 · `FrameBlockBox.cpp` 1,482 · `FrameBlockBoxBlockLayout.cpp` 901 · `FrameBlockBoxInlineLayout.cpp` 6,415 · `FrameTreeBuilder.cpp` 1,803 · `FrameFlexibleBox.cpp` 2,303 · `FrameGridBox.cpp` 2,442 · `FrameTable*.cpp`(Box 2,053 외) · `FrameReplaced*.cpp` · `StackingContext.cpp` 4,900 · `LayoutUtil.h` 1,428(`LayoutUnit`) · `ComputeOverflow.h` 781 · 재페인트 추적(`LayoutRepaintTracker.cpp`, `RepaintRegionTracker.cpp`, `PaintPassMemo.h`) |
| `layout/svg/` | 4,530 | SVG 프레임 |
| `page/` | 17,194 | `WebView`(렌더링 루프), `BrowsingContext`(스타일→프레임→레이아웃 구동, 입력·포커스), `Window` |
| `modules/` | 90,199 | `canvas/` 12,227(**`Canvas`·`Compositor`·`Path` 추상 인터페이스**, 필터, `ShadowBlur`), `renderer/`, `resource_request/`, `webaudio/`, `worker/`, `serviceworker/`, `mediastream/` … |
| `animation/` | 8,788 | CSS 애니메이션·트랜지션·Web Animations |
| `util/` | 15,057 | `String`, `AtomicString`, `QualifiedName`, `URL`, `TextDecoder`, `BloomFilter.h`, `LineBreakerIteratorPool`(ICU 줄바꿈 반복자 풀) |
| `cdp/`, `inspector/` | 25,090 / 346 | DevTools 프로토콜 |
| `fetch/`, `fileapi/`, `storage/`, `csp/`, `serialize/`, `extra/`, `event/` | 합 약 16,000 | 웹 API |

### `src/platform/` — 백엔드

| 디렉터리 | 줄 수 | 내용 |
|---|---:|---|
| `canvas/` | 21,141 | `CanvasCairo.cpp` 3,184(cairo 2D 래스터), `PathCairo.cpp` 662, `CompositorCairo.cpp` 585(소프트웨어 합성), `CompositorGL.cpp` 8,373(GL 합성), `CanvasMock.cpp`·`CompositorMock.cpp`·`PathMock.cpp`(헤드리스용 무동작 구현) |
| `canvas/font/` | 1,845 | `FontImplCairo.cpp/.h` 792/477, `FontImplMock.cpp`, `hb-icu/`(HarfBuzz-ICU 연결) |
| `canvas/image/` | 1,066 | 이미지 디코드 래퍼(압축 이미지, 애니메이션 GIF, SVG 이미지) |
| `canvas/gl/` | 4,046 | GL 유틸 |
| `loader/` | 5,247 | `ResourceLoader`, `Resource`, `ImageResource` 등 |
| `network/` | 5,012 | curl / 자체 http |
| `multimedia/`, `webaudio/`, `tts/`, `crypto/`, `message_loop/`, `file/`, `process/` … | 약 27,000 | 정적 렌더러에는 불필요 |

그 밖에 `src/binding`(10,908, JS 바인딩 접착), `src/public`(18,728, 임베딩 API), `src/shell`(16,440, 테스트 셸 — `--screen-shot` 처리), `src/launcher`(4,424).

`code2spec/`의 생성 문서는 `platform/`, `public/`, `binding/`, `shell/`, `launcher/`만 다루고 `src/core`는 다루지 않는다(`AGENTS.md` Documentation map).

## 1.2 HTML 바이트에서 픽셀까지

한 프레임의 구동자는 `WebView::rendering`(`src/core/page/WebView.cpp:1831`)이고, 그 안에서 `WebView::layoutIfNeeded`(`:1521`) → `BrowsingContext::layoutIfNeeded`(`src/core/page/BrowsingContext.cpp:522`) → `buildFrameTreeIfNeeds`(`:429`) → `resolveStyleIfNeeds`(`:287`) 순으로 **필요한 것만 게으르게** 끌어온다. 각 단계는 더티 플래그(`m_needsStyleSheetsRecalc`, `m_needsStyleRecalc`, `m_needsFrameTreeBuild`, `m_needsLayout`)로 건너뛴다.

| 단계 | 담당 클래스 / 함수 | 진입점 | 상세 |
|---|---|---|---|
| 0. 로드 | `HTMLDocumentBuilder::build(ResourceURL*, …)` — `ResourceLoader::fetch`로 문서 리소스를 받고 `HTMLResourceClient`가 완료 시 파서를 만든다 | `src/core/dom/builder/html/HTMLDocumentBuilder.cpp:797` | A1(인코딩) |
| 1. 파서 구동 | `HTMLParser::parseStep` — `nextToken` → `AtomicHTMLToken` → `constructTree` 루프. 파서 차단 스크립트가 있으면 멈춘다. **입력은 디코드가 끝난 `String` 전체**다(`HTMLDocumentBuilder::parseSource`, `:823`) | `src/core/dom/parser/HTMLParser.cpp:118` | A1 |
| 2. 토크나이즈 | `HTMLTokenizer::nextToken(SegmentedString&, HTMLToken&)` | `src/core/dom/parser/HTMLTokenizer.cpp:237` | A1 |
| 3. 트리 구성 | `HTMLTreeBuilder::constructTree` → `processToken`(삽입 모드 분기), 외래 콘텐츠는 `processTokenInForeignContent`; DOM 조작은 `HTMLConstructionSite` | `src/core/dom/parser/HTMLTreeBuilder.cpp:410`, `:437`, `:3205` | A1 |
| 4. CSS 파싱 | `CSSParser`(자체 `CSSToken` 스트림) — `parseStyleRule`, `parseDeclaration`, `parseMediaRule` 등 | `src/core/style/CSSParser.h:2198`(클래스), `CSSParser.cpp:2866`, `:2481`, `:3058` | A2 |
| 5. 규칙 집합 | `StyleResolver::recalcRuleSetIfNeeds` → `addToRuleSet` (시트 → 규칙 버킷) | `src/core/style/Style.cpp:1997`, `:2290` | A3 |
| 6. 스타일 해석 | `StyleResolver::resolveDOMStyle` → `resolveChildrenStyle` → 요소마다 `resolveStyle`; 속성 적용은 `StylePropertyApplier.cpp` | `src/core/style/Style.cpp:1641`, `:1411`, `:248` | A3, A4 |
| 7. 프레임 트리 | `FrameTreeBuilder::buildFrameTree(Document*)` → `buildTree` (DOM 순회, 익명 박스·의사 요소 생성) | `src/core/layout/FrameTreeBuilder.cpp:1406`, `:1088` | B1 |
| 8. 레이아웃 | `document()->frame()->layout(ctx, ResolveAll)` → `FrameDocument::layout` → `FrameBlockBox::layout` → `layoutBlock` / `layoutInline`; flex·grid·table은 `layoutFlex`/`layoutGrid`/`layoutTable` | `src/core/page/BrowsingContext.cpp:538`, `src/core/layout/FrameDocument.cpp:46`, `FrameBlockBox.cpp:745`, `FrameBlockBoxBlockLayout.cpp:128`, `FrameFlexibleBox.cpp:2191`, `FrameGridBox.cpp:2398`, `FrameTableBox.cpp:79` | B2–B9 |
| 9. 스크롤 범위·sticky | `computeScrollRectIfNeeded`, `FrameDocument::updateStickyOffsets` | `src/core/page/BrowsingContext.cpp:545-553`, `src/core/layout/FrameDocument.cpp:325` | B9 |
| 10. 스태킹 컨텍스트 구성 | `establishesStackingContextIfNeedsAndComputingPaintingFlags`(프레임 트리 순회) → `StackingContext::computeStackingContextProperties` — **레이아웃 뒤 별도 패스** | `src/core/page/WebView.cpp:1552-1576`, `src/core/layout/FrameBox.cpp:4249`, `StackingContext.cpp:864` | C1 |
| 11. 페인트 | `renderer()->preparePainting()`로 `Canvas`를 얻고 → `paintWindowBackground` → `m_rootStackingContext->paintStackingContext(canvas, ctx)` → 스크롤바 | `src/core/page/WebView.cpp:2105-2126`, `src/core/layout/StackingContext.cpp:3450` | C1, C2 |
| 12. 합성(선택) | `m_needsComposite`일 때만 스태킹 컨텍스트별 그래픽 버퍼를 `Compositor`로 합성 | `src/core/page/WebView.cpp:2194` 이하 | C1, C3, C5 |
| 13. PNG 출력 | `--screen-shot=<png>`: 렌더 패스 끝에서 `screenShotInRendering` → GL 프레임버퍼를 `glReadPixels`로 읽어 `cairo_surface_write_to_png`(`screenShotImpl`). `Canvas::dump`는 디버그용 | `src/core/page/WebView.cpp:2313`, `src/platform/canvas/CompositorGL.cpp:8312`, `:8362`; `src/platform/canvas/CanvasCairo.cpp:3028` | C3.6 |

핵심 구조 사실(자세한 근거는 각 소절):

- **트리가 셋이다**: DOM(`Node`) → 프레임 트리(`Frame`, 노드가 `frame()`으로 소유) → 스태킹 컨텍스트 트리(`StackingContext`, `FrameBox`가 소유). 별도의 “스타일 트리”는 없고 `ComputedStyle`이 노드에 붙는다(`node->style()`).
- **페인트는 프레임이 직접 한다**(`Frame::paint` 계열이 `Canvas`를 호출). 디스플레이 리스트를 만들지 않는다. 순서는 `StackingContext`가 정한다.
- **좌표 수치형은 1/64 고정소수점 `LayoutUnit`** 이다(`src/core/layout/LayoutUtil.h:136` `kFixedPointDenominator = 64`, `:142` `class LayoutUnit`). starfish-rs는 `f32`를 쓴다(3절).
- **추상 그리기 인터페이스**는 `src/core/modules/canvas/Canvas.h:331`(`class Canvas`), `Compositor.h`, `Path.h`에 있고, 구현이 `src/platform/canvas/`에 있다.
- **`--headless`(`glib_headless` 백엔드)는 아무것도 그리지 않는다.** 재페인트 영역 계산을 건너뛰고(`src/core/page/WebView.cpp:1915`, “Repaint regions only feed painting, which headless never does.”) 페인트·합성 플래그를 끈다(`:1928`, “Agents read geometry, not pixels”). PNG를 얻는 경로는 창을 숨긴(`--hide-window`) GL 백엔드뿐이라 테스트는 Xvfb 아래에서 돈다(4.3).

## 1.3 백엔드 요약 (자세한 것은 C3, C4)

- `BACKEND` 값은 `flutter`, `uv_cairo_gl`, `glib_cairo_gl`, `glib_headless`뿐이다(`build/config.cmake:321` 이후). **`glib_cairo`라는 백엔드는 없고**, `CMakeLists.txt:13`의 기본값 `efl_cairo_gl`은 허용 목록에 없다.
- `glib_cairo_gl`이 쓰는 것: **래스터는 전부 cairo(→ pixman, CPU)**, 표면은 `CAIRO_FORMAT_ARGB32` premultiplied(`src/platform/canvas/CanvasCairo.cpp:72`), 테스트 빌드는 `CAIRO_ANTIALIAS_FAST`·제품 빌드는 `GOOD`(`:484`). GL(EGL/GLES)은 완성된 캔버스나 타일을 화면에 올리는 합성에만 쓴다.
- 폰트: **FreeType**(face·메트릭·advance) + **fontconfig**(family 매칭, 문자별 폴백) + **HarfBuzz**(복합 스크립트 경로에서만, 글리프 id와 offset만 사용) + **ICU**(bidi, 줄바꿈 반복자, 스크립트 판정, 인코딩 변환). 글리프는 `cairo_show_glyphs`로 그린다.
- 이미지 디코더: libpng, libjpeg-turbo, giflib, libwebp(서브모듈) + SVG-as-image.
- 정적 페이지는 소프트웨어 경로(캔버스 한 장에 `paintStackingContext` 한 번)로 그려진다. mask·3D transform·`will-change`·transform transition이 있을 때만 스태킹 컨텍스트별 그래픽 버퍼와 합성 경로를 탄다(C1.9).

---

# 2. 참고할 알고리즘

세 부분으로 나뉜다. 각 부분 머리에 표기 규칙이 있다 — 2A는 처음 등장한 뒤 파일 이름만(`HTMLTreeBuilder.cpp:1917`), 2B는 같은 문장에서 직전 인용과 같은 파일이면 `:줄`만 적는다. 소절 제목 일부는 조사 지시문의 영어 제목을 그대로 두었다(검색 편의).

각 소절은 (1) 구현 위치, (2) 이 엔진에서의 동작 방식(자료구조·패스), (3) 명세 대비 단순화·편차, (4) 코드가 명시적으로 처리하는 엣지 케이스 순으로 적는다. “없다/미지원”이라고 적은 항목 중 일부는 “해당 코드를 찾지 못했다”가 근거다 — 그런 곳은 추정으로 표시했고 각 부분 끝의 미확인 목록에 모았다.

## 2A. HTML 파싱 · CSS 파싱 · 선택자 매칭 · 캐스케이드

기준 소스: `refs/starfish-cpp` (핀 커밋 6a578894). 모든 `file:line`은 저장소 루트 기준이며 grep/sed로 직접 확인한 값이다.
직접 확인하지 못하고 코드 구조에서 추론한 내용은 **추정**으로 표시했다.

표기: `HTMLTreeBuilder.cpp` = `src/core/dom/parser/HTMLTreeBuilder.cpp`, 스타일 파일 = `src/core/style/…`. 처음 등장할 때만 전체 경로를 쓴다.

---

## A1. HTML tokenizer and tree builder

### A1.1 출처와 라이선스 (헤더 원문 기준)

**Samsung 헤더는 LGPL 2.1-or-later다**(Apache가 아니다. 종합은 5절). 파서 파일의 Samsung 블록 원문은 "Copyright (c) 2016-present Samsung Electronics Co., Ltd … GNU Lesser General Public License … version 2.1 of the License, or (at your option) any later version"이다. 저장소 루트 `COPYRIGHT`는 "Copyright (c) 2021 Samsung Inner Source, Lightweight Web Engine. All Rights Reserved."이고, 루트에 `LICENSE.Apache-2.0`, `LICENSE.BSD-2-Clause`, `LICENSE.BSD-3-Clause`, `LICENSE.LGPL-2.1+`, `LICENSE.MIT`, `LICENSE.ICU` 등이 함께 있다.

HTML 파서는 Blink/WebKit 파서에서 온 코드다. 각 파일은 2-clause BSD 헤더("Redistribution and use in source and binary forms … THIS SOFTWARE IS PROVIDED BY APPLE INC. ``AS IS'' …") 뒤에 Samsung LGPL 블록이 붙는다.

| 파일 (`src/core/dom/parser/`) | BSD 저작권 표기 |
|---|---|
| `HTMLTokenizer.cpp` | Apple 2008, Torch Mobile 2009, Google 2010 |
| `HTMLTokenizer.h`, `HTMLEntityParser.h` | Apple 2008, Google 2010 |
| `HTMLEntityParser.cpp`, `MarkupTokenizerInlines.h` | Apple 2008, Torch Mobile 2009, Google 2010 |
| `InputStreamPreprocessor.h` | Apple 2008, Torch Mobile 2009, Google 2013 |
| `HTMLTreeBuilder.{h,cpp}`, `HTMLConstructionSite.{h,cpp}`, `HTMLElementStack.{h,cpp}` | Google 2010, Apple 2011 |
| `HTMLFormattingElementList.{h,cpp}`, `HTMLEntitySearch.{h,cpp}`, `HTMLEntityTable.{h,cpp}`, `HTMLEntityNames.inc`, `HTMLInputStream.h`, `HTMLParser.cpp` | Google 2010 |
| `HTMLToken.h`, `AtomicHTMLToken.h`, `HTMLElementLookupTrie.{h,cpp}` | Google 2013 |
| `HTMLParserIdioms.{h,cpp}` | Apple 2010 |
| `HTMLStackItem.{h,cpp}` | "Copyright (C) 2012 Company 100, Inc." |
| `HTMLParser.h`, `PreloadScanner.{h,cpp}` | Samsung 단독 (LGPL 2.1+) |

스타일 쪽 출처(A2~A4 공통):

- `CSSParser.cpp`: Samsung + "(C) 1999-2003 Lars Knoll (knoll@kde.org)" + Apple 2004-2012 ("GNU Library General Public License … version 2.1 … or any later version") **그리고** 두 번째 블록 "***** BEGIN LICENSE BLOCK ***** Version: MPL 1.1/GPL 2.0/LGPL 2.1 … The Original Code is mozilla.org code … Netscape Communications Corporation … Contributor(s): Daniel Glazman, L. David Baron, Boris Zbarsky". 즉 JSCSSP(JS로 쓴 CSS 파서) 포팅이며, 주석으로 남은 `this._createJscsspDeclarationFromValuesArray`, `new jscsspComment()`가 이를 뒷받침한다.
- `StyleSelectorMatching.cpp`, `Style.cpp`, `CSSStyleValuePair.cpp`, `CSSStyleValueParser.cpp`, `StylePropertyApplier.cpp`: Samsung + Lars Knoll 1999-2003, Waldo Bastian 1999, Andreas Schlapbach 2001, Dirk Mueller 2001-2003, Apple 2002–2010, David Smith 2008, Google 2010 (KHTML/WebKit 계열 LGPL).
- `AncestorSelectorFilter.cpp`: Samsung 2018 + WebKit `SelectorFilter` 계열 표기(Lars Knoll 1999, Apple 2005-2011, Code Aurora Forum 2011, RIM 2011, Google 2012 등).
- `MediaQueryEvaluator.cpp`: BSD 2-clause "Copyright (C) 2006 Kimmo Kinnunen <kimmo.t.kinnunen@nokia.com>", Apple 2013, Intel 2013 + Samsung 2017. `MediaQuery.cpp`: Samsung LGPL + Kimmo Kinnunen 2005/2006, Nokia 2010.
- `Unit.h`: BSD Apple 2003/2006/2007 + Nokia 2005 + Samsung 2016. `Length.h`, `CalcData.cpp`: Samsung 단독.

### A1.2 입력, 인코딩, 파서 구동

**스트리밍이 아니다.** 응답 바이트를 전부 `m_buffer`에 모은 뒤(`src/core/dom/builder/html/HTMLDocumentBuilder.cpp:544` `didDataReceived`) 한 번에 디코딩해 `String*` 전체를 `HTMLParser` 생성자에 넘긴다(`src/core/dom/parser/HTMLParser.h:38`, `:51`; `HTMLDocumentBuilder.cpp:823` `parseSource`).

인코딩 결정 순서 (`HTMLDocumentBuilder.cpp:633` `decodeDocument`):

1. BOM (`:331` `sniffBOM`): `EF BB BF`→UTF-8, `FF FE`→UTF-16LE, `FE FF`→UTF-16BE.
2. HTTP `Content-Type`의 `charset`.
3. text/html(또는 essence가 빈 경우)이면 `declaredHTMLEncoding` (`:240`): `<\0?\0x\0`→UTF-16LE, `\0<\0?\0x`→UTF-16BE, 그다음 meta prescan `metaEncoding` (`:172`), 그다음 `<?xml encoding=`.
4. 같은 origin의 부모 문서 charset(UTF-16 제외).
5. ICU 감지(ucsdet). UTF-8로 감지됐는데 `validUTF8`(`:298`)이 실패하면 windows-1252.

스펙 대비 차이:

- meta prescan이 **버퍼 전체**를 훑는다. 스펙의 1024바이트 제한이 없다. 주석 건너뛰기, `charset=`, `http-equiv=content-type`+`content`(`:88` `encodingFromMetaContent`), UTF-16→UTF-8 치환, x-user-defined→windows-1252는 구현돼 있다.
- 파싱 중 `<meta charset>`을 만나 재디코딩하는 "change the encoding" 경로는 없다(전부 사전 결정).
- 디코딩은 ICU `ucnv` (`src/core/util/TextConverter.h:33`, `TextConverter.cpp:290` `ucnv_open`, `:334` ucsdet).

구동 루프 (`src/core/dom/parser/HTMLParser.cpp:118` `parseStep`):

```
loop:
  if treeBuilder.hasParserBlockingScript(): executeBlockingScript()  // :91, 멈춰야 하면 return
  if !tokenizer.nextToken(input, token): 
      if shouldEnd: markEndOfFile(); 계속 … 최종적으로 endParse()   // :76
      break
  AtomicHTMLToken atomic(token); treeBuilder.constructTree(&atomic)
```

- `executeBlockingScript`(`:91`)는 `InsertionPointRecord`로 입력 스트림을 둘로 쪼개고 `takeScriptToProcess()`로 받은 스크립트를 실행한다. `document.write`가 쓴 텍스트는 현재 삽입 지점 앞쪽에 들어간다(`HTMLInputStream.h`의 `insertAtCurrentInsertionPoint`).
- EOF는 스트림 끝에 `"\0"`을 붙이고 닫는 방식(`markEndOfFile`)이며, 닫힌 스트림 끝의 NUL을 EOF로 해석한다(`kEndOfFileMarker = 0`).
- `endParse`(`:76`): flush → `finished` → detach → readyState interactive → DOMContentLoaded.
- `document.write`: `src/core/dom/Document.cpp:615`. XML 문서나 throw-on-dynamic-markup 카운터가 있으면 InvalidStateError, 파서가 없으면 암묵적 `open()`, 이후 `insertAtCurrentInsertionPoint` + `parser->parseStep(false)`(`:668`). `Document::close`는 `:577`.
- 프리로드 스캐너(`PreloadScanner.cpp:28`, `HTMLDocumentBuilder.cpp:733`에서 생성): 문자 단위로 `<script`/`<link`를 찾고 script 태그만 `HTMLTokenizer`로 다시 토크나이즈한다. async/defer/module은 건너뛴다. 스펙의 speculative parser가 아니라 단순 스캔이다.
- XML 전용 파서는 없다. `application/xhtml+xml` 등도 이 HTML 토크나이저로 읽고, 그 모드에서는 모든 텍스트 상태에서 `<![CDATA[`를 인식한다(`HTMLTokenizer.h:215` 주석: "XML content (e.g. application/xhtml+xml) is tokenized with this HTML tokenizer, so in that mode "<![CDATA[" is recognized in every text state").

### A1.3 입력 전처리

`src/core/dom/parser/InputStreamPreprocessor.h:55`:

- CR→LF, CRLF는 `m_skipNextNewLine` 플래그로 LF 하나로 합친다.
- NUL: `shouldSkipNullCharacters()`가 참이면(Data/RCDATA/RAWTEXT 상태이고 `forceNullCharacterReplacement`가 꺼진 경우, `HTMLTokenizer.h:233`) **버린다**. 그 외에는 U+FFFD로 바꾼다. 트리 빌더가 TextMode이거나 foreign content일 때 `forceNullCharacterReplacement`를 켠다(`HTMLTreeBuilder.cpp:410` `constructTree`).
- 서로게이트/noncharacter 필터링은 하지 않는다(FIXME 주석).

### A1.4 토크나이저

- 상태 enum: `HTMLTokenizer.h:60`, **71개 상태**. 본체는 `HTMLTokenizer.cpp:237` `nextToken`의 거대한 `switch` + `goto`다. 매크로는 `MarkupTokenizerInlines.h`의 `BEGIN_STATE`(case+라벨), `RECONSUME_IN`, `ADVANCE_TO`, `SWITCH_TO`.
- 2018년 이전 스펙 상태 모델이다. named-character-reference 계열 상태와 comment-less-than-sign 계열 상태가 없고, 문자 참조는 별도 함수(`HTMLEntityParser`)를 호출한다.

| 그룹 | 상태 (시작 줄, `HTMLTokenizer.cpp`) |
|---|---|
| 데이터/텍스트 | Data :266, CharacterReferenceInData, RCDATA :295, CharacterReferenceInRCDATA, RAWTEXT :319, ScriptData :332, PLAINTEXT :345 |
| 태그 | TagOpen :355, EndTagOpen, TagName |
| RCDATA/RAWTEXT 종료 태그 | 각 3개 (LessThanSign, EndTagOpen, EndTagName; RCDATALessThanSign :427) |
| script data | LessThanSign, EndTagOpen, EndTagName, Escape 계열 8개(:668~), DoubleEscape 계열 6개(:825~) |
| 속성 | BeforeAttributeName :940 … SelfClosingStartTag, CharacterReferenceInAttributeValue :1130 |
| 주석 | BogusComment :1197, ContinueBogusComment(스펙에 없는 내부 상태), MarkupDeclarationOpen :1217, CommentStart :1259 외 5개 |
| DOCTYPE | DOCTYPE :1369 외 15개 + BogusDOCTYPE |
| CDATA | CDATASection :1734 + 내부 bracket 상태 2개 |

토큰 표현:

- `HTMLToken` (`HTMLToken.h:75`): 타입 `Uninitialized/DOCTYPE/StartTag/EndTag/Comment/Character/EndOfFile`(`:77`). 데이터 버퍼는 `HTMLTokenString = GatherableString<256>`(`:73`). 속성은 이름/값 UTF-32 문자열. DOCTYPE 데이터는 `:52`.
- 문자 토큰은 버퍼에 모았다가 `<`를 만나면 한 번에 내보낸다(문자 하나당 토큰 하나가 아니다).
- `AtomicHTMLToken` (`AtomicHTMLToken.h:54`, 생성자 `:135`): 태그 이름을 `lookupHTMLTag`(`HTMLElementLookupTrie`)로 찾고 없으면 atomize한다. 중복 속성은 `initializeAttributes`(`:285`)에서 첫 번째만 남긴다(O(N²) 비교).
- 종료 태그 버퍼링: `isEndTagBufferingState`(`:80`), `flushBufferedEndTag`(`:201`), `isAppropriateEndTag`(`:1817`).
- `parseError()`(`:1834`)는 **빈 함수**다. 파스 에러를 수집하거나 보고하지 않는다.

문자 참조 (`HTMLEntityParser.cpp:164` `consumeHTMLEntity`):

- 내부 상태 Initial/Number/MaybeHexLowerCaseX/MaybeHexUpperCaseX/Hex/Decimal/Named.
- named: `consumeNamedEntity`(`:108`)가 `HTMLEntitySearch`(`HTMLEntitySearch.cpp:135` `advance`)로 정렬 테이블을 한 글자씩 좁히는 이진 탐색. 테이블은 `HTMLEntityNames.inc`의 `HTML_ENTITY` 매크로로 만든 2231개 항목(`HTMLEntityTable.cpp`), 첫 글자별 오프셋 표 포함.
- 속성 값 안의 레거시 규칙(세미콜론 없이 끝나고 다음 글자가 영숫자나 `=`이면 디코드하지 않음)은 `:153`.
- **차이**: `appendLegalEntityFor`(`:58`)는 0, 0x10FFFF 초과, 서로게이트만 U+FFFD로 바꾼다. **0x80–0x9F의 Windows-1252 재매핑이 없다**(`&#150;`가 en dash가 되지 않는다).

### A1.5 트리 빌더: 삽입 모드

`HTMLTreeBuilder.h:164` enum `InsertionMode`, **21개**:

InitialMode, BeforeHTMLMode, BeforeHeadMode, InHeadMode, InHeadNoscriptMode, AfterHeadMode, TemplateContentsMode, InBodyMode, TextMode, InTableMode, InTableTextMode, InCaptionMode, InColumnGroupMode, InTableBodyMode, InRowMode, InCellMode, AfterBodyMode, InFramesetMode, AfterFramesetMode, AfterAfterBodyMode, AfterAfterFramesetMode.

- **InSelect / InSelectInTable 모드가 없다.** select는 in-body에서 처리한다: `select` 시작 태그 `HTMLTreeBuilder.cpp:1290`, `option` `:1302`, `optgroup` `:1316`, `hr` `:1246`, `input`이 scope 안의 select를 닫는 처리 `:1216`. fragment 컨텍스트가 select인 경우는 `isSelectFragmentContext`(`:1885`)로 가른다. `select`는 일반 scope marker에 들어 있다(`HTMLElementStack.cpp:62` `isScopeMarker`). 최신 스펙(customizable select 이후 in-select 모드 제거)과 비슷한 형태다.
- `InHeadNoscriptMode`는 사실상 도달 불가다. `processStartTagForInHead`(`:3071`)의 noscript 분기가 `if (true)`로 RAWTEXT 처리, 즉 **scripting이 항상 켜진 것으로 가정**한다.

주요 함수 (`HTMLTreeBuilder.cpp`):

| 함수 | 줄 | 메모 |
|---|---|---|
| `constructTree` | 410 | foreign content 분기, 토크나이저 플래그 설정, `executeQueuedTasks` |
| `processToken` | 437 | 토큰 타입별 디스패치 |
| `processDoctypeToken` | 474 | |
| `processStartTagForInBody` | 1009 | body :1031, frameset :1043, form :1104, plaintext :1121, button :1129, a :1141, nobr :1162, image→img :1200, textarea :1258, math :1345, svg :1353 |
| `processStartTagForInTable` | 1463 | |
| `processStartTag` | 1541 | 모드별 switch |
| `processAnyOtherEndTagForInBody` | 1892 | "any other end tag" |
| `callTheAdoptionAgency` | 1917 | 아래 참고 |
| `resetInsertionModeAppropriately` | 2031 | |
| `processEndTagForInBody` | 2219 | form 종료 :2269 |
| `processEndTag` | 2431 | TextMode의 script 종료 :2600 |
| `processCharacterBuffer` | 2702 | 테이블 텍스트 :2789 |
| `processEndOfFile` | 2898 | |
| `defaultForInTableText` | 3053 | |
| `processStartTagForInHead` | 3071 | |
| `processGenericRCDATAStartTag` / `RawText` / `processScriptStartTag` | 3124 / 3135 / 3146 | 토크나이저 상태를 여기서 바꾼다 |
| `shouldProcessTokenInForeignContent` / `processTokenInForeignContent` | 3164 / 3205 | |

토크나이저 상태 전환은 트리 빌더의 `setState` 호출뿐이다(`:1125` plaintext, `:1263` textarea, `:2618`, `:3129`, `:3140`, `:3151`).

### A1.6 스택, 활성 포매팅 목록, 입양 알고리즘

- **열린 요소 스택** `HTMLElementStack` (`HTMLElementStack.h:57`): `ElementRecord`(`:62`; `HTMLStackItem*` + `m_next`)의 **단일 연결 리스트**, 꼭대기 `m_top`(`:181`), 깊이 `m_stackDepth`(`:191`), root/head/body 캐시 포인터. `HTMLStackItem`은 노드와 함께 토큰의 local name·속성·네임스페이스를 보관한다(재구성 때 요소를 다시 만들기 위함). `isSpecialNode`는 `HTMLStackItem.cpp:127`.
- scope 판정 (`HTMLElementStack.cpp`): `isScopeMarker` :62 (applet, caption, marquee, object, select, table, td, th, template, root), list item :85, table :92, table body :99, table row :108, foreign content :115, button :124. **MathML/SVG scope marker(mi, mo, foreignObject, desc, title …)는 주석 처리**돼 있다.
- `popCommon`(`:659`)이 pop 시점에 `top()->finishParsing()`을 호출한다.
- **활성 포매팅 요소 목록** `HTMLFormattingElementList` (`HTMLFormattingElementList.h:194` `GCVector<Entry> m_entries`; `Entry` `:62`는 마커 겸용; `Bookmark` `:116`). Noah's Ark: `kNoahsArkCapacity = 3`(`.cpp:58`), `append`(`:129`)가 `ensureNoahsArkCondition`(`:212`)을 부른다. `appendMarker` :146, `clearToLastMarker` :151, `closestElementInScopeWithName` :68, `swapTo` :112.
- **입양 알고리즘** `callTheAdoptionAgency` (`HTMLTreeBuilder.cpp:1917`): **outerIterationLimit = 8, innerIterationLimit = 3**. 스펙 단계 4–15가 주석으로 달려 있다. furthest block 탐색은 `HTMLElementStack.cpp:702` `furthestBlockForFormattingElement`.
- **재구성** `reconstructTheActiveFormattingElements` (`HTMLConstructionSite.cpp:1026`), 저장된 토큰으로 요소를 다시 만드는 `createElementFromSavedToken` :989.
- **implied end tags** `generateImpliedEndTags` :1056, 대상은 `hasImpliedEndTag`(`:87`): dd, dt, li, option, optgroup, p, rp, rt. **rb, rtc는 없다.**
- **foster parenting**: `findFosterSite` :1068, `shouldFosterParent` :1112, `fosterParent` :1119. 테이블 텍스트는 `processCharacterBuffer`에서 `m_pendingTableCharacters`(`HTMLTreeBuilder.h:316`)에 모으고, 공백이 아니면 `RedirectToFosterParentGuard`로 foster 삽입한다.

### A1.7 HTMLConstructionSite

`HTMLConstructionSite.cpp`:

- **DOM 깊이 제한** `maximumHTMLParserDOMTreeDepth = 512`(`:68`). 넘으면 `attachLater`(`:343`)가 자식을 형제로 붙인다.
- 작업 큐: `queueTask` :336, `executeQueuedTasks` :373. 삽입은 토큰 처리 끝에 일괄 실행한다.
- 텍스트 병합: `flushPendingText` :291. 한 Text 노드 길이는 `String::defaultLengthLimit = 1<<16`(`src/core/util/String.h:365`)로 자르되 style/script 안에서는 자르지 않는다.
- `insert()` :123은 부모가 template이면 `content()`로 돌린다.
- 요소 생성: `createElement` :934, `createHTMLElement` :965, `insertHTMLElement` :771, `insertSelfClosingHTMLElement` :780, `insertFormattingElement` :793, `insertScriptElement` :803(parser-inserted 표시), `insertForeignElement` :838, `insertTextNode` :860.
- head/form 포인터: `m_head`, `m_form`. `insertHTMLFormElement` :757. form 종료 태그는 `takeForm`을 쓴다(`HTMLTreeBuilder.cpp:2269`).
- **quirks 판정**: `setCompatibilityModeFromDoctype` :542. public id 접두사 전체 목록 → QuirksMode, XHTML 1.0 Frameset/Transitional 및 system id가 있는 HTML 4.01 Frameset/Transitional → LimitedQuirksMode, 그 외 NoQuirks. `insertDoctype` :681에서 forceQuirks면 quirks. `setCompatibilityMode` :529는 XML 문서를 항상 no-quirks로 둔다. 기본값은 `setDefaultCompatibilityMode` :518.

### A1.8 template, foreign content, fragment

- template: `processTemplateStartTag` :1376, `processTemplateEndTag` :1384, `processEndOfFileForInTemplateContents` :1407. 모드 스택은 `m_templateInsertionModes`(`HTMLTreeBuilder.h:312`).
- frameset: `m_framesetOk`(`HTMLTreeBuilder.h:297`), 처리 `:1043`.
- foreign content: `processTokenInForeignContent` :3205가 breakout 태그 목록을 처리하고, SVG `script` 종료 태그는 `m_scriptToProcess`를 세운다. 속성 보정은 `adjustForeignAttributes`(정의 `:668`)가 `xlink:*`만 다루고 **`xml:`/`xmlns` 매핑은 없다**. `adjustSVGAttributes`(`:697`)는 수작업 목록(viewBox, preserveAspectRatio, gradientUnits, spreadMethod …)이다. MathML 속성 보정은 `:1345` 근처에 "TODO adjustMathMLAttributes"로 남아 있다.
- SVG 태그 이름 대소문자 보정은 트리 빌더가 아니라 `SVGDocument::adjustSVGTagName`(`src/core/dom/svg/SVGDocument.cpp:67`)에서 하고 `createElement`가 호출한다.
- **fragment 파싱**: `HTMLParser.cpp:176` `fragmentParsingAlgorithm`. 트리 빌더 fragment 생성자(`HTMLTreeBuilder.cpp:314–350`)는 `html` 요소 대신 **DocumentFragment 자체를 스택 루트로 push**한다(`HTMLStackItem::ItemForDocumentFragmentNode`). template 컨텍스트면 TemplateContentsMode를 push하고, `resetInsertionModeAppropriately`를 돌리고, 가장 가까운 form 조상을 form 포인터로 둔다.
  - **스펙과 다른 점**: 컨텍스트 요소에 따른 토크나이저 초기 상태 설정을 하지 않는다. `updateStateFor`(`HTMLTokenizer.cpp:1784`)는 호출하는 곳이 없다. 그래서 `textarea.innerHTML = "<b>x"`나 `script`/`style`/`title` 컨텍스트에서도 Data 상태로 시작한다.
  - 호출처: `src/core/dom/Element.cpp:2074`, `:2083`(innerHTML), `:2119`(outerHTML), `:2166`(insertAdjacentHTML), `ShadowRoot.cpp:81`, `HTMLTemplateElement.cpp:105`, `Range.cpp:1195`.

### A1.9 구현되지 않은 것 (포팅 시 주의)

| 항목 | 근거 |
|---|---|
| HTML integration point, MathML text integration point | `HTMLElementStack.cpp:319` `isHTMLIntegrationPoint`, `:302` `isMathMLTextIntegrationPoint`가 **항상 false** (원 코드는 주석 처리). foreignObject/desc/title/annotation-xml 안의 HTML이 스펙대로 처리되지 않는다 |
| in-select 계열 모드 | enum에 없음 (A1.5) |
| 컨텍스트별 토크나이저 초기 상태 | A1.8 |
| Windows-1252 숫자 참조 재매핑 | A1.4 |
| 파스 에러 보고 | `HTMLTokenizer.cpp:1834`, `HTMLTreeBuilder.cpp:3355` 둘 다 빈 함수 |
| self-closing 플래그 acknowledge | 없음 |
| declarative shadow DOM | `shadowroot` 문자열이 파서에 없음 |
| `dialog`/`search` 전용 처리 | 트리 빌더에 없음. `main`만 `:1077`, `:2251` |
| `isindex` | 헤더 선언만 있고 구현 없음 |
| rb/rtc implied end tag | A1.6 |
| MathML 속성 보정, `xml:`/`xmlns` foreign 속성 | A1.8 |
| meta prescan 1024바이트 제한, 재디코딩 | A1.2 |
| 생성 시점 form 연결 | `createHTMLElement`(`:965`)가 `m_form`을 넘기지 않음. form owner는 다른 곳에서 정해진다(**추정**) |

---

## A2. CSS tokenizer/parser, shorthand expansion, value representation, unit resolution

### A2.1 스캐너와 토큰

CSS Syntax Level 3 토크나이저가 아니라 **JSCSSP 계열의 수제 스캐너**다.

- `class CSSScanner` (`src/core/style/CSSParser.cpp:360`), 문자열 위를 직접 걷는다. `nextToken` :773.
- 토큰 타입 (`src/core/style/CSSParser.h:2013`~, `class CSSToken` `:1711` 안): NULL, WHITESPACE, STRING, COMMENT, NUMBER, IDENT, FUNCTION, ATRULE, INCLUDES(`~=`), DASHMATCH(`|=`), BEGINSMATCH(`^=`), ENDSMATCH(`$=`), CONTAINSMATCH(`*=`), SYMBOL, DIMENSION, PERCENTAGE, HEX, SGML_COMMENT(`<!--`/`-->`).
  - 스펙의 url-token, bad-string, bad-url, unicode-range, CDO/CDC 구분, delim/colon/comma 개별 토큰이 없다. 구두점은 전부 SYMBOL이다.
  - FUNCTION 토큰 값은 여는 괄호를 포함한다(`"selector("`처럼 비교, `CSSParser.cpp:3422`).
- 토큰 문자열은 `CSSTokenString = GatherableString<24>`(`CSSParser.h:1709`), 토큰 객체는 풀에서 재사용한다.
- 이스케이프 `gatherEscape` :479: 16진수 최대 6자리. **뒤따르는 공백 하나는 정확히 6자리를 읽었을 때만 먹는다**(스펙은 자릿수와 무관하게 먹는다). 이스케이프된 EOF는 U+FFFD.
- 식별자 `gatherIdent` :521 / `parseIdent` :551, URL `parseURL` :572, 주석 `parseComment` :613, 숫자 `parseNumber` :634(단위는 `CSSStyleLookupTrie::lookupUnitType`, `:660`), 문자열 `parseString` :706, at-keyword `parseAtKeyword` :766.
- 주석은 COMMENT 토큰으로 나오고 파서의 `getToken`(`:1009`)이 옵션에 따라 건너뛴다.

### A2.2 규칙 파싱

`class CSSParser` (`CSSParser.h:2198`). 재귀 하강 + 수동 backtracking(`preserveState/restoreState/forgetState`, `CSSParser.cpp:1049–1064`).

- 진입: `parseStyleSheet` :4301 → `parseRules` :4367. 시트는 지연 파싱된다(`src/core/style/CSSStyleSheet.cpp:203` `parseSheetIfneeds`: 소스 문자열이 남아 있으면 파싱하고 문자열을 비운다).
- 스타일 규칙 `parseStyleRule` :2866: 셀렉터 리스트를 파싱하고 선언 블록을 `parseStyleDeclarations`(`:2789`)로 읽는다. **콤마로 나뉜 셀렉터마다 `StyleRule`을 하나씩 만들고 선언 객체는 공유한다**(`:2923–2924`의 `rules.push_back(new StyleRule(std::move(*list[i]), declarations))`). 즉 `StyleRule` 하나 = complex selector 하나.
- 선언 `parseDeclaration` :2481, 값 수집 `parseDefaultPropertyValue` :2386.
- 중첩 한도: `kMaxNestingDepth = 32`(셀렉터·@supports 중첩, `CSSParser.h:2421`), `kMaxBlockNestingDepth = 256`(`CSSParser.h:2494`). 256을 넘는 @media/@supports 중첩은 버린다.

**처리하는 at-rule** (`parseRules`의 `:4413–4443`):

| at-rule | 줄 | 처리 |
|---|---|---|
| `@charset` | :4314 / `parseCharsetRule` :2993 | 소문자 정확 일치만 인정. 인코딩에는 쓰지 않는다(이미 디코딩된 문자열) |
| `@import` | :4415 / :3106 | 허용 구간(`AllowImportRules`)에서만 |
| `@media` | :4420 / :3058 | |
| `@font-face` | :4425 / :3160 | |
| `@supports` | :4427 / :3213 | |
| `@counter-style` | :4429 / :3968 | |
| `@namespace` | :4432 / :4116 | 다른 규칙보다 앞에서만 |
| `@keyframes` | :4440 / :4225 | 안쪽 at-rule은 전부 버림 |
| `@property` | :4442 / :4031 | |

그 외는 `addUnknownAtRule`(`:2937`)로 건너뛴다. **`@layer`, `@container`, `@page`, `@scope`, `@starting-style`은 `src/core/style`에 문자열 자체가 없다 → 미지원**(규칙 전체가 무시된다).

에러 복구:

- 선언이 실패하면 상태를 되돌리고 블록 깊이 0의 다음 `;`까지(또는 `}`를 되돌려 놓고) 건너뛴다. `{([`와 함수 괄호 깊이를 센다.
- `!important`: `!` 뒤 ident `important` 다음이 `;`/`}`/EOF가 아니면 선언을 버린다.
- 값 안에서 닫는 괄호가 짝이 안 맞으면 빈 값 → 선언 폐기.
- 비 ASCII 속성 이름은 로그만 남기고 버린다.
- **주의할 편차**: `url(` 안의 따옴표 문자열 오류는 `ErrorFounded`를 반환하고 `parseRules`가 **시트의 나머지 전체를 처리하지 않는다**. 주석 원문: "If quoted <string> 'url()' contains an error, we do not need to process the contents of the remaining stylesheet." 스펙은 해당 선언만 버린다.

**CSS Nesting**은 파싱 시점에 풀어 쓴다(`CSSParser.h:2303` 주석: "Nested selectors are desugared at parse time"). `parseNestedStyleRule` :2663, `combineNestedSelectorBranch` :1780, `nestingContextFor` :1727, `currentTokenStartsNestedRule` :2615. 중첩 규칙 앞에 있던 부모 선언은 `std::rotate`로 중첩 규칙보다 앞 순서의 `StyleRule`로 끼워 넣고 새 선언 객체를 시작한다(`CSSParser.cpp:2651`). 최상위 `&`는 `:scope`가 된다. 부모×자식 셀렉터 곱으로 폭증하므로 구현 한도를 둔다(같은 함수의 주석).

### A2.3 값 파이프라인 (3단계 재토큰화)

구조적으로 가장 특이한 부분이다. 값은 토큰 트리로 보관되지 않는다.

1. `parseDeclaration`이 값 토큰들을 **문자열로 다시 이어 붙인다**(`combineAndTrimTokenValues` :2462).
2. `CSSStyleDeclaration::setProperty<T>(name, value, isImportant, …)` (`src/core/style/CSSStyleDeclaration.h:111`) → `lookupName`(`CSSStyleDeclaration.cpp:2256`): `--`로 시작하면 CustomProperty, 아니면 ASCII 소문자화 후 `CSSStyleLookupTrie::lookupCSSStyle`.
3. `setPropertyInternal`(`:2572`)이 속성 종류로 분기한다: shorthand(`isShorthandProperty` :2320, 처리 `:2529`), sticky(`isStickyProperty` :2336, 처리 `:2551`), longhand(`:2476`).
4. longhand는 `tokenizeCSSValue`(`:1714`)로 문자열을 **다시** 쪼갠다: 괄호·따옴표 밖의 공백과 `,`에서 분리, 대소문자 구분 속성이 아니면 소문자화, `url(...)`/`var(...)`/함수는 한 토큰, EOF에서 열린 함수는 닫아 준다.
5. 토큰 하나짜리 `inherit/initial/unset/revert`는 `updateValueCommon`(`src/core/style/CSSStyleValueParser.cpp:209`), 그 외는 `updateValueForAttributeBasic`(`:178`)의 매크로 switch가 속성별 `updateValue<Name>(document, tokens)`를 부른다. `var()`가 있으면 `updateValueVarReferences`(`:196`)가 원문 문자열을 `VarFunctionValueKind`로 저장한다.

포팅 관점: 표준 component-value 파서로 바꾸는 편이 낫지만, 공백/콤마 분리 규칙과 소문자화가 속성별 파서의 전제이므로 동작 호환을 원하면 4단계의 분리 규칙을 그대로 옮겨야 한다.

### A2.4 값 저장: CSSStyleValuePair

`src/core/style/Style.h:1274` `class CSSStyleValuePair`:

- `KeyKind`(`:1279`) 9비트(`m_keyKind : 9`, `:3267`), `ValueKind`(`:1290`) 8비트(`:3268`), `m_flagImportant : 1`, 그리고 `union ValueData`(`:2293`).
- ValueKind 종류: Initial, Inherit, Unset, Revert, Length, Percentage, Auto, None, Number, Int32, Angle, Time, Normal, String/AtomicString/Keyword, Color/NamedColor/UnresolvedColor, Url, Calc, 속성별 enum kind 다수(DisplayValueKind 등), ValueListKind, ValuePairKind, TransformFunctions, TimingFunction, Attr, CounterFunction, Rect, ClipPathShape, GridTemplateUnits/Areas, GradientValueKind, FilterFunction, FontFaceSrcData, VarFunctionValueKind, PendingInsetShorthand 등.
- 선언 블록은 `GCAtomicVector<CSSStyleValuePair> m_cssValues`. **키당 항목 하나**이고 같은 키를 다시 쓰면 제자리에서 교체한다(`addCSSValuePair`, `CSSStyleDeclaration.cpp:1913`). 따라서 한 블록 안의 선언 순서는 "처음 등장한 위치"로 고정되고, 같은 속성의 normal/important 두 선언이 공존하지 못한다(**추정**: 교체 조건의 important 처리까지는 읽지 않았다).
- 커스텀 속성은 별도 `MutablePropertyValueList m_cssCustomValues`에 **원문 문자열**로 저장한다(`setCustomProperty` :1694).

속성 목록의 정본은 `Style.h`의 X-매크로다:

| 매크로 | 줄 | 개수 |
|---|---|---|
| `FOR_EACH_STYLE_ATTRIBUTE_BASIC` | :813 | 232 |
| `FOR_EACH_STYLE_ATTRIBUTE_STICKY` | :1059 | 16 (d, font-family, src, unicode-range, transition-*, animation-*) |
| `FOR_EACH_STYLE_ATTRIBUTE_SHORTHAND` | :1080 | 55 |
| `FOR_EACH_STYLE_ATTRIBUTE_TOTAL` | :1137 | **303** (+ Unknown, CustomProperty) |

BASIC에는 SVG 기하 속성(x, y, cx, cy, r, rx, ry …), grid-*, mask-*, 논리 속성, `all`이 들어 있다. `font-variant`, `font-stretch`, `writing-mode`는 목록에 없다.

속성 이름 탐색 "trie": `src/core/style/CSSStyleLookupTrie.cpp:25` `lookupCSSStyle`. 실제로는 **길이 switch + memcmp 사슬**이다. `-webkit-` 별칭(flex*, mask*, order, transform, transition, align-*, box-orient, line-clamp)을 같은 KeyKind로 매핑한다(`:744–:1512`). 단위 탐색은 `lookupUnitType` :3034, CSSOM camelCase용 `lookupCSSStyleCamelCase`가 따로 있다.

### A2.5 shorthand 전개

전부 `CSSStyleDeclaration.cpp`에 손으로 쓴 파서다. 파싱 시점에 longhand로 풀어 저장한다(단, `var()`가 있으면 shorthand 전체를 VarFunction으로 저장했다가 적용 시점에 푼다).

| shorthand | 파서 / setter |
|---|---|
| `background` | `parseBackgroundShorthand` :375 / `setBackground` :3018 |
| `font` | `parseFontShorthand` :1182 / `setFont` :4730 |
| `border` | `parseBorderShorthand` :728 / `setBorder` :3327, `setBorderTop` :4016 … |
| `border-color/style/width` | :3887 / :3932 / :3977 |
| `border-radius` | `setBorderRadius` :4287 |
| `border-image` | :850 / `setBorderImage` :4439 |
| `margin`, `padding`, `inset` | `setFourSidedShorthandProperty` :1111 (:4949, :5837, :4907) |
| `flex` / `flex-flow` | :995 / :4573, :1058 / :4608 |
| `list-style` | :1289 / :4853 |
| `outline` | :5115 |
| `overflow` | :1353 / :5464 |
| `text-decoration` | :6252 |
| `transition` / `animation` | :1385 / :6510, :1462 / :6648 |
| `gap`, `grid-template`, `columns`, `column-rule` | :6905, :6083, :5191, :5297 |
| `text-wrap`, `white-space` | :5651, :5737 |
| `mask` | `parseMaskShorthand` :248 / `setMask` :6755 |
| 논리 shorthand | `setLogicalBoxShorthand` :5000, `setLogicalInset` :5537, `setLogicalBorderSides` :3773 |
| `background-position` | `parseUnitPositionShorthand` :3128 |

`background` 전략: `,`와 `/`를 구분자로 토큰화 → `var` 포함이면 통째로 보관 → CSS-wide 키워드면 모든 longhand에 전파 → 아니면 `,`로 레이어를 나누고 레이어마다 탐욕 루프. 먼저 2토큰짜리 position / repeat(또는 `/` 뒤 size)를 시도하고, 실패하면 1토큰을 image → position → repeat → attachment → origin(box) → clip(box) → color 순으로 시도한다. color는 마지막 레이어에서만 허용, 레이어당 토큰 1..11개. 결과는 color, image, repeat-x, repeat-y, position-x, position-y, size, attachment, origin, clip 10개 longhand로 간다(`addBackgroundCSSValuePairs` :120, 레이어 누적 `addMultiValueToOwner` :1094).

`font` 전략: `[font-style | font-weight]* font-size[/line-height] font-family`. style/weight는 size 앞에서만, size와 family는 필수. variant/stretch는 "UNSUPPORTED" 주석으로 빠져 있다. 시스템 폰트 키워드(`caption` 등)는 보이지 않았다(**추정: 미지원**).

### A2.6 커스텀 속성과 var()

- 치환은 **캐스케이드 적용 시점**이다: `StyleResolver::apply`(`src/core/style/StylePropertyApplier.cpp:667`)가 `VarFunctionValueKind`를 만나면 `resolveVarValue`(`CSSStyleValueParser.cpp:556`)를 불러 치환된 텍스트를 그 속성으로 **다시 파싱**한 임시 `CSSStyleDeclaration`을 받아 적용한다.
- 치환 본체 `resolveVarReferencedValue` :323 / :384는 `CSSVariableSyntaxTreeBuilder::build/generateStyle`를 쓴다. 조상 값은 별도 상속 맵이 아니라 **rendering parent를 따라 올라가며 찾는다**(`StyleSelectorMatching.cpp`의 "Gather all css custom properties" 주석).
- 순환 감지 `VarCycleDetector`(`Style.h:4170`): 치환은 결정적이므로 이전 패스와 같은 결과가 다시 나오면 순환이다. Brent 알고리즘으로 이전 결과 하나만 보관하고(패스 수가 2의 거듭제곱일 때 갱신), `kMaxVarSubstitutionDepth = 256`(`Style.h:4164`) 패스를 넘어도 순환으로 본다. 치환 길이 한도 `kMaxVarSubstitutionLength = 1 << 20`. 순환·무효면 `unset`처럼 파싱한다.
- 재파싱 캐시 `parseResolvedVarValue` :509: (텍스트 FNV-1a, keyKind, important) → 파싱된 선언. 항목 1024개 또는 텍스트 1MiB를 넘으면 통째로 비운다.
- `@property`: `registeredProperty()`(`src/core/style/Style.cpp:2562`)로 조회하고 `inherits()`만 캐스케이드에서 쓴다. shadow tree 안의 `@property`는 등록하지 않는다(`Style.cpp:2290` `addToRuleSet`의 "shortcut:" 주석).

### A2.7 calc()

- 지원 함수: `calc`, `min`, `max`, `clamp`만(`src/core/style/CalcData.h:289` `Type` kCalc/kMax/kMin/kClamp). round/mod/sin 등은 보이지 않는다.
- 표현: `CalcData`(`:287`) = 항(term)의 합, `CalcTerm`(`:241`) = 값들의 곱/나눗셈 사슬. 값 종류 `CalcValueType::ValueKind`(`:32`): kNone, kInvalid, kNumber, kLength, kAngle, kTime, kPercentage, kCalcData(중첩).
- 파서 `parseCalc`(`CSSStyleValueParser.cpp:2616`, 재귀, `kMaxCalcNestingDepth = 64` `:2614`), `updateValueUnitCalc` :2893.
- 평가 `CalcData::computedLength`(`src/core/style/CalcData.cpp:722`), specified 직렬화 `:629`.

### A2.8 길이, 단위, 숫자 타입

- 인식 단위(`lookupUnitType`): q, s, ch, cm, em, ex, fr, hz, in, mm, ms, pc, pt, px, vh, vw, deg, dpi, dvh, khz, rad, rem, dpcm, dppx, grad, turn, vmax, vmin. **lh, rlh, svh, lvh, vi, vb, cq*는 없다.** enum은 `Style.h:78` `UnitType`.
- `CSSLength`(`src/core/style/CSSLength.h:33`)는 specified 단위를 유지하고, `CSSLength::toLength`(`CSSLength.cpp:150`)에서 절대 단위를 px로 바꾼다. 계수는 `src/core/style/UnitHelper.h:26–31`: 1in = 96px, 1cm = 96/2.54px, pt = in/72, pc = in/6, Q = mm/4.
- `Length`(`src/core/style/Length.h:33`) 타입: Auto, Percent, Fixed, Ex, Em, Rem, Ch, Vw, Vh, Dvh, Vmin, Vmax, InheritableNumber(line-height 숫자), Calc, FitContent, MinContent, MaxContent. 페이로드는 `float` 또는 `CalcData*`.
- 상대 단위 해소 `Length::changeToFixedIfNeeded`(`src/core/style/Length.cpp:31`): em×현재 font-size, ex×x-height 비율(폰트 없으면 0.5em), ch = "0" 폭 측정(없으면 0.5em), rem×루트 font-size, 뷰포트 단위는 `viewportPercentValue`(dvh = vh와 동일). 뷰포트 단위를 쓰면 `m_seenViewPortUnitInStyle`을 세워 리사이즈 때 재계산 대상이 된다.
- **Percent는 레이아웃까지 Percent로 남는다.** 값은 0..1 배율로 저장한다(예: `Length(Length::Percent, 1.0)` = 100%, `Style.cpp:248` `resolveStyle`의 fullscreen 처리).
- 숫자 타입: 스타일 값은 `float`. 레이아웃은 `LayoutUnit`(`src/core/layout/LayoutUtil.h:142`), **1/64 고정소수점 int**(`kFixedPointDenominator = 64`, `:136`).
- border 폭 반올림 `roundBorderWidth`(`Length.h:98`): 0 < w < 1이면 1, 아니면 +0.01 후 버림.

### A2.9 색

- `Unit::Color`(`src/core/style/Unit.h:417`): 8비트 r, g, b, a.
- 이름 색 `NamedColor::NamedColorValue`(`src/core/style/NamedColors.h:179`, `currentColor` 포함 약 149개).
- 함수 파서 `CSSPropertyParser::parseNonNamedColor`(`CSSParser.h:1402`): hex, rgb/rgba, hsl/hsla, hwb, lab, lch, oklab, oklch, color(), light-dark(), color-mix(). 마지막 둘은 파싱 시점에 못 풀어 `UnresolvedColor` 트리로 남기며 중첩 한도는 `kMaxColorFunctionNesting = 16`(`CSSParser.h:883`).
- 비 sRGB 색은 계산 결과를 8비트 sRGB로 내리고, getComputedStyle 직렬화용으로 `ExtendedColor`(색 공간 + float 성분)를 따로 들고 다닌다(`src/core/style/ComputedStyle.h:103` `PendingColor`).

---

## A3. Selector matching

### A3.1 자료구조

- `struct CSSSelectorListItem`(`Style.h:3514`): `m_relationIsAffectedByPseudoContent : 1`, `RelationType m_relation : 3`, `CSSSelector* m_selector`.
  `RelationType` = None, SubSelector, Descendant, Child, AdjacentSibling, GeneralSibling.
- `class CSSSelectorList : public GCVector<CSSSelectorListItem>`(`Style.h:3536`) + 캐시된 specificity.
  **평평한 배열이고 순서는 subject 먼저(오른쪽→왼쪽)다.** 각 항목의 relation은 "다음 인덱스(i+1)로 가는 관계"이며 None이면 끝이다. compound 내부는 SubSelector로 잇는다.
  예: `div > p.a` → `[p, SubSelector] [.a, Child] [div, None]`.
- `class CSSSelector`(`Style.h:3552`): Type 4비트(UnKnown, Universal, Tag, Id, Class, PseudoElement, PseudoClass, NamespacedTag, AttributeExact, AttributeSet, AttributeHyphen, AttributeList, AttributeContain, AttributeBegin, AttributeEnd), PseudoType 7비트, `AtomicString m_selectorText`. 크기는 2워드 이하로 static_assert 한다.
  파생: `CSSAttributeSelector`(QualifiedName + 값), `CSSNamespacedTagSelector`, `CSSCaseInsensitiveTagSelector`, `CSSPseudoSelector`(`m_selectorArguments : GCVector<CSSSelectorList*>`, nth의 a/b).
- 셀렉터 객체는 `CSSSelectorPool`에서 intern한다(`CSSParser.h:2194`, `getSelector` `CSSParser.cpp:4783`).
- `class StyleRule`(`src/core/style/StyleRule.h:161`): complex selector 하나 + 선언 + `m_order` + 플래그(`m_isUARule`, simple id/class/tag 여부, `m_hasSlottedSelector`, `m_hasRelationalSelector` …) + `m_identifierHashes[10]`(`:278`, `maximumIdentifierCount = 10` `:167`).

파서: `parseSelector` :1072, `parseComplexSelectorList` :2257, `parseComplexSelector` :2172, `parseCompoundSelector` :1962, `parseCombinator` :1082, `getSimpleSelector` :1639, `getPseudoSelector` :1124, `getANPlusB` :1331, `getAttributeSelector` :1551, `getAttributeFlags` :1472(`i`/`s`), `parseForgivingSelectorList` :2316(`:is`/`:where`), `determineNamespace` :1107 (모두 `CSSParser.cpp`).

### A3.2 지원 범위

- 단순 셀렉터: universal, type, 네임스페이스 type(`ns|E`, `*|E`, `|E`), id, class, 속성 7종(`[a]`, `=`, `~=`, `|=`, `^=`, `$=`, `*=`) + `i`/`s` 플래그.
- combinator: descendant, `>`, `+`, `~`. column combinator(`||`)는 없다.
- pseudo 이름 목록의 정본은 `src/StaticStrings.h:221` `STARFISH_ENUM_PSEUDO_SELECTORS`(73개). **파싱은 되지만 매칭은 일부만 된다.**

`checkPseudoClass`(`src/core/style/StyleSelectorMatching.cpp:1997`)가 실제로 매칭하는 것:

| 분류 | pseudo-class |
|---|---|
| 상태 | hover, active, focus, focus-visible, focus-within, target, visited, link, any-link, enabled, disabled, checked, placeholder-shown, defined, modal, fullscreen (`-webkit-full-screen` 별칭 `:410`) |
| 구조 | root, scope, empty, first-child, last-child, only-child, first-of-type, last-of-type, only-of-type, nth-child(An+B [of S]), nth-last-child, nth-of-type, nth-last-of-type |
| 함수형 | not(), is(), where(), has(), dir(), lang(), host, host() |
| 기타 | `&`(nesting) |

**이름은 받아들이지만 항상 불일치**(`default:` → `STARFISH_UNSUPPORTED` → false): blank, current, default, drop, future, in-range, indeterminate, invalid, local-link, optional, out-of-range, past, paused, playing, read-only, read-write, required, target-current, target-within, user-invalid, valid. 폼 검증 계열 pseudo-class가 통째로 빠져 있다는 점에 주의.

pseudo-element (`checkPseudoElement` :2401): first-line, first-letter, before, after, scroll-marker-group, scroll-marker, slotted(). **`::marker`, `::placeholder`, `::selection`, `::backdrop`, `::cue`, `::grammar-error`, `::spelling-error`는 파싱만 되고 매칭되지 않는다.** 콜론 하나짜리 `:before/:after/:first-line/:first-letter`는 `updatePseudoType`(`:429`)에서 pseudo-element로 승격한다. querySelector에서는 pseudo-element가 아무것도 매칭하지 않는다(`checkOne`의 `isQueryingSelector` 분기).

대소문자:

- type: HTML 문서의 HTML 요소는 ASCII 대소문자 무시, 그 외는 구분(`CSSSelector::matchesLocalName` :1559).
- class/id: **AtomicString 포인터 비교, 항상 대소문자 구분**(`checkOne` :1579). quirks 모드의 대소문자 무시는 셀렉터 매칭에 없다. `Element::hasClassName`(`src/core/dom/Element.cpp:2352`, `:2367`)에만 quirks 분기가 있고 이는 DOM API용이다. → **quirks 문서에서 `.Foo`가 `class="foo"`에 매칭되지 않는다(스펙 편차).**
- 속성 값: `attributeValueMatches` :595, `anyAttributeMatches` :682. HTML의 레거시 대소문자 무시 속성 목록은 `HTMLDocument::isCaseSensitiveAttribute`로 처리한다.

### A3.3 specificity

- 단일 셀렉터 `CSSSelector::specificityForOneSelector`(`StyleSelectorMatching.cpp:99`): id 0x010000, class/pseudo-class/속성 0x000100, type/pseudo-element 0x000001, universal 0. `:host`는 0.
- 합산 `calcSpecificity`(`CSSStyleSheet.cpp:215`): **256진법으로 unsigned 하나에 패킹**하고 성분별로 넘침을 막는다. `:not/:is/:has`는 가장 높은 인자, `:where`는 0, `nth-child(… of S)`는 최고 인자를 더한다, `::slotted()`는 인자를 더한다. `:host()`의 인자는 세지 않는다(스펙 편차).
- 캐시: `CSSSelectorList::specificity()`(`CSSStyleSheet.cpp:327`).

### A3.4 매칭 알고리즘

진입 `StyleResolver::matchSelector`(`StyleSelectorMatching.cpp:1346`):

```
matchSelector(element, list, idx):
  if !checkOne(element, list[idx].selector): return Fail
  rel = list[idx].relation
  if rel == None:        return Match
  if rel == SubSelector: return matchSelector(element, list, idx+1)
  return matchForRelation(element, list, rel, idx+1)        // :1379

matchForRelation:
  Descendant:      for p = parent; p; p = p.parent: if matchSelector(p, idx)==Match return Match
  Child:           matchSelector(parent, idx)
  AdjacentSibling: matchSelector(previousElementSibling, idx)
  GeneralSibling:  for s = prev sibling …: if matchSelector(s, idx)==Match return Match
```

- 재귀 완전 backtracking이다. `Match` enum에 `SelectorFailsLocally/AllSiblings/Completely`가 있지만(`Style.h:3973`) 이를 이용한 가지치기는 하지 않는다. 깊은 트리 + descendant combinator 여러 개면 최악 지수 시간이다.
- 호출자는 요소의 localName/id/classes를 미리 꺼내 인자로 넘긴다(반복 조회 방지).
- `MatchResult`가 부수 정보를 모은다: `pseudoType`, `styleDamageFrom`(어떤 종류 셀렉터를 검사했는지), 노드 상태 맵, `seenCombinator`, `:has` 추적용 `hasSubject`, `:scope`용 `scope`.
- `:is/:where/:not` → `matchesAnySelector` :1929. `nth-child(of S)` → `matchesNthChildOf` :1967.
- `:has` → `matchesHas` :1867, `matchesRelativeSelector` :1807. 한 번의 스타일 패스 동안 결과를 `RelationalCache`(pseudo selector → 결과)에 캐시한다(`Style.h:4334`, 설치는 `Style.cpp:1641` `resolveDOMStyle`). 의존 관계는 `Node::recordHasStyleDependency`(`src/core/dom/Node.cpp:2529`)로 기록하고 `invalidateHasStyle`로 무효화한다.
- shadow DOM: 부모 탐색이 `:host` 계열과 `::slotted`에서 달라진다. shadow resolver의 `:host` 규칙과 `::slotted()` 규칙은 **host 쪽 resolver로 승격**되어 host 요소를 scope로 달고 매칭된다(`Style.cpp:2411` `addHostScopedRule`, `:2446` `addSlottedScopedRule`).

### A3.5 규칙 인덱싱과 필터

`RuleSet`(`src/core/style/CSSStyleSheet.h:66`): `idRules()`, `classRules()`, `tagRules()`(각각 `RuleSetData` = AtomicString → 규칙 벡터 해시맵, `:46`), `universalRules()`(벡터), 그리고 property/counter-style 규칙.

버킷 선택 `StyleResolver::addToRuleSet(rule)`(`Style.cpp:2484`): subject compound(첫 항목부터 SubSelector로 이어진 구간)에서 id → class → tag 순으로 처음 찾은 것 **하나의** 버킷에 넣고, 없으면 universal. 대문자가 섞인 type 셀렉터는 원 철자와 소문자 두 키에 모두 넣는다(주석: "so matchAllRules() can look up elementName directly without lowercasing every element on the hot path"). 같은 곳에서 속성 셀렉터 이름을 `m_ruleSetAttrFilter`에 등록해, 어떤 규칙도 참조하지 않는 속성의 변경은 무시할 수 있게 한다. 규칙의 `order`는 넣는 순서대로 증가한다.

후보 수집 `matchAllRules`(`StyleSelectorMatching.cpp:936`): id 버킷 :952 → 요소의 class마다 class 버킷 :963 → tag 버킷 :987 → universal :998 → 승격된 `:host` 규칙 :1010 → 승격된 `::slotted` 규칙 :1060. 각 버킷은 `collectMatchingRulesFromAuthorSheet`(`:784`)가 처리하며, 단순 id/class/tag 규칙(셀렉터 항목 하나)은 매칭 없이 바로 채택한다.

**AncestorSelectorFilter**(`src/core/style/AncestorSelectorFilter.h:31`, `.cpp`): WebKit `SelectorFilter`와 같은 방식.

- 스타일 트리 하강 중 조상마다 `pushNode`가 tag/id/class 해시를 counting bloom filter `BloomFilter<12>`에 넣고 `popNode`가 뺀다. salt는 tag 13, id 17, class 19.
- 규칙마다 `computeIdentifierHash`가 **조상 쪽 compound**(Descendant/Child 뒤)의 id/class/tag 해시를 최대 10개 미리 계산한다. subject compound는 건너뛰고, sibling combinator를 지나면 다음 조상 combinator까지 수집을 멈춘다.
- `canIgnoreSelector`: 해시 중 하나라도 필터에 없으면 그 규칙을 매칭 없이 버린다.
- `canUseAncestorSelectorFilter`: 스택 꼭대기가 요소의 실제 `parentNode`일 때만 쓴다. 슬롯된 요소는 전용 context를 새로 만든다(`Style.cpp:1411` `resolveChildrenStyle`).
- 대문자 type 셀렉터와 `m_relationIsAffectedByPseudoContent`가 선 관계는 해시를 내지 않는다(필터 비활성).

### A3.6 무효화

정밀한 invalidation set이 없다. 요소마다 "내 스타일을 정할 때 어떤 종류의 셀렉터를 검사했는가"만 기록한다.

- `StyleDamageSource` 비트(`Style.h:3983`): FromID, FromClass, FromAttribute, FromElementState, FromDOMTree, FromElementStateDOMTree. `Node::StyleChangeReason`(`src/core/dom/Node.h:592`)과 비트가 같다.
- 매칭 중 `checkOne`이 검사한 종류를 `MatchResult.styleDamageFrom`에 OR 하고, 이것이 `ComputedStyle::m_styleDamageSource`(6비트)로 저장된다.
- 변경 시 `Node::setNeedsStyleRecalc(reason)`(`Node.cpp:2641`): id/class/속성 변경(reason ≤ AttributeChange)이면 자신은 무조건 dirty. 그 외 reason은 자신의 damage source와 겹칠 때만 dirty. reason이 있으면 **뒤따르는 형제 전부와 자손 전체**를 순회하며 damage source가 reason과 겹치는 요소만 dirty로 표시한다(`setSiblingsNeedsStyleRecalcIfNeeded`, `setChildrenNeedsStyleRecalcIfNeeded`).
- 시트 추가/삭제 시에는 전체 재계산 대신 새 규칙을 트리에 매칭해 맞는 요소만 dirty로 만든다(`CSSStyleSheet.cpp:426` `invalidateStyleOfMatchedElementWorker`, 같은 필터 사용).

---

## A4. Cascade, inheritance, computed style, sharing/caching

### A4.1 진입점과 트리 순회

| 단계 | 위치 |
|---|---|
| 문서 루트 스타일 | `StyleResolver::resolveDocumentStyle` `Style.cpp:131` (display:block, WebView 기본 전경색·폰트) |
| 패스 시작 | `resolveDOMStyle` `Style.cpp:1641` |
| 자식 순회 | `resolveChildrenStyle` `Style.cpp:1411` |
| 요소 하나 | `resolveElementStyle` `Style.cpp:1302` → `resolveStyle` + `applyStyleToElement` |
| **ComputedStyle 생성** | `StyleResolver::resolveStyle` `Style.cpp:248` |
| 규칙 매칭 + 적용 | `matchAllRules` `StyleSelectorMatching.cpp:936` |
| 이전 스타일과 비교, 후속 작업 예약 | `applyStyleToElement` `Style.cpp:984` |

`resolveStyle`의 순서: 부모에서 상속 복사로 `ComputedStyle` 생성 → `matchAllRules` → fullscreen 요소면 position/크기/배경/z-index 강제 덮어쓰기 → `loadResources`(이미지·폰트 로드, 폰트 크기 확정) 또는 `resolveFontSize` → `arrangeStyleValues`(계산값 보정, A4.5).

`resolveChildrenStyle`은 **형제를 먼저 전부 처리한 뒤 두 번째 루프에서 자식으로 내려간다**(너비 우선에 가까운 2-패스). dirty 비트는 `needsStyleRecalc`(자신)와 `childNeedsStyleRecalc`(자손 중 누군가) 두 개다. 순회는 flat tree(`RenderingSiblingIterator`) 기준이다. `display:none`이 되면 자손 스타일을 지우고 내려가지 않는다. 텍스트 노드는 같은 부모 아래에서 **하나의 ComputedStyle을 공유**한다(부모에서 상속만 받은 스타일).

ComputedStyle 객체는 재활용한다: 교체된 옛 스타일을 `memset` 0 후 풀에 넣고(`StyleResolveContext::pushIntoComputedStylePool` `Style.cpp:180`) 다음 할당에 다시 쓴다(`allocateComputedStyle` `:187`).

### A4.2 캐스케이드 순서

`matchAllRules`가 하는 일:

1. 후보 수집(A3.5).
2. **정렬** `comparingRules`(`:866`) + 안정 정렬(`:1109`, `:893`): **UA 규칙 먼저 → specificity 오름차순 → `order()`(시트·규칙 등장 순서)**.
3. 커스텀 속성 수집(`:1111` 부근 "Gather all css custom properties"): pseudo-element면 originating 요소의 값을 시드로 깔고(`@property inherits: false`는 제외) → 규칙 순서대로 → inline style → 커스텀 속성 애니메이션. 끝나면 `m_cssCustomValues = ret->customProperty()`(`:1201`)로 var() 조회 대상을 이 스타일의 값으로 맞춘다.
4. UA 규칙 적용(`:1205–1218`), normal만. 주석: "We disallow ua !important rules due to performance now". UA 시트에 `important`가 없다는 것을 `Document.cpp:252`에서 assert 한다.
5. presentational hint: `element->styleForPresentationAttribute(...)`(`:1222`)가 만든 선언을 **작성자 규칙보다 먼저** 적용(`:1244`).
6. `for (bool important : { false, true })`(`:1250`): 작성자 규칙을 정렬 순서대로 적용 → inline style(`:1257`).

결과 순서: **UA normal → presentational hints → author normal → inline normal → author !important → inline !important.** 나중에 적용된 값이 덮어쓰는 "painter" 방식이며, 속성별 승자를 먼저 고르지 않는다(7번의 예외 경로 제외).

7. `revert` 또는 논리 inset 속성이 하나라도 있으면(`mayRevertInCascade()` / `hasLogicalInset()`, `:1233`) 5·6단계는 바로 적용하지 않고 `CascadeDeclarations` 목록에 모았다가 재생한다(`:1263` 이후): 먼저 승리한 `direction`을 구하고, 논리 키를 `physicalCascadeKey`(`:896`)로 물리 키에 매핑한 뒤, 뒤에서부터 훑어 키별 승자가 `revert`인지 판정하고(`all: revert` 포함), revert된 키는 건너뛰어 4단계의 UA 결과(또는 상속/초기값)가 남게 한다.

스펙 대비 단순화:

- origin은 UA와 author 둘뿐이다. **user origin 없음, `@layer` 없음, `@scope` proximity 없음.**
- UA `!important` 없음. 필요한 경우 코드로 강제한다(예: fullscreen, `Style.cpp:248`의 주석 "starfish's UA stylesheet forbids !important").
- shadow DOM의 tree-scope 순서(바깥 normal이 안쪽 normal을 이김, important는 반대)는 별도 단계가 아니라 승격된 규칙이 같은 정렬에 섞인다(**추정**: encapsulation context 비교 코드는 보지 못했다).
- transition/animation은 캐스케이드 단계가 아니라 `applyStyleToElement`에서 스타일 비교 뒤에 얹는다(`computeTransition` `Style.cpp:740`, `computeAnimation` `:770`).
- inline style은 specificity 비교 없이 항상 작성자 규칙 뒤다(스펙과 결과 동일).

UA 시트: `src/core/style/UserAgentStyleSheet.css`(472줄, C 문자열 리터럴 형태)를 `Document.cpp:249`에서 `#include`해 문서마다 파싱하고 각 규칙에 `setIsUARule(true)`(`:263`)를 건 뒤 일반 시트처럼 `addSheet` 한다(`:266`). `@namespace html`로 시작한다.

presentational hint 구현체: `HTMLElement`(`src/core/dom/HTMLElement.cpp:207`, `hidden` → `display:none` / `hidden=until-found` → `content-visibility:hidden`), `HTMLTableElement.cpp:177`, `HTMLTableCellElement.cpp:47`, `HTMLTablePartElement.cpp:43`, `HTMLTableColElement.cpp:39`, `HTMLImageElement.cpp:262`, `HTMLFontElement.cpp:144`, `HTMLInputElement.cpp:1345`, `SVGElement.cpp:418`(SVG presentation attribute) 등. 스펙은 hint를 "author origin, specificity 0, 다른 author 규칙보다 앞"으로 두므로 위치는 스펙과 맞는다.

### A4.3 속성 적용

- `StyleResolver::apply`(`StylePropertyApplier.cpp:667`): 선언 벡터를 돌며 important 플래그가 현재 패스와 같은 것만 처리, `var()`는 여기서 치환·재파싱.
- `StyleResolver::applyProperty`(`:711`): **속성 300여 개에 대한 거대한 switch**(파일 5745줄). 케이스마다 같은 모양이다:

```
case Key::X:
  if value == Inherit:            style.x = parentStyle.x; (비상속 속성이면 부모에 표시)
  else if value == Initial|Unset: style.x = <초기값>           // 비상속 속성
  else:                           style.x = 변환(value)
```

- **상속 여부가 표로 있지 않다.** 케이스가 `Unset`을 `Inherit` 쪽에 묶으면 상속 속성(예: `Color` :1010, `FontSize` :1039, `LineHeight` :3084), `Initial` 쪽에 묶으면 비상속 속성(예: `Display`, `Width`)이다. 포팅 시 속성 메타데이터 표로 빼는 것이 좋다.
- `revert`는 `applyProperty` 첫머리에서 `Unset`으로 바꾼다(주석: "Author-origin revert is resolved before application. In the UA origin there is no earlier origin to roll back to"). author revert의 실제 처리는 A4.2의 7번이다. `revert-layer`는 없다.
- `all`: `applyAllProperty`(`:256`)가 모든 KeyKind를 돌며 `isAffectedByAll`(`:247`)인 것에 같은 키워드를 적용한다. 제외: `direction`, `unicode-bidi`, 커스텀 속성, 논리 inset longhand.

### A4.4 ComputedStyle 구조와 상속 인코딩

`class ComputedStyle`(`ComputedStyle.h:911`). copy-on-write 그룹이 Blink처럼 여럿으로 나뉘어 있지 않고 세 덩어리다.

| 덩어리 | 위치 | 내용 |
|---|---|---|
| `InheritedStyles m_inheritedStyles` | :5895 | 비트필드(font-style, font-weight, word-wrap, text-align, direction, white-space, text-wrap-style, visibility, border-collapse, caption-side, empty-cells) + `m_fontFamilyDatas` + `m_color` + `m_fontSize` + `m_lineHeight` + `InheritedStylesRareData* m_rareData` |
| `InheritedStylesRareData` | :922 | letter/word-spacing, text-indent, border-spacing, SVG fill/stroke 계열, text-shadow, list-style, caret-color, color-scheme, text-transform, cursor, pointer-events 등 |
| 비상속 고정 비트필드 | :5930 이후 | display, originalDisplay, position, float, clear, overflow-x/y, vertical-align, box-sizing, flex-direction/wrap, align-*/justify-*, pseudoId, styleDamageSource 등 |
| `RareComputedStyleData m_rareComputedStyleData` | :114, 저장소 `:900` | **(KeyKind, union 값) 쌍의 `GCVector`**, 선형 탐색. width/height/margin/padding/border/background/transform/opacity/z-index/flex/grid/커스텀 속성/캐시된 pseudo 스타일 등 나머지 전부 |

- **상속 = 구조체 대입.** 생성자 `ComputedStyle(ComputedStyle* from)`(`:1051`) → `inheritStylesFrom`: `m_inheritedStyles = from->m_inheritedStyles`로 통째 복사하고 비상속 필드는 `initNonInheritedStyles()`로 초기화한다. rare 포인터는 부모와 **공유**하고 `m_isRareDataAllocated = false`로 표시한다. 쓰기 직전 `ensureInheritedRareData()`가 복사한다(유일한 COW).
- 비상속 속성은 기본적으로 저장하지 않는다. `RareComputedStyleData`에 항목이 없으면 초기값이다. 메모리 절약이 목적이고 getter는 벡터 선형 탐색이다.
- `line-height: normal`은 `Length(Length::Percent, -100)`이라는 센티넬로 표현한다(`:1012` 생성자의 주석 "-100 is used to represent 'normal' value").
- 비상속 속성의 명시적 `inherit` 추적: 자식이 `inherit`를 쓰면 **부모** 스타일의 `m_explicitlyInheritedKeys`(64비트)에 키 비트를 세운다(`explicitlyInheritedKeyBit` `ComputedStyle.cpp:1681`, 키 % 63, `compareStyle`이 보고하지 않는 속성은 비트 63). 부모의 그 속성이 바뀌면 자식을 다시 계산한다(`Style.cpp:1411`의 "A grandchild that resolved `inherit` …" 주석).
- 커스텀 속성은 rare data 안의 `MutablePropertyValueList`에 **그 요소가 선언한 것만** 저장하고, 상속은 조회 시 조상 탐색으로 처리한다(A2.6).

**스타일 공유/캐시**: style sharing도 matched-properties cache도 **없다**(해당 식별자가 `src/core/style`에 없음). 있는 것은 (1) 텍스트 노드 형제 간 스타일 공유, (2) ComputedStyle 객체 풀, (3) var() 재파싱 캐시, (4) `:has` 결과 캐시, (5) pseudo 스타일 캐시(`cachedPseudoStyle` `ComputedStyle.cpp:3498`)뿐이다.

### A4.5 계산값 보정

`ComputedStyle::arrangeStyleValues`(`ComputedStyle.cpp:1063`), 순서대로:

1. `resolvePendingColors`(`:909`): light-dark()/color-mix() 등 미해결 색을 `color`와 `color-scheme`이 확정된 뒤 푼다.
2. `m_originalDisplay = m_display` 후 `blockify`(`:808`).
3. overflow: 한 축이 visible이고 다른 축이 hidden 이상이면 visible → auto.
4. SVG fill/stroke/stop-color의 currentColor를 `color()`로 고정.
5. `align-self`/`justify-self`의 auto를 (box) 부모의 `align-items`/`justify-items`로 치환. 부모가 `display:contents`면 box 부모를 찾는다.
6. 논리 속성을 direction에 맞춰 물리 속성에 반영(`applyFlowRelativeBlockProperties` :3636, `applyFlowRelativeInlineProperties` :3720).
7. `changeFontPercentToFixedIfNeeded`(`:1182`): em/rem/ex/ch/뷰포트 단위 길이를 px로. 음수 불가 속성의 calc 결과를 0으로 clamp.
8. `<center>` 안 테이블 내부의 `-webkit-center` 재설정, `th`의 `-internal-center` 규칙.

blockification(`:808`): CSS 2.1 §9.7 표. absolute/fixed면 float을 none으로, 그리고 absolute/fixed/float/루트 요소면 inline-table→table, inline-flex→flex, inline-grid→grid, inline·inline-block·table 내부 display→block. `display:contents`는 루트와 top layer 요소에서 block, replaced/폼 컨트롤(img, iframe, br, object, input, textarea, select, svg, media, canvas)에서 none(`unboxesAsNone` :778). input/button은 inline류 display가 inline-block이 된다. **flex/grid 아이템의 blockify는 여기서 하지 않는다**(주석: "wrapped at the frame level (FrameTreeBuilder) but their computed display is not blockified here") → 그런 아이템의 getComputedStyle display가 스펙과 다를 수 있다.

font-size:

- 키워드는 `strictFontSizeTable[8][8]`(`StylePropertyApplier.cpp:107`, 행 = medium 크기 9..16, WebKit 표)에서 읽는다(`parseAbsoluteFontSize` :118). xxx-large는 xx-large×1.5, larger/smaller는 부모 ×1.2 / ÷1.2.
- `applyProperty`는 `Length`를 그대로 저장하고(`:1039`), 확정은 `resolveFontSize`(`ComputedStyle.cpp:338`)가 한다: %와 em은 부모 크기, rem은 루트 요소 크기(없으면 WebView 기본값), calc는 통째 평가, 결과는 0 이상 Fixed. 실제 호출은 `loadFont`(`:383`) 경로 또는 `resolveStyle`의 else 분기다.
- 최소 폰트 크기 강제, quirks의 테이블 font-size 리셋은 보지 못했다(**미확인**).

line-height(`StylePropertyApplier.cpp:3084`): normal → 센티넬, 숫자 → `Length::InheritableNumber`(숫자 그대로 상속), 길이/% → Length, 숫자로 풀리는 calc → InheritableNumber.

color(`:1010`): `currentColor`와 inherit/unset은 부모 색 복사. 다른 속성의 currentColor는 속성별로 처리한다(배경·테두리 쪽은 읽지 않았다 — **미확인**).

percent: 계산값 단계에서는 풀지 않는다(font-size 제외). 레이아웃이 containing block으로 푼다.

### A4.6 스타일 diff

`compareStyle(oldStyle, newStyle, damagedKeys, isSVGDescendant)`(`ComputedStyle.cpp:1743`, 약 1700줄). 필드를 하나씩 비교해 (a) `ComputedStyleDamage` 비트를 OR 하고 (b) `damagedKeys[KeyKind]`를 세운다. 새 속성을 추가하면 여기에 비교를 반드시 넣어야 한다(`ComputedStyle.h:5892` 부근 "NOTICE … you MUST implement comparing style for new property in [compareStyle function]").

`ComputedStyleDamage`(`ComputedStyle.h:57`)와 `applyStyleToElement`의 후속 조치:

| 비트 | 의미 | 조치 (`Style.cpp`) |
|---|---|---|
| Inherited | 상속 속성이 바뀜 | 자손 재계산 (`resolveChildrenStyle`) |
| RebuildFrame | 박스 트리를 다시 만들어야 함(display, direction 등) | `setNeedsFrameTreeBuild` :1083 이후 |
| Layout | 재배치 | `setNeedsLayout` :1246 |
| SVGViewportContent | svg 뷰포트 내용만 재배치 | :1249 |
| EstablishesStackingContext | stacking context 생성 여부 변화 | :1254 |
| ComputeStackingContextProperties | transform/opacity 등 컨텍스트 속성 | :1259 |
| Painting | 다시 그리기만 | `setNeedsPainting` :1281 |
| Composite | 합성만 | `setNeedsComposite` :1285 |
| Animation | 애니메이션 시작 | |
| BoxChange | `display:contents` 토글 | 자식만 재계산 |
| CustomProperty | 커스텀 속성 값 변화 | 자손 재계산, 박스에는 영향 없음 |

예: color → Inherited | Painting, direction → Inherited | RebuildFrame, white-space·font-size → Inherited | Layout (`:1743–1800`). 스타일이 처음 생기면 Inherited | RebuildFrame이다.

### A4.7 pseudo-element 스타일

- `matchAllRules`에 `pseudoElementType`을 넘겨 같은 캐스케이드를 한 번 더 돈다. 본 요소를 매칭할 때 pseudo-element 규칙을 만나면 `addMatchedRuleForPseudoElement`(`:743`)가 `m_seenPseudoElementBefore/After/FirstLine/FirstLetter/…` 플래그만 세운다. `::before/::after`는 규칙에 `content`가 있을 때만 플래그가 선다.
- 실제 스타일은 지연 생성 + 캐시: `ComputedStyle::pseudoStyle`(`ComputedStyle.cpp:3544`)이 seen 플래그를 확인하고 `pseudoStyleForElementInternal`(`:3568`)로 만든 뒤 본 스타일의 rare data에 달아 둔다. 부모 스타일은 originating 요소의 스타일이다. `::first-letter`는 display:inline, position:static으로 강제한다(`:3602`의 "TODO: Set the proper style according to the type of pseudo-elements").
- 소비처: `src/core/layout/FrameTreeBuilder.cpp:758`(before/after 박스 생성), `src/core/layout/Frame.cpp:1998`, `Element.cpp:919`(스타일 변경 시 pseudo 비교).
- `PseudoElementType`(`Style.h:3945`): None, FirstLine, FirstLetter, Before, After, FirstLineInherited, FormOnly, Counter, ScrollMarkerGroup, ScrollMarker. FirstLineInherited는 첫 줄 스타일을 인라인 자손에 물려주는 내부 타입(`Frame.cpp:1924` 등), FormOnly/Counter는 폼 컨트롤 내부 박스와 리스트 마커용 내부 타입이다(`FrameInputBox.cpp:55`, `FrameTreeBuilder.cpp:597`).
- **`::marker`, `::placeholder`, `::selection`은 작성자 스타일이 적용되지 않는다**(A3.2). 마커는 내부 Counter 타입으로만 스타일된다.
- `::first-line` 규칙이 하나라도 있으면 `m_usesFirstLineRule`을 세워 레이아웃의 첫 줄 경로를 켠다.

### A4.8 미디어 쿼리와 조건부 규칙

미디어 쿼리:

- 파서 `parseMediaQuery`(`CSSParser.cpp:4591`)는 상태 기계다(ReadRestrictor … Done, `:4624–4779`). 파싱 실패한 쿼리는 `not all`이 된다.
- 평가 시점은 **rule set 재구성 때**다. `recalcRuleSetIfNeeds`(`Style.cpp:1997`) → `addToRuleSet(sheet)`(`:2290`) → `collectStyleRules`(`CSSStyleSheet.cpp:381`)가 `@media` 블록을 평가해 참인 것만 평평한 규칙 목록에 넣는다. 매칭 시점에는 미디어 조건이 없다.
- 평가기 `MediaQueryEvaluator`: 쿼리 리스트 OR(`MediaQueryEvaluator.cpp:126`), 쿼리 하나는 미디어 타입 + 식들의 AND + not(`:148`), 식 디스패치 `:666`. 미디어 타입은 `"screen"` 고정(`Style.cpp:2664`), CDP 에뮬레이션 override가 있다(`:102`).
- 뷰포트·디바이스 의존 식의 결과를 기록해 두고(`m_viewportDependentMediaQueryResults`), 리사이즈 때 결과가 달라졌는지만 다시 평가해 달라졌으면 rule set을 다시 만든다(`mediaQueryAffectedByViewportChange` `Style.cpp:2673`).
- feature 목록 `ENUM_MEDIA_FEATURES`(`CSSParser.h:2049`): width/height/aspect-ratio/resolution (+min/max), orientation, device-width/height/aspect-ratio (+min/max), color/color-index/monochrome (+min/max), any-hover, any-pointer, hover, pointer, display-mode, grid, overflow-block, overflow-inline, scan, scripting, update, prefers-color-scheme, prefers-reduced-motion.
- MQ4 range 문법(`width >= 600px`)과 `or`는 지원하지 않는 것으로 보인다(**추정**: 상태 기계에 `and` 경로만 보였고 `or`는 예약어 검사 `:4642`에만 나온다).

조건부·기타 at-rule:

| at-rule | 처리 |
|---|---|
| `@media` | 위와 같음. rule set 구성 시 평가 |
| `@supports` | **파싱 시점에** 평가해 `isSupported()`로 저장(`parseSupportsRule` `CSSParser.cpp:3213`, `parseSupportsCondition` :3260). not/and/or, 선언 조건, `selector()`(:3422) 지원. `collectStyleRules`가 참인 블록만 편다 |
| `@import` | `StyleRuleImport`. 로딩 중이면 건너뛰고, 자체 미디어 쿼리를 평가한 뒤 가져온 시트의 규칙을 **가져오는 시트의 규칙보다 먼저** 편다(`collectRulesFromImportedSheet` `CSSStyleSheet.cpp:348`, 재귀). `layer()`/`supports()` 수식어는 없다(**추정**) |
| `@font-face` | 선언 블록을 `(declaration, baseURL)` 쌍으로 `m_webFonts`에 모으고 `recalcWebFonts`(`Style.cpp:2198`)·`resolveWebFont`(`:2066`)가 WebFont로 만든다. sticky 속성 `src`, `unicode-range`, `font-family`를 쓴다. 규칙이 사라지면 `dropWebFontsOfRemovedRules` :2228 |
| `@keyframes` | `StyleRuleKeyframes`로 모아 `addToKeyframesRule`(`Style.cpp:2575`). 이름 조회는 `findStyleRuleKeyframes` :299, 보간은 `computeCSSAnimationKeyframes` :525 |
| `@property` | 문서 resolver에만 등록. `inherits`를 캐스케이드에서 사용 |
| `@counter-style` | rule set에 모아 `counterStyle(name)`(`Style.cpp:2582`)로 조회, `extends` 순환 검사 :2638 |
| `@namespace` | 시트별 prefix 맵(`CSSStyleSheet.cpp:160` `registerNamespace`) |
| `@layer`, `@container`, `@scope`, `@page`, `@starting-style` | **미지원** (unknown at-rule로 건너뜀) |

시트 순서: 문서 순서의 `<style>`/`<link>` 시트 → adopted style sheets(`Style.cpp:1997`의 주석 "Adopted style sheets cascade after the tree's own <style>/<link> sheets"). rule set은 시트 구성이 바뀌면 통째로 다시 만든다(`m_needsRecalcRuleSet`).

---

## A 부록: 직접 확인하지 못한 항목

- `CSSStyleDeclaration::addCSSValuePair`가 같은 키의 normal/important 선언을 어떻게 교체하는지(A2.4).
- `font` shorthand의 시스템 폰트 키워드 미지원(A2.5), `@import`의 `layer()`/`supports()`(A4.8), 미디어 쿼리 range 문법·`or`(A4.8): 코드에서 보이지 않았다는 근거뿐이다.
- shadow DOM tree-scope 캐스케이드 순서(A4.2).
- 배경·테두리 등 `color` 외 속성의 currentColor 처리, 최소 폰트 크기, quirks 모드 font-size 상속 예외(A4.5).
- 파서가 만든 폼 컨트롤의 form owner 결정 위치(A1.9).
- `FOR_EACH_STYLE_ATTRIBUTE_BASIC` 232개, pseudo 73개, 토크나이저 상태 71개는 매크로/enum 줄 수를 세어 얻은 값이다(빌드로 검증하지 않음).
- `HTMLDocumentBuilder.cpp`에서 image/media 응답용 합성 HTML을 만드는 위치(대략 :690, :748)는 줄 번호를 재확인하지 않아 본문에서 뺐다.
- 동작은 전부 코드 읽기로만 확인했다. 빌드·실행·테스트는 하지 않았다.


---

## 2B. 프레임(박스) 트리 구축과 레이아웃

기준 소스: `refs/starfish-cpp` 커밋 6a578894. 인용은 저장소 루트 기준 `경로:줄`이며, 줄 번호는 함수나 분기가 시작하는 줄이다. 같은 문장 안에서 직전 인용과 같은 파일이면 `:줄`만 적는다. "추정"이라고 표시한 문장은 코드를 끝까지 따라가 확인하지 못한 것이다. 빌드나 실행으로 확인한 내용은 없다. 전부 코드를 읽어서 쓴 것이다.

용어: 이 엔진은 박스 트리를 "frame tree"라고 부른다. `Frame`은 CSS 박스이고 브라우징 컨텍스트의 frame과는 관계가 없다.

## B1. Frame tree: class hierarchy and construction

### B1.1 클래스 계층

모든 프레임은 GC 객체다(`class Frame : public gc`, `src/core/layout/Frame.h:1316`).

| 클래스 | 부모 | 역할 |
|---|---|---|
| `Frame` | `gc` | 공통 기반. 노드 또는 익명 스타일, 32비트 플래그(`FrameFlags`, `src/core/layout/Frame.h:2615`) |
| `FrameBox` | `Frame` | 사각형을 가진 박스. `m_frameRect`는 border box다(`src/core/layout/FrameBox.h:1426`) |
| `FrameBlockBox` | `FrameBox` | 블록 컨테이너. 자식 프레임 목록과 `m_lineBoxes`를 가진다(`src/core/layout/FrameBlockBox.h:836`, `:1181`) |
| `FrameDocument` | `FrameBlockBox` | 초기 컨테이닝 블록(뷰포트) |
| `FrameFlexibleBox`, `FrameGridBox` | `FrameBlockBox` | flex, grid 컨테이너 |
| `FrameTableObjectBox` 계열 | `FrameBlockBox` | table, caption, section, row, cell, col (B8) |
| `FrameInputBox`(→`FrameRangeBox`), `FrameButtonBox`, `FrameSelectBox`, `FrameOptionBox`, `FrameOptGroupBox` | `FrameBlockBox` | 폼 컨트롤. replaced가 아니라 블록 박스다 |
| `FrameReplaced` → Image, Canvas, IFrame, Object, Video | `FrameBox` | replaced 요소 |
| `FrameInline` | `Frame` | 비-replaced inline 요소. 사각형이 없다 |
| `FrameText` → `FrameCounterText`, `FrameQuoteText` | `Frame` | 텍스트 런 |
| `FrameLineBreak` | `Frame` | `<br>` |

줄 단위 박스는 프레임 트리에 들어가지 않는다. 인라인 레이아웃이 매번 새로 만들어 `FrameBlockBox::m_lineBoxes`에 넣는다.

- `InlineBoxLayoutParentBox : FrameBox`(`src/core/layout/FrameBlockBox.h:357`): 자식 박스 벡터 `m_boxes`를 가진 줄 단위 컨테이너.
  - `LineBox`(`:774`): 한 줄.
  - `InlineNonReplacedBox`(`:593`): `FrameInline` 하나가 한 줄에서 차지하는 조각. 줄이 바뀌면 조각이 하나 더 생긴다.
- `InlineTextBox : FrameBox`(`:79`): `FrameText`의 한 줄 안 조각 하나.
- inline-block, replaced, float는 프레임 자신이 `LineBox`나 `InlineNonReplacedBox`의 자식으로 들어간다.

### B1.2 트리 링크와 좌표

- 프레임 트리 링크(부모, 형제, 자식)는 `FrameTreeItemModel`(`src/core/layout/Frame.h:1300`)이 갖는다. `FrameBlockBox`, `FrameInline`, `FrameReplaced`, `FrameText`, `FrameLineBreak`가 각각 멤버로 갖는다(`src/core/layout/FrameBlockBox.h:1180`, `src/core/layout/FrameInline.h:99`, `src/core/layout/FrameReplaced.h:226`, `src/core/layout/FrameText.h:163`, `src/core/layout/FrameLineBreak.h:95`).
- `parent()`와 별도로 `layoutParent()`가 있다(`src/core/layout/FrameBox.h:1286` 부근의 `setLayoutParent`). 인라인 안의 박스는 프레임 트리 부모가 블록이나 `FrameInline`이지만 레이아웃 부모는 `LineBox`나 `InlineNonReplacedBox`다.
- 박스의 `x()`, `y()`는 레이아웃 부모의 border box 왼쪽 위 기준이다. 문서 절대 좌표는 `layoutParent` 사슬을 따라 더해서 얻는다(`FrameBox::absolutePoint`, `src/core/layout/FrameBox.h:1101`).
- 익명 박스는 노드 대신 자체 `ComputedStyle`을 갖는다. `m_node`와 `m_styleWhenNodeIsAnonymous`가 union이다(`src/core/layout/Frame.h:2689`, 생성자 `src/core/layout/Frame.cpp:1468`).
- margin, border, padding 값은 박스마다 `FrameBoxRareData`에 따로 저장한다(`src/core/layout/FrameBox.h:263`). 0이 아닌 값이 있을 때만 할당하는 것으로 보인다(추정).

### B1.3 LayoutUnit

- `LayoutUnit`은 분모 64의 고정소수점 int32다(`kFixedPointDenominator = 64`, `src/core/layout/LayoutUtil.h:136`; 클래스 `:142`). 연산은 포화(saturating)다. 최대값은 `intMaxForLayoutUnit`(`:137`)이고, "무한 가용 폭"으로 `LayoutUnit::max()`를 쓴다.
- float에서 만들 때는 버림이다(`:170` 생성자). 올림과 내림은 `fromFloatCeil`(`:187`), `fromFloatFloor`(`:194`)다.
- 보조 타입: `LayoutSize`(`:1044`), `LayoutLocation`(`:1106`), `LayoutRect`(`:1153`), `LayoutBoxSurroundData`(`:1350`, 네 변 값). 픽셀 스냅은 `snapSizeToPixel`(`:971`)이다.
- 포팅 주의: Blink도 1/64 단위다. 이 값을 float로 바꾸면 줄바꿈 판정(폭 비교)이 달라질 수 있다.

### B1.4 구축 진입점

- `BrowsingContext::buildFrameTreeIfNeeds`(`src/core/page/BrowsingContext.cpp:429`)가 스타일 해석 뒤 `FrameTreeBuilder::buildFrameTree(document)`(`src/core/layout/FrameTreeBuilder.cpp:1406`)를 부른다.
- `buildFrameTree`는 문서 노드부터 `buildTree`(`:1088`)를 재귀 호출한다. 카운터나 quote 텍스트가 낡았으면 끝에 `traverseFrameTreeToFillText`(`:1750`, 호출 `:1434`)로 프레임 트리를 한 번 더 돌며 텍스트를 채운다.
- 빌더 상태는 `FrameTreeBuilderContext`(`src/core/layout/FrameTreeBuilder.h:44`)에 있다. 현재 블록 컨테이너, "inline 흐름 안인가", "flex/grid/table 흐름 안인가", 노드→`FrameInline` 맵(`frameInlineItem`, `src/core/layout/FrameTreeBuilder.cpp:114`), 마지막 익명 테이블 부모를 가진다.

`buildTree`(`src/core/layout/FrameTreeBuilder.cpp:1088`)의 한 노드 처리 순서:

1. 부모가 flex 또는 grid 흐름이면 자식 스타일을 blockify한다(`:1098`, `ComputedStyle::blockify`는 `src/core/style/ComputedStyle.cpp:808`).
2. `display: contents`면 박스 없이 자식만 만든다(`:1103` → `buildBoxlessSubtree`, `:1014`).
3. 다시 만들어야 하는 노드면(`:1116`) `createFrame`(`:843`)으로 프레임을 만든다.
4. inline 흐름 안에 normal-flow 블록이 오면 inline을 쪼갠다(`:1149` 주석 "divide block. when comes Inline.. + Block(normal flow)", B1.7).
5. `insertChild`(`:462`)로 트리에 넣는다(호출 `:1208`).
6. 텍스트면 `text-transform`을 이 시점에 적용한다(`FrameText::transformText` 호출 `:1225`, 구현은 `src/core/layout/FrameBlockBoxInlineLayout.cpp:3943`). 레이아웃은 변환된 문자열만 본다.
7. 자식을 건너뛸지 정한다(`shouldSkipChildren`, `:1245`). replaced, 폼 컨트롤, `content-visibility: hidden` 등이 해당한다.
8. 프레임이 `FrameInline`이면 inline 흐름 플래그를 켜고 맵에 등록한다(`:1276`).
9. list-item의 inside 마커(`:1290`), `::before`(`:1293`), 자식 순회(`RenderingSiblingIterator`, `:1337`; 정의는 `src/core/dom/Traverse.h:397`. slot과 shadow tree를 반영한 flat tree 순서다), `::after`(`:1361`) 순으로 만든다.
10. inline을 쪼갰으면 뒤쪽 이어지는 익명 블록을 만든다(`:1373`).
11. `::first-letter`와 outside 마커를 만든다(`:1398`, `:1400`).

### B1.5 `createFrame`: display → 프레임 타입

`src/core/layout/FrameTreeBuilder.cpp:843`.

- `display: none`이면 기존 하위 트리를 지우고 nullptr를 돌려준다(`:849`).
- 테이블 계열 display에 `visibility: collapse`면 프레임을 만들지 않는다(`:855`). 스펙의 "행 높이만 제거"와 다르게 통째로 없앤다.
- 요소 종류가 먼저다. img와 `input type=image`는 `FrameReplacedImage`(`:874`, `:878`), `<br>`은 `FrameLineBreak`(`:882`), iframe, video, canvas, object, select, option, optgroup은 각자의 클래스다.
- `-webkit-box`와 `-webkit-inline-box`는 flex로 만든다(`:891`, 주석 "we handle them as a flex", `:898`). flex(`:902`), grid(`:905`), table 계열(`:908` 이하), button(`:923`), input과 textarea(`FrameInputBox::buildFrameTree`, `:926`) 순이다.
- block, flow-root, inline-block, list-item은 `FrameBlockBox`다(`:932`).
- inline은 텍스트 노드면 `FrameText`(`:946`), 주석 노드면 nullptr(`:947`), 요소면 `FrameInline`(`:951`)이다.
- `position`과 `float`에 따른 display 계산값 변경(blockification)은 스타일 단계에서 끝나 있다. `originalDisplay()`가 원래 값을 보존한다.

### B1.6 `insertChild`와 익명 블록

`src/core/layout/FrameTreeBuilder.cpp:462`.

- 핵심 판정은 `isNormalFlowBlockChild = isBlockLevel() && !isFrameLineBreak() && isNormalFlow()`다(`:478`). float와 absolute/fixed 박스는 블록 레벨이어도 inline 종류의 자식으로 취급한다. 따라서 이 엔진에서 float와 abspos는 항상 줄 박스 안(또는 익명 블록의 줄 박스 안)에 놓인다. 블록 레이아웃 루프는 자식이 전부 normal flow라고 가정한다(B2).
- inline 흐름 안이고 블록 자식이 아니면 부모 노드의 `FrameInline`에 붙인다(`:482`).
- flex 흐름이면 `insertFlexItemChild`(`:275`), grid 흐름이면 `insertGridItemChild`(`:302`), 테이블 부품이면 `insertTableObjectChild`(`:419`)로 보낸다.
- 그 밖은 블록 컨테이너가 "블록 흐름인가"(`hasBlockFlow`, `src/core/layout/FrameBlockBox.h:1005`: 첫 자식이 normal-flow 블록 레벨이고 `<br>`이 아님)로 네 경우를 나눈다(`src/core/layout/FrameTreeBuilder.cpp:530`).
  - 블록들 + 블록: 그대로 붙인다.
  - 블록들 + inline(`:535`): 마지막 자식이 익명 블록이면 거기에 붙이고, 아니면 새 익명 블록으로 감싼다(`wrapWithAnonymousBlockBox`, `:266`).
  - inline들 + 블록(`:554`): 기존 inline 자식을 전부 새 익명 블록 하나로 옮긴 뒤 블록을 붙인다.
  - inline들 + inline(`:567`): 그대로 붙인다.
- 익명 블록의 스타일은 블록 컨테이너 스타일을 상속해 새로 만들고 display만 정한다(`createAnonymousBlockBox`, `:254`).
- 결과 불변식: 블록 컨테이너의 자식은 전부 블록 레벨이거나 전부 인라인 레벨이다. `FrameBlockBox::computeContentHeight`가 `hasBlockFlow()`로 `layoutBlock`과 `layoutInline`을 고른다(`src/core/layout/FrameBlockBox.cpp:332`, `:334`).
- flex 컨테이너의 텍스트나 inline 자식 연속 구간은 익명 블록 하나로 묶인다(`insertFlexItemChild`).
- grid 쪽 `insertGridItemChild`에는 FIXME가 있다. 마지막 자식이 익명 블록일 때의 분기(`:317`)가 비어 있어, 그 경우 프레임이 삽입되지 않는 것으로 읽힌다(추정).

### B1.7 inline 안의 블록 (block-in-inline 분할)

`src/core/layout/FrameTreeBuilder.cpp:1149` 구간.

- inline 흐름 안에서 normal-flow 블록이 나오면 조상 `FrameInline`들을 닫는다. 각 `FrameInline`에 `markDidSpiltFrameInline()`을 찍고(`:1151`), 블록을 블록 컨테이너의 직접 자식으로 넣는다(앞쪽 inline들은 B1.6의 "inline들 + 블록" 규칙으로 익명 블록에 들어간다).
- 블록 뒤의 내용을 위해 inline 조상마다 이어지는(continuation) `FrameInline`을 새로 만들고, 그것들을 담을 익명 블록을 만든다(`:1373`).
- `box-decoration-break: slice`(기본값)면 쪼개진 조각의 안쪽 margin/border/padding을 지운다(`:1176`, 플래그 `m_isLeftMBPCleared`와 `m_isRightMBPCleared`). `computeBorderMarginPadding`이 이 플래그를 보고 좌우 값을 건너뛴다(`src/core/layout/FrameBox.cpp:210`).
- 한 노드에 `FrameInline`이 여러 개 생기므로 `firstFrameInline`/`lastFrameInline` 조회가 따로 있다(`src/core/layout/FrameInline.h:27` 이하).

### B1.8 `display: contents`, 의사 요소, first-letter, first-line

- `display: contents`: `buildBoxlessSubtree`(`src/core/layout/FrameTreeBuilder.cpp:1014`)가 `::before`(`:1028`), 자식, `::after`(`:1064`)를 부모의 컨테이너에 직접 넣는다.
- `::before`와 `::after`: `createPseudoElement`(`:711`)가 의사 요소 노드를 만들고 그 노드로 `buildTree`를 다시 부른다. `content` 항목은 `buildPseudoContentChild`(`:975`)가 문자열(`FrameText`), 이미지(`FrameReplacedImage`), counter(`FrameCounterText`), quote(`FrameQuoteText`) 프레임으로 만든다. 일부 요소는 생성을 막는다(`suppressesBeforeAndAfter`, `:1072`).
- `::first-letter`(`:774`): 첫 글자 길이는 `FirstLetterPseudoElement::firstLetterLength`(`src/core/dom/PseudoElement.cpp:72`)가 구한다. 원래 `FrameText`를 글자 조각과 나머지로 쪼갠다. float이면 `FrameBlockBox`, 아니면 `FrameInline`으로 감싼다.
- `::first-line`: 별도 박스를 만들지 않는다. 줄 레이아웃이 "첫 줄 후보"일 때 다른 `ComputedStyle`을 쓴다(`Frame::firstLineStyle`, `src/core/layout/Frame.cpp:2039`; 생성 `:1917`; 후보 판정 `LayoutContext::checkIfThisIsFirstLineCandidate`, `:936`).

### B1.9 리스트 마커, 카운터, quote

- `::marker` 의사 요소는 없다(소스에 `PseudoElementMarker`가 없다). 마커는 `buildListCounter`(`src/core/layout/FrameTreeBuilder.cpp:586`)가 만드는 inline-block `FrameBlockBox` + `FrameCounterText`이고 `white-space: pre`다.
- inside 마커는 list-item의 첫 inline 내용으로 들어간다(`buildListCounterInsideIfNeeds`, `:646`).
- outside 마커는 list-item 안에서 처음 나오는 inline 흐름 블록의 맨 앞에 폭 0으로 들어간다(`buildListCounterOutsideIfNeeds`, `:673`; 대상 탐색 `:626`). 왼쪽으로 내미는 방법은 음수 `text-indent`다. 값은 마커 텍스트의 측정 폭이다(`CountingContext::updateFrameCounterText`, `:1681`). 즉 outside 마커는 abspos가 아니라 줄 안의 폭 0 inline-block이고, 줄 높이에 영향을 줄 수 있다.
- 카운터 값은 트리 구축과 별개의 순회에서 계산한다. `CountingContext`(`src/core/layout/FrameTreeBuilder.h:97`)가 `counter-reset`/`counter-increment`/`counter-set`과 list-item 암시 카운터를 처리한다(`setCounterIfNeeds`, `src/core/layout/FrameTreeBuilder.cpp:1520`; `getAndUpdateListCounterIndex`, `:1478`). 라벨 문자열은 `FrameCounterText::updateCounterText`(`src/core/layout/FrameCounterText.cpp:92`)가 counter-style로 만든다.
- quote는 U+201C/U+201D/U+2018/U+2019가 하드코딩이다(`QuoteContext::updateFrameQuoteText`, `src/core/layout/FrameTreeBuilder.cpp:1713`). `quotes` 속성과 언어별 인용부호는 TODO다.
- `list-style-image` 처리는 읽지 않았다.

### B1.10 텍스트 프레임과 공백 제거

- 텍스트 노드 하나가 `FrameText` 하나다. 공백 접기(collapse)는 구축 때 하지 않고 레이아웃의 토크나이저가 한다(B3.3).
- 구축 때 버리는 것은 `isIgnorableWhiteSpace`(`src/core/layout/FrameTreeBuilder.cpp:444`)가 정한다.
  - table, row-group, row, col 계열 컨테이너 안의 공백 전용 텍스트.
  - 블록 컨테이너의 첫 자식이 될 공백 전용 텍스트. 단 `shouldIgnoreNewlineChar()`(즉 `white-space`가 normal 또는 nowrap)일 때만이다.
- 그 밖의 공백 전용 텍스트(블록 사이의 줄바꿈 등)는 익명 블록 안의 `FrameText`로 남는다. 이런 익명 블록은 줄 박스가 생기지 않아 높이 0이 되고 margin collapsing에서 "불필요한 익명 블록"으로 통과된다(`isNecessaryBlockBox`, `src/core/layout/FrameBlockBox.h:891`; `isSelfCollapsingBlock`, `src/core/layout/FrameBlockBox.cpp:1264`).
- `white-space` 값은 비트 조합이다(`src/core/style/Style.h:363`): NoWrap=줄바꿈 문자 무시, Pre=공백 보존, PreLine=줄 넘김 허용. normal = PreLine|NoWrap, pre-wrap = PreLine|Pre다. `break-spaces`는 지원하지 않는다(주석 `:374`).

### B1.11 증분 재구축 (정적 렌더러는 무시 가능)

- 노드에 `needsFrameTreeBuild` 플래그가 있고 `buildTree`가 그 노드만 다시 만든다(`src/core/layout/FrameTreeBuilder.cpp:1116`). 기존 하위 트리는 `clearTree`(`:155`)로 떼어 낸다.
- 익명 블록 구조가 형제에 의존하므로, 자식이 바뀌면 가장 가까운 블록부터 다시 만드는 판정이 있다(`needsFrameTreeBuildFromChildrenOfThisFrame`, `:192`; `findNearestBlock`, `:218`).
- 한 번만 그리는 포팅에서는 전체를 한 번 구축하면 된다.

### B1.12 레이아웃 진입점과 재귀 계약

- 진입: `BrowsingContext::layoutIfNeeded`(`src/core/page/BrowsingContext.cpp:522`)가 `LayoutContext`를 만들고 `document()->frame()->layout(ctx, ResolveAll)`을 부른다. 그 뒤 스크롤 영역을 계산하고 sticky 오프셋을 갱신한다.
- `FrameDocument::layout`(`src/core/layout/FrameDocument.cpp:46`)은 자기 스타일의 width/height를 뷰포트 크기의 Fixed 길이로 덮어쓰고, 루트 요소의 `direction`을 복사한 뒤 `FrameBlockBox::layout`을 부른다.
- 단계 enum은 `LayoutWantToResolve { ResolveWidth = 1, ResolveHeight = 2, ResolveAll }`이다(`src/core/layout/Frame.h:1960`). 계약은 다음과 같다.
  - `layout(ctx, ResolveWidth)`: margin/border/padding과 content 폭을 정한다. 자식은 건드리지 않는다.
  - `layout(ctx, ResolveHeight)`: 자식을 레이아웃하고 자기 높이를 정한다.
  - 부모는 폭 단계와 높이 단계 사이에 자식의 x, y를 정한다. 자식의 위치는 항상 부모가 정한다.
- `FrameBlockBox::layout`(`src/core/layout/FrameBlockBox.cpp:745`)의 순서:
  1. 컨테이닝 블록을 구한다. `showModal()` dialog는 문서 프레임이다(같은 함수 앞부분).
  2. `computeBorderMarginPadding`(`src/core/layout/FrameBox.cpp:210`). 모든 퍼센트(top/bottom 포함)는 컨테이닝 블록 폭 기준이고 padding은 0 미만이 되지 않는다.
  3. 폭: abspos면 CSS 2.1 §10.3.7 분기(`src/core/layout/FrameBlockBox.cpp:779`), 아니면 `computeContentWidth`(`:93`)와 `computeHorizontalMargin`(B2.1).
  4. 높이: `computeContentHeight(ctx, cb)`(`:228`)가 종류별 레이아웃을 부른다. table(`:298`), flex(`:300`), grid(`:322`), multicol(`:330`), 블록 흐름(`:332`), 인라인 흐름(`:334`).
  5. abspos면 §10.6.4로 세로 위치를 푼다(`:928`).
  6. 이 박스를 컨테이닝 블록으로 등록한 abspos 박스를 레이아웃한다(`:952`). 이어서 relative 박스의 오프셋을 적용한다(`:956`).
- `LayoutContext`(`src/core/layout/Frame.h:284`)의 주요 상태:
  - `BlockFormattingContext` 레코드의 스택(`:730`). float 벡터(문서 절대 좌표), margin 최대값, 줄 ascender 맵, preferred-width 캐시(`:780`), content 높이 맵을 가진다.
  - `establishBlockFormattingContext(isNormalFlow, isRoot)`(`:320`): normal flow가 아니거나 루트면 맵을 전부 새로 만든다. normal-flow BFC 루트면 float 벡터만 새로 만들고 나머지는 부모 것을 공유한다. 해제는 `:380`이다. 블록은 `BlockFormattingContextBlock` RAII로 감싼다(`src/core/layout/FrameBlockBox.cpp:71`).
  - 컨테이닝 블록별 abspos 등록부(`m_absolutePositionedBoxes`, `src/core/layout/Frame.h:792`)와 relative 등록부(`:795`).
  - margin collapsing 결과 맵(`m_marginCollapseResult`, `:797`)과 현재 `MarginInfo` 포인터.
  - 줄 박스용 객체 풀.
- 깨끗한 하위 트리를 건너뛰는 최적화가 있다(`Frame::shouldLayout`, `src/core/layout/Frame.cpp:2433`; `quickLayout`, `src/core/layout/FrameBlockBox.cpp:652`; `canSkipCleanSubtreeLayout`, `:991`). 정적 렌더러는 필요 없다.

### B1.13 preferred-width 패스

- 별도의 min/max-content 수학을 하지 않는다. `PreferredWidthContext`(`src/core/layout/Frame.h:967`)가 주어진 가용 폭에서 줄바꿈을 흉내 내고(`breakLine`, `:1161`; `finishLine`, `:1172`), `preferredWidth() = max(preferredWidthSoFar, minWidthSoFar)`(`:1046`)를 돌려준다. 가용 폭이 실제 폭이면 결과가 곧 shrink-to-fit이고, `LayoutUnit::max()`면 max-content다.
- min-content는 `minContentWidth`(`src/core/layout/FrameBlockBoxInlineLayout.cpp:4964`)다. 쪼갤 수 없는 단위의 최대 폭이다.
- 진입은 `PreferredWidthContext::computePreferredWidth`(`:4940`)이고 프레임 종류별 가상 함수로 내려간다. `FrameText`(`:5295`), `FrameInline`(`:5300`), `FrameReplaced`(`:5316`), `FrameBlockBox`(`:5411`), flex(`:5539`), grid(`:5719`), table(`:5786`).
- 텍스트는 레이아웃과 같은 토크나이저를 쓴다(`handleTextToken`, `:4992`). float는 `handleFloatingBox`(`:5107`)가 처리한다. 자식이 새 포맷팅 컨텍스트면 `preferredWidthsWithNewContext`(`:5196`)로 따로 잰다.
- 결과는 `PreferredWidthKey`(가용 폭, 프레임, owner 모드; `src/core/layout/Frame.h:220`)로 BFC 레코드에 캐시한다(`src/core/layout/Frame.cpp:797`, `:809`).
- max-width가 있는 자식은 측정 중에도 그 값으로 잘린다(`updatePreferredWidthConsiderMaxWidth`, `src/core/layout/Frame.h:1031`).

## B2. Block layout and margin collapsing

### B2.1 폭 계산

`FrameBlockBox::computeContentWidth`(`src/core/layout/FrameBlockBox.cpp:93`).

- 테이블이면 `computeTableWidth`로 위임한다(`:108`).
- aspect-ratio와 definite 높이로 폭을 구하는 분기가 그 다음이다.
- `width`가 auto 또는 intrinsic 키워드일 때(`:134`):
  - "일반 블록 폭 규칙" 조건은 normal flow이고, atomic inline 레벨이 아니고, intrinsic 키워드가 아닌 것이다. 이때 폭은 `컨테이닝 블록 폭 − margin/border/padding`이다.
  - flex 아이템은 별도 분기다(`:139`, B6.4).
  - abspos이고 width auto이며 좌우 inset이 모두 있으면 inset에서 유도한다(`:160`).
  - 그 밖(float, inline-block, abspos, intrinsic 키워드)은 shrink-to-fit이다. `PreferredWidthContext`를 가용 폭으로 돌려 `preferredWidth()`를 쓴다(`:175`, `:184`).
- 지정 폭이면 값에 `box-sizing`을 반영한다(`contentWidthAfterApplyingBoxSizing`, `src/core/layout/FrameBox.h:496`).
- 마지막에 min/max를 적용한다(`setContentWidthConsideringMinMaxWidths`, 호출 `src/core/layout/FrameBlockBox.cpp:202`). 구현은 `widthAfterApplyingMinMaxWidths`(`src/core/layout/FrameBox.cpp:4866`)이고 주석은 "CSS2 §10.4: min-width wins over a smaller max-width"다.

`FrameBox::computeHorizontalMargin`(`src/core/layout/FrameBox.cpp:492`)은 normal-flow 블록 레벨이고 flex 아이템이 아닐 때만 불린다(`src/core/layout/FrameBlockBox.cpp:879` 구간, §10.3.3).

- 좌우 auto margin: 남는 폭이 양수면 가운데, 한쪽만 auto면 그쪽이 남는 폭을 받는다.
- 부모의 `text-align: -webkit-center`가 블록을 가운데 정렬한다(같은 함수 앞부분).
- 스펙과 다른 점: over-constrained일 때 auto가 아닌 margin을 다시 계산하지 않는다. 스펙은 LTR에서 `margin-right`를 조정하지만, 여기서는 지정값을 그대로 두고 x만 왼쪽(RTL은 오른쪽, `setXForDirection`, `src/core/layout/FrameBlockBoxBlockLayout.cpp:114`)에서 잡는다. 박스 위치는 같고 `marginRight()` 값만 스펙과 다르다.

### B2.2 높이 계산

- `computeContentHeight(ctx, cb)`(`src/core/layout/FrameBlockBox.cpp:228`)가 자식 레이아웃으로 얻은 내용 높이를 두 번째 오버로드(`:379`)에 넘긴다.
- 두 번째 오버로드의 규칙:
  - quirks 모드: body가 뷰포트를 채우는 처리와 퍼센트 높이 처리(`:392`).
  - 퍼센트 높이이고 부모 높이가 정해지지 않았을 때(`:416`): 조상에 `max-height`가 있는 경우의 근사 처리가 있다. 그 밖은 auto로 떨어진다.
  - grid 아이템의 퍼센트 높이는 무시한다(`:453`).
  - `height.isDefinite(parentHasFixedHeight)`면 지정값을 쓴다(`:457`). "부모 높이가 definite인가"는 `LayoutContext::parentHasFixedHeight`(`src/core/layout/Frame.cpp:482`)와 `parentFixedHeight`(`:518`)가 판정한다.
  - min/max 높이 적용(`:464`, 구현 `src/core/layout/FrameBox.cpp:4988`).
  - 테이블 셀의 height는 최소값이다(`src/core/layout/FrameBlockBox.cpp:467`, 주석 "CSS2 §17.5.3").
- `box-sizing`은 `contentHeightAfterApplyingBoxSizing`(`src/core/layout/FrameBox.h:512`)이 반영한다.

### B2.3 블록 흐름 루프 (`layoutBlock`)

`src/core/layout/FrameBlockBoxBlockLayout.cpp:128`. 자식은 전부 normal-flow 블록 레벨이다(B1.6 불변식). 자식 하나의 처리 순서:

1. `child->layout(ctx, ResolveWidth)`(`:160`).
2. `clear`가 있으면 `clearedDistanceToFloatBottom`(`src/core/layout/Frame.cpp:180`)으로 clearance를 구한다(`src/core/layout/FrameBlockBoxBlockLayout.cpp:182`). 주석 "TODO : Study more cases which can set clearAffected to true."가 있다.
3. `estimateLogicalPosition`(`:30`)으로 y 후보를 구한다. margin collapsing을 반영한 추정값이다.
4. `child->layout(ctx, ResolveHeight)`(`:216`).
5. 자식 레이아웃 뒤에 self-collapsing 여부나 margin 최대값이 달라졌으면 위치를 다시 추정하고 `reLayoutFrameBox` 라벨(`:176`)로 돌아간다. 이때 자식이 등록한 float를 지우거나(`unregisterFloatingBoxes`, `:245`) 좌표를 다시 캐시한다(`reCacheFloatingBoxes`, `:258`). 자식 높이 레이아웃이 한 번 더 도는 경우가 있다는 뜻이다.
6. 자식이 float를 피해야 하는 박스면 폭이나 위치를 조정한다(`:262`, B4.4).
7. `marginCollapse`(`:72`, 호출 `:348`)로 y 전진량을 확정한다.
8. 자식 x는 `setXForDirection`(`:114`)이다. LTR은 `marginLeft`부터, RTL은 오른쪽 끝에서 잡는다.

루프가 끝나면:

- 누적된 margin 최대값을 `ctx.setMaxMarginTop`/`setMaxMarginBottom`으로 공개한다(`:422`, `:426`). 부모가 이 값을 읽어 자기 margin과 합친다.
- 아래 margin을 부모와 합칠 수 없으면(`:428`) 마지막 자식의 아래 margin을 내용 높이에 넣는다. 주석 "CSS 2 8.3.1: when every child so far collapsed through…"가 이 부근에 있다.
- BFC 루트면 내용 높이를 float 아래까지 늘린다(`:441`).

### B2.4 margin collapsing 모델

- `MarginInfo`(`src/core/layout/Frame.h:105`)가 블록 하나의 상태다. 생성자 규칙:
  - `canCollapseWithChildren = !새 BFC`
  - `canCollapseTop = canCollapseWithChildren && 위쪽 border/padding 없음`
  - `canCollapseBottom = canCollapseWithChildren && 아래쪽 border/padding 없음 && height가 auto`
  - `atTopSideOfBlock = true`로 시작
- 스택 객체로 만들어 `ctx.setMarginInfo`로 건다(`src/core/layout/FrameBlockBox.cpp:238`).
- 양수 margin의 최대값과 음수 margin의 최대 절대값을 따로 추적하고, 합친 결과는 `양수 최대 − 음수 최대`다. CSS 2.1 §8.3.1과 같다.
- `estimateLogicalPosition`(`src/core/layout/FrameBlockBoxBlockLayout.cpp:30`): 위쪽 후보는 현재 `MarginInfo`의 양수/음수, 자식의 `margin-top`, (자식이 self-collapsing이면) 자식의 `margin-bottom`, 자식이 공개한 `ctx.maxPos/NegMarginTop`의 최대다. 부모의 top과 합칠 수 있는 위치면 값을 `MarginInfo`에 쌓고 y는 전진하지 않는다. 아니면 `advanceY += 양수 − 음수`다.
- 결과는 `MarginCollapseResult { m_advanceY, m_normalFlowHeightAdvance }`(`src/core/layout/Frame.h:96`)로 박스별 맵에 저장한다.
- self-collapsing 판정은 `FrameBlockBox::isSelfCollapsingBlock`(`src/core/layout/FrameBlockBox.cpp:1264`)이다.
  - BFC 루트면 false.
  - 불필요한 익명 블록이면 true.
  - 높이가 이미 계산되어 0이 아니면 false. padding 또는 border가 있으면 false. aspect-ratio가 있으면 false.
  - height와 min-height가 auto 또는 0이고(`isNonSelfCollapsingHeight`, `:1249`) normal-flow 자식이 전부 self-collapsing이면 true.
  - 줄 박스가 있는 블록의 판정은 `FrameText::isSelfCollapsingBlock`(`src/core/layout/FrameBlockBoxInlineLayout.cpp:5290`)을 거친다.
- clearance가 있는 self-collapsing 블록은 긴 ASCII 그림 주석과 함께 따로 처리한다(`src/core/layout/FrameBlockBoxBlockLayout.cpp:351` 구간).
- 스펙 대비 차이: 부모-자식 top margin 합치기를 "자식이 최대값을 컨텍스트에 공개하고 부모가 읽는" 방식으로 구현한다. 부모의 y는 조부모가 정하므로, 자식 레이아웃 뒤에 추정이 틀리면 5번 단계의 재배치가 일어난다.

### B2.5 BFC 성립 조건

`Frame::computeStyleFlags`(`src/core/layout/Frame.cpp:1726`)의 `m_needToEstablishBlockFormattingContext` 누적(`:1749`~`:1790`):

- 루트 요소.
- overflow가 적용되고 `appliedOverflowX() >= HiddenOverflow`인 박스(`:1749`). `overflow: clip`은 BFC를 만들지 않는다.
- flex 아이템, grid 아이템(`:1752`), absolute/fixed, float.
- `display: flow-root`.
- multicol 컨테이너(익명이 아닌 block/inline-block/list-item/flow-root에 column 지정).
- `originalDisplay()`가 inline-block, table-cell, table-caption, `-webkit-box`, `-webkit-inline-box`, flex, inline-flex, table, inline-table.
- 익명이 아닌 fieldset.

grid와 inline-grid 컨테이너는 이 목록에 없다. 대신 `needToEstablishKindsOfFormattingContext`(`src/core/layout/Frame.h:2301`)가 "BFC 플래그 또는 display가 Box/Flex/Grid"를 본다. `contain`과 `column-span`은 목록에 없다.

overflow가 적용되는지는 `Frame::computeShouldApplyOverflow`(`src/core/layout/Frame.cpp:1602`)가 정한다. html 요소에는 적용하지 않는다. html의 overflow가 양축 visible이면 첫 body에도 적용하지 않는다(뷰포트 전파). `display: inline`에도 적용하지 않는다. 전파 자체는 `Node::appliedOverflow`(`src/core/dom/Node.cpp:791`)가 한다.

### B2.6 multicol

`FrameBlockBox::layoutColumns`(`src/core/layout/FrameBlockBoxBlockLayout.cpp:696`)가 있다. 내용을 한 번 레이아웃한 뒤 조각을 열에 나눠 담는 구조다(`collectColumnPieces`, `:533`; `fillColumns`, `:599`; `usedColumns`, `:632`). 세부는 읽지 않았다.

## B3. Inline layout

구현 파일은 `src/core/layout/FrameBlockBoxInlineLayout.cpp` 하나다(약 5,800줄). 이 절의 `:줄`만 적힌 인용은 이 파일이다.

### B3.1 파이프라인

1. `FrameBlockBox::layoutInline(LayoutContext&)`(`:4747`)가 진입점이다. 기존 줄 박스를 지우고 `LineFormattingContext`(클래스 `src/core/layout/FrameBlockBox.h:1324`, 생성자 `:1479`)를 만든다.
2. bidi 방향을 먼저 푼다(`resolveBidi`, `:1221`; B3.9).
3. 자식 프레임을 문서 순서로 돌며 `LineFormattingContext::layoutInline(Frame*)`(`:4176`)을 부른다. 이것이 프레임 종류별 `layoutInline(LineFormattingContext&)`으로 내려간다.
   - `FrameText`(`:4072`): `tokenizeText`(`:3740`)로 토큰을 만들고 토큰마다 `handleTextToken`(`:3670`)을 부른다.
   - `FrameInline`(`:4142`): `InlineNonReplacedBox`를 열고(`:4467`), 시작쪽 margin/border/padding을 소비하고(`processStartingMBP`, `:4558`), 자식을 재귀 처리한 뒤 닫는다(`finishLineForInlineNonReplacedBox`, `:4591`).
   - `FrameReplaced`(`:4079`), inline-block/inline-table/inline-flex/float인 `FrameBlockBox`(`:4097`), `FrameLineBreak`(`:4136`).
   - abspos 박스는 `handleAbsoluteBox`(`:3650`)가 줄 위치만 기록한다(B5).
4. 줄이 넘치면 `breakLineForLineBox`(`:3007`) → `finishLineForLineBox`(`:2922`) → `resetLineBox`(`:2849`)로 다음 줄을 연다.
5. 줄을 끝낼 때 가로 정렬(`computeHorizontalProperties`, `:2492`)과 세로 정렬(`computeVerticalProperties`, `:82`)을 한다.
6. 모든 자식이 끝나면 마지막 줄을 끝내고, 빈 마지막 줄을 지우고(`removeLastLineBoxIfEmpty`, `:4667`), `text-overflow` 처리를 한 뒤(`:4784`), 내용 높이를 돌려준다(`contentHeightForBlock`, `:4686`).

`LineFormattingContext`의 주요 상태(`src/core/layout/FrameBlockBox.h:1590` 이하): 현재 레이아웃 부모(`m_currentLayoutParent`), 보류 중인 줄바꿈(`m_isPendingBreakLine`), 줄이 강제 줄바꿈으로 끝났는지(`m_endsWithForcedBreak`), 마지막이 공백인지, 마지막이 soft wrap 기회인지, 조립 중인 단어(`m_word`), 보류 inline 박스(`m_pendingInlineBoxes`), 보류 float(`m_pendingFloatingBoxes`), float 밴드 스택(`m_floatingBoxLayoutContexts`), abspos 목록, 프레임별 방향 맵이다.

### B3.2 토큰화와 줄바꿈 기회

- `TextToken`(`src/core/layout/FrameBlockBoxInlineLayout.h:27`)의 종류는 `WordType { CollapsibleWhiteSpace, NonCollapsibleWhiteSpace, ForcedNewline, General }`이다(`src/core/layout/Frame.h:960`).
- `tokenizeText`(`:3740`)는 ICU 줄바꿈 반복자를 쓴다. 로캘은 "en-US" 고정이고 UAX #14 모드다(`:3754`). 요소의 `lang`은 보지 않는다(주석 `:762` "shortcut: the content language is not checked…").
- ICU가 준 경계를 그대로 쓰지 않고 엔진의 판정 함수로 거른다.
  - `isSoftWrapOpportunity`(`:605`): 한글, 가나, CJK, Yi, 태국어, 라오어, 크메르어 블록의 문자 사이.
  - `prohibitsBreakBefore`(`:666`), `prohibitsBreakAfter`(`:690`): 금칙 문자.
  - `isBreakAllOpportunity`(`:731`): `word-break: break-all`.
  - `isLooseOpportunity`(`:764`): `line-break: loose`.
  - `isSoftWrapOpportunityAfter`(`:846`): 주석 "shortcut: other UAX #14 breaks are ignored"(`:843`). 공백, CJK 문자 사이, break-all 외의 UAX #14 기회(예: 하이픈 뒤, 슬래시 뒤 일부)는 줄바꿈 기회가 아니다. 추정: 하이픈 뒤 줄바꿈은 일어나지 않는다.
- `<wbr>` 처리는 레이아웃 코드에 없다(레이아웃 디렉터리 grep 결과 0건).
- soft hyphen(U+00AD)은 `handleSoftHyphenate`(`:3149`)가 처리한다. 그 위치에서 줄이 끊기면 U+2010을 붙인다. `hyphens: auto`의 사전 기반 하이픈은 없다.

### B3.3 공백 처리

- 공백 접기는 토크나이저 안에서 한다(`:3838`의 `collapseSpace` 분기). 연속한 접을 수 있는 공백은 토큰 하나가 된다.
- 판정 비트: `shouldPreserveWhiteSpaces`(`src/core/layout/Frame.h:2551`), `shouldWrapLines`(`:2545`), `shouldIgnoreNewlineChar`(`:2557`).
- 줄 머리의 접을 수 있는 공백은 버리고, 줄 끝의 것은 `removeDanglingSpace`(`:1648`)가 제거한다. 여러 `FrameText`에 걸친 공백 접기는 `m_isWhiteSpaceAtLast` 플래그로 이어진다.
- 폭 계산(`TextToken::setWidth`, `src/core/layout/FrameBlockBoxInlineLayout.h:58`):
  - 접을 수 있는 공백 = `font->spaceWidth()`.
  - 보존 공백 = `spaceWidth × 문자 수`. 탭도 공백 한 칸이다. `tab-size`는 스타일에도 레이아웃에도 없다.
  - 강제 줄바꿈 = 0.
  - 일반 = `font->measureText`.
- `white-space: pre-line`/`pre`/`pre-wrap`의 줄바꿈 문자는 `ForcedNewline` 토큰이 되고 `isForcedNewLine`(`:1634`)으로 줄을 끊는다.

### B3.4 단어 조립과 줄 채우기

- 줄바꿈 기회가 없는 연속 구간은 요소 경계를 넘어 하나의 "단어"로 묶는다. `Word`(`src/core/layout/FrameBlockBox.h:1203`)는 박스 벡터다. `InlineTextBox`뿐 아니라 사이에 낀 inline-block, float도 들어간다(`tryInsertFloatingBox`, `:3471`의 `m_word.concat`).
- 묶을지는 `canConcatWordIn`(`:2826`)이 정한다. `word-wrap: normal`일 때만이다. 주석 `:2825` "TODO Support word concat for break-word and anywhere word-wrap values".
- 단어가 끝나면 `insertWord`(`:3185`)가 통째로 현재 줄에 들어가는지 본다(`canAppendToCurrentLine`, `:3137`; `canAppendToCurrentLineBox`, `:3052`). 안 들어가면 줄을 끊고 다음 줄에 넣는다. 알고리즘은 greedy first-fit이다.
- 빈 줄에도 안 들어가는 단어:
  - `overflow-wrap: break-word`/`anywhere` 또는 `word-break: break-all`이면 `splitInlineTextBox`(`:3337`)가 grapheme 경계에서 쪼갠다(`GraphemeBoundaries`, `:2639`).
  - 아니면 넘치게 둔다.
- `white-space: nowrap` 텍스트는 줄바꿈 기회가 없는 한 덩어리로 단어에 이어 붙는다(`:3676` 주석). 단 atomic inline, soft hyphen, `overflow-wrap: break-word`는 그 덩어리를 여전히 쪼갠다(주석 `:3679` `shortcut:`).
- `text-indent`는 첫 줄에만 적용하고 퍼센트는 컨테이닝 블록 폭 기준이다(`:1521`). `each-line`, `hanging`은 읽지 않았다.
- 줄의 x와 폭은 float 경계에서 얻는다(`layoutLineBox`, `:2199`; B4).
- 줄을 끝낸 뒤 인접한 `InlineTextBox`를 하나로 합친다(`mergeInlineTextBoxes`, `:1805`). `text-overflow` 검사 중, 방향이 섞인 줄, `word-spacing`이 0이 아닌 경우는 합치지 않는다.
- 테스트 빌드 전용 `getenv("PIXEL_TEST")` 분기가 `finishLineForLineBox` 안에 있다(`:2985`). 포팅에서는 무시한다.

### B3.5 가로 정렬과 justify

- `usedTextAlign(isLastLine)`(`:2292`): 마지막 줄과 강제 줄바꿈으로 끝난 줄은 `text-align-last`를 따른다. auto면 `text-align` 값이되 justify는 start가 된다. `justify-all`은 모든 줄 justify다. `match-parent`는 auto로 처리한다(주석 `:2314` `shortcut:`).
- `offsetApplyingTextAlign`(`:2434`): start/end를 블록의 `direction`으로 left/right에 대응시킨다. `text-indent`는 시작쪽 오프셋에 들어간다.
- justify(`justifyLine`, `:2413`): 기회는 U+0020과 U+00A0뿐이다(`wordSeparatorCount`, `:2330`; `countJustificationOpportunities`, `:2350`). 남는 폭을 기회 수로 나눠 각 구분자 뒤에 더한다(`expandJustificationOpportunities`, `:2377`). `text-justify: inter-character`는 inter-word로 처리한다(주석 `:2415` `shortcut:`). CJK 문자 사이 확장은 없다.
- 방향이 섞인 줄은 `computeHorizontalProperties` 안에서 시각 순서로 재배열한다(`:2511`).
- `word-spacing`은 `wordSpacing`(`:3285`)이 공백 박스 폭에 더한다. `letter-spacing`은 폰트 객체에 들어 있다(B3.8).

### B3.6 세로 정렬 (`computeVerticalProperties`)

`:82`. `LineBox`와 `InlineNonReplacedBox`에 재귀적으로 적용된다. 모델은 "ascender(기준선 위 높이)와 descender(기준선 아래, 음수)"다.

- 폰트 메트릭(`src/platform/canvas/font/FontImplCairo.h:121`): 크기는 정수로 반올림한다. `fontHeight = (asc − desc) × size / unitsPerEM`, `descender = ascender − fontHeight`(음수)다. line gap은 쓰지 않는다.
- `Frame::lineHeight`(`:47`): `normal`은 `ascender − descender`다. 숫자는 font-size 배수, 길이와 퍼센트는 지정값이다.
- 자식 종류별 기여:
  - 텍스트(`:116`): 폰트의 ascender/descender.
  - `InlineNonReplacedBox`(`:135`): 재귀 결과에 `vertical-align` 이동을 더한다.
  - replaced(inline 레벨): 기준선은 아래 margin 변이다. ascender = margin box 높이.
  - inline 레벨 `FrameBlockBox`: 기준선은 등록된 줄 ascender다(B3.7). `vertical-align: sub`와 `super`는 이 분기에서 `STARFISH_UNSUPPORTED`다(`:288`, `:291`).
- half-leading(`:346` "3. adjusting the line height"): `line-height`와 폰트 높이의 차이를 위아래로 반씩 나눈다. 텍스트만 있는 inline 박스는 자기 폰트의 strut ascender/descender를 그대로 쓴다.
- `vertical-align: top`/`bottom`은 두 번째 패스에서 처리한다(`:371` "VA: top/bottom"). 나머지 자식으로 줄 높이를 먼저 정한 뒤 줄 높이를 늘리는 식이다.
- 빈 줄: normal-flow 자식이 없는 줄은 ascender/descender가 0이다. `<br>`만 있으면 strut 높이를 갖는다(`:319`). margin/border/padding이 없는 빈 inline만 있는 줄도 0이다(`:401`).
- 마지막에 각 자식의 y를 `줄 ascender − 자식 ascender` 식으로 준다(함수 뒷부분).
- quirks 모드의 line-height 규칙은 없다. 레이아웃 디렉터리에서 "quirk"는 블록 높이와 replaced 퍼센트 높이에만 나온다(`src/core/layout/FrameBlockBox.cpp:392`, `src/core/layout/Frame.cpp:518`, `src/core/layout/FrameReplaced.cpp:417` 함수 안).

### B3.7 inline-block의 기준선

- `FrameBlockBox::layoutInline(LineFormattingContext&)`(`:4097`)가 inline-block을 `layout(ResolveAll)`로 레이아웃한다(`:4114` 이후).
- 기준선:
  - inline-table은 `FrameTableBox::calBaseline`(`:4120`).
  - 그 밖은 등록된 줄 ascender가 있고 `appliedOverflowX() < HiddenOverflow`일 때 그 값이다(`:4123`). 아니면 박스 높이(아래 margin 변)다. CSS 2.1 §10.8.1과 같다.
- 줄 ascender 등록은 `LayoutContext::registerLineBoxAscender`(`src/core/layout/Frame.cpp:637`)다. 스택 맨 위 박스의 `vertical-align`이 baseline이거나 수치일 때만 기록한다. inline-block은 줄마다 덮어써서 마지막 줄이 남는다. flex, grid, 테이블 셀은 첫 줄만 기록한다. 조회는 `lineBoxAscender`(`:665`)다.

### B3.8 텍스트 측정

`src/platform/canvas/font/FontImplCairo.cpp`.

- `measureText`(`:625`)에 두 경로가 있다. 선택은 `cairoBackendCanUseSimpleFontPath`(`:679`)다.
  - 단순 경로: 글리프별 advance의 합 + `letterSpacing × 길이`.
  - 복합 경로: `generateFontCairoTextRuns`(`:405`)가 런을 나누고(face, 유니코드 블록, script 기준) HarfBuzz로 shaping한 뒤 런 폭을 더한다. `kern` feature를 0으로 끈다. advance는 `FT_Get_Advance(FT_LOAD_NO_SCALE) × 정수 크기 / unitsPerEM`이다. kerning은 `FT_Get_Kerning`으로 따로 넣되 font-size가 48 이상일 때만이다(`STARFISH_FONT_CAIRO_MIN_ENABLE_KERNING_SIZE`, `src/platform/canvas/font/FontImplCairo.h:38`).
- 글리프 조회는 `loadGlyph`(`:211`)다. font-family 목록의 face를 순서대로 보고, 없으면 fontconfig `FcFontMatch`로 대체 face를 찾아 유니코드 블록 단위로 캐시한다(`:246`).
- 한글 자모는 NFC로 정규화한 뒤 shaping한다.
- 단어 단위 폭 캐시는 없다.
- `letter-spacing`은 폰트를 만들 때 넣는다(`ComputedStyle::loadFont`, `src/core/style/ComputedStyle.cpp:383`).
- 테스트 빌드의 `PIXEL_TEST` 환경 변수 분기가 `measureText` 앞부분에 있다.
- 포팅 주의: 폰트 크기를 정수로 반올림하고, 힌팅 없는 design unit advance를 쓰고, 48px 미만에서 kerning을 끈다. 이 세 가지를 맞추지 않으면 줄바꿈 위치가 달라진다.

### B3.9 bidi

- 문단 수준 알고리즘을 직접 구현하지 않는다. `FrameText`마다 ICU `ubidi_setPara`를 돌린다(`textBidiResolver`, `:4235`). 기본 방향은 `direction` 속성이다.
- 프레임 사이의 중립 문자 해소와 재배열은 자체 구현이다(`collectComputeDirectionsCandidate`, `:4194`; `computeDirection`, `:4315`; `resolveBidi`, `:1221`). `resolveBidi`의 뒷부분(재배열 세부)은 읽다 말았다.
- `unicode-bidi: isolate` 계열은 `hasIsolateBidiContent`(`:908`)로 구분하고 줄 박스를 쪼갠다(`splitInlineBoxes`, `:935`).
- 방향이 한 가지뿐인 줄은 재배열을 건너뛴다(`LanguageDirection`, `src/core/layout/FrameBlockBox.h:1261`의 `isMixed()`).
- 포팅 주의: 텍스트 노드 경계를 넘는 bidi 런(예: 괄호 짝이 다른 요소에 있는 경우)은 UAX #9 결과와 다를 수 있다(추정).

### B3.10 `text-overflow`와 line-clamp

- 대상 조건(`:1530`): `text-overflow`가 clip이 아니고 `overflow-x`가 visible이 아닌 블록이다.
- `layoutInline` 끝의 루프(`:4784`)가 줄마다 넘침을 검사한다. 넘치면 줄 끝의 박스를 잘라 내고 말줄임 문자열 박스를 붙인다. 문자열은 `…` 또는 `text-overflow: "<string>"` 값이다.
- 줄의 첫 atomic inline은 말줄임 대상이 아니다(`isFirstAtomicInlineOnLine`, `:4721`; 주석 `:4719` `shortcut:`).
- 스크롤 위치를 반영한다(주석 "css-overflow-4 ellipsis scrolling"). 정적 렌더러에서는 스크롤 0으로 보면 된다.
- 텍스트를 자를 때는 줄 박스를 다시 만든다. `m_shouldConsiderTextOverflow`일 때 `InlineTextBox` 병합을 끄는 이유다.
- `line-clamp`는 `-webkit-box` 계열 컨테이너에서만 동작한다(`FrameFlexibleBox::lineClamp`, `src/core/layout/FrameFlexibleBox.cpp:2169`; B6.4).

### B3.11 inline 박스의 margin/border/padding과 줄 넘김

- `InlineNonReplacedBox`는 `FrameInline` 하나에 대해 줄마다 하나씩 생긴다. 줄이 바뀌면 열려 있던 사슬 전체를 다음 줄에 복제한다(`breakLineForInlineNonReplacedBox`, `:4628`).
- 시작쪽 margin/border/padding은 첫 조각에만, 끝쪽은 마지막 조각에만 붙는다(`setLeftMBPs`, `:1016`; `setRightMBPs`, `:1051`; 상태는 `InlineNonReplacedBoxMBPStatusHolder`). RTL에서는 좌우가 바뀐다.
- inline 박스의 세로 padding과 border는 줄 높이에 영향을 주지 않고 박스 사각형만 키운다(추정. `computeVerticalProperties`의 `InlineNonReplacedBox` 분기가 ascender/descender만 올린다).
- 인라인 안의 `position: relative`는 줄이 끝난 뒤 조각별로 이동한다(`addToRelativePositionedBoxes`, `:4898`; `applyRelativePositionInlineCase`, `src/core/layout/FrameBlockBox.cpp:581`).

## B4. Floats and clear

### B4.1 자료구조

- float는 프레임 트리에서 inline 종류 자식이다(B1.6). 배치는 항상 줄 레이아웃 안에서 일어난다.
- BFC마다 `FloatingBoxInfo` 벡터가 있다(`src/core/layout/Frame.h:848`). 한 항목은 박스, 좌우 구분, 문서 절대 좌표 위치, `top`, `bottom`, `horizontalBoundary`다.
- `FloatingBoxInfo::reCache`(`src/core/layout/Frame.cpp:136`): `top = y − marginTop`, `bottom = y + height + marginBottom`, `horizontalBoundary`는 margin 변이다. left float는 오른쪽 margin 변, right float는 왼쪽 margin 변이다.
- 등록은 `registerFloatingBox`(`:149`), 조회는 다음과 같다.
  - `horizontalBoundaryBetweenFloatingBoxes(y, height, left, right)`(`:382`): 세로 구간 `[y, y+height)`와 겹치는 float에서 left 계열의 최대 경계와 right 계열의 최소 경계를 돌려준다. 겹침 판정은 `floatAffected`(`:164`)다. `height == 0`이면 점 포함(`top <= y < bottom`)으로 본다. 주석 "height of Linebox can be 0 for the first time."
  - `clearedDistanceToFloatBottom(y, clear)`(`:180`): 해당 쪽 float의 최대 bottom − y.
  - `nextDistanceToFloatBottom`(`:315`): 현재 y 아래에서 가장 가까운 float bottom까지의 거리.
  - `lastTopLoc`(`:433`): 마지막에 등록된 float의 top.
- 절대 좌표를 쓰기 때문에 부모가 자식을 옮기면 `reCacheFloatingBoxes`(`:447`)로 다시 계산한다.

### B4.2 줄 안에서의 float 배치

- `FrameBlockBox::layoutInline(LineFormattingContext&)`(`src/core/layout/FrameBlockBoxInlineLayout.cpp:4097`)가 float를 먼저 `layout(ResolveAll)`로 레이아웃하고 `tryInsertFloatingBox`(`:3471`)를 부른다.
  - 단어를 조립하는 중이면 float도 단어에 붙여 둔다. 단어가 놓이는 줄에서 처리된다.
  - `canInsertFloatingBox`(`:2071`)와 `canAppendToCurrentLine`이 모두 참이면 지금 줄에 넣는다. 아니면 `m_pendingFloatingBoxes`에 미뤘다가 다음 줄을 열 때 넣는다(`insertPendingFloatingBoxes`, `:2121`).
- `canInsertFloatingBox`의 조건:
  - 보류된 float가 있으면 순서를 지키기 위해 넣지 않는다.
  - `clear`가 있으면 필요한 만큼 내린 새 밴드를 만든다(`makeFloatingBoxLayoutContextDueToClearIfNeeds`).
  - float의 top이 직전 float의 top 이상이어야 한다(`>= lastTopLoc()`). CSS 2.1 §9.5.1 규칙 5에 해당한다.
- 줄의 float 상태는 `FloatingBoxLayoutContext` 밴드로 관리한다(`src/core/layout/FrameBlockBox.h:1184`). 한 밴드는 줄 top에서의 y 오프셋(`m_y`), 그 높이에서의 줄 x와 폭, 누적된 좌/우 float 폭을 갖는다.
- `insertFloatingBoxAndReLayoutLineBoxIfNeeds`(`:2238`):
  - left float의 x = 밴드의 원래 줄 x + 누적 left 폭 + `marginLeft`.
  - right float의 x = 밴드의 원래 줄 x + 줄 폭 − 누적 right 폭 − `outerWidth` + margin 보정.
  - y = 밴드 y + `marginTop`.
  - 밴드가 현재 줄 높이(`m_y == 0`)면 줄의 x와 폭을 줄인다. 이미 놓인 내용은 `reCacheFloatingBoxes`로 좌표를 옮긴다.
  - 높이 0 float는 위치는 갖지만 줄을 줄이지 않는다(주석 "CSS 2.2 §9.5: a zero-height float still has a position, but a line starting at its outer bottom does not wrap around it.").
  - float는 `LineBox`의 자식으로 들어가고 BFC의 float 벡터에 등록된다.
- 현재 밴드에 폭이 모자라면 아래 밴드로 내려간다. 거리는 `distanceToNextLineBox`(`:2524`)와 `nextDistanceToFloatBottom`으로 구한다.
- 줄의 x와 폭은 `layoutLineBox`(`:2199`)가 float 경계에서 계산한다. 블록의 content 좌우 경계(`m_leftBoundary`, `m_rightBoundary`)와 float 경계 중 안쪽을 쓴다.

### B4.3 float의 크기

- float는 BFC 루트다(B2.5). 폭이 auto면 shrink-to-fit이다(B2.1).
- preferred-width 패스에서는 `PreferredWidthContext::handleFloatingBox`(`:5107`)가 처리한다. 같은 줄의 float 폭을 줄 폭에 더한다.

### B4.4 float를 피하는 블록과 clear

- float를 피하는 블록 레벨 박스는 replaced, legend, BFC 루트다(`shouldAvoidFloatingBox`, `src/core/layout/FrameBlockBoxBlockLayout.cpp:100`). 처리 분기는 `:262`이고 주석 "TODO: Consider Rtl"가 있다.
  - 폭이 auto여서 늘어나는 박스(`shouldStretchWidth`, `:107`; 테이블은 제외)는 float 사이 폭으로 줄여서 다시 레이아웃한다.
  - 폭이 정해진 박스는 x만 옮긴다.
  - 그래도 안 들어가면 `nextDistanceToFloatBottom`만큼 내려서 다시 시도한다(`rePositionFloatAvoidingFrameBox` 라벨, `:272`).
- `clear`: 블록 자식은 `layoutBlock` 안에서 clearance를 더한다(`:182`). `clear: inline-start`/`inline-end`는 블록 컨테이너의 `direction`으로 left/right에 대응시킨다(`Frame::usedClear`, `src/core/layout/Frame.cpp:1714`; float 쪽은 `usedFloating`, `:1702`).
- `<br clear>`와 float 자신의 `clear`는 줄 레이아웃에서 밴드를 내려 처리한다(`dontClear`, `src/core/layout/FrameBlockBoxInlineLayout.cpp:2063`).
- BFC 루트는 float를 포함하도록 높이를 늘린다(`src/core/layout/FrameBlockBoxBlockLayout.cpp:441`). BFC가 아닌 블록에서는 float가 아래로 삐져나온다.
- float가 부모의 top margin 합치기에 주는 영향은 `m_canLayoutParentCollapseWithMarginTop`과 `canFloatCollapseWithMarginTop`(`src/core/layout/Frame.cpp:459`)으로 추적한다.
- `shape-outside`는 없다(grep 0건).

## B5. Positioned layout

### B5.1 컨테이닝 블록

- `Frame::containingBlock`(`src/core/layout/Frame.cpp:78`): abspos는 `parent()`를 따라 올라가며 `canBeContainingBlockOfAbsolutePositionedBox`(`src/core/layout/Frame.h:2461`)가 참인 첫 조상을 찾는다. 조상이 `FrameInline`이면 그 inline의 첫 조각 박스를 쓴다(`firstInlineNonReplacedBox`, `src/core/layout/FrameBlockBox.cpp:1145`).
- 컨테이닝 블록이 되는 조건:
  - `FrameDocument`.
  - positioned 조상(fixed가 아닌 자식에 대해).
  - `isContainingBlockOfFixedPositionedBox`(`src/core/layout/Frame.h:2481`): transform이 있거나 `will-change: transform`인 변환 가능한 박스. `filter`, `contain`, `perspective`는 조건에 없다. 스펙보다 좁다.
- `position: fixed`의 컨테이닝 블록은 그 밖에는 `FrameDocument`다.
- 좌표 기준은 컨테이닝 블록의 padding box다(`calHorizontalInfoRelativeToContainingBlock`, `src/core/layout/FrameBox.cpp:350`; `calVerticalInfoRelativeToContainingBlock`, `:386`).

### B5.2 등록과 지연 레이아웃

- abspos 박스는 줄 레이아웃이 만나면 레이아웃하지 않고 등록만 한다(`LineFormattingContext::registerAbsolutePositionedBox`와 `handleAbsoluteBox`, `src/core/layout/FrameBlockBoxInlineLayout.cpp:3650`; `LayoutContext::registerAbsolutePositionedBox`, `src/core/layout/Frame.cpp:835`). 키는 컨테이닝 블록이다.
- static position은 줄이 끝날 때 기록한다(`insertAbsolutePositionedBoxes`, `src/core/layout/FrameBlockBoxInlineLayout.cpp:2148`). 박스가 그 자리에 inline 또는 블록으로 있었다면 놓였을 위치다.
- 컨테이닝 블록의 높이가 정해진 뒤 `layoutRegisteredAbsolutePositionedBoxes(this)`(`src/core/layout/Frame.cpp:844`, 호출 `src/core/layout/FrameBlockBox.cpp:952`)가 등록된 박스를 차례로 `layout(ResolveAll)`한다.
- flex 기준 크기를 재는 중에는 abspos 레이아웃을 건너뛴다(`LayoutContextComputingBasisSizeStateMaker`, `src/core/layout/Frame.h:927`).

### B5.3 abspos 크기와 위치

`FrameBlockBox::layout`(`src/core/layout/FrameBlockBox.cpp:745`) 안의 CSS 2.1 구현이다.

- 가로(§10.3.7, `:779`):
  - left와 right 모두 auto(`:794` 구간): 폭은 shrink-to-fit, x는 static position.
  - 둘 다 지정(`:817`): width auto면 `컨테이닝 폭 − left − right − margin/border/padding`. width도 지정이면 auto margin을 가운데 정렬에 쓴다.
  - 하나만 지정(`:862` 구간): width auto면 shrink-to-fit, 지정된 쪽에서 위치를 잡는다.
- 세로(§10.6.4, `:928`): 같은 구조다. top과 bottom이 모두 있고 height auto면 늘린다(`widthIsStretchedByInsets`, `:474`가 가로 쪽 판정). 그 밖은 내용 높이다.
- static position 이동: `moveToStaticPosition…Horizontally`(`src/core/layout/FrameBox.cpp:460`), `…Vertically`(`:476`). flex 컨테이너의 자식이면 `staticFlexOffset`(`:419`)으로 justify/align을 반영한다(B6.10).
- replaced의 abspos는 `FrameReplaced::layout`(`src/core/layout/FrameReplaced.cpp:644`)이 같은 식으로 처리한다.
- inset 퍼센트: 가로는 컨테이닝 블록 폭, 세로는 높이 기준이다.

### B5.4 relative와 sticky

- `isInFlowPositioned`(`src/core/layout/Frame.cpp:1651`)는 relative와 sticky다.
- relative 박스는 normal flow로 레이아웃한 뒤 등록해 두고(`addToRelativePositionedBoxes`, `:883`), 컨테이닝 블록이 끝날 때 오프셋을 적용한다(`layoutRegisteredRelativePositionedBoxes`, `:920`; `applyRelativePosition`, `src/core/layout/FrameBlockBox.cpp:559`).
- 오프셋 계산은 `relativeLocation`(`:506`)이다.
  - left와 right가 모두 있으면 LTR은 left, RTL은 −right.
  - top이 있으면 top, 없으면 −bottom.
  - 세로 퍼센트는 `specifiedVerticalValue`(`src/core/layout/Frame.cpp:609`)를 거친다. 컨테이닝 블록 높이가 auto면 0이 된다.
- 오프셋은 박스의 x, y를 직접 옮긴다. 흐름상의 자리는 그대로 남는다. 뒤따르는 내용의 레이아웃은 영향을 받지 않는다.
- sticky는 레이아웃 뒤 `FrameDocument::updateStickyOffsets`(`src/core/layout/FrameDocument.cpp:325`)가 스크롤 위치로 오프셋을 계산한다(`computeStickyOffset`, `:232`; `stickyShift`, `:191`). 스크롤이 0인 정적 렌더링에서도 inset 조건에 따라 0이 아닌 이동이 나올 수 있다(추정. 세부는 읽지 않았다).

### B5.5 z-index와 페인트 순서

레이아웃 범위 밖이다. `computeStyleFlags`가 stacking context 조건을 함께 계산한다(`src/core/layout/Frame.cpp:1726`의 BFC 조건 뒤).

## B6. Flexbox

구현 파일은 `src/core/layout/FrameFlexibleBox.cpp`다. 이 절의 `:줄`만 적힌 인용은 이 파일이다.

### B6.1 진입과 전체 순서

- 클래스: `FrameFlexibleBox`(`src/core/layout/FrameFlexibleBox.h:121`), 스택 객체 `FlexFormattingContext`(`:47`), 줄 하나를 나타내는 `FlexLine`(`:32`).
- `FrameFlexibleBox::layoutFlex`(`:2191`)가 진입점이다. 순서는 고정이다.
  - `layoutMain`(`:976`): `computeMainSize` → `applyFlexFactor` → `resolveMainMargin` → `applyJustifyContent`.
  - `layoutCross`(`:1684`): `computeCrossSize` → `resolveCrossMargin` → `applyAlignSelf` → `applyAlignContent`.
- 스펙 §9의 되돌아가기(예: cross 크기 확정 뒤 main 재계산)는 없다.
- column 컨테이너가 기준 크기 측정 중이면 `layoutMain`만 한다(`:2191` 함수 앞부분).
- flex 아이템이 아닌 자식(abspos)은 끝에 `layout(ResolveAll)`한다.
- `-webkit-box`는 같은 클래스가 처리하고 `isStandardMode()`(`:2296`)로 분기한다.

### B6.2 아이템 결정

- 자식은 blockify된다(`src/core/layout/FrameTreeBuilder.cpp:1098`). 연속한 텍스트와 inline은 익명 블록 하나가 된다(`insertFlexItemChild`, `src/core/layout/FrameTreeBuilder.cpp:275`).
- 아이템 표시는 `Frame::markFlexItem`(`src/core/layout/Frame.cpp:2121`)이고 참여 여부는 `doesParticipateInFlexFormattingContext`(`:984`)다. 공백 전용 텍스트와 abspos 자식만 든 익명 블록은 빠진다. abspos 자식 자체도 아이템이 아니다.
- `order`는 `std::stable_sort`로 정렬한다(`:431`).
- `visibility: collapse`의 flex 전용 처리는 없다.

### B6.3 가용 공간

- `computeAvailableSpace`(`:99`): 컨테이너의 main/cross 가용 크기를 정한다. abspos 컨테이너는 inset에서 유도하고, aspect-ratio도 반영한다. 정해지지 않은 축은 `intMaxForLayoutUnit`이다.
- gap은 `row-gap`/`column-gap`을 축에 맞춰 읽는다(생성자 `:58` 안).

### B6.4 flex base size

- `FlexFormattingContext::basisSize`(`:149`)가 캐시를 확인하고 `FrameFlexibleBox::basisSize`(`:1776`)를 부른다. 캐시는 `LayoutContext::testBasisSizeCache`(`src/core/layout/Frame.cpp:1086`)와 박스별 `FlexItemMeasureMemo`(`src/core/layout/FrameBox.h:73`)다.
- 측정 중에는 아이템의 min/max를 임시로 치운다(`MinMaxWidthHeightRestorer`, `:1718`).
- 분기:
  - `flex-basis`가 definite면 그 값(box-sizing 반영).
  - replaced이고 비율이 있으면 cross 크기에서 유도.
  - row 컨테이너의 content 기준: 아이템을 `layout(ResolveWidth)`해서 폭을 얻는다. width auto 아이템은 fit-content가 된다. 단 `flex-shrink: 0`이면 예외다(`src/core/layout/FrameBlockBox.cpp:139`).
  - column 컨테이너의 content 기준: 아이템을 실제로 레이아웃해서 높이를 얻는다.
- `-webkit-line-clamp`: `lineClamp()`(`:2169`)가 줄 수를 주고, 기준 크기 측정에서 그 줄 수까지만 높이로 센다. 말줄임표는 `layoutFlex` 끝에서 붙인다.

### B6.5 main 크기와 줄 나누기

- `computeMainSize`(`:417`)가 아이템마다 base size와 hypothetical main size를 구한다.
- 자동 최소 크기(`min-width: auto`)는 `automaticMinimumMainSize`(`:230`)다. content 크기 제안과 지정 크기 제안 중 작은 값이다.
  - 컨테이너의 main 크기가 정해지지 않았을 때만 적용한다. 주석: "Otherwise a flex-basis:0 item collapses to 0 and siblings overlap". 스펙은 항상 적용한다.
  - row의 최소는 `src/core/layout/FrameBox.cpp:4893`, column의 최소는 `src/core/layout/FrameBox.cpp:5020`에서 적용한다. column은 "첫 줄 높이 또는 definite 높이"로 근사한다(`LayoutContext::lookupFirstLineOrDefiniteHeight`, `src/core/layout/Frame.cpp:1015`).
- 줄 나누기는 greedy다. hypothetical 크기의 margin box(`marginBoxWidth`, `:34`; `marginBoxHeight`, `:39`)와 gap을 누적해 넘치면 새 줄이다.
- column 컨테이너의 높이가 정해지지 않았으면 wrap하지 않는다.

### B6.6 flex 비율 분배

`applyFlexFactor`(`:583`).

- line-clamp가 걸린 컨테이너는 건너뛴다.
- 남는 공간이 0이면 건너뛴다. 양수면 grow, 음수면 shrink다.
- 구조는 스펙 §9.7의 freeze 반복이다(`isMainSizeFlexible`, `:523`; `sumOfUsedupMainSize`, `:559`).
  - flex 비율 합이 1 미만이면 남는 공간에 그 합을 곱한다.
  - shrink는 `flex-shrink × base size` 가중이다.
  - min/max 위반이 있으면 그 아이템을 고정하고 다시 돈다.
- 스펙과 다른 점:
  - shrink 결과를 정수 px로 올림한다(`std::ceil`, `:726`). 주석 "shortcut: shrunk sizes still round up to whole pixels". 합이 컨테이너를 1px 안팎 넘을 수 있다.
  - 비표준 보정이 있다(`:641`). overflow가 visible이 아닌 아이템이 있고 모든 아이템의 `flex-basis`가 길이가 아닐 때의 처리다.
  - 결과는 0 미만이 되지 않는다.

### B6.7 main 축 정렬

- `resolveMainMargin`(`:794`): auto margin은 남는 공간이 양수일 때만 나눠 갖는다.
- `applyJustifyContent`(`:878`): flex-start, flex-end, center, space-between, space-around를 지원한다. space-around는 남는 공간이 음수면 center로, space-between은 flex-start로 떨어진다. `space-evenly`, `left`, `right`, `safe`는 없다(enum은 `src/core/style/Style.h:209`).
- 방향: `isLtrDirection`(`:2110`), `isTtbDirection`(`:2141`), `isColumnDirection`(`:2157`). `-webkit-box`의 RTL 일부는 `STARFISH_UNIMPLEMENTED`다(`:2127`).

### B6.8 cross 크기와 정렬

- `computeCrossSize`(`:1287`)가 아이템을 확정된 main 크기로 레이아웃한다(`layoutFlexItem`, `:1154`).
  - 아이템의 `ComputedStyle`을 임시로 고쳐 쓴다. `MainSizeFixer`(`:1017`)와 `CrossSizeFixer`(`:1083`)가 width/height를 Fixed로 바꾸고 소멸 시 되돌린다. 포팅에서는 "강제 크기" 인자를 넘기는 것이 낫다.
  - 컨테이너의 `max-height`를 아이템에 내려 주는 처리와 테이블 아이템 전용 분기가 `MainSizeFixer` 안에 있다.
- 줄의 cross 크기는 아이템 margin box의 최대값이다. 줄 사이에 gap을 넣는다.
- 줄이 하나면 `flex-wrap`과 상관없이 줄의 cross 크기 = 컨테이너의 cross 크기다(`:1405`). 스펙은 `nowrap`(single-line)일 때만 그렇다.
- `align-content: stretch`면 남는 cross 공간을 줄에 고르게 나눈다.
- stretch: `align-self: stretch`이고 cross 크기가 auto이며 cross margin이 auto가 아닌 아이템을 줄 크기로 다시 레이아웃한다. row는 크기가 달라질 때만, column은 항상 다시 한다.
- baseline: row 컨테이너의 `FrameBlockBox` 아이템만 지원한다(`pushBlockBoxAligningAtFirstBaseline`). 첫 줄 ascender를 쓴다.
- `resolveCrossMargin`(`:1470`), `applyAlignSelf`(`:1512`): flex-start, flex-end, center, stretch, baseline을 지원한다. baseline을 쓸 수 없으면 flex-start다. `end`는 start처럼 동작한다(enum은 `src/core/style/Style.h:225`).
- `applyAlignContent`(`:1579`): flex-start, flex-end, center, space-between, space-around, stretch(enum은 `src/core/style/Style.h:235`).

### B6.9 퍼센트 해석

- 아이템의 margin/border/padding은 `computeBorderMarginPaddingWithinFlexContext`(`:1765`)가 푼다.
- 아이템 자식의 퍼센트 높이: 부모가 stretch된 row flex 아이템이면 definite로 본다(`isStretchedRowFlexItem`, `src/core/layout/FrameBox.cpp:5109`; `definiteContentHeight`, `src/core/layout/FrameBox.cpp:5124`). flex 아이템 자신은 `src/core/layout/FrameBlockBox.cpp:416`의 "퍼센트 → auto" 규칙에서 제외된다.

### B6.10 abspos 자식

- flex 아이템이 아니다. 컨테이너를 컨테이닝 블록으로 일반 abspos 레이아웃을 한다.
- inset이 auto인 축의 static position은 컨테이너의 `justify-content`와 자신의 `align-self`로 정한다(`staticFlexOffset`, `src/core/layout/FrameBox.cpp:419`). 일부 `justify-content` 값은 무시한다(`absolutePositionIgnorableFlexJustifyContentValue`, `src/core/layout/FrameBlockBox.cpp:733`).

### B6.11 컨테이너의 고유 폭

`FrameFlexibleBox::computePreferredWidth`(`src/core/layout/FrameBlockBoxInlineLayout.cpp:5539`). row는 아이템 preferred width의 합, column은 최대값이다. 아이템의 min/max로 잘라 낸다. 미구현 항목을 나열한 TODO 주석이 있다(`:5561`). gap을 합에 더하지 않는 것으로 읽힌다(추정).

### B6.12 재레이아웃 횟수

| 경우 | 아이템 하위 트리 레이아웃 횟수 |
|---|---|
| row, stretch 없음 | 기준 크기 측정 1 + 최종 1 |
| row, stretch로 높이 변경 | 위 + 1 |
| column | 기준 크기 측정(실제 레이아웃) 1 + main 확정 1 + cross 확정 1, 최대 4 |

중첩 flex에서 지수적으로 늘지 않도록 캐시를 둔다(`src/core/layout/Frame.cpp:1086`, `:1156`; `src/core/layout/FrameBox.h:73`). 임시로 스타일을 고친 아이템은 `registerModifiedStyleFlexItem`(`src/core/layout/Frame.cpp:1218`)으로 표시한다.

### B6.13 없는 것과 단순화

- 스펙 §9.4 8단계의 일부 조건, `visibility: collapse`.
- `justify-content: space-evenly`/`left`/`right`, `safe`/`unsafe`, `align-self: end`의 정확한 의미.
- column 아이템과 비-블록 아이템의 baseline 정렬.
- 고유 폭에서의 gap(추정).
- shrink 결과의 정수 올림, 자동 최소 크기의 조건부 적용.

## B7. Grid

진입점은 `FrameBlockBox`의 높이 단계 분기(`src/core/layout/FrameBlockBox.cpp:322`)가 부르는 `FrameGridBox::layoutGrid`(`src/core/layout/FrameGridBox.cpp:2398`)다. 스택 객체 `GridFormattingContext`(`src/core/layout/FrameGridBox.h:409`)를 `contentWidth()`로 만들고 `computeColumnsAndRows()`(`src/core/layout/FrameGridBox.cpp:117`)를 한 번 돌린다. 순서는 `buildGridTrackTemplate`(`:1007`) → `layoutGridItems`(`:127`, 좌표 부여와 컨테이너 높이) → `applyJustifyContent`(`:2123`) → `applyJustifyItems`(`:2084`) → `applyAlignItems`(`:2016`) → `layoutNonGridItems`(`:2190`)로 고정이다. CSS Grid의 반복 재해석(행 크기가 열 크기에 되먹임) 단계는 없다.

### 자료구조

- `GridTrack`(`src/core/layout/FrameGridBox.h:254`): `m_size`(base size, 주석상 "including margin, border, and padding"), `m_growthLimit`, `m_flexibleLength`, `m_min`/`m_max`, `GridTrackType`(`:243`: Auto, UnresolvedLength, Length, FlexibleLength, MinMax, MinContent, MaxContent, FitContent).
- 트랙 벡터 `m_gridTemplateColumns`/`m_gridTemplateRows`는 `tracks[0]`이 placeholder라서 인덱스가 곧 1-기반 라인 번호다(`src/core/layout/FrameGridBox.cpp:813`).
- `GridArea`(`src/core/layout/FrameGridBox.h:111`): 아이템 하나와 네 개의 `GridLine`(`:32`, 값·span·custom-ident), 측정 결과(`preferredWidth`, `preferredMinWidth`, `contentHeight`)를 가진다.
- `GridCellTable`(`src/core/layout/FrameGridBox.h:397`): 점유 비트 2차원 벡터. `kMaxTrack = 64`(`:400`)라서 명시 라인이 64를 넘는 아이템은 `classifyGridAreas`(`src/core/layout/FrameGridBox.cpp:329`)에서 어느 목록에도 들어가지 않는다. 배치도 레이아웃도 되지 않는다.
- gap은 생성자(`src/core/layout/FrameGridBox.cpp:81`)에서 `isFixed()`일 때만 읽는다. 퍼센트 gap은 0이 된다.

### 아이템 수집과 배치

- 아이템 판정은 `Frame::markGridItem`(`src/core/layout/Frame.cpp:2141`)이 한다. 공백만 든 익명 블록은 제외된다(`src/core/layout/FrameGridBox.cpp:2344`). 그리드 아이템은 BFC를 만든다(`src/core/layout/Frame.cpp:1752`).
- `createGridAreas`(`src/core/layout/FrameGridBox.cpp:298`)는 `order`로 stable sort하고(`:311`), absolute/fixed 자식은 `m_nonGridItems`로 뺀다(`:319`).
- `placeGridItemsIntoCells`(`:260`)의 순서:
  1. `grid-template-columns/rows`로 명시 트랙을 만든다(`:810`).
  2. 각 아이템의 `grid-row/column-start/end` 문자열을 레이아웃 시점에 다시 토크나이즈한다(`parseGridLine`, `:429`).
  3. 이름 라인을 해석한다(`resolveNamedGridLine`, `:205`). `[name]` 라인과 `grid-template-areas`의 `<area>-start/-end`(`initializeGridTemplateAreas`, `:725`)를 찾고, 없으면 명시 그리드 뒤의 암시 라인으로 본다.
  4. definite 아이템을 먼저 놓는다(`:509`).
  5. `autoPlaceGridAreas`(`:569`)가 스펙 2~4단계를 수행한다. `grid-auto-flow`의 `column`과 `dense`를 지원한다(`:574`). 행이 고정된 아이템(`:617`), 암시 열 수 결정(`:635`), 나머지 커서 배치(`:648`) 순이다.
- 암시 트랙은 `ensureGridLines`(`:519`)가 `grid-auto-columns/rows` 목록을 순환하며 붙인다.
- 최종 목록 `m_orderedGridArea`는 `rowStart` 기준으로 다시 정렬된다(`:294`).
- 단순화:
  - `span <ident>`는 1트랙 span으로 처리한다(주석 `shortcut:`, `:455`).
  - span은 64로 clamp된다(`:453`).
  - 음수 라인 번호를 처리하는 코드가 없다. `double`을 `size_t` setter에 그대로 넣는다(`:464`). 음수 라인은 동작하지 않을 것으로 보인다(추정).

### 트랙 생성

`gridTrackSizeToGridTrack`(`:740`)이 스타일의 트랙 크기를 `GridTrack`으로 바꾼다.

- 열의 길이·퍼센트는 `m_availableWidth` 기준으로 즉시 px가 된다. 가용 폭이 0일 때의 퍼센트는 auto로 본다.
- 행은 `definiteContainerHeight()`(`:1454`: 고정 height, definite height, aspect-ratio)가 있을 때만 해석한다. 아니면 `kUnresolvedLength`가 된다.
- `fr`, `minmax()`, `min-content`, `max-content`, `fit-content()`(`:793`), `repeat(n, …)`(`:872`, 상한 `kGridMaxRepeatTracks` = 10000)을 지원한다.
- `repeat(auto-fill|auto-fit)`(`:885`)의 제약:
  - 열에만 적용된다. 행은 FIXME로 무시한다(`:890`).
  - 인자가 `minmax()` 하나(`:915`)이거나 길이 목록(`:969`)일 때만 동작한다. 그 밖은 경고만 낸다(`:1002`).
  - `minmax()` 경우에는 먼저 아이템 수만큼만 반복하고, auto-fill이면 남는 공간에 더 채워서 auto-fit을 흉내 낸다. 빈 트랙을 접는 처리는 없다.

### 트랙 크기 결정

`buildGridTrackTemplate`(`:1007`) 안에서 열을 먼저, 행을 나중에 처리한다.

1. `initializePreferredWidths`(`:1098`): 아이템별로 `PreferredWidthContext`를 돌려 max-content와 min-content에 고정 margin·border·padding을 더한다. `LayoutContext`의 그리드 아이템 캐시를 쓴다. 스크롤 컨테이너 아이템의 자동 최소는 0이다(`#min-size-auto` 주석, `:1135`).
2. `resolveIntrinsicColumnTrackSizes`(`:1154`): span 1 아이템만 본다. auto와 암시 트랙은 base = min-content, growth limit = max-content다. `fit-content`는 `:1179`, `minmax`는 고정 또는 auto인 min과 고정 max만 처리한다(`:1190`, "TODO: min- and max-content").
3. `increaseColumnGridTracksForSpans`(`:1231`): span 아이템의 max-content 부족분을 걸친 auto 트랙에만 균등하게 나눈다. fr 트랙을 하나라도 걸치면 건너뛴다. 스펙의 3.1~3.6 단계는 주석으로만 나열되어 있다.
4. `maximizeColumnTracks`(`:1313`): 남는 폭을 auto, fit-content, 고정 max를 가진 minmax 트랙에 growth limit까지 균등 반복 분배한다.
5. `expandFlexibleColumnTracks`(`:1369`): `남는 폭 × fr / Σfr`이다(Σfr < 1이면 1). `max(base, 몫)`을 한 번만 적용한다. 스펙의 "find the size of an fr" 반복은 없다.
6. `stretchAutoColumnTracks`(`:1412`): `justify-content`가 normal 또는 stretch일 때(`canStratchItem`, `:2407`) auto 트랙에 균등하게 더한다.
7. `initializeContentHeights`(`:1517`): 각 아이템을 확정된 열 폭으로 실제 레이아웃해서(`layoutGridItemFrameBox(…, true)`) 높이를 얻는다.
8. `applyImplicitTrackSizing`(`:1478`): 컨테이너 높이가 definite이고 fr 행이 없으면 auto 행에 `(높이 − 고정 행) / n`을 준다. 여기서 gap은 빼지 않는다.
9. `resolveIntrinsicRowTrackSizes`(`:1543`)와 `increaseRowGridTracksForSpans`(`:1581`): 행은 콘텐츠 높이로 올린다.
10. `expandFlexibleRowTracks`(`:1622`): definite 높이면 남는 높이를 fr 비율로 나눈다. indefinite면 fr 행 중 최대 콘텐츠 높이에 fr 값을 곱한다.
11. `stretchAutoRowsToMinHeight`(`:1677`): `align-content: stretch`, height auto, definite min-height일 때만 동작한다.
12. `layoutGridItemFrameBoxes`(`:1730`): 최종 레이아웃.

### 아이템 레이아웃과 정렬

- `layoutGridItemFrameBox`(`:1737`)는 아이템의 `ComputedStyle`을 임시로 고쳐 쓴다. width, height, margin, padding, border를 Fixed 값으로 바꾸고 일반 `layout(ResolveAll)`을 부른다. `GridLayoutScope`(`:35`)가 소멸 시 원래 값으로 되돌린다.
- stretch가 아니고 자기 정렬(start/center/end)이면 폭은 `min(max-content, 트랙)`이다(`:1824`). aspect-ratio가 있거나 replaced인 아이템은 auto 변을 유지한다(`:1788`).
- 아이템당 레이아웃 횟수는 preferred-width 측정 1회, width-only 1회, 최종 1회다. 최종은 `needsGridItemLayout`(`:2279`)이 변화를 감지할 때만 돈다.
- auto margin은 가로만 지원하며 `layoutGridItems`에서 처리한다(`:141`). 세로 auto margin은 0으로 놓는다("TODO: auto margins absorb…", `:1840`).
- `justify-content`는 start/stretch/normal/center/end만 된다. space-* 계열은 경고만 낸다(`:2163`).
- `align-self`는 stretch/start/center/end만 된다. baseline은 경고만 낸다(`:2077`).
- `align-content`로 행을 분배하는 코드는 없다. 값은 `:1681`에서만 참조한다.
- 컨테이너의 auto 높이는 행 합과 gap이다(`:177`).

### abspos와 고유 크기

- absolute 자식은 자체 레이아웃을 한 뒤, 양쪽 inset이 모두 auto인 축만 컨테이너 content box 안에서 자기 정렬한다(`:2206`). grid-area를 컨테이닝 블록으로 삼는 배치는 없다.
- fixed 자식은 `repositionFixedNonGridItem`(`:2240`)이 처리한다. px inset만 되고 나머지는 `STARFISH_UNIMPLEMENTED`다(`:2258`).
- 컨테이너의 preferred width는 `FrameGridBox::computePreferredWidth`(`src/core/layout/FrameBlockBoxInlineLayout.cpp:5719`)가 계산한다. 가용 폭 0(stretch 불가면 remaining width)으로 그리드 전체를 실제로 돌리고 열 합을 취한다(`src/core/layout/FrameGridBox.cpp:105`). min-content와 max-content를 같은 값으로 보고한다. 측정 후 자신과 아이템을 다시 dirty로 만들며, 결과는 `FlexItemMeasureMemo`에 캐시한다.

### 없는 것

- subgrid, masonry, baseline 정렬.
- 음수 라인(추정), 이름 라인까지의 span.
- 행 방향 auto-repeat, 빈 auto-fit 트랙 접기.
- 퍼센트 gap.
- `align-content`와 `justify-content`의 space-* 분배.
- `direction: rtl` 반영. 파일에 direction 처리 코드가 없다.
- 스펙 순서의 intrinsic 분배(3.1~3.6)와 fr 반복 알고리즘.
- 행 크기 변화에 따른 열 재계산.

## B8. Tables

### 박스 구조와 생성

- 계층:
  - `FrameTableObjectBox : FrameBlockBox`(`src/core/layout/FrameTableObjectBox.h:32`)가 공통 기반이다.
  - 그 아래 `FrameTableBox`(`src/core/layout/FrameTableBox.h:254`), `FrameTableCaptionBox`(`src/core/layout/FrameTableCaptionBox.h:27`), `FrameTableSectionBox`(`src/core/layout/FrameTableSectionBox.h:104`), `FrameTableRowBox`(`src/core/layout/FrameTableRowBox.h:30`), `FrameTableCellBox`(`src/core/layout/FrameTableCellBox.h:30`)가 있다.
  - `FrameTableColBox`는 `FrameTableCellBox`를 상속한다(`src/core/layout/FrameTableColBox.h:31`). col과 colgroup을 겸한다.
- `display` 값에서 프레임 타입으로의 매핑은 `FrameTreeBuilder::createFrame`의 분기다(`src/core/layout/FrameTreeBuilder.cpp:908`). 테이블 계열 display에 `visibility: collapse`면 프레임을 만들지 않는다(`src/core/layout/FrameTreeBuilder.cpp:855`).
- 별도의 table wrapper box는 없다. `FrameTableBox` 하나가 wrapper 겸 grid box이고 caption은 그 자식이다. caption을 뺀 grid box 영역은 `m_tableRect`에 기록한다(`src/core/layout/FrameTableBox.cpp:1580`). 테이블의 배경과 테두리는 이 rect로 그린다(`src/core/layout/FrameTableBox.cpp:1824`, `makeRect` `:1833`).
- 헤더 주석: "Table has its own table layout algorithm, that has minimum interaction with the existing box layout algorithm."(`src/core/layout/FrameTableBox.h:32` 부근). Section, Row, Col의 `layout()`은 호출되면 assert다(`src/core/layout/FrameTableSectionBox.cpp:496`, `src/core/layout/FrameTableRowBox.cpp:222`, `src/core/layout/FrameTableColBox.cpp:79`).
- colspan, rowspan, span은 HTML `<td>/<th>/<col>` 요소 속성에서만 읽는다. `display: table-cell`인 div의 속성은 무시한다(`src/core/layout/FrameTableCellBox.cpp:224`, `:242`, `src/core/layout/FrameTableColBox.cpp:47`).

### 익명 테이블 객체 fixup

프레임 트리 구축 시 삽입 단계에서 처리한다. 별도의 사후 패스는 없다. `FrameTreeBuilder::insertChild`(`src/core/layout/FrameTreeBuilder.cpp:462`)가 테이블 계열 프레임이나 테이블 내부 컨테이너의 자식을 `insertTableObjectChild`(`:419`)로 보낸다.

- `isProperTableChild`(`:327`)가 올바른 부모-자식 쌍을 정의한다.
  - table ← colgroup, caption, section
  - colgroup ← col
  - section ← row
  - row ← cell
  - cell, caption ← 테이블 객체가 아닌 것 또는 table
- 맞지 않으면 직전에 만든 익명 조상 체인(`ctx.lastAnonymousTableObjectParent()`, `:108`)을 위로 훑어 재사용한다(`findProperAnonymousTableObjectParent`, `:353`).
- 그래도 없으면 `createAnonymousTableObjectParent`(`:372`)가 한 단계 위 익명 박스를 만들고 재귀적으로 삽입한다.
  - colgroup, caption, section → 익명 table (inline 흐름 안이면 `inline-table`)
  - col → 익명 colgroup
  - row → 익명 row-group
  - cell → 익명 row
  - 그 밖(테이블, 섹션, 행 안의 일반 콘텐츠) → 익명 cell
- 연속된 형제는 같은 익명 부모에 모인다. 컨텍스트는 `:1269`에서 비우고 `:1366`에서 복원한다.
- table, section, row, colgroup 바로 아래의 공백 전용 텍스트는 버린다(`isIgnorableWhiteSpace`, `:444`).
- col과 colgroup 아래의 col 아닌 자식은 버린다(`:505`).

### 레이아웃 진입과 자료구조

- 폭 단계는 `src/core/layout/FrameBlockBox.cpp:108`이 `computeTableWidth`(`src/core/layout/FrameTableBox.cpp:70`)를 부른다. 내부 순서는 `formingATable`(`:93`) → `calCellWidth`(`:517`) → `calCellWidthsWithColspans`(`:1442`) → `layoutWidth`(`:1491`)다.
- 높이 단계는 `src/core/layout/FrameBlockBox.cpp:298`이 `layoutTable`(`src/core/layout/FrameTableBox.cpp:79`) → `layoutHeight`(`:1540`)를 부른다.
- `formingATable`은 HTML "forming a table"의 슬롯 모델을 만든다(`Table`, `Row`, `Cell`, `ColGroup`: `src/core/layout/FrameTableBox.h:162`, `:94`, `:51`, `:124`). downward-growing cell과 th 헤더 할당은 TODO다(`src/core/layout/FrameTableBox.cpp:184`, `:226`). `m_table`은 이 함수와 `cellAtSlot`(`:234`) 밖에서는 쓰이지 않는다. 실제 치수 계산에는 관여하지 않는 것으로 보인다(추정).
- 실제 계산이 쓰는 자료:
  - 섹션별 `m_grid`(`GCVector<RowStruct*>`, `src/core/layout/FrameTableSectionBox.h:185`). `resetIfNeeds`(`src/core/layout/FrameTableBox.cpp:350`)가 레이아웃 패스당 한 번 다시 만든다(`ctx.didResetTable`, `src/core/layout/Frame.h:685`).
  - 열 배열 `m_columnWidths`(`GCVector<ColSizeStruct*>`). `ColSizeStruct`(`src/core/layout/FrameTableBox.h:209`)는 `id, cellWidth, maxSpecifiedWidth, maxPercentageWidth, minCellWidth, maxCellWidth, isNullCell`을 가진다.
  - `m_cellsInTheFirstRow`: 첫 비어 있지 않은 행의 셀들. colspan으로 가려진 칸은 nullptr다(`collectCellsInTheFirstRow`, `:474`).
  - `m_colBoxes`(`collectColBoxes`, `:1361`).
- 셀의 열 인덱스는 `calAbsoluteColumnIndicesForCells`(`src/core/layout/FrameTableSectionBox.cpp:233`)가 정한다.
  - colspan은 같은 행의 뒤 셀을 `colspan-1`만큼 민다(`:263`).
  - rowspan은 아래 행들에서 그 열 이상의 셀을 +1만 민다(`:280`). 걸친 셀의 colspan은 반영하지 않는다.
  - 섹션 경계를 넘지 않는다(`:286`).

### 열 폭 정보 수집

`collectColumnWidthInfo`(`src/core/layout/FrameTableBox.cpp:419`)가 최대 2회 돈다.

1. 각 셀에서 `FrameTableCellBox::collectCellWidthInfo`(`src/core/layout/FrameTableCellBox.cpp:62`)를 부른다.
   - `PreferredWidthContext`(가용 폭 `LayoutUnit::max()`)로 min-content와 max-content를 구한다.
   - `m_minCellWidth`와 `m_maxCellWidth`는 여기에 border와 padding을 더한 값이다.
   - definite `min-width`/`max-width`는 값이 더 작을 때만 각각을 낮춘다(`:75`, `:81`). 즉 `min-width`가 하한이 아니라 상한처럼 작동한다. 스펙과 다르다.
2. 섹션별 `collectCellWidthInfo`(`src/core/layout/FrameTableSectionBox.cpp:178`)가 열을 집계한다.
   - colspan이 1인 셀만 열의 min/max에 기여한다(`:209`).
   - definite width는 border-box 값으로 `maxSpecifiedWidth`의 max가 된다.
   - 퍼센트는 `maxPercentageWidth`의 max가 된다.
3. 섹션 결과를 `collectColumnWidths`(`src/core/layout/FrameTableBox.cpp:1713`)로 열별 max 병합한다.
4. 레이아웃용이면 모든 셀의 content 폭을 일단 max로 둔다(`useMaxCellWidth`, `src/core/layout/FrameTableCellBox.cpp:87`).
5. 어떤 셀도 시작하지 않는 열(`isNullCell`)이 있으면 그 열을 덮는 셀의 colspan을 1로 리셋하고 한 번 더 돈다(`resetColspanIfPossible`, `src/core/layout/FrameTableBox.cpp:1265`, 주석 "Remove unneeded colspan", `:461`).

### fixed와 auto, 열의 auto 판정

- fixed 모드 조건은 `isInFixedMode`(`src/core/layout/FrameTableBox.cpp:1193`)다. `table-layout: fixed`이고 width가 auto도 max-content도 아닐 때다(주석 "css-tables-3 §3.5.1").
- fixed 모드의 열 폭 출처는 width가 auto가 아닌 `<col>` 박스다. 없으면 첫 행 셀이다(`cellFromFirstRowOrColGroup`, `:1388`; `fixedModeColumnWidth`, `:1211`). auto와 퍼센트 열은 최소 폭 0으로 센다. `<col>` 폭은 fixed 모드에서만 `ColSizeStruct`에 주입된다(`:635`).
- `isCellWidthAuto`(`:1749`)의 판정:
  - 테이블 width가 auto면 열 안의 어느 셀이든 지정 폭이 있으면 지정 열이다.
  - 테이블 width가 있으면 `<col>` 또는 첫 행 셀의 width만 본다. 그 밖의 행에 지정된 폭은 무시한다.
- 퍼센트와 길이를 섞은 `calc()`는 auto 취급이다(`isAutoColumnWidth`, `:1206`).

### 테이블 폭과 열 폭 분배 (`calCellWidth`, `src/core/layout/FrameTableBox.cpp:517`)

주석(`:558`): "Followed the algorithm from css-tables-3 #width-distribution except when table width is given, we simple use the width (following how blink works)". CSS 2.1 §17.5.2.2나 css-tables-3의 guess 선택식을 그대로 구현한 것은 아니다.

1. 테이블 min/max 폭을 구한다. `mbp + spacing + Σ(열 min|max + spacing)`이며 fixed 모드의 min은 `fixedModeColumnWidth`다. caption의 min-content가 하한이다(`captionMinContentWidth`, `:1135`).
2. 사용 폭 후보를 정한다(`:576`).
   - width가 auto 또는 fit-content면 `max(minTableWidth, 부모 content 폭) − margin`이고 `hasTableWidth = false`다. 폭이 주어지지 않은 테이블은 일단 컨테이닝 블록 폭을 가용 폭으로 삼고, 뒤에서 열을 max-content로 cap한다.
   - 지정 폭이면 `borderBoxWidth`(`:1162`)를 쓴다. `box-sizing`을 존중한다.
   - `min-content`/`max-content` 키워드는 각각 1번의 값이다.
3. `max-width`(`:603`)와 `min-width`(`:611`)로 clamp한다. `min-width`가 폭을 키우면 `hasTableWidth = true`가 된다. 주석 `shortcut:`에 따르면 퍼센트 열이 auto 테이블의 max-content를 부풀리는 효과는 계산하지 않는다.
4. `tableContentWidth = tableWidth − border`이고 separate 모델일 때만 padding도 뺀다(`:630`). `availableWidth = tableContentWidth − spacing × (열 수 + 1)`이다(`:660`).
5. 초기 후보를 넣는다(`setCandidateCellWidthsAndReturnCellInfo`, `:1289`).
   - auto 열은 max-content다.
   - 길이 열은 border-box 지정 폭이다.
   - 퍼센트 열은 `availableWidth × %`다.
   - auto 모드에서는 min 미만이면 min으로 올리고 "min 고정" 목록에 넣는다.
6. 테이블 폭이 주어진 경우(`:671`):
   - 퍼센트 합이 100%를 넘으면 비례 축소한다(`:687`).
   - auto 열이 없으면(`:720`) 지정 폭 열들이 `availableWidth`를 자기 폭 비율로 나눠 가진다(`proportionalShare`, `:508`). 늘기도 줄기도 한다. fixed 모드에서는 지정 폭 아래로 줄지 않아 넘칠 수 있다. 전부 퍼센트이고 합이 모자라면 퍼센트 비율로 정규화한다(`:800`).
   - auto 열이 있고 fixed 모드면(`:820`) 남는 폭을 auto 열에 균등 분배한다. 남는 폭이 없으면 0이다.
   - auto 열이 있고 auto 모드면(`:840`) 남는 폭을 auto 열의 max-content 비율로 나눈다. min 미만이 되는 열은 min으로 고정한다(prescan). 내용이 없는 열은 균등 몫을 받는다. 합이 넘치면(`:889`) 퍼센트 열(`calCellWidthsWithPercentageWidths`, `:1398`), px 열(`calSpecifiedWidthInPixel`, `:392`, 지정 폭 이하로만 축소) 순으로 다시 줄인다.
7. 테이블 폭이 없는 경우(`:969`):
   - auto 열이 없으면(`:976`) 컨테이너가 열 합보다 좁을 때만 비례 축소한다. 늘리지 않는다.
   - auto 열이 있으면 `(content 폭 − 지정 폭 합 − min 고정 합)`을 max-content 비율로 나누고 `[min, max]`로 clamp한다. min에 걸린 열을 빼고 반복한다(`do…while`, `:1066`). 이후 필요하면 퍼센트 열과 px 열을 줄인다.
8. `hasTableWidth`일 때만 테이블 폭을 반환한다. `layoutWidth`가 행 폭과 이 값 중 큰 쪽을 쓴다(`:1531`).

### colspan

- 열의 min/max는 colspan이 1인 셀만으로 정해진다. 걸친 셀의 내용 폭은 열에 분배되지 않는다. 걸친 셀의 내용이 열 합보다 넓으면 넘친다. 스펙과 다르다.
- `FrameTableSectionBox::calCellWidthsWithColspans`(`src/core/layout/FrameTableSectionBox.cpp:302`)는 반대로 걸친 셀의 min/max를 걸친 열들의 합과 사이 spacing 이상으로 올리기만 한다.
- 걸친 셀의 사용 폭은 걸친 열의 `cellWidth` 합과 사이 spacing이다(`src/core/layout/FrameTableBox.cpp:1442`).
- 첫 행의 colspan 셀이 시작하는 열은 후보 폭을 `maxSpecifiedWidth` 또는 `maxCellWidth`로 둔다(`setCandidateCellWidthsAndReturnCellInfo`, `src/core/layout/FrameTableBox.cpp:1289` 함수 안).

### 가로 배치

- `FrameTableRowBox::layoutWidth`(`src/core/layout/FrameTableRowBox.cpp:72`)가 셀 x를 정한다. `x = spacing`에서 시작해 열 폭과 spacing을 누적한다. 위 행의 rowspan이 차지한 열은 건너뛴다. 행 폭은 누적값에 마지막 spacing을 더한 값이다.
- 섹션 폭은 행 폭의 max다(`src/core/layout/FrameTableSectionBox.cpp:387`).
- 테이블 폭은 `max(섹션, caption, givenWidth − border − padding) + padding + border`다(`src/core/layout/FrameTableBox.cpp:1491`).
- 셀 내부 폭 레이아웃은 높이 단계로 미룬다(`src/core/layout/FrameTableCellBox.cpp:97`).

### caption

- `FrameTableCaptionBox::layoutWidth`(`src/core/layout/FrameTableCaptionBox.cpp:31`): auto 폭은 max-content(shrink-to-fit)다.
- auto 폭 caption은 테이블 폭 계산에서 `STARFISH_UNIMPLEMENTED()` 경고만 남긴다(`src/core/layout/FrameTableBox.cpp:1514`). 폭에 기여하는 것은 min-content 하한뿐이다.
- 높이 단계에서 caption 폭을 `테이블 폭 − caption margin`으로 덮어쓰고 일반 블록 레이아웃을 한다(`:1562`, `:1691`).
- `caption-side`는 top과 bottom만 있다(`src/core/style/Style.h:471`). 같은 쪽 caption이 여러 개면 문서 순서로 쌓는다.

### 높이와 세로 배치 (`layoutHeight`, `src/core/layout/FrameTableBox.cpp:1540`)

배치 순서는 top caption(`:1554`) → 첫 `table-header-group`(`:1593`, `thead()`는 `src/core/layout/FrameTableBox.h:318`) → 나머지 섹션(문서 순서. 두 번째 이후의 header/footer group은 일반 row-group으로 취급) → 첫 `table-footer-group` → bottom caption(`:1683`)이다.

- 섹션(`FrameTableSectionBox::layoutHeight`, `src/core/layout/FrameTableSectionBox.cpp:408`): 시각 순서상 첫 섹션만 위쪽 spacing으로 시작한다(`:413`). 행마다 `높이 + spacing`을 누적한다.
- 행(`FrameTableRowBox::layoutHeight`, `src/core/layout/FrameTableRowBox.cpp:131`):
  - 각 셀을 `FrameBlockBox::layout(ResolveHeight)`로 레이아웃한다(`src/core/layout/FrameTableCellBox.cpp:104`). 첫 줄 baseline 수집용 스택을 쓴다(`:140`).
  - 행 높이는 `max(rowspan이 1인 셀 높이의 max, 행의 definite height)`다(`:150`, `:177`).
  - 퍼센트 행 높이는 무시한다. 주석: "The spec does not define how to calculate the height when the height is specified in percentage"(`:170`). calc는 미지원이다.
  - 셀들은 셀 높이의 max로 늘어난다(`:159`). 행의 지정 높이까지 늘리지는 않는다.
  - 행 안의 abspos와 relpos 등록 박스를 여기서 처리한다(`:180`).
- 셀의 `height`는 최소값이다(주석 "CSS2 §17.5.3", `src/core/layout/FrameBlockBox.cpp:467`).
- rowspan:
  - 걸친 셀은 행 높이에 기여하지 않는다.
  - 셀 높이는 `max(자기, Σ걸친 행 + 사이 spacing)`이다(`calCellHeightsWithRowspans`, `src/core/layout/FrameTableSectionBox.cpp:343`). 섹션 밖으로는 걸치지 않는다(`:374`).
  - 걸친 셀이 더 크면 행은 키우지 않고 섹션 높이만 열별 셀 높이 합의 max로 키운다. 주석: "Blink does not increase the row's height, while Firefox does. We follow how Blink does"(`:432`).
- 초과 높이 분배(`src/core/layout/FrameTableBox.cpp:1660`):
  - 테이블의 definite height나 aspect-ratio 높이에 min/max를 적용한 값이 섹션 합보다 크면 차이를 전체 행 수로 균등하게 나눈다(`numOfRowsInTheTable`, `:1811`). 비례 분배나 퍼센트 행 고려는 없다.
  - 각 행의 모든 셀 높이에 그 값을 더한다(`increaseRowHeightBy`, `src/core/layout/FrameTableSectionBox.cpp:470` → `increaseCellHeightBy`, `src/core/layout/FrameTableRowBox.cpp:186`).
  - 코드 그대로 읽으면 행 y 이동량은 직전 행의 증가분만 쓰고 누적하지 않는다. 뒤 섹션의 y도 다시 잡지 않는다. 행이 3개 이상이거나 섹션이 여럿이면 겹칠 수 있다(추정).

### 셀 vertical-align과 baseline

- 모든 높이가 확정된 뒤 마지막 단계(`src/core/layout/FrameTableBox.cpp:1705`)에서 처리한다. 섹션(`src/core/layout/FrameTableSectionBox.cpp:488`) → 행(`src/core/layout/FrameTableRowBox.cpp:201`) 순으로 내려가며, 행 baseline은 셀 baseline의 max다(`:210`).
- `FrameTableCellBox::applyVerticalAlign`(`src/core/layout/FrameTableCellBox.cpp:143`)의 오프셋:
  - top: 0
  - bottom: `contentHeight() − ctx.contentHeight(this)`. 뒤 항은 `FrameBlockBox::computeContentHeight`(`src/core/layout/FrameBlockBox.cpp:228`) 안에서 등록한 내용의 자연 높이다.
  - middle: 위 차이의 절반(`:157`)
  - baseline, sub, super, text-top, text-bottom, 수치: `행 baseline − 셀 baseline`
- 오프셋은 자식 블록 박스 또는 line box를 `moveY`해서 적용한다(`:176`).
- 셀 baseline은 첫 line box의 ascender 위치다. 없으면 행 baseline 또는 content 높이다(`calBaseline`, `:190`).
- baseline 정렬이 행 높이를 다시 키우지 않는다. 정렬이 높이 확정 뒤에 돌기 때문이다.
- `inline-table`의 baseline은 `FrameTableBox::calBaseline`(`src/core/layout/FrameTableBox.cpp:1927`)이 계산한다. 주석에 "NOTE : The implementation is in progress"가 있다.

### border-collapse, border-spacing, empty-cells

- collapsing border 모델의 충돌 해소(CSS 2.1 §17.6.2.1)는 구현되어 있지 않다. 섹션 페인트에 "TODO : Below should be fixed when 'border-collpase:collapse' is supported"가 있다(`src/core/layout/FrameTableSectionBox.cpp:172`).
- `collapse`의 효과는 세 가지다.
  - border-spacing의 사용값이 0이 된다(`usedHorizontalBorderSpacing`, `src/core/layout/FrameTableBox.cpp:1174`; `usedVerticalBorderSpacing`, `:1184`).
  - 테이블 padding을 무시한다(`isPaddingIgnored`, `src/core/layout/Frame.h:2538`; `src/core/layout/FrameBox.cpp:220`).
  - 스타일 단계에서 흉내 낸다. collapse 테이블의 `tr` 안 `td/th`는 border-top/bottom을 `inherit`로 받는다. 첫 셀은 left, 마지막 셀은 right도 받는다(`HTMLTablePartElement::styleForPresentationAttribute`, `src/core/dom/HTMLTablePartElement.cpp:43`의 `:71` 분기).
- 따라서 인접 셀의 테두리는 합쳐지지 않고 각자 그려진다(추정).
- border-spacing은 가로와 세로가 따로이며 양 끝과 열·행 사이에 들어간다.
- `empty-cells: hide`는 페인트에서만 작용한다. 배경과 테두리를 생략한다(`src/core/layout/FrameTableCellBox.cpp:132`). "빈 셀" 판정은 `emptyContent`(`:109`)다. `white-space`가 normal 또는 nowrap일 때 공백 전용 텍스트만 있는 경우다. 폭이 0인 셀도 그리지 않는다(`:138`).
- 행, 섹션, 열의 배경은 각 셀 뒤에 부분 페인트한다(`src/core/layout/FrameTableObjectBox.cpp:49`). Col 박스 자체는 레이아웃도 페인트도 하지 않는다(`src/core/layout/FrameTableColBox.cpp:85`).

### 퍼센트 폭과 preferred width

- 테이블의 퍼센트 width는 부모 content 폭 기준이다(`src/core/layout/FrameTableBox.cpp:1162`).
- 열의 퍼센트는 `availableWidth` 기준이다. 합이 100%를 넘으면 정규화한다.
- 퍼센트 width 테이블은 컨테이너 폭이 변하면 항상 다시 레이아웃한다(`src/core/layout/Frame.cpp:2501`).
- `FrameTableBox::computePreferredWidth`(`src/core/layout/FrameBlockBoxInlineLayout.cpp:5786`):
  - max는 `spacing + Σ(maxCellWidth + spacing)`이다.
  - min은 `Σ minCellWidth`다. fixed 모드에서는 `fixedModeColumnWidth`를 쓴다.
  - definite width가 있으면 그 값이 min과 max를 모두 대체한다.
  - 퍼센트는 무시한다(주석 "Percentages are cyclic here and ignored").
  - caption의 min-content가 하한이고 `min-width`/`max-width`로 clamp한다.
  - 레이아웃된 `m_columnWidths`를 건드리지 않도록 지역 벡터를 쓴다.
- float 옆에서 테이블은 폭을 stretch하지 않는다(`shouldStretchWidth`, `src/core/layout/FrameBlockBoxBlockLayout.cpp:107`).

## B9. Replaced elements and overflow

### B9.1 replaced 요소의 크기

- 고유 크기: `FrameReplaced::computeIntrinsicSize`(`src/core/layout/FrameReplaced.cpp:767`)와 `computeIntrinsicSizeForLayout`(`:52`)이 구한다. 뒤의 함수는 HTML `width`/`height` 속성(퍼센트 포함)을 반영한다.
- 이미지: `FrameReplacedImage::intrinsicSize`(`src/core/layout/FrameReplacedImage.cpp:186`). 이미지 데이터가 없으면 15×15이고 비율이 없다.
- `FrameReplaced::computeContentWidthAndHeight`(`src/core/layout/FrameReplaced.cpp:417`)의 분기(CSS 2.1 §10.3.2, §10.6.2 대응):
  - 깨진 이미지에 auto 변이 있으면 아이콘 크기를 쓴다. 주석: "A broken image takes the size of its icon. Only a block-level or inline-block one is a box the preferred aspect ratio sizes; an inline one stands for its alternative text."
  - 고유 폭이나 높이가 0이고 auto 변이 있을 때: CSS `aspect-ratio`가 있으면 지정된 변에서 반대 변을 구한다. 없으면 각 변은 지정값 또는 고유값이다.
  - width와 height가 모두 auto(또는 intrinsic 키워드): `contentSizeConsiderContainingBlockWidth`(`:606`)로 고유 크기를 쓴다. `width: fit-content` 등 키워드도 auto 폭과 같다(주석 "css-sizing-3 5.1").
  - height만 auto: 폭은 지정값, 높이는 비율이 있으면 비율로, 없으면 고유 높이.
  - width만 auto: 높이가 definite면 비율로 폭을 구한다. 아니면 고유 크기.
  - 둘 다 지정: 지정값. 퍼센트 높이가 definite가 아니면 비율 또는 고유 높이.
- min/max는 `minMaxWidthAndHeightAppliedIfNeeds`(`:292`)가 비율을 유지하며 적용한다(§10.4의 제약 표에 해당).
- 고유 크기가 전혀 없는 replaced의 300×150 기본값은 이 파일에 없다. 요소별 `intrinsicSize`에서 주는 것으로 보인다(추정. canvas, video, iframe 쪽은 읽지 않았다).
- quirks 모드의 퍼센트 높이 처리가 같은 함수 안에 있다.
- `object-fit`과 `object-position`은 `computeObjectFit`(`:888`)이 페인트용 사각형을 계산한다. 레이아웃 크기에는 영향이 없다.
- 줄 안의 replaced는 기준선이 아래 margin 변이다(B3.6). 블록 레벨 replaced는 `FrameReplaced::layout`(`:644`)이 블록과 같은 margin 규칙과 abspos 규칙을 따른다.
- flex 아이템인 replaced의 자동 최소 크기는 `flexContentBasedMinimumSize`(`:181`)다.

### B9.2 폼 컨트롤

- input, textarea, button, select는 replaced가 아니라 `FrameBlockBox` 하위 클래스다. 내부에 `FrameText`를 가진 블록으로 레이아웃된다.
- `FrameInputBox::buildFrameTree`(`src/core/layout/FrameInputBox.cpp:106`): `type=hidden`은 프레임이 없다. range는 `FrameRangeBox`다. value 문자열로 내부 텍스트 프레임을 만든다.
- `FrameInputBox::layout`(`:183`)은 일반 블록 레이아웃 뒤에 줄 박스를 세로 가운데로 옮긴다. `FrameButtonBox::doAdditionalLayout`(`src/core/layout/FrameButtonBox.cpp:50`)도 내용을 세로 가운데로 옮긴다.
- 컨트롤의 기본 크기와 모양은 UA 스타일시트와 페인트 코드에서 온다. 이 파트에서는 읽지 않았다.

### B9.3 overflow와 클리핑

- overflow 적용 여부와 뷰포트 전파는 B2.5에 적었다. `Frame::appliedOverflow`(`src/core/layout/Frame.cpp:2083`)가 사용값을 준다. `clip`은 클리핑에서는 hidden처럼 동작하지만 BFC와 스크롤 컨테이너는 만들지 않는다.
- 스크롤바는 레이아웃 공간을 차지하지 않는다. 레이아웃 코드에 스크롤바 폭을 빼는 곳이 없고, 스크롤바는 페인트 단계에서 내용 위에 그린다(`Scrolling::paintScrollbars`). `overflow: scroll`이어도 content 폭은 줄지 않는다. `scrollbar-gutter`도 없다.
- 클립 사각형: `FrameBox::overflowClipEdgeRect`(`src/core/layout/FrameBox.cpp:947`)는 padding box다. `overflow: clip`이면 `overflow-clip-margin` 박스다. `overflowClipRect`(`:987`)가 실제 클립을 만든다.
- 스크롤 가능한 넘침 영역은 레이아웃 뒤에 따로 계산한다.
  - 레이아웃 중에 대상 블록을 등록하고(`src/core/layout/FrameBlockBox.cpp:971` 구간), `layoutIfNeeded`가 끝에 `computeScrollRectIfNeeded`(`:1035`)를 부른다.
  - `computeVisibleRectForScroll`(`:600`)이 자손의 visible rect를 모으고, `updateScrollWidthAndHeightIfNeeds`(`:1109`)가 padding box와의 합집합으로 scrollWidth/scrollHeight를 정한다. 값은 `FrameBlockBoxRareData`에 있다(`src/core/layout/FrameBlockBox.h:813`).
  - 자손 rect 합치기는 `computeVisibleRect`(`src/core/layout/FrameBlockBox.cpp:1204`)와 `tryUniteVisibleRect`(`src/core/layout/FrameBox.cpp:4590`)다.
- `src/core/layout/ComputeOverflow.h`는 레이아웃이 아니라 페인트와 합성 단계의 도구다. 조상 사슬을 따라 클립과 스크롤 이동을 누적한다(`ComputeOverflow`, `:148`; `clipFrameBoxRect`, `:296`; 둥근 모서리 클립 `:316`). abspos나 fixed 자손이 어느 조상의 클립을 받는지는 `OverflowStatus::canApplyOverflow`(`:46`)가 정한다. 컨테이닝 블록 사슬에 없는 조상의 overflow는 적용하지 않는다.
- 정적 PNG 렌더러에 필요한 것은 (1) 클립 사각형 = padding box, (2) 스크롤 오프셋 0, (3) 스크롤바 미표시 또는 내용 위 오버레이 정도다. 루트의 넘침은 캔버스 크기를 문서 스크롤 크기로 잡을지 뷰포트로 자를지의 선택으로 남는다. 이 엔진은 뷰포트 크기 프레임 버퍼에 그린다(추정. 캡처 경로는 이 파트 범위 밖이다).

### B9.4 배경 전파

body에서 루트로, 루트에서 캔버스로의 배경 전파는 레이아웃이 아니라 페인트에서 처리한다(`src/core/layout/FrameBox.cpp:1325` 부근의 html/body 배경 생략, `paintBackground`, `:2784`).

### B9.5 포팅 시 꼭 맞춰야 하는 편차 요약

- float와 abspos는 블록 흐름의 직접 자식이 아니라 줄 박스 안에 놓인다(B1.6).
- preferred width는 줄바꿈 흉내의 결과다(B1.13).
- 줄바꿈 기회는 공백, CJK 계열 문자 사이, break-all, soft hyphen뿐이다(B3.2).
- 탭은 공백 한 칸이고, 폰트 크기는 정수로 반올림하고, kerning은 48px 이상에서만 켠다(B3.3, B3.8).
- flex shrink 결과는 정수 px로 올림한다(B6.6).
- 테이블은 border-collapse 충돌 해소가 없고 colspan 셀의 폭을 열에 분배하지 않는다(B8).
- 스크롤바는 레이아웃 폭을 차지하지 않는다(B9.3).


---

## 2C. 스태킹 컨텍스트 · 페인트 순서 · 페인팅 기본 요소 · 캔버스/폰트/이미지 백엔드

기준 소스: `refs/starfish-cpp` @ `6a578894`. 모든 `파일:줄`은 저장소 루트 기준이며 해당 함수/enum/분기가 시작하는 줄이다.
"추정"이라고 적은 문장은 코드를 직접 읽어 확인한 것이 아니라 주변 코드에서 미루어 본 것이다.
용어: SC = `StackingContext`, owner = SC를 가진 `FrameBox`, LU = `LayoutUnit`(1/64 px 고정소수점).

핵심 요약 (포팅 관점)

- 페인트는 "레이아웃 트리와 별도로 만든 SC 트리"를 재귀 순회한다. SC 하나 안에서는 프레임 트리를 `PaintingStage` 4단계로 4번 훑는다.
- 정적 렌더(스크롤 없음, 애니메이션 없음, 3D/mask/will-change 없음)는 캔버스 한 장에 `StackingContext::paintStackingContext` 하나로 전부 그려진다. 컴포지터 경로는 필요 없다.
- 캔버스 백엔드는 사실상 cairo image surface(`CAIRO_FORMAT_ARGB32`, premultiplied, 8bit sRGB) 하나다.
- 스펙 대비 생략이 많다: `isolation`, `background-blend-mode`, `backdrop-filter`, `repeating-linear/radial-gradient`, `background-repeat: space/round`, text-decoration의 overline·style·thickness·skip-ink, emphasis, `::selection`, font-feature/variation/stretch, alt 텍스트 렌더링은 모두 없다.

---

## C1. Stacking contexts and paint order

### C1.1 무엇이 StackingContext를 만드는가

SC 생성 여부는 프레임마다 비트 하나(`m_flags.m_needToEstablishStackingContext`)로 캐시되고, 스타일이 붙을 때 `Frame::computeStyleFlags()` `src/core/layout/Frame.cpp:1726`에서 계산된다. 조건은 OR로 누적된다.

| 조건 | 위치 | 비고 |
|---|---|---|
| 루트 요소(`<html>`) | `src/core/layout/Frame.cpp:1731` | BFC 플래그와 함께 초기화 |
| `position != static` (z-index 값 무관) | `src/core/layout/Frame.cpp:1800` | 주석이 Appendix E를 인용: "For those with 'z-index: auto', treat the element as if it created a new stacking context." |
| flex item 이고 z-index 지정 | `src/core/layout/Frame.cpp:1802`, `src/core/layout/Frame.cpp:2134` | `markFlexItem()`에서 한 번 더 설정 (css-flexbox #painting 인용) |
| `opacity != 1` | `src/core/layout/Frame.cpp:1804` | 실행 중인 opacity 애니메이션도 포함(:1805) |
| transform 있음 | `src/core/layout/Frame.cpp:1807` | 실행 중인 transform 애니메이션 포함(:1808) |
| `filter` 가 none 이 아님 | `src/core/layout/Frame.cpp:1812` | "Any filter but none does, an identity one included" |
| `will-change: transform / opacity` | `src/core/layout/Frame.cpp:1813` | 다른 토큰은 무효 |
| mask 레이어 있음 | `src/core/layout/Frame.cpp:1817` | |
| `clip-path` 기본 도형 (SVG 박스 제외) | `src/core/layout/Frame.cpp:1819` | "SVG content keeps using its own clip-path handling." |
| `mix-blend-mode != normal` | `src/core/layout/Frame.cpp:1821` | |
| transform 에 대한 transition 선언 | `src/core/layout/Frame.cpp:1837` | SC + 그래픽 버퍼 둘 다 |
| 실제로 넘치는 `overflow: auto/scroll` 블록 | `src/core/layout/FrameBlockBox.h:963`, `src/core/layout/FrameBox.cpp:4087` | `FrameBlockBox::needToEstablishStackingContext()` 오버라이드 |

스펙과 다른 점

- `isolation` 속성 자체가 없다(파서에도 없음, `docs/Spec.md:2994`). grid item 의 z-index 는 SC 를 만들지 않는다: `Frame::markGridItem()` `src/core/layout/Frame.cpp:2141`에는 flex 쪽의 z-index 줄이 없다. `contain`, `perspective`, `backdrop-filter` 도 SC 조건에 없다.
- `position: fixed/sticky` 는 "positioned" 조건에 포함되므로 따로 분기하지 않는다.
- 스크롤 가능한(내용이 넘치는) `overflow:auto/scroll` 블록은 positioned 가 아니어도 SC(z-index 0)가 된다. 그 결과 이런 박스는 부모 SC 의 일반 흐름 내용이 **모두 그려진 뒤** z=0 그룹에서 그려진다(CSS 2.1 에는 없는 승격). 넘치지 않으면 SC 가 아니다.
- `zIndex()` `src/core/layout/StackingContext.cpp:530`: positioned 이거나 (flex item + z-index 지정)일 때만 스타일의 z-index 를 쓰고 그 외(opacity, transform, filter 등으로 생긴 SC)는 0.

"그래픽 버퍼 필요"(`m_needsGraphicsBuffer`, 컴포지터 레이어 후보)는 별도 비트다: 3D transform, mask(SVG 제외), will-change transform/opacity, transform transition (`src/core/layout/Frame.cpp:1825`–`:1840`). 정적 2D 페이지에서 이 비트를 켜는 것은 **mask 와 will-change, 3D transform 함수, transform transition 선언**뿐이다.

### C1.2 자료구조와 트리 구축 시점

- `class StackingContext` `src/core/layout/StackingContext.h:173`: `m_owner`(FrameBox), `m_parent`, `m_childContexts`. 자식 목록은 "z-index 그룹"의 벡터다 — `StackingContextChild : GCVector<StackingContext*>` `src/core/layout/StackingContext.h:145`. 드문 데이터(visible rect, 변환 행렬 `SkMatrix m_matrix`, 타일 버퍼, mask surface, text-decoration 상태)는 `StackingContextRareData` `src/core/layout/StackingContext.h:147`.
- 삽입은 생성자에서 한다 `src/core/layout/StackingContext.cpp:460`: 부모의 그룹 벡터를 뒤에서부터 훑어 같은 z-index 그룹이 있으면 그 끝에 `push_back`, 없으면 오름차순 위치에 새 그룹을 끼운다. 즉 **정렬은 삽입 시점에 유지되고, 같은 z-index 안의 순서는 생성 순서(=프레임 트리 전위 순서)**다. 별도 sort 호출이 없으므로 안정성 문제 자체가 없다.
- 같은 생성자가 filter 를 가진 조상 SC 목록(`ancestorsThatHasFilters`)도 기록한다(소프트웨어 필터가 조상 필터를 자식 SC 에 다시 적용하는 데 쓴다, C2.12).
- 구축 시점: 레이아웃이 끝난 뒤 매 렌더 패스에서 통째로 다시 만든다. `src/core/page/WebView.cpp:1538` `clearStackingContext()` → `src/core/page/WebView.cpp:1554` 문서 프레임부터 `establishesStackingContextIfNeedsAndComputingPaintingFlags()` 재귀 → `src/core/page/WebView.cpp:1576` 루트의 `computeStackingContextProperties()`(변환 행렬, 컴포지팅 결정).
- 부모 결정 규칙 `FrameBox::establishesStackingContextIfNeedsAndComputingPaintingFlags()` `src/core/layout/FrameBox.cpp:4249`: `layoutParent()`를 타고 올라가면서 "SC 를 가졌고 **`canOwnsStackingContext()` 이거나 `shouldApplyOverflow()`**"인 첫 조상을 부모로 삼는다(`src/core/layout/FrameBox.cpp:4325`).
  - `canOwnsStackingContext()` `src/core/layout/FrameBox.cpp:4106`: 루트, 그래픽 버퍼, transform, fixed, (positioned 또는 flex item) + z-index 지정, opacity, filter, mask, clip-path, 스크롤 SC, 직전 프레임에 버퍼를 가졌던 노드.
  - 따라서 **positioned + `z-index:auto`** 박스는 SC 객체는 갖지만 자손 SC 를 소유하지 못한다. 자손 SC 는 그 위의 "진짜" SC 로 올라가 붙는다 — Appendix E 의 "새 스태킹 컨텍스트를 만든 것처럼 취급하되, positioned 자손과 실제 SC 를 만드는 자손은 부모 SC 의 일부"를 이렇게 구현한다. 이 박스 자신은 부모 SC 의 z=0 그룹에 트리 순서로 들어간다.
  - 예외(편차): z-index:auto positioned 박스라도 overflow 가 visible 이 아니면(`shouldApplyOverflow()`) 자손 SC 를 소유한다. 클립을 자손에 걸기 위한 선택이며, 그 안의 z-index 는 그 박스에 갇힌다.
  - 편차: `canOwnsStackingContext()` 에 `mix-blend-mode` 가 없다. mix-blend-mode 만으로 생긴 SC 는 자손 SC 를 소유하지 않는다.
- 루트 SC 는 parent 가 null, iframe 문서의 루트 SC 는 iframe 요소가 속한 SC 를 부모로 한다. fullscreen 요소는 문서 루트 SC 로 재부모화된다(top layer 흉내, `src/core/layout/FrameBox.cpp:4298` 분기의 주석).
- 같은 재귀에서 "이 서브트리에 어떤 종류의 내용이 있는가" 플래그도 올린다: `Frame::computePaintingFlags()` `src/core/layout/Frame.cpp:1559` → `seenPaintingKind` `src/core/layout/Frame.cpp:1580`이 SC 를 만드는 조상을 만날 때까지 `m_seenNormalFlowBlockChild / m_seenNonPositionedFloats / m_seenReplacedBlock / m_seenNormalFlowInline`을 전파. 페인트 때 `canSkipPaintingStage()` `src/core/layout/FrameBox.h:996`이 이 플래그로 서브트리를 건너뛴다(순수 최적화).

### C1.3 페인트 순회와 단계 순서

진입점: `StackingContext::paintStackingContext(Canvas*, PaintingStackingContextContext&)` `src/core/layout/StackingContext.cpp:3450`. 실제 순서와 CSS 2.1 Appendix E 대응:

| 순서 | 동작 | 위치 | Appendix E |
|---|---|---|---|
| 0 | 버퍼 SC 면 text-decoration 상태만 저장하고 return / `opacity == 0`이면 return | `:3453`, `:3468` | – |
| 1 | `save`, blend 연산자, opacity 그룹 시작, transform, text-decoration 병합, visibility, `clip`, `clip-path`, mask | `:3480`–`:3545` | (효과 설정) |
| 2 | owner 의 `paintBackgroundAndBorders` (box-shadow 포함) | `src/core/layout/StackingContext.cpp:3550` | 1·2단계 (배경/테두리) |
| 3 | iframe 루트면 패딩 박스 클립 + 내부 문서의 창 배경 | `:3560` | (root canvas) |
| 4 | overflow 클립, 스크롤 오프셋만큼 `translate(-scrollLeft, -scrollTop)` | `src/core/layout/StackingContext.cpp:3604` | – |
| 5 | z-index < 0 자식 SC, 오름차순·그룹 내 트리 순서 | `src/core/layout/StackingContext.cpp:3616` | 3단계 |
| 6 | `owner->paintStackingContextContent()` = 4개 `PaintingStage` | `src/core/layout/StackingContext.cpp:3647` | 4·5·(6)·7단계 |
| 7 | owner 의 `paintOutline` | `src/core/layout/StackingContext.cpp:3648` | 10단계 일부 |
| 8 | z-index >= 0 자식 SC (0 그룹에 z-auto positioned 포함), 오름차순 | `src/core/layout/StackingContext.cpp:3659` | 8·9단계 |
| 9 | 스크롤 translate 복원, opacity 그룹 종료, 스크롤바, `restore` | `:3681`–`:3686` | – |

`paintStackingContextContent` `src/core/layout/FrameBox.cpp:4226`은 `PaintingNormalFlowBlock`부터 `PaintingStageEnd` 직전까지 단계를 하나씩 올리며 `paintChildrenWith()` `src/core/layout/FrameBox.cpp:4198`를 호출한다. 즉 SC 하나당 **프레임 서브트리를 4번** 훑는다(자손 SC 의 owner 는 `canSkipPaintingStage`에서 제외).

스펙 대비

- 8단계(z-index 0 / auto positioned, opacity<1 등)와 9단계(양수 z-index)는 같은 루프다. z=0 그룹이 정렬상 양수보다 앞이므로 결과는 스펙과 같다.
- Appendix E 4단계 "블록 자손의 배경/테두리"와 7단계 "인라인 내용"은 분리되어 있으나, 6단계(인라인 박스의 배경 → 텍스트)는 `PaintingInlineStage` 3패스로 근사한다(C1.4).
- outline 은 10단계처럼 "맨 위에 한꺼번에"가 아니다(C1.6).
- 루트 캔버스 배경(창 배경)은 SC 순회 **바깥**에서 먼저 그린다: `src/core/page/WebView.cpp:2115` `paintWindowBackground` → `src/core/page/WebView.cpp:2119` 루트 `paintStackingContext`. 그 전에 `clearingBeforePaint` `src/core/page/BrowsingContext.cpp:599`가 `baseBackgroundColor`(기본 불투명 흰색, `src/core/page/WebView.cpp:414`)로 지운다.

### C1.4 PaintingStage / PaintingInlineStage / HitTestStage

```
enum PaintingStage {            // src/core/layout/Frame.h:72
    PaintingNormalFlowBlock,    // 블록 자손의 배경+테두리 (E.4)
    PaintingNonPositionedFloats,// float 를 통째로 (E.5)
    PaintingReplacedBlock,      // 블록 레벨 replaced (E.7.2.4 에 해당)
    PaintingNormalFlowInline,   // 라인 박스: 인라인 내용, inline-block, flex item (E.7)
    PaintingStageEnd
};
enum PaintingInlineStage {      // src/core/layout/FrameBox.h:298
    PaintingInlineBox,                        // 인라인 박스 배경/테두리 + 텍스트
    PaintingAtomicInlineBoxButInlineReplaced, // inline-block, inline-table, (라인에 걸린) float
    PaintingInlineReplaced,                   // 인라인 replaced (img 등)
    PaintingInlineStageEnd
};
```

- 프레임이 어느 단계에 속하는지는 `Frame::computePaintingFlags()` `src/core/layout/Frame.cpp:1559`: 인라인 레벨 또는 flex item → NormalFlowInline, float → NonPositionedFloats, 블록 레벨 replaced → ReplacedBlock, 그 외 → NormalFlowBlockChild.
- 블록 박스의 단계 처리 `FrameBlockBox::paintContent` `src/core/layout/FrameBlockBoxInlineLayout.cpp:5927`:
  - 일반 블록: NormalFlowBlock 단계에서 자기 배경/테두리, 모든 단계에서 자식으로 재귀. 인라인 포맷 컨텍스트를 가진 블록은 NormalFlowInline 단계에서 `paintInlineContentBlock` `src/core/layout/FrameBlockBoxInlineLayout.cpp:5890`이 **모든 라인 박스를 PaintingInlineStage 별로 3번** 돈다(한 블록 안에서 인라인 박스 배경+텍스트 → 원자 인라인 → 인라인 replaced 순). 블록 사이가 아니라 블록 단위로 끊기므로 "모든 인라인 배경이 모든 텍스트보다 먼저"는 아니다. 인라인 박스의 배경과 텍스트는 같은 패스에서 박스 순서대로 그려진다.
  - 함수 첫머리에 `STARFISH_ASSERT(!isPositioned())` 성격의 전제가 있다 — positioned 박스는 항상 SC owner 라서 이 경로로 오지 않는다.
- 블록 레벨 replaced: `FrameReplaced::paintContent` `src/core/layout/FrameReplaced.cpp:937`이 ReplacedBlock 단계에서 배경·테두리·내용·outline 을 한 번에 그린다. float 보다 **뒤**다(스펙의 E.7.2 위치와 같다).
- `HitTestStage` `src/core/layout/Frame.h:83`: `HitTestPositionedElements, HitTestNormalFlowInline, HitTestNonPositionedFloats, HitTestNormalFlowBlock, HitTestStageEnd` — 페인트의 역순.

### C1.5 float / inline-block / z-index:auto positioned 의 원자적 페인트

- float(SC 가 아닌 것): `FrameBlockBox::paintContent`가 NonPositionedFloats 단계에서 그 float 의 배경/테두리를 그린 뒤 **그 자리에서 4개 PaintingStage 를 모두 돌린다**(자체 미니 스태킹 컨텍스트). 라인 박스에 걸려 있는 float 은 `InlineBoxLayoutParentBox::paintInlineContent` `src/core/layout/FrameBlockBoxInlineLayout.cpp:1920`이 `PaintingAtomicInlineBoxButInlineReplaced` 인라인 패스에서 같은 방식으로 그린다.
- inline-block / inline-table: 같은 함수가 Atomic 인라인 패스에서 배경+테두리 → overflow 클립 → 4단계 전체 → 스크롤바 순으로 원자적으로 그린다.
- flex item: NormalFlowInline 단계에서 inline-block 처럼 원자적으로(`markFlexItem` 주석: "Flex items paint exactly the same as inline blocks").
- z-index:auto positioned: SC 객체이므로 `paintStackingContext`로 그려진다. 자손 SC 는 C1.2 대로 바깥 SC 에 속하므로 이 박스 안에서는 음수 z-index 루프와 양수 루프가 비어 있고, 사실상 "배경 → 4단계 → outline"만 돈다.
- 원자 그룹 안에 있는 "SC 를 만드는 자손"은 그 그룹에서 건너뛰고 바깥 SC 의 z 그룹에서 그려진다(스펙과 같음).

### C1.6 outline 은 어디서 그리나

- SC owner: 내용 4단계 직후, 양수 z 자식 SC 보다 먼저 `src/core/layout/StackingContext.cpp:3648`.
- 일반 블록: `FrameBlockBox::paintContent` 안에서 자기 내용이 그려지는 단계 직후(요약: 자기 배경과 같은 단계 처리의 끝). 인라인 박스: `InlineNonReplacedBox::paintBackgroundAndBorders` `src/core/layout/FrameBlockBoxInlineLayout.cpp:6177`이 배경·테두리와 함께 그린다. replaced: `FrameReplaced::paintContent`.
- 따라서 outline 은 "문서 전체 맨 위"(E.10)가 아니라 요소별로 끼어 그려지고, 뒤따르는 형제의 배경에 덮일 수 있다.
- `FrameBox::paintOutline` `src/core/layout/FrameBox.cpp:562` 자체의 편차는 C2.8.

### C1.7 효과가 적용되는 방식 (소프트웨어 경로)

모두 `paintStackingContext` 안, 같은 캔버스 위에서 처리한다.

- **mix-blend-mode**: `canvas->setCompositeOperator(SourceOver, mixBlendMode)` `src/core/layout/StackingContext.cpp:3482`. cairo 연산자를 바꿀 뿐이라, opacity 그룹이 없으면 SC 안의 **그리기 호출 하나하나**가 그 블렌드 모드로 배경과 합성된다(그룹 단위 블렌딩이 아님 — 스펙 편차). opacity<1 이 함께 있으면 그룹이 생기고, 그룹을 내려놓는 `paint_with_alpha` 가 그 연산자로 실행된다(추정: `endLayer`가 연산자를 따로 복원하지 않음).
- **opacity**: `beginOpacityLayer(opacity, visibleRect())` `src/core/layout/StackingContext.cpp:3487` = `Canvas::beginLayer(SubLayer)` → cairo `save; clip(rect); cairo_push_group` `src/platform/canvas/CanvasCairo.cpp:823`, 끝에서 `cairo_pop_group_to_source; cairo_paint_with_alpha(opacity)` `src/platform/canvas/CanvasCairo.cpp:835`. 그룹 범위는 SC 의 `visibleRect()` `src/core/layout/StackingContext.cpp:2645`(owner 의 `frameVisibleRect` ∪ 자손 내용)로 클립된다. opacity 0 은 아예 그리지 않는다.
- **transform**: `translate(origin); postMatrix(m); translate(-origin)` `src/core/layout/StackingContext.cpp:3506`. 행렬은 `computeTransformMatrix()` `src/core/layout/StackingContext.cpp:729`이 미리 계산해 둔 `SkMatrix`. 역행렬이 없거나 원소가 `STARFISH_CANVAS_LENGTH_MAX`를 넘으면 invalid 로 표시되고 그 SC 는 통째로 그리지 않는다("because cairo can't deal well with huge matrix"). 오프스크린 없이 CTM 만 바꾼다.
- **`clip`(CSS 2.1)**: absolutely positioned 일 때만 `canvas->clip(rect)` `src/core/layout/StackingContext.cpp:3528`.
- **clip-path**: `owner()->clipToClipPathShape()` `src/core/layout/StackingContext.cpp:3533` → 경로를 만들어 캔버스 클립으로 설정(안티에일리어싱된 cairo clip). 오프스크린 없음.
- **mask**: `applyMask` `src/core/layout/StackingContext.cpp:4525` — mask 레이어들을 border-box 크기 오프스크린 이미지에 그린 뒤 `canvas->maskNativeImage`(cairo: `push_group`, restore 때 `pop_group_to_source` + `cairo_mask`, `src/platform/canvas/CanvasCairo.cpp:729`). 단, mask 가 있으면 `m_needsGraphicsBuffer`가 켜지므로 실제로는 컴포지터 경로(`updateMaskSurface` `src/core/layout/StackingContext.cpp:4551`)를 탄다. mask-composite 는 `toCanvasCompositeOperator` `src/core/layout/StackingContext.cpp:4663`에서 subtract/intersect/exclude → SourceOut/SourceIn/XOR.
- **filter**: 컴포지터가 처리하지 못하면(`Compositor::supportsFilterEffect` 가 false — cairo/mock 컴포지터는 항상 false) `FilterContext` `src/core/layout/StackingContext.cpp:1912`가 CPU 로 처리한다. "owner 배경+테두리"와 "내용+outline"을 **각각 따로** 오프스크린 `BufferedNativeImageData`(블러 여유분만큼 확대)에 그리고, 자기 필터 목록 → 조상 SC 들의 필터를 차례로 `filter->apply(buffer…)`한 뒤 원래 캔버스에 되그린다. 자식 SC 는 각자 자기 `FilterContext`에서 조상 필터를 다시 적용받는다. 즉 "SC 전체를 한 장으로 합친 뒤 필터"가 아니므로 blur/drop-shadow 가 겹치는 조각 경계에서 스펙과 다르게 보일 수 있다(편차).
- **overflow 클립**: `applyOverflowClip` `src/core/layout/FrameBox.cpp:1049` — 스냅된 사각 클립 + (border-radius 가 있으면) border box 의 둥근 경로 클립. 스크롤 오프셋은 `save; translate(-scrollLeft,-scrollTop)`.
- **visibility: hidden**: `canvas->setVisible(false)` — 캔버스 상태 플래그로 이후 그리기를 무시하고 자손이 visible 이면 다시 켠다.

### C1.8 자식 SC 로 내려갈 때: `ComputeOverflow<Canvas>`, fixed, 스크롤

SC 트리와 프레임 트리가 다르기 때문에, 자식 SC 를 그리기 직전에 "SC owner 와 자식 owner 사이에 있는 중간 박스들의 좌표·클립·스크롤"을 재생해야 한다. 이것이 RAII 객체 `ComputeOverflow<Canvas> r(canvas, sCtx, m_owner, ctx)` `src/core/layout/ComputeOverflow.h:373`이다(소멸자에서 restore).

- 빠른 경로: 자식이 fixed 가 아니고, 사이에 "SC 를 소유하지 않으면서 overflow 를 적용하는 박스"나 fixed 조상이 없으면(`needToRestore` `src/core/layout/ComputeOverflow.h:176`) `absolutePointIncludingScroll(parent)`만큼 translate 하고 끝.
- 느린 경로: `canvas->resetMatrixAndClip()` 후 화면 클립부터 다시 걸고, 루트→자식 방향으로 각 박스에 대해 `translate(x,y)`, (SC 면) 변환 행렬 post, overflow 사각 클립 + border-radius 클립, abs 박스의 `clip`, 스크롤 translate, iframe 오프셋을 순서대로 적용한다.
- 어떤 조상의 overflow 가 자식에 적용되는지는 `OverflowStatus::canApplyOverflow` `src/core/layout/ComputeOverflow.h:46`가 판단한다: absolutely positioned 자식은 "자기 컨테이닝 블록이거나 그 바깥"인 조상의 클립만 받고(중간의 static 조상 클립은 건너뜀), fixed 자식은 조상 클립·스크롤을 받지 않는다(fixed 조상 안의 것은 예외).
- fixed 위치: 스크롤 translate 를 적용하지 않는 것으로 구현한다(`canScroll = false`). 소프트웨어 경로에서 뷰포트 스크롤은 `src/core/page/WebView.cpp:2105` 부근에서 캔버스 전체를 `translate(-scroll)` 하는 방식이고 fixed 박스는 위 경로에서 그것을 상쇄한다. 스크롤이 0 인 정적 렌더에서는 fixed = absolute(뷰포트 기준)와 동일하다.

### C1.9 소프트웨어 경로 vs 컴포지터 경로

- 프레임마다 `m_needsComposite = m_rootStackingContext->needsGraphicsBuffer()` `src/core/page/WebView.cpp:1951`로 갈린다.
- **소프트웨어 경로** `src/core/page/WebView.cpp:2105`: `renderer()->preparePainting()`으로 화면 크기 캔버스 1장 → `pixelSnappedClip(repaintRect)` → 창 배경 → 루트 `paintStackingContext` → 뷰포트 스크롤바. GL 렌더러에서도 같다: 이 캔버스(`m_glPaintingSurface`)를 텍스처 한 장으로 올려 화면에 그릴 뿐이다(`src/core/modules/renderer/RendererGL.cpp:226` 부근).
- **컴포지터 경로**: SC 별로 `GraphicsBufferHolder` `src/core/layout/StackingContext.h:61`(희소 타일 surface)에 `fillGraphicsBufferContents` `src/core/layout/StackingContext.cpp:3173`로 그려 두고, `compositeStackingContext` `src/core/layout/StackingContext.cpp:3821`가 `Compositor`로 타일을 변환/opacity/mask/blend/필터와 함께 합성한다. `paintStackingContext`는 버퍼를 가진 SC 를 만나면 즉시 return 하므로(`:3453`) 두 경로는 한 프레임에 섞이지 않는다.
- 어떤 SC 가 버퍼를 갖는지는 `computeStackingContextProperties` `src/core/layout/StackingContext.cpp:914`: 3D transform, will-change, transform transition, mask, 실행 중 애니메이션, 스크롤 중인 fixed/abs/sticky, 컴포지터가 필터를 지원할 때의 filter 등. 자손이 컴포지트되면 루트도 컴포지트된다(`src/core/layout/StackingContext.cpp:1775`).
- 테스트 빌드에서만 꺼지는 규칙: "루트 문서 내용이 뷰포트보다 크면 루트를 컴포지트" `src/core/layout/StackingContext.cpp:1058` (`#if !defined(STARFISH_ENABLE_TEST)`). 즉 **reftest/pixel test 빌드의 정적 페이지는 소프트웨어 경로**다. 포트의 기준 동작도 이 경로다.
- 헤드리스(`--headless`, `glib_headless`)는 아무것도 그리지 않는다: `src/core/page/WebView.cpp:1928`.

### C1.10 히트 테스트

`StackingContext::hitTestStackingContext` `src/core/layout/StackingContext.cpp:4357`는 페인트의 정확한 역순이다: 점을 변환의 역행렬로 되돌리고(transform-origin 기준, 비가역이면 miss) → visibility hidden 이면 miss → overflow hidden 축/clip 가장자리 밖이면 miss → 스크롤 오프셋 가산 → z>=0 자식 SC 를 큰 것부터·그룹 내 역순으로(`relativeLocation`만큼 좌표 이동) → owner 서브트리를 `HitTestPositionedElements → NormalFlowInline → NonPositionedFloats → NormalFlowBlock` 순으로 `hitTestChildrenWith` → 음수 z 자식 SC → 마지막으로 owner 자신의 박스. 프레임 쪽은 `FrameBlockBox::hitTestChildrenWith` `src/core/layout/FrameBlockBox.cpp:1312`가 자식/라인 박스를 뒤에서부터 돌고, `FrameBlockBox::hitTest` `src/core/layout/FrameBlockBox.cpp:1355`는 SC owner 를 건너뛰며 float·inline-block·flex item 은 자기 단계에서 내부 4단계를 원자적으로 검사한다. 코드에 `// TODO test overflow between sCtx and this`가 남아 있어, SC 와 자식 SC 사이 중간 박스의 클립은 히트 테스트에 반영되지 않는다. border-radius/clip-path 모양도 반영하지 않는다(추정: 해당 분기를 찾지 못함).

### C1.11 더티 렉트 / 리페인트 추적 (위치만)

- 레이아웃 전후 박스 위치 비교로 더티 영역을 모으는 쪽: `LayoutRepaintTracker::traceRepaintRegion` `src/core/layout/LayoutRepaintTracker.cpp:451`.
- SC 단위 더티 통지와 영역 합산: `RepaintRegionTracker::notifyDirty` `src/core/layout/RepaintRegionTracker.cpp:176`, `trackRepaintRegion` `src/core/layout/RepaintRegionTracker.cpp:272`. 결과 사각형이 `pixelSnappedClip(repaintRect)` `src/core/page/WebView.cpp:2107`로 캔버스 클립이 된다.
- 한 페인트 패스 동안만 유효한 메모(클립 테스트 결과 등): `PaintPassTable` `src/core/layout/PaintPassMemo.h:49`. 전부 증분 렌더용이며 한 번 그리는 포트에는 필요 없다.

---

## C2. Painting primitives

### C2.1 박스 장식의 순서와 픽셀 스냅

`FrameBox::paintBackgroundAndBorders` `src/core/layout/FrameBox.cpp:1317`:

1. `canRejectPainting`(클립 밖이면 생략) → `save`
2. `PixelSnappedPaintScope` `src/core/layout/FrameBox.cpp:61`: 박스를 디바이스 픽셀 격자에 스냅하고 **그 동안 박스의 width/height 를 스냅된 값으로 임시 교체**한다. 배경·테두리·그림자가 모두 같은 스냅 박스를 쓴다.
3. `paintBoxShadows`(outer) → `applyBorderRadiusClippingIfNeeds`(border box 둥근 클립) → `paintBackground` → `paintInsetBoxShadows` → `paintBorders` → `restore`

- `<html>`은 `paintBackground`를 건너뛴다(창 배경으로 이미 그림). `<body>`도 루트에 자체 배경이 없어 전파된 경우 건너뛴다.
- 스냅 함수들:
  - `snapRectToDeviceGrid(ctm, rect)` `src/core/modules/canvas/Canvas.h:305`: 각 변을 가장 가까운 디바이스 픽셀로 반올림. 길이가 4 LU(1/16px) 초과면 최소 1px 유지. 축 정렬·양의 스케일 행렬에서만 동작.
  - `Canvas::snapRectToDevicePixels` `src/core/modules/canvas/Canvas.h:479`: CTM 스케일이 DPR × 레이어 비율과 같을 때만 위 함수를 적용(변환된 SC 안에서는 스냅하지 않음).
  - `snapSizeToPixel(size, location)` `src/core/layout/LayoutUtil.h:971` / `LayoutRect::snapSizeToPixel()` `src/core/layout/LayoutUtil.h:1295`: 위치의 소수부를 고려한 크기 스냅. **테스트 빌드는 floor, 제품 빌드는 round** ("blink is using 'round', but phantomjs-webkit passes 'floor'").
  - `CanvasCairo::pixelSnappedClip` `src/platform/canvas/CanvasCairo.cpp:908`: 클립은 floor/ceil 로 바깥쪽 정수 픽셀.
  - 주의: `CanvasCairo::drawRect(const LayoutRect&)` `src/platform/canvas/CanvasCairo.cpp:1283`은 좌표를 int 로 잘라 버린다. 소수 좌표를 유지하려면 `Unit::Rect` 오버로드를 쓴다.

### C2.2 배경

`FrameBox::paintBackground(canvas, box, element, …)` `src/core/layout/FrameBox.cpp:2784` (static; `box == nullptr`이면 창 배경 모드).

- **루트/바디 전파**: `<html>`·`<body>`가 스타일을 받을 때 배경 유무 플래그를 BrowsingContext 에 기록한다(`src/core/dom/HTMLHtmlElement.cpp:39`, `src/core/dom/HTMLBodyElement.cpp:56`). `BrowsingContext::paintWindowBackground` `src/core/page/BrowsingContext.cpp:611`: 루트에 배경이 있으면 루트, 없으면 body 의 배경을 창 배경으로 그린다. 이때 페인트 사각형은 뷰포트 `(scrollLeft, scrollTop, innerWidth, innerHeight)`이며 임시 FrameBox 를 루트 박스로부터 만들어 positioning area 로 쓴다. 코드 주석: "background-clip therefore has no effect on a propagated background".
- **background-color**: **마지막 레이어의 `background-clip` 박스**에 채운다(스펙과 같음). 둥근 모서리면 `applyBorderRadius` 경로 + fill, 아니면 `drawPixelSnappedRect`.
- **`background-clip: text`**: `beginTextClip` → `paintTextForMask` `src/core/layout/FrameBox.cpp:1354`(박스의 텍스트만 다시 그림) → `beginTextClipContent` → 배경 → `endTextClip`. cairo 구현은 그룹 2개를 만들어 텍스트 알파로 배경을 마스킹한다(`src/platform/canvas/CanvasCairo.cpp:800`, `:806`, `:812`).
- **레이어 루프** `paintBackgroundLayers` `src/core/layout/FrameBox.cpp:3052`: 마지막 레이어부터 첫 레이어 순(뒤→앞). 레이어마다:
  - 클립: `clipToBox` `src/core/layout/FrameBox.cpp:1085`(border/padding/content; 둥근 모서리는 안쪽 박스만큼 반경을 줄임 — css-backgrounds corner clipping).
  - positioning area: `background-origin` 박스(`makeRect` `src/core/layout/FrameBox.cpp:2753`). `background-attachment: fixed`는 뷰포트, `local`은 스크롤 오프셋을 뺀 박스, `scroll`은 박스.
  - 이미지 크기: 고유 크기 → `background-size`(length/percent/auto, `cover`, `contain`). gradient 는 고유 크기·비율이 없어 positioning area 전체가 기본.
  - 위치: `(positioningArea - imageSize) * position` + 오프셋.
  - 반복: 축별 `repeat` / `no-repeat`만. `enum RepeatStyleValue { RepeatRepeatValue, NoRepeatRepeatValue, // TODO: space, round }` `src/core/style/Style.h:323`.
  - 그리기: 이미지 원점만 스냅(`snapImageOrigin`)하거나 반복 영역을 스냅(`snapRepeatArea`)해서 `drawImage` / 반복 그리기(`src/core/layout/FrameBox.cpp:3308`–`:3347`). 타일링은 cairo 패턴 `CAIRO_EXTEND_REPEAT` `src/platform/canvas/CanvasCairo.cpp:1786`.
- 편차/버그로 보이는 것
  - URL 이미지가 아직 없거나 크기가 0 이면 그 레이어에서 **`return`** 하여 남은(더 앞쪽) 레이어도 그리지 않는다.
  - `background-attachment: local` 분기에 `positioningRect.setY(positioningRect.x() - scrollTop())` 형태의 줄이 있다(`x()`를 씀, `src/core/layout/FrameBox.cpp:3162`) — y 좌표가 틀어질 수 있는 명백한 오타로 보인다(추정).
  - `background-blend-mode` 없음(`docs/Spec.md:1817`).

### C2.3 그라디언트

스타일 → 그리기 정보:

- stop fix-up `makeSpecifiedColorStops` `src/core/style/GradientData.cpp:212`: 첫 stop 위치 없으면 0%, 마지막 100%, 앞보다 작은 위치는 앞 값으로 올림, 위치 없는 연속 구간은 균등 분할(css-images 규칙 그대로). `currentcolor`는 그릴 때 해석. [0,1] 밖 stop 은 선형이면 끝점, 방사형이면 반지름을 옮겨 정규화(`requiresStopsNormalization` `src/core/style/GradientData.cpp:60`, `normalizeAndAddStops` `src/core/style/GradientData.cpp:79`).
- 선형 끝점: `computeEndPointsFromAngle` `src/core/style/GradientData.cpp:380`(각도 → 모서리를 지나는 그라디언트 라인, "magic corners").
- 그리기 정보: 선형 `src/core/style/GradientData.cpp:546`, 방사형 `src/core/style/GradientData.cpp:644`(circle/ellipse, closest/farthest side/corner, 명시 길이), 원뿔 `ConicGradientData` `src/core/style/GradientData.cpp:1026`.
- 파서가 받는 함수: `linear-gradient`, `radial-gradient`, `conic-gradient`, `repeating-conic-gradient`뿐(`src/core/style/CSSStyleValueParser.cpp:1974`). **`repeating-linear-gradient` / `repeating-radial-gradient`는 none 이 된다.** `in <colorspace>` 보간 지정은 파싱 실패, color hint 는 근사(`docs/Spec.md:2983`–`:2986`).

래스터화 `FrameBox::paintGradient` `src/core/layout/FrameBox.cpp:2913`:

- 선형/방사형은 cairo 패턴(`NativeGradientCairo` `src/platform/canvas/CanvasCairo.cpp:136`)에 stop 을 `cairo_pattern_add_color_stop_rgba`로 넣는다(비-premultiplied 8bit sRGB 값). 보간은 cairo/pixman 에 맡긴다 — 색 공간 선택 없음, premultiplied 보간 여부는 pixman 동작(추정: 스펙의 premultiplied 보간과 일치).
- 방사형 타원은 `cairo_scale` 후 원형 그라디언트로 그린다 `src/platform/canvas/CanvasCairo.cpp:2044`.
- 원뿔은 cairo 에 없으므로 `paintConicGradient` `src/platform/canvas/CanvasCairo.cpp:1949`가 **디바이스 픽셀마다** 각도를 구해 stop 사이를 premultiplied 로 직접 보간한다. repeating 은 주기로 접는다. 주기가 1/1024 turn 미만이면 평균색 대신 마지막 색.
- 캐시 가능한(`isCacheable` `src/core/style/GradientData.cpp:527`) 그라디언트는 `BufferedNativeImageData`로 한 번 래스터화해 재사용한다: 0°/180° 선형은 폭 1px + x 반복, 90°/270°는 높이 1px + y 반복. 제품 빌드에서는 512px(`STARFISH_NATIVEGRADIENT_MAX_SIZE`) 초과분을 축소 래스터 후 확대하지만 테스트 빌드에서는 원 크기다.
- 타일링: `background-size`가 지정된 경우에만 타일 루프를 돈다.

### C2.4 테두리 (반경 없음)

`FrameBox::paintBorders` `src/core/layout/FrameBox.cpp:3569` → 네 변이 모두 solid·같은 색이면 빠른 경로 `src/core/layout/FrameBox.cpp:4037`(바깥/안쪽 사각형을 floor 한 링 경로를 한 번에 fill), 아니면 변마다 `paintBorderSide` `src/core/layout/FrameBox.cpp:3466`.

- 각 변은 `drawBorderBand` `src/core/layout/FrameBox.cpp:3446`의 4점 다각형(마이터 사다리꼴: 이웃 변 두께만큼 양끝을 깎음)으로 그린다. 모서리는 대각선으로 나뉜다.
- 스타일별:
  - `solid`: 사다리꼴 1개.
  - `double`: 두께 w/3 띠 2개(바깥·안쪽).
  - `dotted`: `paintDottedLine` `src/core/layout/FrameBox.cpp:3382` — 지름 w 인 원을 변 길이에 맞게 균등 배치(`arc` + `fill`).
  - `dashed`: `paintDashedLine` `src/core/layout/FrameBox.cpp:3424` — cairo dash `[2w, w]`로 중심선을 stroke + 모서리 삼각형.
  - `inset` / `outset`: inset 이면 top/left 를 어둡게, outset 이면 bottom/right 를 어둡게.
  - `groove` / `ridge`: 반 두께 띠 2개. 음영색 계산에 **top 테두리 색**을 쓴다(변별 색이 아님 — 편차).
  - `hidden` / `none`: 그리지 않음.
- 어둡게 하기 `Color::getDarkerColor()` `src/core/style/Unit.h:496`: 검정은 (171,171,171), 그 외는 각 채널을 `max(0, (max − 0.33)/max)` 비율로 스케일. inset/outset 에서 검정은 따로 (238,238,238) 처리.
- 색은 `Unit::Color` `src/core/style/Unit.h:417`(8bit r,g,b,a). `currentColor`는 스타일의 color.

### C2.5 border-radius

- 반경 계산 `computeFixedBorderRadius` `src/core/layout/FrameBox.cpp:712`: 퍼센트/길이를 박스에 대해 해석 → (inset 이면 테두리 두께를 빼서 안쪽 반경) → spread 보정 → `reduceBorderRadiusToFit` `src/core/layout/FrameBox.cpp:126`.
- 겹침 축소: `reduceBorderRadiusToFit`은 top, right, bottom, left 변을 차례로 보며 그 변의 두 반경 합이 변 길이를 넘으면 `updateBorderRadiusByFactor` `src/core/layout/FrameBox.cpp:114`로 **네 모서리 전부**를 `L/S` 배 한다. 순차 적용이지만 결과는 스펙의 `f = min(L_i/S_i)` 와 같다(각 단계의 배율이 1 이하이고 누적되므로).
- 경로: `emitBorderRadiusPath` `src/core/layout/FrameBox.cpp:761`가 모서리마다 `appendBorderArc` `src/core/layout/FrameBox.cpp:745`(타원호 = `scale` + 원 `arc`)를 이어 붙인다. `applyBorderRadius` `src/core/layout/FrameBox.cpp:860`는 경로만, `applyBorderRadiusClippingIfNeeds` `src/core/layout/FrameBox.cpp:923`는 스냅한 사각형으로 경로를 만들어 클립한다. 클립 사각형이 모서리를 건드리지 않으면 둥근 클립을 생략하는 최적화(`clipAvoidsBorderRadiusCorners` `src/core/layout/FrameBox.cpp:885`).
- 둥근 테두리 그리기 `src/core/layout/FrameBox.cpp:3773`: 네 변을 각각 "바깥 호 → 안쪽 호"로 닫힌 경로로 채운다. 모서리는 45° 지점에서 이웃 변과 나뉜다. 안쪽 호는 반경이 테두리 두께보다 클 때만 호, 아니면 직각. **border-style 은 무시하고 항상 solid 로 채운다**(dotted/dashed/double + radius 는 solid 로 그려짐 — 편차). 변별 색·두께는 반영된다.
- overflow 클립의 둥근 모서리: `applyOverflowClip`이 **border box 경로**로 클립한다(`src/core/layout/FrameBox.cpp:1049`: padding box 사각 클립 ∩ border box 의 바깥 반경 경로). 스펙은 padding box 의 안쪽 반경 곡선이므로 테두리가 두꺼우면 모서리에서 차이가 난다(편차). 코드 주석: "shortcut: the curves are not adjusted to an overflow clip edge other than the padding box, so such an edge clips square". 적용 여부는 `overflowClipFollowsBorderRadius` `src/core/layout/FrameBox.cpp:1034`.

### C2.6 border-image

`paintBorders`의 첫 분기. `resolveBorderImageEdges` `src/core/layout/FrameBox.cpp:3543`가 slice/width/outset 을 해석, `borderImageOutsetRect` `src/core/layout/FrameBox.cpp:3558`가 그리는 영역을 넓힌다. 9-slice: 네 모서리는 그대로 스케일, 네 변은 `stretch` / `repeat` / `round`(`DrawImageInfo` `src/core/modules/canvas/Canvas.h:271`로 cairo 쪽에 전달, `drawRepeatImageCairo` `src/platform/canvas/CanvasCairo.cpp:1786`), `fill`이면 가운데. 폭의 합이 박스를 넘으면 최소 배율로 줄인다. `space`는 없다(추정: 분기 미발견). border-image 가 있으면 border-style 은 그리지 않는다.

### C2.7 box-shadow

outer: `FrameBox::paintBoxShadows` `src/core/layout/FrameBox.cpp:2128`, inset: `paintInsetBoxShadows` `src/core/layout/FrameBox.cpp:2393`. 공통:

- 목록을 **역순**(마지막 그림자부터)으로 그린다 → 첫 그림자가 맨 위. 색이 없으면 `color`, 투명이면 건너뜀. `visibility`가 visible 이 아니면 전부 생략.
- spread 가 반경에 주는 영향 `applyShadowSpread` `src/core/layout/FrameBox.cpp:682`: 반경 r>0 일 때 r >= spread 면 `r ± spread`, r < spread 면 `spread × (1 + (r/spread − 1)^3)` 비율 보정(css-backgrounds 의 "작은 반경에서 부드럽게" 공식). r=0 모서리는 각진 채로 둔다.
- blur 0 빠른 경로 `src/core/layout/FrameBox.cpp:2166`: 오프셋·spread 를 적용한 (둥근) 사각형을 단색으로 채우되, even-odd 클립으로 **border box 안쪽은 제외**한다(outer shadow 는 박스 밑에 그려지지 않음 — 스펙대로).
- blur 경로:
  - 마스크 만들기 `blurredShadowMask` `src/core/layout/FrameBox.cpp:1493`: 흰색으로 도형을 그림 → 알파만 1바이트/픽셀로 추출 → `ShadowBlur(...).process(σ)`. σ = `blur-radius / 2 × DPR` (`src/core/layout/FrameBox.cpp:2332`).
  - 블러 `ShadowBlur::process` `src/core/modules/canvas/ShadowBlur.cpp:265`: 가우시안이 아니라 **박스 블러 3회**(행+열, `standardBoxBlur` `src/core/modules/canvas/ShadowBlur.cpp:204`), 커널 크기 d = `floor(σ × 3/4·√(2π) + 0.5)`를 [2, 500]으로 제한(`src/core/modules/canvas/ShadowBlur.cpp:248`). WebKit FEGaussianBlur 근사와 같은 방식. `RADIUS_LIMIT = 500` `src/core/modules/canvas/ShadowBlur.cpp:34`.
  - 나인패치 `BoxShadowNinePatch` `src/core/layout/FrameBox.cpp:1750`: 블러가 닿는 거리 `m_reach = ceil(kernel × 1.5 / dpr) + 1`만큼의 모서리 조각 + 2px 직선부로 작은 마스크를 만들고 9조각으로 늘려 그린다. 좌표가 정수 픽셀이고 모서리가 들어맞을 때만 쓰고, 아니면 전체 크기 마스크나 한 축 스트립(`shadowStripAxis` `src/core/layout/FrameBox.cpp:2047`, `drawShadowMaskStrip` `src/core/layout/FrameBox.cpp:2082`)으로 대체.
  - 색 입히기: 마스크 알파 × 그림자 색으로 채운다(`Canvas::fillWithImageAlpha` `src/core/modules/canvas/Canvas.h:728` — 추정: 호출 지점은 따라가지 않음). 마스크는 WebView 캐시에 저장(키 `boxShadowImageKey` `src/core/layout/FrameBox.cpp:1427`).
  - outer 는 border 모양 밖으로만 보이게 클립(`applyBorderShapeClippingUsedInPaintingBoxShadow` `src/core/layout/FrameBox.cpp:1379`, `hideBorderShape` `src/core/layout/FrameBox.cpp:1710`).
- inset: padding box 로 클립하고 "구멍 뚫린 틀"을 그린다. blur 0 이면 padding 사각형과 (offset, spread 만큼 줄인) 안쪽 사각형을 even-odd 로 채움. blur 가 있으면 같은 나인패치를 inset 모드로 만들되, 구멍 둘레의 단색 띠 두께를 블러 도달 거리만큼 확보한다("The solid band around the hole must be as deep as the blur reaches").

### C2.8 text-shadow, outline

- text-shadow: `InlineTextBox::paintInlineContent` `src/core/layout/FrameBlockBoxInlineLayout.cpp:6038` 안. 목록 역순. `radius <= 1`이면 오프셋만 주고 그림자 색으로 텍스트를 한 번 더 그린다(블러 없음). 그 외에는 오프스크린 이미지에 텍스트를 그려 `ShadowBlur.process(radius/2 × dpr)` 후 합성. 텍스트 자체는 그 뒤에 그린다.
- outline `FrameBox::paintOutline` `src/core/layout/FrameBox.cpp:562`:
  - `solid`와 `auto`만 지원. 다른 스타일은 `STARFISH_UNSUPPORTED("css property: border (solid only)")` 로그 후 solid 로 그린다.
  - 사각형 = border box 를 `outline-width + outline-offset`만큼 확장. floor 한 좌표로 링 경로를 채운다.
  - **`canvas->resetClip()` 후 뷰포트로만 다시 클립**한다. 즉 조상의 overflow 클립을 무시한다(스펙상 outline 도 조상 클립을 받음 — 편차).
  - border-radius 가 있으면 `applyBorderRadius` 경로 2개를 even-odd 로 채운다(`src/core/layout/FrameBox.cpp:612`). 인자 구성이 offset 0 일 때만 맞는 것으로 보인다(추정).
  - outline 이 뷰포트를 완전히 둘러싸면 생략.

### C2.9 텍스트

호출 사슬: 라인 박스 → `InlineBoxLayoutParentBox::paintInlineContent` `src/core/layout/FrameBlockBoxInlineLayout.cpp:1920` → `InlineTextBox::paintInlineContent` `src/core/layout/FrameBlockBoxInlineLayout.cpp:6038` → `canvas->setFont(font)`, `setFillColor(style->color())`, `canvas->drawText(x, y, contentWidth, text)` → `CanvasCairo::drawText` `src/platform/canvas/CanvasCairo.cpp:1362` → `drawTextInner` `src/platform/canvas/CanvasCairo.cpp:1378` → `drawGlyphsCairo` `src/platform/canvas/CanvasCairo.cpp:2684` → `drawGlyphs` `src/platform/canvas/CanvasCairo.cpp:2575`(`cairo_show_glyphs`) → `drawTextDecorationCairo` `src/platform/canvas/CanvasCairo.cpp:2901`.

- 기준선: 텍스트 박스의 y 에 폰트 ascender 를 더한 곳. x 는 박스 x 그대로(서브픽셀 위치 유지 — cairo 가 소수 좌표에 글리프를 놓는다).
- 단순 경로(문자별): 글자마다 `cairoBackendInternalLoadGlyph` `src/platform/canvas/font/FontImplCairo.cpp:672`로 (face, glyph index, advance)를 얻고 `x += advance + letterSpacing`. 폰트가 바뀌는 지점에서 글리프 묶음을 끊어 그린다. 글리프가 없으면 `spaceWidth × fontHeight` 상자를 stroke 로 그린다. 아직 로드 중인 웹폰트가 담당하는 문자는 건너뛴다.
- 복합 경로: `generateFontCairoTextRuns` `src/platform/canvas/font/FontImplCairo.cpp:406`의 런을 그리며 letter-spacing 을 글리프마다 더한다. 경로 선택 기준은 C4.3.
- **letter-spacing 은 레이아웃 측정과 페인트 양쪽에서 같은 식으로 더한다**(글리프 뒤에). word-spacing 은 레이아웃이 공백 박스 폭으로 처리(추정: 페인트 코드에 분기 없음).
- 텍스트 장식: 캔버스 상태에 `TextDecorationData`가 누적된다. 블록/인라인이 그려질 때 `mergeTextDecorationData(style)`, 장식이 전파되지 않아야 하는 박스(`shouldResetTextDecoration()` `src/core/layout/Frame.h:2517`: out-of-flow, inline-block, inline-table)에서 `resetTextDecorationData()`. `TextDecorationData::merge` `src/core/modules/canvas/TextDecorationData.cpp:26`는 **underline 과 line-through 만** 기록한다(색 = `text-decoration-color` 또는 color).
  - 두께 = `face->underline_thickness / unitsPerEM × intSize`.
  - underline y = `underline_position / unitsPerEM × intSize / 72 + intSize` 뒤 `+ lineWidth/2` (기준선이 아니라 em 박스 아래쪽 근처에 놓는 자체 공식 — 다른 엔진과 위치가 다를 수 있음).
  - line-through y = `ascender − intSize × xheightRate / 2` (x-height 의 중간).
  - 텍스트 박스 폭 전체에 직선을 stroke. **overline, blink, `text-decoration-style`(double/dotted/dashed/wavy), thickness, underline-offset, skip-ink 는 없다**(`enum TextDecorationLineValue` `src/core/style/Style.h:492`에 값은 있으나 페인트가 무시; `docs/Spec.md:1830`, `:3047`–`:3048`).
- emphasis mark 없음(`docs/Spec.md:3043`). `::selection` 없음(`docs/Spec.md:2855`) — 선택 영역 하이라이트 페인트 코드가 인라인 페인트에 없다.
- `::first-letter`: 프레임 트리 구축 때 별도 pseudo 요소 + 텍스트 노드로 쪼갠다(`src/core/layout/FrameTreeBuilder.cpp:744`). 페인트는 일반 인라인 박스와 같다.
- `text-overflow: ellipsis`: `InlineTextBox::paintInlineContent`가 잘린 문자열 + 말줄임표를 직접 그린다.
- `text-rendering`, font-smoothing 속성 없음. 글리프 안티에일리어싱/힌팅은 `cairo_font_options_create()` 기본값(`src/platform/canvas/CanvasCairo.cpp:2593`) — 즉 시스템/cairo 기본(추정: X 리소스나 fontconfig 설정에 따라 그레이스케일 AA).
- 제품 빌드 전용: 32px 이상 글자가 소수 디바이스 좌표에 놓이면 `cairo_glyph_path` + fill 로 그린다(`src/platform/canvas/CanvasCairo.cpp:2638`). 테스트 빌드는 항상 `cairo_show_glyphs`. 컬러 글리프(이모지)의 알파는 그룹으로 처리(`:2630`).
- `PIXEL_TEST` 환경: 글리프 대신 `drawAhemBoxCairo` `src/platform/canvas/CanvasCairo.cpp:2486`가 글자마다 `size × size` 정사각형을 채운다('p'는 아래 20% 막대, italic 은 기울인 사변형, 공백은 고정폭).

### C2.10 이미지와 replaced 요소

- 디코더 `ImageDecoder` `src/core/modules/canvas/image/ImageDecoder.cpp:964`(`decodeBuffer`): 시그니처 스니핑(`isPNGFormat :61`, `isJPGFormat :71`, `isGIFFormat :85`, `isWebPFormat :97`) 후
  - PNG `src/core/modules/canvas/image/ImageDecoder.cpp:127`: libpng, 16bit→8, 팔레트/그레이 확장, tRNS→알파, BGR 순서, premultiply.
  - JPEG `:250`: libjpeg(-turbo) `JCS_EXT_BGRX`.
  - GIF `:741`: giflib, 화면 최대 7680×4320. 애니메이션은 `prepareAnimatedGIF :1051` / `nextFrameOfAnimatedGIF :1087`.
  - WebP `:866`: `WebPDecodeBGRA` + premultiply.
  - **BMP, ICO, AVIF 없음.** ICC 프로파일/감마 처리 없음(픽셀 값을 sRGB 로 간주).
  - 큰 이미지는 `scaleDownIfNeeds :912`로 줄일 수 있다.
- SVG 이미지: 별도 문서로 로드해 프레임 트리를 만들고(`SVGNativeImageDataImpl` `src/platform/canvas/image/SVGNativeImageDataImpl.cpp:36`이 `FrameSVGSVGBox`를 들고 있음) 그릴 때마다 벡터로 그린다(추정: 클래스 구조에서 미루어 봄).
- `<img>` 페인트 `FrameReplacedImage::paintReplaced` `src/core/layout/FrameReplacedImage.cpp:45`: content box 를 스냅 → `computeObjectFit` `src/core/layout/FrameReplaced.cpp:888`(fill/contain/cover/none/scale-down + object-position) → 필요하면 content box 클립 → `canvas->drawImage(image, rect, imageRendering)`. object-fit 은 `<img>`에만 적용된다(`docs/Spec.md:3066`).
- border-radius 가 있는 replaced 는 `FrameReplaced::paintReplaced` `src/core/layout/FrameReplaced.h:173`에서 둥근 클립 후 내용을 그린다. replaced 요소에 `overflow: visible`을 줘도 내용은 content box 로 잘린다(이미지 사각형 자체가 content box 이므로).
- `image-rendering` → cairo 필터 `setImageRenderingModeToPattern` `src/platform/canvas/CanvasCairo.cpp:1430`: `crisp-edges` → `CAIRO_FILTER_NEAREST`; `auto` → 캔버스 안티에일리어스가 GOOD 이상이면 `CAIRO_FILTER_GOOD`, 아니면 `FAST`; `pixelated` → `CAIRO_FILTER_GAUSSIAN`(이름과 달리 최근접이 아님 — 편차). 그리기는 `drawImageCairo` `src/platform/canvas/CanvasCairo.cpp:1476`: 패턴 스케일 + `CAIRO_EXTEND_PAD` + `cairo_paint_with_alpha(globalAlpha)`.
- 깨진 이미지: `Document::brokenImage()` `src/core/dom/Document.cpp:2153`의 내장 20×20 PNG 아이콘으로 대체되고 박스도 그 크기가 된다(`src/core/layout/FrameReplaced.cpp:501` "A broken image takes the size of its icon"). **alt 텍스트는 그리지 않는다.**
- 애니메이션 GIF 는 타이머로 다음 프레임을 디코드한다. 정적 렌더는 첫 프레임.
- 테스트 모드(`PIXEL_TEST`, `--regression-test`)에서는 이미지 로드가 동기다(`src/core/style/ComputedStyle.cpp:571`).

### C2.11 클리핑과 overflow

- 클립 사각형: `overflowClipEdgeRect` `src/core/layout/FrameBox.cpp:947`은 padding box. `overflow: clip`이면 `overflow-clip-margin` 박스 + 여백. `overflowClipRect` `src/core/layout/FrameBox.cpp:987`: 한 축만 클립될 때 visible 축은 ±(1<<22) 디바이스 범위로 열어 둔다(축별 overflow 지원).
- 적용: `applyOverflowClip` `src/core/layout/FrameBox.cpp:1049` — `snapRectToDevicePixels`로 스냅한 사각 클립 + 둥근 모서리 클립(C2.5).
- `clip: rect()`: absolutely positioned 만(`src/core/layout/StackingContext.cpp:3528`).
- `clip-path` `clipToClipPathShape` `src/core/layout/FrameBox.cpp:1125`: 참조 박스 margin/border/padding/content(+SVG 용 fill/stroke/view 는 border box 취급 — 추정). 도형: 박스만(`:1149`), `polygon`(`:1177`, fill-rule 반영), `inset`(`:1191`, round 반경 포함), `circle`/`ellipse`(`:1237`, closest/farthest-side/corner). `path()`, `shape()`, `xywh()`, `rect()`, `url(#id)`(HTML 박스)는 없다(`docs/Spec.md:3100`–`:3102`).
- 스크롤바: `Scrolling::paintScrollbars` `src/core/dom/Scrolling.cpp:597` — 4px 두께의 (64,64,64) 오버레이 막대, 스크롤 활동 후 일정 시간 동안만 페이드하며 표시. **`SCREEN_SHOT`/`PIXEL_TEST` 환경에서는 즉시 return**하므로 스크린샷에는 나오지 않는다. 스크롤바는 레이아웃 공간을 차지하지 않는다(오버레이; 추정: 레이아웃 쪽은 B9.3).

### C2.12 opacity, 블렌딩, 필터

- 그룹 opacity: C1.7. 요소 opacity 는 SC 단위 `push_group`/`paint_with_alpha`. 색 자체의 알파는 cairo source 의 알파.
- 블렌드 모드 16종 `enum class BlendMode` `src/core/modules/canvas/BlendMode.h:26` → `blendModeToCairoOperator` `src/platform/canvas/CanvasCairoUtils.cpp:108` (CAIRO_OPERATOR_MULTIPLY … HSL_LUMINOSITY). `background-blend-mode`, `isolation` 없음.
- CSS filter 함수 `src/core/style/FilterFunctions.cpp:34`(`FilterFunction::create`): `blur`, `brightness`, `contrast`, `grayscale`, `hue-rotate`, `invert`, `opacity`, `saturate`, `sepia`, `drop-shadow`, `url()`(SVG 필터 경로로 위임).
  - 색 필터: Filter Effects 1 의 feColorMatrix/feComponentTransfer 등가 4×5 행렬 `ColorFilterFunction::colorMatrix` `src/core/style/FilterFunctions.cpp:107`. `apply` `src/core/style/FilterFunctions.cpp:197`는 픽셀을 un-premultiply → 행렬 → 클램프 → 다시 premultiply ("The primitives work on unpremultiplied colors and clamp their result"). sRGB 에서 계산(linearRGB 아님).
  - blur: `BlurFilterFunction::apply` `src/core/style/FilterFunctions.cpp:403` = `ShadowBlur(buffer…).process(stdDeviation × scale)`(박스 블러 3회, 병렬 버전은 꺼져 있음).
  - drop-shadow: `src/core/style/FilterFunctions.cpp:331` — 입력 알파만 블러 → 오프셋 → 색을 입혀 입력 밑에 source-over. 잉크 확장은 최대 2048px(`kMaxInkReach` `src/core/style/FilterFunctions.cpp:281`).
  - 조각 단위 적용이라는 한계는 C1.7 참고.
- `backdrop-filter` 없음(스타일/레이아웃 어디에도 없음).

### C2.13 transform

- 행렬: `ComputedStyle::transformsToMatrix(width, height, frame, …)` 결과를 3×3 `SkMatrix`(`third_party/skia_matrix`)로 보관. 기준 박스는 border box.
- `transform-origin` `StackingContext::transformOrigin()` `src/core/layout/StackingContext.cpp:716`: 기본 50% 50%, 지정 시 박스 크기에 대해 해석. z 성분 없음.
- 페인트: `translate(origin) · M · translate(-origin)`을 CTM 에 post. cairo 로 넘길 때 `postMatrix` `src/platform/canvas/CanvasCairo.cpp:2076`는 **affine 6개 성분만** 쓴다(perspective 행 버림).
- 3D/perspective: `has3DTransforms`면 그래픽 버퍼가 강제되어(`src/core/layout/Frame.cpp:1825`) 컴포지터가 처리한다. 소프트웨어 경로는 3D 를 그리지 못한다. cairo 컴포지터도 3D 를 만들 수 없다(C3.3). `m_hasNon2DRectTransform`(`src/core/layout/StackingContext.cpp:737`)은 "축 정렬 사각형이 유지되지 않는 변환"(회전/기울임/3D) 표시로, 스냅과 컬링 최적화를 끄는 데 쓴다.
- 변환된 경계: `frameVisibleRect()` `src/core/layout/FrameBox.cpp:4343`이 outline·shadow·filter·text-shadow·border-image outset 을 합친 로컬 사각형을 만들고, SC 의 `visibleRect()`가 자손까지 합친다. 화면 좌표 경계는 행렬로 네 꼭짓점을 변환한 AABB(`computeBoxExtent`, `src/core/layout/StackingContext.cpp:1076` 부근에서 사용).
- 변환은 레이아웃에 영향을 주지 않으며 스크롤 가능 영역 확장도 하지 않는다(추정: 레이아웃 쪽은 2B 참고).

### C2.14 테이블, 폼 컨트롤, 리스트 마커, `<hr>`, 캐럿

- 테이블: `FrameTableBox::paintBackgroundAndBorders` `src/core/layout/FrameTableBox.cpp:1824`는 캡션을 제외한 `m_tableRect`에 shadow/배경/테두리를 그린다. 행/행그룹/열/열그룹 배경은 셀마다 "그 파트의 박스를 positioning area 로, 셀 영역만 보이게" 그린다(`paintPartBackgroundBehindCell` `src/core/layout/FrameTableObjectBox.cpp:49`, 행: `src/core/layout/FrameTableRowBox.cpp:229`; css-tables-3 #drawing-cell-backgrounds 인용). 셀: `src/core/layout/FrameTableCellBox.cpp:128` — `empty-cells: hide` + 빈 내용이면 생략, 폭 0 이면 생략. `border-collapse: collapse`는 border-spacing 0 과 표 padding 무시만 확인했다. 인접 테두리 충돌 해소(가장 두꺼운/우선 스타일 선택) 코드는 찾지 못했다 — 셀 테두리가 각각 그려질 가능성이 높다(추정).
- 다단: `FrameBlockBox::paintColumnRules` `src/core/layout/FrameBlockBoxBlockLayout.cpp:849`.
- 리스트 마커: 별도 페인트 코드가 없다. 프레임 트리 구축 때 마커를 pseudo 요소 + 텍스트로 생성하고(`src/core/layout/FrameTreeBuilder.cpp:646` inside, outside 는 첫 라인에 붙임) 글리프로 그린다. `disc` = U+2022 + 공백 접미사(`src/core/style/CounterStyle.cpp:815`), `circle` = U+25E6, `square` = U+25FE. 즉 마커 모양은 폰트 글리프에 달려 있다. `list-style-image`는 experimental 표기(`docs/Spec.md:1881`).
- `<hr>`: UA 스타일시트의 `border-style: inset; border-width: 1px; margin: 0.5em auto` 블록(`src/core/style/UserAgentStyleSheet.css:139`). 전용 페인트 없음.
- 폼 컨트롤: `FrameInputBox::paintBackgroundAndBorders` `src/core/layout/FrameInputBox.cpp:338`(checkbox/radio 는 `appearance: none`이면 네이티브 모양 생략), 캐럿 `FrameInputBox::paintCaret` `src/core/layout/FrameInputBox.cpp:305`(`caret-color`로 두께 × fontHeight 사각형), range 슬라이더 `FrameRangeBox::paintSlider` `src/core/layout/FrameRangeBox.cpp:158`. 나머지는 대부분 UA 스타일시트의 일반 박스 스타일이다.

---

## C3. Canvas abstraction and backends

### C3.1 `Canvas` 인터페이스

`class Canvas` `src/core/modules/canvas/Canvas.h:331`. 레이아웃 페인트와 `<canvas>` 2D 컨텍스트가 같은 인터페이스를 쓴다. 생성은 `Canvas::create` 오버로드(`src/core/modules/canvas/Canvas.h:342`). 주요 가상 메서드 묶음:

| 묶음 | 메서드 (Canvas.h 줄) |
|---|---|
| 프레임 | `clearColor :352`, `flush :353`, `dump :736`(PNG 저장) |
| 상태 | `save :355`, `restore :356`, `setVisible :565`, `globalAlpha :425`, `setCompositeOperator(op, blendMode) :428` |
| 변환 | `scale/rotate/translate/postMatrix/setMatrix/currentTransformMatrix :373`–`:379`, `resetMatrixAndClip :412` |
| 클립 | `clip :402`, `pixelSnappedClip :403`, `clipPath :679`, `canRejectPainting :582`, `clipBoundingRect :591` |
| 레이어 | `beginLayer :439` / `endLayer :458`(`CanvasLayerMode` `:69`: SubLayer=opacity 그룹, Mask), `maskNativeImage :721`, `beginTextClip/beginTextClipContent/endTextClip :358`–`:360` |
| 채우기/선 | `setFillColor/Source :417`–`:419`, stroke 스타일 `:421`–`:423`, cap/join/miter `:381`–`:386`, dash `:496`–`:499`, shadow* `:388`–`:395`(2D 컨텍스트용) |
| 도형 | `drawRect/strokeRect :465`–`:468`, 4점 `drawRect :492`, 경로 `beginPath :604` … `fill`, `stroke`, `arc`, `setFillRule` |
| 텍스트 | `setFont :460`, text-decoration 상태 `:461`–`:464`, `drawText :503`, `drawStrokeText :506` |
| 이미지/그라디언트 | `drawImage :510`, 반복 이미지, `drawLinearGradient :555`, `drawRadialGradient :558`, `fillWithImageAlpha :728`, `imageSmoothing* :397`–`:400` |
| 품질 | `setNeedsNone/Fast/GoodQualityAntialias :700`–`:708` |

보조 타입: `CanvasCompositeOperator` `:52`, `CanvasState` `:92`(상태 스택 원소), `CanvasSurface` `:155`(픽셀 버퍼 추상화), `CanvasRenderTargetInfo` `:278`.

### C3.2 `Path`

`class Path` `src/core/modules/canvas/Path.h:30` — `<canvas>`의 Path2D 와 SVG 가 쓰는 독립 경로 객체: `moveTo/lineTo/quadraticCurveTo/bezierCurveTo/arcTo/rect/arc/ellipse/closePath` `:62`–`:73`, CTM 조작 `:76`–`:92`, 경계 `fillBoundingRect/strokeBoundingRect/boundingRect :97`–`:99`, `isPointInPath/isPointInStroke :57`–`:58`, `pointList :101`. 박스 페인트는 Path 객체를 쓰지 않고 캔버스의 "현재 경로" API 를 직접 쓴다.

### C3.3 `Compositor`

`class Compositor` `src/core/modules/canvas/Compositor.h:54`: 이미 그려진 surface(타일)를 변환·opacity·mask(`addMaskSurface :134`)·blend(`setBlendMode :148`)·필터(`FilterOperation` ColorMatrix/Blur/DropShadow `:160`, `enableFilterEffect :171`)와 함께 화면에 놓는 2단계 객체. `drawSurface :143`가 핵심.

- 생성 분기 `src/core/modules/canvas/Compositor.cpp:34`(`create3D`), `:51`(`create2D`): `StarfishRendererType`(`kOpenGL / kSoftware / kHeadless`, `src/Starfish.h:46`)에 따라 GL / cairo / mock.
- `CompositorImplGL` `src/platform/canvas/CompositorGL.cpp:4528`: GLES 셰이더로 타일 텍스처 합성. 필터를 GPU 패스로 지원(`supportsFilterEffectGl` `src/platform/canvas/CompositorGL.cpp:8194`, 텍스처가 너무 크면 false).
- `CompositorImplCairo` `src/platform/canvas/CompositorCairo.cpp:43`: 소프트웨어 렌더러용. cairo image surface 위에 타일을 이미지로 그려 합성(추정: `drawImageCairo` `src/platform/canvas/CompositorCairo.cpp:232`). 3D 불가, 필터 불가(`supportsFilterEffectCairo` `src/platform/canvas/CompositorCairo.cpp:566` false → CPU `FilterContext`로 폴백).
- 레이어(버퍼)가 생기는 때: C1.9 의 `computeStackingContextProperties`. 정적 2D 페이지 + 테스트 빌드에서는 생기지 않는다.

### C3.4 Mock 구현

`glib_headless` 빌드용으로 모든 메서드가 빈 몸체다: `CanvasMock.cpp`(`PORT_CANVAS_BACKEND_MOCK`, `NativeGradientMock` `src/platform/canvas/CanvasMock.cpp:48`), `CompositorMock` `src/platform/canvas/CompositorMock.cpp:28`(`supportsFilterEffectMock :170` false), `FontImplMock` `src/platform/canvas/font/FontImplMock.cpp:51`(`measureText = size × 글자 수`, 메트릭은 `fontHeight = size`, `xheightRate = 0.8`), `FontSelectorImplMock :65`. 즉 기본 헤드리스 빌드의 레이아웃은 "모든 글자가 size 폭"인 가짜 폰트 기준이다. `HEADLESS_ACCURATE_LAYOUT=1`이면 FreeType 폰트와 실제 이미지 디코더를 쓴다(`src/StarfishPlatform.h:37`).

### C3.5 빌드 백엔드가 실제로 쓰는 것

허용되는 `BACKEND` 값은 `flutter`, `uv_cairo_gl`, `glib_cairo_gl`, `glib_headless`다(`build/config.cmake:321` 이후의 분기 사슬. 그 외 값은 `:331`에서 FATAL_ERROR). **`glib_cairo`라는 백엔드는 없다.** `CMakeLists.txt:13`의 기본값 `efl_cairo_gl`은 허용 목록에 없어 반드시 지정해야 한다.

| 백엔드 | 캔버스 | 폰트 | 이미지 | 이벤트 루프 | 근거 |
|---|---|---|---|---|---|
| `glib_cairo_gl` | cairo (`PORT_CANVAS_BACKEND_CAIRO`) + GLES 컴포지터 | FreeType+fontconfig+HarfBuzz | libpng/jpeg/gif/webp | glib | `src/StarfishPlatform.h:23` |
| `uv_cairo_gl` | 같음 | 같음 | 같음 | libuv | `src/StarfishPlatform.h:28` |
| `glib_headless` | Mock | Mock (또는 accurate layout 시 FreeType) | Mock (또는 실제) | glib | `src/StarfishPlatform.h:33` |

- pkg-config 의존성: `build/config.cmake:653` 이후 — `freetype2 fontconfig harfbuzz`, GL(`egl glesv2`), `cairo`(또는 `BUILD_CAIRO=1`이면 `third_party/cairo` 정적 빌드 + `pixman-1`), ICU(`icu-uc icu-i18n`, `build/config.cmake:643`).
- cairo 설정: surface 포맷 `#define CAIRO_FORMAT CAIRO_FORMAT_ARGB32` `src/platform/canvas/CanvasCairo.cpp:72`(premultiplied, 리틀엔디언 메모리 순서 BGRA = `PORT_PIXEL_ORDER_BGRA`). 사용자 버퍼를 감싸는 `cairo_image_surface_create_for_data` `src/platform/canvas/CanvasCairo.cpp:446`. DPR 은 `cairo_surface_set_device_scale`/CTM 스케일(`applyDevicePixelRatio` `src/platform/canvas/CanvasCairo.cpp:987`).
- 안티에일리어스: **테스트 빌드 `CAIRO_ANTIALIAS_FAST`, 제품 빌드 `CAIRO_ANTIALIAS_GOOD`** `src/platform/canvas/CanvasCairo.cpp:484`. 포트가 테스트 기준 PNG 와 픽셀 단위로 맞추려면 이 차이가 가장자리 커버리지에 영향을 준다.
- 연산자: 기본 `CAIRO_OPERATOR_OVER`. `setCompositeOperator` `src/platform/canvas/CanvasCairo.cpp:1050`가 Porter-Duff 와 블렌드 모드를 매핑(WebKit `CairoUtilities.cpp`에서 가져옴).
- 래스터화는 전부 cairo → pixman(CPU). GL 은 "완성된 캔버스 한 장 또는 타일"을 화면에 올리는 데만 쓴다. 박스 내용을 GL 로 직접 그리지 않는다.

### C3.6 프레임 생성과 스크린샷(PNG) 경로

- 렌더 패스(요약): 스타일 → 레이아웃 → SC 트리(`src/core/page/WebView.cpp:1538`) → 더티 영역 → 페인트(`src/core/page/WebView.cpp:2105`) 또는 컴포지트(`src/core/page/WebView.cpp:2250`).
- 스크린샷 CLI: `Starfish <url> --hide-window --screen-shot=<png> --width=W --height=H`. 옵션 파싱은 `MiniBrowser::parseArgs` `src/shell/MiniBrowser.cpp:71`(`--pixel-test` → `PIXEL_TEST=1`, `--ref-test` → `REF_TEST_STATE=1`, `--regression-test`, `--device-pixel-ratio=`). `--screen-shot`은 `SCREEN_SHOT` 환경 변수로 전달된다.
- load 이벤트 뒤의 렌더 패스 끝에서 `src/core/page/WebView.cpp:2311`이 `screenShotInRendering(this, path, cb)`를 호출 → GL 렌더러가 콜백/경로를 저장(`src/core/modules/renderer/RendererGL.cpp:54`) → 그 프레임을 그린 직후 `screenShotImpl` `src/platform/canvas/CompositorGL.cpp:8312`: `glReadPixels`(RGBA) → BGRA 로 채널 교환 → 상하 반전 → `cairo_surface_write_to_png` `src/platform/canvas/CompositorGL.cpp:8362`. `EXIT_AFTER_SCREEN_SHOT`이 있으면 종료.
  - 즉 **현재의 PNG 캡처는 GL 프레임버퍼 리드백**이다. 내용은 cairo 가 그린 캔버스를 텍스처로 올린 것이라 픽셀 값은 cairo 결과와 같다(DPR 1, 1:1 블릿일 때; 추정).
  - 소프트웨어 렌더러에도 `SCREEN_SHOT`일 때 별도 surface 를 만드는 코드가 있으나(`src/core/modules/renderer/RendererSoftware.cpp:158`) 그 surface 를 PNG 로 쓰는 호출은 찾지 못했다(사용되지 않는 잔재로 보임 — 추정). 헤드리스는 스크린샷 미지원(`src/core/modules/renderer/RendererHeadless.cpp:47`).
  - `Canvas::dump(path)` `src/platform/canvas/CanvasCairo.cpp:3028`도 `cairo_surface_write_to_png`를 부르는 디버그용 경로다.
- reftest: WPT 러너 `tool/wpt/scripts/wpt_reftest.py:263`(`_screenshot`)가 테스트와 레퍼런스를 각각 위 CLI 로 찍고(**기본 800×600**) `tool/imgdiff`로 비교(fuzzy 는 `--stats`). 엔진 내장 방식(`REF_TEST_STATE`)은 `src/core/page/WebView.cpp:222`–`:330`의 `rtDoTest`가 `<link rel=match>`를 찾아 두 장을 `out/<pid>_reftest<N>.png`로 찍는다.
- 기본 뷰포트/DPR: 셸의 geometry 기본값은 0, `scaleFactor = 1`(`src/shell/MiniBrowser.h:60`, `:65`). 폭/높이를 주지 않았을 때의 실제 창 크기는 확인하지 못했다. 테스트는 항상 `--width/--height`를 명시한다. DPR 은 1.
- 테스트 환경 변수(러너가 설정, `tool/wpt/scripts/wpt_reftest.py:94`): `FONTCONFIG_FILE=tool/wpt/fonts.conf`, `FC_LANG=en`, `HIDE_WINDOW=1`. 디스플레이가 필요하므로 `xvfb-run -s '-screen 0 1920x1080x24'` 아래에서 돌린다.

### C3.7 색 처리

- 내부 색 표현은 8bit 비-premultiplied sRGB `Unit::Color` `src/core/style/Unit.h:417`. 캔버스에 넘길 때 `cairo_set_source_rgba(r/255, …)`.
- surface 는 premultiplied ARGB32. 디코더와 필터가 직접 premultiply/unpremultiply 한다(`convertPixelAsPremultiplyAlpha` `src/core/modules/canvas/Canvas.h:811`; `PORT_CANVAS_NEEDS_PREMULTIPLIED_ALPHA`).
- 합성·블렌딩·그라디언트 보간·필터 모두 **감마 인코딩된 sRGB 값 그대로** 계산한다(linear-light 아님).
- `color()`, `lab()/lch()/oklab()/oklch()`, `color-mix()`, `light-dark()`는 파싱·계산되지만(`src/core/style/ColorInterpolation.cpp:224` 등) 페인트 시점에는 sRGB 8bit 로 변환된다. 광색역 출력은 없다(추정: 캔버스에 색 공간 개념이 없음. 범위 밖 색은 클램프).
- 이미지의 ICC 프로파일은 무시한다.

---

## C4. Fonts and text shaping backend

### C4.1 폰트 선택

진입점: 스타일 계산 중 `ComputedStyle`이 `FontSelector::loadFont(families[], size, style, weight, letterSpacing, …)` `src/core/modules/canvas/font/Font.cpp:337`을 부른다(`src/core/style/ComputedStyle.cpp:467` 부근).

- 테스트 오버라이드(같은 곳): `PIXEL_TEST`면 family 를 `"StarfishAhem"`으로 강제(`:468`). `--regression-test`면 family 이름에 "ahem"/"CanvasTest"가 없을 때 `"SamsungOne"`으로 강제(`:490`).
- 캐시 키: 소문자 family 목록 + 정수 크기 + letter-spacing + style + weight + kerning. 같은 키면 `Font` 객체 재사용.
- family 목록을 순서대로 돌며 `FontFaceList`를 만든다:
  1. 같은 이름의 `@font-face` 중 `webFontMatchScore` `src/core/modules/canvas/font/Font.cpp:289`(style 일치 +1, weight 일치 +1) 최고점. **CSS 의 weight 근접 매칭 알고리즘(400↔500 우선, 굵은 쪽/얇은 쪽 탐색)은 없다** — 정확히 일치하거나 아니거나.
  2. `unicode-range`가 있는 face 는 범위와 함께 등록(선언 역순). 아직 다운로드되지 않은 범위 폰트는 pending 으로 두고 해당 문자가 나오면 로드(`loadPendingRangedFonts` `src/core/modules/canvas/font/Font.cpp:303`).
  3. `src: local()`은 `loadLocalWebFont` `src/core/modules/canvas/font/Font.cpp:184`.
  4. 웹폰트가 없으면 시스템: `loadFromPlatform` `src/core/modules/canvas/font/Font.cpp:164` → `PlatformFontSelectorImplCairo::findFont` `src/platform/canvas/font/FontImplCairo.h:311`. 실패한 이름은 부재 캐시에 넣는다.
  5. 마지막에 항상 기본 family face 를 덧붙인다(`defaultFamilyName()` `src/core/modules/canvas/font/Font.cpp:327`, 없으면 "sans-serif").
- 제네릭 이름 `isGenericFontName` `src/core/modules/canvas/font/Font.cpp:144`: `sans`, `sans-serif`, `serif`, `monospace`, `fantasy`, `cursive`. `system-ui`, `ui-*`, `emoji`, `math`는 없다. 제네릭 이름은 fontconfig 에 그대로 넘겨 fontconfig 의 별칭 규칙으로 해석한다.
- fontconfig 매칭 `findFont`: `FcPattern`에 family, slant, weight(1..9 스케일 → `FC_WEIGHT_THIN … ULTRABLACK`, `src/platform/canvas/font/FontImplCairo.h:342`), `FC_SCALABLE`을 넣고 `FcConfigSubstitute` → `FcDefaultSubstitute` → `FcFontMatch`(`:399`). 결과의 family/fullname 이 요청과 대소문자 무시로 일치하지 않으면 **거부**한다(제네릭 이름과 기본 family 는 예외) — fontconfig 의 "아무거나 최선" 대체를 막아 CSS family 폴백 목록이 동작하게 한다. 자체 fontconfig 설정을 쓴다(`cairoFontConfig` `src/platform/canvas/font/FontImplCairo.cpp:55`, `FcInitLoadConfigAndFonts`).
- weight 는 내부적으로 1..9(normal=4, bold=7 — 추정: 100 단위/100), style 은 normal/italic(oblique 각도 없음). `font-stretch`, `font-variant`, `font-feature-settings`, `font-variation-settings`, `font-synthesis`는 없다(`docs/Spec.md:3161`–`:3171`).
- `@font-face` 데이터: `PlatformFontFace::create(data, len)` `src/platform/canvas/font/FontImplCairo.cpp:194`가 버퍼를 복사해 `FT_New_Memory_Face`(`openMemoryFontFace` `:49`). 파일 폰트는 `FT_New_Face`(`:43`). WOFF/WOFF2 압축 해제 위치는 확인하지 못했다.
- 합성 굵게: 요청 weight ≥ 6 인데 face 가 bold 가 아니고 컬러 폰트가 아니면 `FC_EMBOLDEN` 패턴으로 cairo-ft face 를 만든다(`createCairoFontFace` `src/platform/canvas/CanvasCairo.cpp:2556`). face 의 bold 판정은 OS/2 `usWeightClass >= 600` 또는 style flag(`src/platform/canvas/font/FontImplCairo.h:113`). 합성 굵게는 advance 를 바꾸지 않는다(측정은 원래 advance — 추정).
- 합성 기울임: 실제 글리프 경로에서는 찾지 못했다(Ahem 가짜 상자에만 skew 가 있음). italic face 가 없으면 직립으로 그려질 가능성이 높다(추정).
- 문자별 폴백 `FontImplCairo::loadGlyph` `src/platform/canvas/font/FontImplCairo.cpp:211`: face 목록을 순서대로(unicode-range `mayCover` 확인) 훑어 글리프가 있는 첫 face. 없으면 `(Unicode block, style, weight, emoji 여부)` 키의 폴백 캐시(`m_fallbackFontFaceCachePerCodeBlock` `src/platform/canvas/font/FontImplCairo.h:464`)를 보고, 없으면 `FC_CHARSET`에 그 문자를 넣어 fontconfig 매칭(이모지 표현이면 `FC_COLOR`, `:329`), 그래도 없으면 family 조건 없이 재시도. **블록 단위 캐시**이므로 같은 블록의 다른 문자가 그 폰트에 없을 수도 있다.
- 이모지: U+FE0F 변형 선택자 또는 `UCHAR_EMOJI_PRESENTATION`이면 컬러 폰트를 요청. 렌더링은 cairo-ft 의 컬러 글리프 지원에 의존.

### C4.2 메트릭과 `line-height: normal`

`FontFaceImplCairo::metrics(size)` `src/platform/canvas/font/FontImplCairo.h:121`:

- `intSize = int(size + 0.5)` — **폰트 크기를 정수 px 로 반올림**해서 모든 메트릭과 advance 를 계산한다.
- 출처는 FreeType `FT_Face->ascender / descender`(폰트 단위, 즉 hhea 계열 — OS/2 typo/win 선택 로직 없음, FreeType 이 정한 값). 값이 없으면 ascender = unitsPerEM, descender = 0.
- `fontHeight = (asc − desc) × intSize / unitsPerEM`, `ascender = asc × intSize / unitsPerEM`, `descender = ascender − fontHeight`. LU(1/64px) 정밀도로 보관하며 **정수 px 로 반올림하지 않는다**. line gap 은 쓰지 않는다.
- x-height: 'x' 글리프를 `FT_LOAD_NO_SCALE`로 로드한 높이(+ 보정), `m_xheightRate = xHeight / unitsPerEM`(`:130`).
- `PIXEL_TEST`: ascender = 0.8 × size, fontHeight = size, xheightRate = 0.8 (`:133`) — Ahem 과 같은 값.
- `line-height: normal` = 첫 face 의 `ascender − descender`(= fontHeight). `Frame::lineHeight()` `src/core/layout/FrameBlockBoxInlineLayout.cpp:47`. 숫자는 × font-size, 길이/퍼센트는 그대로. line gap 미포함이라 일부 폰트에서 다른 엔진보다 줄이 낮다.
- 글리프 advance `FontFaceImplCairo::loadGlyph` `src/platform/canvas/font/FontImplCairo.h:175`: `FT_Get_Advance(FT_LOAD_NO_SCALE)`의 폰트 단위 advance 를 `× intSize / unitsPerEM`. 힌팅 없는 선형 advance 를 소수 LU 로 쓴다("rounding each glyph up made text wider than in other engines"). face 별 `char → (glyph index, unscaled advance)` 캐시.
- `measureText` `src/platform/canvas/font/FontImplCairo.cpp:625`: 단순 경로면 글자 advance 합 + letter-spacing, 복합 경로면 런 advance 합. `PIXEL_TEST`면 `size × 글자 수`(공백은 고정폭 규칙).

### C4.3 셰이핑

- 경로 선택 `cairoBackendCanUseSimpleFontPath` `src/platform/canvas/font/FontImplCairo.cpp:678`: 문자열에 RTL bidi 클래스, 비간격 결합 문자(NSM), 한글 자모, grapheme extend/spacing mark/ZWJ/prepend, "그래픽 기호 블록"(`unicodeBlockContainsGraphicSymbol :744`) 문자가 하나라도 있으면 복합 경로. 또 `font-kerning: auto/normal`이고 face 에 kerning 이 있으며 **크기 ≥ 48px**(`STARFISH_FONT_CAIRO_MIN_ENABLE_KERNING_SIZE` `src/platform/canvas/font/FontImplCairo.h:38`)일 때도 복합 경로.
- 단순 경로: cmap 조회만. **리가처·커닝·GSUB/GPOS 없음.** 라틴/CJK 텍스트의 대부분이 이 경로다.
- 복합 경로 `generateFontCairoTextRuns` `src/platform/canvas/font/FontImplCairo.cpp:406`:
  - 한글 자모가 있으면 먼저 NFC 정규화.
  - 아이템화: (폴백으로 결정된 face, Unicode block, script(`uscript_getScript`/`uscript_hasScript`))가 바뀌는 지점에서 런 분리. bidi 재배열은 레이아웃(B3.9) 몫.
  - HarfBuzz: `hb_buffer_set_unicode_funcs(hb_icu_get_unicode_funcs())`(번들된 `src/platform/canvas/font/hb-icu/HarfBuzzICU.cpp`), `hb_buffer_guess_segment_properties`, feature 로 **`kern=0`** 하나를 넘겨 `hb_shape_full`. hb font 는 `hb_ft_font_create`(`loadFontFace` `src/platform/canvas/font/FontImplCairo.cpp:150`, `FT_Set_Pixel_Sizes(face, 0, 16)`).
  - HarfBuzz 결과에서 **글리프 id 와 x/y offset 만** 쓴다. advance 는 다시 `FT_Get_Advance(FT_LOAD_NO_SCALE)`로 구하고, 커닝은 크기 ≥ 48 일 때만 `FT_Get_Kerning(FT_KERNING_UNSCALED)`(구식 kern 테이블)로 더한다. 즉 GPOS 커닝/advance 조정은 반영되지 않는다. 리가처는 복합 경로에서만(기본 feature) 적용된다.
- 그리기: `cairo_scaled_font_create`(크기 행렬, 기본 font options) → `cairo_show_glyphs` `src/platform/canvas/CanvasCairo.cpp:2641`.

### C4.4 테스트용 번들 폰트와 fontconfig

- `tool/fonts/StarfishAhem.ttf`(Ahem 변형), `tool/fonts/SamsungOne-300C_v1.0.ttf`, `tool/fonts/SamsungOne-600C_v1.0.ttf`. `ninja install_pixel_test_dep`가 `~/.fonts`에 설치한다(README 절차; 추정: 타깃 내용은 읽지 않음).
- `tool/wpt/fonts.conf`: `<dir>` = `/usr/share/fonts/truetype/dejavu`, `/usr/share/fonts/truetype/liberation`, `~/.fonts` + `/etc/fonts/conf.d` include. 즉 WPT reftest 의 serif/sans-serif/monospace 는 DejaVu/Liberation 으로 해석된다.
- 세 가지 테스트 모드 정리:
  - `--pixel-test`(`PIXEL_TEST=1`): 모든 글자를 Ahem 상자로 그림(폰트 파일조차 안 씀). 글자폭 = font-size.
  - `--regression-test`: Ahem 계열이 아닌 모든 family 를 SamsungOne 으로 치환, 이미지 동기 로드.
  - WPT reftest: 실제 폰트 + `fonts.conf`.

---

## C5. What a static HTML+CSS -> PNG port can ignore

한 번 레이아웃하고 한 번 그리는 포트에서 건너뛰어도 되는 기계 장치:

- **증분 리페인트**: `src/core/layout/LayoutRepaintTracker.cpp`, `src/core/layout/RepaintRegionTracker.cpp`, `src/core/layout/PaintPassMemo.h`, `PaintingContext::m_memos`, `canRejectPainting`/컬링(`childCullClipRect`, `canCullChildStackingContextVisit` `src/core/layout/StackingContext.cpp:2602`), `WebView::prevDrawnStackingContextInfo`, `m_seen*` 단계 스킵 플래그(`src/core/layout/FrameBox.h:996`). 전부 결과가 같은 최적화다.
- **GPU 컴포지팅**: `GraphicsBufferHolder`와 타일(`src/core/layout/StackingContext.h:61`), `fillGraphicsBufferContents`, `compositeStackingContext`, `computeStackingContextProperties`의 컴포지팅 결정(`src/core/layout/StackingContext.cpp:914`), `ComputeOverflow`의 nearest-buffered-frame/flat-path 분기(`src/core/layout/ComputeOverflow.h:432`), `src/platform/canvas/CompositorGL.cpp`, `src/platform/canvas/CompositorCairo.cpp`, `src/core/modules/renderer/RendererGL.cpp`. 단 mask·3D transform·will-change 는 원본에서 이 경로로만 그려지므로, 포트가 mask 를 지원하려면 `applyMask`(`src/core/layout/StackingContext.cpp:4525`)의 소프트웨어 방식(오프스크린 + mask)으로 직접 구현하면 된다.
- **스크롤**: `src/core/dom/Scrolling.cpp` 전체(스크롤바 페인트 포함 — 스크린샷에서는 어차피 안 그림), 페인트의 `translate(-scrollLeft, -scrollTop)`, fixed 의 스크롤 상쇄, `needsToEstablishStackingContextForScrolling`(단, "넘치는 overflow:auto/scroll 블록이 z=0 SC 가 된다"는 페인트 순서 효과는 원본과 맞추려면 유지해야 한다).
- **애니메이션/트랜지션**: 실행 중 애니메이션에 의한 SC/버퍼 조건(`src/core/layout/Frame.cpp:1805`, `:1808`, `:1837`), `hasActiveAnimationExecutor`, 애니메이션 GIF 타이머(`nextFrameOfAnimatedGIF`). transition 선언만으로 SC 가 생기는 점(`:1837`)은 z 순서에 영향을 주므로 호환이 필요하면 SC 조건만 남긴다.
- **비디오/캔버스/WebGL/iframe 합성**: `punchHole`(`src/core/modules/canvas/Canvas.h:501`), `<video>`·`<canvas>` replaced 페인트, iframe SC 분기(`isIFrameStackingContext`), fullscreen top-layer 흉내.
- **캐시**: box-shadow 마스크 캐시(`boxShadowImageKey`), 그라디언트 래스터 캐시와 512px 축소, 글리프/폴백 캐시, 폰트 부재 캐시 — 결과에 영향 없음(그라디언트 축소는 제품 빌드에서만 화질에 영향).
- **입력**: 히트 테스트 전체, 캐럿, 포커스 관련 페인트.
- **테스트/제품 분기 중 맞춰야 할 것**(무시하면 안 됨): 테스트 빌드 기준의 `snapSizeToPixel` floor(`src/core/layout/LayoutUtil.h:971`), `CAIRO_ANTIALIAS_FAST`(`src/platform/canvas/CanvasCairo.cpp:484`), 큰 글자 `cairo_show_glyphs` 고정, 그라디언트 원 크기 래스터화.

---

## C 부록: 스펙 대비 미지원/편차 한눈에 보기

| 영역 | 원본 동작 |
|---|---|
| SC 생성 | `isolation`, grid item z-index, `contain`, `perspective`, `backdrop-filter` 없음. 넘치는 스크롤 박스는 SC |
| mix-blend-mode | cairo 연산자 교체(그룹 블렌딩 아님), 자손 SC 를 소유하지 않음 |
| filter | CPU, sRGB, 조각(배경 / 내용 / 자식 SC)별 적용 |
| outline | solid 만, 조상 overflow 클립 무시, 요소별 삽입 순서 |
| border | radius 가 있으면 항상 solid, groove/ridge 음영은 top 색 기준 |
| overflow + radius | border box 반경으로 클립 |
| background | repeat 는 repeat/no-repeat 만, blend-mode 없음, 이미지 미로드 레이어에서 나머지 레이어 중단 |
| gradient | repeating-linear/radial 없음, 색 공간 지정 없음, conic 은 픽셀별 계산 |
| text-decoration | underline / line-through 만, solid 만, skip-ink 없음 |
| 텍스트 | 단순 경로는 리가처·커닝 없음, 커닝은 48px 이상에서 kern 테이블만, 폰트 크기 정수 반올림 |
| 폰트 | weight 근접 매칭 없음, stretch/feature/variation 없음, line gap 미사용 |
| 이미지 | PNG/JPEG/GIF/WebP/SVG 만, ICC 무시, alt 텍스트 없음, `pixelated` = GAUSSIAN 필터 |
| 색 | 8bit sRGB, 감마 공간 합성, 광색역 출력 없음 |


---

# 3. starfish-rs와의 차이

비교 대상: `refs/starfish-rs` `8866dd1`(2026-12-22). 이 절에서 `crates/…`, `README.md`, `docs/PARITY.md`로 시작하는 인용은 `refs/starfish-rs` 기준이고, `src/…`, `docs/Spec.md`, `AGENTS.md`는 다른 절과 같이 `refs/starfish-cpp` 기준이다. rs는 전체를 읽지 않았고, 각 모듈의 머리 주석·자료형·의존성과 `docs/PARITY.md`만 확인했다.

## 3.1 `docs/PARITY.md`를 읽을 때 주의할 점

- PARITY의 **“C++” 열은 코드가 아니라 `docs/Spec.md`의 서술**이다(`docs/PARITY.md:3-7`). 기준 커밋도 다르다(`bwikbs/starfish bfb7295`, 2026-12-09. 이 문서의 핀은 `6a578894`, 2026-12-21).
- `Spec.md`는 스스로 “수동 관리 문서이고 구현과 어긋난다”고 밝힌다(`docs/Spec.md:35`). 실제로 핀 커밋의 **코드**와 PARITY의 C++ 열이 다른 곳이 있다:

| PARITY 행 | PARITY의 C++ 열 | 핀 커밋의 코드 | 근거 |
|---|---|---|---|
| E1 인코딩 | UTF-8 only | BOM → HTTP charset → meta prescan → 부모 문서 → ICU 감지, windows-1252 폴백 | A1.2 (`src/core/dom/builder/html/HTMLDocumentBuilder.cpp:633`) |
| H17 문서 모드 | HTML5 only (quirks 없음) | DOCTYPE에서 quirks / limited-quirks를 판정하고 레이아웃이 참조한다 | A1.7 (`src/core/dom/parser/HTMLConstructionSite.cpp:542`), B2.2 (`src/core/layout/FrameBlockBox.cpp:392`). `Spec.md`도 `:181`(미지원)과 `:1788`(quirks 단위 없는 길이)이 서로 모순 |
| S3 `:has()` | partial (no `:has`) | `:has()` 매칭과 패스 단위 캐시가 있다 | A3.4 (`matchesHas`, `src/core/style/StyleSelectorMatching.cpp:1867`) |
| A7 `@counter-style` | no (stub) | 파싱하고 rule set에 모아 조회한다 | A2.2, A4.8 (`src/core/style/Style.cpp:2582`) |
| A8 `@property` | no | 파싱하고 `inherits`를 캐스케이드에 쓴다(`@layer`/`@container`/`@scope`는 실제로 없음) | A2.2, A2.6 |
| C35 multicol | no | `FrameBlockBox::layoutColumns`가 있다(세부 미확인). reftest 목록에는 `vacuous-pass:MULTICOL_UNIMPLEMENTED` 93건이 남아 있어 완성도는 낮다(추정) | B2.6 |
| C45 `round`/`mod`/삼각함수 | yes | `CalcData`의 함수 종류는 calc/min/max/clamp뿐으로 보인다 | A2.7 (`src/core/style/CalcData.h:289`) |
| M1 range 문법 | yes | 미디어 쿼리 파서에서 range 문법 경로를 찾지 못했다(추정) | A4.8 |

따라서 PARITY는 “rs에 무엇이 없는가”의 목록으로는 유효하지만, “C++가 무엇을 하는가”의 근거로는 이 문서의 2절(코드 기준)을 우선한다.

## 3.2 C++가 더 완성된 참고가 되는 영역

| 영역 | starfish-rs 현재 | C++ | 참고 위치 |
|---|---|---|---|
| **HTML 트리 빌더** | 삽입 모드 7개(`Initial`…`AfterBody`). 머리 주석이 “The full mode lattice and the adoption agency are out of scope”라고 명시(`crates/html/src/tree_builder.rs:1-19`, 980줄). `adoption`/`reconstruct`/활성 포매팅 목록에 해당하는 코드가 없다 | 삽입 모드 21개, 입양 알고리즘(outer 8 / inner 3), Noah's Ark, 재구성, foster parenting, template 모드 스택, frameset, 외래 콘텐츠, fragment 파싱(3,359 + 1,127 + 730 + 282줄) | **A1.5–A1.8**. 가장 큰 격차 |
| **HTML 토크나이저** | “pragmatic subset”. 콘텐츠 모델 3종(Data/RawText/RcData) 전환, 문자당 토큰 하나(`crates/html/src/tokenizer.rs:1-5`, `:33-50`, 909줄) | 71개 상태(script data escaped / double-escaped, 속성 값 안의 레거시 문자 참조 규칙, DOCTYPE 16개 상태, CDATA), 문자 버퍼링 | A1.3–A1.4. 단 C++에는 숫자 참조의 windows-1252 재매핑이 없고 rs에는 있다(`tokenizer.rs:455`) |
| **quirks 판정과 사용** | DOCTYPE 판정은 있다(`crates/html/src/tree_builder.rs:99`, `crates/html/src/lib.rs:866` 이하 테스트) | 판정 + 레이아웃의 quirks 분기(body가 뷰포트를 채우는 처리, 퍼센트 높이). 줄 높이 quirk는 C++에도 없다 | A1.7, B2.2, B3.6 |
| **선택자 인자 목록** | `:not()`이 compound 하나만 받는다(PARITY S3) | `:not/:is/:where/:has`가 선택자 목록을 받고 `nth-child(… of S)`를 지원 | A3.2–A3.4 |
| **단축 속성 전개** | `crates/style/src/shorthands.rs` 715줄 | `CSSStyleDeclaration.cpp` 7,234줄에 단축 속성별 수제 파서. `background`·`font`·`border-image`·`mask`·논리 단축 속성 | A2.5 |
| **`var()` 순환·폭주 방어** | `substitute_vars`(PARITY C46). 한도는 확인하지 않음 | Brent 순환 감지, 치환 깊이 256·길이 1MiB 한도, 재파싱 캐시 | A2.6 |
| **계산값 보정** | — (확인하지 않음) | blockification 표, font-size 키워드 표, overflow 축 보정, align-self auto 치환 순서가 한 함수에 모여 있다 | A4.5 (`src/core/style/ComputedStyle.cpp:1063`) |
| **스타일 diff → 후속 작업** | 정적 렌더에는 불필요 | `compareStyle`의 damage 비트 | A4.6 (동적 갱신을 구현할 때만) |
| **레이아웃 수치형** | `f32`(`crates/layout/src/margins.rs:15-19`의 `Strut { positive: f32, negative: f32 }`) | 1/64 고정소수점 `LayoutUnit`, 포화 연산 | B1.3 (`src/core/layout/LayoutUtil.h:136-142`). 검증 언어에서는 정수 고정소수점이 결정적이고 증명하기 쉽다 — 채택을 권한다(단 `LayoutUtil.h`는 BSD 3-Clause + LGPL이므로 코드를 옮기지 말고 규칙만 따른다, 5.2) |
| **마진 병합** | 박스 트리에서 미리 읽는 `leading` 패스 + `Strut`(`crates/layout/src/margins.rs:1-4`, 285줄) | `MarginInfo` + 위치 추정 → 자식 레이아웃 → 어긋나면 재배치. clearance가 있는 self-collapsing 블록을 따로 처리 | B2.3–B2.4 (`src/core/layout/FrameBlockBoxBlockLayout.cpp:30`, `:351`) |
| **preferred width(shrink-to-fit)** | `crates/layout/src/intrinsic.rs` 360줄 | 줄바꿈을 흉내 내는 `PreferredWidthContext`, 프레임 종류별 구현, BFC 단위 캐시 | B1.13 |
| **인라인 세로 정렬** | `crates/layout/src/inline.rs` 4,604줄 | `computeVerticalProperties`의 top/bottom 2패스, inline-block 기준선 규칙, quirks 줄 높이 | B3.6–B3.7 |
| **줄바꿈 기회** | 자체 규칙(`break_opportunities`, `cjk_units`; `crates/layout/src/inline.rs:576`, `:948`). UAX #14 구현이 아니다 | ICU 줄바꿈 반복자를 엔진 판정으로 거른다. 결과적으로 기회는 공백·CJK 사이·break-all·soft hyphen | B3.2. 둘 다 UAX #14 전체는 아니다 — 명세(UAX #14 + CSS Text)를 기준으로 삼을 것 |
| **abspos 제약식** | — (확인하지 않음) | CSS 2.1 §10.3.7 / §10.6.4 분기가 주석과 함께 그대로 있다 | B5.3 (`src/core/layout/FrameBlockBox.cpp:779`, `:928`) |
| **flexbox** | `crates/layout/src/flex.rs` 1,333줄 | 2,303줄. 단계별 구현과 재레이아웃 횟수 | B6 |
| **테이블 열 폭 분배** | `crates/layout/src/table.rs` 1,287줄 | `calCellWidth` 등 auto 레이아웃 분배, 익명 테이블 객체 fixup | B8 |
| **스태킹 컨텍스트** | `crates/paint/src/order.rs` 362줄(Appendix E 순서) | 별도 SC 트리, z-index 그룹, z-index:auto positioned의 “소유하지 않는 SC”, 원자적 페인트(float·inline-block·flex item) | C1 |
| **테두리·그림자 래스터 규칙** | `crates/paint/src/border.rs` 363줄 | 마이터 사다리꼴, radius 겹침 축소, 박스 블러 3회 나인패치, 픽셀 스냅 규칙 | C2.1, C2.4–C2.7 |

## 3.3 rs가 C++를 넘어서는 영역 (C++를 참고해도 얻을 것이 없다)

| 영역 | 근거 |
|---|---|
| CSS 토크나이저 | rs는 CSS Syntax Level 3 토큰의 부분집합(`crates/css/src/tokenizer.rs:1-7`). C++는 JSCSSP 계열 스캐너 + 값의 3단계 재토큰화(A2.1, A2.3) — 구조를 따라가지 말 것 |
| `@layer` / `@scope` / `@container`, `revert-layer` | PARITY A8, C43. C++에는 없다(A4.2, A4.8) |
| 텍스트 셰이핑 | rs는 `rustybuzz`로 항상 셰이핑(`README.md` Status의 Text 항목). C++는 대부분 cmap만 쓰는 단순 경로이고 커닝은 48px 이상에서만(C4.3) |
| grid | rs는 subgrid·masonry·`minmax()`·auto-fill/fit·dense(`README.md` Status). C++는 한 번 도는 단순화 버전(B7) |
| 테이블 collapsed border | rs 지원(`README.md` Status). C++는 충돌 해소 코드가 보이지 않는다(B8, C 부록) |
| writing-mode, shape-outside, anchor positioning, scroll snap | PARITY C11, C39, C40, C16. C++에 없다 |
| 그라디언트·장식 | `repeating-*-gradient`(`README.md` Status), text-decoration의 style/thickness/offset과 overline(`crates/paint/src/decoration.rs:12`) — C++에 없다(C 부록) |
| 폰트 기능 | `font-feature-settings`, `font-variation-settings`(PARITY C23). C++에 없다(C4.1) |

## 3.4 C++의 동작이지만 따라 하면 안 되는 것

C++가 명세와 다르게 동작하는 곳이다. 구현할 때는 명세를 따르고, C++ 기준 PNG와 차이가 나는 이유를 설명할 때만 참고한다. 전체 목록은 A1.9, B9.5, C 부록에 있다. 대표적인 것:

- HTML: integration point가 항상 false, fragment 파싱에서 컨텍스트별 토크나이저 초기 상태를 설정하지 않음, 숫자 문자 참조의 windows-1252 재매핑 없음(A1.9).
- CSS: `url()` 안 문자열 오류가 시트 나머지를 전부 버림(A2.2), 이스케이프 뒤 공백 처리(A2.1), quirks 문서에서도 class/id 대소문자 구분(A3.2), 폼 검증 pseudo-class는 이름만 받고 항상 불일치(A3.2).
- 레이아웃: 탭이 공백 한 칸, 폰트 크기 정수 반올림, flex shrink 결과의 정수 올림, 스크롤바가 폭을 차지하지 않음(B9.5).
- 페인트: 넘치는 스크롤 박스가 z=0 스태킹 컨텍스트로 승격, outline이 요소별 삽입 순서, radius가 있으면 테두리가 항상 solid, `mix-blend-mode`가 그룹 블렌딩이 아님(C 부록).

## 3.5 충돌할 때의 우선순위(권고)

1. 명세(WHATWG / CSS WG) — 동작의 기준. C++ 저장소 자신의 규범도 같다(`AGENTS.md` “Decide behavior from the spec, not from another engine's observable quirks”).
2. C++ 코드(이 문서 2절) — 명세가 구현 재량에 맡긴 부분, 엣지 케이스의 구체적 처리, 반복 한도 같은 방어값.
3. starfish-rs — 직접 포팅 원본. 3.2의 영역에서는 rs의 단순화를 그대로 옮기지 말고 명세 + C++를 본다.
4. 판정은 4절의 WPT 목록으로 한다(같은 핀, 세 엔진 비교 가능).

---

# 4. 테스트 자산

## 4.1 이 체크아웃에 무엇이 있는가

| 위치 | 내용 | 수량(이 체크아웃 기준) | 판정 방식 | JS 필요 |
|---|---|---|---|---|
| `tests/assertion/` | 엔진 자체 테스트. 페이지가 스스로 판정 | 파일 868개(HTML 약 820개). `css/` 311, `dom/` 61, `canvas/` 48 … | `console.assert` + `testEnd()` (`AGENTS.md` Testing 절) | **필요** — `<script>` 없는 HTML은 1개(`iframe/resources/load-waits-inner.html`, 보조 리소스)뿐 |
| `tests/crash/` | 죽지 않으면 통과 | 77개 | 프로세스 생존 | 대부분 필요 |
| `tests/pixel/` | 기대 PNG와 비교하는 골든 이미지 테스트 | **서브모듈, 미초기화(디렉터리 비어 있음)**. 목록상 632개 + SVG 4개 | `<tc>_expected.png`와 `tool/imgdiff` 비교 | 테스트마다 다름(확인 불가) |
| `tests/fixtures/` | 공용 리소스(Ahem 폰트, WPT/WebKit 하네스 사본) | 14개 | — | — |
| `tests/cdp/`, `tests/cli/`, `tests/automation/` | CDP·CLI·자동화 스위트 | 62 / 12 / 10 | Python 드라이버 | 해당 없음 |
| `tool/reftest/cairo/internal*.res` | 위 자체 테스트의 실행 목록 | `internal.res` 1,471줄(활성: `tests/assertion` 713, `tests/pixel` 632, `tests/crash` 66, `#` 60) | — | — |
| `tool/pixel_test/svg.res` | SVG 픽셀 테스트 목록 | 4줄(`tests/pixel/svg/*`) | 골든 PNG | — |
| `tool/wpt/reftest_lists/*.res` | **WPT reftest 목록** | 파일 91개, 26,484줄 중 **활성 13,030** | 테스트와 `<link rel=match/mismatch>` 참조 페이지를 각각 렌더해 비교 | 테스트마다 다름 |
| `tool/wpt/testharness_lists/*.res` | WPT testharness.js 목록 | 파일 137개, 9,609줄 중 활성 4,402 | JS 단언 | 필요 |
| `tool/wpt/crashtest_lists/*.res` | WPT crashtest 목록 | 파일 91개, 1,662줄 중 활성 1,569 | 생존 | — |
| `tool/reftest/cairo/{webkit,blink,gecko}.res` | 벤더 스위트 목록(텍스트 덤프 + reftest 혼합) | 활성 2,572 / 1,694 / 1,319 | `-expected.txt` 또는 `-expected.html` | 다수 필요 |
| `tool/reftest/cairo/khronos_*.res` | WebGL 적합성 | 3,546줄 | JS | 필요 |

테스트 본문이 **서브모듈에 있고 여기서는 초기화되지 않은 것**: `third_party/wpt`(핀 `1c48107720ef32bd1192d19d92ed5f80c9b625d0`), `tests/pixel`(핀 `8934bb23`), `third_party/webkit`·`third_party/blink`·`third_party/gecko`(sparse, `update = none`), `third_party/webgl`. 즉 이 체크아웃에는 **목록(.res)만 있고 WPT·픽셀 테스트 본문과 기대 이미지는 없다**(`.gitmodules`, `git submodule status`의 `-` 접두).

## 4.2 목록(.res) 형식

- 한 줄에 테스트 하나. WPT 목록은 완전한 URL(`http://web-platform.test:8000/css/CSS2/...`), 자체 테스트 목록은 저장소 상대 경로(`tests/assertion/css/float/...`), 벤더 목록은 `http://localhost:1101x/...`.
- `#`으로 시작하는 줄은 **추적 중인 알려진 실패**다(`AGENTS.md` “.res list discipline”). `wpt_annotate.py`가 사유 마커를 붙인다: `# [auto-fail:IMG_MISMATCH] <url>`. reftest 목록의 마커 분포: `auto-fail:IMG_MISMATCH` 11,772 · `auto-fail:TIMEOUT` 819 · `auto-fail:IMG_UNEXPECTED_MATCH` 269 · `vacuous-pass:WRITING_MODE_UNIMPLEMENTED` 228 · `vacuous-pass:MULTICOL_UNIMPLEMENTED` 93 · `vacuous-pass:PROPERTY_UNSUPPORTED` 82 · `auto-fail:TC_CRASH` 48 …
- 따라서 **주석 없는 줄 = “C++ Starfish가 이 핀에서 통과한다”는 기록**이고, 주석 줄은 C++도 실패한다는 뜻이다. 포팅 목표를 잡을 때 그대로 쓸 수 있다.
- `vacuous-pass:*`는 “기능이 없는데 우연히 참조와 같게 그려져 통과” 표시다. 목표 집합에서 빼야 한다.

## 4.3 WPT reftest가 실제로 도는 방식

- 러너: `tool/wpt/scripts/wpt_reftest.py`. `third_party/wpt/MANIFEST.json`에서 참조 URL·관계(`==`/`!=`)·fuzzy 메타데이터를 읽는다(`resolve_references()`, `wpt_reftest.py:182`). **참조 체인은 재귀적으로 풀지 않는다**(`docs/wpt.md` “Reftest limits”).
- 캡처: `./Starfish <url> --hide-window --width=800 --height=600 --screen-shot=<png>`(`wpt_reftest.py:263`의 `_screenshot`, 기본 800×600).
- 비교: `tool/imgdiff/imgdiff`. 기본 비교는 바이트 일치가 아니다 — `imgdiff.cpp`의 `Color::operator==`가 작은 채널 차이를 허용한다. fuzzy 메타데이터가 있으면 `imgdiff --stats`의 정확한 `maxDifference`/`totalPixels`로 wptrunner의 `check_pass()` 규칙을 적용한다(`docs/wpt.md`).
- 폰트 고정: `FONTCONFIG_FILE=tool/wpt/fonts.conf`(DejaVu, Liberation, `~/.fonts`의 Ahem·SamsungOne), `FC_LANG=en`. WPT 러너는 `--regression-test`를 주지 않으므로 페이지가 선언한 웹폰트/시스템 폰트로 그린다(`README.md:688-695`).
- `reftest-wait` 클래스는 테스트 빌드의 `ResourceLoader.cpp`가 처리한다(JS로 클래스를 지우는 테스트는 JS 없이는 끝나지 않는다).

## 4.4 자체 픽셀 테스트가 도는 방식

- 드라이버: `tool/drivers/basics/starfish_pixel_test.py:116` — `./Starfish <tc> --hide-window <font_opt> <width> <height> --screen-shot=<png> --disable-console`.
- 기대 이미지 이름: `<tc 확장자 제거>_expected.png`(`tool/drivers/tests/csswg_test.py:7-20`). 폰트 의존 여부에 따라 `--pixel-test`(Ahem) 또는 `--regression-test`(모든 폰트를 SamsungOne으로 치환, 이미지 동기 로드)를 준다(`starfish_pixel_test.py:21-22`, `README.md:688`).
- `hidpi-*` 이름의 테스트는 DPR 2로 실행(`README.md:651`).
- 기대 PNG는 **C++ Starfish 자신의 출력**이라, 다른 래스터라이저(안티에일리어싱·글리프 렌더링이 다름)와는 픽셀 단위로 일치하지 않는다. 포트의 적합성 판정에는 부적합하고, 회귀 비교용 참고 그림으로만 쓸 수 있다. SamsungOne 폰트에 의존하는 테스트는 5절의 이유로 공개 저장소에서 재현할 수 없다.

## 4.5 JS 없는 정적 HTML+CSS → PNG 렌더러의 적합성 검사로 쓸 수 있는 것

우선순위 순.

1. **`tool/wpt/reftest_lists/css_CSS2.res` — 활성 5,422 / 6,283.** CSS 2.1 테스트 스위트는 대부분 스크립트가 없고 참조 HTML이 있다(추정 — 본문이 없어 이 체크아웃에서 세어 볼 수 없음. WPT 체크아웃에서 `grep -L '<script'`로 걸러야 한다). 블록/인라인/float/마진 병합/positioning/테이블/페인트 순서를 직접 겨냥한다.
2. 같은 디렉터리의 CSS 모듈별 목록(활성/전체): `css_css-text` 900/1,557 · `css_css-flexbox` 675/990 · `html` 534/1,379 · `css_css-backgrounds` 405/716 · `css_css-color` 240/306 · `css_selectors` 202/335 · `css_css-position` 129/239 · `css_css-display` 108/214 · `css_css-tables` 102/164 · `css_css-inline` 52/248 · `css_css-borders` 22/114 · `css_css-cascade` 15/43 · `css_css-box` 2/67. Ahem 폰트를 쓰는 테스트가 많다(4.6).
3. `tool/reftest/cairo/{webkit,blink,gecko}.res` 중 reftest 항목(`-expected.html` 쌍). 목록에 텍스트 테스트와 섞여 있어 본문을 받아 분류해야 한다(`docs/webkit_layouttests.md`의 “Kind” 표).
4. `tests/pixel/css/*`(목록상 535개: grid 108, position2 52, table 46, css-variables 35, border 28, flex 27, background 25 …) — 서브모듈을 받아야 하고, 4.4의 한계가 있다.
5. `tests/assertion/css/*`는 JS 단언이라 정적 렌더러에는 직접 쓸 수 없다. 다만 각 파일이 **C++에서 실제로 고친 엣지 케이스의 최소 재현**이라, 구현자가 “이 경우를 C++는 어떻게 처리하나”를 찾는 색인으로 유용하다(예: `tests/assertion/css/float/float-rtl-line-reflow-order.html`, `tests/assertion/css/flex/negative-margin-item.html`).

starfish-rs는 같은 WPT 핀(`refs/starfish-rs/tools/wpt/fetch.sh`의 `COMMIT=1c48107…`)과 같은 목록 사본(`refs/starfish-rs/tests/wpt/lists/{reftest,testharness,crashtest,testdriver}`)을 이미 쓰고 있으므로, 새 구현도 **같은 핀 + 같은 목록**으로 세 엔진을 나란히 비교할 수 있다. `docs/PARITY.md`의 “Pass” 열이 rs 쪽 통과 수다(예: `ref:css_CSS2` 1,349/2,936).

## 4.6 테스트용 폰트

- `tool/fonts/StarfishAhem.ttf`(2.0 MB, FontForge 2018 빌드, 이름 `StarFishAhem`) — Ahem 변형. `tests/fixtures/resources/{webkit,webkit_original,wpt/fonts}/Ahem.*` — 원본 Ahem(`tests/LICENSE:90` “public domain”).
- `tool/fonts/SamsungOne-300C_v1.0.ttf`, `SamsungOne-600C_v1.0.ttf` — `--regression-test`가 모든 폰트 대신 쓰는 폰트. **재배포 금지 문구가 폰트 안에 있다**(5.5).
- `ninja install_pixel_test_dep`가 이들을 `~/.fonts`에 설치한다(`docs/wpt.md`).

---

# 5. 라이선스 조건

> 이 절은 저장소의 파일을 읽고 정리한 것이며 법률 자문이 아니다. 공개 전에 사내 오픈소스 담당 부서의 확인을 받아야 한다.

## 5.1 Starfish 자체: LGPL-2.1-or-later

- **파일 헤더가 기준이다.** `src/`·`inc/`의 `.cpp/.h/.inc/.hpp` 1,987개 중 1,978개가 “GNU Lesser General Public License … either version 2.1 of the License, or (at your option) any later version” 헤더를 갖는다(표준 헤더 예: `src/core/layout/FrameBox.cpp:1-18`, `Copyright (c) 2016-present Samsung Electronics Co., Ltd`). LGPL 문구가 없는 9개는 `src/streamline_annotate.h`, `inc/PlatformIntegrationData.h`, `src/platform/canvas/CairoRecording.h`, `src/platform/canvas/font/hb-icu/HarfBuzzICU.{h,cpp}`, `src/platform/multimedia/{AudioContainerReader,MP3MemoryDemuxer}.h`, `src/platform/network/http/WindowsSystemProxy.{h,cpp}`다.
- 패키징 선언: `packaging/lightweight-web-engine.spec:24` — `License: LGPL-2.1+ and BSD-2-Clause and BSD-3-Clause and BSL-1.0 and MIT and ISC and Zlib and BOEHM-GC and ICU`. 루트의 `LICENSE.LGPL-2.1+`, `LICENSE.BSD-2-Clause`, `LICENSE.BSD-3-Clause`, `LICENSE.BSL-1.0`, `LICENSE.MIT`, `LICENSE.ISC`, `LICENSE.Zlib`, `LICENSE.BOEHM-GC`, `LICENSE.ICU`, `LICENSE.Apache-2.0`가 그 본문이다(단일 `LICENSE` 파일은 없다).
- `LICENSE.Apache-2.0`은 엔진이 아니라 **도구 스크립트**용이다: `tool/runner/*.py`, `tool/wpt/scripts/*.py`, `tool/repo_paths.py` 등이 Apache-2.0 헤더를 갖는다.
- 루트 `COPYRIGHT`는 한 줄이다: `Copyright (c) 2021 Samsung Inner Source, Lightweight Web Engine. All Rights Reserved.` — LGPL 헤더와 어조가 다르다. 원격은 `https://github.com/Samsung/starfish`이고, 이 커밋(6a578894)이 외부에 공개된 상태인지는 **이 작업에서 확인하지 않았다**. 공개 저장소에 파생물을 올리기 전에 확인이 필요하다.
- `README.md`에는 라이선스 절이 없다(`grep -i licen README.md`는 FFmpeg 배포 관련 두 줄뿐).

## 5.2 엔진 소스 안의 제3자 유래 코드(파일 헤더로 확인)

구현자가 가장 베끼고 싶어질 부분이 바로 여기다.

| 영역 | 파일 | 헤더에 적힌 권리자 / 라이선스 |
|---|---|---|
| HTML 파서 전체 | `src/core/dom/parser/` 중 `HTMLTokenizer.*`, `HTMLTreeBuilder.*`, `HTMLConstructionSite.*`, `HTMLElementStack.*`, `HTMLFormattingElementList.*`, `HTMLEntity{Parser,Search,Table}.*`, `HTMLEntityNames.inc`, `HTMLToken.h`, `AtomicHTMLToken.h`, `HTMLStackItem.*`, `HTMLInputStream.h`, `InputStreamPreprocessor.h`, `MarkupTokenizerInlines.h`, `HTMLParserIdioms.*`, `HTMLElementLookupTrie.*`, `HTMLParser.cpp` (29개) | Apple(2008) / Torch Mobile(2009) / Google(2010) **BSD 2-Clause** + Samsung **LGPL-2.1+** 이중 헤더(`src/core/dom/parser/HTMLTokenizer.cpp:2-40`, `HTMLTreeBuilder.cpp:2-39`). WebKit/Blink HTML 파서에서 온 코드다. `HTMLParser.h`와 `PreloadScanner.{h,cpp}`만 Samsung LGPL 단독 |
| 스타일 해석 | `src/core/style/Style.cpp`, `Style.h`, `StyleSelectorMatching.cpp`, `StylePropertyApplier.cpp`, `CSSStyleValueParser.cpp`, `CSSStyleValuePair.cpp` | Lars Knoll(1999-2003) / Apple / Google / David Smith + Samsung — **LGPL**(“GNU Library General Public License … version 2.1 … or any later”) — WebKit `StyleResolver` 계보(`src/core/style/Style.cpp:2-22`) |
| CSS 파서 | `src/core/style/CSSParser.cpp` | Samsung / Lars Knoll / Apple LGPL(`:1-21`) **+ Mozilla `MPL 1.1/GPL 2.0/LGPL 2.1` 삼중 라이선스 블록**(`:22-62`, Netscape 원저작, 기여자 명단 포함) |
| 조상 필터 | `src/core/style/AncestorSelectorFilter.cpp`, `src/core/util/BloomFilter.h` | WebKit 계보 LGPL / Apple BSD 2-Clause(`BloomFilter.h:2-24`) + Samsung LGPL |
| 미디어 쿼리 | `src/core/style/MediaQuery*.{h,cpp}`, `MediaList.*`, `MediaQuerySet.*` | Nokia / Apple BSD 2-Clause + Samsung LGPL(`MediaQuery.cpp:22-37`) |
| 단위·그라디언트 | `src/core/style/Unit.h`, `GradientData.cpp`, `FontFaceSrcData.cpp`, `CSSRule.h` | Apple / Nokia / Google BSD 2-Clause + Samsung LGPL |
| 레이아웃 수치형 | `src/core/layout/LayoutUtil.h` (`LayoutUnit`, 1/64 고정소수점) | Google(2012) **BSD 3-Clause** + Samsung LGPL(`:2-41`) |
| 문자열·기반 | `src/core/util/String.{h,cpp}`, `RefCounted.h`, `RefPtr.h`, `LineBreakerIteratorPool.cpp`, `src/StarfishBase.h` | Apple / Google / Torch Mobile BSD·LGPL + Samsung LGPL |
| 경로·캔버스 | `src/platform/canvas/PathCairo.cpp`, `src/core/dom/canvas/CanvasPath.cpp`, `src/core/modules/canvas/ShadowBlur.cpp`, `src/core/modules/canvas/filter/Filter*.cpp` | Apple / Rob Buis / Torch Mobile / Igalia / RIM — BSD 2-Clause 또는 LGPL + Samsung LGPL |
| HarfBuzz-ICU 연결 | `src/platform/canvas/font/hb-icu/HarfBuzzICU.{h,cpp}` | Red Hat / Keith Stribley / Google — HarfBuzz의 “Old MIT” 문구(LGPL 헤더 없음) |

나머지 대부분(`src/core/layout/*` — 블록·인라인·flex·grid·table·StackingContext, `src/platform/canvas/CanvasCairo.cpp`, `FontImplCairo.cpp` 등)은 Samsung 단독 LGPL-2.1+ 헤더다.

`src/core/style/UserAgentStyleSheet.css`에는 헤더가 없다(C 문자열 리터럴 나열). 별도 표시가 없으므로 저장소 라이선스(LGPL-2.1+)를 따른다고 보아야 한다(추정).

## 5.3 `third_party/`

- 트리에 실제로 들어 있는 것은 **`third_party/robin_map`**(MIT, `third_party/robin_map/LICENSE`, © 2017 Thibaut Goetghebuer-Planchon)뿐이다. `third_party/windows/`는 하위에 `ffmpeg` 서브모듈 자리만 있다.
- 그 외 전부(`escargot`, `wpt`, `webkit`, `blink`, `gecko`, `webgl`, `libpng`, `libjpeg-turbo`, `giflib`, `libwebp`, `openssl`, `libwebsockets`, `skia_matrix`, `clipper`, `earcut.hpp`, `rapidxml`, `MP4Parse`, `webm`, `libtuv`, `nanomsg*`, `httplib`, `googletest`, `webrtc`, `deviceapi`)는 **서브모듈이고 이 체크아웃에서는 비어 있다**(`.gitmodules`). 각자의 라이선스는 해당 저장소에서 확인해야 한다. 루트 `LICENSE.*` 목록(BOEHM-GC, ICU, ISC(Mapbox earcut), Zlib, BSL-1.0 …)이 이들에 대응한다(대응 관계는 추정).
- `binding_generator/`, `tool/gyp`도 서브모듈(비어 있음).

## 5.4 테스트 데이터

- `tests/LICENSE`가 기준이다. “Most of tests/ is written for Starfish”(→ 저장소 라이선스), 예외로 열거된 것: web-platform-tests 유래 파일(**BSD 3-Clause**; `assertion/css/masking/support/`, `assertion/resize-observer/`, `fixtures/resources/wpt/` 등), Chromium web tests 변형(BSD 3-Clause), W3C DOM Test Suite(**W3C Software License**), WHATWG HTML 표준 발췌(**CC BY 4.0**), `crash/chart.js`(MIT), `assertion/fe-framework-test/`(React/Vue/Angular 프로덕션 번들 — 각 라이브러리 라이선스), Ahem 폰트(public domain / WPT 사본은 CC0 1.0, `tests/LICENSE:90-99`).
- `tests/cdp/LICENSE`: `tests/cdp/protocol/`은 Chromium에서 수정 없이 가져온 BSD 3-Clause.
- `tests/pixel`(서브모듈)은 자체 `LICENSE`가 있다고 `tests/LICENSE:6`이 말한다 — 여기서는 확인 불가.
- WPT 본문(`third_party/wpt`)은 BSD 3-Clause(추정 — 서브모듈 미초기화, `tests/LICENSE:9`의 표기 기준). **목록 파일(`tool/wpt/*_lists/*.res`)은 Starfish 저장소의 일부**로, 별도 헤더가 없으니 저장소 라이선스를 따른다고 본다(추정). 내용은 URL 나열이라 저작물성은 낮지만, 그대로 복사한다면 출처를 적는 편이 안전하다.

## 5.5 폰트

- `tool/fonts/SamsungOne-300C_v1.0.ttf`, `SamsungOne-600C_v1.0.ttf`: 폰트 name 테이블에 `Copyright 2015 Samsung Electronics Co., Ltd. All Rights Reserved.` 및 **“All rights of this font software are reserved by Samsung Electronics Co.,LTD. Any unauthorized use or distribution is expressly prohibited.”** 가 들어 있다. **공개 저장소에 복사하면 안 된다.**
- `tool/fonts/StarfishAhem.ttf`: name 테이블은 `StarFishAhem` / `FontForge 2.0 : StarFishAhem : 4-1-2018`뿐이고 라이선스 문자열이 없다. Ahem(public domain) 변형으로 보이지만(추정) 명시 근거가 없으므로, 필요하면 **WPT의 `fonts/Ahem.ttf`(CC0)** 를 쓰는 편이 낫다.

## 5.6 “번역”과 “참고”의 차이

### (가) 이 저장소의 코드를 다른 언어로 **번역**해 공개 GitHub 저장소에 올리는 경우

다른 프로그래밍 언어로 옮긴 것도 LGPL이 말하는 “work based on the Library”(번역 = 2차적 저작물)다. 필요한 것:

1. **번역된 파일은 LGPL-2.1-or-later로 배포**한다(LGPL-2.1 §2). “or any later version” 덕분에 LGPL-3.0-or-later를 고를 수도 있고, §3에 따라 GPL-2.0-or-later로 바꿀 수도 있지만(되돌릴 수 없음), MIT/Apache-2.0 같은 허용 라이선스로는 **바꿀 수 없다**.
2. **원 저작권 고지와 보증 부인 문구를 유지**한다(§1): `Copyright (c) 2016-present Samsung Electronics Co., Ltd`와 LGPL 헤더 전문을 번역본 파일 머리에 그대로 둔다.
3. **변경 사실과 날짜를 눈에 띄게 적는다**(§2(b)): “이 파일은 Starfish `<경로>`(커밋 6a578894)를 Rattle로 번역·수정한 것, YYYY-MM-DD” 식.
4. **LGPL-2.1 본문 사본을 저장소에 포함**한다(§1) — `LICENSE.LGPL-2.1+`.
5. **작업물 전체가 이 라이선스로 제공되어야 한다**(§2(c)). 번역 코드와 한 라이브러리로 묶여 배포되는 부분은 사실상 LGPL 조건을 따른다. 번역과 무관하게 독립적으로 쓴 부분을 별개 작업물로 분리 배포할 때만 다른 라이선스를 유지할 수 있다(§2 말미).
6. **5.2의 제3자 헤더도 함께 유지**한다. HTML 파서를 번역하면 Apple/Google/Torch Mobile의 BSD 2-Clause 고지·조건·부인 문구(소스 재배포 조건 1), `LayoutUtil.h`를 옮기면 Google BSD 3-Clause, `CSSParser.cpp`를 옮기면 MPL 1.1/GPL 2.0/LGPL 2.1 삼중 블록(LGPL 선택 사실을 적고 고지 유지), `HarfBuzzICU`는 HarfBuzz 고지.
7. 바이너리로 배포하면 LGPL §6(이용자가 라이브러리를 수정해 다시 링크할 수 있게 할 의무)이 따라온다. 정적 링크가 기본인 언어에서는 오브젝트/소스 제공 방식을 정해야 한다.
8. 5.1의 “Inner Source … All Rights Reserved” 표기와 공개 여부를 먼저 확인한다. 비공개 상태의 소스를 번역해 공개하면 라이선스 이전에 **사내 정보 공개** 문제가 된다.

### (나) 동작을 확인하려고 **읽기만** 하는 경우

- 저작권은 표현을 보호하고 알고리즘·동작·사실은 보호하지 않는다. C++를 읽어 “마진 병합에서 clearance가 있으면 어떻게 되는가”를 알아내고 **명세를 기준으로 새로 작성**하면 LGPL 의무는 생기지 않는다.
- 다만 다음은 “참고”가 아니라 번역으로 보일 수 있으니 피한다: 함수 단위로 구조·분기 순서·변수 이름을 그대로 옮기기, 주석 문장 옮기기, **표와 데이터 통째 복사**(`UserAgentStyleSheet.css`, `HTMLEntityNames.inc`, `NamedColors.cpp`, `CSSStyleLookupTrie.cpp` 등). 이런 데이터는 원 출처(WHATWG `entities.json`, CSS Color 명세의 named color 표, HTML 명세의 Rendering 절)에서 직접 가져온다.
- 구현 기록(커밋 메시지·코드 주석)에 “Starfish C++의 X 함수를 옮김”이라고 쓰면 번역임을 스스로 인정하는 것이다. 참고만 했다면 “동작 확인: starfish-cpp `<파일:줄>`” 정도로 쓴다.
- **이 문서 자체**는 코드 주석을 짧게 인용한다. 공개 저장소에 둘 때는 “인용된 주석·식별자는 LGPL-2.1+인 Starfish에서 왔다”는 한 줄을 문서 머리에 유지한다(이 문서 머리말에 넣어 두었다).

## 5.7 starfish-rs와 Rattle, 그리고 새 저장소의 라이선스

| 대상 | 라이선스 | 근거 |
|---|---|---|
| starfish-rs | **MIT**, `Copyright (c) 2026 bwikbs` | `refs/starfish-rs/LICENSE`, `refs/starfish-rs/Cargo.toml:22` (`license = "MIT"`, 각 crate는 `license.workspace = true`). `third_party/boa_*`는 Boa 사본(각자의 라이선스, 이 작업에서 확인 안 함) |
| Rattle | **Apache-2.0**, `Copyright 2026 Anthropic PBC` | `refs/rattle/LICENSE`, `refs/rattle/NOTICE`. 포팅된 제3자 코드는 `third_party` 폴더에 각자의 라이선스로 있다고 NOTICE가 밝힌다 |
| Starfish C++ | LGPL-2.1-or-later(+ 5.2의 BSD/MPL 삼중/MIT 부분) | 5.1, 5.2 |

결론:

- **직접 포팅 원본이 starfish-rs(MIT)이고 C++는 동작 참고만 하는 현재 계획**이라면: starfish-rs의 MIT 고지(저작권 줄 + 허가 문구)를 유지하는 것이 유일한 의무다. 새 저장소는 **MIT**(starfish-rs와 동일) 또는 **`MIT OR Apache-2.0`** 로 두면 세 쪽 모두와 맞는다. Apache-2.0 단독으로 하더라도 starfish-rs 유래 부분의 MIT 고지는 `NOTICE`/`LICENSE-MIT`로 남겨야 한다. Rattle 표준 라이브러리(Apache-2.0)와 링크하는 것은 MIT·Apache 어느 쪽과도 문제없다. Rattle의 `third_party` 코드를 복사해 넣는다면 그 NOTICE도 따라와야 한다.
- **C++ 코드를 한 파일이라도 번역해 넣는다면**: 그 파일은 LGPL-2.1-or-later여야 하고(5.6 가), 엔진이 하나의 라이브러리로 배포되는 한 저장소 전체를 **LGPL-2.1-or-later**로 두는 것이 안전하다. MIT 부분은 LGPL 작업물에 흡수될 수 있다. Apache-2.0 코드와의 결합은 (L)GPL **2.x 전용**과는 호환되지 않는다는 것이 FSF의 입장이므로, “or later”를 써서 **LGPL-3.0-or-later로 결합물을 배포**하는 형태가 된다. MIT 저장소 안에 LGPL 파일을 섞어 두고 전체를 MIT라고 표기하는 것은 안 된다.
- 주의: starfish-rs가 스스로 “from-scratch reimplementation”이라고 밝히고 있으나(`refs/starfish-rs/README.md:3`), 그 안에 C++에서 옮긴 표현(예: UA 스타일시트 문자열)이 있는지는 **이 작업에서 감사하지 않았다**. 있다면 MIT 표기만으로는 부족하고 그 문제가 새 저장소로 이어진다.

## 5.8 공개 저장소에 복사하면 안 되는 것

| 대상 | 이유 |
|---|---|
| `tool/fonts/SamsungOne-*.ttf` | 재배포 금지 문구(5.5) |
| `.github/gbs-configuration/sr/*.conf` | 빌드 저장소 설정. 이 프로젝트와 무관하므로 복사하지 않는다 |
| `.github/workflows/*`, `build/android/apk*/` | 사설 IP 대역 주소가 `.github/workflows` 2개 파일과 `build/android/apk`, `apk_root`의 설정 3개 파일에서 검색된다. 자체 호스팅 러너 라벨 등 사내 인프라 참조도 있다. 새 구현에 필요도 없다 |
| `COPYRIGHT` | “Samsung Inner Source … All Rights Reserved” — 새 저장소의 권리 표기로 쓰면 안 된다 |
| `src/**` 코드·주석·표, `src/core/style/UserAgentStyleSheet.css`, `src/core/dom/parser/HTMLEntityNames.inc` | LGPL(일부 BSD/MPL). 복사하면 5.6 (가)의 의무가 전부 따라온다 |
| `tests/assertion/fe-framework-test/` | 제3자 프레임워크 번들 |
| `tests/assertion/media/resources/*.mp4/.webm`, `tests/crash/*.gif` 등 미디어 | 출처별 라이선스 확인 필요(`tests/LICENSE`) — 정적 렌더러에는 필요 없다 |
| `tests/pixel`의 기대 PNG | SamsungOne으로 그린 그림이 섞여 있다(추정). 자체 `LICENSE` 확인 전에는 복사하지 않는다 |
| `tool/fonts/StarfishAhem.ttf` | 라이선스 표기 없음. WPT의 Ahem(CC0)으로 대체 |

복사해도 되는 것(출처 표기 조건): WPT 테스트 본문(BSD 3-Clause — 저작권 고지 유지), WPT Ahem(CC0), `third_party/robin_map`(MIT — 필요할 일은 없다).

---

# 검증 범위와 한계

- **읽기만 했다.** 빌드·실행·테스트는 하지 않았다(다른 무거운 작업이 돌고 있어 금지). 서브모듈은 초기화하지 않았으므로 `third_party/*`, `tests/pixel`, `binding_generator`의 내용은 보지 못했다.
- **인용 대조**: 2A·2B·2C의 전체 경로 인용(각 167 / 259 / 317건)이 실제 파일의 존재하는 줄을 가리키는지 스크립트로 확인했다(없는 파일·범위를 벗어난 줄 0건). 인용된 줄 근처에 본문의 식별자가 나오는지도 기계적으로 대조했고, 어긋나 보이는 것(각 17 / 30 / 31건)은 대부분 관련 정의 줄을 가리키는 정상 인용이었다. 축약 인용(`:줄`만 적은 것)은 전수 대조하지 않았다. 따라서 줄 번호가 몇 줄 어긋난 곳이 남아 있을 수 있다 — 함수 이름으로 다시 찾으면 된다.
- **직접 재확인한 핵심 사실**: 삽입 모드 21개와 in-select 모드 부재(`src/core/dom/parser/HTMLTreeBuilder.h:164`), 입양 알고리즘 한도 8/3(`src/core/dom/parser/HTMLTreeBuilder.cpp:1924-1925`), `position != static`이 SC를 만든다는 것(`src/core/layout/Frame.cpp:1800`), 폰트 크기 정수 반올림(`src/platform/canvas/font/FontImplCairo.h:123`), 캐스케이드의 normal→important 2회 루프(`src/core/style/StyleSelectorMatching.cpp:1250`), 커닝 48px 임계값(`src/platform/canvas/font/FontImplCairo.h:38`), `CAIRO_ANTIALIAS_FAST/GOOD` 분기(`src/platform/canvas/CanvasCairo.cpp:484-486`), `LayoutUnit` 분모 64(`src/core/layout/LayoutUtil.h:136`), 헤드리스의 페인트 생략(`src/core/page/WebView.cpp:1928`).
- **읽지 않고 넘어간 큰 덩어리**: `compareStyle` 본문(약 1,700줄 중 앞부분만), `applyProperty`의 속성별 케이스 대부분, `resolveBidi` 뒷부분과 `mergeInlineTextBoxes`, multicol(`layoutColumns`) 세부, sticky 오프셋 계산, `compositeStackingContext`·`CompositorGL` 내부, SVG 레이아웃·필터 프리미티브, 폼 컨트롤 페인트 세부, grid·table 절의 줄 번호 전수 확인(약 20곳 표본만).
- **“없다”의 근거가 grep 부재뿐인 것**: 미디어 쿼리 range 문법, `font` 단축 속성의 시스템 폰트 키워드, `@import`의 `layer()`/`supports()`, border-collapse 충돌 해소, 합성 기울임(oblique), border-image `space`, flex 고유 폭의 gap. 이 기능에 의존하기 전에 원본을 한 번 더 확인할 것.
- starfish-rs는 모듈 머리 주석·의존성·PARITY만 확인했다. 3절의 rs 쪽 “확인하지 않음” 칸은 실제로 읽지 않았다는 뜻이다.
- 5절은 법률 자문이 아니다. 특히 5.1의 저장소 공개 여부와 5.7의 starfish-rs 유래 감사는 하지 않았다.
