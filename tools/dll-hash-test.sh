#!/usr/bin/env bash
# dll-hash-test.sh - check that anyone can rebuild Revival's two 32-bit DLLs, CSFIT.DLL and
# WINMX.DLL, and its help opener MVIEWER2.EXE, byte for byte: the same bytes whatever folder the
# sources sit in, and the release's recorded SHA-256 (for the opener a warning only, see check 2).
#
# Usage: tools/dll-hash-test.sh
#   Copies the sources each DLL is built from (with its build script) to two scratch folders of
#   different path lengths under ${TMPDIR:-/tmp}, builds each DLL in both with the existing
#   scripts (tools/build-csfit.sh, tools/build-ogg-winmm.sh, tools/build-mviewer2.sh), and removes
#   the folders after. MVIEWER2.EXE is built from a copy of every tracked file (it links the
#   crate's library), with the path rewrite tools/release.sh uses (the cargo folder to /cargo,
#   the folder to /build), in a target folder of its own: about a minute per folder.
#   Nothing in this checkout is written. DLL_HASH_TEST_SRC names another tree to copy from
#   instead of this checkout (used to prove the test fails on a broken copy).
#
# Checks, for each DLL (each prints ok, FAIL or SKIP):
#   1. Two folders: the builds in the two folders are byte-identical. This holds whatever the
#      compiler version and is the real test that the builds do not depend on the folder.
#   2. The release's hash: the build's SHA-256 equals EXPECTED_CSFIT_SHA256 /
#      EXPECTED_WINMX_SHA256 / EXPECTED_MVIEWER2_SHA256, read (never changed) from tools/release.sh. The bytes depend on
#      the compiler, and the version the expected values were made with is recorded only in the
#      comment above each value in release.sh, as "mingw-w64 13" (13 is read here as the major
#      version of i686-w64-mingw32-gcc, which is what `gcc -dumpversion` shows: "13-win32"). A
#      mismatch with a DIFFERENT major version prints SKIP and the reason, not FAIL; a mismatch
#      with the same major version is a FAIL. A missing record or value is a set-up error.
#      MVIEWER2.EXE is different: a hash other than EXPECTED_MVIEWER2_SHA256 prints a WARN line
#      naming both hashes and is never a failure (decided by the maintainer
#      2026-12-19). The opener links the crate's library, so every ordinary change to src/ it uses, to
#      Cargo.lock or to the Rust version moves its hash, and a hard pin would fail everyday work
#      for no defect. Its check 1 (the same bytes from two folders) stays a hard FAIL: that is
#      what proves anyone can rebuild it. The DLLs' checks are unchanged.
#
# Exit: 0 when nothing failed (SKIP and WARN lines included); 1 a check failed; 2 bad set-up (a
# build failed, or release.sh has no expected value); 77 SKIP when the compiler is missing.
#
# Needs: mingw-w64 (i686-w64-mingw32-gcc, -ar, -windres, -objdump), sha256sum, cmp. For
# MVIEWER2.EXE also cargo with the x86_64-pc-windows-gnu target, x86_64-w64-mingw32-gcc and
# -objdump, and python3; without them that one check prints SKIP.
# Linux, or any system with bash and mingw-w64 (the build scripts are bash).

set -euo pipefail

CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC=${DLL_HASH_TEST_SRC:-$CRATE}

for tool in i686-w64-mingw32-gcc i686-w64-mingw32-ar i686-w64-mingw32-windres i686-w64-mingw32-objdump sha256sum cmp; do
    command -v "$tool" >/dev/null 2>&1 || { echo "SKIP: $tool is not installed"; exit 77; }
done

work=$(mktemp -d "${TMPDIR:-/tmp}/dll-hash-test.XXXXXX")
trap 'rm -rf "$work"' EXIT
# Two folders whose paths differ in length and in every name.
A="$work/a"
B="$work/second-copy-with-a-much-longer-name/and/deeper/still"

fail=0 warned=0
ok()   { echo "   ok   $1"; }
bad()  { echo "   FAIL $1"; fail=1; }
skip() { echo "   SKIP $1"; }
warn() { echo "   WARN $1"; warned=1; }

# The compiler's major version, e.g. 13 from "13-win32".
gcc_major=$(i686-w64-mingw32-gcc -dumpversion | sed 's/[^0-9].*//')
echo "== compiler: $(i686-w64-mingw32-gcc --version | head -1) (major version $gcc_major)"

# expected NAME: print the expected SHA-256 of NAME (CSFIT or WINMX) from release.sh.
expected() {
    sed -n "s/^EXPECTED_$1_SHA256=\"\([0-9a-f]\{64\}\)\"\$/\1/p" "$SRC/tools/release.sh"
}
# record NAME: print the comment block above NAME's expected value in release.sh.
record() {
    awk -v key="EXPECTED_$1_SHA256=" '
        /^#/ { block = block "\n" $0; next }
        index($0, key) == 1 { print block; exit }
        { block = "" }' "$SRC/tools/release.sh"
}
# recorded NAME: print the major mingw-w64 version named in that block (the last mention), or nothing.
recorded() { record "$1" | grep -o 'mingw-w64 [0-9][0-9]*' | tail -1 | sed 's/.* //'; }
# recorded_rust NAME: print the Rust version named in that block as "rustc X.Y.Z", or nothing.
recorded_rust() { record "$1" | grep -o 'rustc [0-9][0-9.]*[0-9]' | tail -1 | sed 's/.* //'; }

# copy DEST PATH...: copy the named paths of the source tree to DEST, keeping their places. A
# path "." copies every file git tracks (or, outside a git checkout, all but target/ and .git).
copy() {
    local dest=$1; shift
    mkdir -p "$dest"
    if printf '%s\n' "$@" | grep -qx '\.'; then
        if git -C "$SRC" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
            (cd "$SRC" && git ls-files -z | tar --null -T - -cf -) | tar -xf - -C "$dest"
        else
            (cd "$SRC" && tar --exclude=./target --exclude=./.git -cf - .) | tar -xf - -C "$dest"
        fi
    else
        (cd "$SRC" && cp -r --parents "$@" "$dest/")
    fi
}
cargo_home=${CARGO_HOME:-$HOME/.cargo}
# build_args NAME FOLDER: the extra arguments NAME's build script takes, one per line: for
# MVIEWER2 the path rewrite of tools/release.sh, with FOLDER as the crate.
build_args() {
    [ "$1" = MVIEWER2 ] || return 0
    printf '%s\n' --config "target.x86_64-pc-windows-gnu.rustflags=[\"--remap-path-prefix=$cargo_home=/cargo\", \"--remap-path-prefix=$2=/build\"]"
}

# check NAME SCRIPT OUTPUT PATH...: build with SCRIPT in both folders from copies of PATH...,
# then run checks 1 and 2 on OUTPUT (relative to the folder).
check() {
    local name=$1 script=$2 output=$3; shift 3
    local folder hash_a want rec rust="" major=$gcc_major args
    echo "== $name"
    for folder in "$A" "$B"; do
        rm -rf "$folder"
        copy "$folder" "$script" "$@"
        mkdir -p "$folder/resources" # tools/build-csfit.sh also copies its DLL here
        mapfile -t args < <(build_args "$name" "$folder")
        bash "$folder/$script" "${args[@]}" > "$work/build.log" 2>&1 \
            || { cat "$work/build.log"; echo "$name did not build in $folder"; exit 2; }
    done
    if cmp -s "$A/$output" "$B/$output"; then
        ok "$name: the same bytes from two folders"
    else
        bad "$name: the bytes differ between two folders ($(sha256sum < "$A/$output" | cut -c1-16)... and $(sha256sum < "$B/$output" | cut -c1-16)...)"
    fi
    hash_a=$(sha256sum < "$A/$output" | cut -d' ' -f1)
    want=$(expected "$name")
    rec=$(recorded "$name")
    [ -n "$want" ] || { echo "tools/release.sh has no EXPECTED_${name}_SHA256"; exit 2; }
    [ -n "$rec" ] || { echo "tools/release.sh records no mingw-w64 version above EXPECTED_${name}_SHA256"; exit 2; }
    if [ "$name" = MVIEWER2 ]; then
        major=$x64_major; rust=$(recorded_rust "$name")
        [ -n "$rust" ] || { echo "tools/release.sh records no rustc version above EXPECTED_${name}_SHA256"; exit 2; }
    fi
    if [ "$hash_a" = "$want" ]; then
        ok "$name: SHA-256 $hash_a is the release's"
    elif [ "$name" = MVIEWER2 ]; then
        # A warning, never a failure (since 2026-12-19): see check 2 in the header.
        warn "$name: built SHA-256 $hash_a differs from the pinned $want (pin made with rustc $rust, mingw-w64 $rec; this is rustc ${rustc_version:-unknown}, mingw-w64 $major); expected after any change to the code it links"
    elif [ "$rec" != "$major" ]; then
        skip "$name: SHA-256 $hash_a is not the release's $want, but the release's was made with mingw-w64 $rec and this compiler is $major, so the bytes may differ for that reason alone"
    else
        bad "$name: SHA-256 $hash_a is not the release's $want (same compiler version)"
    fi
}

check CSFIT tools/build-csfit.sh target/csfit/CSFIT.DLL csfit
check WINMX tools/build-ogg-winmm.sh target/ogg-winmm/WINMX.DLL vendor/ogg-winmm vendor/libogg vendor/libvorbis
# The help opener: Rust and the 64-bit MinGW; a SKIP line, not a failure, when they are missing.
x64_major="" rustc_version="" mv2_why=""
for tool in cargo rustc x86_64-w64-mingw32-gcc x86_64-w64-mingw32-objdump python3; do
    command -v "$tool" >/dev/null 2>&1 || { mv2_why="$tool is not installed"; break; }
done
if [ -z "$mv2_why" ]; then
    x64_major=$(x86_64-w64-mingw32-gcc -dumpversion | sed 's/[^0-9].*//')
    rustc_version=$(cd "$SRC" && rustc --version | awk '{print $2}')
    [ -d "$(cd "$SRC" && rustc --print sysroot)/lib/rustlib/x86_64-pc-windows-gnu" ] \
        || mv2_why="the Rust target x86_64-pc-windows-gnu is not installed"
fi
if [ -n "$mv2_why" ]; then
    echo "== MVIEWER2"; skip "MVIEWER2: $mv2_why"
else
    check MVIEWER2 tools/build-mviewer2.sh target/x86_64-pc-windows-gnu/release/mviewer2.exe .
fi

[ $fail -eq 0 ] && echo "dll-hash-test: pass$([ $warned -eq 0 ] || echo ' (with a WARN line above)')" || echo "dll-hash-test: FAILED"
exit $fail
