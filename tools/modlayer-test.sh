#!/usr/bin/env bash
# modlayer-test.sh - the mod layer in the real game under Wine, with no person at
# the keyboard: the game built with the loader starts, behaves like the game without it while no
# mod is installed, a test mod does what it says, and every refusal of the loader leaves the game
# as it was.
#
# Usage: DISPLAY=:132 WINEPREFIX=<a prefix of its own> tools/modlayer-test.sh <tag> <install dir> [full|short]
#   <tag>          a short name for the edition, used in screenshot names (gog, s11, d100)
#   <install dir>  a Revival install folder whose game\ was built WITH the loader and with the
#                  intro off (tests/install_pure.rs, real_modlayer_rebuild, MODLAYER_NO_INTRO=1),
#                  and beside it <install dir>-plain.exe, the same program without the loader
#   full           every check (the default; on 1.00, which has no ad, checks 1, 2, 3, 5 and 13); short: checks 1, 2, 3 and 5 only
#   revival        the install dir was built by a build of Revival with
#                  direct_exit embedded (tools/build-modlayer.sh --embed --embed-mod direct_exit),
#                  so Revival itself put the mod in mods\ and listed it in the record: checks 1 and
#                  3 only, and check 3 does not install the mod (it is already there)
# Needs: target/modlayer/test-mods/*.dll (tools/build-modlayer.sh; not in revival mode), a virtual screen with a window
# manager on $DISPLAY, wine, xdotool, ImageMagick, Python with Pillow, sha256sum.
#
# Checks (each starts the game afresh and ends it; "the ad" is the CyberStorm 2 picture versions
# 1.1 show when you leave the title screen, which version 1.00 does not have):
#   1 plain       the program without the loader: the title screen, and what Esc does there
#   2 nomods      with the loader and no mods: the same title screen and the same Esc; the log
#                 says the game was recognised and no mods are installed; no settings file is made
#   3 direct      direct_exit installed: on 1.1, Esc ends the game at once and the settings file is
#                 made; on 1.00 the mod is left off with a line in the log, and no message
#   4 off         direct_exit switched off in the settings file: not loaded; Esc as in check 1
#   5 hook        probe_hook installed: a hook of a game routine runs (1.1); left off on 1.00
#   6 halfway     probe_bad: its second change fails, a message says so, and its first change was
#                 put back (Esc as in check 1)
#   7 oldmod      probe_old, a mod built for the first published lists: refused with a message
#   8 otherhash   the record holds another hash for the game program: no mod is loaded, a message
#   9 swapped     the record holds another hash for the mod's DLL: that mod is not loaded, a message
#  10 norecord    no record at all: no mod is loaded, a message
#  11 stale       probe_stale: its second patch names a wrong old value, so the mod is refused
#                 before anything is written (no change made, none put back): a message, the ad
#  12 wrongstart  probe_wrongstart: its hook names first bytes the routine does not have, so the
#                 mod is refused before anything is written: a message, the ad
#  13 unknown     the program's start-up routine begins with other bytes that do the same thing
#                 (mov ebp, esp written as 8B EC), and the record holds that program's hash: the
#                 loader does not take over, so direct_exit is not applied, with no message
# Every check that leaves a mods.log also checks that the log names no folder of the computer,
# and checks 6 to 12 that the message's text (logged as PROBLEM) is plain words: no address, no
# error code, no path. Check 2 also checks that each start begins the log again.
# (Checks 11 to 13 were added by the test review of 2026-12-18, docs/modlayer-tests.md.)
# Screenshots go to $SHOTS (default $REVIVAL_RUN_DIR/modlayer-shots, see tools/game-dir.sh) as modlayer-<tag>-<check>-<name>.png.
# Exit: 0 every check passed; 1 a check failed; 2 bad set-up.
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TAG=${1:?usage: modlayer-test.sh <tag> <install dir> [full|short]}
INST=$(cd "${2:?usage: modlayer-test.sh <tag> <install dir> [full|short]}" && pwd)
MODE=${3:-full}
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:132}"
: "${WINEPREFIX:?set WINEPREFIX to a Wine prefix used by this test only}"
export WINEPREFIX WINEDEBUG=${WINEDEBUG:--all}
# shellcheck source=tools/game-dir.sh
source "$(dirname "${BASH_SOURCE[0]}")/game-dir.sh"   # for revival_run_dir only
revival_run_dir
SHOTS=${SHOTS:-$REVIVAL_RUN_DIR/modlayer-shots}
MODS_BUILT="$CRATE/target/modlayer/test-mods"
G="$INST/game"; PLAIN="$INST-plain.exe"
EXE=$(find "$G" -maxdepth 1 -iname CSTORM.exe | head -1)
[ -n "$EXE" ] && [ -f "$G/injector.dll" ] && [ -f "$G/mods/revival.txt" ] || { echo "$G is not a game folder built with the loader"; exit 2; }
[ -f "$PLAIN" ] || { echo "no $PLAIN (the same program without the loader)"; exit 2; }
case "$MODE" in full|short|revival) ;; *) echo "unknown mode $MODE (full, short or revival)"; exit 2 ;; esac
if [ "$MODE" = revival ]; then
  # Revival installed direct_exit: its DLL is in mods\ and the record names it with that DLL's hash.
  [ -f "$G/mods/direct_exit.dll" ] && grep -q -F "mod = direct_exit $(sha256sum "$G/mods/direct_exit.dll" | cut -d' ' -f1)" "$G/mods/revival.txt" \
    || { echo "$G was not built by a Revival with direct_exit embedded (no mods\\direct_exit.dll named with its hash in the record)"; exit 2; }
else
  for m in direct_exit probe_hook probe_bad probe_old probe_stale probe_wrongstart; do [ -f "$MODS_BUILT/$m.dll" ] || { echo "no $MODS_BUILT/$m.dll: run tools/build-modlayer.sh"; exit 2; }; done
fi
mkdir -p "$SHOTS"
work=$(mktemp -d)
cp "$EXE" "$work/with-loader.exe"; cp "$G/mods/revival.txt" "$work/revival.txt"
# The mods Revival installed (revival mode), put back at every reset.
mkdir -p "$work/installed"; [ "$MODE" = revival ] && cp "$G"/mods/*.dll "$work/installed/"
fail=0
ok()   { echo "   ok   $1"; }
bad()  { echo "   FAIL $1"; fail=1; }
note() { echo "   note $1"; }
# pause N: wait N seconds (bash's sleep can return at once on some Linux hosts).
pause() { python3 -I -c "import time; time.sleep($1)"; }
sha() { sha256sum "$1" | cut -d' ' -f1; }
S() { echo "$SHOTS/modlayer-$TAG-$CHECK-$1.png"; }
shot() { import -window root "$(S "$1")" 2>/dev/null || true; }
has() { xdotool search --name "^$1\$" >/dev/null 2>&1; }
# game_pid: the game's process in THIS prefix (its environment names our WINEPREFIX).
game_pid() {
  local p
  for p in $(pgrep -f -i 'cstorm\.exe' || true); do
    { tr '\0' '\n' < "/proc/$p/environ"; } 2>/dev/null | grep -qxF "WINEPREFIX=$WINEPREFIX" && { echo "$p"; return; }
  done
}
gone() { [ -z "$(game_pid)" ]; }
stop() { wineserver -k 2>/dev/null || true; pause 2; wineserver -w 2>/dev/null || true; }
# reset: the game folder as Revival built it, with no mod, no settings, no log.
reset() {
  cp "$work/with-loader.exe" "$EXE"; cp "$work/revival.txt" "$G/mods/revival.txt"
  rm -f "$G"/mods/*.dll "$G/mods/probe-hook.txt" "$G/settings.toml" "$G/mods.log"
  cp "$work"/installed/*.dll "$G/mods/" 2>/dev/null || true
}
cleanup() { stop; reset; rm -rf "$work"; }
trap cleanup EXIT
# install_mod NAME [HASH]: put the test mod in mods\ and list it in the record, as Revival will.
install_mod() {
  cp "$MODS_BUILT/$1.dll" "$G/mods/$1.dll"
  printf 'mod = %s %s\r\n' "$1" "${2:-$(sha "$G/mods/$1.dll")}" >> "$G/mods/revival.txt"
}
# start: start the game; sets GWIN (empty when no game window came) and MSG (the text of a "Mods"
#   message, shot and closed, when one came up first).
start() {
  ( cd "$G" && exec wine "$(basename "$EXE")" >"$work/wine.txt" 2>&1 ) &
  GWIN=""; MSG=0
  for _ in $(seq 60); do
    if has Mods; then
      MSG=1; pause 1; shot message
      xdotool search --name '^Mods$' | tail -1 | xargs -r -I{} xdotool windowactivate --sync {} key Return 2>/dev/null || true
      pause 1
    fi
    GWIN=$(xdotool search --onlyvisible --name '^CyberStorm' 2>/dev/null | head -1 || true)
    [ -n "$GWIN" ] && break
    pause 1
  done
  [ -n "$GWIN" ] && pause 12 || true
}
focus() { [ -n "${GWIN:-}" ] && xdotool windowactivate --sync "$GWIN" 2>/dev/null || true; pause 0.5; }
# leave: press Esc on the title screen. Sets LEFT to "at-once" when the game ended within 6 s, or
#   to "ad" when it was still up (shot as NAME), in which case a key then ends it.
leave() {
  focus; xdotool key Escape; pause 6
  if gone; then LEFT=at-once; return; fi
  LEFT=ad; shot "$1"; focus; xdotool key Return
  for _ in $(seq 15); do gone && return; pause 1; done
  LEFT=stuck
}
logged() { grep -q -F "$1" "$G/mods.log" 2>/dev/null; }
log_shows() { logged "$1" && ok "the log says: $1" || { bad "the log does not say: $1"; sed 's/^/        | /' "$G/mods.log" 2>/dev/null || echo "        (no mods.log)"; }; }
# same_picture A B [left]: the two screenshots differ in under 0.5 % of their pixels; with "left",
#   only their left half is compared (the title screen shows a different unit, picked at random,
#   on its right half at every start).
same_picture() {
  python3 -I - "$1" "$2" "${3:-all}" <<'PY'
import sys
from PIL import Image, ImageChops
a, b = (Image.open(p).convert("RGB") for p in sys.argv[1:3])
if a.size != b.size: sys.exit(1)
if sys.argv[3] == "left":
    box = (0, 0, a.size[0] // 2, a.size[1]); a, b = a.crop(box), b.crop(box)
d = ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v > 24 else 0)
n = sum(1 for v in d.getdata() if v)
print(f"{100.0 * n / (a.size[0] * a.size[1]):.3f}")
sys.exit(0 if n * 200 < a.size[0] * a.size[1] else 1)
PY
}
# log_private: the log names no folder of the computer (a drive, a user or home folder). The
#   brackets keep the literal user-folder root out of this file (the release's privacy scan).
log_private() {
  [ -f "$G/mods.log" ] || return 0
  if grep -q -i -E '[a-z]:\\|\\users\\|\\hom[e]\\|/hom[e]/' "$G/mods.log"; then
    bad "mods.log names a folder of the computer:"; grep -i -E '[a-z]:\\|\\users\\|\\hom[e]\\|/hom[e]/' "$G/mods.log" | sed 's/^/        | /'
  else ok "mods.log names no folder of the computer"; fi
}
# problem_plain: the message the player saw (the loader logs its text as PROBLEM: ...) is plain
#   words: no address (0x...), no error code, no path; and it ends by saying where the reason is
#   or what to do. The same search is run on the log's technical line, which must find an address
#   there, so the search is shown to work (its negative control).
problem_plain() {
  local p; p=$(grep '^PROBLEM: ' "$G/mods.log" 2>/dev/null | tr -d '\r' || true)
  [ -n "$p" ] || { bad "no PROBLEM line in mods.log"; return; }
  if echo "$p" | grep -q -i -E '0x[0-9a-f]|os error|error [0-9]|[a-z]:\\|\.dll'; then bad "the message is not plain words: $p"
  else ok "the message is plain words: ${p#PROBLEM: }"; fi
  echo "$p" | grep -q -E 'The reason is in the file mods.log, next to the game\.|Open MissionForce: CyberStorm Revival and save its Settings' \
    && ok "the message says where the reason is, or what to do" || bad "the message does not say where the reason is or what to do"
}
run() { echo "== $TAG $1: $2"; [ -n "${CHECK:-}" ] && log_private; CHECK=$1; stop; reset; }
EDITION=$(sed -n 's/^edition = //p' "$work/revival.txt" | tr -d '\r')
[ "$EDITION" = "1.00a-en" ] && HAS_AD=0 || HAS_AD=1
echo "== $TAG: $EDITION, $(basename "$EXE") $(sha "$EXE" | cut -c1-12), loader $(sha "$G/injector.dll" | cut -c1-12)"
grep -q -F "game_sha256 = $(sha "$EXE")" "$work/revival.txt" && ok "the record holds this game program's hash" || { bad "the record does not hold this program's hash"; exit 1; }
[ "$MODE" = revival ] && ok "Revival installed direct_exit: mods\\direct_exit.dll is there and the record names it with its hash ($(sha "$G/mods/direct_exit.dll" | cut -c1-12))"

run 1-plain "the program without the loader"
cp "$PLAIN" "$EXE"; start
[ -n "$GWIN" ] && ok "the game started" || bad "no game window"
[ "$MSG" = 0 ] && ok "no message" || bad "a Mods message came up"
shot title; leave ad; STOCK_LEFT=$LEFT
[ ! -e "$G/mods.log" ] && ok "no log: the loader was not loaded" || bad "a mods.log appeared without the loader"
if [ "$HAS_AD" = 1 ]; then [ "$STOCK_LEFT" = ad ] && ok "Esc shows the ad, then a key ends the game" || bad "Esc: $STOCK_LEFT (expected the ad)"
else [ "$STOCK_LEFT" = at-once ] && ok "Esc ends the game at once (1.00 has no ad)" || bad "Esc: $STOCK_LEFT (expected at once)"; fi
PLAIN_TITLE=$(S title); PLAIN_AD=$(S ad)

if [ "$MODE" != revival ]; then
run 2-nomods "the loader, no mods"
printf 'a line from an earlier start\r\n' > "$G/mods.log"
start
[ -n "$GWIN" ] && ok "the game started" || bad "no game window"
[ "$MSG" = 0 ] && ok "no message" || bad "a Mods message came up"
shot title
if p=$(same_picture "$PLAIN_TITLE" "$(S title)" left); then ok "the title screen is the same picture as without the loader, on its left half ($p % of pixels differ)"; else bad "the title screen differs from the one without the loader (${p:-?} %)"; fi
leave ad
[ "$LEFT" = "$STOCK_LEFT" ] && ok "Esc does what it does without the loader ($LEFT)" || bad "Esc: $LEFT, without the loader: $STOCK_LEFT"
if [ "$LEFT" = ad ]; then if p=$(same_picture "$PLAIN_AD" "$(S ad)"); then ok "the ad is the same picture ($p %)"; else bad "the ad differs (${p:-?} %)"; fi; fi
log_shows "the game's start-up routine is at"
log_shows "The game program is the one Revival built"
log_shows "No mods are installed."
! logged "a line from an earlier start" && ok "the log was begun again at this start" || bad "the log still holds a line from an earlier start"
[ ! -e "$G/settings.toml" ] && ok "no settings file was made" || bad "a settings.toml was made with no mods"
echo "   log:"; sed 's/^/        | /' "$G/mods.log" 2>/dev/null || true
fi

if [ "$MODE" = revival ]; then
  run 3-revival "direct_exit, installed by Revival"
  [ -f "$G/mods/direct_exit.dll" ] || bad "the mod Revival installed is not in mods"
else
  run 3-direct "direct_exit installed"
  install_mod direct_exit
fi
start
[ -n "$GWIN" ] && ok "the game started" || bad "no game window"
[ "$MSG" = 0 ] && ok "no message" || bad "a Mods message came up"
shot title; leave ad
if [ "$HAS_AD" = 1 ]; then
  [ "$LEFT" = at-once ] && ok "Esc ends the game at once: the mod works" || bad "Esc: $LEFT (expected at once)"
  log_shows "direct_exit: on (1 patches, 0 hooks)."
  grep -q '^\[direct_exit\]' "$G/settings.toml" 2>/dev/null && grep -q '^enabled = true' "$G/settings.toml" && grep -q '^# Exit Game closes the game at once' "$G/settings.toml" \
    && ok "settings.toml was made, with the mod's section and its line for players" || bad "settings.toml is not as expected"
  echo "   settings.toml:"; sed 's/^/        | /' "$G/settings.toml" 2>/dev/null || true
  cp "$G/settings.toml" "$work/settings.toml" 2>/dev/null || true
else
  [ "$LEFT" = at-once ] && ok "Esc ends the game at once, as without the mod" || bad "Esc: $LEFT"
  log_shows "direct_exit: it has nothing for this edition of the game (disc_1_00), so it is left off."
fi
[ "$MODE" = revival ] && { echo "   log:"; sed 's/^/        | /' "$G/mods.log" 2>/dev/null || true; }

if [ "$MODE" = full ] && [ "$HAS_AD" = 1 ]; then
  run 4-off "direct_exit switched off in settings.toml"
  install_mod direct_exit; sed 's/^enabled = true/enabled = false/' "$work/settings.toml" > "$G/settings.toml"
  before=$(sha "$G/settings.toml"); start
  [ "$MSG" = 0 ] && ok "no message" || bad "a Mods message came up"
  leave ad
  [ "$LEFT" = ad ] && ok "Esc shows the ad: the mod is off" || bad "Esc: $LEFT (expected the ad)"
  log_shows "direct_exit: off in settings.toml, not loaded."
  [ "$(sha "$G/settings.toml")" = "$before" ] && ok "the player's settings file was not rewritten" || bad "settings.toml changed"
fi

if [ "$MODE" != revival ]; then
run 5-hook "probe_hook installed (a hook of a game routine)"
install_mod probe_hook; start
[ -n "$GWIN" ] && ok "the game started" || bad "no game window"
[ "$MSG" = 0 ] && ok "no message" || bad "a Mods message came up"
focus; for x in 300 500 700 900; do xdotool mousemove $x 400; pause 0.3; done; pause 2
if [ "$HAS_AD" = 1 ]; then
  log_shows "probe_hook: on (0 patches, 1 hooks)."
  [ -s "$G/mods/probe-hook.txt" ] && ok "the hooked routine ran the mod's code (mods\\probe-hook.txt was written)" || bad "the hook did not run: no mods\\probe-hook.txt"
else
  log_shows "probe_hook: it has nothing for this edition of the game (disc_1_00), so it is left off."
  [ ! -e "$G/mods/probe-hook.txt" ] && ok "nothing was hooked" || bad "the hook ran on an edition it has no address for"
fi
shot title; leave ad
[ "$LEFT" = "$STOCK_LEFT" ] && ok "the game still works: Esc as without mods ($LEFT)" || bad "Esc: $LEFT"
fi

if [ "$MODE" = full ] && [ "$HAS_AD" = 1 ]; then
  run 6-halfway "probe_bad: the second change fails, the first is put back"
  install_mod probe_bad; start
  [ "$MSG" = 1 ] && ok "a message came up" || bad "no message"
  [ -n "$GWIN" ] && ok "the game started all the same" || bad "no game window"
  log_shows "A change failed after 1 were made; 1 were put back."
  log_shows "probe_bad: NOT switched on: could not hook 0x48beac"
  problem_plain
  grep -q -E '^probe_bad: NOT switched on: .*0x[0-9a-f]' "$G/mods.log" && ok "(control: the same search finds the address on the log's technical line)" || bad "the address search finds nothing on the technical line"
  leave ad
  [ "$LEFT" = ad ] && ok "Esc shows the ad: the first change was put back" || bad "Esc: $LEFT (expected the ad)"

  run 7-oldmod "probe_old: built for the first published lists"
  install_mod probe_old; start
  [ "$MSG" = 1 ] && ok "a message came up" || bad "no message"
  [ -n "$GWIN" ] && ok "the game started all the same" || bad "no game window"
  log_shows "probe_old: NOT switched on: it was not built for mod loader 2"
  problem_plain
  leave ad; [ "$LEFT" = ad ] && ok "Esc as without mods" || bad "Esc: $LEFT"

  run 8-otherhash "the record holds another hash for the game program"
  install_mod direct_exit
  h=$(sha "$EXE"); other=$(echo "$h" | tr '0123456789abcdef' '123456789abcdef0')
  sed -i "s/$h/$other/" "$G/mods/revival.txt"; start
  [ "$MSG" = 1 ] && ok "a message came up" || bad "no message"
  [ -n "$GWIN" ] && ok "the game started all the same" || bad "no game window"
  log_shows "This game program is not the one Revival built."
  ! logged "direct_exit" && ok "the mod was not touched" || bad "the log mentions the mod"
  problem_plain
  leave ad; [ "$LEFT" = ad ] && ok "Esc shows the ad: no mod was applied" || bad "Esc: $LEFT"

  run 9-swapped "the record holds another hash for the mod's DLL"
  install_mod direct_exit "$(sha "$MODS_BUILT/probe_hook.dll")"; start
  [ "$MSG" = 1 ] && ok "a message came up" || bad "no message"
  log_shows "direct_exit: NOT switched on: mods\\direct_exit.dll is not the file Revival installed"
  problem_plain
  leave ad; [ "$LEFT" = ad ] && ok "Esc shows the ad: the mod was not loaded" || bad "Esc: $LEFT"

  run 10-norecord "no record at all"
  cp "$MODS_BUILT/direct_exit.dll" "$G/mods/"; rm -f "$G/mods/revival.txt"; start
  [ "$MSG" = 1 ] && ok "a message came up" || bad "no message"
  [ -n "$GWIN" ] && ok "the game started all the same" || bad "no game window"
  log_shows "Revival's record of this game can't be read"
  problem_plain
  leave ad; [ "$LEFT" = ad ] && ok "Esc shows the ad: no mod was applied" || bad "Esc: $LEFT"

  run 11-stale "probe_stale: a wrong old value, so nothing is written"
  install_mod probe_stale; start
  [ "$MSG" = 1 ] && ok "a message came up" || bad "no message"
  [ -n "$GWIN" ] && ok "the game started all the same" || bad "no game window"
  log_shows "probe_stale: NOT switched on: could not patch 0x405300: expected 0x12345678 there but found"
  ! logged "A change failed" && ok "no change was made, so none was put back" || bad "a change was made before the check"
  problem_plain
  leave ad; [ "$LEFT" = ad ] && ok "Esc shows the ad: the first row was never written" || bad "Esc: $LEFT (expected the ad)"

  run 12-wrongstart "probe_wrongstart: a hook whose first bytes are not the routine's"
  install_mod probe_wrongstart; start
  [ "$MSG" = 1 ] && ok "a message came up" || bad "no message"
  [ -n "$GWIN" ] && ok "the game started all the same" || bad "no game window"
  log_shows "probe_wrongstart: NOT switched on: could not hook 0x47d900: expected it to start with 5589e583ec08 but found 538b5c24088b"
  ! logged "A change failed" && ok "no change was made, so none was put back" || bad "a change was made before the check"
  problem_plain
  leave ad; [ "$LEFT" = ad ] && ok "Esc shows the ad: its patch was never written" || bad "Esc: $LEFT (expected the ad)"
fi

if [ "$MODE" = full ]; then
  run 13-unknown "a start-up routine with other first bytes: the loader does not take over"
  install_mod direct_exit
  # mov ebp, esp has two encodings (89 E5 and 8B EC) that do the same: the game runs as before,
  # but its first bytes are no longer the known ones. Found through the entry point's jump.
  python3 -I - "$EXE" <<'PY' || bad "could not rewrite the start-up routine"
import struct, sys
p = sys.argv[1]; b = bytearray(open(p, "rb").read())
pe = struct.unpack_from("<I", b, 0x3C)[0]; opt = pe + 24
base = struct.unpack_from("<I", b, opt + 28)[0]; entry = struct.unpack_from("<I", b, opt + 16)[0]
nsec = struct.unpack_from("<H", b, pe + 6)[0]; sec = opt + struct.unpack_from("<H", b, pe + 20)[0]
def off(rva):
    for k in range(nsec):
        s = sec + 40 * k; va, raw = struct.unpack_from("<I", b, s + 12)[0], struct.unpack_from("<I", b, s + 20)[0]
        size = max(struct.unpack_from("<I", b, s + 8)[0], struct.unpack_from("<I", b, s + 16)[0])
        if va <= rva < va + size: return raw + rva - va
    sys.exit("no section holds %#x" % rva)
e = off(entry); assert b[e] == 0xC7 and b[e + 10] == 0xE9, "the entry point is not the known shape"
start = entry + 15 + struct.unpack_from("<i", b, e + 11)[0]; s = off(start)
assert bytes(b[s:s + 12]) == bytes.fromhex("535589e583ec08b801000000"), "not the known start-up routine"
b[s + 2:s + 4] = b"\x8b\xec"; open(p, "wb").write(b)
print("   note the start-up routine at %#x now begins %s" % (base + start, b[s:s + 12].hex()))
PY
  h=$(sha "$EXE"); sed -i "s/^game_sha256 = .*/game_sha256 = $h\r/" "$G/mods/revival.txt"
  grep -q -F "game_sha256 = $h" "$G/mods/revival.txt" && ok "the record holds the rewritten program's hash, so only the start-up check can refuse it" || bad "the record was not updated"
  start
  [ -n "$GWIN" ] && ok "the game started" || bad "no game window"
  [ "$MSG" = 0 ] && ok "no message (the loader says so in its log only)" || bad "a Mods message came up"
  log_shows "the mods are off, because this is not a game program of a known edition"
  ! logged "Revival built" && ok "the record was never read" || bad "the loader went on to the record"
  leave ad
  [ "$LEFT" = "$STOCK_LEFT" ] && ok "Esc does what it does without the loader ($LEFT): direct_exit was not applied" || bad "Esc: $LEFT (expected $STOCK_LEFT)"
fi
log_private

[ $fail -eq 0 ] && echo "modlayer-test $TAG: pass" || echo "modlayer-test $TAG: FAILED"
exit $fail
