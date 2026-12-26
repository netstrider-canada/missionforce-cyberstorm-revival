#!/usr/bin/env bash
# release.sh - build everything a release of the MissionForce: CyberStorm Revival ships, from Linux, and scan it.
#
# This is the maintainer's release build. It needs his release records and release checks, which
# are not in this repository, so it refuses to run without them (REVIVAL_HOUSE_DIR, below). An
# ordinary build, a teammate's included, needs only cargo build (or cargo build --release --target
# x86_64-pc-windows-gnu for the Windows exe).
#
# The release's own files are not in this repository: the release record public/release/RELEASED.txt
# (every published version, one per line) and the release-check settings release-trust.json (with
# the allow-lists it names beside it) live in a folder the maintainer keeps with the publishing
# steps. REVIVAL_HOUSE_DIR names that folder (the maintainer's release records); without it this
# script refuses to make a release build, and no teammate needs it.
#
# Steps, each refusing rather than guessing:
#   Before anything: CYBERSTORM_MODS_FIXTURE must not be set (it makes a test build of Settings),
#   and REVIVAL_HOUSE_DIR must name a folder holding public/release/RELEASED.txt and release-trust.json.
#   First, git may skip no file but the known build outputs, so a fresh clone builds the same.
#   0. The launcher's own music: CYBERSTORM_LAUNCHER_MUSIC names the module file
#      (with its sidecar <file>.toml: title, artist, link, sha256, licence) or is unset for a
#      release with no music. The file is never in the repo, and no release carries a track
#      without its composer's written permission (Jeroen Tel's is kept by the maintainer).
#      build.rs reads the same variable, so every step below sees it.
#   1. cargo test must pass on the host (and the vendored rtptool's own tests, which a path
#      dependency's tests are not part of), and again as the Windows build run under Wine (a test
#      prefix of its own under target/), which also runs the Windows-only modules' tests; with
#      CYBERSTORM_PRISTINE naming a folder copy of the disc, the ignored real-data tests run there
#      too, and then CYBERSTORM_UPDATE_FILE (Sierra's CSTORM11.EXE) and CYBERSTORM_GOG (a GOG copy)
#      must be set as well, so every real-data test runs (none of the three is in the repo).
#   2. tools/build-ogg-winmm.sh builds WINMX.DLL from the vendored sources; its SHA-256 must equal
#      EXPECTED_WINMX_SHA256 below (the build is reproducible; a change means the vendored sources
#      or the toolchain moved, and the hash here is updated on purpose, with a dated note).
#   3. The DLL and its ini are placed at resources/WINMX.DLL and resources/WINMX.ini, where
#      build.rs embeds them in the launcher (both are gitignored build outputs).
#   4. tools/build-mviewer2.sh builds the help opener MVIEWER2.EXE first, with the path rewrite
#      below, then builds it again from a copy of every tracked file in a scratch folder of
#      another path, and the two must be the same bytes (anyone can rebuild it). Its SHA-256 is
#      NOT held to EXPECTED_MVIEWER2_SHA256 (since 2026-12-19):
#      it links the crate's library, so any change to src/ it uses, to Cargo.lock or to the Rust
#      version moves it. The built hash is printed, compared with the pin as a note only, and
#      recorded in the release folder (step 6). Then
#      cargo build --release --target x86_64-pc-windows-gnu, noting the build script's OUT_DIR,
#      where build.rs composed CREDITS-AND-LICENCES.txt. The cargo folder and the
#      crate are rewritten to /cargo and /build in the exe's embedded source paths, and the run
#      stops if the exe still names the home folder, the cargo folder or the crate.
#   5. Stage target/release-staging/: CyberStormRevival.exe, LICENSE, README.txt (a short plain
#      text pointer to the GitHub page), and CREDITS-AND-LICENCES.txt copied from that OUT_DIR:
#      the very text the exe shows on its Credits screen (who made it, the disclaimer, thanks,
#      artwork, and every licence in full; with music, the track's credit). Then zip it as
#      target/CyberStormRevival-<ver>.zip, every file stamped with the crate's last commit time so a
#      rebuild gives the same zip. There is no installer (decided 2026-11-18): the
#      program runs from any folder, and its own Uninstall undoes everything it made. A
#      release carries the zip and the bare exe.
#      Guards then check the exe carries a module exactly when one was given, carries the
#      credits text, and names a track in it exactly when one was given.
#   6. The release folder target/release-<ver>/: the zip, the bare exe, and SHA256SUMS (one
#      "<sha256>  <file>" line each, sorted by name): the file the Release must carry, because
#      Revival's own update checks a downloaded new version against its line for
#      CyberStormRevival.exe. Beside it, MVIEWER2.EXE.sha256 records
#      the help opener's built hash in the same form (the opener ships inside the exe, so it is
#      not a line of SHA256SUMS, which lists only the files the Release carries).
#   7. The maintainer's release-checks scan, without its Windows part (-SkipWorkstation): ClamAV
#      (Docker, fresh signatures) and the privacy scan of exactly the shipped files, reports
#      clamav.json and privacy.json in the release folder; anything but clean fails the run. ESET
#      (the second engine, on Windows) and the accepted-detections check run later in the
#      maintainer's publish step. ESET's generic
#      heuristic flagged the launcher on 2026-11-17 (Win64/Agent_AGen.TRC), most likely because it
#      rewrites the game's executable and carries a DLL; the 2026-11-25 draft scanned clean. The
#      decided route for a detection (decided 2026-11-17): report it to ESET as a false positive,
#      by plain-text mail to samples@eset.com, subject "False positive", the exe in a zip with the
#      password "infected", the GitHub release link in the body (ESET KB141); after the first
#      release has some downloads, apply to SignPath Foundation for free open-source code signing.
#      Not chosen: a paid certificate, or reshaping the code to dodge the heuristic.
#   8. The change note target/release-<ver>/change-note.md: this version's section of
#      public/CHANGELOG.md (Keep a Changelog, keepachangelog.com; the maintainer, 2026-11-24). The
#      changelog must carry a "## [<ver>] - YYYY-MM-DD" section before release: move the
#      Unreleased entries under it. REVIVAL_DRAFT=1 allows a test build without one, and its note
#      says DRAFT.
# Nothing is published here. The maintainer's publish step (public/release/publish.ps1, kept with
# the release records, not in this repo) takes the release folder on: ESET on Windows, the public
# source, and (only with -Execute, after the maintainer's yes) the push, CodeQL, the report
# (SHA256SUMS, SECURITY-AND-PRIVACY-CHECKS.txt and release-notes.md, written by the maintainer's
# release checks) and the GitHub Release, read back. Its tag is v<ver>: Revival's version
# check reads the tag, and its update reads the exe and SHA256SUMS. Once it is
# published, add <ver> as a line of public/release/RELEASED.txt in REVIVAL_HOUSE_DIR and commit it
# there, so the next release must be newer.
#
# Usage: REVIVAL_HOUSE_DIR=<folder> tools/release.sh            (version read from Cargo.toml)
# Needs: cargo with the x86_64-pc-windows-gnu target, mingw-w64 (both arches), 7z (p7zip-full,
#        makes the zip), docker (for ClamAV), wine (step 1's Windows-build tests).
set -euo pipefail
CRATE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
cd "$CRATE"
# A fixture build lists made-up mods on the Settings screen,
# for screenshots only: refuse while CYBERSTORM_MODS_FIXTURE is set at all, so build.rs never
# makes one here.
if [ -n "${CYBERSTORM_MODS_FIXTURE+set}" ]; then
  echo "REFUSED: CYBERSTORM_MODS_FIXTURE is set, so this build would list made-up mods on the Settings screen (a test build)."
  echo "         Unset it and run again."
  exit 2
fi
# The release record and the release-check settings come from REVIVAL_HOUSE_DIR (see the header).
HOUSE=${REVIVAL_HOUSE_DIR:-}
if [ -z "$HOUSE" ]; then
  echo "REFUSED: REVIVAL_HOUSE_DIR is not set, so this is not a release build; an ordinary build needs only cargo build."
  exit 2
fi
[ -d "$HOUSE" ] || { echo "REVIVAL_HOUSE_DIR names $HOUSE, which is not a folder"; exit 2; }
HOUSE=$(cd "$HOUSE" && pwd)
RELEASED="$HOUSE/public/release/RELEASED.txt"
TRUST_CONFIG="$HOUSE/release-trust.json"
[ -f "$RELEASED" ] || { echo "$RELEASED is missing (the list of published versions)"; exit 2; }
[ -f "$TRUST_CONFIG" ] || { echo "$TRUST_CONFIG is missing (the release-check settings)"; exit 2; }
# The release checks (ClamAV today) come from the maintainer's shared release-checks
# library, which is not part of this repository (one copy for every public
# project): RELEASE_TRUST_DIR names it, or it is found as scripts/release-trust in a folder beside
# this repository's own. Without it this script refuses: a release is never built unscanned.
TRUST=${RELEASE_TRUST_DIR:-}
if [ -z "$TRUST" ]; then
  for d in "$(dirname "$(git -C "$CRATE" rev-parse --show-toplevel 2>/dev/null || echo "$CRATE")")"/*/scripts/release-trust; do
    [ -f "$d/scan-clamav.sh" ] && { TRUST=$d; break; }
  done
fi
[ -n "$TRUST" ] && [ -f "$TRUST/scan-clamav.sh" ] || { echo "the release-checks library was not found (set RELEASE_TRUST_DIR); a release is never built unscanned"; exit 1; }

# 2026-11-17: WINMX.DLL from ogg-winmm 11c13ecf + libogg 1.3.6 + libvorbis 1.3.7, mingw-w64 13.
# 2026-11-18: rtptool vendored at kr4uzi/rtptool 07f230b60602d9c35ac6f12e6c2b98f2b8d4bccd (MIT), library only.
EXPECTED_WINMX_SHA256="1834583ca73a6d5aab6e0e1a56497cff8118c2c8e7fe066208178bce2ee21bc5"
# 2026-11-25: CSFIT.DLL from csfit/ at its first build, mingw-w64 13.
# 2026-12-02: CSFIT.DLL rebuilt with the 2026-12-02 design change (the wide bar and tall column fixes), mingw-w64 13; same hash on a second build.
EXPECTED_CSFIT_SHA256="f46c389f75a05e0176513f824d2c9874d57ccd02fa6a1359fea5bcd3d0920227"
# 2026-12-19: MVIEWER2.EXE as of 2026-12-19, rustc 1.100.0, mingw-w64 13, built with
# step 4's path rewrite; the same bytes from two folders, with and without the help files present.
# Since 2026-12-19 this value is a reference, not a gate. A
# different built hash is printed beside it (here) and is a WARN line in tools/dll-hash-test.sh,
# never a refusal or a failure; the two-folder sameness stays required in both. Update it when
# convenient, with a dated note naming the Rust and mingw-w64 versions.
EXPECTED_MVIEWER2_SHA256="35879fd9d4c2eb0a9c27c1d5d43133f80d374f6160375cc34fa78e09c5ac8608"

ver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
[ -n "$ver" ] || { echo "no version in Cargo.toml"; exit 2; }
# Revival's update compares three whole numbers and reads them from the Release's tag (a design
# decision), so a version must be exactly that and must never be released twice.
echo "$ver" | grep -q -x -E '(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)' \
  || { echo "version $ver is not three whole numbers (like 0.2.0); Revival's update could not read it"; exit 2; }
if grep -q -x -F "$ver" "$RELEASED"; then
  echo "version $ver was already released: bump the version in Cargo.toml"; exit 2
fi
# The changelog names this version before anything is built (step 8 uses its section).
cl=public/CHANGELOG.md
[ -f "$cl" ] || { echo "$cl is missing"; exit 2; }
if ! grep -q -E "^## \[$ver\] - [0-9]{4}-[0-9]{2}-[0-9]{2}\$" "$cl"; then
  if [ "${REVIVAL_DRAFT:-0}" = 1 ]; then
    echo "   DRAFT: $cl has no '## [$ver] - YYYY-MM-DD' section yet (REVIVAL_DRAFT=1); not releasable"
  else
    echo "$cl has no '## [$ver] - YYYY-MM-DD' section: move the Unreleased entries under it first"; exit 2
  fi
fi
stamp=$(date -u +%Y-%m-%d)
out="$CRATE/target"
stage="$out/release-staging"
echo "== release $ver ($stamp)"

# The mod layer is MIT like the rest of Revival (lordcorgo's code, under the repo's licence since
# 2026-12-18), but no public release carries it yet, and it stays out until
# the maintainer lifts this refusal, so no release may carry it yet: stop while its built DLL is where build.rs would embed it. Delete resources/injector.dll (it
# is build output of tools/build-modlayer.sh) to build a release without the mod layer; the same for
# resources/mods/, where --embed-mod copies mods and their descriptions.
if [ -e resources/injector.dll ]; then
  echo "REFUSED: resources/injector.dll is present, so this build would embed the mod layer, which no public release carries yet."
  echo "         Delete resources/injector.dll and run again."
  exit 2
fi
if [ -d resources/mods ] && [ -n "$(find resources/mods -mindepth 1 -print -quit)" ]; then
  echo "REFUSED: resources/mods/ holds files, so this build would embed mods, which no public release carries yet."
  echo "         Delete resources/mods/ and run again."
  exit 2
fi

# A fresh clone must build what this run builds, so git may skip only the known build outputs.
# (2026-11-19: a Python ignore rule for lib/ had silently kept libvorbis's sources out of git.)
# Python byte-code caches and process-id files anywhere are scratch no build reads (2026-12-10:
# an earlier build's leftovers).
skipped=$(git ls-files --others --ignored --exclude-standard --directory -- . | grep -v -x -E \
  'target/|(.*/)?__pycache__/|.*\.pid|resources/(WINMX\.(DLL|ini)|CSFIT\.DLL|MVIEWER2\.EXE|WebView2Loader\.dll|help/(METALSTO\.chm|RBXIT-HELP-(LICENSE|README)\.txt))|vendor/ogg-winmm/libs/lib(ogg|vorbis|vorbisfile)\.a|vendor/rtptool/target/' || true)
[ -z "$skipped" ] || { echo "git ignores files a fresh clone would need:"; echo "$skipped"; exit 2; }
# The offline help is a build input kept out of git until the maintainer has seen
# the third party's files added (like the launcher music, it is supplied by the builder): without
# it the launcher would build with no offline help, so the release stops here with one plain line.
for f in METALSTO.chm RBXIT-HELP-LICENSE.txt RBXIT-HELP-README.txt; do
  [ -s "resources/help/$f" ] || { echo "the offline help is not in the repository yet: put mj.Jernigan's r7 METALSTO.chm (SHA-256 7ceed687...28bf), its GPL-3 text as RBXIT-HELP-LICENSE.txt and Revival's note RBXIT-HELP-README.txt in $CRATE/resources/help/; resources/help/$f is missing"; exit 2; }
done

echo "== 0. launcher music"
music="${CYBERSTORM_LAUNCHER_MUSIC:-}"
if [ -z "$music" ]; then
  echo "   no launcher music (CYBERSTORM_LAUNCHER_MUSIC unset): this release has no music and no Music button"
else
  [ -f "$music" ] || { echo "CYBERSTORM_LAUNCHER_MUSIC names $music, which does not exist"; exit 2; }
  [ -f "$music.toml" ] || { echo "the launcher music has no sidecar $music.toml (title, artist, link, sha256, licence)"; exit 2; }
  # The five values, one per line, in a fixed order; a missing, empty or multi-line one refuses.
  mapfile -t mv < <(python3 -I -c 'import sys, tomllib
t = tomllib.load(open(sys.argv[1], "rb"))
for k in ("title", "artist", "link", "sha256", "licence"):
    v = str(t.get(k, "")).strip()
    if not v or "\n" in v:
        sys.exit(f"{sys.argv[1]}: {k} is missing, empty or not one line")
    print(v)' "$music.toml")
  [ "${#mv[@]}" -eq 5 ] || { echo "the sidecar $music.toml is incomplete (see the line above)"; exit 2; }
  m_title=${mv[0]}; m_artist=${mv[1]}; m_link=${mv[2]}; m_sha=${mv[3]}; m_licence=${mv[4]}
  [ "$(sha256sum "$music" | cut -d' ' -f1)" = "$m_sha" ] || { echo "$music is not the file its sidecar describes (SHA-256 differs)"; exit 2; }
  case "$m_licence" in *YYYY-MM-DD*|*'<date>'*) echo "the sidecar's licence still has the placeholder date; write the permission's real date"; exit 2;; esac
  case "$m_link" in https://*) ;; *) echo "the sidecar's link must start with https://"; exit 2;; esac
  echo "   \"$m_title\" by $m_artist ($m_link)"
fi

echo "== 1. tests: host, then the Windows build under Wine"
cargo test --quiet
cargo test --quiet --manifest-path vendor/rtptool/Cargo.toml --no-default-features
export WINEPREFIX_TESTS="$CRATE/target/wine-tests"; mkdir -p "$WINEPREFIX_TESTS/lad"
# The test prefix has no sound device on purpose: the music's no-device test needs
# waveOutOpen to fail. Linux's ALSA library then prints "ALSA lib ... Unknown PCM default" lines
# to stderr. They are expected, not a defect: they report the very condition the test sets up,
# and any stand-in device that silenced them would let that test play.
wt() { WINEPREFIX="$WINEPREFIX_TESTS" WINEDEBUG=-all CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine "$@"; }
wt cargo test --quiet --target x86_64-pc-windows-gnu
if [ -n "${CYBERSTORM_PRISTINE:-}" ]; then
  : "${CYBERSTORM_UPDATE_FILE:?with CYBERSTORM_PRISTINE set, set CYBERSTORM_UPDATE_FILE (the CSTORM11.EXE update file) too}"
  : "${CYBERSTORM_GOG:?with CYBERSTORM_PRISTINE set, set CYBERSTORM_GOG (a GOG copy) too}"
  # Wine sees the Linux file system as drive Z:.
  z() { echo "Z:$(readlink -f "$1" | tr / '\\')"; }
  mkdir -p "$WINEPREFIX_TESTS/lad"
  wt env CYBERSTORM_PRISTINE="$(z "$CYBERSTORM_PRISTINE")" CYBERSTORM_UPDATE_FILE="$(z "$CYBERSTORM_UPDATE_FILE")" \
    CYBERSTORM_GOG="$(z "$CYBERSTORM_GOG")" LOCALAPPDATA="$(z "$WINEPREFIX_TESTS/lad")" \
    cargo test --quiet --target x86_64-pc-windows-gnu --test install_pure -- --ignored
fi

echo "== 2. WINMX.DLL"
tools/build-ogg-winmm.sh > "$out/build-ogg-winmm.log" 2>&1 || { tail -20 "$out/build-ogg-winmm.log"; exit 1; }
got=$(sha256sum "$out/ogg-winmm/WINMX.DLL" | cut -d' ' -f1)
if [ "$got" != "$EXPECTED_WINMX_SHA256" ]; then
  echo "WINMX.DLL hash $got differs from the recorded $EXPECTED_WINMX_SHA256"
  echo "(if the vendored sources or the toolchain changed on purpose, update the constant with a dated note)"
  exit 1
fi

echo "== 2b. CSFIT.DLL"
tools/build-csfit.sh > "$out/build-csfit.log" 2>&1 || { tail -20 "$out/build-csfit.log"; exit 1; }
got=$(sha256sum "$out/csfit/CSFIT.DLL" | cut -d' ' -f1)
if [ "$got" != "$EXPECTED_CSFIT_SHA256" ]; then
  echo "CSFIT.DLL hash $got differs from the recorded $EXPECTED_CSFIT_SHA256"
  echo "(if csfit/ or the toolchain changed on purpose, update the constant with a dated note)"
  exit 1
fi

echo "== 3. embed"
cp "$out/ogg-winmm/WINMX.DLL" resources/WINMX.DLL
cp "$out/ogg-winmm/WINMX.ini" resources/WINMX.ini
cp "$out/csfit/CSFIT.DLL" resources/CSFIT.DLL

echo "== 4. Windows build"
# Rust writes the source path of every library into its error text, and the libraries live in
# the builder's cargo folder under their home folder: 72 copies of that home path were in the
# 2026-11-24 exe. The release build rewrites that folder to /cargo (and the crate to /build), so
# the exe names no one's home folder and anyone's rebuild gives the same bytes. --config arrays
# add to .cargo/config.toml's rustflags rather than replacing them.
cargo_home=${CARGO_HOME:-$HOME/.cargo}
remap="target.x86_64-pc-windows-gnu.rustflags=[\"--remap-path-prefix=$cargo_home=/cargo\", \"--remap-path-prefix=$CRATE=/build\"]"
# The help opener first, with the same path rewrite, so the launcher embeds this
# build of it (tools/build-mviewer2.sh copies it to resources/MVIEWER2.EXE).
tools/build-mviewer2.sh --config "$remap" > "$out/build-mviewer2.log" 2>&1 || { tail -20 "$out/build-mviewer2.log"; exit 1; }
mv2_sha=$(sha256sum "$out/x86_64-pc-windows-gnu/release/mviewer2.exe" | cut -d' ' -f1)
# Anyone must be able to rebuild the opener: build it again from a copy of every tracked file in a
# scratch folder of another path, with that folder rewritten the same way, and require the same
# bytes (since 2026-12-19 this, not the pinned hash, is the opener's release gate).
mv2_dir=$(mktemp -d "${TMPDIR:-/tmp}/release-mviewer2.XXXXXX")
mv2_b="$mv2_dir/second-copy-with-another-path"
mkdir -p "$mv2_b"
git ls-files -z | tar --null -T - -cf - | tar -xf - -C "$mv2_b"
mkdir -p "$mv2_b/resources"
remap_b="target.x86_64-pc-windows-gnu.rustflags=[\"--remap-path-prefix=$cargo_home=/cargo\", \"--remap-path-prefix=$mv2_b=/build\"]"
bash "$mv2_b/tools/build-mviewer2.sh" --config "$remap_b" > "$out/build-mviewer2-second.log" 2>&1 \
  || { tail -20 "$out/build-mviewer2-second.log"; rm -rf "$mv2_dir"; exit 1; }
mv2_sha_b=$(sha256sum "$mv2_b/target/x86_64-pc-windows-gnu/release/mviewer2.exe" | cut -d' ' -f1)
rm -rf "$mv2_dir"
if [ "$mv2_sha" != "$mv2_sha_b" ]; then
  echo "MVIEWER2.EXE is not the same bytes from two folders ($mv2_sha and $mv2_sha_b): its build depends on where it is made"
  exit 1
fi
echo "   MVIEWER2.EXE SHA-256 $mv2_sha, the same from a second folder"
if [ "$mv2_sha" != "$EXPECTED_MVIEWER2_SHA256" ]; then
  echo "   note: it differs from the pinned $EXPECTED_MVIEWER2_SHA256 (not a refusal; recorded in the release folder)"
fi
# The JSON stream names the build script's OUT_DIR, where build.rs wrote the credits text.
out_dir=$(cargo build --release --target x86_64-pc-windows-gnu --config "$remap" --message-format=json-render-diagnostics \
  | python3 -I -c 'import json, sys
d = ""
for line in sys.stdin:
    try:
        m = json.loads(line)
    except ValueError:
        continue
    if m.get("reason") == "build-script-executed" and "missionforce-cyberstorm-revival" in m.get("package_id", ""):
        d = m.get("out_dir", "")
print(d)')
[ -n "$out_dir" ] && [ -f "$out_dir/CREDITS-AND-LICENCES.txt" ] || { echo "the build did not report its OUT_DIR with the credits text"; exit 1; }
exe="$out/x86_64-pc-windows-gnu/release/CyberStormRevival.exe"
[ -f "$exe" ] || { echo "no $exe"; exit 1; }
for p in "$HOME" "$cargo_home" "$CRATE"; do
  n=$( { LC_ALL=C grep -a -o -F "$p" "$exe" || true; } | wc -l)
  [ "$n" -eq 0 ] || { echo "the exe still names a build folder ($n times): the path rewrite did not work"; exit 1; }
done
echo "   $(stat -c %s "$exe") bytes, no build folder named in it"

echo "== 5. stage and zip"
rm -rf "$stage"; mkdir -p "$stage"
cp "$exe" "$stage/CyberStormRevival.exe"
cp LICENSE "$stage/LICENSE"
cat > "$stage/README.txt" <<EOF
MissionForce: CyberStorm Revival $ver

Installs MissionForce: CyberStorm (1996) from your original CD or GOG copy and makes it run
on Windows 10 and 11. Run CyberStormRevival.exe from any folder; it finds your CD and walks
you through the install. There is nothing else to install.

To take it all away again, press Uninstall in Revival: it removes the game, the copy of
your disc, its settings, logs and anything else it made, and offers to keep your saved
games. Then delete this folder.

Windows SmartScreen warns about any program that is not code-signed, this one included:
click "More info", then "Run anyway".

Source, help and problem reports: https://github.com/netstrider-canada/missionforce-cyberstorm-revival

Sierra's official 1.1 update is optional: choose Yes on its page at install and Revival fetches it
from the Internet Archive (the one network connection it ever makes) or uses your own copy.

Credits and licences (the artwork's too): press Credits in Revival, or read CREDITS-AND-LICENCES.txt beside this file.
EOF
cp "$out_dir/CREDITS-AND-LICENCES.txt" "$stage/CREDITS-AND-LICENCES.txt"
cmp -s "$out_dir/CREDITS-AND-LICENCES.txt" "$stage/CREDITS-AND-LICENCES.txt" || { echo "the staged credits differ from the build's"; exit 1; }
# The exe carries a module exactly when one was given: a stale target/ or a wrong environment
# can neither slip a track into a release nor leave one out.
mods=$(LC_ALL=C grep -a -c 'Extended Module: ' "$exe" || true)
if [ -z "$music" ] && [ "$mods" -ne 0 ]; then echo "the release carries a module it should not"; exit 1; fi
if [ -n "$music" ] && [ "$mods" -lt 1 ]; then echo "no module in the build although one was given"; exit 1; fi
# The credits text is inside the exe, and names a track exactly when one was given.
[ "$(LC_ALL=C grep -a -c -F '==== libogg ====' "$exe" || true)" -ge 1 ] || { echo "the credits text is not in the build"; exit 1; }
tracks=$(LC_ALL=C grep -a -c -F '==== Music:' "$exe" || true)
if [ -z "$music" ] && [ "$tracks" -ne 0 ]; then echo "the credits name a track this release does not carry"; exit 1; fi
if [ -n "$music" ] && [ "$(LC_ALL=C grep -a -c -F "==== Music: $m_title ====" "$exe" || true)" -lt 1 ]; then echo "the credits do not name the track"; exit 1; fi
# The update check and download addresses: the exe must ask the project's own
# release page, and nothing else.
[ "$(LC_ALL=C grep -a -c -F 'github.com/netstrider-canada/missionforce-cyberstorm-revival/releases/latest' "$exe" || true)" -ge 1 ] \
  || { echo "the build does not carry the release page address its update check needs"; exit 1; }
# The zip records each file's time, so every staged file gets the same one: the crate's last commit's
# (or SOURCE_DATE_EPOCH's). Then a rebuild from the same commit gives the same zip, not only the
# same exe (2026-11-25: two 0.2.0 runs gave one exe and two zips, by file times alone).
when=${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct -- .)}
touch -d "@$when" "$stage"/*
zipf="$out/CyberStormRevival-$ver.zip"
rm -f "$zipf"; (cd "$stage" && 7z a -tzip -mx=9 -bso0 -bsp0 "$zipf" CyberStormRevival.exe LICENSE README.txt CREDITS-AND-LICENCES.txt)

echo "== 6. the release folder and its hashes"
# Exactly what the GitHub Release ships, flat, as it is uploaded: the zip, the bare exe and
# SHA256SUMS (sorted by name, the form write-report.py also writes). Revival's own update reads
# the CyberStormRevival.exe line.
rel="$out/release-$ver"; rm -rf "$rel"; mkdir -p "$rel"
cp "$zipf" "$rel/"; cp "$stage/CyberStormRevival.exe" "$rel/"
(cd "$rel" && sha256sum "$(basename "$zipf")" CyberStormRevival.exe | LC_ALL=C sort -k2) > "$rel/SHA256SUMS"
cat "$rel/SHA256SUMS"
grep -q -E '^[0-9a-f]{64}  CyberStormRevival\.exe$' "$rel/SHA256SUMS" || { echo "SHA256SUMS has no line for CyberStormRevival.exe"; exit 1; }
# The help opener's built hash (step 4), recorded beside it: it ships inside the exe, not as a file.
printf '%s  MVIEWER2.EXE\n' "$mv2_sha" > "$rel/MVIEWER2.EXE.sha256"
echo "   help opener: $(cat "$rel/MVIEWER2.EXE.sha256")"

echo "== 7. ClamAV and the privacy scan"
# The release-checks scan over exactly the shipped files (the maintainer's release-trust.ps1, not
# in this repo); ESET and the accepted-detections check run later on Windows, in the publish step.
pwsh -NoProfile -File "$TRUST/release-trust.ps1" scan -Config "$TRUST_CONFIG" -ReleaseDir "$rel" -Version "$ver" -SkipWorkstation \
  || { echo "the release scan did not pass"; exit 1; }
echo "   $(python3 -I -c 'import json,sys; r=json.load(open(sys.argv[1])); print("ClamAV", r["version"], "signature database", r["signatures"], r["verdict"])' "$rel/clamav.json"); privacy $(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["verdict"])' "$rel/privacy.json")"

echo "== 8. the change note"
notes="$rel/change-note.md"
# This version's section (its heading excluded, up to the next "## [" heading), or the
# Unreleased one in a draft. public/release/publish.ps1 passes it to the report as the change note; the
# Release notes themselves are the report (write-report.py), which carries the hashes.
section=$(awk -v want="$ver" '
  /^## \[/ { inside = (index($0, "## [" want "] - ") == 1) || (want == "Unreleased" && index($0, "## [Unreleased]") == 1); next }
  /^\[[^]]+\]: / { inside = 0 }
  inside' "$cl")
if [ -z "$(echo "$section" | tr -d '[:space:]')" ] && [ "${REVIVAL_DRAFT:-0}" = 1 ]; then
  section=$(awk '/^## \[/ { inside = (index($0, "## [Unreleased]") == 1); next } inside' "$cl")
  section="**DRAFT: not a release.**
$section"
fi
[ -n "$(echo "$section" | tr -d '[:space:]')" ] || { echo "the changelog section for $ver is empty"; exit 1; }
echo "$section" | sed -e '/./,$!d' > "$notes"
echo "   $(grep -c '^- ' "$notes") changelog lines in $notes"

echo "== done: $rel holds the zip, the exe, SHA256SUMS, MVIEWER2.EXE.sha256, clamav.json, privacy.json and change-note.md; publish with public/release/publish.ps1"
