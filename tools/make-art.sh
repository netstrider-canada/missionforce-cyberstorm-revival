#!/usr/bin/env bash
# make-art.sh - build Revival's icon (resources/app.ico) and main-screen banner
# (resources/banner.bmp) from the free artwork in resources/art/. Chosen 2026-11-18.
#
# Sources (credits also in public/README.md and the release README.txt):
#   art/missile-mech-512.png, art/missile-mech.svg
#       "Missile mech" by Lorc, https://game-icons.net/1x1/lorc/missile-mech.html, CC BY 3.0
#       (licence read on that page 2026-11-18). Recoloured green on a dark tile here.
#   art/banner.png
#       "Space Backgrounds 3", Background-3.png, by Rawdanitsu,
#       https://opengameart.org/content/space-backgrounds-3, CC0 (read on that page 2026-11-18).
#       Source file sha256 0f7fe9f936afebbfcc71625e23aa41a062ee1ca9e2a5f8297864becf5633166e
#       (1600x1200). banner.png was made from it with:
#         convert Background-3.png -resize 1400x -gravity center -crop 1400x200+0+0 +repage \
#           -modulate 55,60,100 -fill '#0a3a10' -colorize 25 -strip art/banner.png
#       (darkened, desaturated and pulled toward green to sit with the game's look).
#
# Icon: the glyph in GREEN on a near-black rounded tile with a green edge, at 256, 64, 48, 40,
# 32 and 24 px; at 20 and 16 px the edge is dropped and the glyph fills more of the tile, so it
# stays a walker rather than a frame. The banner is stored large (1400x200, 24-bit); the
# Welcome screen crops it to its own shape and scales it down at run time (src/ui/banner.rs).
#
# Usage: tools/make-art.sh   (needs ImageMagick 6 'convert'; writes the two files, prints sizes)
set -euo pipefail
R="$(cd "$(dirname "${BASH_SOURCE[0]}")/../resources" && pwd)"
GREEN='#39ff6a'; TILE='#050a05'
w=$(mktemp -d); trap 'rm -rf "$w"' EXIT

convert "$R/art/missile-mech-512.png" -alpha set -fill "$GREEN" -colorize 100 "$w/glyph.png"
# One size: $1 px, edge on (1) or off (0).
tile() {
  local s=$1 edge=$2 big=1024
  if [ "$edge" = 1 ]; then
    convert -size ${big}x${big} xc:none -fill "$TILE" -stroke "$GREEN" -strokewidth 32 \
      -draw "roundrectangle 20,20 1003,1003 160,160" \
      \( "$w/glyph.png" -resize 780x780 \) -gravity center -composite "$w/big.png"
  else
    convert -size ${big}x${big} xc:none -fill "$TILE" -draw "roundrectangle 0,0 1023,1023 160,160" \
      \( "$w/glyph.png" -resize 940x940 \) -gravity center -composite "$w/big.png"
  fi
  convert "$w/big.png" -filter Lanczos -resize ${s}x${s} -depth 8 "$w/i$s.png"
}
for s in 256 64 48 40 32 24; do tile $s 1; done
for s in 20 16; do tile $s 0; done
convert "$w"/i256.png "$w"/i64.png "$w"/i48.png "$w"/i40.png "$w"/i32.png "$w"/i24.png \
  "$w"/i20.png "$w"/i16.png "$R/app.ico"

convert "$R/art/banner.png" -alpha off -type TrueColor "BMP3:$R/banner.bmp"
identify "$R/app.ico" "$R/banner.bmp"
