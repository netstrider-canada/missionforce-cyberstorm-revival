#!/usr/bin/env bash
# csfit-test.sh - host unit tests of the fit-zoom helper's pure core (design leg 14, D8 "Host
# unit tests of the core"): builds csfit/csfit_core.c and csfit/test_core.c with the host gcc
# and runs them. The core includes no Windows header, so the arithmetic and both renderers the
# 32-bit CSFIT.DLL uses are tested here exactly as compiled from the same source. Every build
# defines CSFIT_TEST, which only lets the tests set the left column end piece's expected
# fingerprint to that of their generated buffer (no game art is committed; design leg 18, D7).
#
# Output: one line per failed check, a timing line (one 3840 x 2160 frame in each mode, printed,
# never asserted) and "N checks, M failed". Exit status 0 only when every check passed.
#
# Then two negative controls, each of which must fail on its own checks only:
#   - the battle bar's continuation (design leg 18, D5): built with -DCSFIT_BAR_OFF
#     (core_bar_src always returns its column, as before leg 18), "bar: ..." checks fail, among
#     them the one that the gap renders the band's colours;
#   - the tall battle's left column end (design leg 18, D7): built with -DCSFIT_COL_OFF
#     (core_col_active always 0, core_col_src always its row), "col: ..." checks fail, among them
#     the one that nothing under the column renders black.
# Each prints "negative control: ok" or the reason it did not hold, which fails the script.
#
# Needs: gcc.

set -euo pipefail

CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$CRATE/target/csfit-test"
mkdir -p "$OUT"
gcc -O2 -std=c99 -Wall -Wextra -Werror -DCSFIT_TEST -o "$OUT/test_core" \
    "$CRATE/csfit/csfit_core.c" "$CRATE/csfit/test_core.c"
"$OUT/test_core"

# negative NAME FLAG PREFIX MUSTFAIL: build with -DFLAG, require a failure, only PREFIX checks
# failing, and the check MUSTFAIL among them.
negative() {
    local name=$1 flag=$2 prefix=$3 mustfail=$4 rc=0 out fails
    echo "== negative control: $name switched off (-D$flag)"
    gcc -O2 -std=c99 -Wall -Wextra -Werror -DCSFIT_TEST -D"$flag" -o "$OUT/test_core_$flag" \
        "$CRATE/csfit/csfit_core.c" "$CRATE/csfit/test_core.c"
    out=$("$OUT/test_core_$flag") || rc=$?
    fails=$(printf '%s\n' "$out" | grep '^FAIL ' || true)
    if [ "$rc" -eq 0 ]; then
        echo "negative control FAILED: with $name off every check still passed"; exit 1
    elif printf '%s\n' "$fails" | grep -qv "^FAIL $prefix: "; then
        echo "negative control FAILED: checks other than the $prefix checks failed with $name off:"
        printf '%s\n' "$fails" | grep -v "^FAIL $prefix: "; exit 1
    elif ! printf '%s\n' "$fails" | grep -qF "FAIL $mustfail"; then
        echo "negative control FAILED: \"$mustfail\" did not fail with $name off"; exit 1
    fi
    echo "negative control: ok ($(printf '%s\n' "$fails" | wc -l) $prefix checks fail with $name off, as they must)"
}
negative "the bar continuation" CSFIT_BAR_OFF bar "bar: sharp, 1792 x 480: the gap renders the band's colours"
negative "the left column end" CSFIT_COL_OFF col "col: sharp, 640 x 1102: nothing under the column renders black"
