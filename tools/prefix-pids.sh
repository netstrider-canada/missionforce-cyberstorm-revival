#!/usr/bin/env bash
# prefix-pids.sh PATTERN - print the ids of the processes whose command line matches PATTERN
# (pgrep -f -i) AND that run in this Wine prefix (their environment names $WINEPREFIX), one per
# line, oldest first. The lane tests use it instead of a bare pgrep so that two lanes, each on its
# own prefix and virtual screen, can run side by side without seeing each other's game or Revival.
# Exit 0 when one or more matched, 1 when none did (as pgrep).
set -u
: "${WINEPREFIX:?set WINEPREFIX}"
found=1
for p in $(pgrep -f -i "$1" || true); do
  { tr "\0" "\n" < "/proc/$p/environ"; } 2>/dev/null | grep -qxF "WINEPREFIX=$WINEPREFIX" && { echo "$p"; found=0; }
done
exit $found
