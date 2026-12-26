#!/usr/bin/env bash
# winmx-test.sh - test WINMX.DLL, the 32-bit CD-audio stand-in (vendor/ogg-winmm, built by
# tools/build-ogg-winmm.sh), under Wine with NO game present: the game's "cdaudio" MCI calls must
# be answered from Ogg files in the folder the DLL's settings file names.
#
# Usage: tools/winmx-test.sh
#   Builds the DLL with tools/build-ogg-winmm.sh (target/ogg-winmm/, as an ordinary build does;
#   set WINMX_DLL to test an already built DLL instead, with its WINMX.ini beside it), builds the
#   probe tools/winmx-probe.c with the vendored libogg / libvorbis compiled in, makes a throwaway
#   Wine prefix under ${TMPDIR:-/tmp}, and runs the probe there.
#
# What it sets up, all generated at run time (no sound file is committed):
#   app/WINMX.DLL, app/WINMX.ini, app/winmx-probe.exe
#   app/Music/Track02.ogg  2 s, 440 Hz      the first track (there is no Track01.ogg)
#   app/Music/Track03.ogg  1 s, 660 Hz      the last track
#   app/Music/Track05.ogg  1 s, 880 Hz      after a gap, so the DLL must ignore it
# Wine's sound goes to ALSA's file plugin (a .asoundrc in a HOME of the test's own, as in
# tools/music-test.sh), which writes whatever is played to a raw file; no sound card is needed.
#
# Checks (each prints ok or FAIL; the probe's own checks are listed in tools/winmx-probe.c):
#   1. the exports are there and calls it does not emulate are forwarded to the system winmm.dll;
#   2. "cdaudio" opens as the emulated device; the track count, each track's length and start,
#      the disc length and the track types match the generated files; the same answers come
#      through command strings; the aux volume reads back;
#   3. play returns success, the mode is playing and the current track moves on; stop returns
#      success and the mode is stopped;
#   4. what was played reached the sound device and is not silence;
#   5. the DLL reads its folder from its own .ini: with CDDAPath = Tunes and the tracks moved
#      there, the same track list is found.
#
# Exit: 0 pass; 1 a check failed; 2 bad set-up (a build failed); 77 SKIP, when wine or
# i686-w64-mingw32-gcc is missing (the message names what). Removes its prefix and files on
# every exit, and stops only the Wine of its own prefix.
#
# Needs: wine (with 32-bit support), i686-w64-mingw32-gcc and the rest of mingw-w64 (for the
# build), python3, sha256sum. Linux only: it drives Wine.

set -euo pipefail

CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
V="$CRATE/vendor"

for tool in wine wineserver i686-w64-mingw32-gcc python3; do
    command -v "$tool" >/dev/null 2>&1 || { echo "SKIP: $tool is not installed"; exit 77; }
done

work=$(mktemp -d "${TMPDIR:-/tmp}/winmx-test.XXXXXX")
export WINEPREFIX="$work/prefix" WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml="
# cleanup: stop this prefix's Wine (and only it), then remove everything the test made.
# shellcheck disable=SC2317  # called by the EXIT trap, which shellcheck does not follow
cleanup() {
    wineserver -k >/dev/null 2>&1 || true
    wineserver -w >/dev/null 2>&1 || true
    rm -rf "$work"
}
trap cleanup EXIT

fail=0
ok()  { echo "   ok   $1"; }
bad() { echo "   FAIL $1"; fail=1; }

echo "== 0. set-up"
if [ -n "${WINMX_DLL:-}" ]; then
    DLL=$WINMX_DLL
else
    bash "$CRATE/tools/build-ogg-winmm.sh" > "$work/build.log" 2>&1 \
        || { cat "$work/build.log"; echo "the DLL did not build"; exit 2; }
    DLL="$CRATE/target/ogg-winmm/WINMX.DLL"
    echo "built $(grep '^SHA-256:' "$work/build.log")"
fi
INI="$(dirname "$DLL")/WINMX.ini"
if [ ! -f "$DLL" ] || [ ! -f "$INI" ]; then echo "no $DLL with its WINMX.ini beside it"; exit 2; fi

# The probe, with the vendored Xiph sources compiled in for its tone encoder (the same source
# list as tools/build-ogg-winmm.sh; -w as there, the vendored code is not ours to change).
mkdir -p "$work/obj" "$work/app/Music"
INC=(-I"$V/libogg/include" -I"$V/libvorbis/include" -I"$V/libvorbis/lib")
srcs=("$V/libogg/src/bitwise.c" "$V/libogg/src/framing.c")
for s in mdct smallft block envelope window lsp lpc analysis synthesis psy info floor1 floor0 \
         res0 mapping0 registry codebook sharedbook lookup bitrate vorbisenc; do
    srcs+=("$V/libvorbis/lib/$s.c")
done
(cd "$work/obj" && i686-w64-mingw32-gcc -O2 -w "${INC[@]}" -c "${srcs[@]}") \
    || { echo "the vendored libogg / libvorbis did not compile"; exit 2; }
i686-w64-mingw32-gcc -O2 -std=gnu99 -Wall -Wextra -Werror "${INC[@]}" -o "$work/app/winmx-probe.exe" \
    "$CRATE/tools/winmx-probe.c" "$work"/obj/*.o -lm \
    || { echo "the probe did not build"; exit 2; }
cp "$DLL" "$work/app/WINMX.DLL"
cp "$INI" "$work/app/WINMX.ini"

# A HOME of the test's own whose ALSA default device is a file (as tools/music-test.sh does).
RAW="$work/sound.raw"
mkdir -p "$work/user"
printf 'pcm.!default { type file slave.pcm "null" file "%s" format "raw" }\n' "$RAW" > "$work/user/.asoundrc"
export HOME="$work/user"
timeout 300 wineboot -i >/dev/null 2>&1 || { echo "wineboot could not make the prefix"; exit 2; }
# Wine picks its sound driver itself; name ALSA so the file device above is used.
wine reg add 'HKCU\Software\Wine\Drivers' /v Audio /d alsa /f >/dev/null 2>&1
APP="$work/app"
# win PATH: the Windows form of a Linux path inside the prefix's Z: drive.
win() { echo "Z:${1//\//\\}"; }

for spec in "02 2 440" "03 1 660" "05 1 880"; do
    read -r n secs hz <<< "$spec"
    timeout 120 wine "$APP/winmx-probe.exe" tone "$(win "$APP/Music/Track$n.ogg")" "$secs" "$hz" \
        || { echo "could not write Track$n.ogg"; exit 2; }
done
ls "$APP"/Music/Track0{2,3,5}.ogg >/dev/null || { echo "the tracks were not written"; exit 2; }
ok "generated Track02.ogg, Track03.ogg and Track05.ogg (no Track01 or Track04)"

echo "== 1-3. the DLL's answers (tracks 2 and 3 of 2000 and 1000 ms; 5 is after a gap)"
rc=0
# A probe that hangs is stopped after 120 s; one that ends early lacks its last line.
timeout 120 wine "$APP/winmx-probe.exe" test "$(win "$APP/WINMX.DLL")" 2,3,2000,1000 > "$work/probe.out" 2>&1 || rc=$?
cat "$work/probe.out"
if [ "$rc" -ne 0 ] || ! grep -q '^probe: 0 checks failed' "$work/probe.out"; then
    bad "the probe found a fault or did not finish (exit $rc)"
fi

echo "== 4. the sound reached the device"
size=$(stat -c %s "$RAW" 2>/dev/null || echo 0)
# Silence is all zero bytes; count in python (a grep -q pipe ends early under pipefail).
if [ "$size" -gt 44100 ] && python3 -I -c 'import sys; sys.exit(0 if open(sys.argv[1], "rb").read().strip(b"\0") else 1)' "$RAW"; then
    ok "$size bytes of sound, not silence"
else
    bad "no sound reached the device ($size bytes)"
fi

echo "== 5. the folder comes from the DLL's own settings file"
mv "$APP/Music" "$APP/Tunes"
sed -i 's/^CDDAPath = Music/CDDAPath = Tunes/' "$APP/WINMX.ini"
grep -q '^CDDAPath = Tunes' "$APP/WINMX.ini" || { echo "WINMX.ini has no CDDAPath = Music line to change"; exit 2; }
out=$(timeout 120 wine "$APP/winmx-probe.exe" test "$(win "$APP/WINMX.DLL")" 2,3,2000,1000 2>&1) || true
if printf '%s\n' "$out" | grep -q 'ok   number of tracks 3,'; then
    ok "with CDDAPath = Tunes the tracks are found in Tunes"
else
    bad "with CDDAPath = Tunes: $(printf '%s\n' "$out" | grep 'number of tracks' || echo 'no answer')"
fi

[ $fail -eq 0 ] && echo "winmx-test: pass" || echo "winmx-test: FAILED"
exit $fail
