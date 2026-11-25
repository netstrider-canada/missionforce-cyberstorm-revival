#!/usr/bin/env bash
# settings-test.sh - prove Settings end to end under Wine, with no person at the keyboard: a
# change is saved to launcher.toml, the game folder is rebuilt with it, Cancel changes nothing,
# and Play then starts the real game from the rebuilt folder.
#
# Usage: DISPLAY=:96 tools/settings-test.sh
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF
#   (`tools/wine-lane.sh desktop off`), a virtual screen with a window manager on $DISPLAY (Xvfb
#   plus openbox), xdotool, ImageMagick's import, and a built launcher. Refuses to run over an
#   existing Revival install, its data folder or C:\Games in the prefix.
# Checks (each prints ok or FAIL):
#   1. Install from the disc finishes.
#   2. Settings: change Zoom, Bigger battlefield, the opening movie and Animate water and lights,
#      then Save: the window closes, the log says the folder was rebuilt, launcher.toml holds all
#      four new values, and the game folder changed with them (CSTORM.SET bytes 0x00 and 0x18,
#      and the game program, which carries the zoom and the water patch).
#   3. Settings again, change Zoom, Cancel: launcher.toml and the game folder are unchanged.
#   4. Play starts the real game: the log says so, and the game's own window is up and still
#      running after 15 seconds. A screenshot is kept as $SHOTS/settings-test-game.png (default
#      /tmp/revival-settings-test) for a person to look at.
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export WINEPREFIX=${WINEPREFIX:-$HOME/games/cyberstorm/wineprefix} WINEDEBUG=${WINEDEBUG:--all}
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
EXE="$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe"
C="$WINEPREFIX/drive_c"; U="$C/users/$USER"; DATA="$U/AppData/Local/CyberStormRevival"
G="$C/Games/CyberStorm"; TOML="$G/launcher.toml"
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"; INSTALL="Install CyberStorm"; SETTINGS="Game settings"
SHOTS=${SHOTS:-${TMPDIR:-/tmp}/revival-settings-test}
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
fail=0
ok()  { echo "   ok   $1"; }
bad() { echo "   FAIL $1"; fail=1; }
# pause N: wait N seconds (bash's sleep can return at once on some Linux hosts).
pause() { python3 -c "import time; time.sleep($1)"; }
# Wait up to $1 seconds for the command in $2.. to succeed.
wait_for() {
  local secs=$1; shift
  for _ in $(seq "$secs"); do "$@" >/dev/null 2>&1 && return 0; pause 1; done
  return 1
}
has() { xdotool search --name "^$1\$" >/dev/null 2>&1; }
# Focus the window titled exactly $1 (waiting up to 60 s for it), then press keys $2...
keys() {
  local title=$1; shift
  wait_for 60 has "$title" || { echo "no window titled $title"; return 1; }
  xdotool search --name "^$title\$" | tail -1 | xargs -I{} xdotool windowactivate --sync {} 2>/dev/null || true
  pause 0.5
  [ $# -eq 0 ] || xdotool key --delay 250 "$@"
  pause 1
}
log() { cat "$DATA"/logs/*.log 2>/dev/null; }
mark() { M=$(log | wc -l); }
since() { log | tail -n +"$((M + 1))"; }
stop() { wineserver -k 2>/dev/null || true; pause 1; }
# The settings the test changes, one per line as name=value (python: no grep pipes under pipefail).
values() {
  python3 -I -c 'import sys, tomllib; t = tomllib.load(open(sys.argv[1], "rb"))
for k in ("scale", "extra_terrain", "play_intro", "colour_cycling_fix"): print(f"{k}={t[k]}")' "$TOML"
}
# A fingerprint of the game folder's parts that the settings change.
folder() { sha256sum "$G/game/CSTORM.exe" | cut -c1-64; xxd -s 0 -l 1 -p "$G/game/CSTORM.SET"; xxd -s 24 -l 1 -p "$G/game/CSTORM.SET"; }

echo "== 0. set-up"
[ -f "$EXE" ] || { echo "no launcher at $EXE; build it first"; exit 2; }
[ ! -e "$DATA" ] || { echo "Revival's data folder is already in the prefix; run Uninstall or move it aside first"; exit 2; }
[ ! -e "$C/Games" ] || { echo "C:\\Games already exists in the prefix; remove it first"; exit 2; }
mkdir -p "$SHOTS"
stop
bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
wait_for 60 has "$WELCOME" || { echo "Revival did not start"; exit 2; }
pause 3

echo "== 1. install"
keys "$WELCOME" alt+i; keys "$INSTALL" Return
pause 1; xdotool key ctrl+a; xdotool type --delay 30 'C:\Games\CyberStorm'
pause 1; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i
wait_for 180 test -f "$TOML" && ok "installed" || { bad "the install did not finish"; stop; exit 1; }
pause 3; keys "$INSTALL" Escape
wait_for 20 bash -c "! xdotool search --name '^$INSTALL\$' >/dev/null 2>&1" || true

echo "== 2. change four settings and Save"
v0=$(values); f0=$(folder)
mark
keys "$WELCOME" alt+s
wait_for 20 has "$SETTINGS" || bad "no Settings window"
# Zoom: Alt+Z focuses the list and Up picks the row above (or Down, if it is the first).
keys "$SETTINGS" alt+z Up
keys "$SETTINGS" alt+b alt+o alt+a alt+s
wait_for 120 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1" && ok "Save closed Settings" || bad "Settings is still open after Save"
since | grep -q 'settings saved and the game folder rebuilt' && ok "the log says the game folder was rebuilt" || bad "no 'rebuilt' line in the log"
v1=$(values); f1=$(folder)
for k in scale extra_terrain play_intro colour_cycling_fix; do
  a=$(echo "$v0" | sed -n "s/^$k=//p"); b=$(echo "$v1" | sed -n "s/^$k=//p")
  if [ "$k" = scale ] && [ "$a" = "$b" ]; then
    # Up on the first row moves nothing: try Down instead, once, and Save again.
    keys "$WELCOME" alt+s; keys "$SETTINGS" alt+z Down alt+s
    wait_for 120 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1" || true
    v1=$(values); f1=$(folder); b=$(echo "$v1" | sed -n "s/^$k=//p")
  fi
  [ "$a" != "$b" ] && ok "launcher.toml: $k $a -> $b" || bad "launcher.toml: $k is still $a"
done
[ "$(echo "$f0" | sed -n 1p)" != "$(echo "$f1" | sed -n 1p)" ] && ok "the game program was rebuilt (zoom and water patch)" || bad "the game program is unchanged"
[ "$(echo "$f0" | sed -n 2p)" != "$(echo "$f1" | sed -n 2p)" ] && ok "CSTORM.SET: the opening movie byte changed" || bad "CSTORM.SET: the opening movie byte is unchanged"
[ "$(echo "$f0" | sed -n 3p)" != "$(echo "$f1" | sed -n 3p)" ] && ok "CSTORM.SET: the bigger battlefield byte changed" || bad "CSTORM.SET: the bigger battlefield byte is unchanged"

echo "== 3. Cancel changes nothing"
keys "$WELCOME" alt+s
keys "$SETTINGS" alt+z Up alt+b Escape
wait_for 20 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1" || true
[ "$(values)" = "$v1" ] && ok "launcher.toml unchanged after Cancel" || bad "launcher.toml changed after Cancel"
[ "$(folder)" = "$f1" ] && ok "the game folder unchanged after Cancel" || bad "the game folder changed after Cancel"

echo "== 4. Play starts the real game"
mark
keys "$WELCOME" alt+p
wait_for 30 bash -c "cat '$DATA'/logs/*.log | tail -n +$((M + 1)) | grep -q 'game started'" && ok "the log says the game started" || bad "no 'game started' line"
gpid=""; for _ in $(seq 30); do gpid=$(pgrep -f -i 'CSTORM\.exe' | head -1 || true); [ -n "$gpid" ] && break; pause 1; done
gwin=""; [ -n "$gpid" ] && for _ in $(seq 30); do gwin=$(xdotool search --onlyvisible --pid "$gpid" 2>/dev/null | head -1 || true); [ -n "$gwin" ] && break; pause 1; done
[ -n "$gwin" ] && ok "the game's window is up" || bad "no game window (process ${gpid:-none})"
pause 15
[ -n "$gpid" ] && kill -0 "$gpid" 2>/dev/null && ok "the game is still running after 15 seconds" || bad "the game ended within 15 seconds"
import -window root "$SHOTS/settings-test-game.png" 2>/dev/null && echo "   shot $SHOTS/settings-test-game.png"

stop
if [ $fail -eq 0 ]; then
  rm -rf "$C/Games" "$DATA" "$U/Desktop/MissionForce CyberStorm Revival.lnk"
fi
[ $fail -eq 0 ] && echo "settings-test: pass" || echo "settings-test: FAILED"
exit $fail
