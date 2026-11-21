#!/usr/bin/env bash
# The first page of each score twice, for comparing by eye:
#   <out>/<score>-osmd.png   OSMD 1.9.7 (tools/golden/page-svg.mjs) screenshotted by headless Chrome
#   <out>/<score>-pauta.png  the port through the raster backend (crates/pauta/examples/render_page.rs)
#
#   tools/golden/compare-pages.sh [--out dir] [--scale s] score...
#
# Defaults: --out ~/tmp/pauta-m3-compare, --scale 1; scores default to tests/fixtures/*.musicxml.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
out="$HOME/tmp/pauta-m3-compare"
scale=1
scores=()
while [ $# -gt 0 ]; do
  case "$1" in
    --out) out=$2; shift 2 ;;
    --scale) scale=$2; shift 2 ;;
    -h|--help) sed -n '2,8p' "$0"; exit 0 ;;
    *) scores+=("$1"); shift ;;
  esac
done
if [ ${#scores[@]} -eq 0 ]; then
  scores=("$root"/tests/fixtures/*.musicxml)
fi

tmp=$(mktemp -d "${TMPDIR:-/tmp}/pauta-compare-pages.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$out"
(cd "$root" && cargo build -q -p pauta --features raster --example render_page)
render="$root/target/debug/examples/render_page"

for score in "${scores[@]}"; do
  name=$(basename "$score")
  name=${name%.*}
  svg="$tmp/$name.svg"
  node "$root/tools/golden/page-svg.mjs" "$score" "$svg"
  w=$(grep -o '^<svg[^>]*' "$svg" | grep -o ' width="[0-9.]*"' | head -1 | grep -o '[0-9.]\+')
  h=$(grep -o '^<svg[^>]*' "$svg" | grep -o ' height="[0-9.]*"' | head -1 | grep -o '[0-9.]\+')
  { printf '<!DOCTYPE html><html><head><meta charset="utf-8"><style>body{margin:0;background:#fff}svg{display:block}</style></head><body>'
    cat "$svg"
    printf '</body></html>'; } >"$tmp/$name.html"
  google-chrome-stable --headless=new --disable-gpu --no-first-run --disable-extensions --hide-scrollbars \
    --user-data-dir="$tmp/profile" --force-device-scale-factor="$scale" --window-size="${w%.*},${h%.*}" \
    --screenshot="$out/$name-osmd.png" "file://$tmp/$name.html" >/dev/null 2>&1
  "$render" "$score" "$out/$name-pauta.png" --scale "$scale"
  echo "$out/$name-osmd.png $out/$name-pauta.png"
done
