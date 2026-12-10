#!/usr/bin/env bash
# build-mviewer2.sh - build MVIEWER2.EXE, Revival's help opener (design leg 20,
# docs/investigation/leg20-design.md), the crate's second program (src/bin/mviewer2.rs, MIT, ours).
#
# Usage: tools/build-mviewer2.sh [extra cargo arguments, e.g. --config "<path rewrite>"]
#
# Output (relative to the crate):
#   target/x86_64-pc-windows-gnu/release/mviewer2.exe   the program
#   resources/MVIEWER2.EXE                              a copy, embedded in CyberStormRevival.exe by
#                                                       build.rs (cfg(help_embedded), with the help
#                                                       file); build output, never committed
#   resources/WebView2Loader.dll                        Microsoft's WebView2 loader (x64), copied from
#                                                       the webview2-com-sys crate the opener builds
#                                                       with (leg 20's addendum of 2026-12-09); build.rs
#                                                       pins its SHA-256; never committed
#
# Exact build command (what this script runs):
#   cargo build --release --target x86_64-pc-windows-gnu --bin mviewer2 "$@"
# Run it before the main build, so the launcher embeds this build of the opener; tools/release.sh
# passes its path rewrite, so the program names no build folder. The script prints the SHA-256,
# the imported DLLs and the version block's description.
#
# Needs: cargo with the x86_64-pc-windows-gnu target, x86_64-w64-mingw32-objdump, sha256sum.

set -euo pipefail

CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$CRATE"
exe="target/x86_64-pc-windows-gnu/release/mviewer2.exe"

echo "== MVIEWER2.EXE (help opener)"
cargo build --release --target x86_64-pc-windows-gnu --bin mviewer2 "$@"
cp "$exe" resources/MVIEWER2.EXE
# The loader DLL the opener loads at run time, from the exact webview2-com-sys package cargo used.
sys_dir=$(cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-gnu 2>/dev/null \
  | python3 -I -c 'import json, sys; m = json.load(sys.stdin); print(next(p["manifest_path"] for p in m["packages"] if p["name"] == "webview2-com-sys").rsplit("/", 1)[0])')
cp "$sys_dir/x64/WebView2Loader.dll" resources/WebView2Loader.dll
echo "WebView2Loader.dll: $(stat -c %s resources/WebView2Loader.dll) bytes, SHA-256 $(sha256sum resources/WebView2Loader.dll | cut -d' ' -f1)"

echo "== result"
echo "MVIEWER2.EXE: $(stat -c %s "$exe") bytes"
echo "SHA-256:      $(sha256sum "$exe" | cut -d' ' -f1)"
echo "imports:      $(x86_64-w64-mingw32-objdump -p "$exe" | sed -n 's/^\tDLL Name: //p' | tr '\n' ' ')"
# The loader is loaded at run time by full path; an import of it would stop the opener starting
# on a PC without it (leg 20c), so it must not be linked.
if x86_64-w64-mingw32-objdump -p "$exe" | grep -qi 'DLL Name: WebView2Loader'; then
  echo "MVIEWER2.EXE imports WebView2Loader.dll: it must load it at run time instead" >&2; exit 1
fi
# The version block's FileDescription, read as UTF-16 text.
python3 -I - "$exe" <<'PY'
import sys
b = open(sys.argv[1], "rb").read()
want = "CyberStorm Revival help opener".encode("utf-16-le")
if want not in b:
    sys.exit("the version block does not name the help opener")
print("version:      FileDescription \"CyberStorm Revival help opener\"")
PY
