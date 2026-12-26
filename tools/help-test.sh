#!/usr/bin/env bash
# help-test.sh - the offline help end to end under Wine:
# install one edition with Revival, then check what install
# step 11 left in the game's MANUAL folder, that the game program keeps its own help command
# text, that Revival's help opener starts the Windows help viewer with the expected argument, and
# that it falls back to the web manual when the help file is gone.
#
# Usage: DISPLAY=:96 tools/help-test.sh                          the disc (1.00)
#        DISPLAY=:96 HELP_UPDATE=1 tools/help-test.sh            Sierra's 1.1 update (downloads it)
#        DISPLAY=:96 HELP_GOG=<GOG folder> tools/help-test.sh    a GOG copy
# Set WINEPREFIX to a copy of the lane prefix in a folder of its own, so two lanes never share one.
#
# Checks (ok / FAIL lines):
#   H1. game\MANUAL holds METALSTO.chm (mj.Jernigan's r7, by hash), MVIEWER2.EXE (Revival's
#       opener, a 64-bit program naming itself the help opener), RBXIT-HELP-LICENSE.txt,
#       RBXIT-HELP-README.txt, and help-topics.txt: the game's 66 help topics, ids 2 to 67, read
#       by the install from this copy of the game (Revival keeps none of their names).
#   H2. disc and 1.10: MVIEWER2.EXE.orig is the disc's 16-bit viewer (an NE program); GOG: none.
#   H3. game\CSTORM.exe holds the game's own text "%sMANUAL\MVIEWER2 -i %s METALSTO.MVB" once and
#       no "explorer https" text (patch M1 retired).
#   H4. install.log records the help file's and the opener's hashes.
#   H5. MVIEWER2.EXE -i <topic 5> METALSTO.MVB, run as the game runs it (the topic's name read
#       from help-topics.txt), writes the trace line naming html/main_menu.htm and the ms-its
#       argument, and an hh.exe process with that argument appears; then topic 32, the first
#       Bioderm, goes to its anchor in bioderm_biographies.htm.
#   H6. negative control: with METALSTO.chm moved away, the trace says "web fallback".
#   H7. in the game, at the Herc Base of a new career (reached as tools/dialogs-test.sh does):
#       Help > Contents leaves a Contents trace line (not GOG: its Help menu holds About only), and
#       the help window is shot over the game; then, in a fresh game, Help > Get Help in the Bioderm
#       Facility asks for bioderm_facility.htm (not GOG); then, in a third fresh game, the Bioderm
#       right-click: Bioderm Facility > BioVat, the right button held 0.6 s on the Bioderm's
#       portrait (game pixels 455, 80: widget 0x20 of PILOTGUI.BOX, 405..505 x 30..130; seen on
#       the fourth run) asks for that Bioderm's anchor in bioderm_biographies.htm (the same
#       Bioderm on every new career). A quick click is not enough: xdotool's click is too short for the game to see.
#       On GOG the right-click is made in the first game and checked the same way: GOG's own exe
#       makes the game's help routine return at once (its first byte, file offset 0x75812, is C3),
#       and Revival's patch G3 puts Sierra's 53 back in a build carrying the offline help (added
#       2026-12-08), which is also checked (H8). GOG has no Contents or Get Help item, and
#       F1 does nothing on GOG (seen 2026-12-08), so only the right-click can be tried there.
#   H0. before any install: the Game manual button (Alt+G on Welcome) writes the bundled manual copy
#       into %LOCALAPPDATA%\CyberStormRevival\manual, its pages matching their
#       manifest, and starts the opener there, which (no Edge engine under
#       Wine) opens the contents page in the help viewer from there; the log says so.
#   H1 also: WebView2Loader.dll and its licence, and MANUAL\pages matching its manifest.
#   H5 also: the default choice (Revival's window) under Wine, which has no Edge engine, records
#       "window failed" first and then falls back to the help viewer.
#   H9. with manual = "online" in launcher.toml, the opener run as the game runs
#       it opens the web manual in the browser (trace "online:") and starts no help viewer; then
#       offline again.
#   H10. in the game, with manual = "online": Help > Contents (the Bioderm right-click on GOG)
#       opens the web manual through the opener (trace "online:", the browser asked for the
#       address). HELP_INGAME=0 skips it.
#   H8. GOG only, negative control: the installed CSTORM.EXE's byte at 0x75812 is 53 (G3); with
#       GOG's C3 put back in it (a GOG install without G3), the same right-click in a fresh game
#       must leave no trace line.
#       Under Wine the game takes no more input once any other window has had the foreground, so
#       each help call gets a game of its own.
#       HELP_INGAME=0 skips the step.
#
# The trace is the opener's test-only log (CSR_HELP_TRACE), exported here so the game inherits it.
# Exit: 0 pass; 1 a check failed; 2 bad set-up. Leaves the prefix clean on a pass.
# The game copy: set CYBERSTORM_GAME_DIR (default $HOME/games/cyberstorm) once to the folder
# holding it; every default path here comes from it (tools/game-dir.sh lists the layout and the
# variables that still override it).

set -euo pipefail
LANE_NAME=help
HELP_GOG=${HELP_GOG:-${CYBERSTORM_GOG:-}}; SOURCE=disc; [ "${HELP_UPDATE:-0}" = 1 ] && SOURCE=update; [ -n "${HELP_GOG:-}" ] && { SOURCE=gog; GOG_SRC=$HELP_GOG; }
# shellcheck source=lane-lib.sh
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/lane-lib.sh"
trap lane_cleanup EXIT
fail=0
CHM_SHA="7ceed68795ec4808e7395e37db383acd96371c0bd6570795ffa4e8da606128bf"
MAN="$G/game/MANUAL"
trace="$work/trace.txt"
export CSR_HELP_TRACE="Z:${trace//\//\\}"
# The help viewer's processes in THIS lane's prefix only (tools/prefix-pids.sh), so another lane's
# help window is never seen or stopped.
hh_pids() { bash "$CRATE/tools/prefix-pids.sh" 'hh\.exe .*ms-its:' || true; }
hh_args() { local p; for p in $(hh_pids); do tr '\0' ' ' < "/proc/$p/cmdline" 2>/dev/null; echo; done; }
clear_hh() { local p; for p in $(hh_pids); do kill "$p" 2>/dev/null || true; done; }
# browser_hook: point Wine's browser at a script that records each address it is asked to open.
browser_file="$work/opened.txt"
browser_hook() {
  : > "$browser_file"
  printf '#!/bin/sh\necho "$@" >> "%s"\n' "$browser_file" > "$work/browser.sh"; chmod +x "$work/browser.sh"
  wine reg add 'HKCU\Software\Wine\WineBrowser' /v Browsers /d "$work/browser.sh" /f >/dev/null 2>&1
}
browser_unhook() { wine reg delete 'HKCU\Software\Wine\WineBrowser' /v Browsers /f >/dev/null 2>&1 || true; }
WEB_MANUAL="https://opencyberstorm.net/original/help/"
# pages_ok DIR: the pages folder DIR holds every file its manifest.sha256 lists, with that hash,
#   and the contents page among them (the same check as helpmap::check_pages).
pages_ok() {
  python3 -I - "$1" <<'PY'
import hashlib, pathlib, sys
d = pathlib.Path(sys.argv[1]); n = 0; contents = False
for line in (d / "manifest.sha256").read_text().splitlines():
    if not line.strip():
        continue
    h, rel = line.split("  ", 1)
    f = d.joinpath(*rel.split("\\"))
    assert hashlib.sha256(f.read_bytes()).hexdigest() == h, f"{rel} differs"
    contents |= rel.lower() == "html\\contents.htm"; n += 1
assert contents and n > 200, f"{n} pages, contents {contents}"
print(n)
PY
}
# set_manual revival|online: the manual setting in launcher.toml.
set_manual() { sed -i '/^manual = /d' "$TOML"; echo "manual = \"$1\"" >> "$TOML"; }

echo "== 0. set-up"
lane_preflight

echo "== H0. the Game manual button before any install opens the bundled copy"
clear_hh; restart; mark_log=$(cat "$DATA"/logs/*.log 2>/dev/null | wc -l)
keys "$WELCOME" alt+g
wait_for 20 bash -c "[ -n \"\$(bash '$CRATE/tools/prefix-pids.sh' 'hh\.exe .*ms-its:')\" ]" || true
want0='ms-its:C:\users\'"$USER"'\AppData\Local\CyberStormRevival\manual\METALSTO.chm::/html/contents.htm'
[ "$(sha "$DATA/manual/METALSTO.chm" 2>/dev/null)" = "$CHM_SHA" ] && ok "H0: the bundled help file is in Revival's data folder (manual\\METALSTO.chm, r7)" || bad "H0: no bundled METALSTO.chm in $DATA/manual"
hh_args | grep -qiF "$want0" && ok "H0: the help viewer opened the bundled copy: $want0" || bad "H0: no hh.exe with $want0 (running: $(hh_args))"
cat "$DATA"/logs/*.log 2>/dev/null | tail -n +"$((mark_log + 1))" | grep -q 'Game manual: the manual opener started at Contents' && ok "H0: the log says the manual opener started" || bad "H0: no 'Game manual: the manual opener started' line in the log"
n=$(pages_ok "$DATA/manual/pages" 2>&1) && ok "H0: the bundled copy's $n pages match their manifest" || bad "H0: the bundled pages: $n"
for f in MVIEWER2.EXE WebView2Loader.dll WebView2-LICENSE.txt; do [ -s "$DATA/manual/$f" ] && ok "H0: the bundled copy has $f" || bad "H0: no $f in the bundled copy"; done
pause 2; shot help-bundled; clear_hh; stop

echo "== 1. install ($SOURCE)"
lane_install

echo "== H1. the help files"
[ "$(sha "$MAN/METALSTO.chm" 2>/dev/null)" = "$CHM_SHA" ] && ok "H1: METALSTO.chm is the r7 help file" || bad "H1: METALSTO.chm missing or not r7"
python3 -I - "$MAN/MVIEWER2.EXE" <<'PY' && ok "H1: MVIEWER2.EXE is Revival's 64-bit help opener" || bad "H1: MVIEWER2.EXE is not Revival's opener"
import sys
b = open(sys.argv[1], "rb").read()
o = int.from_bytes(b[0x3c:0x40], "little")
assert b[o:o + 4] == b"PE\0\0" and b[o + 4:o + 6] == b"\x64\x86"
assert "CyberStorm Revival help opener".encode("utf-16-le") in b
PY
for f in RBXIT-HELP-LICENSE.txt RBXIT-HELP-README.txt WebView2-LICENSE.txt; do [ -s "$MAN/$f" ] && ok "H1: $f" || bad "H1: no $f"; done
[ "$(sha "$MAN/WebView2Loader.dll" 2>/dev/null)" = 86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5 ] && ok "H1: WebView2Loader.dll is the pinned loader" || bad "H1: WebView2Loader.dll missing or not the pinned loader"
n=$(pages_ok "$MAN/pages" 2>&1) && ok "H1: MANUAL\\pages holds $n pages matching its manifest" || bad "H1: MANUAL\\pages: $n"
# topic ID: the name of the game's help topic ID, as the install read it from this game copy.
topic() { tr -d '\r' < "$MAN/help-topics.txt" | awk -F'\t' -v i="$1" '$1 == i { print $2; exit }'; }
ids=$(tr -d '\r' < "$MAN/help-topics.txt" 2>/dev/null | cut -f1 | tr '\n' ' ')
[ "$ids" = "$(seq -s ' ' 2 67) " ] && [ -n "$(topic 5)" ] && ok "H1: help-topics.txt holds the game's topics 2 to 67, read from this copy" || bad "H1: help-topics.txt: ids '$ids'"
T5=$(topic 5); T18=$(topic 18); T32=$(topic 32)

echo "== H2. the disc's viewer"
if [ "$SOURCE" = gog ]; then
  [ ! -e "$MAN/MVIEWER2.EXE.orig" ] && ok "H2: GOG has no disc viewer, and no .orig" || bad "H2: GOG has an MVIEWER2.EXE.orig"
else
  python3 -I - "$MAN/MVIEWER2.EXE.orig" <<'PY' && ok "H2: MVIEWER2.EXE.orig is the disc's 16-bit viewer" || bad "H2: no 16-bit MVIEWER2.EXE.orig"
import sys
b = open(sys.argv[1], "rb").read()
o = int.from_bytes(b[0x3c:0x40], "little")
assert b[o:o + 2] == b"NE"
PY
fi

echo "== H3. the game's own help command text"
GEXE="$G/game/CSTORM.exe"; [ -f "$GEXE" ] || GEXE="$G/game/CSTORM.EXE"
n=$(LC_ALL=C grep -c -a -F 'MANUAL\MVIEWER2 -i %s METALSTO.MVB' "$GEXE" || true)
m=$(LC_ALL=C grep -c -a -F 'explorer https' "$GEXE" || true)
[ "$n" = 1 ] && [ "$m" = 0 ] && ok "H3: CSTORM.exe keeps the original command text, no web address" || bad "H3: command text found $n time(s), 'explorer https' $m time(s)"

echo "== H4. the install log"
for f in METALSTO.chm MVIEWER2.EXE; do
  tr -d '\r' < "$G/install.log" | grep -qE "after: +[0-9a-f]{64}  MANUAL.$f\$" && ok "H4: install.log records $f's hash" || bad "H4: install.log has no hash for $f"
done

echo "== H5. the opener starts the help viewer"
stop; clear_hh; : > "$trace"
wine "C:\\Games\\CyberStorm\\game\\MANUAL\\MVIEWER2.EXE" -i "$T5" METALSTO.MVB >/dev/null 2>&1 || true
wait_for 20 bash -c "ps -eo args | grep -qi '[h]h\.exe .*main_menu'" || true
want='ms-its:C:\Games\CyberStorm\game\MANUAL\METALSTO.chm::/html/main_menu.htm'
grep -qF "topic=$T5 page=html/main_menu.htm hh=" "$trace" && grep -qF "arg=$want" "$trace" && ok "H5: the trace names main_menu.htm and $want" || bad "H5: trace: $(cat "$trace")"
# Revival's window first: WebView2 has no Edge engine under Wine, so it must fail and fall back.
if grep -qF "topic=$T5 window failed: " "$trace"; then
  ok "H5: Revival's window was tried first and fell back to the help viewer: $(grep -m1 'window failed' "$trace")"
elif grep -qF "topic=$T5 page=html/main_menu.htm window=" "$trace"; then
  ok "H5: Revival's window opened under Wine (WebView2 runs here): $(grep -m1 'window=' "$trace")"
else
  bad "H5: no line for Revival's window in the trace: $(cat "$trace")"
fi
hh_args | grep -qiF "$want" && ok "H5: hh.exe runs with that one argument" || bad "H5: no hh.exe with $want (running: $(hh_args))"
pause 3; shot help-main-menu
wine "C:\\Games\\CyberStorm\\game\\MANUAL\\MVIEWER2.EXE" -i "$T32" METALSTO.MVB >/dev/null 2>&1 || true
pause 3
a32=$(echo "$T32" | tr 'A-Z' 'a-z')
grep -qF "topic=$T32 page=html/bioderm_biographies.htm#$a32" "$trace" && ok "H5: topic 32, the first Bioderm, goes to its anchor #$a32" || bad "H5: topic 32: $(tail -1 "$trace")"

echo "== H6. negative control: the help file moved away"
stop; clear_hh
mv "$MAN/METALSTO.chm" "$work/METALSTO.chm"
browser_hook
wine "C:\\Games\\CyberStorm\\game\\MANUAL\\MVIEWER2.EXE" -i "$T5" METALSTO.MVB >/dev/null 2>&1 || true
pause 3
tail -1 "$trace" | grep -q "web fallback" && ok "H6: without the help file the opener falls back to the web ($(tail -1 "$trace"))" || bad "H6: no web fallback: $(tail -1 "$trace")"
browser_unhook
mv "$work/METALSTO.chm" "$MAN/METALSTO.chm"

echo "== H9. the online setting: the opener opens the web manual"
stop; clear_hh; : > "$trace"; set_manual online; browser_hook
wine "C:\\Games\\CyberStorm\\game\\MANUAL\\MVIEWER2.EXE" -i "$T5" METALSTO.MVB >/dev/null 2>&1 || true
wait_for 15 grep -qF "$WEB_MANUAL" "$browser_file" || true; pause 2
grep -qF "topic=$T5 online: $WEB_MANUAL" "$trace" && ok "H9: with manual = online the opener chose the web manual: $(tail -1 "$trace")" || bad "H9: trace: '$(cat "$trace")'"
grep -qF "$WEB_MANUAL" "$browser_file" && ok "H9: the browser was asked for $WEB_MANUAL" || bad "H9: the browser was not asked for the web manual ('$(cat "$browser_file")')"
[ -z "$(hh_pids)" ] && ok "H9: no help viewer started" || bad "H9: a help viewer started: $(hh_args)"
browser_unhook; set_manual revival


echo "== H7. the game's own help calls, at the Herc Base"
# pick X Y: open the menu-bar item at X and choose the item Y pixels below the window's top
#   (tools/dialogs-test.sh's measure).
pick() { menubar "$1"; click $((WX + $1 + 40)) $((WY + $2)); pause 2; }
# rclick_hold BX BY: hold the right button 0.6 s on the screen point showing pixel (BX, BY) of the
#   game's 640 x 480 picture (the game reads the button's state; a quick click is missed).
rclick_hold() { focus_game; xdotool mousemove $((CX + DX + (2 * $1 + 1) * DW / 1280)) $((CY + DY + (2 * $2 + 1) * DH / 960)); pause 1; xdotool mousedown 3; pause 0.6; xdotool mouseup 3; pause 0.3; xdotool mousemove 0 0; }
# traced TOPIC PAGE: wait up to 20 s for the opener's trace line for TOPIC naming PAGE.
traced() { wait_for 20 grep -qF "topic=$1 page=$2 " "$trace"; }
# help_shot NAME: wait for the help window and shoot the screen with it over the game.
help_shot() { wait_for 20 has "Herc Commander's Guide" || true; pause 3; shot "$1"; }
MENU_HELP=156; [ "$SOURCE" = disc ] || MENU_HELP=212
MENU_BASE=116
if [ "${HELP_INGAME:-1}" != 1 ]; then
  note "H7: not run (HELP_INGAME=0)"
else
  stop; clear_hh; : > "$trace"
  start_game
  if running && { to_base help-game; alive; }; then
    if [ "$SOURCE" != gog ]; then
      pick "$MENU_HELP" 56
      traced Contents html/contents.htm && ok "H7: Help > Contents reached the opener: $(grep -m1 'topic=Contents' "$trace")" \
        || bad "H7: no Contents trace line from Help > Contents (trace: '$(cat "$trace")')"
      help_shot help-game-contents; clear_hh; pause 2
    else
      note "H7: GOG's Help menu holds About only; Help > Contents and Get Help are not tried"
    fi
    if [ "$SOURCE" != gog ]; then
      # Get Help in a fresh game (under Wine the game takes no input once another window has had
      # the foreground), in the Bioderm Facility, whose topic differs from Contents and the Herc Base.
      clear_hh; : > "$trace"; stop; start_game
      if running && { to_base help-game2; alive; }; then
        clickb 85 362; pause 8                          # the Bioderm Facility label
        # The facility's menu bar is Game, Battle, Base, Pilots, Help on every edition (1.10 shows no
        # Special menu there), so its Help sits at 200 (seen 2026-12-08 on the disc and 1.10).
        pick 200 30
        traced "$T18" html/bioderm_facility.htm && ok "H7: Help > Get Help in the Bioderm Facility asked for its page: $(head -1 "$trace")" \
          || bad "H7: Get Help in the Bioderm Facility: trace '$(cat "$trace")'"
        help_shot help-game-gethelp
      else
        bad "H7: the second game did not reach the Herc Base"
      fi
    fi
    # The Bioderm right-click (FUN_004112d2 on 1.00): in the BioVat, right button held on the
    # portrait. On GOG the first game has opened no help yet, so it is used; elsewhere a fresh one.
    clear_hh; : > "$trace"
    if [ "$SOURCE" = gog ] || { stop; start_game; running && { to_base help-game3; alive; }; }; then
      clickb 85 362; pause 8                            # the Bioderm Facility label
      clickb 46 340; pause 8; shot help-game-biovat     # its BioVat label
      rclick_hold 455 80
      wait_for 20 grep -qF "page=html/bioderm_biographies.htm#" "$trace" || true
      l=$(grep -m1 "page=html/bioderm_biographies.htm#" "$trace" || true)
      t=${l#topic=}; t=${t%% page=*}
      # The topic must be one of the 30 Bioderm names, ids 32 to 61 of the game's topic table.
      [ -n "$l" ] && tr -d '\r' < "$MAN/help-topics.txt" | awk -F'\t' -v t="$t" '$1 >= 32 && $1 <= 61 && $2 == t { f = 1 } END { exit !f }' \
        && ok "H7: a right-click held on the BioVat's Bioderm portrait asked for that Bioderm's history: $l" \
        || bad "H7: the Bioderm right-click: trace '$(cat "$trace")'"
      help_shot help-game-bioderm
    else
      bad "H7: the third game did not reach the Herc Base"
    fi
  else
    bad "H7: the game did not reach the Herc Base"
  fi
  if [ "$SOURCE" = gog ]; then
    echo "== H8. GOG: Revival's G3, and the negative control with GOG's own byte put back"
    r=$(xxd -s 0x75812 -l 1 -p "$GEXE")
    [ "$r" = 53 ] && ok "H8: the installed CSTORM.EXE has Sierra's 53 at the help routine's start (G3)" \
      || bad "H8: the help routine's first byte is $r, not 53 (G3 missing)"
    stop; clear_hh; : > "$trace"
    cp "$GEXE" "$work/g3.exe"; printf '\xc3' | dd of="$GEXE" bs=1 seek=$((0x75812)) conv=notrunc status=none
    if start_game; running && { to_base help-game4; alive; }; then
      clickb 85 362; pause 8; clickb 46 340; pause 8
      rclick_hold 455 80; pause 20; shot help-game-ctl-bioderm
      [ ! -s "$trace" ] && [ -z "$(hh_args)" ] \
        && ok "H8: control: with GOG's C3 back the same right-click opens nothing (no trace, no hh.exe), so H7 proves G3" \
        || bad "H8: control: with GOG's C3 back the right-click still left trace '$(cat "$trace")' or an hh.exe"
    else
      bad "H8: the control game did not reach the Herc Base"
    fi
    stop; cp "$work/g3.exe" "$GEXE"
  fi
fi
if [ "${HELP_INGAME:-1}" = 1 ]; then
  echo "== H10. in the game, the online setting: the game's help opens the web manual"
  stop; clear_hh; : > "$trace"; set_manual online; browser_hook
  start_game
  if running && { to_base help-game-online; alive; }; then
    if [ "$SOURCE" != gog ]; then
      pick "$MENU_HELP" 56; what="Help > Contents"
    else
      clickb 85 362; pause 8; clickb 46 340; pause 8; rclick_hold 455 80; what="the Bioderm right-click"
    fi
    wait_for 20 grep -qF " online: $WEB_MANUAL" "$trace" || true
    grep -qF " online: $WEB_MANUAL" "$trace" && ok "H10: $what with manual = online went to the web manual: $(head -1 "$trace")" || bad "H10: $what: trace '$(cat "$trace")'"
    wait_for 10 grep -qF "$WEB_MANUAL" "$browser_file" && ok "H10: the browser was asked for $WEB_MANUAL" || bad "H10: the browser was not asked ('$(cat "$browser_file")')"
    [ -z "$(hh_pids)" ] && ok "H10: no help viewer started" || bad "H10: a help viewer started: $(hh_args)"
    shot help-game-online
  else
    bad "H10: the game did not reach the Herc Base"
  fi
  stop; browser_unhook; set_manual revival
fi
clear_hh
lane_finish "help ($SOURCE)"
