#!/usr/bin/env bash
# review-shots.sh - screenshots for a UI review of the screens of Revival's own update: Install's
# last page (with the version-check box), Welcome with a newer version on offer (the notice line
# and every row), and Settings with its six tabs, at one display scale. Run it at 96 and at 144 (150 %) and look at
# every shot at full size before asking anyone to approve a screen. 120 (125 %) works the same
# way and is the scale the 728 px check matters most at (a 1366 x 768 laptop).
#
# Usage: DISPLAY=:96 tools/review-shots.sh <dpi: 96, 120 or 144> <out folder>
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF, a
#   virtual screen with a window manager on $DISPLAY, xdotool, ImageMagick, and a built launcher
#   (build with CYBERSTORM_LAUNCHER_MUSIC set to see the Music row). Installs into
#   C:\Games\CyberStorm, offers "version 9.9.9" through the --update-from test hook
#   from a scratch folder holding this build (9.9.9 so the offer is always newer than the
#   build under review, whatever its own version), and leaves the prefix clean and back at 96 dpi.
#   Shots: <out>/done-page.png, welcome-offer.png, settings.png, each trimmed to the window.
#   Settings in six tabs, each shot for a person to read at full size:
#   - each tab: settings-your-game.png (as it opens, the focus on the tabs), settings-picture.png,
#     settings-sound.png, settings-manual.png (the built-in manual chosen),
#     settings-cybrids.png (both Cybrid boxes unticked, the second greyed), settings-updates.png;
#   - the Tab walk on each page, settings-walk-<page>-NN.png: the focus after each Tab from the
#     tabs round to the tabs again;
#   - Ctrl+Tab round the six pages and back to Your game, settings-ctrltab-N-<page>.png, then
#     Ctrl+Shift+Tab back to Updates, settings-ctrlshifttab-updates.png, then Alt+N choosing the
#     online manual, settings-manual-online.png;
#   - an Alt letter from another page: Alt+O on Picture lands on Sound with the opening movie box
#     changed, settings-alt-o-sound.png;
#   - the Cybrid choices, each set by its Alt letter from another page:
#     settings-cybrid-shop.png (Alt+E: first ticked), settings-cybrid-both.png (Alt+C: both),
#     settings-cybrid-recommended.png (Alt+R: both cleared again, and the built-in manual chosen
#     again),
#     settings-cybrid-shop-off.png (Alt+E, Alt+C, Alt+E: unticking the first clears and greys
#     the second);
#   - a bad volume: 500 typed on Sound, then Alt+S from Cybrids shows the warning
#     (settings-bad-volume-box.png) over the Sound page, and after Enter the focus is in the
#     volume box on Sound (settings-bad-volume-sound.png).
#   Esc then closes Settings without saving.
#   With a build that has the Mods tab (the mod layer; a fixture build, CYBERSTORM_MODS_FIXTURE,
#   for the groups and the scroll bar), the walks above take the seventh tab in their stride, and
#   the Mods tab is reviewed after them, its shots named settings-mods-*.png:
#   - each line of the group list: settings-mods-all.png (as the page opens), -balance, -tweaks,
#     -quality-of-life, -time-savers; then All mods with the pane scrolled to its end
#     (settings-mods-all-end.png: Shift+Tab from Use recommended settings brings its last control
#     into view);
#   - the keyboard walk from the tabs through the group list, the Quality of life pane and the
#     buttons back to the tabs, settings-mods-walk-NN.png;
#   - a mod unticked with Space, its setting greyed and the status counting the change
#     (settings-mods-unticked.png), a tick-box setting ticked too (settings-mods-changed.png), then
#     Save; the changed lines of settings.toml are printed;
#   - settings.toml with a mistake in it: the line and button in the pane's place
#     (settings-mods-broken.png), the question its own Use recommended settings asks (the shared one below is hidden there)
#     (settings-mods-broken-ask.png), Cancel leaving the file as it was, then OK and the pane back
#     (settings-mods-broken-fixed.png), with the new file's first lines printed.
#   A real build (not a fixture) gets settings-mods-all.png and the first two Tab stops
#   (settings-mods-real-list.png, settings-mods-real-first.png) instead.
#   A build without a mod shows six tabs and no Mods tab (settings.png).
#   REVIEW_ONLY_MODS=1 skips the six-tab walks (for going over the Mods tab again).
#   The window's size is printed (a dialog taller than 728 px, a 768 px screen less its taskbar,
#   is flagged TOO TALL). LAUNCHER picks another build.
# Exit: 0 always once it ran; look at the shots (a missing one means its window never opened).
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -uo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=game-dir.sh
source "$(dirname "${BASH_SOURCE[0]}")/game-dir.sh"
revival_run_dir   # this run's own folder for the Wine logs (tools/game-dir.sh)
export WINEDEBUG=-all
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
[ $# -eq 2 ] || { echo "usage: tools/review-shots.sh <96|120|144> <out folder>"; exit 2; }
C="$WINEPREFIX/drive_c"; DATA="$C/users/$USER/AppData/Local/CyberStormRevival"; RUN="$WINEPREFIX/../launcher"
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"; INSTALL="Install CyberStorm"
# A fixture build's Settings says so in its title.
SETTINGS="Game settings( \\(TEST BUILD\\))?"
dpi=$1; out=$2; mkdir -p "$out"
# pause N: wait N seconds (bash's sleep can return at once on some Linux hosts).
pause() { python3 -c "import time; time.sleep($1)"; }
has() { xdotool search --name "^$1\$" >/dev/null 2>&1; }
wait_for() { local s=$1; shift; for _ in $(seq "$s"); do "$@" >/dev/null 2>&1 && return 0; pause 1; done; return 1; }
# Focus the newest window titled exactly $1, then press keys $2...
keys() { local t=$1; shift; wait_for 60 has "$t" || return 1; xdotool search --name "^$t\$" | tail -1 | xargs -I{} xdotool windowactivate --sync {} 2>/dev/null; pause 0.5; [ $# -eq 0 ] || xdotool key --delay 250 "$@"; pause 1; }
shot() { pause 1.5; import -window root "$out/$1.png"; convert "$out/$1.png" -trim +repage "$out/$1.png"; }
set_dpi() { wineserver -k 2>/dev/null; pause 1; wine reg add 'HKCU\Control Panel\Desktop' /v LogPixels /t REG_DWORD /d "$1" /f >/dev/null 2>&1; wineserver -k 2>/dev/null; pause 1; }
[ ! -e "$DATA" ] && [ ! -e "$C/Games" ] || { echo "the prefix already holds an install or Revival's data; clean it first"; exit 2; }
set_dpi "$dpi"
rel=$(mktemp -d); trap 'rm -rf "$rel"' EXIT
# Under the release's own name whatever LAUNCHER's file is called: the offer's hash list and the
# Mods tab test below read it by that name.
cp "${LAUNCHER:-$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe}" "$rel/CyberStormRevival.exe"
(cd "$rel" && sha256sum CyberStormRevival.exe > SHA256SUMS); echo 9.9.9 > "$rel/VERSION"
bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
wait_for 60 has "$WELCOME"; pause 3
keys "$WELCOME" alt+i; keys "$INSTALL" Return
pause 1; xdotool key ctrl+a; xdotool type --delay 30 'C:\Games\CyberStorm'
pause 1; xdotool key Return; pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i
wait_for 180 test -f "$C/Games/CyberStorm/launcher.toml"; pause 3
shot done-page
keys "$INSTALL" Escape; pause 2
wineserver -k 2>/dev/null; pause 1
z="Z:$(readlink -f "$rel" | tr / '\\')"
(cd "$RUN" && setsid nohup wine CyberStormRevival.exe --update-from "$z" >"$REVIVAL_RUN_DIR/wine-lane.log" 2>&1 &)
wait_for 60 has "$WELCOME"; pause 3
shot welcome-offer
# MODS=1 when this build has the Mods tab: it carries a mod's description (the mod layer),
# whose "about" line is plain text in the program (a real mod's, or a fixture build's made-up ones).
MODS=0; [ "$(grep -c -a -F 'about = "' "$rel/CyberStormRevival.exe" || true)" = 0 ] || MODS=1
# FIXTURE=1 for a fixture build (its made-up mods, in four groups); otherwise the real mods are
# shot as they are, without the walk that needs the fixture's groups.
FIXTURE=0; [ "$(grep -c -a -F 'Fair salvage prices' "$rel/CyberStormRevival.exe" || true)" = 0 ] || FIXTURE=1
echo "this build $([ "$MODS" = 1 ] && echo has || echo has no) Mods tab"
keys "$WELCOME" alt+s; wait_for 20 has "$SETTINGS"; shot settings
# The Settings window's outer size, against a 768 px screen less a 40 px taskbar.
eval "$(xdotool search --name "^$SETTINGS\$" | tail -1 | xargs xdotool getwindowgeometry --shell)"
[ "$HEIGHT" -le 728 ] && echo "settings window ${WIDTH} x ${HEIGHT} px: fits a 768 px screen" || echo "settings window ${WIDTH} x ${HEIGHT} px: TOO TALL for a 768 px screen"
cp "$out/settings.png" "$out/settings-your-game.png"
# walk <page> <presses>: shoot the focus after each Tab, starting and ending on the tabs.
walk() { for i in $(seq -w 1 "$2"); do keys "$SETTINGS" Tab; shot "settings-walk-$1-$i"; done; }
# Each page in turn by Ctrl+Tab (the focus stays on the tabs), with its Tab walk: Your game has no
# stop of its own (only the 3 buttons), Picture 8, Sound 6, Cybrids 4 (its last two boxes are
# greyed), Manual 4 (its two choices are one stop), Updates 4; then Ctrl+Tab wraps round to Your game.
if [ "${REVIEW_ONLY_MODS:-0}" != 1 ]; then
walk your-game 4
keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-1-picture; cp "$out/settings-ctrltab-1-picture.png" "$out/settings-picture.png"; walk picture 9
keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-2-sound; cp "$out/settings-ctrltab-2-sound.png" "$out/settings-sound.png"; walk sound 7
keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-3-cybrids; cp "$out/settings-ctrltab-3-cybrids.png" "$out/settings-cybrids.png"; walk cybrids 5
keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-4-manual; cp "$out/settings-ctrltab-4-manual.png" "$out/settings-manual.png"; walk manual 5
keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-5-updates; cp "$out/settings-ctrltab-5-updates.png" "$out/settings-updates.png"; walk updates 5
if [ "$MODS" = 1 ]; then keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-6-mods; fi
keys "$SETTINGS" ctrl+Tab; shot settings-ctrltab-6-your-game
if [ "$MODS" = 1 ]; then keys "$SETTINGS" ctrl+shift+Tab; shot settings-ctrlshifttab-mods; fi
keys "$SETTINGS" ctrl+shift+Tab; shot settings-ctrlshifttab-updates
# The manual choice: Alt+N picks the online manual (from Updates, so the page switches first).
keys "$SETTINGS" alt+n; shot settings-manual-online
keys "$SETTINGS" ctrl+Tab ctrl+Tab ctrl+Tab   # Manual > Updates > Your game > Picture
[ "$MODS" = 1 ] && keys "$SETTINGS" ctrl+Tab    # with Mods between Updates and Your game
# An Alt letter for a box on another page switches to that page, then acts (from Picture).
keys "$SETTINGS" alt+o; shot settings-alt-o-sound
keys "$SETTINGS" alt+e; shot settings-cybrid-shop
keys "$SETTINGS" alt+c; shot settings-cybrid-both
keys "$SETTINGS" alt+r; shot settings-cybrid-recommended
keys "$SETTINGS" alt+e alt+c alt+e; shot settings-cybrid-shop-off
# A bad volume: Save shows the warning on the Sound page, then the focus is in the volume box.
keys "$SETTINGS" alt+v ctrl+a; xdotool type --delay 50 500; pause 0.5
keys "$SETTINGS" ctrl+Tab alt+s; shot settings-bad-volume-box
xdotool key Return; pause 1; shot settings-bad-volume-sound
keys "$SETTINGS" Escape
fi
if [ "$MODS" = 1 ]; then
  has "$SETTINGS" && keys "$SETTINGS" Escape; wait_for 20 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1" || true
  ST="$C/Games/CyberStorm/game/settings.toml"; rm -f "$ST"
  # The Mods page, last of the tabs: Ctrl+Shift+Tab from Your game; the focus stays on the tabs.
  keys "$WELCOME" alt+s; wait_for 20 has "$SETTINGS"
  keys "$SETTINGS" ctrl+shift+Tab; shot settings-mods-all
  if [ "$FIXTURE" = 1 ]; then
  # Each group in turn with Down from the list (Tab takes the focus there from the tabs).
  keys "$SETTINGS" Tab; shot settings-mods-walk-01
  for g in balance tweaks quality-of-life time-savers; do keys "$SETTINGS" Down; shot "settings-mods-$g"; done
  # All mods, then the pane's last control: Shift+Tab from the list to the tabs, then on round the
  # cycle backwards (Cancel, Save, Use recommended settings) to it, which scrolls it into view.
  keys "$SETTINGS" Home shift+Tab shift+Tab shift+Tab shift+Tab shift+Tab; shot settings-mods-all-focus-last
  # Then the mouse wheel over the pane, to the content's very end (the last mod's note).
  eval "$(xdotool search --name "^$SETTINGS\$" | tail -1 | xargs xdotool getwindowgeometry --shell)"
  xdotool mousemove --window "$WINDOW" $((WIDTH * 64 / 100)) $((HEIGHT * 55 / 100)); pause 0.5
  xdotool click --repeat 20 --delay 50 5; shot settings-mods-all-end; xdotool mousemove 0 0
  # The keyboard walk: back to the tabs, Tab to the list, Quality of life, then Tab round.
  # (leaving the page and coming back puts the focus on the page's first stop, the list)
  keys "$SETTINGS" ctrl+shift+Tab ctrl+Tab Home Down Down Down; shot settings-mods-walk-02
  for i in $(seq -w 3 12); do keys "$SETTINGS" Tab; shot "settings-mods-walk-$i"; done
  # From the tabs back to the Movement-cost minimap's box (Shift+Tab: Cancel, Save, Use
  # recommended, Points to next rank, the minimap's list, its box), then Space unticks it.
  keys "$SETTINGS" shift+Tab shift+Tab shift+Tab shift+Tab shift+Tab shift+Tab space; shot settings-mods-unticked
  # Extra battle music's own tick box (Shift+Tab twice: Extra battle music's setting), ticked.
  keys "$SETTINGS" shift+Tab space; shot settings-mods-changed
  keys "$SETTINGS" alt+s
  wait_for 120 bash -c "! xdotool search --name '^$SETTINGS\$' >/dev/null 2>&1" && echo "Save closed Settings" || echo "Settings is still open after Save"
  echo "settings.toml after Save:"; tr -d '\r' < "$ST" 2>/dev/null | sed 's/^/   | /' || echo "   (no settings.toml)"
  # A settings.toml with a mistake in it: never written, the defaults offered.
  printf '[qol_minimap_costs\nenabled = fals\n' > "$ST"; before=$(sha256sum "$ST")
  keys "$WELCOME" alt+s; wait_for 20 has "$SETTINGS"
  keys "$SETTINGS" ctrl+shift+Tab; shot settings-mods-broken
  keys "$SETTINGS" Tab space; pause 1; shot settings-mods-broken-ask
  xdotool key Escape; pause 1.5
  [ "$(sha256sum "$ST")" = "$before" ] && echo "Cancel left the broken settings.toml as it was" || echo "Cancel CHANGED the broken settings.toml"
  keys "$SETTINGS" space; pause 1; xdotool key Return; pause 1.5; shot settings-mods-broken-fixed
  echo "settings.toml after Use recommended settings on the broken file (first lines):"; tr -d '\r' < "$ST" | head -8 | sed 's/^/   | /'
  keys "$SETTINGS" Escape
  else
    # A real build: its mods as they are, then Tab to the list and to the first mod.
    keys "$SETTINGS" Tab; shot settings-mods-real-list
    keys "$SETTINGS" Tab; shot settings-mods-real-first
    keys "$SETTINGS" Escape
  fi
fi
wineserver -k 2>/dev/null; pause 1
rm -rf "$C/Games" "$DATA"
set_dpi 96
echo "shots in $out"
