#!/usr/bin/env bash
# 2x2 keyframe sheets from each stack's out/stills. Tile order (no text labels: this ffmpeg build has no drawtext):
#   top-left python, top-right motion-canvas, bottom-left threejs, bottom-right blender. Missing stills become gray tiles.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p compare/out
W=960; H=540
for t in t00 t02 t05 t08 t10; do
  in=(); f=""
  i=0
  for s in python motion-canvas threejs blender; do
    p="$s/out/stills/$t.png"
    if [ -f "$p" ]; then in+=(-i "$p"); else in+=(-f lavfi -i "color=c=gray:s=${W}x${H}"); fi
    f+="[$i:v]scale=$W:$H,setsar=1[v$i];"
    i=$((i+1))
  done
  ffmpeg -v error -y "${in[@]}" -filter_complex "${f}[v0][v1]hstack[top];[v2][v3]hstack[bot];[top][bot]vstack" -frames:v 1 "compare/out/keyframes_$t.png"
  echo "wrote compare/out/keyframes_$t.png"
done
