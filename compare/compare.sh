#!/usr/bin/env bash
# Stack the four final renders into one labeled 2x2 comparison video (3840x2160).
# Tile order: top-left python, top-right motion-canvas, bottom-left threejs, bottom-right blender.
# This ffmpeg build has no drawtext, so labels are drawn as PNGs with Pillow (python/.venv) and overlaid.
# Usage: compare/compare.sh [preview]   (preview -> uses each stack's out/preview.mp4)
set -euo pipefail
cd "$(dirname "$0")/.."
name() { if [ "${1:-}" = preview ]; then echo preview.mp4; else echo "$2.mp4"; fi; }
mode="${1:-final}"
in=()
for s in python motion-canvas threejs blender; do
  f="$s/out/$(name "$mode" "$s")"
  [ -f "$f" ] || { echo "missing $f - render $s first (see $s/README.md)" >&2; exit 1; }
  in+=(-i "$f")
done
mkdir -p compare/out
if [ "$mode" = preview ]; then W=480; H=270; out=compare/out/compare_preview.mp4; else W=1920; H=1080; out=compare/out/compare.mp4; fi

labels="$(mktemp -d)"
trap 'rm -rf "$labels"' EXIT
python/.venv/bin/python - "$labels" "$H" <<'PY'
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

out, tile_h = Path(sys.argv[1]), int(sys.argv[2])
size = max(12, tile_h // 18)
font = None
for path in ("/System/Library/Fonts/Supplemental/Arial Bold.ttf", "/System/Library/Fonts/Helvetica.ttc"):
    try:
        font = ImageFont.truetype(path, size)
        break
    except OSError:
        continue
if font is None:
    font = ImageFont.load_default(size)

texts = ["Python (Pillow + NumPy)", "Motion Canvas", "Three.js", "Blender (Cycles)"]
pad = size // 2
for i, text in enumerate(texts):
    left, top, right, bottom = font.getbbox(text)
    img = Image.new("RGBA", (right - left + 2 * pad, bottom - top + 2 * pad), (0, 0, 0, 140))
    ImageDraw.Draw(img).text((pad - left, pad - top), text, font=font, fill=(255, 255, 255, 255))
    img.save(out / f"label{i}.png")
PY

m=$((H / 36))
sc="scale=$W:$H,setsar=1,fps=24"
ffmpeg -y "${in[@]}" \
  -i "$labels/label0.png" -i "$labels/label1.png" -i "$labels/label2.png" -i "$labels/label3.png" \
  -filter_complex \
"[0:v]$sc[a0];[a0][4:v]overlay=$m:$m[a];\
[1:v]$sc[b0];[b0][5:v]overlay=$m:$m[b];\
[2:v]$sc[c0];[c0][6:v]overlay=$m:$m[c];\
[3:v]$sc[d0];[d0][7:v]overlay=$m:$m[d];\
[a][b]hstack[top];[c][d]hstack[bot];[top][bot]vstack,format=yuv420p[v]" \
  -map "[v]" -r 24 -c:v libx264 -crf 18 -preset medium "$out"
echo "wrote $out"
