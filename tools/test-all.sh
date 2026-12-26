#!/usr/bin/env bash
# test-all.sh - run every test of Revival that this machine can run, and say which passed, which
# failed and which were skipped, and why. The one command for anyone on the team, on any Linux
# machine (or WSL on Windows): it never needs a fixed path, and works from any current folder.
#
# Usage: tools/test-all.sh [--tier host|wine|game]... [--only STEP]... [--long] [--network]
#                          [--logs DIR] [--list] [-h|--help]
#   (no options)   run every tier, in order host, wine, game, skipping what this machine lacks
#   --tier T       run only tier T; repeat it or give a comma list (--tier host,wine)
#   --only STEP    run only the named step (names as --list prints them); repeatable
#   --long         also run the long Cybrid lanes (hours)
#   --network      also run the lanes that download Sierra's 1.1 update from the internet
#   --logs DIR     write the step logs to DIR (default: a new folder under ${TMPDIR:-/tmp})
#   --list         print every step, its tier and what it needs; run nothing
#
# The tiers:
#   host   Rust's own tests and the C helpers' tests on this machine, and the Windows builds.
#          Needs the Rust toolchain; some steps also need gcc, python3 and MinGW-w64.
#   wine   the tests that must run as Windows programs: the launcher's unit tests built for
#          Windows, the CD-audio DLL, and the mod loader's unit tests, each under Wine in a
#          throwaway prefix of its own with no sound device. Needs wine and the Windows Rust
#          targets; the two 32-bit steps also need 32-bit Wine (wine32), and skip without it
#          (WINE32=1 says a Wine built another way runs 32-bit programs). No game copy.
#   game   the tests that read a real copy of the game (never in this repo): the ignored cargo
#          tests, the sound-archive oracle, then the end-to-end lanes one at a time. The game copy
#          is found by tools/game-dir.sh (CYBERSTORM_GAME_DIR, default $HOME/games/cyberstorm).
#          The lanes also need the lane's Wine prefix, made once by `tools/wine-lane.sh setup`,
#          and a virtual screen with a window manager on $DISPLAY (Xvfb plus openbox). This script
#          does not make the prefix or the screen: a lane step whose needs are missing is skipped
#          with the command to run first, and the lanes are skipped while any Wine process runs in
#          that prefix (someone else is using it). Each lane's header lists what it needs.
#
# Each step ends PASS, FAIL or SKIP, with a one-line reason for a skip naming what is missing.
# A child script that exits 77 skipped itself; 0 is a pass; anything else is a fail. A failed step
# never stops the later ones. Each step's whole output goes to <logs>/<step>.log; the last lines of
# a failed step's log are printed under it. At the end: a table of every step and the totals.
#
# Exit: 0 when no step failed (skips included); 1 when a step failed; 2 on a bad option.
#
# Wine: every Wine this script starts runs in a prefix of its own under the log folder, is stopped
# through that prefix only (wineserver -k with that WINEPREFIX), and the prefix is deleted. It
# never stops a process by name. The lanes use the lane prefix their own headers describe.
# One failed lane stays one failure: before the first lane runs, the prepared lane prefix is copied
# beside itself (.test-all-snapshot-<pid>, deleted at the end). When a lane fails, its log and
# screenshots stay (<logs>/<step>.log, <logs>/<step>-shots unless SHOTS is set), the log and text
# files it left in the prefix are copied to <logs>/<step>-prefix, Wine in the lane prefix is stopped
# (wineserver -k with that WINEPREFIX), and the prefix is put back from the copy, so the next lane
# starts clean.
# Each step gets a folder of its own for the Wine logs and anything else it keeps,
# <logs>/<step>-run (REVIVAL_RUN_DIR, see tools/game-dir.sh), so nothing is written to a fixed
# path that a second run on this machine would share.
# The builds are heavy and can use several GB of memory: run one at a time. A lane can run for
# many minutes and has no time limit here.

set -uo pipefail

CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
[ -d "$HOME/.cargo/bin" ] && PATH="$HOME/.cargo/bin:$PATH"
export PATH

# ------------------------------------------------------------------ options
TIERS=() ONLY=() LONG=0 NETWORK=0 LOGS="" LIST=0
usage() { sed -n '2,/^$/{s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"; }
while [ $# -gt 0 ]; do
    case $1 in
        --tier) [ $# -ge 2 ] || { echo "--tier needs host, wine or game" >&2; exit 2; }
                IFS=, read -r -a t <<< "$2"; TIERS+=("${t[@]}"); shift 2 ;;
        --tier=*) IFS=, read -r -a t <<< "${1#*=}"; TIERS+=("${t[@]}"); shift ;;
        --only) [ $# -ge 2 ] || { echo "--only needs a step name (see --list)" >&2; exit 2; }
                ONLY+=("$2"); shift 2 ;;
        --long) LONG=1; shift ;;
        --network) NETWORK=1; shift ;;
        --logs) [ $# -ge 2 ] || { echo "--logs needs a folder" >&2; exit 2; }
                LOGS=$2; shift 2 ;;
        --list) LIST=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "unknown option: $1 (tools/test-all.sh -h for help)" >&2; exit 2 ;;
    esac
done
for t in "${TIERS[@]}"; do
    case $t in host|wine|game) ;; *) echo "unknown tier: $t (host, wine or game)" >&2; exit 2 ;; esac
done
[ ${#TIERS[@]} -gt 0 ] || TIERS=(host wine game)

# ------------------------------------------------------------------ the steps
# One line per step: name | tier | what it needs | what it checks. The order is the run order.
STEPS=(
"cargo-test|host|cargo|the launcher's unit and integration tests (cargo test)"
"rtptool|host|cargo|the vendored RTPatch reader's own tests"
"modlayer-host|host|cargo, vendor/cs-merger|the mod loader's host crates' tests (when vendor/cs-merger is present)"
"help-file|host|cargo, resources/help/METALSTO.chm|the real offline help file unpacks and checks (its ignored test)"
"csfit-test|host|gcc|the picture helper's core, on this machine (tools/csfit-test.sh)"
"fit-agree|host|gcc, python3|the lane's copy of the fit arithmetic agrees with the DLL's (tools/fit-agree-test.sh)"
"cybrid-save|host|python3|the Cybrid save tool on made-up saves, no game file (tools/cybrid-save-test.py)"
"cross-check|host|cargo, gcc|the Ogg encoder round trip and the CD table tests (tools/cross-check.sh)"
"dll-build|host|mingw-w64 (i686)|build CSFIT.DLL and WINMX.DLL (tools/build-csfit.sh, tools/build-ogg-winmm.sh)"
"dll-hash|host|mingw-w64; cargo for the opener|both DLLs and the help opener rebuild to the same bytes from any folder, the DLLs to the release's (the opener's pin is a WARN only) (tools/dll-hash-test.sh)"
"modlayer-build|host|vendor/cs-merger, i686-pc-windows-gnu target, mingw-w64|build the mod loader and test mods, check its hash and its notices (tools/build-modlayer.sh)"
"help-opener|host|x86_64-pc-windows-gnu target, mingw-w64|build the help opener MVIEWER2.EXE (tools/build-mviewer2.sh)"
"windows-build|host|x86_64-pc-windows-gnu target, mingw-w64|build CyberStormRevival.exe"
"wine-unit|wine|wine (64-bit), x86_64-pc-windows-gnu target, mingw-w64|the launcher's unit tests built for Windows, run under Wine"
"winmx|wine|wine (32-bit), mingw-w64 (i686), python3|WINMX.DLL answers the game's CD-audio calls (tools/winmx-test.sh)"
"modlayer-unit|wine|vendor/cs-merger, wine (32-bit), i686-pc-windows-gnu target, mingw-w64|the mod loader's own unit tests (tools/modlayer-unit-test.sh)"
"ignored-disc|game|game copy: disc|the install pipeline, reference hashes and help topics from the real disc (ignored cargo tests)"
"ignored-update|game|game copy: disc, update|Sierra's 1.1 update rebuilt from the real files (ignored cargo tests)"
"ignored-gog|game|game copy: disc, gog|the GOG pipeline, a source switch and GOG's help topics (ignored cargo tests)"
"audio-oracle|game|game copy: disc, oracle|the sound fix matches the community patch byte for byte (tools/audio-oracle.sh)"
"credits-lane|game|lane set-up|the Credits screen (tools/credits-test.sh)"
"settings-lane|game|lane set-up, wmctrl|Settings saves, rebuilds and plays (tools/settings-test.sh)"
"remove-lane|game|lane set-up|Uninstall leaves only the player's files (tools/remove-test.sh)"
"self-update-lane|game|lane set-up|Revival's own update (tools/self-update-test.sh)"
"save-lane|game|lane set-up, Pillow|saving and loading in the game (tools/save-test.sh)"
"dialogs-lane|game|lane set-up, Pillow|every window of the game's menu bar (tools/dialogs-test.sh)"
"fit-lane|game|lane set-up, Pillow, wmctrl, Xvfb, openbox, mingw-w64 (i686)|the picture fit at every size (tools/fit-test.sh)"
"help-lane|game|lane set-up, a launcher built with the offline help|the offline help (tools/help-test.sh)"
"install-flow-lane|game|lane set-up, game copy: gog|every path through Install (tools/install-flow-test.sh)"
"music-lane|game|lane set-up, CYBERSTORM_LAUNCHER_MUSIC (a launcher built with music)|the launcher's music (tools/music-test.sh)"
"modlayer-lane|game|lane set-up, MODLAYER_TEST_INSTALL (an install built with the loader)|the mod loader in the real game (tools/modlayer-test.sh)"
"help-upgrade-lane|game|lane set-up, HELP_UPGRADE_OLD_EXE (an earlier release's exe)|an older install's help is upgraded (tools/help-upgrade-test.sh)"
"update-lane|game|--network, lane set-up, game copy: gog|Sierra's 1.1 update and the GOG source (tools/update-test.sh)"
"cybrid-lane|game|--long, lane set-up, Pillow|playing as the Cybrids (tools/cybrid-test.sh)"
"cybrid-regress-lane|game|--long, lane set-up, OLD_LAUNCHER (the 0.2.2 exe)|human Hercs look as on 0.2.2 (tools/cybrid-regress.sh)"
)

field() { local IFS='|'; read -r -a f <<< "$1"; printf '%s' "${f[$2]}"; }
want_tier() { local t; for t in "${TIERS[@]}"; do [ "$t" = "$1" ] && return 0; done; return 1; }
want_step() {
    [ ${#ONLY[@]} -eq 0 ] && return 0
    local s; for s in "${ONLY[@]}"; do [ "$s" = "$1" ] && return 0; done; return 1
}
for s in "${ONLY[@]}"; do
    printf '%s\n' "${STEPS[@]}" | cut -d'|' -f1 | grep -qxF -- "$s" || { echo "unknown step: $s (see --list)" >&2; exit 2; }
done

if [ "$LIST" = 1 ]; then
    # The NEEDS column is as wide as its longest entry, so CHECKS always lines up.
    w=5
    for line in "${STEPS[@]}"; do n=$(field "$line" 2); [ "${#n}" -le "$w" ] || w=${#n}; done
    printf '%-20s %-5s %-*s %s\n' STEP TIER "$w" NEEDS CHECKS
    for line in "${STEPS[@]}"; do
        if ! want_tier "$(field "$line" 1)" || ! want_step "$(field "$line" 0)"; then continue; fi
        printf '%-20s %-5s %-*s %s\n' "$(field "$line" 0)" "$(field "$line" 1)" "$w" "$(field "$line" 2)" "$(field "$line" 3)"
    done
    cat <<'EOF'

"lane set-up" is: a game copy (disc), the lane prefix (tools/wine-lane.sh setup), its own desktop
off (tools/wine-lane.sh desktop off), a 1920 x 1080 virtual screen with a window manager on
$DISPLAY, xdotool, xwininfo, ImageMagick's import, and the launcher built (step windows-build).
Not run by this script: tools/modlayer-coverage.sh (line coverage, a measure with no pass mark),
tools/patch-oracle.sh (a listing for a person to read), tools/promo-shots.sh and
tools/review-shots.sh (screenshots for a person to look at).
EOF
    exit 0
fi

# ------------------------------------------------------------------ set-up
if [ -z "$LOGS" ]; then
    LOGS=$(mktemp -d "${TMPDIR:-/tmp}/revival-test-all.XXXXXX")
else
    mkdir -p "$LOGS" && LOGS=$(cd "$LOGS" && pwd)
fi
WORK=$(mktemp -d "${TMPDIR:-/tmp}/revival-test-all-work.XXXXXX")
PREFIXES=()
# cleanup: stop the Wine of every prefix this script made (through that prefix only), then
# remove the work folder. The logs stay.
# shellcheck disable=SC2317  # called by the EXIT trap
cleanup() {
    local p
    [ -z "${LANE_SNAPSHOT:-}" ] || rm -rf "$LANE_SNAPSHOT"
    for p in "${PREFIXES[@]}"; do
        WINEPREFIX="$p" wineserver -k >/dev/null 2>&1 || true
        WINEPREFIX="$p" wineserver -w >/dev/null 2>&1 || true
    done
    rm -rf "$WORK"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# The game copy's paths. game-dir.sh exports WINEPREFIX (the caller's, or the lane prefix under
# the game copy): the lanes use it; every other Wine step here sets a prefix of its own.
# shellcheck source=tools/game-dir.sh
source "$CRATE/tools/game-dir.sh"
LANE_PREFIX=$WINEPREFIX
LANE_SNAPSHOT=""

# lane_snapshot: before the first lane of the run, copy the prepared lane prefix beside itself, so
# what a failed lane leaves behind can be undone. Its drive links (dosdevices) are copied as links.
lane_snapshot() {
    [ -z "$LANE_SNAPSHOT" ] || return 0
    local snap
    snap="$(dirname "$LANE_PREFIX")/.test-all-snapshot-$$"
    rm -rf "$snap"
    cp -a --reflink=auto "$LANE_PREFIX" "$snap" || { rm -rf "$snap"; return 1; }
    LANE_SNAPSHOT=$snap
}
# lane_reset NAME STAMP: after lane NAME failed, keep the log, text and settings files it wrote in
# the prefix (newer than the file STAMP, under 20 MB each) in <logs>/NAME-prefix, stop Wine in the
# lane prefix only, and put the prefix back as it was before the first lane.
lane_reset() {
    local keep="$LOGS/$1-prefix" stamp=$2 f rel
    [ -n "$LANE_SNAPSHOT" ] && [ -d "$LANE_SNAPSHOT/drive_c" ] && [ -d "$LANE_PREFIX/drive_c" ] || return 1
    WINEPREFIX="$LANE_PREFIX" wineserver -k >/dev/null 2>&1 || true
    WINEPREFIX="$LANE_PREFIX" timeout 60 wineserver -w >/dev/null 2>&1 || true
    while IFS= read -r -d '' f; do
        rel=${f#"$LANE_PREFIX/"}
        mkdir -p "$keep/$(dirname "$rel")" && cp -p "$f" "$keep/$rel"
    done < <(find "$LANE_PREFIX/drive_c" -type f -newer "$stamp" -size -20M \
                 \( -iname '*.log' -o -iname '*.txt' -o -iname '*.toml' -o -iname '*.zip' \) -print0)
    rm -rf "$LANE_PREFIX.restoring"
    cp -a --reflink=auto "$LANE_SNAPSHOT" "$LANE_PREFIX.restoring" || { rm -rf "$LANE_PREFIX.restoring"; return 1; }
    rm -rf "$LANE_PREFIX" && mv "$LANE_PREFIX.restoring" "$LANE_PREFIX"
}

have() { command -v "$1" >/dev/null 2>&1; }
# rust_target T [DIR]: whether the Rust standard library for target T is installed, for the
# toolchain that DIR (default: the crate) uses; vendor/cs-merger pins its own.
rust_target() { have rustc && [ -d "$(cd "${2:-$CRATE}" && rustc --print sysroot)/lib/rustlib/$1" ]; }
# own_prefix NAME: print a new, empty Wine prefix folder under the work folder, remembered for
# clean-up. Wine fills it on first use.
own_prefix() { local p="$WORK/prefix-$1"; mkdir -p "$p"; PREFIXES+=("$p"); printf '%s' "$p"; }
# The Windows unit tests run with no sound device (the music's no-device test needs it) and
# without the Mono and Gecko installers Wine offers in a new prefix.
WINE_QUIET="mscoree,mshtml=;winealsa.drv,winepulse.drv,wineoss.drv,winecoreaudio.drv=d"

# Each step's needs: print the first missing thing and how to get it, and return 1; or return 0.
# need_tools TOOL...: every TOOL is on PATH.
need_tools() {
    local t
    for t in "$@"; do have "$t" || { echo "$t is not installed (the README, Building: What you need)"; return 1; }; done
}
need_target() { rust_target "$1" "${2:-}" || { echo "the Rust target $1 is not installed (rustup target add $1${2:+, in $2})"; return 1; }; }
# need_wine32: Wine can run 32-bit programs. Debian and Ubuntu's wine32 package puts its 32-bit
# half in an i386-unix folder; WINE32=1 says yes for a Wine built another way (WoW64).
need_wine32() {
    [ "${WINE32:-}" = 1 ] && return 0
    compgen -G "/usr/lib/i386-linux-gnu/wine/i386-unix" >/dev/null || compgen -G "/usr/lib*/wine/i386-unix" >/dev/null \
        || compgen -G "/opt/wine*/lib*/wine/i386-unix" >/dev/null \
        || { echo "no 32-bit Wine (Debian/Ubuntu: sudo dpkg --add-architecture i386, then sudo apt install wine32:i386; or WINE32=1 if yours runs 32-bit programs)"; return 1; }
}
need_modlayer() { [ -f "$CRATE/vendor/cs-merger/Cargo.toml" ] || { echo "vendor/cs-merger is not in this copy (the mod layer is not part of it)"; return 1; }; }
need_pillow() { python3 -I -c 'import PIL' 2>/dev/null || { echo "Python's Pillow is not installed (apt install python3-pil)"; return 1; }; }
need_game() { local m; m=$(game_copy_ready "$@" 2>&1) || { echo "$m"; return 1; }; }
need_flag() { [ "$1" = 1 ] || { echo "needs $2 (it $3)"; return 1; }; }
# need_lane: what every lane needs (see "lane set-up" in --list).
need_lane() {
    need_game disc || return 1
    # A prefix made by `tools/wine-lane.sh setup` has the disc as drive D: (its dosdevices link).
    { [ -d "$LANE_PREFIX/drive_c" ] && [ -e "$LANE_PREFIX/dosdevices/d:" ]; } \
        || { echo "no lane prefix at $LANE_PREFIX: run tools/wine-lane.sh setup, then tools/wine-lane.sh desktop off"; return 1; }
    need_tools wine xdotool xwininfo import || return 1
    [ -n "${DISPLAY:-}" ] || { echo "no virtual screen: start one (Xvfb :96 -screen 0 1920x1080x24 & then DISPLAY=:96 openbox &) and set DISPLAY=:96"; return 1; }
    xdotool getdisplaygeometry >/dev/null 2>&1 || { echo "the screen DISPLAY=$DISPLAY does not answer: start Xvfb and openbox on it"; return 1; }
    [ "$(xdotool getdisplaygeometry)" = "1920 1080" ] || { echo "the screen DISPLAY=$DISPLAY is not 1920 x 1080, which the lanes measure against"; return 1; }
    if have wmctrl && ! wmctrl -m >/dev/null 2>&1; then
        echo "no window manager on DISPLAY=$DISPLAY: start one (DISPLAY=$DISPLAY openbox &)"; return 1
    fi
    [ -f "$CRATE/target/x86_64-pc-windows-gnu/release/CyberStormRevival.exe" ] \
        || { echo "the launcher is not built: run tools/test-all.sh --only windows-build"; return 1; }
    # "[w]ineserver" so the pattern does not match the command line of this check itself. The
    # lane before this one may have just ended with a quick Wine call (a registry snapshot), whose
    # wineserver stays a few seconds after it: wait up to 20 s for that before calling the prefix busy.
    local i
    for i in $(seq 20); do
        WINEPREFIX="$LANE_PREFIX" bash "$CRATE/tools/prefix-pids.sh" "[w]ineserver" >/dev/null 2>&1 || break
        python3 -c "import time; time.sleep(1)"   # bash sleep can return at once on some hosts
    done
    if WINEPREFIX="$LANE_PREFIX" bash "$CRATE/tools/prefix-pids.sh" "[w]ineserver" >/dev/null 2>&1; then
        echo "Wine is running in the lane prefix $LANE_PREFIX (someone is using it): wait for it to finish"; return 1
    fi
}

# needs NAME: run the checks for step NAME (see STEPS).
needs() {
    case $1 in
        cargo-test|rtptool) need_tools cargo ;;
        help-file) need_tools cargo || return 1
                   [ -f "$CRATE/resources/help/METALSTO.chm" ] || { echo "resources/help/METALSTO.chm is not here (the README, Building: the offline help)"; return 1; } ;;
        modlayer-host) need_tools cargo && need_modlayer ;;
        csfit-test) need_tools gcc ;;
        fit-agree) need_tools gcc python3 ;;
        cybrid-save) need_tools python3 ;;
        cross-check) need_tools cargo gcc ;;
        dll-build|dll-hash) need_tools i686-w64-mingw32-gcc i686-w64-mingw32-windres sha256sum ;;
        modlayer-build) need_modlayer && need_tools cargo i686-w64-mingw32-gcc && need_target i686-pc-windows-gnu "$CRATE/vendor/cs-merger" ;;
        help-opener) need_tools cargo x86_64-w64-mingw32-gcc x86_64-w64-mingw32-objdump && need_target x86_64-pc-windows-gnu ;;
        windows-build) need_tools cargo x86_64-w64-mingw32-gcc x86_64-w64-mingw32-windres && need_target x86_64-pc-windows-gnu ;;
        wine-unit) need_tools cargo x86_64-w64-mingw32-gcc x86_64-w64-mingw32-windres && need_target x86_64-pc-windows-gnu ;;
        winmx) need_wine32 && need_tools i686-w64-mingw32-gcc python3 ;;
        modlayer-unit) need_modlayer && need_wine32 && need_tools cargo i686-w64-mingw32-gcc && need_target i686-pc-windows-gnu "$CRATE/vendor/cs-merger" ;;
        ignored-disc) need_tools cargo && need_game disc ;;
        ignored-update) need_tools cargo && need_game disc update ;;
        ignored-gog) need_tools cargo && need_game disc gog ;;
        audio-oracle) need_tools cargo && need_game disc oracle ;;
        settings-lane) need_lane && need_tools wmctrl ;;
        save-lane|dialogs-lane) need_lane && need_pillow ;;
        fit-lane) need_lane && need_pillow && need_tools wmctrl xprop Xvfb openbox i686-w64-mingw32-gcc ;;
        help-lane) need_lane || return 1
                   [ -f "$CRATE/resources/help/METALSTO.chm" ] || { echo "resources/help/METALSTO.chm is not here (the README, Building: the offline help)"; return 1; }
                   [ -f "$CRATE/resources/MVIEWER2.EXE" ] \
                       || { echo "the help opener is not built (run tools/test-all.sh --only help-opener)"; return 1; } ;;
        install-flow-lane) need_lane && need_game gog ;;
        music-lane) need_lane || return 1
                    [ -n "${CYBERSTORM_LAUNCHER_MUSIC:-}" ] || { echo "CYBERSTORM_LAUNCHER_MUSIC is unset: build the launcher with a track and set it"; return 1; } ;;
        modlayer-lane) need_lane || return 1
                       [ -n "${MODLAYER_TEST_INSTALL:-}" ] || { echo "MODLAYER_TEST_INSTALL is unset: make an install with the loader first (docs/modlayer-tests.md, real_modlayer_rebuild)"; return 1; } ;;
        help-upgrade-lane) need_lane || return 1
                           [ -f "${HELP_UPGRADE_OLD_EXE:-}" ] || { echo "HELP_UPGRADE_OLD_EXE does not name an earlier release's CyberStormRevival.exe"; return 1; } ;;
        update-lane) need_flag "$NETWORK" --network "downloads Sierra's 1.1 update" && need_lane && need_game gog ;;
        cybrid-lane) need_flag "$LONG" --long "runs for hours" && need_lane && need_pillow ;;
        cybrid-regress-lane) need_flag "$LONG" --long "runs for hours" && need_lane && need_pillow || return 1
                             [ -f "${OLD_LAUNCHER:-$CRATE/target/release-0.2.2/CyberStormRevival.exe}" ] \
                                 || { echo "no 0.2.2 launcher: set OLD_LAUNCHER to release 0.2.2's CyberStormRevival.exe"; return 1; } ;;
        *-lane) need_lane ;;
    esac
}

# run NAME: run step NAME in the crate folder; its exit status is the step's. Child scripts are
# run with bash, so a copy that lost the files' execute bits (a zip, a Windows checkout) works.
run() {
    cd "$CRATE" || return 2
    case $1 in
        cargo-test) cargo test --no-fail-fast ;;
        rtptool) cargo test --manifest-path vendor/rtptool/Cargo.toml --no-default-features ;;
        # Offline, so first download exactly the lock file's packages (a fresh machine has none);
        # with no network and a full cache the fetch fails harmlessly.
        modlayer-host) (cd vendor/cs-merger && { cargo fetch --locked >/dev/null 2>&1 || echo "(could not download the lock file's packages; using what is already downloaded)"; } \
                           && CARGO_TARGET_DIR="$CRATE/target/modlayer/cargo-host" \
                           cargo test --locked --offline -p injector-game -p injector-api -p injector-describe) ;;
        help-file) cargo test --lib -- --ignored --exact helpmap::tests::the_real_help_file_unpacks_and_checks ;;
        csfit-test) bash tools/csfit-test.sh ;;
        fit-agree) bash tools/fit-agree-test.sh ;;
        cybrid-save) python3 -I tools/cybrid-save-test.py ;;
        # (a) is the windows-build step; (c) repeats a part of cargo test, already built, in seconds.
        cross-check) SKIP_WINDOWS=1 bash tools/cross-check.sh ;;
        dll-build) bash tools/build-csfit.sh && bash tools/build-ogg-winmm.sh ;;
        dll-hash) bash tools/dll-hash-test.sh ;;
        # The build checks every package of the lock file against vendor/cs-merger/NOTICES.md
        # first; then a copy of the lock with a made-up package proves that check still refuses.
        modlayer-build) bash tools/build-modlayer.sh || return 1
                        cp vendor/cs-merger/Cargo.lock "$WORK/notices-check.lock"
                        printf '\n[[package]]\nname = "made-up-package"\nversion = "0.0.1"\n' >> "$WORK/notices-check.lock"
                        if bash tools/build-modlayer.sh --check-notices "$WORK/notices-check.lock"; then
                            echo "FAIL: the notices check let a package with no notice through"; return 1
                        fi
                        echo "ok: the notices check refused a package with no notice" ;;
        help-opener) bash tools/build-mviewer2.sh ;;
        windows-build) cargo build --release --target x86_64-pc-windows-gnu ;;
        wine-unit) local p; p=$(own_prefix unit)
                   WINEPREFIX="$p" WINEDEBUG=-all WINEDLLOVERRIDES="$WINE_QUIET" \
                   CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine cargo test --target x86_64-pc-windows-gnu ;;
        winmx) bash tools/winmx-test.sh ;;
        modlayer-unit) local p; p=$(own_prefix modlayer)
                       WINEPREFIX="$p" WINEDLLOVERRIDES="$WINE_QUIET" bash tools/modlayer-unit-test.sh ;;
        ignored-disc) mkdir -p "$WORK/lad"
                      CYBERSTORM_PRISTINE="$GAME_DISC" LOCALAPPDATA="$WORK/lad" \
                      cargo test --test install_pure -- --ignored --exact real_disc_pipeline reference_exe_hashes \
                      && CYBERSTORM_PRISTINE="$GAME_DISC" cargo test --lib -- --ignored --exact helpmap::tests::the_players_help_topics_resolve ;;
        # The install code keeps its own data under LOCALAPPDATA: a scratch folder of this run.
        ignored-update) mkdir -p "$WORK/lad"
                        CYBERSTORM_PRISTINE="$GAME_DISC" CYBERSTORM_UPDATE_FILE="$GAME_UPDATE_FILE" LOCALAPPDATA="$WORK/lad" \
                            cargo test --test install_pure -- --ignored --exact real_update_pipeline the_1_1_and_gog_editions_patch_cleanly \
                        && CYBERSTORM_PRISTINE="$GAME_DISC" CYBERSTORM_UPDATE_FILE="$GAME_UPDATE_FILE" \
                            cargo test --lib -- --ignored --exact update::tests::real_update_reproduces_sierras_files ;;
        ignored-gog) mkdir -p "$WORK/lad"
                     CYBERSTORM_PRISTINE="$GAME_DISC" CYBERSTORM_GOG="$GAME_GOG" LOCALAPPDATA="$WORK/lad" \
                     cargo test --test install_pure -- --ignored --exact real_gog_pipeline real_source_switch_leaves_nothing_of_the_old_source \
                     && CYBERSTORM_PRISTINE="$GAME_DISC" CYBERSTORM_GOG="$GAME_GOG" cargo test --lib -- --ignored --exact helpmap::tests::the_players_help_topics_resolve ;;
        audio-oracle) bash tools/audio-oracle.sh ;;
        credits-lane) bash tools/credits-test.sh ;;
        settings-lane) bash tools/settings-test.sh ;;
        remove-lane) bash tools/remove-test.sh ;;
        self-update-lane) bash tools/self-update-test.sh ;;
        save-lane) bash tools/save-test.sh ;;
        dialogs-lane) bash tools/dialogs-test.sh ;;
        fit-lane) bash tools/fit-test.sh ;;
        help-lane) bash tools/help-test.sh ;;
        install-flow-lane) CYBERSTORM_GOG="$GAME_GOG" bash tools/install-flow-test.sh ;;
        music-lane) bash tools/music-test.sh ;;
        modlayer-lane) bash tools/modlayer-test.sh "${MODLAYER_TEST_TAG:-d100}" "$MODLAYER_TEST_INSTALL" full ;;
        help-upgrade-lane) bash tools/help-upgrade-test.sh "$HELP_UPGRADE_OLD_EXE" ;;
        update-lane) CYBERSTORM_GOG="$GAME_GOG" bash tools/update-test.sh ;;
        cybrid-lane) bash tools/cybrid-test.sh ;;
        cybrid-regress-lane) bash tools/cybrid-regress.sh ;;
    esac
}

# tier_ready TIER: what the whole tier needs; prints the reason and returns 1 when it is missing.
tier_ready() {
    case $1 in
        host) have cargo || { echo "no Rust toolchain (cargo): install it from https://rustup.rs"; return 1; } ;;
        wine) { have wine && have wineserver; } || { echo "no Wine (Debian/Ubuntu: sudo dpkg --add-architecture i386, then sudo apt install wine wine64 wine32:i386)"; return 1; } ;;
        game) local m; m=$(game_copy_ready disc 2>&1) || { echo "$m (tools/game-dir.sh lists the layout)"; return 1; } ;;
    esac
}

# tier_has_step TIER: whether any step of TIER is selected.
tier_has_step() {
    local line
    for line in "${STEPS[@]}"; do
        [ "$(field "$line" 1)" = "$1" ] && want_step "$(field "$line" 0)" && return 0
    done
    return 1
}

# ------------------------------------------------------------------ run
NAMES=() RESULTS=() REASONS=() TIER_NOTES=()
record() { NAMES+=("$1"); RESULTS+=("$2"); REASONS+=("$3"); printf '%-20s %-6s %s\n' "$1" "$2" "$3"; }
echo "test-all: logs in $LOGS"
for tier in host wine game; do
    want_tier "$tier" || continue
    # A tier with no selected step (--only) is passed over in silence.
    tier_has_step "$tier" || continue
    tier_why=""
    if why=$(tier_ready "$tier"); then
        echo "== tier $tier"
    else
        tier_why="the $tier tier is skipped (see below)"
        TIER_NOTES+=("tier $tier skipped: $why")
        echo "== tier $tier: SKIPPED: $why"
    fi
    for line in "${STEPS[@]}"; do
        [ "$(field "$line" 1)" = "$tier" ] || continue
        name=$(field "$line" 0)
        want_step "$name" || continue
        if [ -n "$tier_why" ]; then record "$name" SKIP "$tier_why"; continue; fi
        if ! why=$(needs "$name" 2>&1); then record "$name" SKIP "${why:-a need is missing}"; continue; fi
        log="$LOGS/$name.log"
        lane=0
        if [ "$tier" = game ] && [[ $name == *-lane ]]; then
            lane=1
            if ! lane_snapshot; then
                record "$name" SKIP "the lane prefix $LANE_PREFIX could not be copied for the reset after a failure (disk full?)"; continue
            fi
            : > "$WORK/lane-stamp"
        fi
        start=$SECONDS
        if [ "$lane" = 1 ]; then
            ( export SHOTS="${SHOTS:-$LOGS/$name-shots}"; REVIVAL_RUN_DIR="$LOGS/$name-run" run "$name" ) > "$log" 2>&1 < /dev/null
        else
            ( REVIVAL_RUN_DIR="$LOGS/$name-run" run "$name" ) > "$log" 2>&1 < /dev/null
        fi
        rc=$?
        took="$((SECONDS - start)) s"
        case $rc in
            0) nw=$(grep -c -E '^ *WARN ' "$log" || true)
               if [ "$nw" -gt 0 ]; then record "$name" PASS "$took; $nw WARN line(s) in $log"; else record "$name" PASS "$took"; fi ;;
            77) why=$(grep -E '^ *SKIP' "$log" | tail -1 | sed 's/^ *SKIP:* *//')
                record "$name" SKIP "${why:-the step skipped itself (see $log)}" ;;
            *) record "$name" FAIL "exit $rc after $took; log: $log"
               tail -n 15 "$log" | sed 's/^/    | /'
               if [ "$lane" = 1 ]; then
                   if lane_reset "$name" "$WORK/lane-stamp"; then
                       echo "    lane prefix put back as before the first lane; what this lane left in it: $LOGS/$name-prefix"
                   else
                       echo "    the lane prefix could NOT be put back: later lanes may fail because of this one"
                   fi
               fi ;;
        esac
    done
done

# ------------------------------------------------------------------ summary
n_ok=0 n_bad=0 n_skip=0
echo
echo "== summary"
printf '%-20s %-6s %s\n' STEP RESULT "WHY / TIME"
for i in "${!NAMES[@]}"; do
    printf '%-20s %-6s %s\n' "${NAMES[$i]}" "${RESULTS[$i]}" "${REASONS[$i]}"
    case ${RESULTS[$i]} in PASS) n_ok=$((n_ok + 1)) ;; FAIL) n_bad=$((n_bad + 1)) ;; SKIP) n_skip=$((n_skip + 1)) ;; esac
done
for note in "${TIER_NOTES[@]}"; do echo "$note"; done
echo "total: $n_ok passed, $n_bad failed, $n_skip skipped (logs in $LOGS)"
[ "$n_bad" -eq 0 ]
