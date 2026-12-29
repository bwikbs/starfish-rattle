# M3 계획

페이지가 부르는 파일을 읽는다: 링크된 스타일시트, `@import`, `data:`, 인코딩, 평문 HTTP. 시작점은 `ef17274`(M2B의 끝), 레퍼런스는 starfish-rs의 `a905b2d`(Epic 3의 끝)와 `8866dd1`(오늘)이고, 둘이 Chrome과 다르면 Chrome을 따른다.

- **(측정)** 은 2026-12-29에 이 PC에서 돌려 본 것이다. Chrome은 159.0.8154.112 headless와 루프백 서버, 페이지의 수는 M2B 1.1절의 385쪽(기사 124, 문서 186, 작업 75)을 글로 훑은 것이다(그리지 않았다). **(추정)** 은 추정이다. 표시가 없는 것은 결정이다.
- 진행 규칙, 방언, 완료 기준은 PLAN.md 2.3절, 4.1절, 7절 그대로다.

## 1. 범위

### 1.1 무엇이 페이지에 있는가 (측정)

| 있는 것 | 쪽수 | 패키지 |
|---|---:|---|
| 이 PC에 있는 시트를 `<link>`로 부름 | 124 (문서 99, 작업 25) | LINK |
| 화면용이 아닌 `media`가 붙은 `<link>`(거의 `print`) | 37 | LINK |
| 로컬 시트 안의 로컬 `@import`(깊이 2까지) | 21 (문서) | IMPORT |
| `data:`의 PNG나 JPEG를 `<img>`에 | 많아야 11 | URL |
| `<base href>` | 6 | URL |
| `<meta charset>`이 1,024바이트 뒤에 있음 | 18 | CHARSET |
| UTF-8이 아님(모두 `iso-8859-1`이라고 적힘) | 3 | CHARSET |
| 첫 1,024바이트에 인코딩이 없고 ASCII가 아님(모두 옳은 UTF-8. 위의 18쪽과 겹친다) | 34 | CHARSET |
| `http:`로 시작하는 시트 / 이미지 | 25 / 37 | HTTP |
| `https:`로 시작하는 시트 / 이미지 | 49 / 64 | 뺌(TLS) |

한 페이지의 최대: 시트와 이미지 145개, 시트 24개, 로컬 시트의 합 1.4 MB, HTML 4.4 MB. EUC-KR 같은 다른 인코딩으로 된 페이지는 0쪽이다(`gb2312`라고 적은 한 쪽도 실제로는 UTF-8이다).

### 1.2 넣는 것

1. `<link rel=stylesheet>`: `media`, `alternate`, `disabled`, `type`, 문서 순서. `@import`.
2. URL: 파싱, 상대 해석, 퍼센트, 파일 경로, `<base href>`.
3. `data:`와 base64(시트와 이미지).
4. 인코딩: BOM, `Content-Type`, `<meta>`, `@charset`. 아는 것은 UTF-8, windows-1252, UTF-16.
5. 평문 HTTP/1.1 GET: 리다이렉트, `Content-Length`, chunked. CLI가 `http://…`와 `file://…`를 받는다.

### 1.3 넣지 않는 것과 이유

- **TLS, 쿠키, 디스크 캐시, JS, 인증, 프록시.** 과제의 범위 밖이다. `https:`는 실패로 다룬다.
- **메모리 캐시, 연결 재사용, 병렬 요청.** 이미지는 지금도 URL마다 한 번만 읽는다. 가장 많은 페이지가 145개라 순서대로 받아도 된다. 느린 페이지가 측정되면 그때 넣는다.
- **gzip.** 요청에 `Accept-Encoding: identity`를 적는다. 그래도 압축해 보내면 실패다.
- **EUC-KR, Shift_JIS, GBK.** 쓰는 페이지가 0쪽이고 표가 크다(EUC-KR 하나에 약 17,000자. Rattle에서 그만한 상수 표는 재지 않았다). 결정 4.
- `@import`의 `supports()`와 `layer`: 엔진이 `@supports`와 `@layer` 블록을 건너뛰므로 같은 규칙으로 건너뛴다. `url()` 배경과 `@font-face`는 M2B 2.2절대로 뺀다.

### 1.4 알면서 두는 차이

- 시트의 `title`로 고르는 묶음(Chrome은 첫 `title`의 것만 쓴다, 측정)은 보지 않는다. 385쪽에 0쪽이다.
- `alternate`는 대소문자를 가리지 않는다. Chrome은 `title`이 없으면 소문자로 적은 것만 알아본다: `rel="ALTERNATE stylesheet"`를 적용한다(측정). `title`이 있으면 우리와 같다.
- 이름이 `.css`인 심볼릭 링크는 가리키는 파일의 이름을 보지 않는다. Chrome은 그 이름도 `.css`여야 한다(측정).
- `type`의 앞뒤에서 `&nbsp;`도 지운다. `<math>` 안의 `<link>`도 쓴다(MathML을 HTML로 읽는 지금의 한계). `<noscript>` 안의 것은 스크립트를 끈 Chrome처럼 쓴다. 모두 측정.
- quirks 문서는 같은 서버의 `text/plain` 시트도, `data:`라면 어떤 형식의 시트도 받는다(측정). 우리는 언제나 `text/css`나 빈 `Content-Type`만, `data:`는 `text/css`만 받는다. `application/x-unknown-content-type`은 Chrome이 표준 문서에서도 받는다(측정).
- `<math>` 안의 `<base>`도 쓴다(위의 `<link>`와 같은 까닭, 측정).
- `image/svg+xml`이라고 적은 `data:`의 PNG를 그린다. Chrome은 그리지 않는다(측정).
- 첫 `IDAT`에서 끊긴 PNG는 Chrome에서는 크기가 있고(측정) 우리에게는 없다. 디코더의 차이다.
- `<base>`의 주소가 12,288자보다 길면 거기서는 아무것도 읽지 않는다. 그런 경로의 파일은 없다.
- 한 페이지의 요청 5,000개와 규칙 50만 개의 한도(2.2절).
- 표를 고쳐 세우며 요소가 `<base>` 앞으로 옮겨지면 페이지의 URL에서 시작한다: `<table><tr><td>x<base href=sub/><ul><li><tr></ul><img src=0.png>`. Chrome은 `sub/`에서 읽는다. 그 자리의 `<link>`도 같다(측정).
- `data:` 안의 줄바꿈은 남긴다. Chrome은 스킴 안에 줄바꿈이 있거나(`da\nta:`) `data:` 앞에 공백이나 제어 문자가 있으면 지운다. HTML 속성은 앞의 공백을 먼저 지우므로 공백은 `@import ' data:…'`에서만 그렇다(측정).
- 명령줄에서 `file:`이나 `http:`, `https:`로 시작하는 상대 파일 이름은 이제 주소로 읽는다. 앞에 `./`를 붙이면 파일이다. 지워진 작업 폴더에서 상대 경로로 부른 페이지는 오류다(M3 전에는 그렸다).
- `integrity`를 확인하지 않는다. Chrome은 맞지 않는 시트를 버린다(측정).
- `rel`에 `manifest`가 함께 있거나 `xalternate`처럼 `alternate`가 들어 있기만 한 낱말이 있으면 Chrome은 쓰지 않는다(측정). 우리는 쓴다.
- `/sys`의 파일은 스스로 일반 파일이고 비지 않았다고 하므로 읽는다. `/proc`의 파일은 비었다고 해서 읽지 않는다.
- `<style>`의 `type`을 보지 않는다. Chrome은 `type="text/less"`를 쓰지 않는다(측정).
- `layer`나 `supports()`가 붙은 `@import`는 버린다(1.3절). 다만 `supports(…), screen`처럼 쉼표 뒤가 참이면 읽는다. Chrome은 조건이 거짓이면 읽지 않는다(측정). 385쪽에 `@layer`와 `supports()`는 0쪽이다.
- 아는 at-rule이 잘못 적힌 것(`@keyframes {}`, `@page :foo {}`, `@layer 1 {}`, `@namespace a;`)도 뒤의 `@import`를 막는다. Chrome은 그런 규칙을 없는 것으로 본다(측정).
- `&{}` 뒤의 `@import`를 읽는다. Chrome에서는 `&`가 옳은 셀렉터라 `@import`가 끝난다(측정).
- `@import 'a;b.css'`를 읽는다. Chrome은 읽지 않는다. 같은 이름의 `<link>`도 그렇다(측정).
- 질의 안의 `calc()`를 모른다: Chrome은 `(width:calc(400px*2))`가 붙은 `@import`를 읽고(측정) 우리는 읽지 않는다.
- `@import`가 32보다 깊으면 읽지 않는다. Chrome은 39도 읽는다(측정).
- 인코딩을 적지 않은 시트는 언제나 UTF-8로 읽는다. Chrome은 부른 문서나 시트의 인코딩, 또는 `<link charset>`의 것을 쓴다. 그래서 UTF-16 문서가 부른 ASCII 시트는 Chrome에서 아무 규칙도 걸리지 않고, 우리에게는 걸린다(측정).
- **모르는 인코딩의 이름은 없는 것으로 본다**(EUC-KR, Shift_JIS, GBK, Big5, `windows-1251`, `iso-8859-15` …). 바이트가 옳은 UTF-8이면 바르게 보이고, 아니면 windows-1252로 읽어 `한국어`가 `ÇÑ±¹¾î`로 보인다. 전에는 오류로 끝났다. 아무것도 뜻하지 않는 이름(`bogus`)은 Chrome도 없는 것으로 보지만, 그다음에 바이트를 보고 짐작해 EUC-KR을 바르게 읽는다(측정).
- Chrome은 인코딩을 적지 않은 로컬 파일을 바이트로 짐작한다. 우리는 전체가 옳은 UTF-8인지만 본다. **UTF-8 파일에 깨진 바이트가 하나라도 있고 인코딩을 적지 않았으면 전체를 windows-1252로 읽는다.** Chrome은 UTF-8로 짐작한다(측정). 385쪽에는 0쪽이다.
- `<?xml … encoding="…"?>`을 보지 않는다. Chrome은 BOM과 `<meta>` 다음으로 본다(측정). 385쪽에 `<?xml`이 8쪽 있고 모두 옳은 UTF-8이다. BOM이 없는 UTF-16은 두 쪽 모두 windows-1252로 읽는데, `<?xml`로 시작하면 Chrome은 UTF-16인 것을 안다(측정).
- `<meta>`의 속성 안의 문자 참조(`charset=&#117;tf-8`)를 풀지 않고, `<!--<script>`가 든 스크립트가 끝나는 곳을 첫 `</script`로 본다. Chrome과 다르다(측정).
- UTF-16 문서의 끝에서 짝 없이 끊긴 대리 문자는 명세대로 U+FFFD다. Chrome은 버린다(측정).
- `x-user-defined`는 `<meta>`에서만 안다(windows-1252). `Content-Type`과 `@charset`에서는 모르는 이름이다.
- **글이 아닌 파일을 페이지로 주면 글로 그린다.** 전에는 UTF-8이 아니라는 오류였다. Chrome은 이름이 `.html`이면 똑같이 windows-1252의 글로 그리고, 다른 이름이면 이미지로 보이거나 내려받는다(글꼴, PNG, 실행 파일로 측정). 우리는 이름을 보지 않는다.
- `data:`의 매개변수가 잘못 적혔으면(`;charset=a b`, `;charset="a`, `;charset==a`, `;charset=""`) Chrome은 시트를 읽지 않고(측정) 우리는 읽는다. `;charset= latin1`과 `;charset=" latin1 "`의 이름을 Chrome은 HTTP에서는 쓰고 `data:`에서는 쓰지 않는다(측정). 우리는 둘 다 쓴다.
- 쉼표로 잇거나 두 번 적은 `Content-Type`은 HTTP에서는 Chrome처럼 마지막 값을 쓰고, 같은 형식이 거듭되면 앞의 `charset`을 남긴다. 다만 뒤의 값에 다른 매개변수가 있으면 남기지 않는다. `data:`에서는 첫 값만 본다.
- `content`에서 이름 바로 뒤에 NUL이 있으면(`charset=latin1\0`) Chrome은 모르는 이름으로 보고(측정) 우리는 안다.
- 호스트는 ASCII 이름과 점 찍은 네 수만. 국제화 도메인, IPv6 글자 주소, `127.1` 같은 줄임, `user:pass@`는 실패다.
- `file:`의 호스트는 비었거나 `localhost`일 때만. Chrome은 `file://127.0.0.1/…`도 읽는다(측정).
- `file://?a`에서 Chrome은 경로를 비워 두고 우리는 `/`로 본다. `data:` 뒤의 `/`나 `//`는 정리하지 않는다(내용은 같다). 둘 다 `new URL()`과의 비교에서 나왔다(8.3절).
- 본문이 `Content-Length`보다 짧거나 chunked가 끝나지 않은 문서는 실패다. Chrome은 온 만큼 보이고 읽기를 끝내지 않는다(측정). 시트와 이미지는 Chrome도 버린다(측정).
- **서버가 적은 형식을 문서에서는 보지 않는다.** `text/plain`, `text/css`, `application/json`의 글도 HTML로 그리고, 이미지를 주소로 주면 글로 그린다. Chrome은 글을 그대로 보이거나 내려받는다(측정). `X-Content-Type-Options`, `Content-Disposition`, `Refresh`, `Link`도 보지 않는다.
- 압축해 온 것(`gzip`, `x-gzip`, `deflate`, `br`, `zstd`)은 실패다. 요청에 적지 않았으므로 옳은 서버는 보내지 않는다. 다른 이름은 Chrome처럼 없는 것으로 본다(측정).
- 응답의 드문 꼴에서 Chrome만 받는 것(모두 측정): `HTTP` 앞의 4바이트까지의 찌꺼기, 빈 줄 전에 끊긴 헤더(본문이 빈 것으로 본다), 64 KB가 넘는 헤더(200 kB는 받고 300 kB는 받지 않는다), 17자가 넘는 chunk 크기와 1 KB가 넘는 그 줄, 헤더 사이의 CR 하나.
- 우리만 받는 것(모두 측정): 마지막 chunk 뒤의 빈 줄이 없는 본문(트레일러를 읽지 않는다), `Content-Length: -0`(Chrome은 0으로 본다), 407.
- 문서의 상태가 204, 205, 304면 Chrome은 앞의 페이지에 머물고 우리는 빈 페이지를 그린다. 본문이 빈 404에서 Chrome은 자기 오류 페이지를 보인다(측정).
- 리다이렉트는 20번까지다. Chrome은 시트와 이미지는 우리와 같고, 문서는 20번에서 이미 실패한다(측정).
- **공인 주소를 거친 리다이렉트와 공인 주소에서 온 시트의 `@import`는 로컬 페이지에서도 이 PC나 사설망으로 돌아오지 못한다.** 2.1절의 표보다 엄하다: 표는 페이지만 말한다. Chrome이 어떤지는 재지 못했다.
- **서버에서 온 시트는 로컬 페이지에서도 `file:`을 부르지 못한다.** Chrome은 읽는다(검토에서 측정). 이것도 표보다 엄하다.
- 이 PC가 공인 주소를 가졌으면(IPv6이면 흔하다) 공인 주소의 페이지가 그 주소로 이 PC에 닿을 수 있다. 주소만 보고는 알 수 없다. 믿지 못하는 URL을 받아 그리는 서버에서는 방화벽도 있어야 한다.
- `localhost.`과 `x.localhost`는 다른 이름처럼 찾는다. 닿는 주소는 똑같이 검사한다.

### 1.5 레퍼런스가 틀린 것

Chrome 쪽은 모두 측정, 레퍼런스 쪽은 코드를 읽은 것이다.

| | 레퍼런스 | Chrome (따르는 것) |
|---|---|---|
| http 페이지의 `file:` | **읽는다**(`router.rs`가 스킴만 본다) | 막는다. 리다이렉트로도 안 된다 |
| `rel="alternate stylesheet"` | 적용 | 적용하지 않음 |
| 시트의 `Content-Type` | `a905b2d`는 보지 않음 | `text/plain`은 버리고, 없으면 받음. `file:`은 확장자가 `.css`(대소문자 무관)여야 하고, quirks 문서에서도 그렇다. 적힌 대로의 URL에서 본다: `a.c%73s`는 안 된다 |
| 404로 온 PNG | 깨진 이미지 | 그린다. 시트는 버린다 |
| 리다이렉트 | 10번 | 20번까지 되고 21번은 안 된다 |
| `@import`의 순환 | 깊이 8까지 거듭 읽음 | 멈추고, 순환 안의 시트는 모두 적용된다. 우리는 조상과 같은 URL을 건너뛰어 같은 결과를 낸다 |
| `@import`의 `media` | 기능이 있는 질의는 무조건 참 | 질의대로 |
| `@import` 뒤의 `@layer a;` 문장 | 그 뒤의 `@import`도 됨 | 그 뒤의 `@import`는 안 됨. 앞의 `@layer` 문장은 괜찮다 |
| base64 | 뒤의 `=`가 없거나 `%2B`로 적히면 실패 | 둘 다 된다. `=`가 남으면 실패 |
| `<meta charset>` | 1,024바이트까지 | `<head>`에 올 수 없는 태그가 나올 때까지. 그 뒤로는 1,024바이트보다 앞에서 시작하는 것까지. 주석, `<title>`, `<style>`, `<script>`, `<textarea>`, `<iframe>`, `<xmp>` 따위의 글 안은 건너뛴다 |
| `<meta>`에 같은 속성이 둘 | 첫째 것 | 마지막 것(`http-equiv`는 하나라도 맞으면 된다) |

## 2. 보안과 한도

페이지와 서버는 믿지 않는다. 명령줄에 적은 것은 믿는다.

### 2.1 누가 무엇을 읽는가

| 페이지 | `file:` | `http:` | `data:` |
|---|---|---|---|
| 로컬 파일 | 예 | 예(Chrome과 같음, 측정). 결정 1 | 예 |
| http, 서버가 이 PC나 사설망 | **아니오** | 예 | 예 |
| http, 서버가 공인 주소 | **아니오** | 공인 주소만. 결정 2 | 예 |

- 권한은 부른 것을 따른다. 서버에서 온 시트는 그 서버에서 온 페이지처럼 다루고, 부른 쪽이 못 하는 것은 시트도 못 한다. 그래서 어느 깊이의 `@import`도, 사이에 `data:` 시트나 리다이렉트가 있어도 권한이 늘지 않는다. `Loader::get`이 `Rights`를 반드시 받고, `Resource`가 그 안에서 부를 것의 `Rights`를 돌려준다. **이 표보다 엄하다**: 표대로면 로컬 페이지가 부른 공인 서버의 시트가 이 PC의 서버에 요청할 수 있었다. 시트는 주소로 다시 쓰지 않으므로, 권한이 있는 쪽이 읽은 것이 없는 쪽으로 가지 않는다. 이미지는 주소마다 한 번 읽지만 페이지만 부른다.
- 검사는 **요청하는 한 곳**(`Loader::get`)에서 하고, 리다이렉트마다 다시 한다. 공인 주소가 한 번이라도 답하면 그 뒤의 리다이렉트는 공인 주소로만 간다. `<base>`, `@import`, `Location` 어디에서 온 URL이든 여기를 지난다. 리다이렉트는 `http:`로만 간다(`file:`과 `data:`로는 Chrome도 안 간다, 측정).
- 주소 검사는 이름이 아니라 **실제로 연결할 주소**로 한다. 이름을 두 번 찾으면 그 사이에 답이 바뀔 수 있다. 공인이 아닌 것: 루프백, 사설, 링크 로컬, `0.0.0.0/8`(Linux에서는 이 PC다, 측정), `100.64/10`, 예시용(`192.0.2/24`, `198.51.100/24`, `203.0.113/24`)과 옛 6to4 중계(`192.88.99/24`), IPv6은 `2000::/3` 밖의 전부와 그 안의 `2001::/23`(Teredo 포함), `2001:db8::/32`, `2002::/16`(6to4), `3fff::/20`.
- Fetch 명세의 "bad port"(22, 25, 6667 …)는 거절한다.
- 요청에는 `Host`, `User-Agent`, `Accept`, `Accept-Encoding`, `Connection: close`만 있다. `http::get`은 호스트나 경로에 `0x21..=0x7E`가 아닌 바이트가 있으면 거절한다(줄바꿈으로 헤더를 끼워 넣지 못하게. URL 파서가 이미 막지만 경계에서 한 번 더 본다).
- **마지막 부분이 수인 호스트는 점 찍은 네 수가 아니면 거절한다.** `127.1`과 `2130706433`은 rustc 빌드에서 `127.0.0.1`이 되고 Rattle 빌드에서는 이름으로 찾다가 실패한다(측정. 하나는 2초 걸렸다).

### 2.2 한도

| 무엇 | 한도 | 지금 | 근거 |
|---|---:|---|---|
| 이미지 하나 / 한 페이지의 바이트 | 64 MB / 256 MB | **있음** `loader.rs`. http에서는 끊기거나 버린 것도 받은 만큼 센다 | M2 |
| 이미지 하나 / 한 페이지의 픽셀 | 4,000만 / 1억 | **있음** | M2 |
| 일반 파일만: 장치, 파이프, 폴더, `/proc`은 거절. 열기 전과 뒤에 확인 | | **있음** `open`, `read`. 시트도 같은 함수로 | `/dev/zero`, `/dev/stdin` |
| 경로의 NUL과 `%2F` | 거절 | **있음** `unescape` | |
| `..` | 루트에서 멈춤 | 있음(조금 다르게) | 2.1절의 규칙이 막는 것이지 `..`가 아니다. 로컬 페이지는 어디든 읽을 수 있다(Chrome과 같음) |
| 한 페이지의 시트 글의 합, http로 온 HTML | 각 8 MB | **있음** `loader.rs` | 받은 바이트와 UTF-8로 푼 글에 모두 건다(8.7절). CSS 1 / 5 / 10 MB가 82 / 369 / 723 MB와 0.09 / 0.40 / 0.77초(측정). 385쪽의 최대가 1.4 MB와 4.4 MB. `<style>`의 글도 세지만 버리지는 않는다. 남은 것보다 큰 파일은 읽지 않고, 한도도 쓰지 않는다. http에서는 버린 시트(404, 다른 형식, 끊긴 것)도 받은 만큼 센다 |
| 한 페이지의 요청(파일, `data:`, 리다이렉트 포함) | 5,000 | **있음** `Loader::get` | 최대 145. 실패한 것도 센다. 시트가 이미지보다 먼저 쓴다. 다시 나온 이미지 주소는 요청이 아니다. 이미지는 서로 다르게 적은 `src` 5,000가지까지만 읽는다 |
| 한 페이지의 복합 셀렉터와 선언의 합 | 500,000 | **있음** `sheets.rs` | 최대 약 4만 4천. 넘는 규칙과 그 뒤의 것은 모두 버린다. `<style>`의 것도 버리고, `style=`은 세지 않는다. 시트는 자기가 부른 시트보다 먼저 센다. `a{}`만 8 MB면 1,317 MB에서 623 MB가 된다 |
| `@import`의 깊이 | 32, 조상과 같은 URL은 건너뜀 | **있음** `sheets.rs`. 경로를 바이트로 비교한다 | 최대 2. 재귀의 한도(PLAN 2.3절) |
| 리다이렉트 | 20 | **있음** `loader.rs` | Chrome |
| 한 요청의 시간 | 10초(모든 리다이렉트와 본문까지) | **있음** `loader.rs`, `http/src/lib.rs`. 이름에 주소가 여럿이면 연결하는 데 남은 시간을 나누어 쓴다 | 1바이트씩 흘리는 서버. 읽기마다가 아니라 끝나는 시각으로 잰다 |
| 한 페이지의 시간 | http 문서를 받는 데 10초, 나머지 전부 30초 | **있음** `loader.rs`. 30초는 문서 뒤의 첫 http 요청에서 시작한다 | 요청마다 남은 시간을 넘지 못한다. 로컬 파일에는 걸지 않는다 |
| 상태 줄과 헤더(1xx 포함) | 64 KB | **있음** `http/src/response.rs` | Chrome은 200 kB도 받는다(측정) |
| chunk 크기 | 16진수 1~16자, 남은 한도보다 크면 실패. 크기 줄 1 KB, 트레일러는 읽지 않음 | **있음** `http/src/response.rs` | `ffffffffffffffffff`는 Chrome도 실패(측정). `+5`도 거절해야 한다(`from_str_radix`는 받는다) |

- 받을 크기는 **서버의 말을 믿고 미리 잡지 않는다**. 온 만큼만 늘린다.
- 한도에 걸린 시트와 이미지는 없는 것이 되고, 걸린 문서는 오류로 끝난다.
- **이름 찾기는 시간 한도를 지키지 못한다.** 두 표준 라이브러리 모두 제한을 줄 수 없고, 끝난 뒤에야 시각을 볼 수 있다. Rattle의 기본값은 서버마다 5초씩 두 번이다(읽음). 그래서 한 페이지는 30초에 이름 찾기 한 번을 더한 만큼까지 걸릴 수 있다.

## 3. 인터페이스

새 크레이트는 둘이다: `starfish_url`(순수 함수)과 `starfish_http`(소켓). 나머지는 `engine`의 모듈이다. 트레이트는 없다. PLAN 1.3절의 "입출력은 `engine`과 `cli`에만"에 `http`가 더해진다. 아래 시그니처는 본문을 비운 작은 크레이트 셋으로 rustc 1.95와 `tool/rattle.sh check`를 통과했고 `tool/check-dialect.sh`에도 걸리지 않았다(측정). CSS 쪽의 `imports` 필드는 넣어 보지 않았다.

```rust
// crates/url
/// An address that something can be loaded from. The rest, such as `https:`, is not a `Url`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Url {
    /// The escaped path, from its `/` on.
    File(String),
    /// `target` is the escaped path and query, from its `/` on.
    Http { host: String, port: u16, target: String },
    /// What comes after `data:`.
    Data(String),
}
impl Url {
    /// Without its fragment. `None` for what is not valid or cannot be loaded.
    pub fn parse(text: &str, base: Option<&Url>) -> Option<Url>;
    /// What the addresses after a `<base>` with this `href` start from. `None` if nothing can be loaded from there.
    pub fn base(&self, href: &str) -> Option<Url>;
    /// `path` is absolute.
    pub fn from_path(path: &Path) -> Option<Url>;
    /// `None` also for a name with a `/` or a NUL in it.
    pub fn to_path(&self) -> Option<PathBuf>;
    pub fn is_file(&self) -> bool;
}
impl Display for Url;
/// The media type and the bytes of what comes after `data:`.
pub fn decode_data(rest: &str) -> Option<(String, Vec<u8>)>;
/// The forgiving decoder of the Infra standard.
pub fn decode_base64(text: &[u8]) -> Option<Vec<u8>>;

// crates/http
#[derive(Debug, PartialEq, Eq)]
pub struct Response { pub status: u16, pub content_type: Option<String>, pub location: Option<String>, pub body: Vec<u8> }
pub struct Limits { pub body: u64, pub until: Instant, pub public_only: bool }
/// One request, without following redirects, and the address that answered it.
pub fn get(host: &str, port: u16, target: &str, limits: &Limits) -> Result<(Response, IpAddr), Failed>;
/// What a server sent. Pure, so that a test needs no socket.
pub fn read_response<R: Read>(from: &mut R, max_body: u64) -> Result<Response, Failed>;
/// `received` is how many bytes of the body had come by then.
pub struct Failed { pub message: String, pub received: u64 }
pub fn is_public(address: IpAddr) -> bool;

// crates/css
pub struct Stylesheet { pub rules: Vec<Rule>, /* new: those whose media is true, in order */ pub imports: Vec<String> }

// crates/engine/src/loader.rs
/// Loads what a page asks for. It holds what is left of the page's limits.
pub struct Loader { /* page: Url, rights: Rights, requests, bytes, text, until */ }
/// What a page or a sheet may ask for, besides `data:` and what is on the internet.
pub(crate) struct Rights { pub files: bool, pub private: bool }
pub(crate) struct Resource { pub url: Url, pub content_type: Option<String>, pub bytes: Vec<u8>, pub rights: Rights }
pub(crate) enum Kind { Page, Sheet, Image }
impl Loader {
    pub fn new(page: Url) -> Loader;
    pub(crate) fn page(&self) -> &Url;
    /// The only way to a file or a server. `Kind` decides the limit, and which status and type will do.
    pub(crate) fn get(&mut self, url: &Url, kind: Kind, rights: Rights) -> Result<Resource, String>;
}

// crates/engine/src/charset.rs, sheets.rs
pub(crate) fn decode_html(bytes: &[u8], content_type: Option<&str>, is_file: bool) -> String;
pub(crate) fn decode_css(bytes: &[u8], content_type: Option<&str>) -> String;
/// `<style>` and `<link>` in document order, each after what it imports. In place of `extract_css`.
pub(crate) fn author_sheets(doc: &Document, media: &Media, loader: Option<&mut Loader>) -> Vec<Stylesheet>;

// crates/engine/src/lib.rs: the loader takes the place of `base: Option<&Path>`
/// `input` is what the command line says: a path, or a `file:` or `http:` URL.
pub fn load_page(input: &str) -> Result<(String, Loader), String>;
pub fn render(html: &str, css: Option<&str>, viewport_width: f32, loader: Option<&mut Loader>, fonts: &FontDb) -> Pixmap;
pub fn dump(stage: DumpStage, html: &str, css: Option<&str>, viewport_width: f32, loader: Option<&mut Loader>, fonts: &FontDb) -> String;
pub fn load_images(doc: &Document, loader: Option<&mut Loader>) -> ImageStore;
```

URL 패키지에서 달라진 것: `Url::base`가 더해졌다(틀린 `<base>`는 없는 것이 아니라 그 뒤로 아무것도 읽지 못하게 한다, 측정). `Resource`의 `content_type`은 CHARSET이 넣었다. `css`에는 `parse_stylesheet_within(css, media, left: &mut usize)`이 더해졌다. `load_images`는 크레이트 안의 함수가 되었다: 스타일 전에 `find_images`가 `<img>`와 `<base>`를 찾고, 시트를 버린 뒤에 읽는다.

HTTP에서 더해진 것: `Loader::error_status()`(CLI가 stderr에 적을 문서의 상태)와 `MAX_PAGE_HTML`. `Response`의 `location`은 리다이렉트일 때만 있고, 그때는 본문을 읽지 않는다. `Loader::new`는 http 페이지를 공인 주소의 것으로 본다: 주소를 모르기 때문이고, `load_page`가 실제 주소로 바꾼다.

약속:

1. LINK과 IMPORT는 `Url`과 `Loader` 없이 지금의 `base: Option<&Path>`로 만든다. URL 패키지가 `render`, `dump`, `load_images`, `author_sheets`를 한 번에 바꾼다(부르는 곳 13줄, 측정). 먼저 보이게 하려고 치르는 값이고 버리는 코드는 `resolve` 하나다.
2. **명령줄에 적은 경로는 지금처럼 `std::fs::read`로 읽는다.** `/dev/stdin`과 `<(…)`가 된다. `Loader`의 규칙은 페이지가 부른 것에만 건다.
3. 상대 URL의 기준은 리다이렉트 **뒤의** URL이다(측정). `@import`는 자기 시트의 URL, 나머지는 첫 `<base href>`나 페이지의 URL. `<base>`보다 앞에 있는 요소는 페이지의 URL에서 시작한다(측정).
4. HTML의 인코딩: BOM → `Content-Type`의 `charset` → `<meta>` → 옳은 UTF-8인 로컬 파일은 UTF-8 → windows-1252. 인코딩을 적지 않은 UTF-8이 **http에서는 깨져 보이는 것이 Chrome과 같다**(측정). `<meta>`가 UTF-16이라고 하면 UTF-8이다. 모르는 이름은 없는 것으로 본다.
5. 시트의 인코딩: BOM → `Content-Type` → `@charset "…";` → UTF-8.
6. 응답의 헤더와 본문: `Transfer-Encoding: chunked`가 `Content-Length`를 이긴다. 서로 다른 `Content-Length` 둘은 실패, 1xx는 건너뜀, LF만 있는 줄도 받음, 상태 줄이 없으면(HTTP/0.9) 실패, 둘 다 없으면 연결이 끝날 때까지(HTTP/1.0). HTTP/1.0의 chunked는 푸는 것이 아니다. 수가 아닌 `Content-Length`는 없는 것이고, 시트는 상태가 400보다 작으면 된다. 모두 Chrome과 같다(측정).
7. 시간이 다 되면 `Read`는 `Ok(0)`이 아니라 **오류**를 돌려준다. `Ok(0)`이면 연결이 끝날 때까지 읽는 본문이 온전한 것처럼 보인다.
8. 문서의 상태가 2xx가 아니어도 본문을 그린다(Chrome과 같음, 404로 측정). CLI가 stderr에 상태를 한 줄 적는다. 결정 3.

## 4. 작업 패키지

**한 번에 하나만** 돌린다. 순서가 곧 웨이브다. 줄은 시험을 포함한 추정이다.

| 순서 | 패키지 | 줄 | 먼저 | 여는 것 |
|---:|---|---:|---|---|
| 1 | LINK | 350 | M2B | 로컬 시트가 있는 124쪽 |
| 2 | IMPORT | 300 | LINK | 그 가운데 21쪽 |
| 3 | URL | 900 | IMPORT | `data:` 이미지, `<base>`. HTTP의 바탕 |
| 4 | CHARSET | 400 | URL | UTF-8이 아닌 3쪽(지금은 오류로 끝난다) |
| 5 | HTTP | 900 | URL, CHARSET | PLAN.md의 통과 조건 |
| 6 | V-M3 | 300 | 전부 | 검증 |

합계 약 3,150줄. 레퍼런스 시험의 이름은 따로 적지 않으면 `a905b2d`의 것이다. `ResourceLoader` 트레이트와 캐시를 보는 시험(`cache.rs`의 넷, `repeated_linked_css_fetched_once_via_cache`)은 옮기지 않는다. 일정이 밀리면 CHARSET의 UTF-16을 뺀다. LINK과 IMPORT만으로도 로컬 페이지의 이득은 거의 다 나온다.

**LINK.** 소유: `engine/src/{lib,sheets,files,images,dump}.rs`, `tests/fixtures/m3/link*`, `tool/m3-pages.txt`와 그것을 읽는 도구 줄.
- **끝났다.** 결과는 8절.
- `images.rs`의 `resolve`, `unescape`, `read`, `open`을 `files.rs`로 **옮기기만 하는 커밋**이 먼저다. 그다음 `<link>`: `rel`의 낱말에 `stylesheet`가 있고 `alternate`는 없음, `disabled` 없음, `type`이 비었거나 `text/css`, `media_matches`, 비지 않은 `href`, 확장자 `.css`. `<template>` 안은 뺀다. 8 MB 한도.
- 시험: `collect_author_sheets_inline_only`, `linked_then_inline_inline_wins`, `inline_then_linked_linked_wins`, `missing_link_is_skipped_no_panic`, `link_without_href_or_non_stylesheet_rel_skipped`, `invalid_utf8_css_is_lossy_no_panic`(`paint/src/lib.rs`). 새로: `media`와 `disabled`와 `alternate`, 시트의 폴더에서 찾지 않는 이미지, 한도, 장치와 파이프.

**IMPORT.** 소유: `css/src/{parser,model,lib}.rs`, `engine/src/sheets.rs`.
- **끝났다.** 결과는 8.2절.
- `@import`는 `@charset`, `@layer` 문장, 모르는 at-rule, 못 쓰는 규칙 뒤에서는 되고, 다른 규칙이나 `@media`, `@namespace` 뒤에서는 안 된다. URL 뒤의 글을 그대로 `media_matches`에 넘긴다(`layer`와 `supports()`는 못 읽는 질의라 저절로 거짓이 된다). 블록이 붙으면 무효다.
- 시험(`8866dd1`): `import_urls`, `import_dropped_when_invalid_or_print`(`css`), `imports_cascade_before_their_sheet`(`paint`). `layer`와 `supports`, 기능이 든 질의의 기대값은 1.3절과 1.5절대로 고친다. 새로: 자신을 부름, a→b→a, 시트의 폴더에서 찾기, 서로 두 번씩 부르는 시트 40개.

**URL.** 소유: `crates/url` 전부, `engine/src/{lib,loader,files,sheets,images,dump}.rs`, `cli/src/main.rs`, 한도에는 `css/src/{lib,parser}.rs`.
- **끝났다.** 결과는 8.3절.
- WHATWG URL의 `file:`, `http:`, `data:`만. 탭과 줄바꿈 지우기, `\`는 `/`, `.`과 `..`(`%2e`도), 이스케이프, 기본 포트. 끝의 `/`는 남긴다(`a.png/`는 파일이 아니다).
- `Loader`는 여기서 `file:`과 `data:`만 한다. `https:`와 `http:`를 명령줄에 적으면 알아볼 수 있는 오류를 낸다.
- 시험: `resolve.rs`의 여섯(`relative_path_becomes_cwd_joined_file_url` … `join_relative_against_dir_base`), `data.rs`의 열셋에서 둘을 바꾼 것(`over_cap_is_bad_data_url`은 `Loader`의 한도로, `final_url_is_the_data_url`은 `Loader`의 시험으로), `loader.rs`의 `local_loader_reads_temp_file`과 `local_loader_missing_file_is_not_found`, `router.rs`의 `unsupported_scheme_is_rejected`, `file_scheme_routes_to_local`, `data_scheme_routes_to_data`, `paint`의 `render_document_relative_img_resolves_and_loads`, `render_document_subdir_img_resolves`, `data_img_renders_pixels`, `data_css_link_applies_plain`, `data_css_link_applies_base64`, `malformed_data_subresources_no_panic`. 지금의 `resolve_relative_and_absolute`의 표는 모두 살아남아야 한다(루트 위의 `..`와 `File:`만 바뀐다). 새로: 무작위 바이트로 `parse`가 죽지 않고 결과를 다시 넣으면 같음, `data:`의 측정한 꼴 열둘.

**CHARSET.** 소유: `engine/src/{charset,lib,sheets}.rs`, `cli/src/main.rs`(그 시험). `content_type` 때문에 `loader.rs`도.
- **끝났다.** 결과는 8.4절.
- windows-1252의 표는 32칸이다. 깨진 UTF-8은 `from_utf8_lossy`, 짝 없는 대리 문자는 U+FFFD. UTF-16의 끝에 남은 홀수 바이트는 Chrome처럼 버린다(측정).
- 시험(`8866dd1`): `encoding.rs`의 `bom_wins_over_content_type_and_meta`, `content_type_charset_beats_meta`, `meta_prescan`, `fallback_windows_1252_or_utf8_for_local_files`, `subresource_order`에서 아는 인코딩의 줄. 새로: 1,024바이트 뒤의 `<meta>`, 닫지 않은 `<!--` 10 MB. CLI의 `unusable_files_are_errors`는 UTF-8이 아닌 파일을 오류로 보던 줄을 뺀다.

**HTTP.** 소유: `crates/http` 전부, `engine/src/{lib,loader}.rs`, `cli/src/main.rs`, `tool/http-pages.py`.
- **끝났다.** 결과는 8.5절.
- 리다이렉트(301, 302, 303, 307, 308)는 `Loader::get`이 따라간다. 이름의 주소를 온 순서대로 시도한다(`localhost`가 먼저 `::1`일 수 있다). 두 빌드에서 `connect_timeout`, `set_read_timeout`, 끝나는 시각을 지키는 `Read`가 같은 결과를 냈다(측정: 0.2초마다 1바이트를 보내는 서버를 0.7초에 끊음).
- 시험: `http.rs`의 아홉(`get_200_text_css_captures_bytes_and_content_type` … `connection_refused_is_network_error_no_panic`), `router.rs`의 `http_scheme_routes_to_http`, `render_over_http.rs`의 둘(`renders_remote_page_with_http_css_and_image`, `renders_redirected_page_resolving_relative_css_against_final_url`), `redirect_loop_is_network_error`(`8866dd1`). 서버는 시험 안의 `TcpListener`다. 새로: `read_response`에 5절의 적대적인 응답, 2.1절의 표 전부, `is_public`의 경계.

**V-M3.** 소유: `tool/`의 새 스크립트와 `tests/golden/m3`. 구현하지 않은 에이전트가 한다. 5절 전부, 그리고 2.1절을 깨 보는 것.

## 5. 검증

공통 기준은 M2B와 같다(`cargo test`, `tool/rattle.sh test`, `check-dialect.sh`, `diff-builds.sh`, 지금까지의 모든 골든). M3의 조건:

1. **http = 파일.** `tool/http-pages.py`(바깥 스크립트)가 루프백 서버를 띄우고, 도구의 목록에 있는 모든 페이지를 두 빌드로 파일에서 한 번, `http://127.0.0.1:포트/`에서 한 번 그려 PNG를 바이트로 비교한다. 서버는 `charset=utf-8`을 보낸다. 인코딩을 적지 않은 페이지(데모를 포함해 넷)는 그러지 않으면 http에서 다르게 보이는 것이 맞기 때문이다. `enc*` 페이지는 `charset` 없이 보낸다. 서버의 기록에서 시트와 이미지를 실제로 받았는지도 본다. 프로그램 하나로 돌므로 빌드마다 `STARFISH`를 바꾸어 부른다. 페이지 `base`의 `file:scheme.css`는 http에서 막는 것이 맞으므로 서버가 `http:scheme.css`로 바꾸어 보낸다(뜻이 같다).
2. **Chrome 골든**(글자는 투명, 조건은 다른 픽셀 0):

   | 페이지 | 보는 것 | 패키지 |
   |---|---|---|
   | `link` | `media`, `alternate`, `disabled`, `<style>`과의 순서, `<body>` 안, `.txt`, 없는 파일 | LINK |
   | `import` | 하위 폴더, 순환, 자신, `print`, 규칙 뒤, 블록과 `style=` 안 | IMPORT |
   | `data` | base64의 꼴, 이스케이프, `text/plain`인 시트 | URL |
   | `base` | `<base href>` 둘, 여러 꼴의 경로 | URL |
   | `enc1252`, `enc16`, `enclate` | 인코딩마다 다르게 걸리는 시트의 셀렉터(글자를 보지 않고도 안다) | CHARSET |

   `chrome-diff.sh`는 높이를 잴 때 페이지를 UTF-8로 읽어 프레임에 넣었다. 이제 프레임이 파일을 직접 열어, 높이를 목록에 적지 않아도 된다.
3. **응답의 표.** 약속 6과 1.5절의 응답 스무 가지 남짓을 서버가 보내고, 어느 시트가 걸리고 어느 이미지가 보이는지를 Chrome에서 잰 답과 비교한다.
4. **적대적인 입력**(`cap.sh 1G`, 두 빌드. 시간과 메모리는 추정한 상한이고 V-M3가 조인다):

   | 패키지 | 입력 | 시간 | 메모리 |
   |---|---|---:|---:|
   | LINK | `/dev/zero`, 이름 있는 파이프, `/proc/self/mem`, 이들로 가는 `.css` 링크; 1 GB짜리 성긴 `.css`; 8 MB 시트 | 2초 | 700 MB |
   | IMPORT | 서로 두 번씩 부르는 시트 40개; 깊이 1,000인 사슬; `@import` 10만 줄 | 2초 | 300 MB |
   | URL | 10 MB짜리 `data:`(base64, 이스케이프); `../` 100만 개; `%` 100만 개; NUL | 2초 | 300 MB |
   | CHARSET | 8 MB의 `<`; 닫지 않은 따옴표; 홀수 바이트 UTF-16 | 1초 | 700 MB |
   | HTTP | 1바이트씩 흘리는 헤더와 본문; 답이 없는 서버 | 10초 + 1 | 50 MB |
   | HTTP | 느린 이미지 100개 | 30초 + 1 | 100 MB |
   | HTTP | 끝없는 헤더, 끝없는 본문, 끝없는 1xx, 끝없는 chunk 확장; 순환하는 리다이렉트 | 5초 | 200 MB |
   | HTTP | `Content-Length: 18446744073709551615`; chunk `ffffffffffffffff`, `10000000000000000`, `-1`, `+5`, 빈 줄 | 1초 | 50 MB |

5. **권한.** http 페이지의 `<img>`, `<link>`, `@import`, `<base>`, 리다이렉트가 `file:`을 가리킬 때 파일이 열리지 않음(표식이 되는 색으로 본다). 공인 주소에서 온 페이지는 시험할 수 없으므로 `public`을 정한 `Loader`로 단위 시험을 한다.

## 6. 소유자가 정할 것

1. **로컬 페이지가 `http:`를 읽어도 되는가** (기본: 예. Chrome과 같고 시트 25쪽, 이미지 37쪽이 그렇게 적혀 있다). 받은 HTML 파일을 그리기만 해도 그 서버가 안다. 아니오면 `Loader::get`의 조건 하나다.
2. **공인 주소의 페이지가 이 PC와 사설망을 못 읽게 할지** (기본: 막는다, 약 30줄). 다른 사람의 URL을 받아 그리는 서버에서 쓰면 내부 서비스에 요청을 보내는 길이 된다. Chrome도 최근 버전에서 막는 것으로 알지만 여기서 재지 못했다.
3. **404와 500인 문서** (기본: Chrome처럼 본문을 그리고 stderr에 적으며 종료 코드는 0). 스크립트가 실패를 알아야 하면 오류로 끝낸다.
4. **EUC-KR** (정해짐: 넣지 않는다. 그런 페이지가 어떻게 보이는지는 1.4절). 오래된 한국 페이지를 볼 계획이 있으면 CHARSET 뒤에 따로 넣는다(표를 빼고 약 200줄, 추정).
5. **한도의 값** (기본: 2.2절. 시트와 HTML 각 8 MB, 요청 10초, 페이지 30초, 요청 5,000개). 옵션은 만들지 않는다.

## 7. 위험

- **https가 없어 실제 웹 페이지는 거의 열리지 않는다.** M3의 이득은 로컬 파일이고, HTTP는 바탕일 뿐이다. TLS를 할 계획이 없으면 HTTP를 뒤로 미루는 것도 답이다(통과 조건을 바꿔야 한다).
- 이름 찾기는 rustc(glibc)와 Rattle(자기 구현)이 다르다. 확인한 것은 `localhost`와 수로 된 주소뿐이고, 실제 DNS로 이름을 찾는 것은 시험하지 않는다.
- 링크된 시트가 들어오면 지금까지 시트 없이 보던 124쪽이 한꺼번에 바뀐다. LINK의 PR에서 멈추거나 죽는 페이지가 없는지 V-M2B의 방법으로 본다.
- 네트워크의 결과는 시간에 달려 있다. 한도에 가까운 페이지는 두 번 그리면 다를 수 있다. 로컬 파일은 언제나 같다.

## 8. 결과

### 8.1 LINK

모두 측정(2026-12-29, `3a49343` 기준).

**385쪽.** M2B의 비교는 `<link>`와 `@import`의 시트를 페이지 안에 넣고 쟀다(229쪽이 맞게 보임, `main`으로 다시 재도 같다). 이번에는 `<link>`를 그대로 두고 경로만 절대 경로로 바꿔 Chrome과 우리가 저마다 시트를 읽게 했다.

| 맞게 보이는 쪽 | `main` | LINK |
|---|---:|---:|
| 시트를 파일로 | 158 | **204** |
| 같고, Chrome이 웹 글꼴을 읽지 않게(`--disable-remote-fonts`) | 158 | **211** |
| 시트를 페이지 안에 넣음(`@import`까지) | 229 | 바뀌는 것이 없다 |

- 맞다가 틀린 쪽은 없다. 틀린 채로 더 멀어진 쪽이 하나 있다: 시트의 일부가 `@import`로 온다.
- 229와의 차이 25쪽은 `@import` 18쪽(IMPORT가 연다)과 웹 글꼴 7쪽(뺌)이다. 시트를 페이지에 넣으면 `@font-face`의 상대 경로가 끊겨 Chrome도 글꼴을 못 읽었기 때문에 지금까지 보이지 않았다.
- 죽거나 멈춘 쪽은 없다. 가장 느린 쪽 1.5초, 가장 큰 쪽 624 MB(`main`은 1.6초, 604 MB).

**적대적인 입력.** 장치, 파이프, `/proc`, 폴더, 1 GB짜리 성긴 파일은 두 빌드 모두 0.01초, 13 MB이고 그 뒤의 시트는 걸린다. 8 MB 시트는 보통의 규칙이면 0.6초, 677 MB(Rattle 0.4초, 619 MB)로 한도 안이다. **가장 촘촘한 것은 700 MB를 넘는다**: `a{}`만 8 MB면 2.0초, 2.7 GB, 한 규칙에 `b:c;`만 8 MB면 1.3 GB. 같은 글을 `<style>`에 넣으면 `main`도 똑같다. 시트를 읽는 `crates/css`가 규칙마다 쓰는 메모리이고 LINK의 소유가 아니다. V-M3 전에 거기서 줄이거나 한도를 낮춰야 한다.

### 8.2 IMPORT

모두 측정(2026-12-29, `42eb89f` 기준). 8.1절과 같은 방법이다.

**385쪽.** 시트를 파일로 읽을 때 맞게 보이는 쪽이 204에서 **222**가 되었다. 새로 맞은 18쪽은 8.1절에서 `@import`가 연다고 한 쪽수 그대로이고, 맞다가 틀린 쪽도 틀린 채로 더 멀어진 쪽도 없다. 229와의 차이 7쪽은 웹 글꼴이다(8.1절).

**꼴의 표.** 약 400가지 꼴을 `<style>`, 링크된 파일, quirks 문서에서 Chrome과 비교했다. 다른 것은 모두 1.4절에 적은 것이다.

**읽는 파일의 수.** 실패한 파일과 너무 큰 파일은 한도를 쓰지 않지만 부르는 글이 한도를 쓰므로, 끝없이 읽게 할 수는 없다. 파일 하나를 부르는 데 12바이트 이상이 들어(파일 끝의 닫지 않은 `@import'.css`) `@import`로는 많아야 70만 개다(`<link>`는 HTML의 크기만큼). 가장 많이 연 것은 검토에서 638,911개였다(`@import'b.css` 13바이트). 요청 5,000개의 한도는 만들지 않았다. URL에서 넣었다(8.3절).

**적대적인 입력.** 5절의 셋은 두 빌드 모두 한도 안이다: 서로 두 번씩 부르는 시트 40개는 0.6~0.9초, 68 MB(Rattle은 0.8~1.6초, 58 MB), 깊이 1,000인 사슬 0.01초, `@import` 10만 줄 0.3초, 81 MB(Rattle 0.3~0.5초, 98 MB). 자신을 가리키는 폴더 링크로 자신을 두 번씩 부르면 두 빌드 모두 1.0초다. 넘는 것은 다음과 같다:

| 입력 | rustc | Rattle |
|---|---:|---:|
| 폴더 1,800개 아래의 시트가 없는 파일을 49만 번 부름 | 30~35초, 149 MB | 31~35초, 127 MB |
| `@import` 뒤에 `(` 8 MB | 4.5초, 673 MB | 4.8초, 663 MB |
| `@import` 뒤에 `,` 8 MB | 0.4초, 545 MB | 0.3초, 535 MB |
| `@import`만 20 MB인 `<style>`(한도를 세지만 버리지 않는다) | 2.5초, 382 MB | 2.4초, 329 MB |

**깊은 폴더.** 검토에서 폴더 100개 아래의 시트 32개가 차례로 부르고 마지막이 없는 파일을 49만 번 부르는 데 86초가 걸렸다. 부르는 시트들과 경로를 이름마다 비교했기 때문이고, 바이트로 비교하니 1.7초(두 빌드 모두 1.6~1.8초)다. 같은 경로를 `./`, `//`, `sub/..`로 달리 적어도 순환은 끝난다. 남는 것은 커널이다: 파일을 찾을 때마다 폴더를 차례로 지나 1,800개면 한 번에 약 0.06밀리초이고, 35초 가운데 우리 코드는 1.4초(Rattle 2.0초) 이하다. 같은 폴더의 파일을 부르는 `<link>`도 하나에 그만큼 든다. 요청 5,000개의 한도가 있으면 약 0.3초가 된다(계산). URL에서 넣으니 0.5초다(8.3절).

**CSS 파서의 메모리.** 벡터는 처음에 네 칸을 잡는데 규칙의 벡터는 거의 한 칸만 쓴다. 다 읽은 뒤 남는 칸을 돌려주게 했다. 보통 페이지의 시간은 같다(시트가 가장 큰 12쪽의 합이 전과 후 모두 1.14초). 파서만 재면 조금 느리다: 320 kB에 6.0 → 7.0밀리초, 2.4 MB에 48 → 57밀리초(검토에서 잰 중앙값).

| 8 MB | 전 | 후 | Rattle, 후 |
|---|---:|---:|---:|
| 100 kB의 `.c1 b{color:red}`를 90번 링크 | 860 MB | **530 MB** | 536 MB |
| `a{}` | 2,682 MB | 1,318 MB | 1,170 MB |
| `a{b:c}` | 2,434 MB | 1,240 MB | 1,050 MB |
| `a,` | 3,000 MB | 1,464 MB | 1,278 MB |
| 한 규칙에 `b:c;` | 1,303 MB | 1,016 MB | 858 MB |
| 보통의 규칙 | 677 MB | 469 MB | 440 MB |

`a{}`는 아직 700 MB를 넘는다. 280만 개의 규칙 하나에 약 460바이트가 든다. 그 가운데 270이 규칙이고 나머지가 `style`의 목록이다. 토큰만으로도 400 MB라, 작은 수정으로는 되지 않는다. **제안(URL에서 만들었다, 8.3절):** 한 페이지의 복합 셀렉터와 선언을 합쳐 50만 개까지만 받고 그 뒤의 규칙은 버린다. 385쪽의 최대는 합쳐 약 4만 4천 개(규칙 10,309개, 복합 셀렉터 24,710개, 선언 18,859개)다. 50만 개의 규칙 뒤를 건너뛰는 블록으로 채운 8 MB로 흉내 내면 650~668 MB다. `.a`만 8 MB인 셀렉터 하나(760 MB)는 이 한도로 줄지 않는다.

### 8.3 URL

모두 측정(2026-12-29, `d2f6abb` 기준). 385쪽은 8.1절과 같은 방법이다.

**385쪽.** 시트를 파일로 읽을 때 맞게 보이는 쪽이 222에서 **226**이 되었다. 새로 맞은 4쪽은 모두 `data:` 이미지가 있는 쪽이다. 맞다가 틀린 쪽도 틀린 채로 더 멀어진 쪽도 없다. 시트가 가장 큰 12쪽의 시간과 메모리는 같다(합 1.17초와 1.18초).

**주소.** 46,422개(그 가운데 30,000개는 무작위)를 Chrome의 `new URL()`과 비교했다. 1,244개가 다르고 모두 설명된다: 받지 않기로 한 호스트(ASCII가 아닌 것 245, 줄인 수 266)가 511개, 내용이 같은 `data:`의 적는 법이 568개, 같은 파일인 여러 `/`가 67개, `file://?a`가 98개다.

**읽기.** `<base>`, `data:`, `file:`의 꼴 241가지를 표준과 quirks 문서로 그려 Chrome이 무엇을 읽는지와 비교했다. 482쪽 가운데 47쪽이 다르고 모두 1.4절에 적었다. 여기서 우리 오류 하나를 찾아 고쳤다: 이미지를 스타일 뒤에 읽어서, `<select>` 안의 `<base>`가 시트에만 걸리고 이미지에는 걸리지 않았다. `<template>` 안의 이미지는 이제 읽지 않는다(Chrome과 같음).

**적대적인 입력.** 5절의 것(10 MB `data:`, `../` 100만 개, `%` 100만 개, NUL)은 두 빌드 모두 0.2초, 110 MB 이하다. 그 밖의 것 가운데 2초나 300 MB를 넘는 것은 `data:`에 담은 `a{}` 8 MB(아래), `<base>` 100만 개(415 MB, `main`은 409 MB), 주소가 서로 다른 `<img>` 60만 개(519 MB, `main`은 518 MB)다. 마지막 것은 12 kB의 `<base>` 뒤에서 3.3초가 걸렸고(`main` 1.8초), 5,000가지 뒤로는 주소를 합치지 않게 하니 1.2초(Rattle 1.1초)다. 8 MB의 규칙과 9,400만 화소의 이미지가 함께 있는 쪽은 1,325 MB에서 638 MB(Rattle 646 MB)가 되었다. 장치와 파이프는 `file:`, `<base>`, `data:` 시트의 `@import` 어디로도 열리지 않는다.

| 한도의 효과 | 전 | 후 | Rattle, 후 |
|---|---:|---:|---:|
| 폴더 1,800개 아래의 시트가 없는 파일을 49만 번 부름 | 33초 | **0.5초** | 0.5초 |
| `@import`만 20 MB인 `<style>` | 3.3초, 382 MB | 0.6초, 382 MB | 0.5초, 329 MB |
| `a{}` 8 MB | 1,317 MB | **623 MB** | 565 MB |
| `a{b:c}` 8 MB | 1,240 MB | 662 MB | 575 MB |
| 한 규칙에 `b:c;` 8 MB | 1,016 MB | 650 MB | 566 MB |
| `.a`만 8 MB인 셀렉터 하나 | 760 MB | 760 MB | 632 MB |

아직 넘는 것: `@import` 뒤에 `(` 8 MB(4.6초, 672 MB, 전과 같음). 복합 셀렉터 하나는 길이와 관계없이 하나로 세므로 `.a`는 줄지 않는다.

### 8.4 CHARSET

모두 측정(2026-12-29, `6161e30` 기준).

**385쪽.** 8.1절과 같지만 이번에는 페이지의 바이트를 그대로 두고 Chrome에도 인코딩을 알려 주지 않았다(전에는 모두 UTF-8로 바꾸어 비교했으므로 오류인 3쪽도 맞게 센 226쪽이었다). 맞게 보이는 쪽이 223에서 **226**이 되었다. 새로 맞은 3쪽은 `iso-8859-1`이라고 적힌 그 3쪽이다. 나머지 382쪽은 화면 목록과 그림이 모두 `main`과 같다. 시트가 가장 큰 12쪽의 시간(합 1.10초와 1.09초)과 메모리도 같다.

**인코딩.** 만든 파일 1,399개(`<meta>`의 꼴 244, 자리 676, 이름 294, 이름 없는 것과 BOM 99, 깨진 글 86)와 시트 436개를 Chrome의 `document.characterSet`과 글, `font-family`로 비교했다. 페이지는 90개가 다르다: 모르는 인코딩 45, 짐작 8, `<?xml` 12, 문자 참조 5, `<!--<script>` 2, 끝의 끊긴 대리 문자 6, `<` 바로 뒤의 NUL 12(우리 HTML 토크나이저는 전부터 버리고 Chrome은 U+FFFD로 둔다. 인코딩은 같다). 시트는 133개가 다르다: 부른 문서의 인코딩 82, 잘못 적은 `data:` 32, `data:`에서 이름 앞의 공백 4, 모르는 인코딩 14, `<link charset>` 1. 모두 1.4절에 적었다.

**`Content-Type`과 홀수 바이트**(검토 뒤에). HTTP가 곧 넣을 헤더 320가지를 네트워크 없이 DevTools로 응답해 Chrome과 비교했다. 11개가 다르다: 쉼표로 이은 값 10, `x-user-defined` 1. 고치기 전에는 앞의 293가지에서 51개였다. UTF-16의 페이지, 시트, `data:` 시트 276개를 여러 자리에서 홀수 바이트로 끝냈다. 끊긴 대리 문자로 끝난 36개만 다르다.

**적대적인 입력.** 8 MB의 `<`, `</`, `<!-`, `<title>`, 닫지 않은 따옴표, 닫지 않은 주석 10 MB, 속성이 8 MB인 `<meta>`에서 `<meta>`를 찾는 데 드는 시간은 재지지 않을 만큼 작다: 전체가 `main`과 0.1초 안에서 같다. 메모리도 같다. 5절의 1초와 700 MB를 넘는 것은 글을 놓고 그리는 데서 오고, 같은 글이 UTF-8이면 `main`도 똑같다.

| 8 MB | `main` | CHARSET | Rattle |
|---|---:|---:|---:|
| `<` | 3.0초, 565 MB | 2.9초, 569 MB | 3.0초, 560 MB |
| 홀수 바이트 UTF-16의 `x` | 오류 | 2.0초, 294 MB | 2.1초, 304 MB |
| UTF-16의 한글 낱말 | 오류 | 3.4초, 703 MB | 4.0초, 695 MB |
| windows-1252의 `é` | 오류 | 6.5초, 610 MB | 7.2초, 600 MB |
| windows-1252의 `€`(UTF-8로 24 MB) | 오류 | 5.7초, 1,511 MB | 6.2초, 1,450 MB |
| 같은 글, 24 MB의 UTF-8 | 5.5초, 1,517 MB | 5.6초, 1,515 MB | 6.2초, 1,451 MB |
| 무작위 바이트(두 번, 다른 바이트) | 오류 | 5.8~7.9초, 280~343 MB | 5.9~8.1초, 297~361 MB |

페이지로 준 글꼴(760 kB)은 0.3초, 56 MB다.

### 8.5 HTTP

모두 측정(2026-12-29, `7accdf7` 기준). 루프백 말고는 아무것도 없는 네트워크 이름공간(`unshare --net`)에서 돌렸으므로, 시험이 무엇을 하든 밖으로 나갈 수 없었다.

> **385쪽은 이 빌드로 돌리지 않았다.** 그 페이지들은 `http:` 시트를 25쪽, 이미지를 37쪽에서 부르므로, 그리기만 해도 그 서버들에 요청이 간다. 프로그램을 쓰는 사람도 알아야 한다: **받아 둔 HTML 파일을 그리면 그 안의 `http:` 주소로 요청이 나간다**(Chrome과 같음, 결정 1). 다음에 385쪽을 잴 때는 네트워크가 없는 이름공간에서 돌려야 한다.

**http = 파일.** 목록의 106쪽이 두 빌드 모두 파일과 http에서 바이트까지 같다. 서버는 시트 34개와 이미지 65개를 보냈다. 파일로 그린 것은 `main`과 모두 같고(게이트, `diff-builds.sh`), 게이트의 페이지는 어디에도 연결하지 않는다(strace). 보통 페이지 8쪽의 시간도 같다(합 116과 113밀리초).

**응답의 표.** 응답 362가지를 저마다 시트, 이미지, 문서로 보내 Chrome과 비교했다. 두 빌드는 모두 같고, Chrome과는 시트 16, 이미지 18, 문서 59가지가 다르다. 문서의 26가지는 형식을 보지 않아서이고, 나머지도 모두 1.4절에 적었다(`user:pass@`와 `127.1`로 가는 리다이렉트는 받지 않기로 한 호스트다). 표에서 처음 알게 되어 따른 것: 시트는 상태가 400보다 작으면 되고(계획은 2xx), 수가 아닌 `Content-Length`는 없는 것이며, HTTP/1.0의 chunked는 풀지 않고, `Location`이 둘이면 실패다.

**막는 포트.** 10,100까지의 포트를 Chrome과 비교했다. 81개가 같고, 명세에만 있는 4190과 6679는 우리만 막는다.

**적대적인 서버**(`cap.sh 1G`). 43가지가 모두 5절의 한도 안이다.

| 서버 | rustc | Rattle | 한도 |
|---|---:|---:|---:|
| 답이 없음, 1바이트씩 흘리는 헤더, 본문, chunk, 1xx; 1초마다 리다이렉트 | 10.0~10.2초, 8 MB | 10.0~10.2초, 8 MB | 11초, 50 MB |
| 답이 없는 시트 하나 | 10.4초, 13 MB | 10.4초, 13 MB | 11초, 50 MB |
| 답이 없거나, 1초씩 걸리거나, 1바이트씩 흘리는 이미지 100개. 로컬 페이지에서도 | 30.0~30.2초, 13 MB | 30.0~30.2초, 13 MB | 31초, 100 MB |
| 끝없는 헤더, 1xx, 본문, chunk 확장; 자신으로 가는 리다이렉트 | 0.01초, 11 MB | 0.01초, 9 MB | 5초, 200 MB |
| 1바이트짜리 chunk가 끝없이 | 0.8초, 11 MB | 0.9초, 9 MB | 5초, 200 MB |
| 끝없는 이미지 하나 | 0.05초, 75 MB | 0.05초, 72 MB | 5초, 200 MB |
| 끝없는 이미지 100개(합 256 MB에서 끊음) | 0.4초, 75 MB | 0.5초, 72 MB | 31초, 200 MB |
| 1 MB 모자라게 끊기는 64 MB의 이미지 6,000개 | 2.1초, 77 MB | 2.0초, 76 MB | 5초, 200 MB |
| 1 MB 모자라게 끊기는 8 MB의 시트 5,000개 | 1.7초, 21 MB | 1.6초, 21 MB | 5초, 200 MB |
| 자신으로 가는 이미지 5,000개; 둘씩 새로 부르는 시트; 이미지 6,000개(요청 5,000개에서 멈춤) | 0.8초, 14 MB | 0.8초, 19 MB | 5초, 200 MB |
| 5절의 `Content-Length`와 chunk 크기 | 0.01초, 13 MB | 0.01초, 13 MB | 1초, 50 MB |

끊긴 본문도 받은 만큼 한도에 든다. 처음에는 세지 않아서, 검토에서 끊기는 이미지 6,000개로 30초 동안 약 50 GB를 받게 했다.

**권한.** 서버에서 온 페이지가 파일 22개를 17가지 방법(링크, `@import`, 이미지, `<base>`, `data:` 시트, 서버의 시트, 리다이렉트 한 번과 두 번 …)으로 불렀다. strace로 보면 두 빌드 모두 하나도 건드리지 않고 그 서버에만 연결한다. 같은 페이지를 파일로 주면 서버가 있어야 하는 5개를 뺀 17개를 읽는다. 로컬 페이지가 부른 서버의 시트도 파일을 하나도 건드리지 않는다. 공인 주소의 페이지는 주소를 값으로 준 단위 시험으로만 보았다: 리다이렉트, 시트의 `@import`, 두 가지 주소를 가진 이름, 범위의 경계.

**시험하지 않은 것.** 실제 이름 찾기(`localhost`만 썼다), 실제 인터넷의 서버, 답이 없는 주소가 앞에 있는 이름(시간을 나누는 것은 순수 함수로만 보았다).

### 8.6 검증 결과

구현하지 않은 사람이 `215c429`로 돌렸다. **M3를 닫는 데 막는 것은 없다.** 다만 5절의 표를 넘는 입력이 남아 있고(아래), 서버가 보낸 페이지를 그리는 시간과 메모리에는 전체 한도가 없다. 이 PC가 저전력 모드라 시간은 8.1~8.5절의 약 두 배로 나온다(같은 표가 21초에서 44초). 메모리는 비교할 수 있다.

**385쪽.** `7accdf7`의 빌드로, 루프백만 있는 이름공간에서 돌렸다. 그 가운데 16쪽을 strace로 보니 네트워크 호출이 0번이다. 죽거나 5초를 넘은 쪽은 없다. 가장 느린 것이 2.4초, 가장 큰 것이 563 MB다. 맞게 보이는 쪽(M2B 8.1절의 기준):

| | 전체 | 기사 | 문서 | 작업 |
|---|---:|---:|---:|---:|
| 8절에 적은 방법 그대로 | 226 (59 %) | 49 | 136 | 41 |
| 재는 도구의 잘못 둘을 고친 것 | 228 | 50 | 136 | 42 |
| 알고 있는 원인을 두 쪽에서 모두 뺀 것 | 353 (92 %) | 115 | 172 | 66 |

맞지 않는 쪽의 원인. "혼자"는 다른 원인을 모두 빼고 그것만 남겨 다시 그렸을 때 틀리는 쪽이다. 표에 없는 원인은 0쪽이나 1쪽이다.

| 원인 | 있는 쪽 | 혼자 | |
|---|---:|---:|---|
| 이미지가 없음 등 | 137 | 47 | 알고 있음 |
| 인라인 `<svg>` | 102 | 44 | 뺌 |
| 웹 글꼴 | 59 | 29 | 뺌 |
| `display: grid` | 52 | 20 | 뺌 |
| 폼 컨트롤의 모양 | 171 | 7 | 알고 있음 |
| `content: url()` | 63 | 7 | 알고 있음(M2B 2.4절) |
| `rtl` | 53 | 4 | 뺌 |
| `text-align: justify` | 24 | 4 | 알고 있음 |
| `<img align>`의 `middle` 등 | 15 | 4 | 알고 있음(M2B 2.4절) |
| **`<summary>`의 세모** | 11 | 3 | **새로 찾음** |
| 글꼴에 없는 사용자 영역 글자 | 20 | 3 | 알고 있음 |
| 목록 밖이나 빈 표가 든 `<li>` | – | 3 | 알고 있음(M2B 2.4절) |
| **`env()`** | 1 | 1 | **새로 찾음** |
| **`text-wrap`, `text-wrap-mode`** | 1 | 1 | **새로 찾음** |
| **내용의 폭이 음수인 flex** | – | 1 | **새로 찾음** |

그 밖의 아홉 쪽은 어느 글꼴에도 없는 한자 때문이다. 없는 글자의 네모가 Chrome과 폭이 다르다(다른 글꼴의 네모로 보인다, 추정).

새로 찾은 넷의 작은 페이지:

- `<details><summary>Title</summary>x</details>`: Chrome은 앞에 세모를 그리고 글이 16.9px 오른쪽에 있다. `ua.rs`가 `summary`를 그냥 블록으로 둔다.
- `<div style="padding-left: env(x, 20px)">`: 선언을 통째로 버린다. Chrome은 20px이다.
- `<div style="width: 60px; text-wrap: nowrap">one two three`: 줄이 나뉜다.
- `<div style="display:flex"><div style="display:flex; padding-left:20px"><i style="margin:0 -4px"></i></div>word`: word가 8px 왼쪽에 있다. `intrinsic.rs`의 `flex_widths`가 돌려주는 폭을 0에서 막으면 된다(한 줄).

**5절의 표.** LINK, IMPORT, URL, HTTP의 입력은 하나를 빼고 두 빌드 모두 한도 안이다. HTTP는 서버 34가지로 했다: 답이 없는 서버 10.0~10.4초와 8 MB, 느린 이미지 100개 30.0~30.3초와 13 MB. 두 가지를 모두 하는 서버(문서 9초)는 39초까지 끈다. 넘은 것과, 전부터 넘는다고 알던 것(너비 100px):

| 입력 | rustc | Rattle `-O3` | 어디서 | 고치는 크기 |
|---|---:|---:|---|---|
| 값 하나가 8 MB인 시트 | 2.2초, 1,057 MB | 1.6초, 997 MB | 토큰과 `font-family`의 목록 | 한도를 적음 |
| `.a`만 8 MB인 시트 | 1.3초, 761 MB | 0.9초, 633 MB | 토큰과 `complex_selector` | 한도를 적음 |
| `@import 'x'` 뒤에 `(` 8 MB | 8.4초, 673 MB | 8.7초, 664 MB | `media.rs`의 `in_parens`가 32겹마다 끝까지 훑음 | 몇 줄 |
| 8 MB의 `x`, 낱말, `<`, 한글 | 4.5~7.2초, 726 MB | 4.8~7.7초, 712 MB | 글자마다 `Word`를 만드는 줄 배치 | 한도를 적음 |
| 8 MB의 0x80(`windows-1252`) | 9.1초, 1.5 GB에서 죽음 | 11.2초, 1,460 MB | 같음. 풀면 24 MB가 된다 | 푼 글에도 8 MB: 2~3줄 |
| 홀수 UTF-16, 8 MB의 `x` / `<b>x` | 3.6초, 294 MB / 7.6초, 1,326 MB | 3.8초, 289 MB / 7.2초, 1,308 MB | 인코딩이 아니라 DOM과 줄 | 한도를 적음 |
| `<table><tr><td>` 10만 번 | 45초, 432 MB | 41초, 470 MB | `layout_table`이 셀을 재고 놓으며 겹마다 되풀이 | 폭마다 기억: 20~40줄 |
| `content` 1 MB, `<p>` 1만 개 | 2.4초, 570 MB | 2.7초, 563 MB | 생성된 글 4 MB의 줄 배치 | `MAX_TEXTS`를 1 MB로: 한 줄 |
| `<base href=a/>` 100만 개(14 MB, 파일로만) | 1.1초, 416 MB | 0.8초, 363 MB | 노드 100만 개의 값 | 두어도 됨 |

`<base>`를 빼면 모두 서버가 보낼 수 있다. 새로 해 본 것 가운데 더 센 것도 있다. 모두 8 MB 안이고 그리는 쪽의 일이다:

| 입력 | rustc | Rattle `-O3` |
|---|---:|---:|
| `p:nth-child(…)` 규칙 10만 개와 `<p>` 10만 개(3.4 MB) | 60초에 끊음 | 60초에 끊음 |
| `[a*=…]` 규칙 1만 개와 1 MB의 속성(1.2 MB) | 39초 | 13초 |
| `<p>x`, `<b>x`, `<li>x`, `<br>`, `<input>`으로 8 MB | 거의 모두 1.5 GB에서 죽음 | 1.5 GB에서 죽음 |

앞의 둘은 크기의 제곱으로 늘어나므로, 시트와 문서를 8 MB로 막아도 몇 분이 걸릴 수 있다. 규칙 수와 요소 수의 곱에 한도를 두거나 그리기 전체에 시각의 한도를 두어야 막힌다.

**권한.** 2.1절의 규칙을 11가지 묶음으로 깨 보았고(역슬래시, CSS 이스케이프, `data:` 안의 시트, `0.0.0.0`과 16진수·8진수 주소, 전각 숫자, 끝의 점, 두 주소를 가진 이름, 리다이렉트) 두 빌드 모두 하나도 뚫리지 않았다. 공인 주소의 페이지는 `::1`을 공인으로 본 따로 만든 빌드로 보았다. 요청에는 `Host`, `User-Agent`, `Accept`, `Accept-Encoding`, `Connection`만 있다.

**시험하지 않은 것.** 실제 인터넷과 이름 찾기, `7accdf7`의 Rattle 빌드로 그린 385쪽(rustc 빌드만 썼다).

### 8.7 검증 뒤에 고친 것

8.6절에서 고치기로 한 여덟 가지다. 8.6절의 표는 잰 그대로 둔다. 셀렉터 수와 요소 수의 곱, 그리기 전체의 시각에는 여전히 한도가 없다.

**시간과 메모리.** 같은 PC에서 고치기 전(`463cd57`)과 뒤를 잰 것이다. 뒤 칸은 rustc / Rattle.

| 입력 | 너비 | 전, rustc | 뒤 |
|---|---:|---:|---:|
| `<table><tr><td>` 10만 번 | 100 | 44.3초, 432 MB | 2.3초, 439 MB / 2.1초, 458 MB |
| | 800 | 45.6초, 471 MB | 2.8초, 478 MB / 3.0초, 511 MB |
| `@import 'x'` 뒤에 `(` 8 MB | 100 | 8.4초, 673 MB | 1.1초, 737 MB / 1.1초, 728 MB |
| | 800 | 9.1초, 672 MB | 1.0초, 737 MB / 1.0초, 728 MB |
| 서버가 보낸 8 MB의 0x80(`windows-1252`) | 100 | 9.2초, 1.5 GB에서 죽음 | 0.1초, 35 MB / 0.1초, 33 MB, 오류 |
| | 800 | 10.4초, 1,296 MB | 0.1초, 34 MB / 0.1초, 33 MB, 오류 |
| `content` 1 MB, `<p>` 1만 개 | 100 | 2.5초, 570 MB | 0.8초, 165 MB / 0.9초, 177 MB |
| | 800 | 3.0초, 538 MB | 1.5초, 349 MB / 1.5초, 387 MB |

- 앞의 둘은 줄었지만 5절의 한도(2초에 400 MB, 2초에 300 MB)는 아직 넘는다. 표는 DOM과 상자의 메모리, 괄호는 토큰의 메모리다. 괄호는 블록의 끝을 적어 두느라 64 MB를 더 쓴다.
- 셀은 `Memo::measured`에 남겨 표가 몇 겹이든 한 번만 잰다(PLAN-M2B의 약속 14는 쓰지 않는다고 했다).
- 시트에도 같은 구멍이 있어 함께 막았다. 푼 글이 남은 한도보다 큰 시트는 없는 것으로 본다. 로컬 페이지에는 여전히 한도가 없다.
- 생성된 글의 1 MB는 폼 컨트롤이 보이는 글에도 걸린다. `<textarea>`의 줄은 한 페이지에 약 6만 5천이다.

**새로 찾은 넷.** Chrome으로 재고 `tests/fixtures/m3/after.html`에 모았다. 이 페이지에서 Chrome과 다른 것은 세모 둘의 가장자리 58픽셀뿐이다.

- `<summary>`: 닫힌 것과 열린 것의 세모와 그 자리(글자 크기의 1.06배). `<details>`의 첫 `<summary>`에만 있고, `list-style: none`, `display: block`, `list-style-position: outside`, 그리고 글이 없는 `content`(`''`, `none`)를 가진 `summary::marker`가 없앤다. `::marker`의 `display`와 `::-webkit-details-marker`는 Chrome 159도 보지 않는다(측정). 테두리로 그려서 Chrome보다 가장자리가 거칠다. `<details>` 10만 개는 1.28초, 270 MB에서 1.59초, 389 MB가 되었다(리뷰의 측정): 세모마다 상자가 하나 는다.
- `env()`: `safe-area-*`와 `keyboard-inset-*`는 0px, `preferred-text-scale`은 1이다(데스크톱의 Chrome). 나머지는 대신할 값을 쓰고, 그것이 없으면 계산할 때 무효다.
- `text-wrap`과 `text-wrap-mode`는 `white-space`의 반쪽이고 나중 것이 이긴다. `balance`, `pretty`, `stable`은 `wrap`과 같다.
- 내용의 폭이 음수인 flex 컨테이너의 폭은 0이다.

**남긴 것.**

- `<summary>`의 다른 마커: `list-style: inside`의 `disc`는 Chrome에서 글을 22px 밀고, 우리에게는 없다.
- `outside`일 때 Chrome이 상자의 왼쪽 밖에 그리는 세모나 점. `<details>`의 왼쪽에 자리가 있으면 보인다.
- `summary::marker`의 글(`content: 'a'`): Chrome은 그 글을 보이고, 우리는 아무것도 보이지 않는다. 색과 글꼴 같은 다른 속성은 걸리지 않는다. `var()`로 온 `none`은 세모를 없애지 못한다.
- `disclosure-open`이라는 낱말과, 닫힌 것의 세모를 열린 `<details>`에 쓰는 것. 세모의 방향은 `open`만 정한다.
- 페이지가 적은 `display: list-item`, `text-wrap-style`과 `white-space-collapse`.
- `env(x 1e0, 9px)`와 `env(x 1.0, 9px)`는 Chrome에서 무효이고 우리에게는 9px이다. 토크나이저가 정수를 구별하지 않는다.

새로 본 것: `<details>` 안 마지막 것의 아래 여백이 Chrome에서는 안에 남고 우리는 밖으로 나간다.
