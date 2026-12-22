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
  local fine=${3:-'^$'} line lines
  # -a: a stray NUL byte must not turn the lines into "binary file matches".
  lines=$(grep -anHP -- "$2" "${sources[@]}" < /dev/null) || [ $? = 1 ] || { echo "error: grep failed" >&2; exit 1; }
  while IFS= read -r line; do
    [[ ! ${line#*:*:} =~ ^[[:space:]]*(//|$) ]] || continue
    # What is fine is cut out, so that it does not hide something else in the same line.
    grep -qP -- "$2" <<< "$(sed -E "s/$fine//g" <<< "${line#*:*:}")" || continue
    echo "$line    <- $1"
    found=1
  done <<< "$lines"
}

# These look for the bare names, since `use` lets a name stand without its path.
forbid 'not in the dialect' '\b(include_bytes|union|global_asm|naked_asm|asm|arch|extern|proc_macro|Command|set_var)\b|static\s+mut\b'
forbid 'needs a proof by hand' '\bunsafe\b'
forbid 'not in M1' '\b(dyn|Arc|((Ref|Once|Unsafe|Lazy)?Cell)|thread_local|OnceLock|LazyLock)\b'
forbid 'iteration order differs' '\bHash(Map|Set)\b'
forbid 'a glob import takes in unchecked functions' '\b(vec|slice|alloc|io|fs|os)::(\w+::)*(\*|\{.*\*)|\bSliceIndex\b'
forbid 'Rattle silently drops the code' '#!?\s*\[\s*cfg|\bcfg!' '#\[cfg\(test\)\]'
math='a?(sin|cos|tan)h?|atan2|sin_cos|exp2?|exp_m1|ln|ln_1p|log|log2|log10|powf|powi|cbrt|hypot|(ln_)?gamma|erfc?|mul_add'
forbid 'the last bit differs' "\\.\\s*($math)\\s*\\(|::\\s*($math)\\b"
forbid 'a keyword in edition 2024' '\bgen\b'
for i in "${!sources[@]}"; do
  [[ ${sources[i]} != crates/style/* ]] || unset "sources[i]"
done
forbid 'only crates/style may use it' '\bRc\b'

awk '
  /^[ \t]*(#|$)/ { next }
  /^\[/ { dependencies = /dependencies/ }
  /^[ \t]*(build|proc-macro)[ \t]*=/ || (dependencies && !/^\[/ && !/path[ \t]*=/) {
    print FILENAME ":" FNR ":" $0 "    <- only path dependencies, no build script, no proc macro"; found = 1
  }
  END { exit found }' "${manifests[@]}" || found=1
for file in crates/*/build.rs; do echo "$file    <- no build script"; found=1; done
exit $found
