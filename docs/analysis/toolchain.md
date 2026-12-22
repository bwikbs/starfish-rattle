# Rattle 도구 체인: 실제로 돌려 본 결과

- 대상: `refs/rattle/rattle/build/rattle` (커밋 `3237c149`), 비교 대상은 rustc 1.95.0. 측정일 2026-12-22, x86-64 22스레드.
- 이 문서의 내용은 따로 표시하지 않으면 전부 **실행한 것**이다. 실행하지 않은 것은 **(읽음)** 또는 **(미측정)** 으로 적었다.
- `rattle.md`와 다르면 이 문서가 맞다(4절).
- **`--unproved` 빌드는 아무것도 보증하지 않는다.** `tool/rattle.sh`가 만드는 것은 전부 이 빌드다. 컴파일과 테스트가 통과해도 "안전하다고 증명됐다"는 뜻이 아니며, 컴파일러나 라이브러리에 버그가 있으면 안전한 코드도 메모리를 망가뜨릴 수 있다.

## 1. 쓰는 명령

```sh
tool/rattle.sh check dom          # 크레이트 하나와 그 의존을 컴파일. 크레이트를 빼면 전체
tool/rattle.sh build              # 전체를 컴파일하고 링크. 표준 출력은 실행 파일 경로 한 줄뿐이다
RB=$(tool/rattle.sh build -O3)    # 최적화 빌드. 속도를 재거나 최종 산출물을 만들 때
tool/rattle.sh test dom           # 크레이트의 #[test]와 crates/dom/tests/*.rs. 크레이트를 빼면 전체
```

- 크레이트 이름은 폴더(`dom`)와 패키지(`starfish_dom`) 둘 다 된다.
- 종료 코드: 0 성공, 1 실패, 2 사용법 오류. 테스트가 하나도 없는 크레이트에 `test`를 부르면 "통과"가 아니라 1이다.
- **git worktree에서 그대로 돈다.** 표준 라이브러리는 첫 실행 때 한 번(약 7초) 메인 worktree의 `out/rattle/std`에 만들고 모든 worktree가 같이 쓴다. 나머지 산출물은 각 worktree의 `out/rattle/`에 들어간다. 같은 worktree에서 두 번 부르면 뒤의 것이 기다린다.
- 컴파일러 위치가 다르면 `RATTLE_HOME`(`build/rattle`과 `library/`가 있는 폴더). 테스트 하나의 제한 시간은 `TEST_SECONDS`(기본 60).
- 매번 전부 다시 컴파일한다. 스켈레톤 14개 전체가 0.5초라 증분 처리를 넣지 않았다.

`Cargo.toml`에서 읽는 형식은 다음뿐이고, 다른 형식의 의존은 무시하지 않고 오류로 끝난다.

```toml
[package]
name = "starfish_style"                  # 파일에서 처음 나오는 name

[dependencies]
starfish_dom = { path = "../dom" }       # 한 줄에 하나, path만

[dev-dependencies]                       # test 에서만 쓴다
starfish_html = { path = "../html" }
```

`src/main.rs`가 있는 크레이트는 프로그램이고, 실행 파일 이름은 파일의 마지막 `name`(`[[bin]]`의 것)이다.

### 테스트 규약

**`cargo test`용으로 쓴 `#[test]`를 그대로 쓴다. 따로 지킬 규약이 없다.** Bazel 없이도 테스트 목록을 뽑고 돌릴 수 있다. 확인한 것:

- `#[cfg(test)] mod tests`, 프로그램 크레이트 안의 테스트, `crates/X/tests/*.rs`, `[dev-dependencies]`
- `#[should_panic]`, `#[should_panic(expected = "..")]`, `#[ignore]`(실행하지 않고 `ignored`로 표시), `Result`를 돌려주는 테스트
- cargo처럼 크레이트 폴더에서 실행되므로 `"tests/data.txt"`가 열린다. `env!("CARGO_MANIFEST_DIR")`도 된다.
- 테스트마다 프로세스가 따로라 panic, 무한 루프, 스택 고갈이 그 테스트 하나만 실패시킨다. 실패한 `assert_eq!`는 파일, 줄, 양쪽 값을 찍는다.

돌리지 **않는** 것: 문서 테스트(`///` 안의 코드), `examples/`, `benches/`. 크레이트가 자신에게 의존하는 크레이트를 `[dev-dependencies]`에 두는 순환은 cargo와 달리 오류다.

## 2. 구현자용 표

### 하지 않는다

| 쓰지 않을 것 | 나오는 오류나 증상 | 대신 |
|---|---|---|
| `include_bytes!` | ``no macro named `include_bytes` is in scope`` | `std::fs::read` |
| `std::process::Command` | ``nothing named `Command` is in scope`` | 없음 |
| `string.deref()`, `T: Deref<Target = str>` | `` `String` has no method `deref` in scope ``, `this has no size, so it has to be behind a reference..` | `&s`, `s.as_str()`, `&s[..]`, `impl AsRef<str>` |
| `impl PartialEq<str> for S` | ``not supported yet: `str`, a slice or a `dyn` as an argument of this trait`` | `impl PartialEq<&str> for S` |
| 제네릭에 기대는 상수: `const MASK: usize = N - 1;` | `a constant can't depend on a generic parameter..` | 함수로 쓴다 |
| `Iterator`의 `fold` 등을 override | ``delete this override: the trait's method is `final`..`` | `next`(와 `size_hint`)만 쓴다 |
| `Box<S>`의 두 필드를 동시에 빌리기: `for x in &b.p { b.q.push(*x) }` | `this is mutably borrowed while it is already borrowed` | 먼저 `let s = &mut *b;`로 한 번 빌린 뒤 `s`의 필드를 쓴다. `&mut self`의 필드들은 그대로 된다 |
| **라이브러리 타입에 내 트레이트로 라이브러리에 있을 법한 이름의 메서드를 더하기** | **오류도 경고도 없이 다른 메서드가 불린다** (3.3) | 내 타입에만 구현하거나 `Trait::method(&x)`로 부른다 |
| rustc와 비트까지 같아야 하는 곳에서 `sin cos exp ln powf` 등 | 마지막 비트가 가끔 다르다 (3.4) | 피할 수 없으면 오차를 허용해 비교한다 |
| 실패 직전 상태를 `println!`으로 찍기 | overflow, 색인, `unwrap` 실패 때 버퍼에 남은 stdout이 사라진다 | `eprintln!` |

### 해도 된다 (rustc와 출력이 같은 것을 확인했다)

- 자료 있는 `enum`, `derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)`(`Drop`은 필요 없다), 제네릭, 연관 상수, `impl Trait`, `dyn Trait`, 클로저를 담은 `Box<dyn Fn>`, lifetime이 있는 구조체, 내 `Iterator`
- `let-else`, `if let` 사슬, `matches!`, 슬라이스 패턴, 이름 붙은 `break`, `?`와 `From` 변환, `Box<dyn Error>`
- `Vec VecDeque HashMap HashSet BTreeMap BTreeSet Rc RefCell Cell OnceLock LazyLock thread_local! Cow Any`
- `&String`을 `&str` 자리에 넘기기, `string == "x"`, `&s[1..]`. `.as_str()`로 바꿔 쓸 필요가 없다.
- `const`와 `static` 안의 산술, 캐스트, 배열 길이 계산: `const K: usize = 3 * 4 + 1;`, `[0; K]`, `1.0 / 3.0`
- `{:?}`, `{:#?}`, 폭, 정밀도, 정렬, 채움, `{:#x}`, `{:08b}`, `{:e}`, `{:w$.p$}`. `f32`와 `f64`의 출력과 `parse`도 같다.
- `impl Iterator`를 받아 `impl Iterator`를 돌려주는 함수를 겹쳐 부르기(3단까지 확인), `grid[i][i - 1] = grid[i][2] * 2`

`HashMap`은 되지만 순회 순서가 rustc와 다르므로 순서가 출력에 닿으면 `BTreeMap`을 쓰거나 정렬한다.

**rustc가 거부하는 코드를 Rattle이 받는 경우도 있었다**(타입이 덜 정해진 클로저 매개변수). 그래서 `cargo test`와 `tool/rattle.sh test`를 둘 다 돌려야 한다.

## 3. 측정 결과

### 3.1 M1 스켈레톤

`crates/`의 14개 크레이트(커밋 `0c32c48`)를 `check`와 `build`에 넣었다. **Rattle이 거부한 시그니처는 없다.** 직접 의존만 넘겨도 되고 전이 의존은 넘길 필요가 없다.

### 3.2 실패했을 때의 동작

| 일 | 종료 코드 | stderr |
|---|---|---|
| overflow, 0 나눗셈, 범위 밖 shift, 잘못된 색인·범위·문자 경계, `unwrap`/`expect`, `RefCell` 이중 대여, `panic!`, `todo!` | 132 (SIGILL) | `panicked at 파일:줄:칸:`과 메시지 |
| `BTreeMap`에서 없는 키를 `map[&k]`로 | 132 | 메시지만 있고 위치가 없다 |
| 메모리 고갈, 스택 고갈 | 133 (SIGTRAP) | **아무것도 없다** |
| `std::process::exit(9)`, `ExitCode::from(3)` | 9, 3 | 없음. stdout은 비워진다 |

색인 오류 메시지에는 rustc와 달리 길이와 색인 값이 없다. `as`의 잘라냄과 포화, NaN 처리는 rustc와 같다.

파일을 바이트로 읽고 쓰기, stdin, 명령줄 인자, `TcpListener`/`TcpStream`과 스레드(루프백으로 실제 송수신)도 된다.

### 3.3 메서드 조회 함정 (재현됨)

```rust
trait T { fn try_push(&mut self, x: u8) -> &str; }
impl T for Vec<u8> { fn try_push(&mut self, _: u8) -> &str { "mine" } }
v.try_push(2)           // rustc: "mine"   Rattle: Ok(()), 실제로 원소가 들어간다
T::try_push(&mut v, 2)  // 둘 다 "mine"
```

Rattle의 `Vec`에는 rustc에 없는 `try_push`가 있고 그것이 먼저 잡힌다. 반환 타입까지 다르지만 `{:?}`로 찍으면 컴파일이 통과한다. 일부러 만든 이 예 말고, 시험한 평범한 코드 약 170줄에서는 일어나지 않았다.

### 3.4 float

무작위 입력 20만 개씩의 결과를 비트로 비교했다.

| 결과 | 연산 |
|---|---|
| **비트까지 같음** (`f32`, `f64`) | `+ - * / %`, `sqrt floor ceil round round_ties_even trunc fract abs signum recip min max copysign rem_euclid div_euclid to_radians to_degrees powi`, 정수·float 캐스트, `{}`/`{:?}`/`{:.2}`/`{:e}` 출력. `f32::mul_add`와 `f32::parse`도 같다 |
| 다를 수 있음 | `f32`: `sin cos exp ln log2 powf`. `f64`: `sin cos tan exp ln log2 log10 atan atan2 cbrt powf hypot` |

차이의 크기(입력 10만 개, `f32`): `sin`과 `cos`는 1.3%, `powf`와 `exp`는 0.06%, `ln`은 0.014%에서 달랐고 **모두 1 ulp**였다. `f64::sin`은 0.14%, 역시 1 ulp다. `f32`의 `tan atan atan2 cbrt log10 hypot`은 이 입력에서는 같았지만 보장은 아니다.

### 3.5 재귀 깊이 (스택 8 MiB)

| 재귀 | Rattle | Rattle `-O3` | rustc `-O` | rustc 디버그 |
|---|---:|---:|---:|---:|
| `Vec<Node>` 트리를 도는 단순한 함수 | 약 173,000 | 약 129,000 | 약 261,000 | 약 173,000 |
| 같은 트리의 자동 drop | 약 173,000 | 약 129,000 | 약 130,000 | 약 74,000 |
| arena 트리 직렬화(함수 안에서 `format!`) | 약 52,000 | (미측정) | (미측정) | (미측정) |

작은 함수의 프레임은 48~160바이트로 rustc와 비슷하다. 지역 변수가 큰 레이아웃 함수의 프레임은 재지 않았다. 스택이 넘치면 메시지 없이 133으로 죽으므로 깊이 한도는 그대로 둔다.

### 3.6 시간

한 파일짜리 프로그램. 실행 시간은 한 번 잰 값이다.

| | Rattle | Rattle `-O3` | rustc `-O` | rustc 디버그 |
|---|---:|---:|---:|---:|
| 빌드 | 0.02 s | 0.14 s | 0.26 s | – |
| 1280×720 RGBA 알파 채우기 30번 | 134 ms | 43 ms | 43 ms | 782 ms |
| `f32` 누적 커버리지 30번 | 51 ms | 22 ms | 22 ms | 173 ms |
| `u64`, `f32` 100만 개씩 정렬 | 90 ms | 56 ms | 49 ms | 858 ms |
| 문자열 만들기와 단어 세기 | 96 ms | 58 ms | 132 ms | 556 ms |

`-O3`는 rustc 릴리스와 비슷하고, 기본 빌드는 정수·float 루프에서 2~3배 느리다. 평소에는 기본 빌드를 쓰고 속도를 볼 때만 `-O3`를 쓴다. overflow와 색인 검사는 `-O3`에도 남는다.

## 4. `rattle.md`에서 고칠 곳

| 절 | 적힌 내용 | 실제 |
|---|---|---|
| 4.1 | Bazel 없는 라이브러리 빌드는 추정 | 된다. 일곱 크레이트 전부 약 7~10초, 최대 메모리 약 260 MB. `--library-crates`에는 일곱 개를 모두 준다. 라이브러리의 `.rts`를 `-O3`로 만들어 dev 빌드와 `-O3` 빌드가 같이 쓴다 |
| 4.3 | 테스트 하네스를 `rattle build`로 링크한다 | 링크는 되지만 **모든 테스트가 52(그런 테스트 없음)로 끝난다.** `build`는 아래 크레이트의 테스트를 하네스에 알려 주지 않는다. 하네스도 `bodies` → `object` → `link` 단계로 만들면 된다 |
| 5.3, 4.3 | `cargo test`가 주, Rattle은 골든 테스트로만 확인 | `#[test]`를 Rattle 빌드로 그대로 돌린다 |
| 1.9, 1.7 | `String`은 `Deref`가 아니므로 `&*x`로 쓴다 | `&s`의 `&str` 변환도 `&*s`도 된다. 안 되는 것은 `.deref()` 호출과 `Deref<Target = str>` 바운드뿐이다 |
| 1.4 | 상수 안의 산술은 goal이 남는다 | `--unproved`에서는 그대로 컴파일되고 값도 rustc와 같다. 증명 빌드에서는 확인하지 않았다 |
| 1.7 | 상수를 가진 트레이트에 주의 | `const SIDES: u32;`와 `Self::SIDES`는 그대로 된다 |
| 1.11 | 색인 오류 등은 stdout의 끝나지 않은 줄을 잃는다 | 맞다. overflow와 `unwrap`도 그렇다. `panic!`, `todo!`, `Result::expect`는 잃지 않는다 |
| 1.5, 7.2-12 | float 출력과 `parse`가 같은지 모른다 | 같다(3.4) |
| 7.1-3 | 전이 의존을 넘겨야 하는지 모른다 | 직접 의존만으로 된다 |
| 7.2-11 | `{:?}`가 Rust와 같은지 모른다 | 시험한 `enum`, 중첩 구조체, 튜플, 컬렉션, `{:#?}`에서 같다 |

`PLAN.md` 2.3절에서 풀어도 되는 규칙: `s.as_str()` 강제, `const`·`static`에 리터럴만 쓰기, 테스트에서 `{:?}` 비교 금지. 나머지는 유지하는 편이 낫다.

## 5. 아직 모르는 것

- **Bazel 없는 증명 검사.** 첫 단계인 `rattle logic`(논리 라이브러리 42개 검사)은 셸에서 약 7초 만에 끝났다. 다음 단계인 `core`의 `contracts`는 오류 279개로 실패했다. 넘긴 파일 목록이 잘못됐을 가능성이 커서 컴파일러 쪽 제약인지는 아직 모른다. 크레이트 하나를 증명한 적은 없다.
- 큰 크레이트에서의 빌드 시간과 메모리, 테스트 수백 개일 때의 시간
- 큰 상수 표와 `include_str!`의 크기 한도
- `rattle interpret`(정의되지 않은 동작을 찾는 해석기)를 여러 크레이트에 쓰는 방법
- 조회 함정의 다른 형태(README "Gotchas in lookup"의 나머지)
