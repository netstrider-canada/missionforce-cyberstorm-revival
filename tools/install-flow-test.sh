#!/usr/bin/env bash
# install-flow-test.sh - prove the step-by-step Install screen's paths
# end to end under Wine, with no person at the keyboard: every way out returns to Welcome, Back
# keeps the answers, the keyboard does what each page promises, nothing found is handled, and a
# source Revival cannot install is refused on the first page.
#
# Usage: DISPLAY=:96 [CYBERSTORM_GOG=<GOG folder>] tools/install-flow-test.sh
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF
#   (`tools/wine-lane.sh desktop off`), a built target/x86_64-pc-windows-gnu/release/
#   CyberStormRevival.exe, a virtual screen with a window manager on $DISPLAY (Xvfb plus openbox),
#   xdotool, and a GOG copy (for check 8; never in the repo) in CYBERSTORM_GOG, default
#   $CYBERSTORM_GAME_DIR/gog. Refuses to run
#   over an existing Revival install, C:\Games or a GOG folder in the prefix.
# Checks (each prints ok or FAIL):
#   1. Esc on the first page, Esc on the folder page, and Alt+F4 (the close box) on the update
#      page each end Install and leave Welcome open.
#   2. Back from the folder page keeps the typed folder: the install lands in C:\Games\Flow.
#   3. Enter pressed while installing does not cancel the install.
#   4. Esc while installing stops it ("cancelled by the player" in its log) and Welcome is back.
#   5. A failing install (its folder cannot be written) shows the error and returns to Welcome.
#   6. Alt+C, Alt+A and Alt+F (buttons of hidden pages) do nothing on the first page.
#   7. With no disc and no GOG copy the first page cannot go on; Pick the folder myself opens the
#      folder picker; once a GOG copy is registered, Look again finds it. (Wine reads its drive
#      links only at start-up, so the disc cannot be put back while Revival runs; GOG's registry
#      value is read afresh by every Look again.)
#   8. A GOG copy whose CSTORM.EXE is not one Revival knows is refused on the first page, and the
#      Install window stays open.
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=game-dir.sh
source "$(dirname "${BASH_SOURCE[0]}")/game-dir.sh"
revival_run_dir   # this run's own folder for the Wine logs (tools/game-dir.sh)
export WINEDEBUG=${WINEDEBUG:--all}
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
CYBERSTORM_GOG=$GAME_GOG   # the GOG copy: CYBERSTORM_GOG, else $CYBERSTORM_GAME_DIR/gog
C="$WINEPREFIX/drive_c"; U="$C/users/$USER"; DATA="$U/AppData/Local/CyberStormRevival"
GOG="$C/GOG Games/MissionForce CyberStorm"
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"; INSTALL="Install CyberStorm"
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
# Whether a window titled exactly $1 exists.
has() { xdotool search --name "^$1\$" >/dev/null 2>&1; }
# Focus the window titled exactly $1 (waiting up to 60 s for it), then press keys $2...
keys() {
  local title=$1; shift
  wait_for 60 has "$title" || { echo "no window titled $title"; return 1; }
  xdotool search --name "^$title\$" | tail -1 | xargs -I{} xdotool windowactivate --sync {} 2>/dev/null || true
  pause 0.5
  [ $# -eq 0 ] || xdotool key --delay 200 "$@"
  pause 1
}
# Welcome is open and Install is not.
at_welcome() { has "$WELCOME" && ! has "$INSTALL"; }
# The launcher's log text (all days).
log() { cat "$DATA"/logs/*.log 2>/dev/null; }
# Open Install and go to the folder page with the first source.
to_folder_page() { keys "$WELCOME" alt+i; keys "$INSTALL" Return; pause 1; }
# Type folder $1 into the focused folder box.
folder() { xdotool key ctrl+a; xdotool type --delay 30 "$1"; pause 1; }
start() { bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1; wait_for 60 has "$WELCOME"; }
stop() { wineserver -k 2>/dev/null || true; pause 1; }

echo "== 0. set-up"
[ ! -e "$DATA" ] || { echo "Revival's data folder is already in the prefix; run Remove or move it aside first"; exit 2; }
[ ! -e "$C/Games" ] && [ ! -e "$C/GOG Games" ] || { echo "C:\\Games or C:\\GOG Games already exists in the prefix; remove it first"; exit 2; }
game_copy_ready gog || exit 2
stop; start

echo "== 1. every way out returns to Welcome"
keys "$WELCOME" alt+i; keys "$INSTALL" Escape
wait_for 10 at_welcome && ok "Esc on the first page" || bad "Esc on the first page did not return to Welcome"
to_folder_page; keys "$INSTALL" Escape
wait_for 10 at_welcome && ok "Esc on the folder page" || bad "Esc on the folder page did not return to Welcome"
to_folder_page; folder 'C:\Games\Exit'; xdotool key Return; pause 1.5; keys "$INSTALL" alt+F4
wait_for 10 at_welcome && ok "the close box on the update page" || bad "the close box on the update page did not return to Welcome"

echo "== 2. Back keeps the folder"
to_folder_page; folder 'C:\Games\Flow'; xdotool key alt+b; pause 1
keys "$INSTALL" Return; pause 1; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i
wait_for 120 test -f "$C/Games/Flow/launcher.toml" && ok "installed into the folder typed before Back" || bad "nothing in C:\\Games\\Flow"
pause 2; keys "$INSTALL" Escape
wait_for 10 at_welcome || bad "the Done page did not return to Welcome"

echo "== 3. Enter while installing"
to_folder_page; folder 'C:\Games\Enter'; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i
pause 0.3; xdotool key Return Return Return
wait_for 120 test -f "$C/Games/Enter/launcher.toml" && ok "the install finished" || bad "the install did not finish"
grep -q -i 'cancelled' "$C/Games/Enter/install.log" 2>/dev/null && bad "Enter cancelled the install" || ok "Enter did not cancel it"
pause 2; has "$INSTALL" && keys "$INSTALL" Escape
wait_for 10 at_welcome || bad "not back at Welcome"

echo "== 4. Esc while installing"
to_folder_page; folder 'C:\Games\Esc'; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i
pause 0.5; xdotool key Escape
wait_for 60 at_welcome && ok "Welcome is back" || bad "Welcome is not back"
log | grep -q 'install cancelled' && ok "the install was cancelled" || bad "no cancel in the log"

echo "== 5. a failing install returns to Welcome"
mkdir -p "$C/Games/Locked"; chmod 500 "$C/Games/Locked"
to_folder_page; folder 'C:\Games\Locked\CyberStorm'; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i
pause 6; xdotool key Return   # the error box
wait_for 20 at_welcome && ok "the error was shown and Welcome is back" || bad "not back at Welcome after a failure"
log | grep -q 'install failed' && ok "the failure is in the log" || bad "no failure in the log"
chmod 700 "$C/Games/Locked"

echo "== 6. a hidden page's letters do nothing"
keys "$WELCOME" alt+i; keys "$INSTALL" alt+c alt+a alt+f
pause 3
n=$(xdotool search --onlyvisible --name '.' 2>/dev/null | xargs -I{} xdotool getwindowname {} 2>/dev/null | grep -v -c -E "^($WELCOME|$INSTALL|Default IME|)$" || true)
[ "$n" = 0 ] && has "$INSTALL" && ok "no picker opened and Install is still there" || bad "a hidden button reacted ($n new windows)"
keys "$INSTALL" Escape; wait_for 10 at_welcome || true

echo "== 7. nothing found, then Look again"
stop
mv "$WINEPREFIX/dosdevices/d:" "$WINEPREFIX/dosdevices/d.aside"; mv "$WINEPREFIX/dosdevices/d::" "$WINEPREFIX/dosdevices/dd.aside"
start
keys "$WELCOME" alt+i; keys "$INSTALL" Return
pause 2
log | tail -3 | grep -q 'holds' && bad "the first page went on with nothing found" || ok "the first page cannot go on with nothing found"
before=$(xdotool search --onlyvisible --name '.' 2>/dev/null | wc -l)
keys "$INSTALL" alt+p; pause 3
after=$(xdotool search --onlyvisible --name '.' 2>/dev/null | wc -l)
[ "$after" -gt "$before" ] && ok "Pick the folder myself opens the folder picker" || bad "no folder picker"
xdotool key Escape; pause 1
mkdir -p "$GOG"; cp -a "$CYBERSTORM_GOG/." "$GOG/"
wine reg add 'HKLM\SOFTWARE\GOG.com\Games\2099484877' /v path /d 'C:\GOG Games\MissionForce CyberStorm' /f /reg:32 >/dev/null
keys "$INSTALL" alt+l; pause 2
log | grep 'sources found' | tail -1 | grep -q "Gog(" && ok "Look again found the GOG copy" || bad "Look again did not find the GOG copy"
keys "$INSTALL" Escape; wait_for 10 at_welcome || true
stop
mv "$WINEPREFIX/dosdevices/d.aside" "$WINEPREFIX/dosdevices/d:"; mv "$WINEPREFIX/dosdevices/dd.aside" "$WINEPREFIX/dosdevices/d::"

echo "== 8. a GOG copy Revival does not know is refused on the first page"
printf 'x' >> "$GOG/CSTORM.EXE"   # one byte more: no longer the CSTORM.EXE Revival knows
start
keys "$WELCOME" alt+i; keys "$INSTALL" Return
pause 2
log | grep -q 'refused: This looks like a GOG copy' && ok "refused with the unknown-GOG message" || bad "not refused on the first page"
xdotool key Return; pause 1
has "$INSTALL" && ok "the Install window stays open" || bad "the Install window closed"
keys "$INSTALL" Escape; wait_for 10 at_welcome || true

stop
# On a pass, take away what the test put in the prefix.
if [ $fail -eq 0 ]; then
  rm -rf "$C/Games" "$C/GOG Games" "$DATA"
  wine reg delete 'HKLM\SOFTWARE\GOG.com' /f /reg:32 >/dev/null 2>&1 || true
fi
[ $fail -eq 0 ] && echo "install-flow-test: pass" || echo "install-flow-test: FAILED"
exit $fail
