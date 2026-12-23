#!/bin/bash
# Prints the lines under crates/ that rustc takes and the project does not (docs/PLAN.md, appendix B).
# Exit code: 0 none, 1 some. Comments are skipped, strings are not.
set -euo pipefail
export LC_ALL=C.UTF-8
cd "$(dirname "$(realpath "$0")")/.."

shopt -s globstar nullglob
sources=(crates/**/*.rs)
manifests=(crates/*/Cargo.toml)
[ ${#sources[@]} != 0 ] && [ ${#manifests[@]} != 0 ] || { echo "error: no crates found" >&2; exit 1; }
found=0

# forbid REASON REGEX [REGEX OF WHAT IS FINE]
# The whole file is searched, because a path or a call can go over several lines: `\s` takes them in.
forbid() {
  perl -CSD -0777 -ne '
    BEGIN {
      ($reason, $bad, $fine) = splice @ARGV, 0, 3;
      $SIG{__WARN__} = sub { die @_ };  # A file it cannot read must not pass.
    }
    @lines = split /\n/;
    # A comment becomes a space and its line breaks. Strings and chars are matched to be kept, as they can have a `//`.
    s{(\b[bc]?r(\#*)".*?"\2|"(?:[^"\\]+|\\.)*+"|\x27(?:\\.[^\x27\n]*|[^\\\x27\n])\x27)|//[^\n]*|(/\*(?:[^*/]++|(?3)|\*(?!/)|/(?!\*))*+\*/)}
     {$1 // " " . $& =~ tr/\n//cdr}gse;
    # What is fine is cut out, so that it does not hide something else in the same line.
    s/$fine//g if $fine;
    while (/$bad/g) {
      $line = 1 + (substr($_, 0, $-[0]) =~ tr/\n//);
      print "$ARGV:$line:$lines[$line - 1]    <- $reason\n" if $line != $last;
      $found = $last = $line;
    }
    $last = 0;
    END { $? ||= 3 if $found }' "$1" "$2" "${3:-}" "${sources[@]}" || { [ $? = 3 ] && found=1; } || exit 1
}

# These look for the bare names, since `use` lets a name stand without its path.
forbid 'not in the dialect' '\b(include_bytes|union|global_asm|naked_asm|asm|arch|extern|proc_macro|Command|set_var)\b|static\s+mut\b'
forbid 'needs a proof by hand' '\bunsafe\b'
forbid 'not in M1' '\b(dyn|Arc|(Ref|Once|Unsafe|Lazy)Cell|thread_local|OnceLock|LazyLock)\b'
forbid 'not in M1' '\bCell\s*(<|::)|\bcell\s*::'
forbid 'iteration order differs' '\bHash(Map|Set)\b'
forbid 'a glob import takes in unchecked functions' '\b(vec|slice|alloc|io|fs|os)\s*::\s*(\w+\s*::\s*)*(\*|\{[^;]*\*)|\bSliceIndex\b'
forbid 'Rattle silently drops the code' '#!?\s*\[\s*cfg|\bcfg\s*!' '#\[cfg\(test\)\]'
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
