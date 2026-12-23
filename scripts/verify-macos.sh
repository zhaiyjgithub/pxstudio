#!/usr/bin/env bash
# Checks a packaged PXStudio.app (docs/packaging.md): nothing points outside the bundle, the
# signature holds, and the app, run from a copy elsewhere with a clean environment, starts the
# core, lists the demo device, captures and decodes with the C plugins.
#
#   scripts/verify-macos.sh [PATH/TO/PXStudio.app]     (default .nsh/out/PXStudio.app)
#
# The app runs its own self-test (`--pxstudio-selftest`, src/shell/selftest.ts) and prints one
# `PXSTUDIO-SELFTEST {json}` line. `DYLD_PRINT_LIBRARIES=1` lists every image it loads, so the
# script can also prove the libraries and plugins came from the bundle. A window opens for a
# few seconds. Set PXSTUDIO_VERIFY_OPEN=0 to skip the second run through LaunchServices.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
src="${1:-$root/.nsh/out/PXStudio.app}"
[ -d "$src" ] || { echo "error: $src not found" >&2; exit 1; }
work="$(mktemp -d /tmp/pxstudio-verify.XXXXXX)"
trap 'rm -rf "$work"' EXIT
fails=0
ok() { printf 'ok    %s\n' "$*"; }
bad() { printf 'FAIL  %s\n' "$*" >&2; fails=$((fails + 1)); }

# 1. Static: references, signature.
refs=0
while IFS= read -r f; do
  while IFS= read -r dep; do
    case "$dep" in
      /System/*|/usr/lib/*|@rpath/*) ;;
      *) bad "${f#"$src"/} references $dep"; refs=1 ;;
    esac
  done < <(otool -L "$f" | tail -n +2 | awk '{print $1}')
done < <(find "$src/Contents/MacOS" "$src/Contents/Frameworks" -type f | while IFS= read -r p; do file "$p" | grep -q 'Mach-O' && echo "$p"; done)
[ "$refs" = 0 ] && ok "otool -L: only system libraries and @rpath references"

if codesign --verify --deep --strict "$src" 2>"$work/codesign.txt"; then
  ok "codesign --verify --deep --strict ($(codesign -dv "$src" 2>&1 | grep -E '^(Signature|Authority=)' | head -n 1))"
else
  bad "codesign --verify --deep --strict: $(cat "$work/codesign.txt")"
fi
icon_name="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIconName' "$src/Contents/Info.plist" 2>/dev/null || true)"
if [ "$icon_name" = AppIcon ] && [ -f "$src/Contents/Resources/Assets.car" ] && [ -f "$src/Contents/Resources/AppIcon.icns" ]; then
  ok "icon: Assets.car (CFBundleIconName AppIcon) and AppIcon.icns"
else
  bad "icon: needs Resources/Assets.car with CFBundleIconName AppIcon, and AppIcon.icns"
fi
for d in Frameworks/c_decoders Resources/demo Resources/res; do
  [ -d "$src/Contents/$d" ] && ok "Contents/$d ($(find "$src/Contents/$d" -type f | wc -l | tr -d ' ') files)" || bad "Contents/$d is missing"
done

# 2. Dynamic: a copy outside the repository, a clean environment, a throwaway HOME.
app="$work/PXStudio.app"
cp -R "$src" "$app"
mkdir "$work/home"
check_run() { # check_run LABEL STDERR-FILE [need-dyld]
  local label="$1" err="$2" dyld="${3:-}" line
  line="$(grep -h '^.*PXSTUDIO-SELFTEST ' "$err" | tail -n 1 | sed 's/.*PXSTUDIO-SELFTEST //' || true)"
  if [ -z "$line" ]; then bad "$label: no PXSTUDIO-SELFTEST line (see $err)"; tail -n 20 "$err" >&2; return; fi
  if printf '%s' "$line" | grep -q '"ok":true'; then ok "$label: $line"; else bad "$label: $line"; fi
  if [ -n "$dyld" ]; then
    if grep -E '/opt/homebrew|/usr/local|/\.cargo-targets|/\.worktrees|/pxstudio/' "$err" | grep -v "$work" | grep -q 'dyld'; then
      bad "$label: an image was loaded from outside the bundle"
      grep -E '/opt/homebrew|/usr/local|/\.cargo-targets' "$err" | head -n 5 >&2
    else
      ok "$label: no image loaded from Homebrew, /usr/local or the repository"
    fi
    grep -q "$app/Contents/Frameworks/c_decoders/uart_c.so" "$err" && ok "$label: uart_c.so loaded from the bundle" || bad "$label: uart_c.so was not loaded from the bundle"
    grep -q "$app/Contents/Frameworks/libglib-2.0.0.dylib" "$err" && ok "$label: glib loaded from the bundle" || bad "$label: glib was not loaded from the bundle"
  fi
}
wait_for() { # wait_for PID SECONDS
  local pid="$1" n=$(($2 * 2))
  while kill -0 "$pid" 2>/dev/null && [ "$n" -gt 0 ]; do sleep 0.5; n=$((n - 1)); done
  if kill -0 "$pid" 2>/dev/null; then kill "$pid" 2>/dev/null || true; return 1; fi
}

env -i HOME="$work/home" PATH=/usr/bin:/bin DYLD_PRINT_LIBRARIES=1 \
  "$app/Contents/MacOS/PXStudio" --pxstudio-selftest 2>"$work/direct.err" >/dev/null &
pid=$!
wait_for "$pid" 120 || bad "direct run: still running after 120 s, killed"
check_run "direct run (env -i)" "$work/direct.err" dyld

if [ "${PXSTUDIO_VERIFY_OPEN:-1}" = 1 ]; then
  open -n -W --stderr "$work/open.err" "$app" --args --pxstudio-selftest &
  pid=$!
  wait_for "$pid" 120 || bad "open run: still running after 120 s, killed"
  check_run "open run (LaunchServices)" "$work/open.err"
fi

[ "$fails" = 0 ] && { echo "verify-macos: all checks passed"; exit 0; }
echo "verify-macos: $fails check(s) failed" >&2
exit 1
