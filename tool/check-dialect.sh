#!/bin/bash
# Prints the lines under crates/ that rustc takes and the project does not (docs/PLAN.md, appendix B).
# Exit code: 0 none, 1 some. Lines that are only a comment are skipped.
set -euo pipefail
export LC_ALL=C.UTF-8
cd "$(dirname "$(realpath "$0")")/.."

shopt -s globstar nullglob
sources=(crates/**/*.rs)
manifests=(crates/*/Cargo.toml)
[ ${#sources[@]} != 0 ] && [ ${#manifests[@]} != 0 ] || { echo "error: no crates found" >&2; exit 1; }
found=0

# forbid REASON REGEX [REGEX OF WHAT IS FINE]
forbid() {
  local fine=${3:-'^$'} line code
  while IFS= read -r line; do
    code=${line#*:*:}
    [[ ! $code =~ ^[[:space:]]*// ]] || continue
    # What is fine is cut out, so that it does not hide something else in the same line.
    grep -qP -- "$2" <<< "$(sed -E "s/$fine//g" <<< "$code")" || continue
    echo "$line    <- $1"
    found=1
  done < <(grep -nHP -- "$2" "${sources[@]}" || [ $? = 1 ])
}

forbid 'not in the dialect' 'include_bytes!|static mut|\bunion\b|asm!|core::arch|extern "C"|proc_macro|std::process::Command|set_var'
forbid 'needs a proof by hand' '\bunsafe\b'
forbid 'not in M1' '\bdyn\b|\bRc<|\bArc<|RefCell|\bCell<|thread_local!|OnceLock|LazyLock'
forbid 'iteration order differs' 'HashMap|HashSet'
forbid 'a glob import takes in unchecked functions' 'use std::(vec|slice|alloc|io|fs|os)(::\w+)*::\*'
forbid 'Rattle silently drops the code' '#!?\[cfg|\bcfg!' '#\[cfg\(test\)\]'
forbid 'the last bit differs' 'mul_add|\.(sin|cos|tan|asin|acos|atan|atan2|exp|exp2|ln|log|log2|log10|powf|powi|cbrt|hypot)\('
forbid 'a keyword in edition 2024' '\bgen\b'

awk '
  /^[ \t]*(#|$)/ { next }
  /^\[/ { dependencies = /dependencies/ }
  /^[ \t]*(build|proc-macro)[ \t]*=/ || (dependencies && !/^\[/ && !/path[ \t]*=/) {
    print FILENAME ":" FNR ":" $0 "    <- only path dependencies, no build script, no proc macro"; found = 1
  }
  END { exit found }' "${manifests[@]}" || found=1
for file in crates/*/build.rs; do echo "$file    <- no build script"; found=1; done
exit $found
