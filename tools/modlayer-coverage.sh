#!/usr/bin/env bash
# modlayer-coverage.sh - line coverage of the mod layer's host-side Rust (the
# figures in docs/modlayer-tests.md): Revival's own side (src/modlayer.rs and
# the mod-layer functions of src/install.rs, src/remove.rs, src/report.rs and src/pe.rs) under
# `cargo test`, and the loader's host crates (vendor/cs-merger: injector-game, injector-api,
# injector-describe) under their own tests.
#
# The loader itself (vendor/cs-merger/injector) is a 32-bit Windows DLL: it is not measured here.
# Its unit tests run under Wine (tools/modlayer-unit-test.sh) and its behaviour in the real game is
# checked by the Wine lanes (tools/modlayer-test.sh and the others); docs/modlayer-tests.md says
# which lane covers which behaviour.
#
# Usage: tools/modlayer-coverage.sh
# Needs: cargo-llvm-cov and the llvm-tools component (rustup component add llvm-tools-preview).
# Output: one line per measured part (lines run / lines, per cent) and the lines not run, also
#   written to $COVERAGE_DIR/summary.txt (default ${TMPDIR:-/tmp}/revival-modlayer-coverage).
# Exit: 0 measured; 1 a test failed; 2 bad set-up. It measures and reports; it sets no threshold.
# This is a heavy build: it can use several GB of memory.
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${COVERAGE_DIR:-${TMPDIR:-/tmp}/revival-modlayer-coverage}"
mkdir -p "$OUT"
command -v cargo-llvm-cov >/dev/null || { echo "no cargo-llvm-cov (cargo install cargo-llvm-cov --locked)"; exit 2; }
BIN="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin"
[ -x "$BIN/llvm-cov" ] || { echo "no llvm-cov in $BIN (rustup component add llvm-tools-preview)"; exit 2; }

# measure NAME DIR ARGS...: run the tests of DIR with coverage, then write NAME.lcov from every
#   test program that ran. (This cargo puts test programs where cargo-llvm-cov's own report does
#   not look, so the report is made here, from the programs the run names.)
measure() {
  local name=$1 dir=$2; shift 2
  local tdir="$OUT/target-$name" objs=()
  ( cd "$dir" && CARGO_TARGET_DIR="$tdir" cargo llvm-cov clean --workspace >/dev/null 2>&1 || true
    CARGO_TARGET_DIR="$tdir" cargo llvm-cov --no-report --locked "$@" ) > "$OUT/$name-test.log" 2>&1 \
    || { tail -30 "$OUT/$name-test.log"; echo "the tests of $name failed"; exit 1; }
  grep -E '^test result' "$OUT/$name-test.log" | sed "s/^/   $name: /"
  mapfile -t objs < <(sed -n 's/^ *Running .* (\(.*\))$/\1/p' "$OUT/$name-test.log")
  # Programs the tests start themselves (the describe tool) are measured too.
  [ "$name" = loader-host ] && mapfile -t -O "${#objs[@]}" objs < <(find "$tdir/llvm-cov-target" -type f -name describe -perm -u+x)
  "$BIN/llvm-profdata" merge -sparse "$tdir"/llvm-cov-target/*.profraw -o "$OUT/$name.profdata"
  "$BIN/llvm-cov" export -format=lcov -instr-profile="$OUT/$name.profdata" \
    "${objs[0]}" $(printf -- '-object %s ' "${objs[@]:1}") > "$OUT/$name.lcov"
}

echo "== host tests with coverage"
measure revival "$CRATE"
if [ -f "$CRATE/vendor/cs-merger/Cargo.toml" ]; then
  measure loader-host "$CRATE/vendor/cs-merger" --offline -p injector-game -p injector-api -p injector-describe
else
  echo "   note the mod layer's sources are not here: only Revival's side is measured"
fi

echo "== line coverage"
python3 -I - "$CRATE" "$OUT" > "$OUT/summary.txt" <<'PY'
import os, re, sys
crate, out = sys.argv[1:3]
# What is measured: a whole file, or the named functions of a file (the mod layer's part of it).
PARTS = [
    ("src/modlayer.rs", None),
    ("src/install.rs", ["modlayer_bytes", "modlayer_mods", "write_mod_layer"]),
    ("src/remove.rs", ["plan_install"]),
    ("src/report.rs", ["mod_layer_files"]),
    ("src/pe.rs", ["add_import", "add_import_in", "imports", "stack_reserve", "set_stack_reserve"]),
    ("vendor/cs-merger/injector/game/src/lib.rs", None),
    ("vendor/cs-merger/injector/api/src/lib.rs", None),
    ("vendor/cs-merger/injector/api/src/settings.rs", None),
    ("vendor/cs-merger/injector/describe/src/main.rs", None),
]
hits = {}  # real path -> {line: count}, the best count over every test program
for name in ("revival", "loader-host"):
    path = os.path.join(out, name + ".lcov")
    if not os.path.exists(path):
        continue
    current = None
    for line in open(path):
        if line.startswith("SF:"):
            current = hits.setdefault(os.path.realpath(line[3:].strip()), {})
        elif line.startswith("DA:") and current is not None:
            n, c = line[3:].split(",")[:2]
            current[int(n)] = max(current.get(int(n), 0), int(c))

def ranges(text, names):
    """The line numbers (1-based) of each named fn, from its signature to its closing brace."""
    lines = text.split("\n"); got = set()
    for name in names:
        for i, l in enumerate(lines):
            if re.match(r"\s*(pub(\(crate\))?\s+)?fn\s+" + re.escape(name) + r"\b", l):
                depth, opened = 0, False
                for j in range(i, len(lines)):
                    depth += lines[j].count("{") - lines[j].count("}")
                    opened |= "{" in lines[j]
                    got.add(j + 1)
                    if opened and depth <= 0:
                        break
    return got

def spans(ns):
    ns = sorted(ns); outl = []
    for n in ns:
        if outl and n == outl[-1][1] + 1: outl[-1][1] = n
        else: outl.append([n, n])
    return ", ".join(f"{a}" if a == b else f"{a}-{b}" for a, b in outl)

for rel, names in PARTS:
    path = os.path.realpath(os.path.join(crate, rel))
    if not os.path.exists(path):
        continue
    data = hits.get(path)
    if data is None:
        print(f"{rel}: not measured (no test program ran it)"); continue
    if names:
        keep = ranges(open(path).read(), names)
        data = {n: c for n, c in data.items() if n in keep}
    run = sum(1 for c in data.values() if c > 0); total = len(data)
    missed = [n for n, c in data.items() if c == 0]
    what = rel + (f" ({', '.join(names)})" if names else "")
    pct = 100.0 * run / total if total else 100.0
    print(f"{what}: {run}/{total} lines, {pct:.1f} %" + (f"; not run: {spans(missed)}" if missed else ""))
PY
cat "$OUT/summary.txt"
