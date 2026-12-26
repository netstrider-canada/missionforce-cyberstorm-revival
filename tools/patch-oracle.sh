#!/bin/bash
# patch-oracle.sh - apply the launcher's executable and DLL fixes to copies of the pristine
# game files (kept OUTSIDE the repo) and show, for a human reader, exactly what changed:
# the hashes, the differing-byte runs per file, and objdump listings of sites A, B and C and
# of the caves (the caves call CSFIT.DLL through the added .lnci imports). Run on
# Linux after `cargo test` passes.
#
# Usage: tools/patch-oracle.sh [pristine CSTORM dir] [out dir]
# Defaults: $CYBERSTORM_GAME_DIR/cd-pristine/CSTORM and $CYBERSTORM_GAME_DIR/patched
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
here=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=game-dir.sh
source "$(dirname "${BASH_SOURCE[0]}")/game-dir.sh"
src=${1:-$GAME_CSTORM}
out=${2:-$GAME_PATCHED}
mkdir -p "$out"
cd "$here"
cargo build --release --example patch_exe 2>&1 | grep -E "^(error|warning)" || true
bin=target/release/examples/patch_exe
[ -x "$bin" ] || { echo "example did not build"; exit 1; }

runs() { # list differing bytes between two files as offset runs
  # cmp exits 1 whenever the files differ, which pipefail would turn into the script's exit.
  { cmp -l "$1" "$2" 2>/dev/null || true; } | awk '{o=$1-1; if (o!=prev+1) { if (start!="") printf "%x-%x (%d) ", start, prev, prev-start+1; start=o } prev=o } END { if (start!="") printf "%x-%x (%d)\n", start, prev, prev-start+1; else print "(identical)" }'
}

for f in sharp smooth; do
  echo "=================== $f"
  "$bin" "$src/CSTORM.exe" "$src/CWARSDLL.DLL" "$out" "$f" | tee "$out/patch-$f.log"
  exe="$out/CSTORM-$f.exe"
  echo "--- differing byte runs vs pristine (file offsets), exe:"
  runs "$src/CSTORM.exe" "$exe"
  echo "    plus the appended bytes: $(( $(stat -c %s "$exe") - $(stat -c %s "$src/CSTORM.exe") )) new bytes at the end"
  tok() { grep -o "$1 file 0x[0-9a-f]*" "$out/patch-$f.log" | awk '{print $NF}'; }
  siteA=$(tok "site A"); siteB=$(tok "site B"); siteC=$(tok "site C")
  caveA=$(tok "cave A"); table=$(tok "table")
  echo "--- site A ($siteA):"; objdump -D -b binary -m i386 --start-address=$siteA --stop-address=$((siteA+43)) "$exe" | sed -n '/^ *[0-9a-f]*:/p'
  echo "--- site B ($siteB):"; objdump -D -b binary -m i386 --start-address=$siteB --stop-address=$((siteB+8)) "$exe" | sed -n '/^ *[0-9a-f]*:/p'
  echo "--- site C ($siteC):"; objdump -D -b binary -m i386 --start-address=$siteC --stop-address=$((siteC+6)) "$exe" | sed -n '/^ *[0-9a-f]*:/p'
  echo "--- caves A, B, E1, E2, H ($caveA .. table at $table):"; objdump -D -b binary -m i386 --start-address=$caveA --stop-address=$table "$exe" | sed -n '/^ *[0-9a-f]*:/p' | grep -v "int3"
  echo "--- table ($table):"; od -A x -t x4 -j $((table)) -N 64 "$exe"
done
echo "=================== DLL"
echo "--- differing byte runs vs pristine, dll:"; runs "$src/CWARSDLL.DLL" "$out/CWARSDLL.DLL"
d1=$(grep -o "at file 0x[0-9a-f]*" "$out/patch-sharp.log" | awk '{print $3}')
echo "--- D1 site ($d1), pristine then patched:"
objdump -D -b binary -m i386 --start-address=$d1 --stop-address=$((d1+15)) "$src/CWARSDLL.DLL" | sed -n '/^ *[0-9a-f]*:/p'
objdump -D -b binary -m i386 --start-address=$d1 --stop-address=$((d1+15)) "$out/CWARSDLL.DLL" | sed -n '/^ *[0-9a-f]*:/p'
