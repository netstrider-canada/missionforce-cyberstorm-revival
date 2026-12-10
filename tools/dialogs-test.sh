#!/usr/bin/env bash
# dialogs-test.sh - drive every window the game's menu bar opens, under Wine, with no person at
# the keyboard (design leg 16.2; rows 13 to 19 and 30 to 38 of docs/investigation/leg16-game-coverage.md;
# Help > Contents through patch M1, design leg 17).
#
# Usage: DISPLAY=:96 tools/dialogs-test.sh                            the disc (1.00)
#        DISPLAY=:96 DIALOGS_UPDATE=1 tools/dialogs-test.sh           Sierra's 1.1 update (downloads it)
#        DISPLAY=:96 DIALOGS_GOG=<GOG folder> tools/dialogs-test.sh   a GOG copy
#   Needs what tools/save-test.sh needs (see tools/lane-lib.sh). Screenshots in $SHOTS (default
#   /tmp/revival-dialogs-test), named dialogs-<check>.png. Lines marked "note" record what happened
#   for a person (folders, versions, what Get Help does under Wine); they never fail the run.
# Route and screen positions (read from the running game at 1920 x 1080 under openbox, 2026-11-27):
#   Game menu items sit 30 (Save Game), 47 (Load Game), 73 (Save Herc Configuration), 90 (Load
#   Herc Configuration), 116 (Prefs) and 142 (Exit) px below the game window's top; Base menu
#   (x 116) items 30, 47, 64, 81 (Herc Base, Bioderm Facility, Herc Bay, Herc Command Center); Help
#   items 30 (Get Help), 56 (Contents), 82 (About). Help sits at x 156 on the disc and at x 212 on
#   1.1 and GOG, whose menu bar has a Special menu before it. GOG's Help menu holds About only
#   (at 30): GOG took Get Help and Contents out (seen 2026-11-27 in the walk of check 2, bar-5).
#   Save Herc Configuration is enabled only in Herc Bay > Manage Hercs with a Herc picked (the
#   Herc Upgrade screen); Load Herc Configuration only in Herc Bay > Purchase New Herc, where
#   loading adds the loaded Herc to the list of available Hercs. Prefs writes CSTORM.SET only when the game exits.
# How it keeps its place (2026-11-27, after runs that failed differently each time):
#   - a window counts only when it is visible AND new: each file window is waited for by its
#     title and an id it did not have before, so a window left open by an earlier step is never
#     mistaken for the one just asked for;
#   - text fields are cleared with End, Shift+Home and Delete (Wine's edit field ignores Ctrl+A,
#     so a typed name was appended to the folder path left in the field);
#   - after each group, any file window, Preferences window or teal message box still up is closed
#     and the game is started again when one will not close; the groups that can leave the game in
#     a bad state (the Herc Configuration windows, Prefs and Exit, each forced DLL, Help > Contents,
#     Get Help) each run in a game session of their own.
# Checks (each prints ok or FAIL):
#   1. Help > About opens a window and OK closes it.
#   2. At the base, every menu-bar menu opens (shots for row 13's list), Base > Jump to reaches
#      each place, and the game keeps running.
#   3. Row 33: where Game > Save Game writes a bare file name on first use and after a save
#      elsewhere (noted), and both saves are written.
#   4. The Save window's other buttons: Cancel writes nothing; saving over an existing name replaces
#      it (if a replace prompt comes, No keeps the old file and Yes replaces it; on the disc
#      edition none came, which is noted); New Folder makes a folder; typing a folder changes to it
#      and the save lands there.
#   5. Save Herc Configuration writes a .hrc file of a Herc configuration's size (not a saved game);
#      Load Herc Configuration reads it back. A teal message box from the game is read and fails.
#   6. Prefs: it opens, every page is shown, a change made with OK sticks, a change made with Cancel
#      does not, and CSTORM.SET is still 0xd3 bytes after the game exits.
#   7. Checks 4 and 5 again with the common-dialog lookup forced to fail (D2 in place).
#   8. The negative control: Save Herc Configuration with the lookup forced and D2 taken out must
#      crash, which proves the Herc windows go through the same hook as Save Game.
#   9. MFC's dialog procedure lookup (AfxDlgProc, section 9 of the leg 16 doc) forced to fail with
#      D1 in place: Prefs and About are opened and what happens is noted.
#  10. The installed CSTORM.exe keeps the game's own help command text (leg 17's M1 is retired,
#      design leg 20). Help > Contents (not on GOG, which has no such item, which is noted) runs
#      Revival's help opener, whose test trace (CSR_HELP_TRACE) names contents.htm, and the help
#      viewer (hh.exe) starts on it; no error box. Negative control: with METALSTO.chm moved away,
#      the opener falls back to the web manual: Wine's browser, pointed at a recording script, is
#      asked for exactly credits::MANUAL_URL. Each in its own game session. Whether the game still
#      answers its menu afterwards (Help > About opens) is printed as ok, or as a KNOWN-WINE line
#      that does not fail the run: under Wine the game takes no input once another window has had
#      the foreground (leg 16 section 8.4), which the designer accepted as a Wine-only limit of the
#      test platform (2026-12-08); it is checked separately on Windows 11. The
#      game is started afresh for check 11, so the fault cannot reach it.
#  11. Help > Get Help (F1), last of all, in its own session (noted; not on GOG): under Wine it
#      shows no window and has left the menu bar dead (leg 16 section 8.4), so nothing runs after it.
# Lines marked "KNOWN-WINE" record a known fault of Wine, not of the game or Revival; they never
#   fail the run.
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
# Never edit this script while a run is executing it: bash reads a script as it goes.
# No `set -e`: a window that does not come is a FAIL line with a screenshot, not a silent stop.
set -uo pipefail
LANE_NAME=dialogs
SOURCE=disc; [ "${DIALOGS_UPDATE:-0}" = 1 ] && SOURCE=update; [ -n "${DIALOGS_GOG:-}" ] && { SOURCE=gog; GOG_SRC=$DIALOGS_GOG; }
SHOTS=${SHOTS:-${TMPDIR:-/tmp}/revival-dialogs-test}
source "$(dirname "${BASH_SOURCE[0]}")/lane-lib.sh"
GW='C:\Games\CyberStorm\game'
MENU_BASE=116; MENU_HELP=156; [ "$SOURCE" = disc ] || MENU_HELP=212
ABOUT_Y=82; [ "$SOURCE" = gog ] && ABOUT_Y=30   # GOG's Help menu holds About only
# The manual address, from its one definition (src/credits.rs).
MANUAL_URL=$(sed -n 's/^pub const MANUAL_URL: &str = "\(.*\)";$/\1/p' "$CRATE/src/credits.rs")
[ -n "$MANUAL_URL" ] || { echo "could not read MANUAL_URL from src/credits.rs"; exit 2; }

# Visible windows only: a Wine dialog that has closed can leave an unmapped X window with its title.
has() { xdotool search --onlyvisible --name "^$1\$" >/dev/null 2>&1; }
winid() { xdotool search --onlyvisible --name "^$1\$" 2>/dev/null | tail -1; }
# gwins: the number of visible windows the game process owns.
gwins() { xdotool search --onlyvisible --pid "${GPID:-0}" 2>/dev/null | wc -l; }
# newwin: the newest visible game window other than the main one.
newwin() { xdotool search --onlyvisible --pid "${GPID:-0}" 2>/dev/null | grep -vx "$GWIN" | tail -1; }
# others: the titles of visible windows other than the game's main one, in brackets.
others() { local w; for w in $(xdotool search --onlyvisible --name '.' 2>/dev/null); do [ "$w" = "${GWIN:-x}" ] || echo -n "[$(xdotool getwindowname "$w")] "; done; }
# idshot NAME ID: shoot the window ID only (its client area plus a margin for the frame).
idshot() {
  local info x y w h; info=$(xwininfo -id "$2" 2>/dev/null) || { shot "$1"; return; }
  x=$(echo "$info" | awk '/Absolute upper-left X/ {print $4}'); y=$(echo "$info" | awk '/Absolute upper-left Y/ {print $4}')
  w=$(echo "$info" | awk '/Width:/ {print $2}'); h=$(echo "$info" | awk '/Height:/ {print $2}')
  y=$((y > 24 ? y - 24 : 0)); h=$((h + 28)); x=$((x > 4 ? x - 4 : 0)); w=$((w + 8))
  import -window root -crop "${w}x${h}+${x}+${y}" +repage "$(S "$1")" 2>/dev/null || shot "$1"
}
# winxy TITLE: the client origin of the newest window titled TITLE, as "X Y".
winxy() { xwininfo -id "$(winid "$1")" | awk '/Absolute upper-left X/ {x=$4} /Absolute upper-left Y/ {y=$4} END {print x, y}'; }
# pick MENU_X ITEM_Y: choose a menu item (items are clicked 40 px right of the menu's title).
pick() { menubar "$1"; click $((WX + $1 + 40)) $((WY + $2)); pause 2; }
# dlg TITLE MENU_X ITEM_Y: choose the menu item and wait up to 15 s for a NEW visible window titled
#   TITLE (one whose id was not there before the click); sets DLG to its id. Fails if none comes.
dlg() {
  local before id; before=$(xdotool search --onlyvisible --name "^$1\$" 2>/dev/null | tr '\n' ' ')
  pick "$2" "$3"; DLG=""
  for _ in $(seq 15); do
    for id in $(xdotool search --onlyvisible --name "^$1\$" 2>/dev/null); do
      case " $before " in *" $id "*) ;; *) DLG=$id ;; esac
    done
    [ -n "$DLG" ] && { xdotool windowactivate --sync "$DLG" 2>/dev/null || true; pause 1; return 0; }
    pause 1
  done
  return 1
}
cbs_count() { find "$C" -iname '*.cbs' 2>/dev/null | wc -l; }
# typepath TEXT: replace the focused text field's contents with TEXT and press Enter. Wine's edit
#   field ignores Ctrl+A, so the field is emptied with End, Shift+Home and Delete.
typepath() { xdotool key End shift+Home Delete; pause 0.3; xdotool type --delay 40 "$1"; pause 0.5; xdotool key Return; }
# region_diff A B X Y W H: the number of pixels that differ between shots A and B in the box.
region_diff() {
  python3 -I -c "
import sys
from PIL import Image, ImageChops
a, b = (Image.open(p).convert('RGB') for p in sys.argv[1:3])
x, y, w, h = map(int, sys.argv[3:7]); box = (x, y, x + w, y + h)
d = ImageChops.difference(a.crop(box), b.crop(box))
print(sum(1 for p in d.getdata() if max(p) > 40))" "$(S "$1")" "$(S "$2")" "$3" "$4" "$5" "$6"
}
# dark X Y: the number of near-black pixels in the 9 x 9 box centred on screen point (X, Y) of the
#   latest whole-screen shot "prefs-now" (a ticked checkbox has a dark tick in it).
dark() {
  python3 -I -c "
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert('RGB'); x, y = int(sys.argv[2]), int(sys.argv[3])
print(sum(1 for p in im.crop((x - 4, y - 4, x + 5, y + 5)).getdata() if max(p) < 90))" "$(S prefs-now)" "$1" "$2"
}
# menu_answers NAME: open the Help menu and report whether it drew (shots NAME-0 and NAME-1).
menu_answers() {
  local m; shot "$1-0"; menubar "$MENU_HELP"; shot "$1-1"; click $((WX + 5)) $((WY + 600)); pause 1
  m=$(region_diff "$1-0" "$1-1" $((WX + MENU_HELP - 17)) $((WY + 20)) 110 80); [ "$m" -ge 300 ]
}
# settle NAME: close any file window, Preferences window or teal message box still up (Escape, then
#   Enter on the game for a message box). Fails when one stays, so the caller starts the game again.
settle() {
  local t
  for _ in 1 2 3; do
    for t in "Save As" "Open" "Preferences"; do has "$t" && keys "$t" Escape; done
  done
  shot "$1-settle"
  if [ "$(teal "$1-settle")" -ge 2000 ]; then
    note "a message box of the game's was still up; $(S "$1-settle")"; focus_game; xdotool key Return; pause 2
    shot "$1-settle"
  fi
  ! has "Save As" && ! has "Open" && ! has "Preferences" && [ "$(teal "$1-settle")" -lt 2000 ] && alive
}
# session NAME: a fresh game at the Herc Base (shots NAME-menu, NAME-name, NAME-base).
session() { stop; start_game; running || { bad "$1: the game did not start"; return 1; }; to_base "$1"; alive || { bad "$1: the game ended on the way to the base"; return 1; }; }
# browser_on / browser_off: point Wine's browser at a script that records each address it is given.
browser_on() {
  : > "$work/opened.txt"; printf '#!/bin/sh\necho "$@" >> "%s"\n' "$work/opened.txt" > "$work/browser.sh"; chmod +x "$work/browser.sh"
  wine reg add 'HKCU\Software\Wine\WineBrowser' /v Browsers /d "$work/browser.sh" /f >/dev/null 2>&1
}
browser_off() { wine reg delete 'HKCU\Software\Wine\WineBrowser' /v Browsers /f >/dev/null 2>&1 || true; }
trap 'browser_off; lane_cleanup' EXIT

# file_window_checks TAG: check 4 from the Herc Base (the DLL now in place decides whether the
#   lookup is forced). File names carry TAG so each run writes its own.
file_window_checks() {
  local t=$1 n before f fx fy
  # Cancel writes nothing.
  before=$(cbs_count)
  if dlg "Save As" "$MENU_GAME" 30; then
    keys "Save As" Escape; pause 2; shot "$t-cancel"
    [ "$(cbs_count)" = "$before" ] && ! has "Save As" && alive && ok "$t: Cancel in Save As writes nothing and the game keeps running" \
      || bad "$t: after Cancel the window stayed, the game ended or a file appeared; $(S "$t-cancel")"
  else shot "$t-nosave"; bad "$t: no Save As window from Game > Save Game; $(S "$t-nosave")"; fi
  # A first save, then the same name again: the replace prompt, No then Yes.
  f="$G/game/${t^^}OW.CBS"
  if dlg "Save As" "$MENU_GAME" 30; then
    typepath "$GW\\${t^^}OW.CBS"; pause 5
    [ -s "$f" ] && ok "$t: Save wrote ${t^^}OW.CBS" || bad "$t: Save did not write ${t^^}OW.CBS; $(S "$t-cancel")"
  else bad "$t: no Save As window for the first save"; fi
  touch -d '2001-01-01' "$f" 2>/dev/null || true
  if dlg "Save As" "$MENU_GAME" 30; then
    typepath "$GW\\${t^^}OW.CBS"; pause 2
    n=$(xdotool search --onlyvisible --name '^Save As$' 2>/dev/null | wc -l); shot "$t-replace-prompt"
    if [ "$n" -ge 2 ] && alive; then
      ok "$t: saving over an existing name asks first (a second Save As window: the replace prompt); $(S "$t-replace-prompt")"
      xdotool key n; pause 2
      [ "$(stat -c %Y "$f")" -lt 1000000000 ] && has "Save As" && alive && ok "$t: No keeps the old file and goes back to Save As" \
        || bad "$t: after No the file changed, the window closed or the game ended"
      keys "Save As"; typepath "$GW\\${t^^}OW.CBS"; pause 2; xdotool key y; pause 5; shot "$t-replaced"
      [ "$(stat -c %Y "$f")" -gt 1000000000 ] && alive && ok "$t: Yes replaces the file and the game keeps running" \
        || bad "$t: after Yes the file was not replaced or the game ended; $(S "$t-replaced")"
    else
      # Seen on the disc edition, 2026-11-27: no prompt, the game replaces the file at once.
      [ "$(stat -c %Y "$f")" -gt 1000000000 ] && alive \
        && ok "$t: saving over an existing name replaces it and the game keeps running" \
        || bad "$t: saving over an existing name did not replace it, or the game ended; $(S "$t-replace-prompt")"
      note "$t: no replace prompt when saving over an existing name: the game replaced ${t^^}OW.CBS without asking; $(S "$t-replace-prompt")"
    fi
  else bad "$t: no Save As window for the second save"; fi
  settle "$t-ow" || bad "$t: a window stayed open after saving over a name; $(S "$t-ow-settle")"
  # New Folder (the window's toolbar button, 397 x 13 from its client corner), then change to it.
  if dlg "Save As" "$MENU_GAME" 30; then
    read -r fx fy < <(winxy "Save As")
    xdotool mousemove $((fx + 397)) $((fy + 13)) click 1; pause 1.5; xdotool type --delay 60 "${t^^}NF"; xdotool key Return; pause 1.5
    idshot "$t-newfolder" "$DLG"
    [ -d "$G/game/${t^^}NF" ] && alive && ok "$t: New Folder made ${t^^}NF and the game keeps running" \
      || bad "$t: New Folder did not make a folder or the game ended; $(S "$t-newfolder")"
    keys "Save As"; xdotool mousemove $((fx + 200)) $((fy + 188)) click 1; pause 0.3   # the name field, not the list
    typepath "$GW\\${t^^}NF"; pause 1.5; idshot "$t-chdir" "$DLG"
    xdotool mousemove $((fx + 200)) $((fy + 188)) click 1; pause 0.3
    typepath "INNEW.CBS"; pause 5; shot "$t-chdir-after"
    [ -s "$G/game/${t^^}NF/INNEW.CBS" ] && alive && ok "$t: after changing to ${t^^}NF the save landed there" \
      || bad "$t: the save after changing folder is not in ${t^^}NF (found: $(find "$C" -iname '*INNEW*' | head -2 | tr '\n' ' ')); $(S "$t-chdir")"
  else shot "$t-nosave2"; bad "$t: no Save As window for New Folder; $(S "$t-nosave2")"; fi
  settle "$t-files" || bad "$t: a window stayed open after the Save window checks; $(S "$t-files-settle")"
}

# herc_checks TAG: check 5 from the Herc Base.
herc_checks() {
  local t=$1 f p
  # Save Herc Configuration (Herc Bay > Manage Hercs, pick the first Herc: the Herc Upgrade screen).
  pick "$MENU_BASE" 64; pause 6
  clickb 75 401; pause 6; clickb 60 46; pause 4; shot "$t-herc-upgrade"
  if dlg "Save As" "$MENU_GAME" 73; then
    idshot "$t-herc-save" "$DLG"
    typepath "$GW\\${t^^}H.HRC"; pause 4
    f=$(find "$G/game" -maxdepth 1 -iname "${t^^}H.HRC" | head -1)
    # A Herc configuration is 44 bytes; a saved game (about 30,000) means the wrong window came.
    [ -n "$f" ] && [ -s "$f" ] && [ "$(stat -c %s "$f")" -lt 1000 ] && alive \
      && ok "$t: Save Herc Configuration wrote $(basename "$f") ($(stat -c %s "$f") bytes)" \
      || bad "$t: Save Herc Configuration wrote ${f:+$(stat -c %s "$f") bytes, not a Herc configuration}${f:-nothing}, or the game ended; $(S "$t-herc-save")"
  else shot "$t-noherc"; bad "$t: no Save As window from Save Herc Configuration (Herc Upgrade screen $(S "$t-herc-upgrade")); $(S "$t-noherc")"; fi
  settle "$t-hs" || bad "$t: a window stayed open after Save Herc Configuration; $(S "$t-hs-settle")"
  clickb 297 461; pause 3                       # Cancel on the Herc Upgrade screen
  pick "$MENU_BASE" 64; pause 6; clickb 75 382; pause 6; shot "$t-herc-list0"
  if dlg "Open" "$MENU_GAME" 90; then
    typepath "$GW\\${t^^}H.HRC"; pause 5; shot "$t-herc-list1"
    p=$(region_diff "$t-herc-list0" "$t-herc-list1" $((CX + DX + 10 * DW / 640)) $((CY + DY + 78 * DH / 480)) $((110 * DW / 640)) $((14 * DH / 480)))
    if [ "$(teal "$t-herc-list1")" -ge 2000 ]; then
      bad "$t: Load Herc Configuration answered with a message box (read it in the shot); $(S "$t-herc-list1")"
    else
      alive && [ "$p" -ge 50 ] && ok "$t: Load Herc Configuration read it back (a Herc added to the list, $p pixels); $(S "$t-herc-list1")" \
        || bad "$t: Load Herc Configuration added nothing to the list ($p pixels) or the game ended; $(S "$t-herc-list1")"
    fi
  else shot "$t-noopen"; bad "$t: no Open window from Load Herc Configuration (Purchase Herc screen); $(S "$t-noopen")"; fi
  settle "$t-herc" || bad "$t: a window stayed open after the Herc Configuration checks; $(S "$t-herc-settle")"
}

echo "== 0. set-up ($SOURCE)"
lane_preflight
lane_install
# The game program: CSTORM.exe from the disc, CSTORM.EXE as GOG names it.
GEXE=$(find "$G/game" -maxdepth 1 -iname 'cstorm.exe' | head -1)
[ -n "$GEXE" ] || { bad "no CSTORM.exe in the game folder"; lane_finish dialogs-test; }
cp "$GEXE" "$work/real.exe"; EXE_PIN=$(sha "$GEXE")
note "the installed CSTORM.exe is $EXE_PIN"

echo "== 1a. a career started from the main menu (the main menu plays a movie when left idle, so go straight on)"
start_game; running || { bad "the game did not start"; lane_finish dialogs-test; }
geom main-menu
clickb 75 341; pause 4; clickb 75 381; pause 4; clickb 60 381; pause 20
shot career-name
note "after Start Career > Normal the game showed $(($(gwins) - 1)) window(s) besides its own (a name dialog would be one); $(S career-name)"
for _ in 1 2 3 4 5; do focus_game; xdotool key Return; pause 8; done
geom career-base
alive && ok "a career reaches the Herc Base; $(S career-base)" || bad "the game ended on the way to the base"

echo "== 1. Help > About, at the Herc Base (real DLL)"
n0=$(gwins); pick "$MENU_HELP" "$ABOUT_Y"
if wait_for 10 bash -c "[ \$(xdotool search --onlyvisible --pid $GPID 2>/dev/null | wc -l) -gt $n0 ]"; then
  idshot about "$(newwin)"; ok "Help > About opens its window; $(S about) (read its version by eye)"
  focus_game; xdotool key Return; pause 2
  [ "$(gwins)" = "$n0" ] && alive && ok "OK closes About and the game keeps running" || bad "About did not close with Enter, or the game ended"
else shot about-none; bad "Help > About opened no window; $(S about-none)"; fi

echo "== 2. the menu bar at the Herc Base"
shot bar-0
menubar "$MENU_GAME"; shot bar-1
for i in 2 3 4 5 6; do xdotool key Right; pause 1; shot "bar-$i"; done
click $((WX + 5)) $((WY + 600)); pause 1          # a click on the black margin closes the menu
m=$(region_diff bar-0 bar-1 "$WX" $((WY + 20)) 220 140)
alive && [ "$m" -ge 300 ] && ok "the menu bar opens at the base, and Right walks it (shots $(S bar-1) to bar-6)" \
  || bad "the Game menu did not open at the base ($m pixels changed) or the game ended; $(S bar-1)"
for place in 47:bioderm 64:hercbay 81:command 30:hercbase; do
  pick "$MENU_BASE" "${place%%:*}"; pause 6; shot "place-${place#*:}"
done
alive && ok "Base > Jump to each place works (shots $(S place-bioderm), place-hercbay, place-command, place-hercbase)" || bad "the game ended jumping between base places"

echo "== 3. row 33: where Save Game writes"
if dlg "Save As" "$MENU_GAME" 30; then
  idshot row33-first "$DLG"; typepath "ROW33A.CBS"; pause 5
  f=$(find "$C" -iname 'ROW33A.CBS' | head -1)
  [ -n "$f" ] && ok "a bare name on first use was saved" || bad "a bare name on first use was not saved; $(S row33-first)"
  note "row 33, first use: the window opened in the folder shown in $(S row33-first); a bare name landed in ${f#$C/}"
  dlg "Save As" "$MENU_GAME" 30 && { typepath 'C:\Games\ROW33X.CBS'; pause 5; }
  if dlg "Save As" "$MENU_GAME" 30; then
    idshot row33-after "$DLG"; typepath "ROW33B.CBS"; pause 5
    f=$(find "$C" -iname 'ROW33B.CBS' | head -1)
    [ -n "$f" ] && ok "a bare name after a save to C:\\Games was saved" || bad "a bare name after a save elsewhere was not saved; $(S row33-after)"
    note "row 33, after saving to C:\\Games: the window opened as in $(S row33-after); a bare name landed in ${f#$C/}"
  else bad "no Save As window for the third save of row 33"; fi
else shot row33-none; bad "no Save As window from Game > Save Game; $(S row33-none)"; fi
settle row33 || bad "a window stayed open after row 33; $(S row33-settle)"

echo "== 4. the Save window's buttons (real DLL)"
pick "$MENU_BASE" 30; pause 6
file_window_checks real

echo "== 5. the Herc Configuration windows (real DLL), a game of their own"
session herc && herc_checks real

echo "== 6. Prefs, a game of its own"
session prefs
cp "$G/game/CSTORM.SET" "$work/set-before"
if dlg "Preferences" "$MENU_GAME" 116; then
  read -r px py < <(winxy "Preferences")
  # Tabs along the top, 18 px down: General 43, Windows 115, Battle Animation 219, Terrain 303,
  #   and a fifth (Battle Misc, 1.1) to the right if the sheet has one.
  for tab in 43 115 219 303 380; do
    xdotool mousemove $((px + tab)) $((py + 18)) click 1; pause 1; idshot "prefs-tab$tab" "$DLG"
  done
  ok "Prefs opens; its pages are in $(S prefs-tab43) to prefs-tab380 (count the tabs by eye)"
  xdotool mousemove $((px + 303)) $((py + 18)) click 1; pause 1; shot prefs-now; d0=$(dark $((px + 196)) $((py + 150)))
  xdotool mousemove $((px + 196)) $((py + 150)) click 1; pause 1; shot prefs-now; d1=$(dark $((px + 196)) $((py + 150)))
  xdotool mousemove $((px + 213)) $((py + 294)) click 1; pause 2      # OK
  dlg "Preferences" "$MENU_GAME" 116 || true; read -r px py < <(winxy "Preferences")
  xdotool mousemove $((px + 303)) $((py + 18)) click 1; pause 1; shot prefs-now; cp "$(S prefs-now)" "$(S prefs-after-ok)"; d2=$(dark $((px + 196)) $((py + 150)))
  [ $(( d1 - d0 > 5 || d0 - d1 > 5 )) = 1 ] && [ $(( d2 - d1 <= 3 && d1 - d2 <= 3 )) = 1 ] \
    && ok "a change made with OK sticks (Terrain > Outline hexes: $d0, then $d1, after reopening $d2 dark pixels)" \
    || bad "the OK change did not stick (Outline hexes: $d0, $d1, reopened $d2 dark pixels); $(S prefs-after-ok)"
  xdotool mousemove $((px + 196)) $((py + 150)) click 1; pause 1
  xdotool mousemove $((px + 307)) $((py + 294)) click 1; pause 2      # Cancel
  dlg "Preferences" "$MENU_GAME" 116 || true; read -r px py < <(winxy "Preferences")
  xdotool mousemove $((px + 303)) $((py + 18)) click 1; pause 1; shot prefs-now; cp "$(S prefs-now)" "$(S prefs-after-cancel)"; d3=$(dark $((px + 196)) $((py + 150)))
  [ $(( d3 - d2 <= 3 && d2 - d3 <= 3 )) = 1 ] && ok "a change made with Cancel is dropped (Outline hexes still $d3 dark pixels)" \
    || bad "Cancel kept the change ($d3 dark pixels against $d2); $(S prefs-after-cancel)"
  xdotool mousemove $((px + 307)) $((py + 294)) click 1; pause 2
  ! has Preferences && alive && ok "the game keeps running after Prefs" || bad "Preferences stayed open or the game ended after Prefs"
else shot prefs-none; bad "no Preferences window from Game > Prefs; $(S prefs-none)"; fi
settle prefs || bad "a window stayed open after Prefs; $(S prefs-settle)"
pick "$MENU_GAME" 142; pause 2; shot exit-box; focus_game; xdotool key Return
wait_for 20 bash -c "! kill -0 $GPID" && ok "Game > Exit and Yes ends the game" || { bad "the game did not end after Game > Exit, Yes; $(S exit-box)"; stop; }
pause 2; sz=$(stat -c %s "$G/game/CSTORM.SET")
[ "$sz" = 211 ] && ok "CSTORM.SET is 0xd3 bytes after the game exits" || bad "CSTORM.SET is $sz bytes, not 211"
cmp -s "$work/set-before" "$G/game/CSTORM.SET" && note "CSTORM.SET did not change" || note "CSTORM.SET was rewritten at exit (bytes changed: $(cmp -l "$work/set-before" "$G/game/CSTORM.SET" | wc -l))"
stop

echo "== 7. checks 4 and 5 with the common-dialog lookup forced to fail (D2 in place)"
dll_forced_d2 "$work/forced-d2.dll" || { bad "could not force the lookup"; exit 1; }
dll_use "$work/forced-d2.dll"
session forced && file_window_checks forced
session forcedh && herc_checks forced
stop; dll_restore || bad "the real DLL did not go back"

echo "== 8. negative control: Save Herc Configuration, lookup forced, D2 taken out"
dll_forced_d1 "$work/forced-d1.dll" || { bad "could not build the D1-only forced DLL"; exit 1; }
dll_use "$work/forced-d1.dll"
if session ctl; then
  pick "$MENU_BASE" 64; pause 6; clickb 75 401; pause 6; clickb 60 46; pause 4
  if dlg "Save As" "$MENU_GAME" 73; then
    typepath "$GW\\CTLH.HRC"
    gone=0; cw=0; for _ in $(seq 20); do running || { gone=1; break; }; crashwin && { cw=1; break; }; pause 1; done
    pause 2; shot ctl-after-save
    [ $gone = 1 ] || [ $cw = 1 ] && ok "control: pressing Save in Save Herc Configuration crashed without D2 ($(S ctl-after-save)), so check 7 ran the real fault" \
      || bad "control: Save Herc Configuration did not crash without D2; $(S ctl-after-save)"
  else shot ctl-none; bad "control: no Save As window; $(S ctl-none)"; fi
fi
stop; dll_restore || bad "the real DLL did not go back"

echo "== 9. MFC's dialog procedure lookup forced to fail (D1 in place): what happens is noted"
cp "$work/real.dll" "$work/forced-dlg.dll"
python3 -I - "$work/forced-dlg.dll" <<'PY' || { bad "could not force AfxDlgProc's lookups"; }
import sys
p = sys.argv[1]; d = open(p, 'rb').read()
# AfxDlgProc's two lookups (1.10 100194e7 and 10019519): call -> pop the argument, eax = 0.
for old, new in (('ff7508e8250b00008945e4', 'ff7508583 3c0 9090 8945e4'), ('50e8f30a00008945e4', '50583 3c0 90908945e4')):
    o, n = bytes.fromhex(old), bytes.fromhex(new.replace(' ', ''))
    assert d.count(o) == 1 and len(o) == len(n), old
    d = d.replace(o, n)
open(p, 'wb').write(d)
PY
dll_use "$work/forced-dlg.dll"
if session dlg; then
  n0=$(gwins); pick "$MENU_HELP" "$ABOUT_Y"; pause 3; shot dlg-about
  note "AfxDlgProc forced: Help > About gave $(($(gwins) - n0)) new window(s), crash window: $(crashwin && echo yes || echo no); $(S dlg-about)"
  focus_game; xdotool key Return; pause 2
  pick "$MENU_GAME" 116; pause 5; shot dlg-prefs
  note "AfxDlgProc forced: Game > Prefs gave a Preferences window: $(has Preferences && echo yes || echo no); running: $(running && echo yes || echo no); crash window: $(crashwin && echo yes || echo no); $(S dlg-prefs)"
fi
stop; dll_restore && ok "the real DLL is back in place" || bad "the game folder's DLL is not the real one after the variants"

echo "== 10. Help > Contents (the help opener, design leg 20), each in a game of its own"
# The game keeps its own help command text (leg 17's M1 is retired) and runs Revival's opener.
[ "$(LC_ALL=C grep -c -a -F 'MANUAL\MVIEWER2 -i %s METALSTO.MVB' "$GEXE")" = 1 ] && [ "$(LC_ALL=C grep -c -a -F 'explorer https' "$GEXE")" = 0 ] \
  && ok "CSTORM.exe keeps the game's own help command text, no web address (M1 retired)" || bad "CSTORM.exe does not hold the game's own help command text exactly once"
if [ "$SOURCE" = gog ]; then
  note "GOG's Help menu holds About only (no Contents, no Get Help); the Help menu is in $(S bar-5)"
else
htrace="$work/help-trace.txt"; export CSR_HELP_TRACE="Z:${htrace//\//\\}"
hhs() { ps -eo args | grep -i '[h]h\.exe .*ms-its:' || true; }
MAN=$(find "$G/game" -maxdepth 1 -iname manual | head -1)
# The negative control first: the help file moved away, so the opener opens the web manual.
browser_on; : > "$htrace"; mv "$MAN/METALSTO.chm" "$work/METALSTO.chm"
if session ctlhelp; then
  pick "$MENU_HELP" 56; wait_for 20 test -s "$work/opened.txt" || true; pause 2; shot ctlhelp-contents
  grep -q "^topic=Contents web fallback" "$htrace" && [ "$(head -1 "$work/opened.txt")" = "$MANUAL_URL" ] \
    && ok "control: without the help file Help > Contents falls back to $MANUAL_URL; $(S ctlhelp-contents)" \
    || bad "control: no web fallback (trace '$(cat "$htrace")', browser '$(cat "$work/opened.txt")'); $(S ctlhelp-contents)"
fi
stop; mv "$work/METALSTO.chm" "$MAN/METALSTO.chm"; browser_off
: > "$htrace"
if session contents; then
  n0=$(gwins); pick "$MENU_HELP" 56
  wait_for 20 grep -q "^topic=Contents page=html/contents.htm " "$htrace" || true
  wait_for 20 has "Herc Commander's Guide" || true; pause 3; shot help-contents
  grep -q "^topic=Contents page=html/contents.htm " "$htrace" && hhs | grep -qi 'METALSTO.chm::/html/contents.htm' \
    && ok "Help > Contents runs the opener, which starts the help viewer on contents.htm; $(S help-contents)" \
    || bad "Help > Contents: trace '$(cat "$htrace")', viewer '$(hhs)'; $(S help-contents)"
  for p in $(pgrep -f -i '[h]h\.exe .*ms-its:' || true); do kill "$p" 2>/dev/null || true; done; pause 2
  ! crashwin && [ -z "$(ps -eo args | grep -i 'mviewer2' | grep -iv grep)" ] \
    && ok "no error box and no opener left running after Help > Contents (other windows: $(others))" \
    || bad "after Help > Contents an error box or the opener stayed (windows: $(others)); $(S help-contents)"
  # Recorded, never failed, under Wine: once any other window has had the foreground the game takes
  # no more input (leg 16 section 8.4; leg 20 As built, third run). The designer accepted this as a
  # Wine-only limit of the test platform (2026-12-08); it is checked separately on Windows 11.
  if menu_answers contents-menu && { n1=$(gwins); pick "$MENU_HELP" "$ABOUT_Y"; wait_for 10 bash -c "[ \$(xdotool search --onlyvisible --pid $GPID 2>/dev/null | wc -l) -gt $n1 ]"; }; then
    shot contents-about; ok "the game still answers its menu after Help > Contents (Help > About opens; $(S contents-about))"
    focus_game; xdotool key Return; pause 2
  else shot contents-about; echo "   KNOWN-WINE after Help > Contents the game's menu does not answer (Help > About opened nothing): the Wine foreground fault, leg16-game-coverage.md section 8.4; checked separately on Windows 11; $(S contents-about)"; fi
  alive && ok "the game keeps running after Help > Contents" || bad "the game ended after Help > Contents"
fi
stop
unset CSR_HELP_TRACE
fi

echo "== 11. Help > Get Help (F1), last, in a game of its own: what happens is noted"
if [ "$SOURCE" != gog ] && session gethelp; then
  menu_answers gethelp-menu-before || note "the Help menu did not draw before Get Help"
  pick "$MENU_HELP" 30
  seen=""; for _ in $(seq 8); do seen+=$(ps -eo args | grep -iE 'mviewer|winhlp' | grep -iv grep | cut -c1-120 | head -1); pause 1; done
  shot gethelp-after
  note "Help > Get Help: other windows: $(others)none other; help programs seen: ${seen:-none}; $(S gethelp-after)"
  menu_answers gethelp-menu-again && a=opens || a="does NOT open"
  note "after Get Help the Help menu $a again (running: $(running && echo yes || echo no)); $(S gethelp-menu-again-1)"
  alive && ok "the game keeps running after Get Help" || bad "the game ended after Get Help"
fi
stop

lane_finish dialogs-test
