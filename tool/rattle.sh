#!/bin/bash
# Compiles, links and tests the workspace's crates with Rattle, with neither Bazel nor proofs.
#
#   tool/rattle.sh check [CRATE]    compile a crate and those below it (default: every crate)
#   tool/rattle.sh build [-O3]      compile every crate, link the program and print its path, which differs with -O3
#   tool/rattle.sh test [CRATE]     run the #[test]s of a crate, its tests/*.rs and its src/bin/*.rs, each in its own process
#
# CRATE is a folder of crates/ (dom) or a package (starfish_dom).
# These builds are --unproved, so nothing vouches for them: a compiler bug can corrupt memory even in safe code.
#
# RATTLE_HOME is the folder of Rattle that has build/rattle and library/. By default it is
# ../refs/rattle/rattle, seen from the main worktree. TEST_SECONDS is each test's time limit (default 60).
# The standard library is built once, into the main worktree's out/, and all worktrees share it.
# All else goes into this worktree's out/rattle, where a second run waits for the first.
#
# What it needs of crates/X/Cargo.toml: [package] with `name = ".."` first, and in [dependencies] and
# [dev-dependencies] only lines like `starfish_dom = { path = "../dom" }`, whose key is that package's name.
# A crate with src/main.rs is a program, named by the file's last `name = ".."`, so by its [[bin]].
set -euo pipefail
export LC_ALL=C

die() { echo "error: $*" >&2; exit 1; }
usage() { sed -n '/^#   tool/s/^#   //p' "$self" >&2; exit 2; }

self=$(realpath "$0")
root=$(dirname "$(dirname "$self")")
main=$(dirname "$(git -C "$root" rev-parse --path-format=absolute --git-common-dir)")
home=$(realpath -e "${RATTLE_HOME:-$main/../refs/rattle/rattle}") || die "set RATTLE_HOME to the folder that has build/rattle"
rattle=$home/build/rattle
[ -x "$rattle" ] || die "there is no compiler at $rattle"
std=$main/out/rattle/std
out=$root/out/rattle
cd "$root"

library=(core os access heap global alloc std)
declare -A at        # each crate's files, without their extension
below=()             # the crates compiled so far, each after its dependencies
level=()             # -O3 or nothing

# compile FOLDER NAME ROOT "DEPENDENCY.." [OPTION..]: the dependencies are only the direct ones.
compile() {
  local name=$2 file=$1/$2 crate extension=rtg inputs=() options=(--crate-name "$2" "${@:5}")
  for crate in $4; do options+=(--interface "${at[$crate]}.rti" --codegen-interface "${at[$crate]}.rtc"); done
  mkdir -p "$1"
  "$rattle" interface "${options[@]}" --output "$file.rti" --codegen-output "$file.rtc" "$3"
  "$rattle" bodies "${options[@]}" --output "$file.rtb" --export-output "$file.rtg" "$3"

  # A dev build reads what the crates below export, and -O3 reads all of their bodies.
  [ ${#level[@]} = 0 ] || extension=rtb
  for crate in "${below[@]}"; do inputs+=("${at[$crate]}.$extension"); done
  "$rattle" object --crate-name "$name" "${library_option[@]}" "${level[@]}" \
    --output "$file.rts" "$file.rtb" "${inputs[@]}"
  at[$name]=$file
  below+=("$name")
}
library_option=()

# link NAME OUTPUT
link() {
  local crate objects=()
  for crate in "${below[@]}"; do objects+=("${at[$crate]}.rts"); done
  "$rattle" link --unproved --crate-name "$1" --output "$2" "${objects[@]}"
  chmod +x "$2"
}

# The dependencies are those in library/*/BUILD.bazel. It takes about 10 seconds.
build_std() {
  local crate level=(-O3) library_option=(--library-crates core,os,access,heap,global,alloc,std)
  local -A needs=([os]="core" [access]="core os" [heap]="core access os" [global]="core"
    [alloc]="core global" [std]="core access alloc global heap os")
  echo "building Rattle's standard library into $std" >&2
  rm -rf "$std" "$std.new"
  for crate in "${library[@]}"; do
    compile "$std.new" "$crate" "$home/library/$crate/src/lib.rt" "${needs[$crate]:-}" "${library_option[@]}"
  done
  mv "$std.new" "$std"
  below=()
}

use_std() {
  local crate
  mkdir -p "$main/out/rattle"
  exec 8> "$main/out/rattle/std.lock"
  flock 8
  if [ ! -d "$std" ] || [ "$rattle" -nt "$std/std.rts" ]; then build_std; fi
  exec 8>&-
  for crate in "${library[@]}"; do
    at[$crate]=$std/$crate
    below+=("$crate")
  done
}

names_in() { sed -n 's/^name = "\(.*\)"$/\1/p' "crates/$1/Cargo.toml"; }
package() { names_in "$1" | sed -n 1p; }
program() { names_in "$1" | sed -n '$p'; }

root_of() {
  local file found=()
  for file in "crates/$1"/src/{lib,main}.{rs,rt}; do [ ! -e "$file" ] || found+=("$file"); done
  [ ${#found[@]} = 1 ] || die "crates/$1 needs exactly one of src/lib.rs and src/main.rs"
  echo "${found[0]}"
}

# dependencies CRATE [dev]: their folders, with the [dev-dependencies] if asked.
dependencies() {
  awk -v dev="${2:-}" '
    function refuse() {
      print "error: " FILENAME ":" FNR ": only `name = { path = \"../folder\" }` is supported" > "/dev/stderr"
      exit 1
    }
    { sub(/[ \t]*(#.*)?$/, "") }
    /^\[.*dependencies/ && !/^\[(dev-)?dependencies\]$/ { refuse() }
    /^\[/ { on = $0 == "[dependencies]" || dev && $0 == "[dev-dependencies]"; next }
    !on || !NF { next }
    !/^[a-z0-9_]+ = \{ path = "\.\.\/[^"\/]+" \}$/ { refuse() }
    { gsub(/.*\.\.\/|".*/, ""); print }' "crates/$1/Cargo.toml"
}

declare -A visited
order=()  # folders of crates/, each after its dependencies

visit() {
  local crate all
  [ -f "crates/$1/Cargo.toml" ] || die "there is no crate crates/$1"
  case ${visited[$1]:-} in
    done) return ;;
    open) die "crates/$1 depends on itself" ;;
  esac
  visited[$1]=open
  all=$(dependencies "$@")
  for crate in $all; do visit "$crate"; done
  visited[$1]=done
  order+=("$1")
}

every_crate() { printf '%s\n' crates/*/Cargo.toml | cut -d / -f 2; }

# usable_in CRATE [dev]: the names of its direct dependencies.
usable_in() {
  local crate all
  all=$(dependencies "$@")
  echo core std
  for crate in $all; do package "$crate"; done
}

compile_crate() {
  local name file all
  name=$(package "$1") file=$(root_of "$1") all=$(usable_in "$1")
  echo "compiling $name" >&2
  compile "$out" "$name" "$file" "$all" --env "$name/CARGO_MANIFEST_DIR=$root/crates/$1"
}

# run_tests CRATE NAME ROOT "DEPENDENCY..": the tests of one root. What it compiles is for them alone.
run_tests() {
  local folder=$out/test crate errors below=("${below[@]}") usual=${at[$2]:-}
  local list=$folder/$2.list options=(--env "$2/CARGO_MANIFEST_DIR=$root/crates/$1") interfaces=()
  mkdir -p "$folder"
  for crate in $4; do interfaces+=(--interface "${at[$crate]}.rti" --codegen-interface "${at[$crate]}.rtc"); done
  if ! errors=$("$rattle" test-list --crate-name "$2" "${options[@]}" "${interfaces[@]}" --output "$list" "$3" 2>&1); then
    if [ "$errors" != "error: \`$2\` has no tests" ]; then
      echo "$errors" >&2
      exit 1
    fi
    # As under cargo, it still has to compile.
    compile "$folder" "$2" "$3" "$4" --tests "${options[@]}"
    at[$2]=$usual
    return 0
  fi
  # The third field of a test that is not run is `ignored`.
  if awk '$3 != "ignored" { found = 1 } END { exit !found }' "$list"; then has_tests=yes; fi
  echo "testing $3" >&2
  compile "$folder" "$2" "$3" "$4" --tests "${options[@]}"

  # `rattle build` gives a harness no tests of the crates below it, but the single steps do.
  compile "$folder" harness "$home/bazel/harness/plain.rt" "core std $2"
  link harness "$folder/$2.harness"
  # As under cargo, a test runs in its crate's folder.
  (cd "crates/$1"; ulimit -c 0 -v 8000000
    bash "$home/bazel/run_tests.sh" "$folder/$2.harness" "$folder/$2.harness" "$list" "${TEST_SECONDS:-60}") || failed=yes
  at[$2]=$usual
}

test_crate() {
  local crate name file all program has_tests='' failed=''
  visit "$1" dev
  for crate in "${order[@]}"; do [ "$crate" = "$1" ] || compile_crate "$crate"; done
  name=$(package "$1") file=$(root_of "$1") all=$(usable_in "$1" dev)
  run_tests "$1" "$name" "$file" "$all"

  # As under cargo, these see the crate built without cfg(test).
  for file in "crates/$1"/{tests,src/bin}/*/main.rs; do
    [ ! -e "$file" ] || die "$file: cargo runs it and this script does not; make it a file of the folder above"
  done
  for file in "crates/$1"/{tests,src/bin}/*.rs; do
    [ -e "$file" ] || continue
    [ "${at[$name]:-}" ] || compile_crate "$1"
    program=$(basename "$file" .rs)
    run_tests "$1" "$program" "$file" "$all $name"
    # Its tests do without a `main`, but a program does not.
    [[ $file != */bin/* ]] || (
      compile "$out/test" "$program" "$file" "$all $name" --env "$program/CARGO_MANIFEST_DIR=$root/crates/$1"
      link "$program" "$out/test/$program.program")
  done
  [ "$has_tests" ] || die "crates/$1 has no tests to run"
  [ ! "$failed" ] || die "some tests of crates/$1 failed"
}

command=${1:-} crate=
case $#/$command in
  2/build) [ "$2" = -O3 ] || usage; level=(-O3) ;;
  1/build | 1/check | 1/test) ;;
  2/check | 2/test)
    crate=$2
    [ -d "crates/$crate" ] || crate=${crate#starfish_} ;;
  *) usage ;;
esac

if [ "$command" = test ] && [ ! "$crate" ]; then
  failed=
  for crate in $(every_crate); do "$self" test "$crate" || failed=yes; done
  [ ! "$failed" ] || die "not every crate has tests that all pass"
  exit
fi

mkdir -p "$out"
exec 9> "$out/lock"
flock 9
use_std

if [ "$command" = test ]; then
  test_crate "$crate"
  exit
fi

for crate in ${crate:-$(every_crate)}; do visit "$crate"; done
for crate in "${order[@]}"; do compile_crate "$crate"; done

if [ "$command" = build ]; then
  found=
  for crate in "${order[@]}"; do
    [[ $(root_of "$crate") == */main.* ]] || continue
    program=$out/$(program "$crate")${level[*]}
    link "$(package "$crate")" "$program"
    echo "$program"
    found=yes
  done
  [ "$found" ] || die "no crate has a src/main.rs"
fi
