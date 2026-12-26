#!/usr/bin/env bash
# build-csfit.sh - build CSFIT.DLL, Revival's 32-bit fit-zoom helper the launcher installs beside
# the game, from csfit/ (MIT, ours).
#
# Output (relative to the crate):
#   target/csfit/CSFIT.DLL    the DLL
#   resources/CSFIT.DLL       a copy, embedded in the launcher by build.rs (cfg(csfit_embedded));
#                             like resources/WINMX.DLL it is build output and never committed
#
# Exact build command (what this script runs):
#   i686-w64-mingw32-gcc -O2 -std=gnu99 -static-libgcc -s -shared \
#       -Wl,--enable-stdcall-fixup,--gc-sections,--no-insert-timestamp,--image-base=0x65140000 \
#       -nostdlib -fno-tree-loop-distribute-patterns -fno-asynchronous-unwind-tables -Wl,-e,_DllMainCRTStartup@12 -Wall -Wextra -Werror \
#       -o target/csfit/CSFIT.DLL csfit/csfit.c csfit/csfit_core.c csfit/csfit.def \
#       -lkernel32 -luser32 -lgdi32 -lgcc
# The flags are those of tools/build-ogg-winmm.sh, plus three so the DLL imports only KERNEL32,
# USER32 and GDI32: -nostdlib (no C runtime, so no msvcrt.dll import and no startup code),
# its own entry point, and -fno-tree-loop-distribute-patterns (so gcc does not turn the DLL's own
# copy loops into calls to the C library); -fno-asynchronous-unwind-tables leaves out unwind
# tables nothing reads (no C++ and no debugger is involved). libgcc is linked statically for 64-bit division.
# --no-insert-timestamp keeps the link time out of the header, and --image-base fixes the load
# address: without it MinGW's ld picks one from a hash of the output file's full path, so the
# bytes changed with the folder the repo sits in (2026-12-18, found when the code was built from
# another folder). 0x65140000 is the address the recorded builds had, so the hash is unchanged. Together
# they make the DLL byte-identical from build to build and folder to folder; the script prints
# its SHA-256.
#
# Needs: i686-w64-mingw32-gcc, -objdump (mingw-w64), sha256sum.

set -euo pipefail

CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$CRATE/target/csfit"
CC=i686-w64-mingw32-gcc
OBJDUMP=i686-w64-mingw32-objdump

mkdir -p "$OUT"
echo "== CSFIT.DLL (32-bit)"
(cd "$CRATE/csfit" && $CC -O2 -std=gnu99 -static-libgcc -s -shared \
    -Wl,--enable-stdcall-fixup,--gc-sections,--no-insert-timestamp,--image-base=0x65140000 \
    -nostdlib -fno-tree-loop-distribute-patterns -fno-asynchronous-unwind-tables -Wl,-e,_DllMainCRTStartup@12 -Wall -Wextra -Werror \
    -o "$OUT/CSFIT.DLL" csfit.c csfit_core.c csfit.def \
    -lkernel32 -luser32 -lgdi32 -lgcc)
cp "$OUT/CSFIT.DLL" "$CRATE/resources/CSFIT.DLL"

echo "== result"
echo "CSFIT.DLL: $(stat -c %s "$OUT/CSFIT.DLL") bytes"
echo "SHA-256:   $(sha256sum "$OUT/CSFIT.DLL" | cut -d' ' -f1)"
$OBJDUMP -f "$OUT/CSFIT.DLL" | grep -E 'file format|architecture'
IMPORTS="$($OBJDUMP -p "$OUT/CSFIT.DLL" | sed -n 's/^\tDLL Name: //p' | tr '\n' ' ')"
echo "imports:   $IMPORTS"
bad=0
for d in $IMPORTS; do
    case "${d^^}" in
        KERNEL32.DLL|USER32.DLL|GDI32.DLL) ;;
        *) echo "  UNEXPECTED IMPORT: $d"; bad=1 ;;
    esac
done
EXPORTS="$($OBJDUMP -p "$OUT/CSFIT.DLL" | sed -n '/\[Ordinal\/Name Pointer\] Table/,/^$/p')"
for f in fit_size fit_place fit_blit fit_scale_x fit_scale_y fit_movie; do
    if echo "$EXPORTS" | grep -qE "^[[:space:]]*\[ *[0-9]+\].*[[:space:]]$f\$"; then echo "  exported: $f"; else echo "  MISSING:  $f"; bad=1; fi
done
exit $bad
