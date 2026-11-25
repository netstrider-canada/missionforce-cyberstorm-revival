#!/bin/bash
# patch-oracle.sh - apply the launcher's executable and DLL fixes to copies of the pristine
# game files (kept OUTSIDE the repo) and show, for a human reader, exactly what changed:
# the hashes, the differing-byte runs per file, and objdump listings of both cave sites and
# the cave itself. Run on Linux after `cargo test` passes.
#
# Usage: tools/patch-oracle.sh [pristine CSTORM dir] [out dir]
# Defaults: $HOME/games/cyberstorm/cd-pristine/CSTORM and $HOME/games/cyberstorm/patched
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
here=$(cd "$(dirname "$0")/.." && pwd)
src=${1:-$HOME/games/cyberstorm/cd-pristine/CSTORM}
out=${2:-$HOME/games/cyberstorm/patched}
mkdir -p "$out"
cd "$here"
cargo build --release --example patch_exe 2>&1 | grep -E "^(error|warning)" || true
bin=target/release/examples/patch_exe
[ -x "$bin" ] || { echo "example did not build"; exit 1; }

runs() { # list differing bytes between two files as offset runs
  cmp -l "$1" "$2" 2>/dev/null | awk '{o=$1-1; if (o!=prev+1) { if (start!="") printf "%x-%x (%d) ", start, prev, prev-start+1; start=o } prev=o } END { if (start!="") printf "%x-%x (%d)\n", start, prev, prev-start+1; else print "(identical)" }'
}

for f in 1 2 3; do
  echo "=================== factor $f"
  "$bin" "$src/CSTORM.exe" "$src/CWARSDLL.DLL" "$out" "$f" | tee "$out/patch-f$f.log"
  exe="$out/CSTORM-f$f.exe"
  echo "--- differing byte runs vs pristine (file offsets), exe:"
  runs "$src/CSTORM.exe" "$exe"
  echo "    plus the appended bytes: $(( $(stat -c %s "$exe") - $(stat -c %s "$src/CSTORM.exe") )) new bytes at the end"
  siteA=$(grep -o "site A file 0x[0-9a-f]*" "$out/patch-f$f.log" | awk '{print $4}')
  siteB=$(grep -o "site B file 0x[0-9a-f]*" "$out/patch-f$f.log" | awk '{print $4}')
  caveA=$(grep -o "cave A file 0x[0-9a-f]*" "$out/patch-f$f.log" | awk '{print $4}')
  caveB=$(grep -o "cave B file 0x[0-9a-f]*" "$out/patch-f$f.log" | awk '{print $4}')
  fb=$(grep -o "factor byte file 0x[0-9a-f]*" "$out/patch-f$f.log" | awk '{print $4}')
  echo "--- site A ($siteA):"; objdump -D -b binary -m i386 --start-address=$siteA --stop-address=$((siteA+43)) "$exe" | sed -n '/^ *[0-9a-f]*:/p'
  echo "--- site B ($siteB):"; objdump -D -b binary -m i386 --start-address=$siteB --stop-address=$((siteB+15)) "$exe" | sed -n '/^ *[0-9a-f]*:/p'
  echo "--- cave A ($caveA) .. cave B ($caveB) .. factor byte ($fb):"; objdump -D -b binary -m i386 --start-address=$caveA --stop-address=$((fb+1)) "$exe" | sed -n '/^ *[0-9a-f]*:/p' | grep -v "int3"
done
echo "=================== DLL"
echo "--- differing byte runs vs pristine, dll:"; runs "$src/CWARSDLL.DLL" "$out/CWARSDLL.DLL"
d1=$(grep -o "at file 0x[0-9a-f]*" "$out/patch-f1.log" | awk '{print $3}')
echo "--- D1 site ($d1), pristine then patched:"
objdump -D -b binary -m i386 --start-address=$d1 --stop-address=$((d1+15)) "$src/CWARSDLL.DLL" | sed -n '/^ *[0-9a-f]*:/p'
objdump -D -b binary -m i386 --start-address=$d1 --stop-address=$((d1+15)) "$out/CWARSDLL.DLL" | sed -n '/^ *[0-9a-f]*:/p'
