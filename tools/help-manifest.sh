#!/usr/bin/env bash
# help-manifest.sh - list every page and every anchor in a compiled help file (design leg 20,
# docs/investigation/leg20-design.md, "The topic table").
#
# Usage: tools/help-manifest.sh <METALSTO.chm> [> resources/help/metalsto-manifest.txt]
#
# Unpacks the CHM with 7z into a temporary folder (removed afterwards), then prints, sorted:
#   html/<page>.htm             one line per page, spelled exactly as the CHM stores it
#   html/<page>.htm#<anchor>    one line per <a name="..."> in that page, the anchor as written
# after a comment header naming the file's size and SHA-256. src/helpmap.rs's unit tests check
# every entry of the topic table against this list, so a table entry naming a page or an anchor
# the shipped help file does not have fails the build's tests.
#
# Nothing of the help file is written anywhere but the temporary folder; the list holds names only.
# Needs: 7z (p7zip), sha256sum, python3.

set -euo pipefail

chm="${1:?usage: tools/help-manifest.sh <file.chm>}"
[ -f "$chm" ] || { echo "no such file: $chm" >&2; exit 2; }
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
7z x -y -o"$tmp" "$chm" >/dev/null

echo "# Pages and anchors of $(basename "$chm") ($(stat -c %s "$chm") bytes, SHA-256 $(sha256sum "$chm" | cut -d' ' -f1)),"
echo "# written by tools/help-manifest.sh. One line per page (html/x.htm) and per anchor (html/x.htm#name)."
python3 -I - "$tmp" <<'PY'
import os, re, sys
root = sys.argv[1]
lines = []
html = os.path.join(root, "html")
for name in os.listdir(html):
    if not name.lower().endswith((".htm", ".html")):
        continue
    page = "html/" + name
    lines.append(page)
    text = open(os.path.join(html, name), encoding="latin-1").read()
    for anchor in re.findall(r'<a\s+name\s*=\s*"([^"]*)"', text, re.I):
        lines.append(page + "#" + anchor)
for line in sorted(set(lines)):
    print(line)
PY
