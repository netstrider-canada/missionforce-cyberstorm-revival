#!/usr/bin/env bash
# csfit-test.sh - host unit tests of the fit-zoom helper's pure core (design leg 14, D8 "Host
# unit tests of the core"): builds csfit/csfit_core.c and csfit/test_core.c with the host gcc
# and runs them. The core includes no Windows header, so the arithmetic and both renderers the
# 32-bit CSFIT.DLL uses are tested here exactly as compiled from the same source.
#
# Output: one line per failed check, a timing line (one 3840 x 2160 frame in each mode, printed,
# never asserted) and "N checks, M failed". Exit status 0 only when every check passed.
#
# Needs: gcc.

set -euo pipefail

CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$CRATE/target/csfit-test"
mkdir -p "$OUT"
gcc -O2 -std=c99 -Wall -Wextra -Werror -o "$OUT/test_core" \
    "$CRATE/csfit/csfit_core.c" "$CRATE/csfit/test_core.c"
"$OUT/test_core"
