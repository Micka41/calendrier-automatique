#!/usr/bin/env bash
# Tire de calendrier.svg les formats utilises par Linux et Windows.
# Outils : sudo apt install librsvg2-bin imagemagick
set -euo pipefail
cd "$(dirname "$0")"

ok() { echo "✅ $*"; }
ko() { echo "❌ $*" >&2; exit 1; }

echo "[1/2] Verification des outils"
command -v rsvg-convert >/dev/null || ko "sudo apt install librsvg2-bin"
command -v convert >/dev/null || ko "sudo apt install imagemagick"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
ok "outils presents"

echo "[2/2] Images"
IMAGES=()
for t in 16 20 24 32 40 48 64 128 256; do
  rsvg-convert -w "$t" -h "$t" calendrier.svg -o "$T/$t.png"
  IMAGES+=("$T/$t.png")
done
convert "${IMAGES[@]}" calendrier.ico                    # Windows et installateur
convert "$T/64.png" -depth 8 RGBA:calendrier-64.rgba     # icone de la fenetre
cp "$T/128.png" calendrier.png                           # menu Linux
# Dernier ecran de l'installateur : taille imposee, 256 couleurs, sans compression.
rsvg-convert -w 120 -h 120 calendrier.svg -o "$T/120.png"
convert -size 164x314 xc:'#ECEFF1' "$T/120.png" -gravity center -composite \
  -alpha off -colors 256 -type Palette -compress none BMP3:installation.bmp
ok "calendrier.ico, calendrier-64.rgba, calendrier.png, installation.bmp"
