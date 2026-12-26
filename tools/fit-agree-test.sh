#!/usr/bin/env bash
# fit-agree-test.sh - check that the picture-fit arithmetic exists once in effect: the copy of
# the fit arithmetic in tools/fit-measure.py (which tools/fit-test.sh uses to predict
# where the game's picture must be) gives the same numbers as csfit/csfit_core.c, the code
# CSFIT.DLL is built from. Host only: no Wine, no game, no Pillow.
#
# Usage: tools/fit-agree-test.sh
#   Builds csfit/test_core.c with csfit/csfit_core.c (host gcc, the flags of tools/csfit-test.sh)
#   into a scratch folder under ${TMPDIR:-/tmp}, prints its fixed grid of cases
#   (`test_core --grid`, documented in csfit/test_core.c), and compares in python3:
#     size   fit-measure.py's core_size against the C core_size, over a grid of client sizes
#            and the guard sizes (0, negative);
#     place  fit-measure.py's core_place against the C core_place, for each client's own buffer
#            and for the 640 x 480 menu, wherever the C core_place accepts the sizes (it refuses
#            a size below 1, which the Python copy never receives);
#     expect fit-measure.py's "expect" subcommand (csfit_core.c's map of the menu's fixed art) against
#            the C core_dest_span of the same pixels, over a grid of drawn sizes.
#   fit-measure.py imports Pillow at the top for its screenshot subcommands; none of the
#   arithmetic uses it, so it is loaded here with a stand-in for Pillow and runs without it.
#
# Output: one line per kind ("ok N cases agree" or "FAIL N of M differ", then up to five of the
# differing cases), and "fit-agree-test: pass" or "fit-agree-test: FAILED".
# Exit: 0 every case agrees; 1 a case differs; 2 the C test program did not build; 77 SKIP when
# gcc or python3 is missing.
#
# Needs: gcc, python3.

set -euo pipefail

CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

for tool in gcc python3; do
    command -v "$tool" >/dev/null 2>&1 || { echo "SKIP: $tool is not installed"; exit 77; }
done

work=$(mktemp -d "${TMPDIR:-/tmp}/fit-agree-test.XXXXXX")
trap 'rm -rf "$work"' EXIT

gcc -O2 -std=c99 -Wall -Wextra -Werror -DCSFIT_TEST -o "$work/test_core" \
    "$CRATE/csfit/csfit_core.c" "$CRATE/csfit/test_core.c" \
    || { echo "csfit/test_core.c did not build"; exit 2; }
"$work/test_core" --grid > "$work/grid.txt"

python3 -I -B - "$CRATE/tools/fit-measure.py" "$work/grid.txt" <<'PY'
"""Compare fit-measure.py's arithmetic with the C core's grid (see the script header)."""
import contextlib
import importlib.util
import io
import sys
import types

measure_path, grid_path = sys.argv[1], sys.argv[2]

# fit-measure.py does "from PIL import Image" at the top; its arithmetic never touches it, so a
# stand-in lets it load on a machine without Pillow (and the same way on one with it).
stand_in = types.ModuleType("PIL")
stand_in.Image = None
sys.modules["PIL"] = stand_in
spec = importlib.util.spec_from_file_location("fit_measure", measure_path)
fm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fm)

sizes, places, spans = [], [], {}
with open(grid_path) as f:
    for line in f:
        kind, *nums = line.split()
        nums = [int(v) for v in nums]
        if kind == "size":
            sizes.append(nums)
        elif kind == "place":
            places.append(nums)
        elif kind == "span":
            v, b, d, d0, d1 = nums
            spans[(v, b, d)] = (d0, d1)

failed = False


def report(name, total, bad):
    """Print one kind's result line and up to five differing cases; remember a failure."""
    global failed
    if bad:
        failed = True
        print(f"   FAIL {name}: {len(bad)} of {total} cases differ")
        for case in bad[:5]:
            print(f"        {case}")
    else:
        print(f"   ok   {name}: {total} cases agree")


bad = []
for cw, ah, bw, bh in sizes:
    py = fm.core_size(cw, ah)
    if py != (bw, bh):
        bad.append(f"core_size({cw}, {ah}): C {bw} x {bh}, fit-measure.py {py[0]} x {py[1]}")
report("size", len(sizes), bad)

bad = []
for cw, ah, bw, bh, *c in places:
    py = list(fm.core_place(cw, ah, bw, bh))
    if py != c:
        bad.append(f"core_place({cw}, {ah}, {bw}, {bh}): C {c}, fit-measure.py {py}")
report("place", len(places), bad)


def expect_c(dx, dy, dw, dh):
    """The menu art's edges at a drawn rect by the C map: first pixel d0, last pixel d1 - 1."""
    first = lambda v, b, d: spans[(v, b, d)][0]
    last = lambda v, b, d: spans[(v, b, d)][1] - 1
    return [dx + first(fm.PLATE_L, 640, dw), dx + last(fm.PLATE_R, 640, dw),
            dy + first(fm.PLATE_T, 480, dh), dx + first(fm.BAR_L, 640, dw),
            dy + last(fm.BAR_B, 480, dh)]


drawn = sorted({d for (_, b, d) in spans if b == 480})
bad, total = [], 0
for dw in drawn:
    for dh in drawn:
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            fm.main(["expect", "7", "11", str(dw), str(dh)])
        py = [int(v) for v in out.getvalue().split()]
        c = expect_c(7, 11, dw, dh)
        total += 1
        if py != c:
            bad.append(f"expect 7 11 {dw} {dh}: C {c}, fit-measure.py {py}")
report("expect", total, bad)

print("fit-agree-test: FAILED" if failed else "fit-agree-test: pass")
sys.exit(1 if failed else 0)
PY
