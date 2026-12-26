#!/usr/bin/env bash
# build-ogg-winmm.sh - build the 32-bit CD-audio emulator DLL the launcher installs beside the
# game: ayuanx/ogg-winmm (vendor/ogg-winmm, see vendor/VENDORED.md), renamed WINMX.DLL, plus
# its settings file.
#
# Output (relative to the crate):
#   target/ogg-winmm/WINMX.DLL   the fork's winmm.dll, 32-bit, renamed
#   target/ogg-winmm/WINMX.ini   the fork's resource/winmm.ini with CDDAPath = Music
#
# Why WINMX.ini and not winmm.ini: the DLL reads its settings from its OWN file name with the
# extension swapped (ogg-winmm.c DllMain: GetModuleFileName, then ".ini" over the extension), so
# once the DLL is named WINMX.DLL it reads WINMX.ini. It forwards everything it does not emulate
# to the real %SystemRoot%\System32\winmm.dll (stubs.c loadRealDLL), which is why the game's
# import of WINMM.dll has to be pointed at WINMX.DLL rather than the file shadowing winmm.dll.
#
# The 32-bit libogg / libvorbis / libvorbisfile are compiled here from the vendored Xiph sources
# (libogg 1.3.6, libvorbis 1.3.7), NOT taken from vendor/ogg-winmm/libs/*.a: those are prebuilt
# archives of unrecorded version and provenance (dated 2021-07-08 inside the archives), and
# building from the audited sources keeps every byte of the DLL traceable to a published tarball.
# Set USE_FORK_LIBS=1 to link the fork's prebuilt archives instead (for comparison only).
#
# Exact build commands (what this script runs, $V = vendor, $B = target/ogg-winmm/build):
#   i686-w64-mingw32-gcc -O2 -w -I$V/libogg/include -I$V/libvorbis/include -I$V/libvorbis/lib \
#       -c <libogg: bitwise.c framing.c> <libvorbis: the build.rs list + vorbisfile.c>
#   i686-w64-mingw32-ar rcsD $B/lib/libogg.a ...; $B/lib/libvorbis.a ...; $B/lib/libvorbisfile.a ...
#   sed 's/__REV__/2025,06,20/' $V/ogg-winmm/ogg-winmm.rc.in | \
#       i686-w64-mingw32-windres -O coff -o $B/ogg-winmm.rc.o
#   i686-w64-mingw32-gcc -m32 -std=gnu99 -static-libgcc \
#       -Wl,--enable-stdcall-fixup,--gc-sections,--no-insert-timestamp,--image-base=0x702c0000 -s -O2 -shared \
#       -o $B/winmm.dll ogg-winmm.c player.c stubs.c ogg-winmm.def $B/ogg-winmm.rc.o \
#       -I$V/libogg/include -I$V/libvorbis/include -L$B/lib \
#       -lwinmm -l:libvorbisfile.a -l:libvorbis.a -l:libogg.a
#   cp $B/winmm.dll target/ogg-winmm/WINMX.DLL
# Differences from the fork's Makefile.linuxMinGW, all for reproducibility:
#   - __REV__ is the vendored commit's date (2025,06,20), not the build day, so the version
#     resource does not change from day to day;
#   - --no-insert-timestamp so the PE header carries no link time;
#   - --image-base=0x702c0000 so the load address does not depend on the folder: without it
#     MinGW's ld picks one from a hash of the output file's full path (2026-12-18, found when
#     the code was built from another folder); 0x702c0000 is the recorded builds' address, so the hash
#     is unchanged;
#   - the explicit -I/-L for /usr/i686-w64-mingw32 are dropped (the cross gcc searches them).
# Together these make the DLL byte-identical from build to build (the script prints its SHA-256).
#
# Needs: i686-w64-mingw32-gcc, -ar, -windres, -objdump (mingw-w64), sha256sum.

set -euo pipefail

CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
V="$CRATE/vendor"
OUT="$CRATE/target/ogg-winmm"
B="$OUT/build"
CC=i686-w64-mingw32-gcc
AR=i686-w64-mingw32-ar
WINDRES=i686-w64-mingw32-windres
OBJDUMP=i686-w64-mingw32-objdump
REV="2025,06,20" # date of vendored commit 11c13ecf (vendor/VENDORED.md)

rm -rf "$B"
mkdir -p "$B/ogg" "$B/vorbis" "$B/vorbisfile" "$B/lib"

INC="-I$V/libogg/include -I$V/libvorbis/include"
if [ "${USE_FORK_LIBS:-0}" = 1 ]; then
    echo "== linking the fork's prebuilt vendor/ogg-winmm/libs/*.a (comparison mode)"
    LIBDIR="$V/ogg-winmm/libs"
    INC="-I$V/ogg-winmm/libs/include"
else
    echo "== 32-bit libogg / libvorbis / libvorbisfile from vendored sources"
    # The archives go in their own folder: with -L$B, ld's "-lwinmm" would find the half-written
    # output $B/winmm.dll itself (PE ld links against a DLL found on the search path) instead of
    # MinGW's libwinmm.a, and every waveOut* import comes out undefined.
    LIBDIR="$B/lib"
    # Same source lists as build.rs (plus vorbisfile, which the player uses to decode).
    (cd "$B/ogg" && $CC -O2 -w $INC -c "$V/libogg/src/bitwise.c" "$V/libogg/src/framing.c")
    (cd "$B/vorbis" && $CC -O2 -w $INC -I"$V/libvorbis/lib" -c \
        $(for s in mdct smallft block envelope window lsp lpc analysis synthesis psy info floor1 \
              floor0 res0 mapping0 registry codebook sharedbook lookup bitrate vorbisenc; do
              echo "$V/libvorbis/lib/$s.c"; done))
    (cd "$B/vorbisfile" && $CC -O2 -w $INC -I"$V/libvorbis/lib" -c "$V/libvorbis/lib/vorbisfile.c")
    $AR rcsD "$LIBDIR/libogg.a" "$B"/ogg/*.o
    $AR rcsD "$LIBDIR/libvorbis.a" "$B"/vorbis/*.o
    $AR rcsD "$LIBDIR/libvorbisfile.a" "$B"/vorbisfile/*.o
fi

echo "== ogg-winmm (32-bit)"
sed "s/__REV__/$REV/" "$V/ogg-winmm/ogg-winmm.rc.in" | $WINDRES -O coff -o "$B/ogg-winmm.rc.o"
(cd "$V/ogg-winmm" && $CC -m32 -std=gnu99 -static-libgcc \
    -Wl,--enable-stdcall-fixup,--gc-sections,--no-insert-timestamp,--image-base=0x702c0000 -s -O2 -shared \
    -o "$B/winmm.dll" ogg-winmm.c player.c stubs.c ogg-winmm.def "$B/ogg-winmm.rc.o" \
    $INC -L"$LIBDIR" -lwinmm -l:libvorbisfile.a -l:libvorbis.a -l:libogg.a)

cp "$B/winmm.dll" "$OUT/WINMX.DLL"
# The fork's settings template, with CRLF line endings (a Windows INI file); CDDAPath is
# already "Music" there, asserted below so a changed upstream default is noticed.
grep -q '^CDDAPath = Music' "$V/ogg-winmm/resource/winmm.ini"
sed 's/\r$//; s/$/\r/' "$V/ogg-winmm/resource/winmm.ini" > "$OUT/WINMX.ini"

echo "== result"
echo "WINMX.DLL: $(stat -c %s "$OUT/WINMX.DLL") bytes"
echo "SHA-256:   $(sha256sum "$OUT/WINMX.DLL" | cut -d' ' -f1)"
$OBJDUMP -f "$OUT/WINMX.DLL" | grep -E 'file format|architecture'
echo "imports:   $($OBJDUMP -p "$OUT/WINMX.DLL" | sed -n 's/^\tDLL Name: //p' | tr '\n' ' ')"
EXPORTS="$($OBJDUMP -p "$OUT/WINMX.DLL" | sed -n '/\[Ordinal\/Name Pointer\] Table/,/^$/p')"
echo "exports:   $(echo "$EXPORTS" | grep -cE '^\s*\[ *[0-9]+\] ') names"
missing=0
for f in mciSendCommandA mciSendStringA mciGetErrorStringA; do
    if echo "$EXPORTS" | grep -qE "^[[:space:]]*\[ *[0-9]+\].*[[:space:]]$f\$"; then echo "  exported: $f"; else echo "  MISSING:  $f"; missing=1; fi
done
exit $missing
