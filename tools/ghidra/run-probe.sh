#!/usr/bin/env bash
# run-probe.sh - run Probe.java headless, read-only, on an existing Ghidra project of the game.
#
# Usage: GHIDRA=<ghidra install dir> tools/ghidra/run-probe.sh <project dir> <program> <mode> <out> args...
#   <project dir>  the folder holding the Ghidra project "cstorm" (made once by importing CSTORM.exe
#                  and CWARSDLL.DLL with analyzeHeadless ... -import ... -postScript LabelImports.java)
#   <program>      CSTORM.exe or CWARSDLL.DLL
#   <mode> <out> args...  see the header of Probe.java (dec, xref, imp, const, dis)
# Needs Ghidra 12.2 (Java 25). The log of the last run is written beside <out> as last-run.log.
set -euo pipefail
GHIDRA=${GHIDRA:?set GHIDRA to the Ghidra install folder}
proj=${1:?project dir}; prog=${2:?program}; shift 2
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
out=$2   # after the shift: $1 = mode, $2 = output file
"$GHIDRA/support/analyzeHeadless" "$proj" cstorm -process "$prog" -noanalysis -readOnly \
    -scriptPath "$here" -postScript Probe.java "$@" > "$(dirname "$out")/last-run.log" 2>&1
tail -3 "$(dirname "$out")/last-run.log"
