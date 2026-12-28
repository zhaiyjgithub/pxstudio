#!/usr/bin/env bash
# Compares app size, time to first window and idle memory of PXStudio and PXTOOL (macOS).
#   scripts/bench-macos.sh [PXStudio.app] [PXTOOL.app]
# Needs Accessibility permission for the terminal (System Events counts the windows).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
apps=("${1:-$root/.nsh/out/PXStudio.app}" "${2:-/Applications/PXTOOL.app}")
runs=5
for app in "${apps[@]}"; do
  [ -d "$app" ] || { echo "skip: $app not found"; continue; }
  name="$(basename "$app" .app)"
  exe="$app/Contents/MacOS/$name"
  echo "== $name"
  echo "size:  $(du -sh "$app" | cut -f1)"
  for i in $(seq 1 $runs); do
    s=$(python3 -c 'import time;print(time.time())')
    "$exe" >/dev/null 2>&1 & pid=$!
    for _ in $(seq 1 400); do
      n=$(osascript -e "tell application \"System Events\" to count windows of (first process whose unix id is $pid)" 2>/dev/null || echo 0)
      [ "${n:-0}" -ge 1 ] 2>/dev/null && break
    done
    e=$(python3 -c 'import time;print(time.time())')
    sleep 5
    rss=$(ps -o rss= -p "$pid" | awk '{printf "%.0f", $1/1024}')
    python3 -c "print('run $i: first window %.2f s, idle RSS $rss MB' % ($e-$s))"
    kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; sleep 2
  done
done
