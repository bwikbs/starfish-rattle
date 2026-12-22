# Rattle 분석: starfish-rs → Rattle 포팅을 위한 실무 가이드

- 대상: Rattle 저장소 `refs/rattle` (커밋 `3237c1496`, "Initial release"). 아래 경로는 모두 이 저장소 루트 기준이다.
- 작성 방식: 컴파일러(`rattle/build/rattle`)가 아직 없어 **아무것도 컴파일해 보지 못했다.** 전부 문서와 소스를 읽어서 쓴 것이다. 읽은 것이 아니라 조합·추론한 내용은 **(추정)** 으로 표시했다. 문서와 소스가 다르면 소스를 따랐고 차이를 적었다.
- 검색 주의: `rattle/library/**` 의 파일 253개가 `rattle/library/third_party/rust/...` 로 가는 심볼릭 링크다. `grep -r` 은 링크를 따라가지 않아 `fn chars` 같은 정의를 못 찾는다. **반드시 `grep -R` 또는 `rg -L`** 을 쓴다 (`skills/rattle/SKILL.md:210` 도 같은 경고).
- 환경 차이: 작업 지시에는 rustc 1.99 라고 되어 있으나 이 PC의 `rustc --version` 은 **1.95.0** 이다. 아래 권고는 1.95 기준으로도 성립한다(edition 2024, let-chains 는 1.88부터 안정).

---

## 0. 먼저 알아야 할 결론 다섯 가지

1. **Rattle 에는 방언이 둘 있다.** "plain Rattle"(`.rt` 파일)은 `+`, `[i]`, `as`, 부동소수 연산이 전부 증명 의무이고 런타임 검사가 없다. **"Rust 방언"**(`.rs` 파일, 또는 `.rt` 파일 맨 위의 `#![dialect(Rust)]`)은 overflow·0 나눗셈·범위 밖 shift·잘못된 인덱스가 **panic(=abort)** 하고, 정수 캐스트는 잘라내고, float→int 캐스트는 saturate 하고, NaN 을 허용하고, 타입에 `derive(Drop)` 이 필요 없다 (`rattle/tests/dialect/README.md:3`). 방언은 컴파일러 앞단의 문법 설탕이고, 같은 MIR·같은 백엔드로 간다 (`rattle/tests/dialect/README.md:5`).
2. **포팅은 Rust 방언 `.rs` 파일로 시작한다.** 평범한 Rust 코드(`chars().filter().collect::<String>()`, `HashMap`, `println!`, `#[derive(Debug)]`)가 그대로 받아들여진다 (`rattle/tests/first_programs/word_frequency/src/main.rt`, `rattle/examples/ray_tracer/demo/src/main.rt`, `.../demo/src/save.rs`). plain Rattle 은 증명할 가치가 있는 작은 모듈에만 쓴다.
3. **`.rs` 파일은 rustc 로도 컴파일된다.** `.rs` 안에는 계약·ghost 코드를 쓸 수 없으므로(`rattle/tests/dialect/README.md:12`) Rattle 전용 문법이 들어갈 자리가 없다. 따라서 같은 소스 트리에 `Cargo.toml` 을 두고 **컴파일러가 나오기 전에도, 나온 뒤에도 `cargo check` / `cargo test` 로 검증**할 수 있다. (5장)
4. **Bazel 없이 되는 것은 `--unproved` 빌드뿐이다.** `rattle build --unproved` 는 Bazel 이 필요 없다 (`rattle/docs/GUIDE.md:33`, `rattle/docs/REFERENCE.md:52`). 증명 검사(verdict), `#[test]` 실행 규칙, 증분 증명 루프(`.dev`)는 Bazel 규칙이 조립한다. (4장)
5. **`--unproved` 는 보증이 0 이다.** "Rattle makes no guarantees for these builds, even for safe code" (`rattle/docs/GUIDE.md:33`, `rattle/README.md:42`). 다만 Rust 방언 코드는 연산 검사가 코드로 들어가므로(`checked_operations`, `rattle/tests/dialect/README.md:54-57`) 런타임 동작은 Rust 디버그 빌드에 가깝다. plain Rattle 코드의 unproved 빌드는 인덱스·overflow 검사가 **없다** (`skills/rattle/references/large.md:6`).

---

## 1. Rust → Rattle 포팅 가이드

표의 "방언" 열은 `.rs` 파일 / `#![dialect(Rust)]` 모듈, "plain" 열은 일반 `.rt` 파일이다. 대부분의 starfish 코드는 "방언" 열만 보면 된다.

### 1.1 한눈에 보는 차이

| 주제 | Rust | Rattle 방언 (`.rs`) | plain Rattle (`.rt`) | 근거 |
|---|---|---|---|---|
| 스코프를 벗어나는 값 | 자동 drop | 선언한 타입은 자동 drop (Rust 와 같음) | **선형 타입이 기본.** `#[derive(Drop)]` 없으면 스코프 이탈이 에러. 제네릭은 `T: Drop` 필요 | `rattle/docs/GUIDE.md:213-232`, dialect README:43-49 |
| `a + b`, `a - b`, `a * b`, `-a` | debug: panic, release: wrap | overflow 시 abort | 증명 의무, 런타임 검사 없음 | `rattle/docs/GUIDE.md:197-211`, dialect README:54 |
| `a / b`, `a % b` | 0 이면 panic | abort | 증명 의무 | 같음 |
| `a << n` | debug panic | abort | 증명 의무 | 같음 |
| `a[i]`, `&a[i..j]` | panic | abort (`s.get(i..j).unwrap()` 로 변환) | 증명 의무 | dialect README:54-55 |
| `n as u8` (정수) | 잘라냄 | 잘라냄 | "값이 들어맞는다" 증명 의무 | dialect README:57 |
| `x as i32` (float→int) | saturate | saturate | 증명 의무. 대안 `num::casts::FloatCast` | dialect README:3, `rattle/docs/REFERENCE.md:411` |
| float 연산 | NaN 가능 | NaN 가능 | 결과가 NaN 이 아님을 증명. NaN 허용은 `MaybeNan<f64>` | `rattle/docs/REFERENCE.md:409-413` |
| panic | unwind | **abort (SIGILL), destructor 안 돎** | 같음 | `rattle/docs/REFERENCE.md:436-440` |
| 스택 overflow | SIGSEGV + 메시지 | **메시지 없이 SIGTRAP** | 같음 | 같음 |
| `str`, `[T]`, `dyn Trait` | unsized 타입 | 타입이 아님. `&str`, `&[T]`, `Box<dyn T>` 가 2워드 구조체. `?Sized` 는 문법만 허용 | 타입이 아님 | `rattle/docs/GUIDE.md:244-246`, dialect README:85-91 |
| 제네릭 | monomorphization | 한 번만 컴파일될 수 있음(Swift 식). 특수화는 최적화 | 같음 | `rattle/docs/GUIDE.md:238-242` |
| `PartialEq`/`Ord`/`Hash` | 법칙 없음 | 법칙 없는 `Loose*` 로 바뀜. `HashMap` 등도 "loose" 버전 | 법칙 증명 필요 (`specs/Impls.antt`, `proofs/Impls.antt`) | dialect README:64, 71-83 |
| `Mutex::lock()` | `Result` | `Result` (항상 `Ok`) | `Result` 없음, 가드 바로 반환 | `rattle/library/std/README.md:143, 145` |
| `main` 반환 | `()`, `Result`, `ExitCode` | `()`, `!`, `u8`, `ExitCode`, `Result` | 같음 | `rattle/library/std/README.md:111` |
| `println!` | 어디서나 | 루트가 `.rs` 면 어디서나 | `#[unconfined]` 함수에서만 | `rattle/docs/GUIDE.md:97-99`, dialect README:13, 67 |
| `cfg` | 전부 | `cfg`, `cfg_attr`, `cfg!` 가능 | **`cfg(test)` 만** | dialect README:21 |
| lint 속성 | 동작 | `allow`/`deny`/`forbid` 는 지워짐(린트 없음) | 같음 | dialect README:29 |
| proc macro, build.rs, 패키지 매니저 | 있음 | **없음** | 없음 | `rattle/docs/GUIDE.md:277` |
| `static mut`, `union`, `repr(packed)`, enum 의 `repr(C)`, `asm!`, `core::arch`, `include_bytes!` | 있음 | **없음** | 없음 | `rattle/docs/GUIDE.md:277`, `rattle/docs/REFERENCE.md:520` |
| `include_str!` | 있음 | 있음(크레이트 루트 폴더 안의 UTF-8 파일, 경로는 매크로에서 올 수 없음) | 같음 | `rattle/compiler/syntax/expand/src/lib.rt:117-119`, dialect README:224 |
| 프로세스 실행(`Command`) | 있음 | **없음** | 없음 | `rattle/library/std/README.md:122` |

### 1.2 정수 산술

방언에서는 할 일이 없다. Rust 와 달리 **release 에서도 overflow 가 abort** 라는 점만 다르다. starfish-rs 는 `.saturating_` 60여 곳, `.checked_`·`.wrapping_` 소수를 이미 쓰고 있고 그대로 동작한다.

plain Rattle 에서 overflow 없음을 증명할 수 없을 때 쓰는 것 (`grep -Rho 'fn (checked|wrapping|saturating|overflowing|strict|unchecked)_[a-z_0-9]+' rattle/library/core/src/num` 로 확인):

| 계열 | 있는 메서드 | 의미 |
|---|---|---|
| `checked_*` | `add sub mul neg abs pow shl shr div rem next_power_of_two add_unsigned sub_unsigned` | `Option` |
| `wrapping_*` | `add sub mul neg abs shl shr div add_unsigned sub_unsigned` | 2의 보수 wrap |
| `saturating_*` | `add sub mul neg abs pow add_unsigned sub_unsigned` | 포화 |
| `overflowing_*` | `add sub mul neg abs shl shr …` | `(값, bool)` |
| `strict_*` | `add sub mul neg abs shl shr …` | overflow 시 `abort("a strict operation overflowed")` — plain Rattle 에서 "증명 대신 런타임 검사"를 원할 때 (`rattle/library/core/src/num/signed/arithmetic.rt:130-138`) |
| `unchecked_*` | `add sub mul neg shl shr` | `requires` 있음, 쓰지 말 것 |

`div_euclid`, `rem_euclid`, `abs_diff`, `pow`, `leading_zeros`, `from_str_radix`, `to_le_bytes`/`from_be_bytes`, `u128`/`i128` 도 있다. `Wrapping<T>`, `Saturating<T>`, `NonZero` 도 있다 (`rattle/library/core/README.md:180`).

가장 싼 탈출구: **그 모듈만 `#![dialect(Rust)]`** 로 둔다. 방언 코드도 나중에 증명할 수 있다 — "A proof learns when an integer operator panics, and what it returns" (dialect README:152).

```rattle
// rattle/library/core/src/num/signed/arithmetic.rt:130 (요약)
pub const fn strict_add(self, other: $T) -> $T
    ensures { result ≡ self +ℤ other }
    panics_only_if { ... ¬ specs.int.Fits bits (self +ℤ other) }
```

### 1.3 슬라이스 / Vec 인덱싱

- 방언: `v[i]`, `&s[a..b]` 는 검사 후 abort. `get`, `get_mut`, `first`, `last`, `split_at`, `split_first`, `chunks`, `windows`, `binary_search*`, `sort*`, `retain`, `dedup*`, `drain`, `truncate`, `swap_remove`, `extend_from_slice`, `split_off`, `copy_from_slice` 모두 있다(정의 확인: `grep -Rnw "fn NAME" rattle/library/{core,alloc,std}/src`).
- plain: `v[i]` 는 범위 증명 의무. 증명하기 싫으면 `v.get(i)` 로 `Option` 을 받는다.
- **함정 (unproved 빌드에서 메모리 오염 가능):** `std::vec`, `alloc::vec`, `core::slot`, `core::slice`, `std::alloc`, `std::io`, `std::os::linux` 에는 `at`, `extend_from_own` 같은 **검사 없는 함수**가 있다. `use std::vec::*` 같은 glob 은 내 함수를 가리고 범위 밖을 읽을 수 있다. `SliceIndex` 를 스코프에 두면 그 `index`/`get` 이 먼저 잡히고 `index` 는 범위를 검사하지 않는다 (dialect README:140). → **위 모듈들을 glob import 하지 않는다.**
- `rows[i][j]` 에서 인덱스 식이 `rows` 를 바꾸면 방언에서도 goal 이 남는다 (dialect README:69). 인덱스를 먼저 `let` 으로 뽑는다.
- `Vec` 을 `for x in &v` 로 도는 것은 `Global` 할당자에서만 된다(기본값이므로 보통 문제 없음, `rattle/library/std/README.md:159`).

### 1.4 캐스트

- 방언: `as` 는 Rust 와 같다(`lossy_casts`, dialect README:57). 단 **상수·static 안에서는** Rattle 의 연산자·인덱스 규칙이 남는다 (dialect README:69). 상수식의 산술은 goal 과 답이 같이 나오지만 `usize`/`isize` shift 는 예외.
- plain: `n as u8` 은 "들어맞는다" 증명. `#![targets("x86_64-linux")]` 가 없으면 `usize` 가 32비트일 때도 성립해야 한다 (`rattle/docs/GUIDE.md:208`, `skills/rattle/SKILL.md:36`). plain 크레이트 루트에는 항상 이 줄을 넣는다.
- 안전한 대안: `u8::try_from(n)`, `From`, `num::casts::FloatCast::cast` (float↔int 포화, 전제조건 없음, `rattle/library/core/src/num/casts.rt:10-15`).
- 포인터 캐스트: 대상 타입을 `_` 로 남기는 raw 포인터 캐스트, 함수를 숫자/포인터로 바꾸는 캐스트는 거부된다 (dialect README:184-185).

### 1.5 부동소수 (layout·paint 에 중요)

`f32`/`f64` 양쪽에 다음이 **있다** (`rattle/library/core/src/num/floats.rt:20-199`, `float_values.rt`, `partial.rt:12`, `elementary/*.rt`):

- 기본: `abs sqrt floor ceil round round_ties_even trunc fract recip min max clamp copysign signum mul_add is_nan is_finite is_infinite to_bits from_bits to_degrees to_radians total_cmp div_euclid rem_euclid midpoint`
- 초등함수: `sin cos tan sin_cos asin acos atan atan2 exp exp2 exp_m1 ln log log2 log10 ln_1p sinh cosh tanh asinh acosh atanh powf powi cbrt hypot` (`f64`: `elementary/{trig,arc,exp,log,power,powi,roots}.rt`, `f32`: `elementary/narrow.rt` — `f64` 로 넓혀 계산 후 좁힘)
- 파싱/출력: `"1.5".parse::<f32>()`, `{}` / `{:.2}` 포맷 (`rattle/library/core/src/str/parse_float`, `print_float`; 사용례 `word_frequency/src/main.rt` 의 `{:.2}`)

주의점:

- **초등함수는 "항상 가장 가까운 float" 가 아니다.** 참값의 2^-56(f32 는 2^-52) 이내 수에 가장 가까운 float 임이 증명되어 있다 (`rattle/library/core/README.md:186`). glibc/Rust libm 과 마지막 비트가 다를 수 있다 → starfish-rs 와 픽셀 단위 비교 시 `sin`/`cos`/`powf` 경로에서 1 LSB 차이가 날 수 있다. (추정: 실제 차이 빈도는 컴파일러가 나온 뒤 측정)
- plain Rattle 에서는 `f64` 연산자와 `f64::sqrt` 가 "NaN 아님" 증명 의무다. 방언 밖에서 `f32::sqrt`, `ln` 등은 전제조건이 없고 NaN 을 낼 수 있다 (`rattle/library/core/README.md:196`). float 인자는 NaN 일 수 있으므로 기본 tactic 은 `a * 2.0` 도 증명 못 한다 (`rattle/docs/REFERENCE.md:413`). → **layout·paint 의 float 코드는 방언으로 쓴다.** plain 에서 꼭 써야 하면 `std::num::MaybeNan<f32>` (연산자·비교·`Default` 있음, `rattle/library/core/README.md:181`).
- 방언에서도 상수/static 에서 NaN 을 만드는 캐스트·`%` 는 거부된다 (dialect README:178).
- NaN 인 상수는 패턴으로 쓰면 아무것도 매치하지 않는다 (dialect README:292).
- `Simd<T, N>` 이 있다(연산자 증명 불필요, `rattle/docs/GUIDE.md:260-262`). `core::arch` 는 없다.

### 1.6 소유권, Drop, 선형 타입 (plain 에서만 문제)

```rattle
// rattle/docs/GUIDE.md:223-228
#[derive(Drop)]
struct Pause {
    is_over: bool,
}
```

- plain 에서 struct/enum/타입 매개변수/클로저 매개변수/`dyn` 은 `Drop` 이나 `Copy` 가 아니면 스코프를 벗어날 수 없다. `#[derive(Drop)]`, `T: Drop`, `impl Fn(u8) + Drop`, `Box<dyn S + Drop>` 를 쓴다 (`skills/rattle/SKILL.md:214`).
- 선형 값은 모든 필드를 이름 붙인 패턴으로 소비한다. `match` 는 각 arm 이 선형 필드를 가져가야 하며 panic 하는 arm 도 `Some(_rest) => unreachable!()` 로 쓴다. `for` 는 이터레이터를 drop 하므로 선형 아이템은 `while let` 으로 꺼낸다 (`rattle/docs/REFERENCE.md:417-419`).
- 소멸자는 `fn drop(&mut self) { .. }`. 소멸자가 있는 타입에서는 필드를 move 할 수 없다 → `mem::take`, `Option`, `ManuallyDrop` (`rattle/docs/REFERENCE.md:432`). 이 점은 방언에서도 같다.
- **재귀 타입의 derived drop 은 재귀한다.** `exprc` 는 그래서 `Expr` 에 `Drop` 을 주지 않고 `free()` 로 소비한다 (`rattle/examples/exprc/src/expr.rt:26-31`). 깊은 `Box` 트리는 drop 에서 스택이 넘칠 수 있다(SIGTRAP, 메시지 없음) → DOM·box tree 는 arena 로 둔다(1.9).
- 방언에서도 Rattle 의 선형 타입은 선형으로 남는다. Rattle 트레이트 메서드의 매개변수도 그렇다 (dialect README:177).
- `Drop` bound 를 impl 에 쓰는 것은 방언에서 거부된다("거기서는 모든 타입이 Drop") (dialect README:189).

### 1.7 트레이트, 제네릭, 클로저, 이터레이터, `dyn`

방언에서는 대부분 Rust 그대로다. 암묵적으로 붙는 것: `<T: Iterator>` → `T: Drop`, `T::Item: Drop`; `<F: Fn()>` / `dyn Fn()` → `+ Unconditional` (호출에 goal 없음); `trait A: Debug` → `dyn A` 가 `Debug` (dialect README:43-53).

방언에서도 걸리는 것 (dialect README:162-264 "Limits" 중 starfish 가 밟을 만한 것):

- **`impl Trait for dyn A`, `impl PartialEq<str> for ..` 처럼 `str`/슬라이스/`dyn` 을 트레이트 인자로 쓰는 impl** — 거부. 참조나 `Box` 에 대해 쓴다 (README:231). `impl A for str` / `for [T]` 는 되지만 "어떤 bound 도 만족하지 않는다"(메서드 호출·경로로만 사용, README:91).
- **제네릭 매개변수에 의존하는 상수** (`const MASK: usize = N - 1`, 제네릭 impl 의 `const ZERO: Self`) — 함수로 바꾼다 (README:239).
- **`const` 를 가진 트레이트**: `const N: usize;` 는 `fn N() -> usize;` 로 바뀐다 (README:58).
- **이터레이터 impl 은 `next` 외에 `size_hint`, `nth`, `nth_back`, `count`, `last` 만 override** 가능 (`rattle/docs/REFERENCE.md:512`). `fold` 등 `final` 메서드 override 는 거부 (README:237). `count`/`last`/`nth`/`nth_back` override 는 증명 goal 을 남기므로 **override 하지 않는다** (README:151).
- `clone_from` 을 직접 쓰는 것 거부 (README:173).
- 이름 붙인 iterator 타입 일부(`btree_set::Union`, `hash_set::ExtractIf`)는 이름을 쓸 수 없다 → `impl Iterator` (README:211).
- 반환 `impl Trait` 은 중첩하면 크기가 곱으로 는다: 이터레이터를 받는 것 약 12단, 클로저 약 9단 (`rattle/docs/REFERENCE.md:504`). 긴 어댑터 체인을 함수 경계 너머로 넘기지 않는다.
- `dyn` 하나에 트레이트 16개까지(Drop 포함) (`rattle/docs/REFERENCE.md:507`).
- `dyn` 을 통한 **제네릭 메서드 호출은 증명 생성 불가** (`rattle/compiler/proving/proof-terms/README.md` "Calling through a `dyn`"). unproved 빌드에서는 무관하나 나중에 증명하려면 피한다.
- 한 방언의 `dyn A` 를 다른 방언의 `dyn A` 로 넘길 수 없다 (README:242). → **`dyn` 을 주고받는 크레이트들은 같은 방언으로 통일**한다.
- 타입 깊이 한도 128 (`--max-type-depth`). 제네릭 재귀가 타입을 키우면 **런타임에 abort** 한다 (`rattle/docs/GUIDE.md:242`, `rattle/docs/REFERENCE.md:446-448`).

**메서드 조회 함정 (가장 위험, 경고 없음)** — "a call takes the first method that fits, by Rattle's types and Rattle's library ... nothing warns of it yet" (README:95). 대표:

- 라이브러리의 추가 메서드가 내 트레이트 메서드보다 먼저 잡힌다: `Vec::try_push`, `File::close`, `dyn Error` 의 `is`/downcast 류 (README:97).
- 라이브러리에 흔한 impl 이 없으면 조용히 다른 것이 잡힌다. 예: **`String` 은 `Deref` 도 `Index<RangeFull>` 도 아니다** (`DerefStr` 임, `rattle/library/std/src/string.rt:285`) (README:100).
- `clone`/`to_owned` 가 `Clone` 없는 라이브러리 타입의 **참조를 복사**한다 (README:103).
- `as_ref`/`as_mut` on `Box`, `as_ref` on `Rc`/`Arc` 는 라이브러리 자체 메서드 (README:125).
- `std::io` 에 `read`, `write` 자유 함수가 있어 `io` 와 `fs` 를 둘 다 glob 하면 모호 (README:139).
- 확실히 하려면 **`Trait::name(&value)` 형태로 호출**한다 (README:95).

plain Rattle 추가 사항: impl 은 clause 를 추가할 수 없고(트레이트에 ghost 멤버로) (`skills/rattle/SKILL.md:218`), `F: Fn(u8)` 호출은 클로저의 `requires` 증명이 필요(또는 `F: Unconditional`) (`rattle/docs/GUIDE.md:268`), `impl Ord for Point as ByX` 같은 named impl 이 있다 (`rattle/docs/REFERENCE.md:509`).

### 1.8 `Box` / `Rc` / `Weak` / `RefCell` / `Cell`

전부 **있다**.

| 타입 | 확인한 API | 위치 |
|---|---|---|
| `Rc<T>` | `new as_ref into_inner try_unwrap get_mut make_mut unwrap_or_clone downgrade strong_count weak_count as_ptr ptr_eq` | `rattle/library/std/src/rc.rt:43-135`, `rc/counts.rt:27-43` |
| `rc::Weak<T>` | `new upgrade strong_count weak_count ptr_eq as_ptr` | `rattle/library/std/src/rc/weak.rt:62-123` |
| `RefCell<T>` | `new into_inner get_mut try_borrow try_borrow_mut borrow borrow_mut replace replace_with swap take`, `Ref::map/filter_map`, `RefMut::map/map_split` | `rattle/library/core/src/cell/ref_cell.rt:45-227` |
| `Cell<T>` | `new from_mut into_inner get_mut as_ptr swap replace set take get update` | `rattle/library/core/src/cell/plain_cell.rt:28-98` |
| `OnceCell`, `LazyCell` | `get get_or_init set take …` | `rattle/library/core/src/cell/once_cell.rt`, `lazy_cell.rt` |
| `Arc`, `Mutex`, `RwLock`, `Condvar`, `Once`, `OnceLock`, `LazyLock`, `Barrier`, atomics | 있음 | `rattle/library/std/src/sync*` |

제약 (`rattle/library/std/README.md:72-82`, dialect README):

- `Rc`/`Arc` 의 `==` 는 포인터가 같아도 내용을 비교한다 → **순환 값은 스택 overflow**. 부모 포인터를 `Rc` 로 엮은 트리에 `==` 금지.
- `Rc::new_cyclic`, `increment_strong_count` 없음. `Rc<dyn T>` 는 별도 타입 `RcDyn`, `Weak<dyn A>` upcast 불가(README:262), `Rc<[T]>`/`Rc<str>` 는 `RcSlice`/`RcStr` 로 블록 2개.
- `RefMut::filter_map` 없음 (dialect README:213). `dyn` 을 담는 cell 은 `Box`/`&mut` 로 감쌀 수 없고 cell 안의 cell, `Ref::map` 불가 (`std/README.md:80`).
- `Box` 필드 move, `Box` 의 두 필드 동시 대여에 제약이 많다 (dialect README:165, 170-171). 회피: `let value = &mut *boxed;` 로 한 번 빌린 뒤 필드를 쓴다.
- `Cell`, `&mut` 를 캡처하는 클로저, `dyn`, iterator 체인, match guard 는 **증명이 어렵다** (`skills/rattle/SKILL.md:216`).

**DOM 트리 권고:** starfish-rs 의 `starfish-dom` 은 이미 `pub struct NodeId(u32)` + 벡터 arena 방식이고(`refs/starfish-rs/crates/dom/src/lib.rs:4,26`) `Rc`/`Weak` 를 쓰지 않는다. **그 구조를 그대로 유지한다.** 이것이 Rattle 문서가 권하는 방식이기도 하다 — "use indices, `split_at_mut`, `Simd`, `std::slot` ... or the library's collections" (`skills/rattle/SKILL.md:217`). `Rc<RefCell<..>>` 는 style(33)/paint(35)/engine(13) 등에 흩어져 있는데 방언에서는 그대로 옮겨도 되지만, 나중에 증명할 모듈에는 들이지 않는다.

참고로 `rattle/library/arena`, `rattle/library/bump` 는 **할당자**(Arena/bump allocator)이지 typed-arena 컬렉션이 아니다 (`rattle/library/arena/README.md`).

### 1.9 `String` / `&str` / `char` / UTF-8

- 있는 것: `chars char_indices bytes split_whitespace lines split splitn rsplit split_once find rfind replace trim* strip_prefix strip_suffix starts_with ends_with to_lowercase to_uppercase to_ascii_lowercase eq_ignore_ascii_case is_char_boundary parse`, `String::{from_utf8, from_utf8_lossy, push_str, as_str, as_bytes, drain, …}`, `char::{from_u32, to_digit, len_utf8, encode_utf8, is_alphabetic, is_whitespace, is_ascii_*}`, UTF-16, escape (`rattle/library/core/src/str/`, `core/src/char/`, `std/src/string*`).
- `&str` 는 구조체이고 `str` 은 타입이 아니다. `&P` (`P: ?Sized`) 로 넘기는 것은 라이브러리 트레이트 bound 에 한해 허용 (dialect README:89). `primitive::str` 불가 (README:228). `ref all` on `str` 불가 (README:203).
- `&str` 의 `String` 을 만드는 메서드와 `join` 은 prelude 의 트레이트에서 온다 (`std/README.md:93`). 내 트레이트에 `to_string` 이 있으면 모호해질 수 있다 (dialect README:137).
- `String` 은 `Deref` 가 아니다(위 1.7). `&parcel.label` → `&str` 강제 변환이 안 되는 경우 `&*x` 로 쓴다 (README:172).
- 클로저 매개변수가 텍스트/슬라이스면 타입을 적는다: `|word: &str|` (README:218).
- `Cow<'a, str>` 있음. `Cow` 와 `Borrow` 는 참조를 매개변수로 받는다(`Borrow<&str>`) — plain 한정, 방언은 자체 `Borrow` (`std/README.md:94, 170`).
- Unicode 대소문자 변환은 ASCII 밖에서는 "반환한다"만 보장 (`std/README.md:34`) — 증명 관점. 동작은 구현되어 있다.
- `char` 는 niche 가 없어 `Option<char>` 가 8바이트 (dialect README:270). 토크나이저의 `Option<char>` 큰 배열은 메모리가 Rust 의 2배.
- 계약에서는 `&str`/`String`/`char` 가 "바이트 리스트"와 `ℕ` 로 보인다 (`skills/rattle/SKILL.md:149`).

### 1.10 컬렉션

`Vec`, `VecDeque`, `LinkedList`, `BinaryHeap`, `HashMap`, `HashSet`, `BTreeMap`, `BTreeSet` 모두 있다 (`rattle/library/std/src/collections/`). `entry`/`or_insert_with`/`or_default`, `retain`, `drain`, `keys`/`values`/`iter_mut`, `range`(BTree) 확인.

- **`HashMap::new()` 의 기본 hasher 는 시드 고정 `FoldState`** — 방언에서도 (dialect README:77, `std/README.md:168`). 결과: (a) 순회 순서가 **실행마다 같다**(Rust 는 매번 다름) — 재현성에는 유리, 그러나 `cargo test` 와 Rattle 실행에서 순서가 다르다. 순서에 의존하는 출력은 정렬하거나 `BTreeMap` 을 쓴다. (b) 공격자가 고른 키(HTTP 헤더, 속성 이름)로 2차 시간 공격 가능 → 네트워크 입력을 키로 쓰는 맵은 `RandomState` 를 요청한다.
- 방언의 컬렉션은 "loose" 버전이고 plain 의 것과 **다른 타입**이다. `from_native`/`into_native` 로 변환 (dialect README:76). 한 방언으로 통일하면 신경 쓸 일 없다.
- plain 에서 `HashMap` 을 담는 제네릭 struct 는 `K: Hash`, `S: BuildHasher` bound 와 `#[keyed_by(..)]` 가 필요 (`std/README.md:44`).
- `collect`/`from_iter` 는 `Vec::into_iter` 에서도 새 버퍼를 만든다 (`std/README.md:157`). 핫 루프에서 `into_iter().map().collect()` 로 제자리 변환을 기대하지 말 것.
- `Vec`, `Box` 만 할당자 매개변수를 받는다. `String`, 맵, `VecDeque`, `Rc`, `Arc` 는 아니다 (`rattle/docs/REFERENCE.md:521`).
- `BTreeMap` 은 7워드 (`std/README.md:152`).
- `vec![..]` 에 원소 20만 개쯤 나열하면 매크로 스텝 한도 (`std/README.md:166`).
- `sync::mpsc` 는 **방언에만** 있다 (`std/README.md:146`).

### 1.11 포맷팅

- 있는 매크로(`rattle/library/core/src/macros.rt`, `std/src/macros.rt`): `format! format_args! write! writeln! print! println! eprint! eprintln! dbg! panic! assert! assert_eq! assert_ne! debug_assert*! matches! todo! unimplemented! unreachable! concat! stringify! line! column! file! module_path! env! option_env! include_str! cfg! compile_error! vec! thread_local!`.
- 내장 derive: `Clone Copy Default Drop Eq Hash Ord PartialEq PartialOrd` (`rattle/compiler/resolve/src/macros.rt:268-282`). `Debug` 는 라이브러리의 derive 매크로로 제공된다(`#[derive(Debug)]` 사용례: `word_frequency/src/main.rt:10`). `macro_rules!` 로 `derive()` 규칙을 쓰는 사용자 derive 가 있다(`#[macro_derive(attributes(..))]`, `rattle/docs/MACROS.md:46-48`).
- **포맷 문자열은 리터럴이어야 한다** (`std/README.md:91`).
- `Display::fmt` 는 **통째로 `String` 에 모은 뒤** 쓴다. 출력을 자르는 writer 가 impl 을 멈출 수 없고, 거대한 출력은 메모리를 채운다 (dialect README:278, `std/README.md:87`). `{}` 가 아닌 hole 이나 `fmt_to` 없는 impl 은 print 전에 한 번 모은다.
- `let it = format_args!("{}", f());` 처럼 temporary 를 잡는 `format_args!` 를 `let` 에 두면 거부 (dialect README:168).
- `dbg!` 는 위치를 찍지 않는다. `Backtrace` 는 프레임이 없다 (`std/README.md:92, 98`).
- `panic!`/`assert!` 의 메시지·위치는 **unconfined 크레이트에서만** 출력된다(루트가 `.rs` 면 unconfined). `expect`/`Result::unwrap` 이 값을 보여주는 것도 그렇다 (`std/README.md:96`). 잘못된 인덱스, `Option::unwrap`, overflow 의 abort 는 hook 을 타지 않는다 (`std/README.md:97`).
- stdout 은 "clause 없는 unconfined `main`" 아래에서만 줄 단위 버퍼링되고 컴파일러가 끝에 flush 한다. **인덱스 오류 같은 abort 는 끝나지 않은 줄을 잃는다** (`std/README.md:106`). 디버그 출력은 `eprintln!` 으로.

### 1.12 에러 처리, 패턴 매칭

- `Result`, `Option`, `?`, `let … else`, `if let`, let-chains, `matches!`, 슬라이스 패턴(`[byte, rest @ ..]`)이 쓰인다 (`rattle/examples/exprc/cli/src/main.rt:22-36`, `parse.rt:13`, `rattle/compiler/cli/rattle/src/main.rt:67`).
- `std::error::Error`, `Box<dyn Error>` 있음. `dyn Error` downcast 는 제네릭 없는 struct/enum 으로만, 증명 없음 (`std/README.md:78`). `io::Error::new` 는 준 에러의 텍스트만 보관, `get_ref`/`into_inner` 없음 (`std/README.md:108`). `io::Error::other(e).source()` 는 `None` (`std/README.md:103`).
- `catch_unwind` 는 절대 `Err` 를 주지 않는다(abort). starfish-rs 는 쓰지 않는다.
- 아무것도 타입을 정하지 않는 `f()?` 는 `!` 가 아니라 `()` (`rattle/docs/THREAT_MODEL_DETAILS.md` "Known bugs in the front end").
- match guard: 방언에서 되지만 일부 조합 거부(README:204), 증명이 어렵다. 가드 있는 or-패턴 대안 수 한도 256 (`--max-guarded-alternatives`).
- 중첩된 빈 타입의 arm 생략 불가: `Result<u8, (Void, u8)>` 는 `Err` arm 필요 (README:257).
- 상수를 패턴으로 쓰는 일부 경우 거부 (README:192-193). 루트에 variant 와 같은 이름의 상수를 두지 말 것 (README:261).
- 배열에서 원소 하나를 move 하는 패턴은 전부 move 한다 (README:166).
- plain 계약 안에서 `Some LIMIT ↦ ..` 의 `LIMIT` 은 **새 변수 바인딩**이다. `result ≡ Some types.LIMIT` 로 쓴다 (`skills/rattle/SKILL.md:220`).

### 1.13 모듈, 크레이트, 가시성

- `mod name;` 은 `name.rt`, `name.rs`, `name/mod.rs` 를 찾고 둘이 있으면 에러 (dialect README:9). `.rs` 파일의 `#[path = ".."]` 는 크레이트 루트 폴더 안이어야 하고, 가리키는 파일은 이름과 무관하게 `.rs` 로 읽힌다(=`.rt` 일 수 없다).
- `.rs` 는 **그 파일만** 방언이다. `.rs` 아래의 `.rt` 서브모듈은 plain Rattle 이다 (README:11). 반대로 `#![dialect(Rust)]` 는 서브모듈까지 적용된다 (README:3).
- 크레이트 이름 = 빌드에서 준 이름. 식별자여야 하고 키워드가 아니어야 한다 (`rattle/docs/REFERENCE.md:28`). 다른 크레이트는 `use exprc::compile;` 처럼 이름으로 바로 쓴다 (`rattle/examples/exprc/cli/src/main.rt:8`). `extern crate` 는 불필요.
- `core`, `alloc`, `os`, `access`, `heap`, `global`, `std` 는 예약(내 크레이트 이름으로 쓸 수 없다) (`rattle/library/std/README.md:5`).
- `.rs` 루트에서는 `core`/`alloc` 이 `std` 를 가리킨다. `#![no_std]` 는 아무 효과 없다 (README:17, 137).
- `private_in_interfaces`: 방언은 `struct P; pub fn f() -> P` 를 허용, plain 은 거부 (README:65).
- 빌드 커맨드에는 **직접 의존만** 적는다(Bazel 규칙은 직접 dep 의 interface 만 넘긴다, `rattle/bazel/rules.bzl:77-86`). `rattle build` 에서도 같은지는 (추정).
- 의존 크레이트가 "다른 크레이트의 트레이트를 다른 크레이트의 타입에" impl 한 것은, 그 의존 크레이트의 자체 타입이 관여할 때만 보인다 (`THREAT_MODEL_DETAILS.md` front-end bugs).

### 1.14 lifetime, borrow checker

- borrow checker 가 있고 경로별로 loan 을 추적한다(한 분기에서 borrow 를 반환해도 다른 분기를 막지 않음 — Rust NLL 보다 너그러움) (`rattle/compiler/borrowck/README.md`). 반대로 rustc 보다 엄격한 곳도 있다(같은 파일 "It is strict about these").
- **결과: "Rattle 이 받는데 rustc 가 거부"와 "rustc 가 받는데 Rattle 이 거부" 둘 다 가능.** 양쪽에서 컴파일되는 코드만 쓰면 안전하다(5장).
- lookup 은 lifetime 을 무시한다 (dialect README:116). `fn(&u8)` 를 `fn(&'static u8)` 로 쓸 수 없다 (README:216).
- edition: `.rs` 는 2024 규칙이 기본. `--edition CRATE/2021` 을 주면 "블록 마지막 식의 temporary drop 시점"만 옛 규칙이 되고 **나머지는 2024 그대로** (README:33-35). starfish-rs 는 edition 2021 이다 → **새 코드는 2024 로 쓰고 Cargo.toml 도 `edition = "2024"`** 로 맞춘다. `gen` 은 식별자로 쓰지 않는다.

### 1.15 `unsafe`, raw pointer, FFI

- `unsafe` 는 있다. 증명 빌드에서는 unsafe 블록도 분리 논리로 **손으로 증명**해야 한다(`rattle/docs/BY_HAND.md`, 483줄). unproved 빌드에서는 그냥 컴파일된다.
- starfish-rs 의 `unsafe` 는 style 10, net 11, paint 1, cli 1 곳. **포팅하면서 없앤다**(인덱스·`split_at_mut`·`Slot` 로).
- FFI: `extern "C"` 는 계약이 공리가 되고, 링크에 시스템 링커가 만든 image(`--image`)가 필요하다 (`rattle/docs/GUIDE.md:280`, `rattle/bazel/rules.bzl:463-505`). Bazel 규칙(`cc_deps`/`rust_deps`)이 조립한다. `#[link]`, `extern "system"`, extern static, `GlobalAlloc`, `read_volatile` 은 거부 (`rattle/docs/REFERENCE.md:520`). → **FFI 없이 간다.** `capi` 크레이트(C API)와 `minifb` 창은 범위 밖으로 둔다.

### 1.16 `static`, `const`, thread-local

- `static mut` 없음. `static` + `Mutex`/atomics/`LazyLock`/`OnceLock`, `thread_local!` 을 쓴다(starfish-rs: `thread_local!` 16곳, `OnceLock` 6곳, `LazyLock` 2곳 — 그대로 가능).
- `thread_local!` 의 첫 값은 스택을 거쳐 옮겨진다(baseline 생성기에서 크기의 16배까지) → 큰 값은 `Box` 에 (`std/README.md:128`). **메인 스레드는 thread-local 을 drop 하지 않는다** (`std/README.md:129`) → thread-local 의 `BufWriter` 는 flush 되지 않는다.
- Bazel 증명 빌드에서는 `thread_local!` 이나 라이브러리를 부르는 상수/static(`AtomicUsize::new(0)`, `size_of`)이 있으면 규칙에 `const_eval = True` (`rattle/docs/REFERENCE.md:46`).
- 스칼라가 아닌 상수는 **쓸 때마다 본문이 실행**된다. 서로를 두 번 이상 참조하는 상수 체인은 지수 시간 (dialect README:280).
- 65,536 스칼라를 넘는 문자열/테이블 static 은 증명 생성 불가(`[0; 70_000]` 같은 repeat 는 됨) (`proof-terms/README.md` "Constants and statics"). unproved 에서는 무관(추정)하나 `--max-constant-steps`(기본 1천만), `--max-copied-static-bytes`(256 MiB) 한도가 있다 (`rattle/compiler/cli/src/arguments.rt:120-121`).
- **`include_bytes!` 가 없다.** starfish-rs 는 폰트 TTF 5개를 `include_bytes!` 로 넣는다(`refs/starfish-rs/crates/paint/src/font.rs:26-28`, `lib.rs:4901-4902`). → 런타임에 `std::fs::read` 로 읽는다. (거대한 `const [u8; N]` 리터럴로 바꾸는 방법은 매크로/상수 한도에 걸릴 수 있어 권하지 않는다 — 추정)

### 1.17 테스트

- `#[test] fn name() { .. }` 가 있다. 반환하면 통과, 각 테스트는 **별도 프로세스**로 돈다. `#[should_panic(expected = "..")]`, `#[ignore]`, `#[cfg(test)]` 지원. 결과 타입은 `Result` 또는 `u8` 가능 (`rattle/tests/runner/README.md`).
- unconfined 크레이트(루트 `.rs`) 밖에서는 `panic!`/assert 에 메시지가 없다 → `assert_eq!` 실패가 위치·값을 보여주지 않는다 (runner README "Limits").
- 테스트 안의 문법 오류는 unproved 빌드도 실패시킨다(테스트 전용 파일이면 예외).
- 실행은 Bazel 의 `rattle_test` 규칙이 한다. Bazel 없는 방법은 4.3.

### 1.18 스레드, async

- `std::thread::{spawn, scope, Builder, sleep, available_parallelism}`, `JoinHandle`, plain 전용 `thread::join(|| a, || b)` (`rattle/tests/runner/stack/src/lib.rt:39`). 방언은 자체 `Mutex`/`RwLock`/`Condvar`/`spawn`/`scope` 를 가지며 `Result` 를 돌려준다 (`std/README.md:145`).
- `spawn` 은 스레드를 못 받으면 abort, `Builder` 는 `Err` (`std/README.md:126`). `JoinHandle` drop 은 detach.
- `async`/`await`, `Pin` 이 있다(`Pin<&mut T>` = `&pin mut T`). generator 없음, `AsyncFn` 없음. starfish-rs 의 비-js 크레이트는 async 를 거의 쓰지 않는다.

### 1.19 plain Rattle 로 넘어갈 때만 필요한 것 (요약)

```rattle
// skills/rattle/SKILL.md:38-54 (요약)
#![targets("x86_64-linux")]

#[total]
pub fn small(items: &[u32], limit: u32) -> Vec<u32>
    ensures { result ≡ specs.below limit items.now }
{
    let mut kept = Vec::new();
    for &x in items { if x < limit { kept.push(x); } }
    kept
}
```

- 계약 절: `requires { P }`, `ensures { Q }`, 속성 `#[total]`, `#[never_panics]`, `#[unconfined]`, `#[partial]`, 크레이트 기본값 `#![total]` (`rattle/docs/GUIDE.md:86-97`).
- 계약 없는 함수의 의미: "UB 없음, 인자/ static 을 통하지 않는 IO 없음. panic 하거나 끝나지 않을 수 있음" (`rattle/docs/GUIDE.md:90`).
- 중괄호 안은 AnTT 명제이고 실행되지 않는다. `&T` 는 `x.now`, `&mut T` 는 `x.old`/`x.new`, 반환값은 `result` (`rattle/docs/GUIDE.md:99-106`).
- 타입 불변식은 `ghost` 필드, 수학적 모델은 `impl Model` (`rattle/docs/GUIDE.md:110-141`).
- 매크로가 계약을 쓰는 규칙은 `rattle/docs/MACROS.md` (잠정 사양).
- `.rt` 파일에서 `ghost`, `requires`, `ensures`, `gen` 은 식별자로 쓸 수 없다 (dialect README:14).

---

## 2. 표준 라이브러리 재고

구성: `core`(OS 불필요) → `os`, `access`, `heap`, `global`, `alloc` → `std`. `std` 는 `core`·`alloc` 모듈을 같은 이름으로 다시 내보낸다. **프로그램은 `std` 를 의존에 넣어야 할당자를 얻는다** (`rattle/library/std/README.md:3`). 규모: core 6.0만 줄, alloc 0.6만, std 6.8만 (`find -L … | wc -l`).

| 필요 | 있나 | 경로 / 시그니처 | 비고 |
|---|---|---|---|
| 파일 통째 읽기 | 있음 | `std::fs::read<P: AsPath + Drop>(path: P) -> io::Result<Vec<u8>>` (`rattle/library/std/src/fs.rt:51`), `fs::read_to_string(path) -> io::Result<String>` (`fs.rt:61`) | `#[unconfined]` |
| 파일 쓰기 (PNG) | 있음 | `std::fs::write<P: AsPath + Drop, C: AsBytes + Drop>(path, contents) -> io::Result<()>` (`fs.rt:71`) | create+truncate |
| `File`, `OpenOptions`, `BufReader`, `BufWriter`, `Cursor`, `Read`/`Write`/`Seek`/`BufRead` | 있음 | `std/src/fs/file.rt`, `fs/options.rt`, `io/buf_reader.rt`, `io/buf_writer.rt`, `io/cursor.rt` | `&Path` 는 `RefPath`, `AsRef<Path>` 는 `AsPath` 트레이트 (`std/README.md:113`) |
| 디렉터리 | 있음 | `fs::{read_dir, create_dir, create_dir_all, remove_dir, remove_dir_all, remove_file, rename, copy, metadata, canonicalize, exists}` (`fs.rt:34-46`) | `ReadDir` drop 은 unconfined 에서만 |
| 커맨드라인 인자 | 있음 | `std::env::args() -> Args` (`std/src/env.rt:41`), `env::try_args() -> Result<IntoIter<String>, FromUtf8Error>` (`env.rt:51`, Rattle 전용), `args_os()` | `Args::next` 는 panic 가능, 절대 panic 안 하려면 `next_bytes` (`std/README.md:117`) |
| 환경 변수 읽기 | 있음 | `env::var(name) -> Result<String, VarError>` (`env.rt:61`), `var_os`, `vars`, `var_bytes`, `current_dir`, `current_exe`, `temp_dir`, `home_dir` | **설정(`set_var`)은 없다** (`std/README.md:117`) |
| stdout / stderr | 있음 | `std::io::{stdout, stderr, stdin}`, `println!`/`eprintln!`, 저수준 `io::write(fd: u32, bytes) -> Result<usize, Errno>`, `io::read(fd, buf)` (사용례 `rattle/examples/exprc/cli/src/main.rt:40-57`) | 버퍼링 규칙은 1.11 |
| 종료 코드 | 있음 | `std::process::exit(code: i32) -> !` (`std/src/process.rt:15`), `ExitCode::{SUCCESS, FAILURE}` (`process.rt:32-44`), `fn main() -> u8` | `exit` 은 stdout flush 후 모든 스레드 종료, drop 없음 |
| 프로세스 생성 | **없음** | — | "There is no `Command`" (`std/README.md:122`) |
| 시간 | 있음 | `std::time::{Instant, SystemTime, Duration}` (`std/src/time/`), `Instant::now`, `elapsed`, `try_now`, `thread::sleep` | unconfined 필요. `now`/`sleep` 은 Linux 가 거부하면 panic (`std/README.md:119`) |
| 스레드 | 있음 | 1.18 | |
| 소켓 | 있음 | `std::net::TcpStream::{connect<A: ToSocketAddrs>, connect_timeout, set_read_timeout, set_nodelay, shutdown, try_clone, …}` (`std/src/net/tcp.rt:27-159`), `TcpListener::{bind, accept, incoming}` (`tcp.rt:332-362`), `UdpSocket` (`net/udp.rt`), `IpAddr`, `SocketAddr` | 소켓 drop 도 unconfined |
| DNS | 있음 | 호스트명은 `/etc/hosts` → `/etc/resolv.conf` 서버 질의. `net::dns` 에 resolver (`std/README.md:121`, `std/src/net/dns/`) | `nsswitch.conf` 안 읽음 |
| 시그널 | 일부 | `signal::Signals` (7개) (`std/README.md:120`) | |
| 랜덤 | 일부 | `RandomState` 생성은 IO (`std/README.md:168`) | `getrandom` 래퍼 유무는 미확인 |
| `mmap`, `io_uring` | 없음 | — | `rattle/docs/GUIDE.md:278` |
| TLS, HTTP, URL 파싱, JSON, 압축, 이미지 코덱, 폰트 셰이핑 | **없음** | — | 외부 크레이트를 쓸 수 없으므로 직접 구현 |

참고가 되는 저장소 내 코드:

- deflate/zlib: `rattle/examples/zlib/*` (검증된 압축·해제, Apache-2.0). `zip` 크레이트의 `compress(data, level, out) -> usize` (`rattle/examples/zlib/README.md`). 의존: `bytes common format lemmas` + `rattle/third_party/adler2/checksum` + `std`. **PNG 인코더에 필요한 deflate+adler32 는 이것을 크레이트로 그대로 물릴 수 있다**(추정: unproved 빌드에서 `NAME=ROOT` 로 소스 지정). CRC32 는 저장소에 없다(`grep -Rli crc32 rattle/examples rattle/library` 결과 없음) → 직접 작성.
- 이미지 파일 쓰기 예: ray tracer demo 는 PPM(`P6`)을 stdout 으로 쓴다 (`rattle/examples/ray_tracer/demo/src/main.rt:33-37`). **첫 마일스톤은 PPM 출력으로 시작하면 PNG 인코더 없이 픽셀 검증이 가능하다.**

starfish-rs 가 쓰는 외부 크레이트 (전부 대체 필요, `refs/starfish-rs/crates/*/Cargo.toml` 및 `use` 통계):

| 크레이트 | 쓰는 곳 | 포팅 시 |
|---|---|---|
| `tiny_skia`(55), `image`(49), `rustybuzz`(19), `fontdb`(6) | paint | 래스터라이저·PNG·TTF 파서·셰이핑을 직접 구현. 가장 큰 작업 |
| `unicode-bidi`, `unicode-properties` | style, layout | 표를 직접 생성(빌드 스크립트 없음 → 생성된 `.rs` 를 커밋) |
| `url`(17), `ureq`, `cookie_store`, `base64`, `encoding_rs`, `ring`, `tungstenite` | net | `file:` / `data:` 먼저. HTTP 는 `TcpStream` 위에 직접. TLS 는 사실상 범위 밖 |
| `boa_engine` 등 | js (3.3만 줄 + Boa) | 범위 밖으로 두는 것이 현실적 |
| `serde_json`, `minifb` | cli, cdp | JSON 은 직접, 창은 범위 밖 |

---

## 3. Rattle 저장소 밖의 프로젝트 구조

### 3.1 Rattle 이 크레이트를 아는 방법

**매니페스트 파일이 없다.** 크레이트는 다음 둘 중 하나로만 정의된다.

1. **Bazel**: 패키지의 `BUILD.bazel` 에 `rattle_library(name = "x", deps = [...])` / `rattle_binary(...)`. 규칙 이름이 크레이트 이름, 루트는 `src/lib.rt|.rs` / `src/main.rt|.rs`, `src/**`·`specs/**`·`lemmas/**`·`proofs/**` 를 glob 한다 (`rattle/bazel/rules.bzl:374-399, 450-461`). 다른 Bazel 모듈에서 쓰는 예는 `rattle/tests/outside/` — `MODULE.bazel` 에 `bazel_dep(name = "rattle")` + `local_path_override(module_name = "rattle", path = "<rattle 폴더>")`, 라벨은 `@rattle//library/std`, `.bazelversion`(9.3.1) 복사 (`rattle/tests/outside/MODULE.bazel`, `rattle/docs/REFERENCE.md:30`).
2. **커맨드라인**: `rattle build … NAME=ROOT[,DEP]...` — 이름, 루트 파일, 의존 이름을 직접 나열 (`rattle/compiler/cli/src/arguments.rt:14-16`, `rattle/compiler/cli/rattle/src/build/crates.rt:189-233`).

컴파일러가 `core`/`alloc`/`std` 를 찾는 방법도 같다: **자동 탐색이 없고**, 커맨드에 `core=…/core.rti` 처럼 넣어 준다. `--library-crates core,os,access,heap,global,alloc,std` 가 "이 이름들이 표준 라이브러리(intrinsic·syscall·lang item 선언 가능)"임을 알린다 (`arguments.rt:42-44`).

한 Bazel 패키지의 모든 규칙이 그 패키지의 `src/`, `specs/`, `proofs/` 를 가져가므로 **증명이 있는 라이브러리와 그 바이너리는 폴더를 따로** 둔다 (`rattle/docs/REFERENCE.md:28`). `proofs/`, `lemmas/` 에는 `.antt` 만 둘 수 있다 (`rules.bzl:383-388`).

### 3.2 권장 레이아웃

```
starfish-rattle/
├── Cargo.toml                 # [workspace] — rustc 검증 전용 (5장)
├── .cargo/config.toml         # rustflags = ["--cfg", "rustc_host"]  (5.3)
├── crates/
│   ├── dom/
│   │   ├── Cargo.toml         # name = "starfish_dom", edition = "2024"
│   │   ├── BUILD.bazel        # (나중에) rattle_library(name = "starfish_dom", deps = ["@rattle//library/std"])
│   │   ├── src/lib.rs         # Rust 방언
│   │   ├── specs/             # (나중에) Lib.antt …
│   │   └── proofs/            # (나중에) Lib.antt, Invariants.antt …
│   ├── html/ css/ style/ layout/ paint/ net/ engine/
│   └── cli/
│       ├── Cargo.toml
│       └── src/main.rs        # fn main() -> std::process::ExitCode
├── tools/
│   ├── stdlib.sh              # 표준 라이브러리를 out/lib 에 한 번 빌드 (4.1)
│   ├── build.sh               # rattle build --unproved 래퍼 (4.2)
│   └── test.sh                # 골든 테스트 / 하네스 (4.3)
├── tests/                     # HTML 입력 + 기대 PPM/PNG
├── out/                       # 빌드 산출물 (.gitignore)
└── docs/analysis/rattle.md
```

규칙:

- **크레이트 이름은 `starfish_dom` 처럼 밑줄 식별자**로 하고 Cargo 패키지 이름도 똑같이 둔다. 그러면 `use starfish_dom::Document;` 가 rustc 와 Rattle 양쪽에서 같다(starfish-rs 의 `use` 줄과도 같다).
- 크레이트 하나는 **약 1,000줄 단위로 쪼개는 것이 증명에 유리**하고(`skills/rattle/references/large.md:11`), 생성 함수 3,000개인 크레이트가 AnTT 스텝 한도의 절반 이상을 쓴다(한도는 올릴 수 없음, `rattle/docs/REFERENCE.md:528`). starfish-rs 의 paint(4.6만 줄), style(3.4만), layout(2.5만)은 **그대로 한 크레이트로 두면 영영 증명 빌드를 못 한다.** 처음부터 기능별 크레이트로 나눈다(예: `paint_raster`, `paint_text`, `paint_png`, `css_tokenizer`, `css_parser`, `html_tokenizer`, `html_tree` …). unproved 빌드만 할 동안에는 크기 제한이 없다.
- `specs/`·`proofs/` 는 크레이트 폴더 바로 아래. 파일 규약: `specs/Lib.antt`(계약이 `specs.name` 으로 부름), `proofs/Lib.antt`(기본 tactic 과 goal 답), `proofs/Invariants.antt`(루프 불변식·measure), 폴더 `NAME/` 에는 옆에 `NAME.antt` 가 있어야 한다 (`rattle/docs/REFERENCE.md:34`, `skills/rattle/SKILL.md:90-135`).
- `.rs` 에서 계약이 필요해지면 그 함수/타입만 작은 `.rt` 파일로 옮긴다 (`rattle/docs/REFERENCE.md:94`). 예: `rattle/tests/dialect/rs_files/src/{main.rs, native.rt, native/ported.rs}`.

---

## 4. Bazel 없이 빌드 / 테스트 / 증명

CLI 사용법 전문은 `rattle/compiler/cli/src/arguments.rt:10-142` (`USAGE`). 형식: `rattle STEP --crate-name NAME --output FILE [OPTION]... INPUT...`. 스텝: `build interface codegen-interface shims mir bodies export object imports link interpret expand logic contracts theorem typing verdict test-list` (`arguments.rt:144-164`). `--help` 는 첫 두 단어 안에 있어야 한다 (`rattle/compiler/cli/rattle/src/main.rt:126-129`).

공통 사실:

- `build` 와 `link` 는 **`--unproved` 가 필수**다 (`arguments.rt:36, 648-658`).
- 출력 경로가 `.rt`/`.rs`/`.antt` 로 끝나거나 입력과 같으면 거부 (`arguments.rt:478-516`).
- 스레드: `build` 는 기본으로 코어 수만큼, 나머지 스텝은 1 (`main.rt:77-83`).
- 최적화 수준: 기본 dev 빌드(제네릭 특수화, 작은 함수 인라인, 레지스터 할당), `-O3`, `--baseline` (`arguments.rt:81-88`).
- 성공해도 "this build checks no proof, so no theorem covers it" 노트를 낸다 (`rattle/compiler/cli/rattle/src/build.rt:168-172`).

### 4.1 표준 라이브러리 준비 (한 번)

`rattle build` 는 "이미 빌드된 크레이트"를 `.rti` 경로로 받는다. 그 옆에서 같은 stem 의 파일을 읽는다 (`rattle/compiler/cli/rattle/src/build/crates.rt:50-53, 69-79`, `build/jobs.rt:300-322`):

| 파일 | 만드는 스텝 | 누가 읽나 |
|---|---|---|
| `NAME.rti` | `interface` | 항상 |
| `NAME.rtc` | `interface --codegen-output` | 항상 |
| `NAME.rts` + `NAME.rtg` | `object`(bodies 입력) + `export`/`bodies --export-output` | dev 빌드 |
| `NAME.rto` | `object --baseline` | `--baseline` 빌드 |
| `NAME.rtb` | `bodies` | `-O3` 빌드 |

**공식 방법은 Bazel**: `bazel build --output_groups=code //library/{core,os,access,heap,global,alloc,std}` → `bazel-bin/library/$c/$c.rti` (`rattle/README.md:45`). 이 PC 에는 Bazel 이 없다.

**Bazel 없이 (추정 — 컴파일러가 나오면 제일 먼저 검증):** Bazel 규칙이 실행하는 것(`rattle/bazel/rules.bzl:109-147`)과 테스트 스크립트의 수동 빌드(`rattle/tests/unproved/incremental.sh:17-25`), 부트스트랩의 스텝 호출(`rattle/bootstrap/steps.sh:153-180`)을 합치면 다음과 같다. 의존 관계는 `rattle/library/*/BUILD.bazel` 에서 읽었다(모든 크레이트는 암묵적으로 `core` 의존, `rules.bzl:390-393`).

```sh
#!/bin/bash
# tools/stdlib.sh (초안, 미검증)
set -euo pipefail
R=/home/bwikbs/workspace/work_lwe/work3/refs/rattle/rattle     # 읽기 전용으로만 사용
RATTLE=$R/build/rattle
LIB=$PWD/out/lib; mkdir -p "$LIB"
ALL=core,os,access,heap,global,alloc,std

lib() {  # lib NAME DEP...   (DEP 은 직접 의존)
  local c=$1; shift
  local root=$R/library/$c/src/lib.rt common=(--crate-name "$c" --library-crates "$ALL") d
  for d in "$@"; do common+=(--interface "$LIB/$d.rti" --codegen-interface "$LIB/$d.rtc"); done
  "$RATTLE" interface "${common[@]}" --output "$LIB/$c.rti" --codegen-output "$LIB/$c.rtc" "$root"
  "$RATTLE" bodies    "${common[@]}" --output "$LIB/$c.rtb" --export-output "$LIB/$c.rtg" "$root"
  "$RATTLE" object --baseline "${common[@]}" --output "$LIB/$c.rto" "$root"
}
lib core
lib os core
lib access core os
lib heap core access os
lib global core
lib alloc core global
lib std core access alloc global heap os

# dev 오브젝트(.rts): 자기 bodies + 아래 크레이트 전부(전이적)의 .rtg
dev() { local c=$1; shift; "$RATTLE" object --crate-name "$c" --library-crates "$ALL" \
          --output "$LIB/$c.rts" "$LIB/$c.rtb" $(for d in "$@"; do echo "$LIB/$d.rtg"; done); }
dev core; dev os core; dev access core os; dev heap core os access
dev global core; dev alloc core global; dev std core os access heap global alloc
```

미확인 지점: (a) `--library-crates` 에 전체 7개를 주는지(부트스트랩 방식, `steps.sh:154`) 자기 이름만 주는지(Bazel 방식, `rattle/bazel/proofs.bzl:85-89`); (b) Bazel 은 라이브러리의 `.rto`/`.rts` 를 O3 오브젝트로 둔다(`rules.bzl:119-127`) — 위 스크립트는 baseline/dev 로 대체; (c) 소요 시간.

**대안 (더 단순, 추정):** 라이브러리도 소스로 `rattle build` 에 직접 나열한다. `build` 의 입력 파서는 `.rti` 가 아니면 소스 루트로 취급하고, 라이브러리 여부는 `--library-crates` 에 이름이 있는지로만 정한다 (`crates.rt:200, 225`). 매 빌드마다 core+std 약 13만 줄을 다시 컴파일하므로 느릴 것이다.

```sh
L=$R/library
... core=$L/core/src/lib.rt os=$L/os/src/lib.rt,core access=$L/access/src/lib.rt,core,os \
    heap=$L/heap/src/lib.rt,core,access,os global=$L/global/src/lib.rt,core \
    alloc=$L/alloc/src/lib.rt,core,global std=$L/std/src/lib.rt,core,access,alloc,global,heap,os ...
```

### 4.2 (a) 다중 크레이트 바이너리 빌드

근거가 되는 실제 예 (`rattle/README.md:44-50`):

```sh
build/rattle build --unproved --crate-name bank --output build/bank \
    --library-crates core,os,access,heap,global,alloc,std \
    $(for c in core os access heap global alloc std; do echo $c=bazel-bin/library/$c/$c.rti; done) \
    bank=tests/first_programs/bank/src/main.rt,core,std
```

이를 starfish 에 맞춘 형태:

```sh
RATTLE=/home/bwikbs/workspace/work_lwe/work3/refs/rattle/rattle/build/rattle
LIB=out/lib
$RATTLE build --unproved --crate-name starfish --output out/starfish \
  --library-crates core,os,access,heap,global,alloc,std \
  $(for c in core os access heap global alloc std; do echo $c=$LIB/$c.rti; done) \
  starfish_dom=crates/dom/src/lib.rs,core,std \
  starfish_html=crates/html/src/lib.rs,core,std,starfish_dom \
  starfish_css=crates/css/src/lib.rs,core,std \
  starfish_style=crates/style/src/lib.rs,core,std,starfish_dom,starfish_css \
  starfish_layout=crates/layout/src/lib.rs,core,std,starfish_dom,starfish_css,starfish_style \
  starfish_paint=crates/paint/src/lib.rs,core,std,starfish_dom,starfish_css,starfish_style,starfish_layout \
  starfish=crates/cli/src/main.rs,core,std,starfish_dom,starfish_html,starfish_css,starfish_style,starfish_layout,starfish_paint
out/starfish page.html out.ppm
```

규칙 (소스에서 확인):

- 각 단어는 `NAME=ROOT[,DEP]...`. **의존은 앞에 이미 나온 이름**이어야 한다 ("`X` has to come before `Y`", `crates.rt:203-205`). 즉 위상 정렬 순서로 나열.
- **이미 빌드된(`.rti`) 크레이트는 모든 소스 크레이트보다 앞**에 와야 한다 (`crates.rt:114-119`).
- 같은 이름 두 번 불가 (`crates.rt:110-112`).
- `--crate-name` 은 `main` 이 있는 크레이트 이름이다(위 예의 `bank`, `tests/unproved/incremental.sh:28-29` 의 `app`).
- `build` 는 `--tests`, `--interface`, `--contracts`, `--antt`, `--only` 등을 받지 않는다 (`arguments.rt:374-395`).
- 크레이트별 옵션: `--feature CRATE/NAME`, `--no-debug-assertions CRATE`, `--edition CRATE/YEAR`, `--env CRATE/NAME=VALUE` — 해당 크레이트가 이 빌드의 입력에 있어야 한다 (`arguments.rt:45-52, 397-420`).
- 빠른 반복: `--incremental`(stdin 한 줄마다 재빌드, 빌드마다 `ok`/`failed` 출력) 또는 `--watch`(파일 변경 시). `-O3` 와 함께는 불가 (`arguments.rt:37-39, 463-465`). 증분 세션은 `str`/`[T]` 에 대한 impl 의 트레이트만 바뀌었을 때 재검사를 안 하므로 그때는 재시작 (`rattle/docs/REFERENCE.md:52`).
- 릴리스: `-O3`(prebuilt 크레이트의 `.rtb` 필요), `--whole-program`. 디버깅: `--fuel 0`(인라인 없음, `rattle/docs/REFERENCE.md:527`). 실행 파일에는 함수 이름만 있고 줄 정보·unwind 테이블이 없다.
- 런타임 크기: `--stack-size`(기본 8 MiB, `ulimit -s` 가 너무 클 때만 적용), `--table-space`(제네릭 테이블, 기본 256 MiB 주소공간; `ulimit -v` 가 이보다 작으면 SIGSEGV) (`arguments.rt:127-142`).

### 4.3 (b) 단위 테스트 실행

Bazel 에서는 `rattle_test(name, crate)` 가 (1) 크레이트를 `--tests` 로 한 번 더 빌드(`NAME.tests`), (2) 하네스 바이너리(`rattle/bazel/harness/plain.rt` + `protocol.rt`)를 그 위에 링크, (3) `test-list` 스텝으로 id·이름 목록 생성, (4) `rattle/bazel/run_tests.sh HARNESS IO_HARNESS LIST [SECONDS]` 로 테스트마다 프로세스를 띄운다 (`rattle/bazel/rules.bzl:254-260, 417-428, 519-539`). 하네스는 인자로 받은 16진 id 의 테스트 하나를 돌리고 50(통과)/51(에러 반환)/52(없는 테스트)로 끝난다 (`rattle/bazel/harness/protocol.rt`, `run_tests.sh:11-21`). panic 은 SIGILL(132), 스택/메모리 고갈은 SIGTRAP(133).

**Bazel 없이는 `rattle build` 한 줄로 안 된다** — `build` 가 `--tests` 를 거부하기 때문 (`arguments.rt:376`). 가능한 방법 셋:

1. **(권장) `cargo test`.** `.rs` 방언 코드는 rustc 로도 컴파일되므로 `#[test]` 는 cargo 로 돌린다. starfish-rs 의 테스트 약 3,000개(`#[test]` 수: dom 68, html 87, css 182, style 714, layout 503, paint 783 …)를 그대로 옮겨 쓸 수 있다. 한계: Rattle 컴파일러가 만든 코드를 시험하는 것이 아니다.
2. **(권장, Rattle 바이너리 검증) 골든 테스트.** `out/starfish in.html out.ppm` 을 돌려 cargo 빌드의 출력 및 starfish-rs 의 기준 이미지와 바이트 비교. 컴파일러 차이(메서드 조회 함정, float 함수 차이, HashMap 순서)를 잡는 유일한 수단.
3. **(추정, 미검증) 하네스를 손으로 조립.**
   ```sh
   # 테스트를 살린 채로 크레이트를 미리 빌드 (stem 은 out/t/starfish_dom)
   opts=(--crate-name starfish_dom --tests --interface $LIB/core.rti --codegen-interface $LIB/core.rtc \
         --interface $LIB/std.rti --codegen-interface $LIB/std.rtc crates/dom/src/lib.rs)
   $RATTLE interface --output out/t/starfish_dom.rti --codegen-output out/t/starfish_dom.rtc "${opts[@]}"
   $RATTLE object --baseline --output out/t/starfish_dom.rto "${opts[@]}"
   $RATTLE test-list --crate-name starfish_dom --output out/t/starfish_dom.test-list \
           --interface $LIB/core.rti --interface $LIB/std.rti crates/dom/src/lib.rs
   # 하네스 링크 (--baseline 이면 .rto 만 있으면 된다)
   $RATTLE build --unproved --baseline --crate-name harness --output out/t/dom_harness \
     --library-crates core,os,access,heap,global,alloc,std \
     $(for c in core os access heap global alloc std; do echo $c=$LIB/$c.rti; done) \
     starfish_dom=out/t/starfish_dom.rti \
     harness=$R/bazel/harness/plain.rt,core,std,starfish_dom
   bash $R/bazel/run_tests.sh out/t/dom_harness out/t/dom_harness out/t/starfish_dom.test-list 60
   ```
   `test-list` 는 스스로 테스트를 살려서 읽는다 (`rattle/compiler/cli/rattle/src/testing.rt:17`). IO 하네스 자리에 같은 바이너리를 두 번 준 것은 임시방편이다(52 일 때만 두 번째를 시도, `run_tests.sh:47-52`). 하네스의 `builtin # with_tests` 가 prebuilt 인터페이스에서 테스트를 찾는지는 실행해 봐야 안다.

보조 수단: **MIR 인터프리터** — `rattle mir ROOT` 로 크레이트별 MIR 을 쓰고 `rattle interpret MIR...` 로 `main` 을 해석 실행한다. "아직 증명되지 않은 프로그램의 UB 를 찾는" 용도다(Miri 와 비슷) (`rattle/compiler/interpreter/README.md:3, 17`, `arguments.rt:26`). 인자·환경 변수를 줄 수 없고 기본 1억 스텝 한도(`--max-interpreted-steps`)가 있다. plain Rattle 모듈(검사 없는 연산)의 작은 드라이버를 돌려 보는 데 적합.

### 4.4 (c) 증명 검사

CLI 에 스텝은 있다: `logic` → `contracts ROOT` → `theorem ROOT` → `typing THEOREM` → `verdict THEOREM...` (`arguments.rt:28-33`). 그러나 각 스텝은 다음을 요구한다 (`rattle/bazel/proofs.bzl:91-128, 147-166, 204-266`):

- 논리 라이브러리 수십 개를 `--logic NAME=FOLDER` 로 **정해진 순서대로**, 그 해시 목록 `--logic-hashes FILE`(`rattle/bazel/hash_library.sh`, `rattle/bootstrap/steps.sh:120-133` 의 `hash_logic`), `logic` 스텝 산출물 `--checked-logic FOLDER`;
- x86 모델에서 만든 call table (`steps.sh:95-117`);
- **표준 라이브러리 7개 크레이트의 contracts/theorem 을 먼저 전부 검사한 결과**(`--contracts`), 각 크레이트의 `specs/`·`proofs/` 파일을 `--antt NAME=FILE` / `--spec NAME=FILE` 로 하나씩;
- 스텝당 메모리: contracts 1.9 GB, theorem 4.4 GB, verdict 5 GB, 큰 크레이트 theorem 12.5 GB, 라이브러리 큰 theorem 7.9 GB (`proofs.bzl:44-50`). 최소 12스레드.

**결론: 증명 검사는 사실상 Bazel 전용이다.** 손으로 재현하는 것은 가능하나(부트스트랩이 일부를 셸로 한다) Bazel 규칙 약 900줄을 셸로 다시 쓰는 일이다.

**Bazelisk 를 설치하면 얻는 것:**

| 기능 | 명령 | 근거 |
|---|---|---|
| 증명 빌드(verdict 있는 실행 파일) | `bazel build //crates/cli:starfish` | `rattle/docs/GUIDE.md:30` |
| 증분 증명 루프 | `bazel run //crates/dom:starfish_dom.dev -- --only PREFIX` | `rattle/bazel/dev.bzl`, `skills/rattle/SKILL.md:16` |
| `#[test]` 실행 | `bazel test //crates/dom:dom_test` | `rattle/tests/runner/stack/BUILD.bazel` |
| 라이브러리 `.rti` 일괄 생성 | `bazel build --output_groups=code @rattle//library/...` | `rattle/README.md:45` |
| 방언 코드의 "증명 없는 안전성 증명" | `proofs/` 없이 `bazel build` | `rattle/docs/REFERENCE.md:79-92` |
| 증명 건너뛴 빌드 | 규칙에 `proved = False` | `rattle/docs/GUIDE.md:33` |

비용: Bazel 은 `//:bootstrapped`(= `rattle/build/rattle`)를 컴파일러로 쓰고(`rattle/bazel/BUILD.bazel:9-14`), **모듈마다 논리와 표준 라이브러리 증명을 다시 검사**한다("about 5 minutes on 12 cores", `rattle/README.md:38`; `rattle/docs/REFERENCE.md:30`). README 는 16 GiB 메모리와 약 10 GB 디스크를 요구한다(`rattle/README.md:31`). 이 PC 는 61 GiB / 22 스레드 / AVX2 로 조건을 만족한다. Bazel 이 `refs/rattle` 안에 쓰는지(예: `bazel-*` 심링크)는 `local_path_override` 사용 시 우리 모듈 쪽에 생길 것으로 보이나 (추정).

---

## 5. 컴파일러가 나오기 전의 검증

### 5.1 선택지 평가

| 방법 | 가능한가 | 잡는 것 | 못 잡는 것 | 판정 |
|---|---|---|---|---|
| **`.rs` 방언으로 쓰고 stable rustc 로 `cargo check`/`cargo test`** | 가능. `.rs` 에는 Rattle 전용 문법을 쓸 수 없다(계약·ghost·`#![dialect]` 금지, dialect README:12) → 정의상 rustc 문법 부분집합 | 문법, 타입, borrow, 로직(테스트) | Rattle 라이브러리에 없는 메서드, 조회 함정, "Limits" 목록의 거부, Rattle borrowck 의 엄격한 부분 | **채택** |
| `rattle/tests/dialect/*` 를 참고 자료로 | 가능(읽기) | "되는 것/안 되는 것"의 실례 113개 폴더 | — | 보조 자료로 채택 |
| antt + 참조 front end(`rattle/reference/`, `stage0.sh`)로 타입 검사 | 이론상 가능, 실용 불가 | — | borrow·move·mutability·선형성·`unsafe`·계약을 **검사하지 않는다**(`rattle/reference/README.md:44-56`). 방언에서 overflow 가 정의되지 않고 loose 비교를 쓰는 코드를 거부한다(`reference/README.md:62, 69`). `find … -name '*.rt'` 만 읽어 `.rs` 를 못 본다(`rattle/reference/stage0/stage0.sh:71`). `core` 만 몇 분, `std` 이름 해석에 17 GB, 컴파일러 전체 2시간(`rattle/reference/stage0/README.md`). "컴파일러가 받는 프로그램 전용" | **기각** |
| antt 로 `specs/*.antt` 만 미리 검사 | 부분 가능. `antt check` 는 `antt-project.json` + mounts 필요(`skills/antt/SKILL.md:13-27`). `Prim`/`native`/`std` 만 import 하는 순수 정의는 검사 가능. `RattleGenerated.Prelude`, `Rattle.CRATE.types` 는 컴파일러가 생성하므로 불가 | AnTT 문법·타입 | 계약과의 연결 | 지금은 불필요(증명은 나중 단계) |

참고: antt 바이너리 자체도 지금은 없다(부트스트랩 stage 0 이 cargo 로 빌드 중).

### 5.2 방언은 rustc 와 얼마나 가까운가

**rustc 가 받지 않는 Rattle 전용 구문 (모두 `.rs` 에서는 금지되거나 불필요):**

| 구문 | 어디에 필요 | rustc 반응 |
|---|---|---|
| `requires { }`, `ensures { }`, `panics_only_if`, `always io`, `ghost { }`, ghost 필드/멤버, `prove! { }` | plain `.rt` 의 계약 | 문법 에러 |
| `#[total]`, `#[never_panics]`, `#[unconfined]`, `#[partial]`, `#![targets("..")]`, `#![dialect(..)]`, `#[keyed_by]`, `#[derive_where]`, `#[macro_derive]` | `.rt` | 알 수 없는 속성 에러 |
| `#[derive(Drop)]`, `T: Drop` 을 "drop 가능" 뜻으로, `dyn S + Drop`, `F: Unconditional` | plain | derive 없음 / 의미 다름 |
| `final fn`, `impl A for T as Name`, `&pin mut`, `asm fn`, `fn drop(&mut self);`(본문 없음), `builtin # ..` | plain·라이브러리 | 문법 에러 |
| `fn main() -> u8` | 양쪽 | rustc: `u8: Termination` 아님 → **`ExitCode` 를 쓴다** |
| Rattle 전용 라이브러리: `env::try_args`, `Vec::try_push`, `thread::join(f, g)`, `File::close`, `io::read(fd, ..)`, `std::slot`, `MaybeNan`, `FloatCast`, `lang::rust::native` | 선택 | 없는 항목 에러 → **쓰지 않는다** |

**rustc 는 받지만 Rattle 방언이 거부/다르게 동작하는 것 (cargo 가 못 잡는 부분):**

- 1.1 의 "없음" 줄 전부: proc macro(`serde` derive 등), `include_bytes!`, `union`, `static mut`, `asm!`, `core::arch`, 외부 크레이트, `Command`, `set_var`.
- dialect README "Limits"(162-264줄)와 "Gotchas in lookup"(93-140줄). 1.7 에 추린 것.
- 표준 라이브러리의 "드문 메서드" 부재 (`rattle/docs/GUIDE.md:278`). 어떤 메서드가 있는지는 `grep -Rnw "fn NAME" rattle/library/{core,alloc,std}/src` 로 **쓰기 전에 확인**한다.
- 런타임 차이: release 에서도 overflow abort, panic=abort, HashMap 순회 순서, `Option<char>` 크기, float 초등함수의 마지막 비트, `Display` 가 통째로 버퍼링.

**`cfg` 로 가릴 수 있는가:** `.rs` 파일은 `cfg` 를 쓸 수 있고, Rattle 은 모르는 조건 이름을 **false** 로 평가한다 (`rattle/compiler/syntax/expand/src/conditions.rt:130-156`: `test`, `debug_assertions`, `true`, `unix`, `feature = ".."`, `panic = "abort"`, `target_*` 외에는 `_ => false`). false 인 `cfg` 가 붙은 것은 다른 모든 패스 전에 지워진다(dialect README:23). 따라서:

```rust
// .cargo/config.toml 에서 rustc 에만 --cfg rustc_host 를 준다.
#[cfg(rustc_host)]      fn read_font() -> Vec<u8> { include_bytes!("../assets/a.ttf").to_vec() }  // rustc 전용
#[cfg(not(rustc_host))] fn read_font() -> Vec<u8> { std::fs::read("assets/a.ttf").unwrap() }      // Rattle 전용
```

- `#[cfg(not(rustc_host))]` 안에는 Rattle 전용 **라이브러리 호출**을 둘 수 있다(문법은 여전히 `.rs` 문법이어야 함).
- 계약이 붙은 코드는 `.rt` 파일에 있어야 하므로 rustc 가 읽을 수 없다. 방법: `#[cfg(not(rustc_host))] mod kernel;`(→ `kernel.rt`) 와 `#[cfg(rustc_host)] #[path = "kernel_rustc.rs"] mod kernel;`(rustc 용 쌍둥이)를 나란히 둔다. **(추정)** — false cfg 의 `mod` 가 파일 탐색 전에 지워지는지, `kernel.rt` 와 `kernel_rustc.rs` 가 "둘이 있으면 에러" 규칙(dialect README:9)에 걸리지 않는지는 컴파일러로 확인해야 한다. 쌍둥이는 유지 비용이 크므로 증명할 작은 커널에만 쓴다.
- `.rt` 파일은 `cfg(test)` 만 허용하므로 `.rt` 안에서는 이 기법을 쓸 수 없다.
- `specs/`, `proofs/` 의 `.antt` 는 rustc 와 무관하다(cargo 가 무시).

### 5.3 권장 워크플로 (하나)

1. **모든 코드를 `.rs` (Rust 방언)로, edition 2024, 외부 크레이트 0개, FFI 0, `unsafe` 0 을 목표로 쓴다.** 크레이트 루트는 `src/lib.rs`, 바이너리는 `src/main.rs` 이며 `fn main() -> std::process::ExitCode`.
2. 저장소 루트에 cargo workspace 를 두고 매 변경마다:
   ```sh
   cargo check --workspace && cargo test --workspace
   cargo clippy --workspace -- -D warnings      # 선택
   ```
   CI 성격의 검사로 `grep -RnE 'include_bytes!|static mut|\bunion\b|asm!|core::arch|extern "C"|proc_macro|std::process::Command|use std::(vec|slice|alloc|io)::\*' crates/` 가 비어 있는지 본다.
3. 새 std API 를 쓸 때마다 `grep -Rnw "fn NAME" refs/rattle/rattle/library/{core,alloc,std}/src` 로 존재를 확인하고, 없으면 직접 구현한다. dialect README 의 Limits/Gotchas 를 리뷰 체크리스트로 쓴다. 내 트레이트 메서드 이름이 라이브러리 것과 겹치면 `Trait::method(&x)` 로 부른다.
4. 결정적 출력: `HashMap` 순회 결과가 출력에 영향을 주면 정렬하거나 `BTreeMap`. 골든 이미지는 cargo 빌드로 먼저 만든다(PPM).
5. 컴파일러가 나오면: 4.1 스크립트 검증 → 4.2 로 `rattle build --unproved` → 같은 골든 테스트를 Rattle 바이너리로 재실행 → 차이를 7장 목록과 대조. 이후에도 cargo 는 계속 1차 검사로 유지한다(빠르고 에러 메시지가 좋다).
6. 증명은 그 뒤에, 크레이트 단위로(6장).

---

## 6. 대규모 포트의 증명 전략

### 6.1 증명의 단계와 비용

| 단계 | 내용 | 사람이 쓰는 것 | 근거 |
|---|---|---|---|
| 0. unproved | 증명 없음 | 없음 | — |
| 1. **방언의 안전성 증명** | "UB 없음"만. panic·무한 루프·오답 가능 | **없음** (계약·`proofs/` 불필요) | `rattle/docs/GUIDE.md:35-48`, `rattle/tests/dialect/varint`(src 64줄, proofs 0), `tree_model`(591줄, 0), `first_programs/bank`(89줄, 0) |
| 2. `#[never_panics]` | panic 없음 | 인덱스·overflow 가 안 난다는 불변식 | dialect README:152 |
| 3. `#[total]` | + 종료 | 루프 measure, 재귀 size | `skills/rattle/SKILL.md:159-167` |
| 4. 기능 정확성 | `ensures { result ≡ specs.f … }` | `specs/` 에 수학적 정의, 루프 불변식, 보조정리 | 아래 |

1단계가 "공짜"인 것은 컴파일러가 증명을 생성하기 때문인데, 조건이 있다: (a) Bazel 증명 빌드, (b) 컴파일러가 증명을 생성 못 하는 안전한 코드가 있고(`rattle/compiler/proving/proof-terms/README.md` "What is unsupported" — 클로저 lifetime bound, cell 을 가진 static/상수, `dyn` 을 통한 제네릭 호출 등 수십 가지), 생성한 증명이 검사에 실패하는 컴파일러 버그도 있다(`rattle/docs/GUIDE.md:281`), (c) `requires` 가 있는 라이브러리 함수 호출은 방언에서도 goal 이 남는다(dialect README:150), (d) **`unsafe`/raw pointer 가 있으면 손 증명**(`rattle/docs/BY_HAND.md`), (e) 크레이트가 너무 크면 AnTT 스텝 한도.

계약의 모습:

```rattle
// skills/rattle/SKILL.md:56-70
#[total]
pub fn find(items: &[u32], key: u32) -> Option<usize>
    ensures hit { (i : ℕ) → result ≡ Some i → item_at items.now i ≡ Some key }
    ensures miss { result ≡ None → (i : ℕ) → item_at items.now i ≢ Some key }
{
    let mut i = 0;
    while i < items.len() {
        if items[i] == key { return Some(i); }
        i += 1;
    }
    None
}
```
```antt
-- proofs/Invariants.antt (SKILL.md:116-119): 루프마다 불변식과 measure
find = record {
  loop-i = λ now. (j : ℕ) → j < now.i → get_elem? now.items.now j ≢ Some now.key;
  loop-i-measure = λ now. length now.items - now.i;
}
-- proofs/Lib.antt (SKILL.md:132-135): 기본 tactic + 남은 goal 하나의 답
pub ruleset default_tactic = (auto, append-nil, append_assoc)
pub find-returns-clause-miss known _ i found = grind (elements, known.loop-i.invariant i)
```

자동화 정도: 메모리(소유·대여) 추론은 컴파일러가 한다. 남는 goal 은 기본 tactic(`auto`, `grind`, `omega`)이 시도한다. **tactic 은 귀납을 하지 않는다** → 명세 함수에 관한 사실은 보조정리로 직접 증명한다. "Open goals are normal ... expect twenty runs or more" (`skills/rattle/SKILL.md:22, 177`). 스텝 한도는 올릴 수 없다.

### 6.2 예제의 소스 대 증명 크기 (`find -L … | xargs cat | wc -l`)

| 대상 | `src` | `specs` | `proofs` | 증명한 것 |
|---|---|---|---|---|
| `tests/dialect/tree_model` | 591 | 0 | 0 | 안전성만 (방언) |
| `examples/exprc/cli` | 146 | 0 | 5 | 안전성만 |
| `tests/programs/cat` | 50 | 51 | 301 | IO 계약 |
| `examples/exprc` (lib) | 712 | 513 | 3,573 | 컴파일러 정확성 (+ 별도 logic 3,394) |
| `examples/zlib/format` (참조 디코더) | 555 | 488 | 2,160 | 명세와 일치 |
| `examples/zlib/inflate` | 1,015 | 314 | 2,307 | 기능 정확성 + total |
| `examples/zlib/deflate` | 2,286 | 145 | 1,750 | 같음 |
| `examples/zlib/blocks` | 2,329 | 479 | 5,045 | 같음 |
| `examples/zlib` 전체 | 약 7,400 | 약 6,500 | 약 13,400 (+lemmas) | |
| `examples/rounding` | 256 | 29 | 4,782 | float 반올림 |
| `examples/ray_tracer` 전체 | 약 9,500 | 약 8,500 | 약 19,400 | 실수 명세 대비 float 구현 |
| `compiler/typeck` | 28,442 | 945 | 8,007 | 주로 안전성 + 일부 계약 |
| `compiler/syntax` | 13,817 | 7,800 | 7,120 | 문법 명세 |
| `library/core` | 60,075 | 40,432 | 149,591 | 라이브러리 계약 |

읽는 법: **기능 정확성은 소스 1줄당 증명+명세 2~5줄**, float 가 끼면 10줄 이상. **안전성(또는 never_panics 수준)만이면 0~0.3줄.** 17만 줄 포트에 전면 기능 증명은 비현실적이다(수십만 줄의 AnTT).

### 6.3 starfish 코드의 분류

| 범주 | 예 | 현실적 목표 | 이유 |
|---|---|---|---|
| 바이트/문자 스캐너 | CSS·HTML 토크나이저의 인덱스 산술, 숫자·색 파싱, UTF-8 디코딩, base64, percent-decoding, entity 표 조회 | **2~3단계**(never_panics/total), 일부 4단계 | 슬라이스 위의 `for`/`while` 루프는 증명이 가장 쉽다(`now.x-iterator`, `take i`, `SKILL.md:161`). 라이브러리가 UTF-8·파싱·검색·분할에 계약을 갖고 있다(`core/README.md:93`) |
| 순수 자료 변환 | PNG: CRC32, adler32, 필터, 청크 조립; 색 공간 변환(정수) | 2~4단계 | 명세가 작고 zlib 예제가 그대로 본보기 |
| 고정 불변식을 가진 자료구조 | DOM arena(`NodeId` < `nodes.len()`), 속성 벡터 | 1~2단계, 불변식은 `ghost` 필드로 | "A type with an invariant and a model" 은 `tests/programs/set` 을 복사 |
| 파서 / 트리 빌더 | HTML tree construction, CSS 파서, selector 매칭, cascade | **1단계**(방언 안전성) | 상태 기계가 크고 명세가 사실상 스펙 문서 전체. 재귀 enum 은 `examples/exprc` 참고 가능하나 비용 큼 |
| float 기하 | layout(박스 계산), paint(래스터화, 그라디언트, 변환 행렬, 안티에일리어싱) | **1단계**, 사실상 `--unproved` | plain 에서는 연산마다 NaN 증명. "For floats, budget the error on paper first"(`large.md:14`). ray tracer 가 9.5천 줄에 증명 1.9만 줄 |
| 공유 가변 상태 | `Rc<RefCell<>>`, `Cell`, `dyn` 콜백, 캐시(`thread_local!`) | 1단계 또는 unproved | "`Cell` ... are hard to prove things about"(`SKILL.md:216`), cell 을 가진 static 은 증명 생성 제약 |
| IO | 파일 로더, CLI, HTTP | unproved 또는 1단계 | IO 계약(`io` 절)은 별도 체계. `println!` 을 쓰는 `main` 은 total 도 `ensures` 도 가질 수 없다(`GUIDE.md:97`) |
| `unsafe` | (없애는 것이 목표) | — | 남기면 손 증명 필요 |

권고 순서: (1) 전체를 방언으로 unproved 동작시킨다 → (2) Bazel 을 들여 크레이트별 1단계(안전성)를 통과시킨다. 통과 못 하는 크레이트는 규칙에 `proved = False`, 모듈 단위면 `unproved = ["mod-name"]` (`rattle/docs/REFERENCE.md:72`; 증명된 크레이트는 `proved = False` 크레이트에 의존할 수 없다) → (3) 토크나이저·PNG 인코더 같은 잎 크레이트를 골라 `.rt` + 계약으로 올린다. "Redoing proofs after a change of design is the largest avoidable cost ... Run, test and time before proving" (`skills/rattle/references/large.md:3, 6`).

### 6.4 `--unproved` 가 포기하는 것

- **모든 보증.** "Rattle makes no guarantees for a program that's built without proofs, where even safe code can corrupt memory" (`rattle/docs/THREAT_MODEL.md:17`).
- plain Rattle 코드에서: `+`, `[i]`, `as`, shift, 나눗셈, float 연산, `requires` 가 **검사되지 않는다** → 조용한 wrap, 범위 밖 읽기/쓰기, UB. (`rattle/docs/REFERENCE.md:411`, `large.md:6`)
- 방언 코드에서: 연산 검사는 코드로 들어가 있어 위 문제는 없다(추정: 방언 desugaring 은 증명과 무관하게 앞단에서 일어난다, dialect README:5, 54-57). 그러나 (a) `requires` 가 있는 라이브러리 함수를 잘못 부르면 UB (예: `destroy_empty`, README:97), (b) 검사 없는 라이브러리 함수가 glob 으로 잡히는 경우(1.3), (c) **컴파일러·라이브러리 자체의 버그**(증명 빌드라면 AnTT 가 잡았을 borrow checker·증명 생성기의 실수 — borrow checker 는 "신뢰 대상이 아니다", `rattle/compiler/borrowck/README.md:3`; unproved 에서는 그 뒤를 받쳐 줄 검사가 없다), (d) 계약(`ensures`)이 전혀 확인되지 않음.
- 증명 빌드에서도 남는 것: 스택·힙·스레드 고갈 abort(스택 overflow 는 어느 호출에서나 허용), 시간·메모리·사이드채널, 프런트엔드의 오컴파일("silently miscompiles some programs", `rattle/docs/THREAT_MODEL.md:63`), 디스크에 실제로 쓰인 내용.

---

## 7. 위험과 미확인 사항 (컴파일러가 나오면 순서대로 시험)

### 7.1 빌드 파이프라인

1. 4.1 의 Bazel 없는 라이브러리 빌드 스크립트가 도는가(`--library-crates` 값, `.rto`/`.rts`/`.rtg`/`.rtb` 조합, 소요 시간·메모리).
2. 대안으로 라이브러리를 소스(`core=…/lib.rt`)로 `rattle build` 에 직접 줄 수 있는가, 얼마나 걸리는가.
3. `rattle build` 에서 전이 의존을 나열해야 하는가, 직접 의존만으로 충분한가.
4. 17만 줄급 프로그램의 dev 빌드/`-O3` 시간과 메모리. 실행 속도(제네릭이 런타임 테이블을 쓸 때의 비용, `--table-space` 256 MiB 로 충분한가).
5. `.rs` 루트 크레이트 + `--edition`/`--feature` 옵션의 실제 동작. `cfg(feature = "x")` 가 `--feature CRATE/x` 로 켜지는가.
6. 4.3-3 의 수동 테스트 하네스가 도는가(`builtin # with_tests` 가 prebuilt `--tests` 인터페이스를 읽는가).
7. `rattle mir` + `rattle interpret` 로 다중 크레이트 프로그램을 해석 실행할 수 있는가, 속도는.
8. 부트스트랩 후 `rattle/build/stage*` 에 재사용 가능한 라이브러리 산출물이 남는가(이름이 `.interface`/`.object` 라 `.rti` 규약과 다르다, `rattle/bootstrap/steps.sh:153-180`).

### 7.2 언어·라이브러리

9. **메서드 조회 함정이 실제 코드에서 얼마나 터지는가.** 경고가 없으므로 골든 테스트 차이로만 드러난다. cargo 와 Rattle 의 출력 차이를 전수 비교할 것.
10. starfish-rs 가 쓰는 std 메서드 중 Rattle 에 없는 것의 목록(자동 추출 필요: 컴파일 에러로 드러남). "rarer methods" 의 범위가 문서에 없다.
11. `#[derive(Debug)]` 가 enum·제네릭·중첩 타입에서 Rust 와 같은 출력을 내는가(테스트가 `{:?}` 문자열을 비교하는 경우).
12. float: `sin`/`cos`/`atan2`/`powf` 결과가 Rust(libm)와 비트 단위로 얼마나 다른가. `{}`/`{:.N}` 포맷과 `parse::<f32>()` 가 Rust 와 같은 문자열·값을 내는가(문서상 "가장 짧은 표기"에 계약이 있다, `core/README.md:93`).
13. `HashMap` 기본 hasher 의 순회 순서 의존 코드.
14. 큰 상수 테이블(유니코드 속성, entity 표, 색 이름): `const`/`static` 배열 크기·매크로 한도, "스칼라 아닌 상수는 쓸 때마다 실행"의 성능 영향. `static` 으로 두어야 하는지.
15. 깊은 재귀(레이아웃, 스타일 상속, 깊은 DOM)의 스택 사용량. 스택 overflow 가 메시지 없는 SIGTRAP 이라 진단이 어렵다. 프레임 크기가 rustc 대비 얼마나 큰지 모른다.
16. `Display` 통째 버퍼링이 대량 직렬화(예: 긴 HTML 재출력)에서 메모리 문제를 일으키는가.
17. `thread_local!` 캐시, `OnceLock`/`LazyLock` static 의 동작과 종료 시 동작(메인 스레드는 thread-local 을 drop 하지 않음).
18. `include_str!` 로 큰 텍스트 리소스를 넣을 수 있는 크기 한도.
19. cfg 쌍둥이 기법(5.2): false cfg 의 `mod x;` 가 파일을 찾지 않는가, `#[path]` 와 `.rt` 의 공존.
20. 크레이트 이름과 모듈/타입 이름 충돌 규칙(예: 크레이트 `starfish_css` 안의 `mod css`).
21. `ExitCode` 반환 `main` 의 stdout flush 동작(`std/README.md:106` 은 "clause 없는 unconfined main" 에서 컴파일러가 flush 한다고만 한다).

### 7.3 증명 (Bazel 도입 후)

22. 방언 크레이트가 `proofs/` 없이 실제로 안전성 증명을 통과하는 비율. "no proof can be generated yet" 가 어디서 나는가.
23. 크레이트 크기 상한(함수 3,000개에서 스텝 한도의 절반). 우리 크레이트 분할로 충분한가.
24. 증명 빌드 시간·메모리(크레이트당 theorem 4.4~12.5 GB, 12스레드).
25. Bazel 이 `refs/rattle` 트리에 쓰기를 하는가(읽기 전용으로 유지할 수 있는가).

### 7.4 프로젝트 범위에 대한 판단이 필요한 것 (읽어서 결정할 수 없음)

- **외부 크레이트 대체가 포팅 작업의 대부분**이다: 래스터라이저(tiny-skia), 텍스트 셰이핑(rustybuzz), 폰트 DB, 이미지 디코더(PNG/JPEG/GIF/WebP), bidi, URL, HTTP/TLS, JSON, JS 엔진(Boa). Rattle 에는 패키지 매니저가 없고 저장소의 `rattle/third_party/` 는 대부분 라이선스 고지이지 쓸 수 있는 크레이트가 아니다(크레이트는 `adler2/checksum`, `lean-zip/*` 뿐). 어디까지를 1차 범위로 할지 정해야 한다. JS(`crates/js` 3.3만 줄 + Boa)와 TLS 는 제외를 권한다.
- "Rust 방언 `.rs` 로 옮긴 것"을 "Rattle 로 재구현"으로 인정할지. Rattle 저장소 스스로는 방언을 edition 과 같은 Rattle 의 일부로 본다(`rattle/README.md:9`). 증명 가치가 있는 부분만 plain `.rt` 로 올리는 것이 문서가 권하는 경로다.
- 플랫폼: x86-64 Linux(AVX2, x86-64-v3) 전용이다(`rattle/README.md:25`). Tizen/ARM 타깃은 불가능하다.
