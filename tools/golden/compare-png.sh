#!/usr/bin/env bash
# Renders golden cases twice, for comparing by eye:
#   <out>/<case>.chrome.png  the original VexFlow SVG (tools/golden/vexflow.mjs --svg) in headless Chrome
#   <out>/<case>.pauta.png   the port, through the golden interpreter and the raster backend
#                            (crates/pauta-engrave/examples/render_golden.rs)
#
#   tools/golden/compare-png.sh [--out dir] [--scale s] case...
#
# Defaults: --out ~/tmp/pauta-m2-compare, --scale 2. Cases are golden case names (as in
# tests/golden/vexflow/<case>.json); the goldens are regenerated into a temporary directory, so
# cases not committed yet work too. Needs `npm install` in tools/golden.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
out="$HOME/tmp/pauta-m2-compare"
scale=2
cases=()
while [ $# -gt 0 ]; do
  case "$1" in
    --out) out=$2; shift 2 ;;
    --scale) scale=$2; shift 2 ;;
    -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
    *) cases+=("$1"); shift ;;
  esac
done
if [ ${#cases[@]} -eq 0 ]; then
  echo "usage: $0 [--out dir] [--scale s] case..." >&2
  exit 2
fi

tmp=$(mktemp -d "${TMPDIR:-/tmp}/pauta-compare.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$out"

(cd "$root" && node tools/golden/vexflow.mjs --out "$tmp/json" --svg "$tmp/svg" "${cases[@]}" >/dev/null)
(cd "$root" && cargo build -q -p pauta-engrave --features raster --example render_golden)
render="$root/target/debug/examples/render_golden"

for c in "${cases[@]}"; do
  svg="$tmp/svg/$c.svg"
  if [ ! -f "$svg" ]; then
    echo "$c: no such case" >&2
    continue
  fi
  w=$(grep -o '^<svg[^>]*' "$svg" | grep -o ' width="[0-9.]*"' | head -1 | grep -o '[0-9.]\+')
  h=$(grep -o '^<svg[^>]*' "$svg" | grep -o ' height="[0-9.]*"' | head -1 | grep -o '[0-9.]\+')
  { printf '<!DOCTYPE html><html><head><meta charset="utf-8"><style>body{margin:0;background:#fff}svg{display:block}</style></head><body>'
    cat "$svg"
    printf '</body></html>'; } >"$tmp/$c.html"
  google-chrome-stable --headless=new --disable-gpu --no-first-run --disable-extensions --hide-scrollbars \
    --user-data-dir="$tmp/profile" --force-device-scale-factor="$scale" --window-size="$w,$h" \
    --screenshot="$out/$c.chrome.png" "file://$tmp/$c.html" >/dev/null 2>&1
  "$render" "$tmp/json/$c.json" "$out/$c.pauta.png" --scale "$scale" --size "${w}x${h}"
  echo "$out/$c.chrome.png $out/$c.pauta.png"
done
