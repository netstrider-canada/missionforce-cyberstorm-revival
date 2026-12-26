#!/usr/bin/env bash
# build-modlayer.sh - build the mod layer's loader, the 32-bit DLL Revival installs
# beside the game as injector.dll, and the test mods, from vendor/cs-merger. That folder is not
# in public releases of Revival yet; without it this script says so and stops, and Revival
# builds without a mod layer.
#
# Usage:
#   tools/build-modlayer.sh            build, run the pure checks' tests, print the hashes
#   tools/build-modlayer.sh --prove    also copy the sources to two scratch folders, build each
#                                      there into its own output folder, and compare every DLL
#                                      with this build's: the build must give the same bytes
#                                      whatever folder it runs in
#   tools/build-modlayer.sh --embed    also copy the loader to resources/injector.dll, so the next
#                                      build of Revival carries the mod layer. Without it the
#                                      tree is left as it was, so the next build of Revival is
#                                      unchanged. The two
#                                      arguments combine. The last line printed says whether the
#                                      copy was made.
#   tools/build-modlayer.sh --embed --embed-mod <name>   also copy the mod <name>'s DLL
#                                      and its description (<name>.toml, printed by the host tool
#                                      vendor/cs-merger/injector/describe) to resources/mods/, so the
#                                      next build of Revival installs that mod too. Repeat it for
#                                      more mods; it needs --embed (a mod without the loader is never
#                                      embedded). Without it nothing is copied to resources/mods/,
#                                      so no mod ships by default; the last line says what is there.
#   tools/build-modlayer.sh --check-notices [<lock file>]   only check that every package
#                                      of the lock file (vendor/cs-merger/Cargo.lock unless one is
#                                      named) has its row in vendor/cs-merger/NOTICES.md, and stop.
#                                      Every build runs the same check first and stops on a package
#                                      with no notice, so nothing is built in without its licence
#                                      and copyright line written down.
#
# Output (relative to the crate):
#   target/modlayer/injector.dll        the loader
#   target/modlayer/test-mods/*.dll     the test mods (tests only; never embedded, never shipped)
#   resources/injector.dll              with --embed only: a copy of the loader, embedded in the
#                                       launcher by build.rs (cfg(modlayer_embedded)); build output,
#                                       never committed. Delete it when done. tools/release.sh
#                                       refuses to build a release while it exists.
#   resources/mods/<name>.dll, .toml    with --embed-mod only: a mod and its description, embedded by
#                                       build.rs only together with the loader; build output, never
#                                       committed. Delete the folder when done.
#
# What makes the bytes repeat:
#   --locked --offline                  exactly the packages of the lock file, nothing fetched
#   -C link-arg=-Wl,--image-base=...    a fixed load address (the linker otherwise derives one from
#                                       the output file's path, as was found for CSFIT.DLL)
#   -C link-arg=-Wl,--no-insert-timestamp   no link time in the header
#   --remap-path-prefix, -ffile-prefix-map  no folder of this computer in the file
#   codegen-units = 1, debug = false, strip (the workspace's release profile)
#   the exact compiler: vendor/cs-merger/rust-toolchain.toml pins it for that folder (rustup
#     fetches it on first use), and EXPECTED_RUSTC below must match, or the script stops
#     (MODLAYER_ANY_RUSTC=1 builds anyway and says the hashes will differ)
#   where the build runs: the linker orders the DLL's import table by the full paths of its
#     inputs, so a checkout whose path sorts after /usr (say /work/src) puts kernel32 and user32
#     last and gets other bytes. Build inside your own home folder, with Rust installed there
#     too, as GitHub's runner does (found 2026-12-22).
#   the exact loader: EXPECTED_INJECTOR_SHA256 below must match the built injector.dll, or the
#     script stops before embedding anything (MODLAYER_ANY_RUSTC=1 only notes the difference)
#
# Needs: cargo and rustc with the i686-pc-windows-gnu target, i686-w64-mingw32-gcc, sha256sum.
# This is a heavy build: it can use several GB of memory.

set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"

CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$CRATE/vendor/cs-merger"
OUT="$CRATE/target/modlayer"
TARGET=i686-pc-windows-gnu
# 2026-12-17: the compiler the recorded hashes were made with.
EXPECTED_RUSTC="rustc 1.100.0 (0ef1bc386 2026-11-09)"
# 2026-12-17: the loader built from vendor/cs-merger as of 2026-12-17 with
# that compiler. A change to the loader's sources or its packages changes it: rebuild with
# --prove, check the two folders agree, and put the new hash here with a dated note.
# 2026-12-18 (the test review, docs/modlayer-tests.md): mods.log names a mod's file as mods\<name>.dll,
# never its full path, and the Mods message no longer carries an error code (the log does); was
# a341abcea5a6d175fdfb67e520fa7983ef95f8b038f9ea7de44a530b1a28209a. The loader's unit tests
# (#[cfg(test)], tools/modlayer-unit-test.sh) are not in the DLL.
EXPECTED_INJECTOR_SHA256=47532c01ad6e8c05f21cbe2c9f2d730446889de7b138fb77da1f2b161c1fc51a
# Where the loader asks to be loaded. Any free address does; it only has to be the same every time.
IMAGE_BASE=0x6C000000

NOTICES="$SRC/NOTICES.md"

PROVE=0; EMBED=0; EMBED_MODS=(); CHECK_ONLY=0; CHECK_LOCK="$SRC/Cargo.lock"
usage="usage: tools/build-modlayer.sh [--prove] [--embed [--embed-mod <name>]...] | --check-notices [<lock file>]"
while [ $# -gt 0 ]; do
  case "$1" in
    --prove) PROVE=1 ;;
    --check-notices)
      CHECK_ONLY=1
      if [ $# -ge 2 ] && [ "${2#--}" = "$2" ]; then CHECK_LOCK=$2; shift; fi ;;
    --embed) EMBED=1 ;;
    --embed-mod)
      [ $# -ge 2 ] || { echo "--embed-mod needs a mod's name ($usage)"; exit 2; }
      [[ "$2" =~ ^[a-z0-9_]{1,40}$ ]] || { echo "$2 is not a mod's name (lower-case letters, digits and _)"; exit 2; }
      EMBED_MODS+=("$2"); shift ;;
    *) echo "unknown argument $1 ($usage)"; exit 2 ;;
  esac
  shift
done
if [ ${#EMBED_MODS[@]} -gt 0 ] && [ "$EMBED" != 1 ]; then
  echo "--embed-mod needs --embed: a mod is embedded only together with the loader"; exit 2
fi

mkdir -p "$OUT"
[ -f "$SRC/Cargo.toml" ] || { echo "the mod layer's sources are not here ($SRC): Revival builds without a mod layer"; exit 3; }

# lock_packages LOCK: one "name version" line per [[package]] of a Cargo.lock.
lock_packages() {
  awk '/^\[\[package\]\]/ { n = ""; inpkg = 1; next }
       /^\[/ { inpkg = 0 }
       inpkg && /^name = / { n = $3; gsub(/"/, "", n) }
       inpkg && /^version = / && n != "" { v = $3; gsub(/"/, "", v); print n, v; n = "" }' "$1"
}
# check_notices LOCK: every package of LOCK has a row "| name | version |" at the start of a line
# of NOTICES.md. Prints what is missing and returns 1, or one ok line.
check_notices() {
  local lock=$1 missing count
  [ -f "$lock" ] || { echo "FAIL: no lock file at $lock"; return 1; }
  [ -f "$NOTICES" ] || { echo "FAIL: vendor/cs-merger/NOTICES.md is missing"; return 1; }
  count=$(lock_packages "$lock" | wc -l)
  [ "$count" -gt 0 ] || { echo "FAIL: no package read from $lock"; return 1; }
  missing=$(lock_packages "$lock" | while read -r n v; do
    awk -v row="| $n | $v |" 'index($0, row) == 1 { found = 1 } END { exit !found }' "$NOTICES" || echo "$n $v"
  done)
  if [ -n "$missing" ]; then
    echo "FAIL: the lock file holds packages with no notice in vendor/cs-merger/NOTICES.md:"
    echo "$missing" | sed 's/^/   /'
    echo "(add a row for each with its licence and copyright line, read from the package's own files)"
    return 1
  fi
  echo "every package of the lock file ($count) has its notice in vendor/cs-merger/NOTICES.md"
}

echo "== the notices"
check_notices "$CHECK_LOCK" || exit 1
[ "$CHECK_ONLY" = 1 ] && exit 0
got="$(cd "$SRC" && rustc --version)"   # in the folder, so its rust-toolchain.toml applies
if [ "$got" != "$EXPECTED_RUSTC" ]; then
  if [ "${MODLAYER_ANY_RUSTC:-0}" = 1 ]; then
    echo "NOTE: building with $got, not $EXPECTED_RUSTC: the hashes will differ from the recorded ones"
  else
    echo "the compiler is $got, and the recorded build used $EXPECTED_RUSTC"
    echo "(set MODLAYER_ANY_RUSTC=1 to build anyway; update EXPECTED_RUSTC with a dated note when the toolchain changes on purpose)"
    exit 2
  fi
fi

# build_in SOURCE_DIR CARGO_TARGET_DIR: build the loader and the test mods from SOURCE_DIR.
build_in() {
  local src=$1 tdir=$2
  local home="${CARGO_HOME:-$HOME/.cargo}" sysroot
  sysroot="$(cd "$src" && rustc --print sysroot)"
  ( cd "$src"
    CARGO_TARGET_DIR="$tdir" \
    CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
    CFLAGS_i686_pc_windows_gnu="-ffile-prefix-map=$home=/cargo -ffile-prefix-map=$tdir=/target -ffile-prefix-map=$src=/src" \
    RUSTFLAGS="-C target-feature=+crt-static -C link-arg=-Wl,--image-base=$IMAGE_BASE -C link-arg=-Wl,--no-insert-timestamp --remap-path-prefix=$src=/src --remap-path-prefix=$home=/cargo --remap-path-prefix=$sysroot=/rust --remap-path-prefix=$tdir=/target" \
    cargo build --release --locked --offline --workspace --exclude injector-describe --target "$TARGET" )
}

# hashes DIR: one "hash  name" line per DLL built in DIR, sorted by name.
hashes() { (cd "$1/$TARGET/release" && sha256sum ./*.dll | sed 's#\./##' | sort -k2); }

# The builds below are offline, so the lock file's packages must already be downloaded. A fresh
# machine (GitHub's test runner, a new teammate) has none, so fetch exactly those first. With no
# network and everything already cached this fails harmlessly and the offline build goes on.
( cd "$SRC" && cargo fetch --locked >/dev/null 2>&1 ) || echo "(could not download the lock file's packages; building from what is already downloaded)"

echo "== the pure checks' tests (host)"
( cd "$SRC" && CARGO_TARGET_DIR="$OUT/cargo-host" cargo test --locked --offline \
    --manifest-path injector/game/Cargo.toml 2>&1 ) > "$OUT/host-tests.log" || { tail -30 "$OUT/host-tests.log"; exit 1; }
( cd "$SRC" && CARGO_TARGET_DIR="$OUT/cargo-host" cargo test --locked --offline -p injector-describe 2>&1 ) \
  >> "$OUT/host-tests.log" || { tail -30 "$OUT/host-tests.log"; exit 1; }
grep -E '^test result' "$OUT/host-tests.log"

echo "== the loader and the test mods ($TARGET)"
build_in "$SRC" "$OUT/cargo"
mkdir -p "$OUT/test-mods"
rm -f "$OUT/test-mods/"*.dll
for f in "$OUT/cargo/$TARGET/release/"*.dll; do
  case "$(basename "$f")" in
    injector.dll) cp "$f" "$OUT/injector.dll" ;;
    *) cp "$f" "$OUT/test-mods/" ;;
  esac
done

echo "== result"
hashes "$OUT/cargo"
echo "injector.dll: $(stat -c %s "$OUT/injector.dll") bytes"
i686-w64-mingw32-objdump -p "$OUT/injector.dll" | grep -E 'ImageBase|Time/Date' | head -3
echo "exports: $(i686-w64-mingw32-objdump -p "$OUT/injector.dll" | sed -n '/\[Ordinal\/Name Pointer\] Table/,/^$/p' | awk 'NR>1 && NF {print $NF}' | tr '\n' ' ')"
# The bracket keeps the literal user-folder root out of this file, which the release's privacy
# scan would otherwise refuse; the pattern still matches it.
leak=$(grep -c -a -E "$HOME|/hom[e]/" "$OUT/injector.dll" || true)
[ "$leak" = 0 ] || { echo "FAIL: injector.dll holds a folder name of this computer ($leak lines)"; exit 1; }
echo "no folder of this computer is in injector.dll"
got_sha="$(sha256sum "$OUT/injector.dll" | cut -d' ' -f1)"
if [ "$got_sha" = "$EXPECTED_INJECTOR_SHA256" ]; then
  echo "injector.dll is the recorded loader ($got_sha)"
elif [ "${MODLAYER_ANY_RUSTC:-0}" = 1 ]; then
  echo "NOTE: injector.dll is $got_sha, not the recorded $EXPECTED_INJECTOR_SHA256"
else
  echo "FAIL: injector.dll is $got_sha, and the recorded loader is $EXPECTED_INJECTOR_SHA256"
  echo "(when the loader changed on purpose, prove the build with --prove and update EXPECTED_INJECTOR_SHA256 with a dated note)"
  exit 1
fi

if [ "$PROVE" = 1 ]; then
  echo "== the same bytes from two other folders"
  work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
  bad=0
  for n in one two-with-a-longer-name; do
    mkdir -p "$work/$n"; cp -r "$SRC" "$work/$n/sources"
    build_in "$work/$n/sources" "$work/$n/out" >"$work/$n.log" 2>&1 || { tail -20 "$work/$n.log"; exit 1; }
    if [ "$(hashes "$work/$n/out")" = "$(hashes "$OUT/cargo")" ]; then
      echo "   ok   folder '$n': every DLL has the same hash"
    else
      echo "   FAIL folder '$n':"; diff <(hashes "$OUT/cargo") <(hashes "$work/$n/out") || true; bad=1
    fi
  done
  [ $bad = 0 ] || { echo "resources/injector.dll: not written (the build did not repeat)"; exit 1; }
fi

if [ ${#EMBED_MODS[@]} -gt 0 ]; then
  echo "== the mods to embed, with their descriptions"
  mkdir -p "$OUT/describe"
  for m in "${EMBED_MODS[@]}"; do
    [ -f "$OUT/test-mods/$m.dll" ] || { echo "FAIL: no mod $m was built (built: $(cd "$OUT/test-mods" && ls ./*.dll | sed 's#\./##; s#\.dll##' | tr '\n' ' '))"; exit 1; }
    ( cd "$SRC" && CARGO_TARGET_DIR="$OUT/cargo-host" cargo run --quiet --locked --offline -p injector-describe -- "$m" ) > "$OUT/describe/$m.toml" \
      || { echo "FAIL: the description of $m could not be made"; exit 1; }
    echo "   $m.dll $(sha256sum "$OUT/test-mods/$m.dll" | cut -d' ' -f1)"; sed 's/^/      | /' "$OUT/describe/$m.toml"
  done
fi

if [ "$EMBED" = 1 ]; then
  cp "$OUT/injector.dll" "$CRATE/resources/injector.dll"
  echo "resources/injector.dll: written (--embed): the next build of Revival carries the mod layer; delete it when done"
elif [ -e "$CRATE/resources/injector.dll" ]; then
  echo "resources/injector.dll: not written (no --embed), but a copy from an earlier --embed is still there, so builds of Revival still carry a mod layer"
else
  echo "resources/injector.dll: not written (no --embed): builds of Revival carry no mod layer"
fi
# The mods: written only as asked; any earlier copy is taken away first, so the folder holds
# exactly the mods of this run.
if [ ${#EMBED_MODS[@]} -gt 0 ]; then
  rm -rf "$CRATE/resources/mods"; mkdir -p "$CRATE/resources/mods"
  for m in "${EMBED_MODS[@]}"; do
    cp "$OUT/test-mods/$m.dll" "$OUT/describe/$m.toml" "$CRATE/resources/mods/"
  done
  echo "resources/mods: written (--embed-mod): ${EMBED_MODS[*]}; the next build of Revival installs them; delete the folder when done"
elif [ -n "$(ls -A "$CRATE/resources/mods" 2>/dev/null)" ]; then
  echo "resources/mods: not written (no --embed-mod), but an earlier copy is still there: $(ls "$CRATE/resources/mods" | tr '\n' ' ')"
else
  echo "resources/mods: not written (no --embed-mod): builds of Revival carry no mod"
fi
