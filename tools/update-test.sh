#!/usr/bin/env bash
# update-test.sh - prove Sierra's optional 1.1 update and the GOG source end to end under Wine
# with no person at the keyboard, at the level of the files Revival
# writes. Modelled on remove-test.sh.
#
# Usage: DISPLAY=:96 [CYBERSTORM_GOG=<GOG folder>] tools/update-test.sh
#   Needs the lane prefix from `tools/wine-lane.sh setup` (disc on D:), Wine's own desktop OFF
#   (`tools/wine-lane.sh desktop off`; keys reach each dialog under openbox after windowactivate),
#   a built target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe, a virtual screen of
#   1920 x 1080 with a window manager on $DISPLAY (Xvfb plus openbox), xdotool, internet access
#   for the download, and an unpacked or installed GOG copy (never in the repo) in CYBERSTORM_GOG,
#   default $CYBERSTORM_GAME_DIR/gog. Refuses to run over an existing Revival install or GOG folder in the prefix.
# Steps (each check prints ok or FAIL):
#   1. Install from D: into C:\Games\CyberStorm, answering nothing on the update page (so its
#      default, Yes, is proved) and with no file on hand:
#      Revival downloads CSTORM11.EXE, no new process appears while it applies the update (so
#      Sierra's cspat11.exe never runs), pristine\update-1.10\manifest.sha256 lists 26 files whose
#      hashes equal src/update.rs, no SIGSINST.EXE exists anywhere, launcher.toml says 1.10a-en,
#      and game\CSTORM.exe is the pinned 1.10 build (sharp, music on).
#   2. A downloaded file with one flipped byte is refused and downloaded again.
#   3. "I already have the file": the download is deleted and the player's copy is picked in the
#      file dialog; the install log says the player's file was used.
#   4. Installing again with No chosen on the update page: the layer and the update's own files go, and
#      game\CSTORM.exe is the 1.00 reference build again.
#   5. The GOG source: the copy is placed in C:\GOG Games\MissionForce CyberStorm with a root save
#      and a dummy uninstaller, and GOG's registry value written as a 32-bit installer writes it;
#      Revival lists it first and chooses it, and asks no update question; the install is
#      gog-1.1-en with the pinned GOG build; the
#      pristine copy holds none of GOG's own files or the save; GOG's three tracks are in place.
#   6. Remove, keeping saved games: Revival's folders and the download are gone, and the GOG
#      folder's hash list equals the one taken before step 5.
#   With a build that carries the mod layer (LAUNCHER names it), after
#   every install: injector.dll and mods\revival.txt are in game\, the record's game_sha256 is the
#   SHA-256 of the game program on disk and its edition is the installed one; after steps 1 and 5,
#   Play starts the game with no "Mods" message and mods.log saying the program is the one Revival
#   built (screenshots $SHOTS/update-110-game.png and update-gog-game.png, default
#   $REVIVAL_RUN_DIR/update-shots). A build without it prints a note for each and skips them.
# The in-game checks of the same run were made by hand on 2026-11-18 (screenshots kept by the
# maintainer): Help > About reads 1.10A; load and save through the game's file dialogs on the 1.10 and
# the GOG build; the Special menu at the Herc Base; the GOG build with music off starting with
# _inmm.dll deleted; and GOG's own unpatched game shrinking Wine's desktop to 800 x 600 while
# Revival's GOG build leaves it at 1920 x 1080.
# Save and load on the 1.10 and GOG builds are automated since 2026-11-27 by tools/save-test.sh.
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=game-dir.sh
source "$(dirname "${BASH_SOURCE[0]}")/game-dir.sh"
export WINEDEBUG=${WINEDEBUG:--all}
: "${DISPLAY:?set DISPLAY to a virtual screen with a window manager, e.g. DISPLAY=:96}"
CYBERSTORM_GOG=$GAME_GOG   # the GOG copy: CYBERSTORM_GOG, else $CYBERSTORM_GAME_DIR/gog
C="$WINEPREFIX/drive_c"; U="$C/users/$USER"; G="$C/Games/CyberStorm"
# The first screen, by its title: the name and the version (the maintainer, 2026-11-24).
WELCOME="MissionForce: CyberStorm Revival [0-9]+\\.[0-9]+\\.[0-9]+"
GOG="$C/GOG Games/MissionForce CyberStorm"; DL="$U/AppData/Local/CyberStormRevival/downloads"
revival_run_dir
SHOTS=${SHOTS:-$REVIVAL_RUN_DIR/update-shots}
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
# Focus the window titled exactly $1 (waiting up to 60 s for it), then press keys $2...
keys() {
  local title=$1; shift
  wait_for 60 xdotool search --name "^$title\$" || { echo "no window titled $title"; return 1; }
  xdotool search --name "^$title\$" | tail -1 | xargs -I{} xdotool windowactivate --sync {} 2>/dev/null || true
  pause 0.5
  [ $# -eq 0 ] || xdotool key --delay 200 "$@"
  pause 1
}
sha() { sha256sum "$1" 2>/dev/null | cut -d' ' -f1; }
# The Windows .exe names running in this prefix, one per line: only processes whose environment
#   names our WINEPREFIX count, so another lane's Wine programs on the same host are not seen
#   (2026-12-07: a second test run's r7.exe failed this check).
exes() {
  local p
  for p in $(pgrep -f -i '\.exe' || true); do
    tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qxF "WINEPREFIX=$WINEPREFIX" || continue
    tr '\0' ' ' < "/proc/$p/cmdline" 2>/dev/null; echo
  done | grep -i -o '[^\\/ ]*\.exe' | tr 'A-Z' 'a-z' | sort -u
}
# install UPDATE_KEYS...: open Install, take the first source (Next), set the folder (Next, or
# Install when the source asks no update question), press the given keys on the update page,
# Install, wait for the install, then leave the Done page with Esc (no shortcut) and wait for
# Welcome again. Alt+I on a page with no Install button does nothing.
install() {
  local before; before=$(stat -c %Y "$G/install.log" 2>/dev/null || echo 0)
  keys "$WELCOME" alt+i
  keys "Install CyberStorm" Return
  pause 1; xdotool key ctrl+a
  xdotool type --delay 40 'C:\Games\CyberStorm'
  exes > "$work/procs-before"
  pause 1; xdotool key Return
  pause 1.5
  [ $# -gt 0 ] && xdotool key --delay 300 "$@"
  pause 0.5; xdotool key alt+i
  for _ in $(seq 240); do
    exes >> "$work/procs-during"
    [ "$(stat -c %Y "$G/install.log" 2>/dev/null || echo 0)" != "$before" ] && break
    pause 1
  done
  pause 3; keys "Install CyberStorm" Escape    # the Done page, no shortcut
  pause 2
}

# The pinned builds, sharp with the default options (1.00: tests/install_pure.rs; all three recorded
# 2026-12-08 by the unit tests when patch M1 was retired; before that 2026-12-04, with
# group F (Y1 to Y5 and Y7), defeat record and parts lock on the fit zoom).
EXE_110_F1="1c0e2d5e1fd82a7d804963e8245f80c164859b8bdda19c8b359ca584d1c905fa"
EXE_100_F1="e84cc7784e4f4b774cb4b0f3e682cc5f6388af8cc0822c97babba1a40c10d41a"
# GOG: the build carrying the offline help, with G3 (added 2026-12-08); the
# build without it is d98e0b36... (tests/install_pure.rs pins both).
EXE_GOG_F1="0599c17267f6c93179dbc7cbb56e5877129abd7d6cfe9b24a01865a2313add83"
UPDATE_SHA="31535714508f04002fe8f8d0268fb6f17483f2aa723ade34a8caff9b48ad2c30"

# help_files WHEN GOG: the offline help in game\MANUAL: the help file, Revival's
#   help opener (a 64-bit program), its licence and note, and (not on GOG, which ships no viewer)
#   the disc's 16-bit viewer kept as MVIEWER2.EXE.orig. Checked only when this build carries the
#   help (the launcher holds the opener's version text), else noted.
help_files() {
  local m="$G/game/MANUAL" f
  if ! python3 -I -c 'import sys; sys.exit("CyberStorm Revival help opener".encode("utf-16-le") not in open(sys.argv[1],"rb").read())' "${LAUNCHER:-$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe}"; then
    echo "   note $1: this build carries no offline help; the MANUAL files are not checked"; return
  fi
  for f in METALSTO.chm MVIEWER2.EXE RBXIT-HELP-LICENSE.txt RBXIT-HELP-README.txt; do
    [ -s "$m/$f" ] || { bad "$1: no MANUAL\\$f"; return; }
  done
  python3 -I -c 'import sys; b=open(sys.argv[1],"rb").read(); o=int.from_bytes(b[0x3c:0x40],"little"); sys.exit(b[o:o+6]!=b"PE\0\0\x64\x86")' "$m/MVIEWER2.EXE" \
    || { bad "$1: MANUAL\\MVIEWER2.EXE is not Revival's 64-bit opener"; return; }
  if [ "$2" = gog ]; then
    [ ! -e "$m/MVIEWER2.EXE.orig" ] || { bad "$1: GOG has an MVIEWER2.EXE.orig"; return; }
  else
    python3 -I -c 'import sys; b=open(sys.argv[1],"rb").read(); o=int.from_bytes(b[0x3c:0x40],"little"); sys.exit(b[o:o+2]!=b"NE")' "$m/MVIEWER2.EXE.orig" \
      || { bad "$1: no 16-bit MVIEWER2.EXE.orig"; return; }
  fi
  ok "$1: the offline help is in MANUAL (help file, opener, licence, note$([ "$2" = gog ] || echo ', the disc viewer kept as .orig'))"
}

# The mod layer. Checked only when this build carries the loader: the
# launcher then holds a line of the loader's own log text (detected as tools/remove-test.sh does).
# A build with the loader writes a game program with one more section, so its pinned hashes are
# the _ML ones below; a build without it is held to the _F1 ones above.
LAYER_EXE=${LAUNCHER:-$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe}
if [ "$(grep -c -a -F 'the mods are off, because' "$LAYER_EXE" || true)" != 0 ]; then LAYER_BUILD=1; else LAYER_BUILD=0; fi
# The pinned builds with the loader's import (section .lncm, 1 MB stack), recorded 2026-12-17 by
# this test with loader build a341abce...; each is its _F1 build byte for byte from offset 0x400
# to the new section (compared that day). The program names the loader, not its bytes, so a new
# loader build leaves these as they are.
EXE_110_ML="b9fcf4f30ca9fdb813d87b734e215ec7eacc05d74ee89855358661ef7dc1706d"
EXE_100_ML="a73e3b5fe207406ba5a52c57a8d889861f194e1a3de3c7891be1a627b87a92c7"
EXE_GOG_ML="089d9603c99e03148c6b5a4c7f35de0d4085f802ed231ce93edb50e5670e83a2"
if [ "$LAYER_BUILD" = 1 ]; then PIN_110=$EXE_110_ML; PIN_100=$EXE_100_ML; PIN_GOG=$EXE_GOG_ML; else PIN_110=$EXE_110_F1; PIN_100=$EXE_100_F1; PIN_GOG=$EXE_GOG_F1; fi
# game_exe: the game program in game\ (CSTORM.exe; GOG's own name is CSTORM.EXE, one file under Wine).
game_exe() { find "$G/game" -maxdepth 1 -iname cstorm.exe; }
# layer_files WHEN EDITION: injector.dll and mods\revival.txt are in game\, the record's
#   game_sha256 is the SHA-256 of the game program on disk, and its edition line is EDITION.
layer_files() {
  [ "$LAYER_BUILD" = 1 ] || { echo "   note $1: this build carries no mod layer; its files are not checked"; return; }
  local exe rec="$G/game/mods/revival.txt"
  exe=$(game_exe)
  [ "$(echo "$exe" | grep -c .)" = 1 ] || { bad "$1: not exactly one game program in game\\: $exe"; return; }
  [ -s "$G/game/injector.dll" ] && [ -s "$rec" ] && ok "$1: the mod loader and Revival's record are in the game folder" || { bad "$1: no injector.dll or no mods\\revival.txt"; return; }
  tr -d '\r' < "$rec" | grep -qxF "game_sha256 = $(sha "$exe")" && ok "$1: the record holds the SHA-256 of the game program on disk" || bad "$1: the record's game_sha256 is not the program's ($(sha "$exe"))"
  tr -d '\r' < "$rec" | grep -qxF "edition = $2" && ok "$1: the record's edition is $2" || bad "$1: the record's edition is not $2: $(tr -d '\r' < "$rec" | grep '^edition' || true)"
}
# layer_play WHEN SHOT: Play starts the game; the loader writes mods.log saying it recognised the
#   program, shows no "Mods" message, and the game is still running 10 seconds later (screenshot
#   $SHOTS/update-SHOT.png). Then this prefix's Wine is stopped and Revival started again.
layer_play() {
  [ "$LAYER_BUILD" = 1 ] || { echo "   note $1: this build carries no mod layer; Play is not checked"; return; }
  local gpid="" log="$G/game/mods.log"
  rm -f "$log"   # the loader begins it again at every start; gone first, so this start wrote it
  keys "$WELCOME" alt+p
  for _ in $(seq 60); do gpid=$(bash "$CRATE/tools/prefix-pids.sh" '^([a-z]:\\.*)?cstorm\.exe' | head -1 || true); [ -n "$gpid" ] && break; pause 1; done
  # The window by the game's process, not its title (the title is padded with blanks).
  wait_for 120 bash -c "xdotool search --onlyvisible --pid '${gpid:-0}' >/dev/null 2>&1" && ok "$1: Play started the game and its window came up" || bad "$1: no game window (process ${gpid:-none})"
  wait_for 30 test -s "$log" && ok "$1: the loader wrote mods.log" || bad "$1: no mods.log after Play"
  pause 10
  [ -n "$gpid" ] && kill -0 "$gpid" 2>/dev/null && ok "$1: the game is still running 10 seconds later" || bad "$1: the game ended"
  mkdir -p "$SHOTS"; import -window root "$SHOTS/update-$2.png" 2>/dev/null && echo "   shot $SHOTS/update-$2.png"
  ! xdotool search --name '^Mods$' >/dev/null 2>&1 && ok "$1: no Mods message" || bad "$1: the loader showed a Mods message"
  grep -q -F "The game program is the one Revival built" "$log" && ok "$1: mods.log says the game program is the one Revival built" || { bad "$1: mods.log is not as expected:"; sed 's/^/        | /' "$log" || true; }
  wineserver -k 2>/dev/null || true; pause 2
  bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
  wait_for 60 xdotool search --name "^$WELCOME\$" || bad "$1: Revival did not start again after the game"
  pause 3
}

echo "== 0. set-up"
[ ! -e "$U/AppData/Local/CyberStormRevival" ] || { echo "Revival's data folder is already in the prefix; run Remove or move it aside first"; exit 2; }
[ ! -e "$C/Games" ] && [ ! -e "$C/GOG Games" ] || { echo "C:\\Games or C:\\GOG Games already exists in the prefix; remove it first"; exit 2; }
game_copy_ready gog || exit 2
# The table of the update's outputs, from the source of truth.
grep -o 'out("[^"]*", Kind::[A-Za-z]*, [0-9_]*, "[0-9a-f]*")' "$CRATE/src/update.rs" \
  | sed -E 's/out\("([^"]*)".*"([0-9a-f]{64})"\)/\2  \1/' | sed 's/\\\\/\\/g' | grep -v -i 'SIGSINST' | tr 'A-Z' 'a-z' | sort > "$work/expected-layer"
[ "$(wc -l < "$work/expected-layer")" = 26 ] || { echo "could not read the 26 kept outputs from src/update.rs"; exit 2; }
wineserver -k 2>/dev/null || true; pause 1
bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1

echo "== 1. install with Sierra's update (the default), downloaded"
install
grep -q 'edition = "1.10a-en"' "$G/launcher.toml" && ok "edition 1.10a-en" || bad "edition: $(grep edition "$G/launcher.toml")"
[ "$(sha "$DL/CSTORM11.EXE")" = "$UPDATE_SHA" ] && ok "CSTORM11.EXE downloaded and kept" || bad "no verified download"
grep -q 'note:   downloaded https://archive.org' "$G/install.log" && ok "the log says it was downloaded" || bad "the log does not say downloaded"
new=$(LC_ALL=C comm -13 <(sort -u "$work/procs-before") <(sort -u "$work/procs-during") || true)
[ -z "$new" ] && ok "no new process while installing (Sierra's patcher never ran)" || bad "new processes: $new"
tr -d '\r' < "$G/pristine/update-1.10/manifest.sha256" | tr 'A-Z' 'a-z' | sort > "$work/layer"
diff -q "$work/layer" "$work/expected-layer" >/dev/null && ok "the update layer lists the 26 files with Sierra's hashes" || bad "the layer manifest differs from src/update.rs"
[ -z "$(find "$G" -iname 'sigsinst*')" ] && ok "no SIGSINST.EXE anywhere" || bad "SIGSINST.EXE was written"
[ "$(sha "$G/game/CSTORM.exe")" = "$PIN_110" ] && ok "game\\CSTORM.exe is the pinned 1.10 build" || bad "game\\CSTORM.exe $(sha "$G/game/CSTORM.exe")"
help_files "1.10" disc
layer_files "1.10" 1.10a-en
layer_play "1.10" 110-game
[ ! -e "$U/Desktop/MissionForce CyberStorm Revival.lnk" ] && ok "no shortcut when the Done page is left with Esc" || bad "a shortcut was made"

echo "== 2. a damaged download is refused and fetched again"
printf '\x00' | dd of="$DL/CSTORM11.EXE" bs=1 seek=1000 conv=notrunc 2>/dev/null
rm -rf "$G/pristine/update-1.10"   # an intact layer is reused without the file, so take it away
install
[ "$(sha "$DL/CSTORM11.EXE")" = "$UPDATE_SHA" ] && ok "the damaged file was replaced by a good download" || bad "the download is still damaged"
grep -q 'edition = "1.10a-en"' "$G/launcher.toml" && ok "still 1.10a-en" || bad "edition changed"
layer_files "1.10 again" 1.10a-en

echo "== 3. I already have the file"
cp "$DL/CSTORM11.EXE" "$work/mine.exe"; rm -f "$DL/CSTORM11.EXE"
rm -rf "$G/pristine/update-1.10"   # so the step must apply again (a rebuild would refuse a broken layer)
keys "$WELCOME" alt+i
keys "Install CyberStorm" Return
pause 1; xdotool key ctrl+a
xdotool type --delay 40 'C:\Games\CyberStorm'
pause 1; xdotool key Return; pause 1.5
xdotool key alt+a
keys "Pick your copy of Sierra's CSTORM11.EXE"
xdotool type --delay 30 "Z:$(echo "$work/mine.exe" | tr / '\\')"
xdotool key Return; pause 2
before=$(stat -c %Y "$G/install.log")
keys "Install CyberStorm" alt+i
wait_for 240 bash -c "[ \"\$(stat -c %Y '$G/install.log')\" != '$before' ]" || bad "the install did not finish"
pause 3; keys "Install CyberStorm" Escape; pause 2
grep -q "note:   used the player's own file" "$G/install.log" && ok "the player's file was used" || bad "the log does not name the player's file"
[ "$(sha "$DL/CSTORM11.EXE")" = "$UPDATE_SHA" ] && [ -f "$work/mine.exe" ] && ok "copied, and the player's copy left where it was" || bad "copy wrong"
layer_files "the player's file" 1.10a-en

echo "== 4. No on the update page: back to 1.00"
install Up
grep -q 'edition = "1.00a-en"' "$G/launcher.toml" && ok "edition 1.00a-en" || bad "edition: $(grep edition "$G/launcher.toml")"
[ ! -e "$G/pristine/update-1.10" ] && ok "the update layer is gone" || bad "the update layer is still there"
[ ! -e "$G/game/DOC" ] && [ ! -e "$G/game/PATCH.TXT" ] && ok "the update's own files left the game folder" || bad "update files left behind"
[ "$(sha "$G/game/CSTORM.exe")" = "$PIN_100" ] && ok "game\\CSTORM.exe is the 1.00 reference build" || bad "game\\CSTORM.exe $(sha "$G/game/CSTORM.exe")"
help_files "1.00" disc
layer_files "1.00" 1.00a-en

echo "== 5. the GOG copy, found by itself"
keys "$WELCOME" alt+q; pause 3; wineserver -k 2>/dev/null || true; pause 1
mkdir -p "$GOG"; cp -a "$CYBERSTORM_GOG/." "$GOG/"
printf 'a save' > "$GOG/MYGAME.CBS"; printf 'MZ dummy' > "$GOG/unins000.exe"
(cd "$GOG" && find . -type f -exec sha256sum {} + | sort -k2) > "$work/gog-before"
wine reg add 'HKLM\SOFTWARE\GOG.com\Games\2099484877' /v path /d 'C:\GOG Games\MissionForce CyberStorm' /f /reg:32 >/dev/null
bash "$CRATE/tools/wine-lane.sh" start </dev/null >/dev/null 2>&1
install
grep -q 'edition = "gog-1.1-en"' "$G/launcher.toml" && ok "edition gog-1.1-en (listed first and chosen without browsing)" || bad "edition: $(grep edition "$G/launcher.toml")"
[ "$(sha "$G/game/CSTORM.EXE")" = "$PIN_GOG" ] && ok "game\\CSTORM.EXE is the pinned GOG build" || bad "game\\CSTORM.EXE $(sha "$G/game/CSTORM.EXE")"
help_files "GOG" gog
# G3 (added 2026-12-08): Sierra's first byte of the help routine is back in the installed copy.
[ "$(xxd -s 0x75812 -l 1 -p "$G/game/CSTORM.EXE")" = 53 ] && ok "GOG: the game's help routine starts with Sierra's 53 again (G3)" || bad "GOG: the help routine's first byte is $(xxd -s 0x75812 -l 1 -p "$G/game/CSTORM.EXE"), not 53"
left=$(cd "$G/pristine/CSTORM" && ls -d unins* goggame-* MYGAME.CBS app tmp __redist commonappdata 2>/dev/null || true)
[ -z "$left" ] && ok "none of GOG's own files or the save were copied" || bad "copied: $left"
[ "$(ls "$G/game/MUSIC" 2>/dev/null | grep -c -i '^track0[234]\.ogg$')" = 3 ] && ok "GOG's three music tracks are in place" || bad "music tracks missing"
layer_files "GOG" gog-1.1-en
layer_play "GOG" gog-game

echo "== 6. Remove, keeping saved games"
keys "$WELCOME" alt+u
keys "Uninstall CyberStorm" alt+u
pause 3; xdotool key Return
wait_for 30 bash -c '! bash "$0" "^([a-z]:\\\\.*)?CyberStormRevival\\.exe" >/dev/null' "$CRATE/tools/prefix-pids.sh" || bad "Revival still running"
wineserver -w 2>/dev/null || true
[ ! -e "$C/Games" ] && ok "the install is gone" || bad "C:\\Games is still there"
[ ! -e "$U/AppData/Local/CyberStormRevival" ] && ok "Revival's data folder and the download are gone" || bad "data folder left: $(ls -R "$U/AppData/Local/CyberStormRevival" | head)"
(cd "$GOG" && find . -type f -exec sha256sum {} + | sort -k2) > "$work/gog-after"
diff -q "$work/gog-before" "$work/gog-after" >/dev/null && ok "the GOG folder is exactly as it was" || bad "the GOG folder changed"
# GOG's own program is untouched by Revival's patches, G3 included: its own bytes and its own return.
[ "$(sha "$GOG/CSTORM.EXE")" = b9d950fe3682885943ae1e7fe1b68a1b1e7b9b0c6d44fa426459eb879965b181 ] && [ "$(xxd -s 0x75812 -l 1 -p "$GOG/CSTORM.EXE")" = c3 ] \
  && ok "GOG's own CSTORM.EXE is GOG's bytes (help routine still C3)" || bad "GOG's own CSTORM.EXE is $(sha "$GOG/CSTORM.EXE")"

# On a pass, take away what the test itself put in the prefix.
if [ $fail -eq 0 ]; then
  rm -rf "$C/GOG Games" "$U/Documents/CyberStorm saved games"
  wine reg delete 'HKLM\SOFTWARE\GOG.com' /f /reg:32 >/dev/null 2>&1 || true
fi
[ $fail -eq 0 ] && echo "update-test: pass" || echo "update-test: FAILED"
exit $fail
