#!/usr/bin/env bash
# remove-test.sh - prove Remove undoes everything Revival did and nothing else (design leg 6,
# D6.7), end to end under Wine, with no person at the keyboard.
#
# Usage: DISPLAY=:96 tools/remove-test.sh
#        DISPLAY=:96 INSTALL_EXE=<an earlier CyberStormRevival.exe> tools/remove-test.sh
#   With INSTALL_EXE, steps 2 to 4 run that earlier build and step 5 quits it and removes with the
#   current build: a player who installed with an older release must be able to uninstall with a
#   newer one.
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), a built
#   target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe, a virtual screen with a window
#   manager on $DISPLAY (Xvfb plus openbox: keyboard focus needs one), xdotool and ImageMagick.
#   Refuses to run over an existing Revival install in the prefix (move it aside first).
# Steps:
#   1. Snapshot every file on the prefix's C: (except C:\windows and the Temp folder) and HKCU.
#   2. Start Revival; with the current build, first press Game manual (Alt+G), which before any
#      install writes the bundled help copy into AppData\Local\CyberStormRevival\manual (design
#      leg 22), so step 6 proves Remove takes it away; then install from D: into
#      C:\Games\CyberStorm (C:\Games does not exist yet, so Revival must create and record it), No
#      on the update page (no download), and Finish with the desktop-shortcut box left ticked.
#   3. Make a problem report (a zip on the Desktop), the one way a player reaches it: the game
#      stops with an error code, so a stand-in CSTORM.exe that exits with 3 is played, Report a
#      problem pressed on the screen that follows, and the real CSTORM.exe put back.
#   4. Put a saved game (l5save.cbs) and a player's own file (my-notes.txt) in the game folder.
#   5. Remove, keeping saved games; Revival then quits.
#   6. Snapshot again. Pass when the only differences are the kept save in
#      Documents\CyberStorm saved games and the player's file, left in C:\Games\CyberStorm\game
#      with the folders that hold it, and the registry is unchanged.
# Screenshots of the Remove dialog and its closing message go to $SHOTS (remove-*.png).
# Exit: 0 pass; 1 a check failed; 2 bad set-up.
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export WINEPREFIX=${WINEPREFIX:-$HOME/games/cyberstorm/wineprefix} WINEDEBUG=${WINEDEBUG:--all}
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
SHOTS=${SHOTS:-$HOME/games/cyberstorm/shots}
C="$WINEPREFIX/drive_c"; U="$C/users/$USER"
# The first screen, by its title. The version in it is optional here because INSTALL_EXE may be
# an earlier build, from before the title carried it (2026-11-24).
WELCOME="MissionForce: CyberStorm Revival( [0-9]+\\.[0-9]+\\.[0-9]+)?"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
fail=0
# pause N: wait N seconds (bash's sleep can return at once on some Linux hosts).
pause() { python3 -c "import time; time.sleep($1)"; }
ok()  { echo "   ok   $1"; }
bad() { echo "   FAIL $1"; fail=1; }

# Wait up to $1 seconds for the command in $2.. to succeed.
wait_for() {
  local secs=$1; shift
  for _ in $(seq "$secs"); do "$@" >/dev/null 2>&1 && return 0; pause 1; done
  return 1
}
# Focus the window titled exactly $1 (waiting up to 60 s for it), then press keys $2...
keys() {
  local title=$1; shift
  wait_for 60 xdotool search --name "^$title\$" || { echo "no window titled $title"; return 1; }
  xdotool search --name "^$title\$" | tail -1 | xargs -I{} xdotool windowactivate --sync {} 2>/dev/null || true
  pause 0.5
  xdotool key --delay 200 "$@"
  pause 1
}
# A snapshot: every path on C: (not Windows itself or Temp), then HKCU without Wine's bookkeeping.
snap() {
  (cd "$C" && find . -mindepth 1 \( -path ./windows -o -path "./users/$USER/AppData/Local/Temp" \) -prune -o ! -name '*.desktop' -print | LC_ALL=C sort) > "$work/$1.files"
  wine regedit /E "$work/$1.reg" 'HKEY_CURRENT_USER' >/dev/null 2>&1
  iconv -f UTF-16LE -t UTF-8 "$work/$1.reg" 2>/dev/null | tr -d '\r' | grep -v -E '^#time=|^"(LastWriteTime|ShellState|MRUList)' > "$work/$1.keys" || true
}

echo "== 1. snapshot before"
# Any Revival folder (even just the logs a plain start leaves) would be removed by the test's
# Remove and show up as a difference, so the prefix must have none.
[ ! -e "$U/AppData/Local/CyberStormRevival" ] || { echo "Revival's folder AppData\\Local\\CyberStormRevival is already in the prefix; run Remove or move it aside first"; exit 2; }
[ ! -e "$C/Games" ] || { echo "C:\\Games already exists in the prefix; remove it first"; exit 2; }
mkdir -p "$SHOTS"
wineserver -k 2>/dev/null || true; pause 1
snap before

echo "== 2. install into C:\\Games\\CyberStorm and accept the shortcut"
if [ -n "${INSTALL_EXE:-}" ]; then
  [ -f "$INSTALL_EXE" ] || { echo "INSTALL_EXE names $INSTALL_EXE, which does not exist"; exit 2; }
  echo "   installing with the earlier build $INSTALL_EXE"
  LAUNCHER="$INSTALL_EXE" bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
else
  bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
  keys "$WELCOME" alt+g
  wait_for 20 test -s "$U/AppData/Local/CyberStormRevival/manual/METALSTO.chm" && ok "Game manual before any install wrote the bundled help copy" || bad "no bundled help copy in AppData\\Local\\CyberStormRevival\\manual"
  pause 3
  # Close the help window it opened (this prefix's only: tools/prefix-pids.sh).
  for p in $(bash "$CRATE/tools/prefix-pids.sh" 'hh\.exe .*ms-its:' || true); do kill "$p" 2>/dev/null || true; done
  pause 1
fi
keys "$WELCOME" alt+i
keys "Install CyberStorm" Return        # the CD, the only source: Next
pause 1; xdotool key ctrl+a
xdotool type --delay 40 'C:\Games\CyberStorm'
pause 1; xdotool key Return             # Next
pause 1.5; xdotool key Up; pause 0.5; xdotool key alt+i   # No, Install
wait_for 180 test -f "$C/Games/CyberStorm/launcher.toml" && ok "installed" || bad "the install did not finish"
pause 3; keys "Install CyberStorm" Return   # Finish, with the shortcut box ticked
wait_for 20 test -f "$U/Desktop/MissionForce CyberStorm Revival.lnk" && ok "desktop shortcut made" || bad "no desktop shortcut"
grep -q -i 'Games' "$U/AppData/Local/CyberStormRevival/created.toml" && ok "C:\\Games recorded as made by Revival" || bad "C:\\Games not recorded"
# The offline help (design leg 20): the four files install step 11 writes and the disc's viewer
# kept as MVIEWER2.EXE.orig, so step 6 proves Remove takes all five away. Checked only when this
# build carries the help (the launcher holds the opener's version text).
HELP_NAMES="METALSTO.chm MVIEWER2.EXE RBXIT-HELP-LICENSE.txt RBXIT-HELP-README.txt MVIEWER2.EXE.orig"
if python3 -I -c 'import sys; sys.exit("CyberStorm Revival help opener".encode("utf-16-le") not in open(sys.argv[1],"rb").read())' "${INSTALL_EXE:-${LAUNCHER:-$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe}}"; then
  HELP_BUILD=1; miss=""
  for f in $HELP_NAMES; do [ -s "$C/Games/CyberStorm/game/MANUAL/$f" ] || miss+=" $f"; done
  [ -z "$miss" ] && ok "the five help files are in game\\MANUAL" || bad "help files missing from game\\MANUAL:$miss"
else
  HELP_BUILD=0; echo "   note this build carries no offline help; the MANUAL help files are not checked"
fi

echo "== 3. problem report, after a game that stopped with an error"
g="$C/Games/CyberStorm/game/CSTORM.exe"
printf 'int main(void) { return 3; }\n' > "$work/exit3.c"
x86_64-w64-mingw32-gcc -o "$work/exit3.exe" "$work/exit3.c"
cp "$g" "$work/CSTORM.exe.real"; cp "$work/exit3.exe" "$g"
# Put the real CSTORM.exe back even if a step below fails, before $work is deleted.
trap '[ -f "$work/CSTORM.exe.real" ] && cp "$work/CSTORM.exe.real" "$g"; rm -rf "$work"' EXIT
keys "$WELCOME" alt+p
pause 5
keys "$WELCOME" alt+r
keys "Report a problem" alt+c
wait_for 30 compgen -G "$U/Desktop/report-*.zip" && ok "report zip on the Desktop" || bad "no report zip"
xdotool key Escape; pause 1
cp "$work/CSTORM.exe.real" "$g"; trap 'rm -rf "$work"' EXIT

echo "== 4. a saved game and a player's own file"
printf 'save' > "$C/Games/CyberStorm/game/l5save.cbs"
printf 'my own notes' > "$C/Games/CyberStorm/game/my-notes.txt"

echo "== 5. Remove, keeping saved games"
if [ -n "${INSTALL_EXE:-}" ]; then
  # Quit the earlier build and start the current one, as a player updating Revival would.
  keys "$WELCOME" alt+q
  wait_for 30 bash -c '! bash "$0" "^([a-z]:\\\\.*)?CyberStormRevival\\.exe" >/dev/null' "$CRATE/tools/prefix-pids.sh" || true
  wineserver -w 2>/dev/null || true
  bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
  wait_for 60 xdotool search --name "^$WELCOME\$" && ok "the current build started over the earlier install" || bad "the current build did not start"
  pause 3
fi
keys "$WELCOME" alt+u
wait_for 20 xdotool search --name "^Uninstall CyberStorm\$" || bad "no Remove dialog"
import -window root "$SHOTS/remove-dialog.png"
keys "Uninstall CyberStorm" alt+u
pause 3; import -window root "$SHOTS/remove-done.png"
xdotool key Return
wait_for 30 bash -c '! bash "$0" "^([a-z]:\\\\.*)?CyberStormRevival\\.exe" >/dev/null' "$CRATE/tools/prefix-pids.sh" && ok "Revival quit after Remove" || bad "Revival still running"
wineserver -w 2>/dev/null || true

echo "== 6. snapshot after, compared with before"
snap after
expected=$(printf '%s\n' \
  ./Games ./Games/CyberStorm ./Games/CyberStorm/game ./Games/CyberStorm/game/my-notes.txt \
  "./users/$USER/Documents/CyberStorm saved games" "./users/$USER/Documents/CyberStorm saved games/l5save.cbs" | LC_ALL=C sort)
added=$(LC_ALL=C comm -13 "$work/before.files" "$work/after.files")
gone=$(LC_ALL=C comm -23 "$work/before.files" "$work/after.files")
if [ "$added" = "$expected" ] && [ -z "$gone" ]; then
  ok "files: only the kept save and the player's own file remain"
else
  bad "files differ from what was expected"
  echo "        added:";   echo "$added" | sed 's/^/          /'
  echo "        removed:"; echo "$gone"  | sed 's/^/          /'
fi
if [ "$HELP_BUILD" = 1 ]; then
  left=""; for f in $HELP_NAMES; do [ -e "$C/Games/CyberStorm/game/MANUAL/$f" ] && left+=" $f"; done
  [ -z "$left" ] && ok "Remove took the five help files away" || bad "help files left after Remove:$left"
fi
[ "$(cat "$C/Games/CyberStorm/game/my-notes.txt" 2>/dev/null)" = "my own notes" ] && ok "the player's file is untouched" || bad "the player's file changed"
if diff -q "$work/before.keys" "$work/after.keys" >/dev/null; then ok "registry: as it was"
else bad "registry differs:"; diff "$work/before.keys" "$work/after.keys" | sed 's/^/        /' | head -40 || true; fi

# On a pass, take away what the test itself left (the kept save and the player's file) so the
# next run starts clean; on a failure, leave everything for a look.
if [ $fail -eq 0 ]; then
  rm -f "$C/Games/CyberStorm/game/my-notes.txt" "$U/Documents/CyberStorm saved games/l5save.cbs"
  rmdir "$C/Games/CyberStorm/game" "$C/Games/CyberStorm" "$C/Games" "$U/Documents/CyberStorm saved games"
fi
[ $fail -eq 0 ] && echo "remove-test: pass" || echo "remove-test: FAILED"
exit $fail
