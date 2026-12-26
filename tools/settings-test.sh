#!/usr/bin/env bash
# settings-test.sh - prove Settings end to end under Wine, with no person at the keyboard: a
# change is saved to launcher.toml, the game folder is rebuilt with it, Cancel changes nothing,
# and Play then starts the real game from the rebuilt folder.
#
# Usage: DISPLAY=:96 tools/settings-test.sh
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF
#   (`tools/wine-lane.sh desktop off`), a virtual screen with a window manager on $DISPLAY (Xvfb
#   plus openbox), xdotool, wmctrl, ImageMagick's import, and a built launcher (LAUNCHER picks another build). Refuses to run over an
#   existing Revival install, its data folder or C:\Games in the prefix.
# Checks (each prints ok or FAIL):
#   1. Install from the disc finishes.
#   2. Settings: change Apply a smoothing filter, Show a bigger battlefield, the opening movie and Animate water
#      and lights, then Save: the window closes, the log says the folder was rebuilt, launcher.toml
#      holds all four new values, and the game folder changed with them (CSTORM.SET bytes 0x00 and
#      0x18, and the game program, which carries the smooth flag and the water patch).
#   3. Settings again, change Apply a smoothing filter, Cancel: launcher.toml and the game folder are
#      unchanged.
#   4. Play starts the real game: the log says so, and the game's own window is up and still
#      running after 15 seconds, with no Revival window on screen beside it (Play hides itself
#      while the game runs). A screenshot is kept as $SHOTS/settings-test-game.png (default
#      $REVIVAL_RUN_DIR/settings-shots) for a person to look at. Then the game is closed from its
#      title bar (Enter answers Yes to its "Exit to Windows?"): it ends, the log records how it closed, and a Revival window is on screen
#      again ($SHOTS/settings-test-back.png).
#   With a build that carries the mod layer, after the install and after
#   the Save: injector.dll and mods\revival.txt are in game\, the record's game_sha256 is the
#   SHA-256 of the game program on disk and its edition is 1.00a-en; and in check 4 the loader
#   wrote mods.log saying the program is the one Revival built, with no "Mods" message. A build
#   without it prints a note and skips them.
#   5. Only with a build whose Mods tab lists a mod for GOG 1.1 (direct_exit, the mod layer's test mod)
#      and SETTINGS_GOG naming a GOG copy of the game (never in the repo): first the Mods tab on the
#      disc install, where the mod is greyed as not for that game ($SHOTS/settings-test-mods-disc.png);
#      then the GOG copy installed (placed and registered as GOG's installer does); in Settings'
#      Mods tab the mod unticked with the keyboard (Tab, Tab, Space; the opening movie also
#      turned off, so Esc meets the title screen) and Save: settings.toml beside the game says
#      enabled = false and nothing else changed in it; Play: the loader leaves the mod off and Esc
#      on the title screen shows the CyberStorm 2 advert ($SHOTS/settings-test-gog-ad.png); then
#      ticked again and Save: enabled = true, and Esc ends the game at once with the mod on.
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=game-dir.sh
source "$(dirname "${BASH_SOURCE[0]}")/game-dir.sh"
export WINEDEBUG=${WINEDEBUG:--all}
SETTINGS_GOG=${SETTINGS_GOG:-${CYBERSTORM_GOG:-}}   # a GOG copy for the Mods checks, when asked
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
EXE=${LAUNCHER:-$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe}; export LAUNCHER="$EXE"
C="$WINEPREFIX/drive_c"; U="$C/users/$USER"; DATA="$U/AppData/Local/CyberStormRevival"
G="$C/Games/CyberStorm"; TOML="$G/launcher.toml"
# REVIVAL matches Welcome and Play (Play's title has no version).
REVIVAL="MissionForce: CyberStorm Revival( [0-9]+\\.[0-9]+\\.[0-9]+)?"
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"; INSTALL="Install CyberStorm"; SETTINGS="Game settings"
revival_run_dir
SHOTS=${SHOTS:-$REVIVAL_RUN_DIR/settings-shots}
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
# shown: a Revival window is on screen (mapped), not merely present.
shown() { xdotool search --onlyvisible --name "^$REVIVAL\$" >/dev/null 2>&1; }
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
for k in ("smooth", "extra_terrain", "play_intro", "colour_cycling_fix"): print(f"{k}={t[k]}")' "$TOML"
}
# A fingerprint of the game folder's parts that the settings change.
folder() { sha256sum "$G/game/CSTORM.exe" | cut -c1-64; xxd -s 0 -l 1 -p "$G/game/CSTORM.SET"; xxd -s 24 -l 1 -p "$G/game/CSTORM.SET"; }
# The mod layer. Checked only when this build carries the loader: the
# launcher then holds a line of the loader's own log text (detected as tools/remove-test.sh does).
if [ -f "$EXE" ] && [ "$(grep -c -a -F 'the mods are off, because' "$EXE" || true)" != 0 ]; then LAYER_BUILD=1; else LAYER_BUILD=0; fi
# GOG_MOD=1 when the build also carries direct_exit's description (its title on the Mods tab).
if [ "$LAYER_BUILD" = 1 ] && [ "$(grep -c -a -F 'Exit at once' "$EXE" || true)" != 0 ]; then GOG_MOD=1; else GOG_MOD=0; fi
# layer_files WHEN: injector.dll and mods\revival.txt are in game\, the record's game_sha256 is
#   the SHA-256 of the game program on disk, and its edition is the disc's, 1.00a-en.
layer_files() {
  [ "$LAYER_BUILD" = 1 ] || { echo "   note $1: this build carries no mod layer; its files are not checked"; return; }
  local rec="$G/game/mods/revival.txt" h
  [ -s "$G/game/injector.dll" ] && [ -s "$rec" ] && ok "$1: the mod loader and Revival's record are in the game folder" || { bad "$1: no injector.dll or no mods\\revival.txt"; return; }
  h=$(sha256sum "$G/game/CSTORM.exe" | cut -c1-64)
  tr -d '\r' < "$rec" | grep -qxF "game_sha256 = $h" && ok "$1: the record holds the SHA-256 of the game program on disk" || bad "$1: the record's game_sha256 is not the program's ($h)"
  tr -d '\r' < "$rec" | grep -qxF "edition = 1.00a-en" && ok "$1: the record's edition is 1.00a-en" || bad "$1: the record's edition is not 1.00a-en: $(tr -d '\r' < "$rec" | grep '^edition' || true)"
}

echo "== 0. set-up"
[ -f "$EXE" ] || { echo "no launcher at $EXE; build it first"; exit 2; }
[ ! -e "$DATA" ] || { echo "Revival's data folder is already in the prefix; run Uninstall or move it aside first"; exit 2; }
[ ! -e "$C/Games" ] || { echo "C:\\Games already exists in the prefix; remove it first"; exit 2; }
[ -z "${SETTINGS_GOG:-}" ] || [ ! -e "$C/GOG Games" ] || { echo "C:\\GOG Games already exists in the prefix; remove it first"; exit 2; }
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
layer_files "install"

echo "== 2. change four settings and Save"
v0=$(values); f0=$(folder)
mark
keys "$WELCOME" alt+s
wait_for 20 has "$SETTINGS" || bad "no Settings window"
keys "$SETTINGS" alt+p alt+b alt+o alt+a alt+s
wait_for 120 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1" && ok "Save closed Settings" || bad "Settings is still open after Save"
since | grep -q 'settings saved and the game folder rebuilt' && ok "the log says the game folder was rebuilt" || bad "no 'rebuilt' line in the log"
v1=$(values); f1=$(folder)
for k in smooth extra_terrain play_intro colour_cycling_fix; do
  a=$(echo "$v0" | sed -n "s/^$k=//p"); b=$(echo "$v1" | sed -n "s/^$k=//p")
  [ "$a" != "$b" ] && ok "launcher.toml: $k $a -> $b" || bad "launcher.toml: $k is still $a"
done
[ "$(echo "$f0" | sed -n 1p)" != "$(echo "$f1" | sed -n 1p)" ] && ok "the game program was rebuilt (smooth flag and water patch)" || bad "the game program is unchanged"
[ "$(echo "$f0" | sed -n 2p)" != "$(echo "$f1" | sed -n 2p)" ] && ok "CSTORM.SET: the opening movie byte changed" || bad "CSTORM.SET: the opening movie byte is unchanged"
[ "$(echo "$f0" | sed -n 3p)" != "$(echo "$f1" | sed -n 3p)" ] && ok "CSTORM.SET: the bigger battlefield byte changed" || bad "CSTORM.SET: the bigger battlefield byte is unchanged"
layer_files "after Save"

echo "== 3. Cancel changes nothing"
keys "$WELCOME" alt+s
keys "$SETTINGS" alt+p alt+b Escape
wait_for 20 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1" || true
[ "$(values)" = "$v1" ] && ok "launcher.toml unchanged after Cancel" || bad "launcher.toml changed after Cancel"
[ "$(folder)" = "$f1" ] && ok "the game folder unchanged after Cancel" || bad "the game folder changed after Cancel"

echo "== 4. Play starts the real game"
mark
# The loader begins mods.log again at every start; gone first, so this start wrote it.
rm -f "$G/game/mods.log"
keys "$WELCOME" alt+p
wait_for 30 bash -c "cat '$DATA'/logs/*.log | tail -n +$((M + 1)) | grep -q 'game started'" && ok "the log says the game started" || bad "no 'game started' line"
gpid=""; for _ in $(seq 30); do gpid=$(bash "$CRATE/tools/prefix-pids.sh" 'CSTORM\.exe' | head -1 || true); [ -n "$gpid" ] && break; pause 1; done
gwin=""; [ -n "$gpid" ] && for _ in $(seq 30); do gwin=$(xdotool search --onlyvisible --pid "$gpid" 2>/dev/null | head -1 || true); [ -n "$gwin" ] && break; pause 1; done
[ -n "$gwin" ] && ok "the game's window is up" || bad "no game window (process ${gpid:-none})"
if [ "$LAYER_BUILD" = 1 ]; then
  wait_for 30 test -s "$G/game/mods.log" && ok "the loader wrote mods.log" || bad "no mods.log after Play"
fi
pause 15
[ -n "$gpid" ] && kill -0 "$gpid" 2>/dev/null && ok "the game is still running after 15 seconds" || bad "the game ended within 15 seconds"
shown && bad "a Revival window is on screen while the game runs" || ok "no Revival window on screen while the game runs"
if [ "$LAYER_BUILD" = 1 ]; then
  ! has Mods && ok "no Mods message from the loader" || bad "the loader showed a Mods message"
  grep -q -F "The game program is the one Revival built" "$G/game/mods.log" && ok "mods.log says the game program is the one Revival built" || { bad "mods.log is not as expected:"; sed 's/^/        | /' "$G/game/mods.log" || true; }
else
  echo "   note this build carries no mod layer; the loader's log and message are not checked"
fi
import -window root "$SHOTS/settings-test-game.png" 2>/dev/null && echo "   shot $SHOTS/settings-test-game.png"
mark
# The close button asks "Exit to Windows?" inside the game's own picture, Yes chosen: Enter.
[ -n "$gwin" ] && wmctrl -i -c "$gwin" 2>/dev/null || true
pause 3; [ -n "$gwin" ] && xdotool windowactivate --sync "$gwin" 2>/dev/null || true
pause 0.5; xdotool key Return
wait_for 60 bash -c "! kill -0 '${gpid:-999999}' 2>/dev/null" && ok "the game closed from its title bar (Yes to Exit to Windows)" || bad "the game is still running after its close button and Yes"
wait_for 30 bash -c "cat '$DATA'/logs/*.log | tail -n +$((M + 1)) | grep -q 'The game closed after'" && ok "the log records how the game closed: $(since | grep -o 'The game closed after.*' | head -1)" || bad "no 'The game closed after' line"
wait_for 30 shown && ok "a Revival window is on screen again after the game" || bad "no Revival window on screen after the game"
import -window root "$SHOTS/settings-test-back.png" 2>/dev/null && echo "   shot $SHOTS/settings-test-back.png"

GOGDIR="$C/GOG Games/MissionForce CyberStorm"; ST="$G/game/settings.toml"
# gog_play WANT: Play, wait for the title screen, press Esc; WANT "ad" (the game is still up after
#   6 s, showing the advert: shot, then a key ends it) or "at-once" (the game ended). Also checks
#   the loader's log line for direct_exit, given as $2.
gog_play() {
  local gp="" gw="" left
  rm -f "$G/game/mods.log"
  keys "$WELCOME" alt+p
  for _ in $(seq 30); do gp=$(bash "$CRATE/tools/prefix-pids.sh" 'CSTORM\.exe' | head -1 || true); [ -n "$gp" ] && break; pause 1; done
  [ -n "$gp" ] && for _ in $(seq 30); do gw=$(xdotool search --onlyvisible --pid "$gp" 2>/dev/null | head -1 || true); [ -n "$gw" ] && break; pause 1; done
  [ -n "$gw" ] && ok "GOG: the game's window is up" || { bad "GOG: no game window"; return; }
  pause 15
  ! has Mods && ok "GOG: no Mods message from the loader" || bad "GOG: the loader showed a Mods message"
  grep -q -F "$2" "$G/game/mods.log" 2>/dev/null && ok "GOG: mods.log says: $2" || { bad "GOG: mods.log does not say: $2"; sed 's/^/        | /' "$G/game/mods.log" 2>/dev/null || true; }
  xdotool windowactivate --sync "$gw" 2>/dev/null || true; pause 0.5; xdotool key Escape; pause 6
  if kill -0 "$gp" 2>/dev/null; then left=ad; import -window root "$SHOTS/settings-test-gog-$1.png" 2>/dev/null; xdotool windowactivate --sync "$gw" 2>/dev/null || true; pause 0.5; xdotool key Return; else left=at-once; fi
  [ "$left" = "$1" ] && ok "GOG: Esc on the title screen: $left" || bad "GOG: Esc on the title screen: $left, expected $1"
  wait_for 30 bash -c "! kill -0 '$gp' 2>/dev/null" || { bad "GOG: the game did not end"; stop; }
  wait_for 30 shown || true
}
if [ -n "${SETTINGS_GOG:-}" ] && [ "$GOG_MOD" = 1 ]; then
  echo "== 5. the Mods tab: direct_exit on the disc install, then off and on again on GOG"
  [ -f "$SETTINGS_GOG/CSTORM.EXE" ] || { bad "no CSTORM.EXE in $SETTINGS_GOG"; }
  keys "$WELCOME" alt+s; wait_for 20 has "$SETTINGS" || bad "no Settings window"
  keys "$SETTINGS" ctrl+shift+Tab; pause 1; import -window root "$SHOTS/settings-test-mods-disc.png" 2>/dev/null && echo "   shot $SHOTS/settings-test-mods-disc.png"
  keys "$SETTINGS" Escape
  stop; rm -rf "$C/Games" "$DATA"
  mkdir -p "$GOGDIR"; cp -a "$SETTINGS_GOG/." "$GOGDIR/"
  wine reg add 'HKLM\SOFTWARE\GOG.com\Games\2099484877' /v path /d 'C:\GOG Games\MissionForce CyberStorm' /f /reg:32 >/dev/null 2>&1
  bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
  wait_for 60 has "$WELCOME" || bad "Revival did not start"; pause 3
  keys "$WELCOME" alt+i; keys "$INSTALL" Return
  pause 1; xdotool key ctrl+a; xdotool type --delay 30 'C:\Games\CyberStorm'
  pause 1; xdotool key Return; pause 1.5; xdotool key alt+i
  wait_for 300 test -f "$TOML" && ok "GOG installed" || bad "the GOG install did not finish"
  grep -q '^edition = "gog-1.1-en"' "$TOML" && ok "edition gog-1.1-en" || bad "the edition is not gog-1.1-en"
  pause 3; keys "$INSTALL" Escape
  wait_for 20 bash -c "! xdotool search --name '^$INSTALL\$' >/dev/null 2>&1" || true
  intro=$(python3 -I -c 'import sys, tomllib; print(tomllib.load(open(sys.argv[1], "rb"))["play_intro"])' "$TOML")
  # Off: Mods is the last tab; Tab to the group list, Tab to the mod's box, Space.
  keys "$WELCOME" alt+s; wait_for 20 has "$SETTINGS" || bad "no Settings window"
  keys "$SETTINGS" ctrl+shift+Tab Tab Tab space
  import -window root "$SHOTS/settings-test-mods-gog-off.png" 2>/dev/null && echo "   shot $SHOTS/settings-test-mods-gog-off.png"
  [ "$intro" = True ] && keys "$SETTINGS" alt+o
  before=$(cat "$ST" 2>/dev/null || true)
  keys "$SETTINGS" alt+s
  wait_for 120 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1" && ok "Save closed Settings" || bad "Settings is still open after Save"
  tr -d '\r' < "$ST" 2>/dev/null | grep -qx 'enabled = false' && ok "settings.toml: $(tr -d '\r' < "$ST" | grep -A1 -x '\[direct_exit\]' | tr '\n' ' ')" || { bad "settings.toml does not switch direct_exit off"; cat "$ST" 2>/dev/null | sed 's/^/        | /'; }
  [ -z "$before" ] || [ "$(diff <(echo "$before" | tr -d '\r') <(tr -d '\r' < "$ST") | grep -c '^[<>]')" = 2 ] && ok "settings.toml: only that line changed" || bad "settings.toml: more than that line changed"
  gog_play ad "direct_exit: off in settings.toml, not loaded."
  # On again.
  keys "$WELCOME" alt+s; wait_for 20 has "$SETTINGS" || bad "no Settings window"
  keys "$SETTINGS" ctrl+shift+Tab Tab Tab space alt+s
  wait_for 120 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1" && ok "Save closed Settings" || bad "Settings is still open after Save"
  tr -d '\r' < "$ST" 2>/dev/null | grep -qx 'enabled = true' && ok "settings.toml: direct_exit enabled = true again" || bad "settings.toml does not switch direct_exit on"
  gog_play at-once "direct_exit: on (1 patches, 0 hooks)."
elif [ -n "${SETTINGS_GOG:-}" ]; then
  echo "   note this build lists no mod for GOG on its Mods tab; check 5 is skipped"
fi

stop
if [ $fail -eq 0 ]; then
  rm -rf "$C/Games" "$DATA" "$U/Desktop/MissionForce CyberStorm Revival.lnk" "$C/GOG Games"
  [ -n "${SETTINGS_GOG:-}" ] && { wine reg delete 'HKLM\SOFTWARE\GOG.com' /f /reg:32 >/dev/null 2>&1 || true; wineserver -k 2>/dev/null || true; }
fi
[ $fail -eq 0 ] && echo "settings-test: pass" || echo "settings-test: FAILED"
exit $fail
