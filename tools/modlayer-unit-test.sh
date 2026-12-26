#!/usr/bin/env bash
# modlayer-unit-test.sh - the mod loader's own unit tests, which can only run as a
# Windows program: the loader is a 32-bit Windows DLL, so its tests are built for
# i686-pc-windows-gnu and run under Wine. They cover what the Wine lane (tools/modlayer-test.sh)
# can only show from outside: how the loader reads settings.toml (a broken file left alone, wrong
# values at their default, off read as the Mods tab reads it), that mods.log begins again at each
# start, that a value is changed only from the expected one, that a routine is hooked only where
# its first bytes are found, and that a mod whose later change fails is put back whole.
#
# The test program is linked at the game's address (0x400000, no moving), so the loader's "is this
# inside the game" check takes the test program as the game. None of this is in injector.dll: the
# tests are #[cfg(test)], and tools/build-modlayer.sh still checks the loader's recorded hash.
#
# Usage: WINEPREFIX=<a prefix of its own> tools/modlayer-unit-test.sh
# Needs: cargo and rustc with the i686-pc-windows-gnu target, i686-w64-mingw32-gcc, wine (32-bit).
# Output: the test run; build output in target/modlayer/unit (MODLAYER_UNIT_TARGET to change).
# Exit: 0 every test passed; 101 a test failed; 2 bad set-up; 3 the mod layer's sources are not here.
# This is a heavy build: it can use several GB of memory.
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$CRATE/vendor/cs-merger"
[ -f "$SRC/Cargo.toml" ] || { echo "the mod layer's sources are not here ($SRC): nothing to test"; exit 3; }
: "${WINEPREFIX:?set WINEPREFIX to a Wine prefix used by this test only}"
command -v wine >/dev/null || { echo "no wine"; exit 2; }
export WINEPREFIX WINEDEBUG=${WINEDEBUG:--all}
cd "$SRC"
CARGO_TARGET_DIR="${MODLAYER_UNIT_TARGET:-$CRATE/target/modlayer/unit}" \
CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
RUSTFLAGS="-C target-feature=+crt-static -C link-arg=-Wl,--image-base=0x400000 -C link-arg=-Wl,--disable-dynamicbase" \
CARGO_TARGET_I686_PC_WINDOWS_GNU_RUNNER=wine \
  cargo test --locked --offline -p injector --target i686-pc-windows-gnu -- --test-threads=1
