# game-dir.sh - the one setting that says where the game copy lives, and every default path the
# lane tests and oracles derive from it. Source it (`source tools/game-dir.sh`); it defines
# variables and one function and runs nothing else.
#
# The setting: CYBERSTORM_GAME_DIR, default $HOME/games/cyberstorm. Put the game copy anywhere and
# point this at it once; every lane under tools/ reads its defaults from here. The game copy never
# goes into this repo, nor anything taken from it.
#
# The folder layout expected under CYBERSTORM_GAME_DIR (create only the parts the lanes you run need):
#   cd-pristine/          a folder copy of the CyberStorm CD, untouched: it holds CSTORM/CSTORM.exe,
#                         CSTORM/CWARSDLL.DLL and CSTORM/CYBDATA2/3/4.RBX. `tools/wine-lane.sh setup`
#                         takes it as drive D:; the oracles read its CSTORM/ folder; the ignored
#                         tests in tests/install_pure.rs take it as CYBERSTORM_PRISTINE.
#   wineprefix/           the Wine prefix, made by `tools/wine-lane.sh setup "$GAME_DISC"`.
#   cyberstorm1.iso       a disc image `setup` builds beside the prefix (drive D:: of the prefix).
#   launcher/             where `tools/wine-lane.sh start` copies the launcher it runs (beside the prefix).
#   shots/                screenshots of `tools/wine-lane.sh shot` (made on use).
#   gog/                  optional: a GOG copy of the game (unpacked or installed; holds CSTORM.EXE),
#                         for tools/install-flow-test.sh and tools/update-test.sh.
#   CSTORM11.EXE          optional: Sierra's 1.1 update file, for the ignored tests that read
#                         CYBERSTORM_UPDATE_FILE (the lanes download the update themselves).
#   oracle/               optional: the community patch's CYBDATA2/3/4.RBX and oracle.sha256, for
#                         tools/audio-oracle.sh.
#   patched/              the output folder of tools/patch-oracle.sh (made on use).
#   music/                optional: a launcher music track (a module file and its <file>.toml
#                         sidecar), named by CYBERSTORM_LAUNCHER_MUSIC when building a launcher
#                         with music, which tools/music-test.sh needs.
# The prefix, the disc image and the launcher folder sit side by side because the lanes find the
# last two from the prefix ($WINEPREFIX/../launcher, $WINEPREFIX/../cyberstorm1.iso): a prefix moved
# elsewhere with WINEPREFIX takes them along.
#
# Overrides, each kept from before this file and each winning over the setting:
#   WINEPREFIX            the Wine prefix (default $CYBERSTORM_GAME_DIR/wineprefix).
#   CYBERSTORM_PRISTINE   the disc copy (default $CYBERSTORM_GAME_DIR/cd-pristine), as for the tests.
#   CYBERSTORM_GOG        the GOG copy. tools/install-flow-test.sh and tools/update-test.sh, which
#                         always need one, default to $CYBERSTORM_GAME_DIR/gog. The lanes that only
#                         switch to GOG when asked (SAVE_GOG, DIALOGS_GOG, FIT_GOG, HELP_GOG,
#                         CYBRID_GOG, SETTINGS_GOG) take CYBERSTORM_GOG when their own is unset,
#                         and run from the disc when both are unset.
#   CYBERSTORM_UPDATE_FILE  Sierra's 1.1 update file (default $CYBERSTORM_GAME_DIR/CSTORM11.EXE).
#   SHOTS                 a lane's screenshot folder (default: a folder in this run's own folder).
#   Positional arguments of tools/audio-oracle.sh and tools/patch-oracle.sh still win too.
#
# This run's own folder, REVIVAL_RUN_DIR: the lanes' screenshots and the Wine logs of
# tools/wine-lane.sh go there, so two lanes run side by side, or two people on one machine, never
# write over each other's files. When it is unset, revival_run_dir below makes a new folder with
# mktemp under ${TMPDIR:-/tmp} and says where; tools/test-all.sh sets one per step in its logs.
#
# Defines (for the sourcing script): CYBERSTORM_GAME_DIR and WINEPREFIX (both exported, so a lane
# started with another HOME, e.g. for a sound device, still finds the same copy), GAME_DISC,
# GAME_CSTORM (the disc's CSTORM folder), GAME_GOG, GAME_UPDATE_FILE, GAME_ORACLE, GAME_PATCHED,
# GAME_SHOTS, GAME_MUSIC, and the functions game_copy_ready and revival_run_dir below.
# Works under `set -euo pipefail`; needs HOME only when CYBERSTORM_GAME_DIR is unset.

# The GAME_* paths are read by the scripts that source this file, not here.
# shellcheck disable=SC2034
export CYBERSTORM_GAME_DIR="${CYBERSTORM_GAME_DIR:-${HOME:?set HOME or CYBERSTORM_GAME_DIR}/games/cyberstorm}"
export WINEPREFIX="${WINEPREFIX:-$CYBERSTORM_GAME_DIR/wineprefix}"
GAME_DISC="${CYBERSTORM_PRISTINE:-$CYBERSTORM_GAME_DIR/cd-pristine}"
GAME_CSTORM="$GAME_DISC/CSTORM"
GAME_GOG="${CYBERSTORM_GOG:-$CYBERSTORM_GAME_DIR/gog}"
GAME_UPDATE_FILE="${CYBERSTORM_UPDATE_FILE:-$CYBERSTORM_GAME_DIR/CSTORM11.EXE}"
GAME_ORACLE="$CYBERSTORM_GAME_DIR/oracle"
GAME_PATCHED="$CYBERSTORM_GAME_DIR/patched"
GAME_SHOTS="$CYBERSTORM_GAME_DIR/shots"
GAME_MUSIC="$CYBERSTORM_GAME_DIR/music"

# game_copy_ready [PART...]: whether each named part of the game copy is there (default: disc).
#   Parts: disc (the CD copy's CSTORM/CSTORM.exe), prefix (a Wine prefix made by setup), gog (a
#   GOG copy's CSTORM.EXE), update (the 1.1 update file), oracle (oracle/oracle.sha256), music (a
#   module in music/). Returns 0 when all are there; otherwise prints one plain line to stderr
#   naming the first missing folder or file and the setting that moves it, and returns 1 (2 for a
#   part name it does not know). A caller such as a test runner can skip the game tier on 1.
game_copy_ready() {
  local part want how
  [ $# -gt 0 ] || set -- disc
  for part in "$@"; do
    how=""
    case $part in
      disc)   want="$GAME_CSTORM/CSTORM.exe"; how=CYBERSTORM_PRISTINE ;;
      prefix) want="$WINEPREFIX/drive_c"; how=WINEPREFIX ;;
      gog)    want="$GAME_GOG/CSTORM.EXE"; how=CYBERSTORM_GOG ;;
      update) want="$GAME_UPDATE_FILE"; how=CYBERSTORM_UPDATE_FILE ;;
      oracle) want="$GAME_ORACLE/oracle.sha256" ;;
      music)  want="$GAME_MUSIC/<track>.toml"; compgen -G "$GAME_MUSIC/*.toml" >/dev/null && continue ;;
      *) echo "game_copy_ready: unknown part '$part' (disc, prefix, gog, update, oracle, music)" >&2; return 2 ;;
    esac
    [ "$part" != music ] && [ -e "$want" ] && continue
    echo "no game copy here: $want is missing; set CYBERSTORM_GAME_DIR (now $CYBERSTORM_GAME_DIR) to the folder holding the game copy${how:+, or $how}" >&2
    return 1
  done
}

# revival_run_dir: make sure REVIVAL_RUN_DIR names this run's own folder, and export it so the
#   scripts this one starts (tools/wine-lane.sh) write there too. A set REVIVAL_RUN_DIR is used
#   as it is (made if missing); an unset one becomes a new folder from mktemp, named on stderr.
#   The folder is kept afterwards: it holds what the run left for a person to look at.
revival_run_dir() {
  if [ -n "${REVIVAL_RUN_DIR:-}" ]; then
    mkdir -p "$REVIVAL_RUN_DIR"
  else
    REVIVAL_RUN_DIR=$(mktemp -d "${TMPDIR:-/tmp}/revival-run.XXXXXX")
    echo "this run's logs and screenshots: $REVIVAL_RUN_DIR" >&2
  fi
  export REVIVAL_RUN_DIR
}
