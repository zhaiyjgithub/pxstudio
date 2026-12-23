#!/usr/bin/env bash
# PXStudio macOS packaging: builds the .app with `nsh package` and post-processes it
# (design doc 5.5, docs/packaging.md): C decoder plugins, firmware and resources, every
# non-system dylib, install names, signature.
#
#   scripts/package-macos.sh [--out DIR]
#
# Environment:
#   PXSTUDIO_SIGN_IDENTITY  codesign identity; default "-" (ad hoc). A real identity
#                           ("Developer ID Application: ...") adds Hardened Runtime and a
#                           secure timestamp, as notarization needs.
#   PXSTUDIO_ENTITLEMENTS   an entitlements plist for the app (default: none; see docs/packaging.md).
#   PXSTUDIO_DECODER_DIR    the folder with the built C decoder plugins (`*_c.so`); default: the
#                           newest `lib/c_decoders` under $CARGO_TARGET_DIR.
#   CARGO_TARGET_DIR        where nsh built the core (use your worktree's own, DESIGN.md).
#   PXSTUDIO_ARCH           passed to `nsh package --arch` (arm64, x86_64, universal); default: this Mac's.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="$root/.nsh/out"
while [ $# -gt 0 ]; do
  case "$1" in
    --out) out="$2"; shift ;;
    *) echo "usage: $0 [--out DIR]" >&2; exit 2 ;;
  esac
  shift
done
identity="${PXSTUDIO_SIGN_IDENTITY:--}"
app="$out/PXStudio.app"
contents="$app/Contents"
frameworks="$contents/Frameworks"
resources="$contents/Resources"
exe="$contents/MacOS/PXStudio"

log() { printf '==> %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

# 1. The app. Unsigned: this script signs it once, after everything is inside.
# The app is rebuilt every time: post-processing edits the executable's load commands, so it
# does not run twice over the same package.
log "nsh package App.tsx --target macos"
rm -rf "$app"
arch_args=()
[ -n "${PXSTUDIO_ARCH:-}" ] && arch_args=(--arch "$PXSTUDIO_ARCH")
(cd "$root" && nsh package App.tsx --target macos -o "$out" ${arch_args[@]+"${arch_args[@]}"})
[ -x "$exe" ] || die "$exe not found"
mkdir -p "$frameworks/c_decoders"

# 2. C decoder plugins.
decoders="${PXSTUDIO_DECODER_DIR:-}"
if [ -z "$decoders" ]; then
  target="${CARGO_TARGET_DIR:-$root/target}"
  # shellcheck disable=SC2012
  # The plugins built with the release runner (`runner/build`) first, else the newest.
  newest="$(find "$target/runner" -path '*/lib/c_decoders/uart_c.so' -print0 2>/dev/null | xargs -0 ls -t 2>/dev/null | head -n 1 || true)"
  [ -n "$newest" ] || newest="$(find "$target" -path '*/lib/c_decoders/uart_c.so' -print0 2>/dev/null | xargs -0 ls -t 2>/dev/null | head -n 1 || true)"
  [ -n "$newest" ] || die "no built decoder plugins under $target; set PXSTUDIO_DECODER_DIR"
  decoders="$(dirname "$newest")"
fi
log "decoder plugins from $decoders"
cp "$decoders"/*_c.so "$frameworks/c_decoders/"
chmod u+w "$frameworks"/c_decoders/*.so

# 3. Firmware, default configurations and demo data (core/resources/{demo,res}).
log "resources from core/resources"
cp -R "$root/core/resources/demo" "$resources/demo"
cp -R "$root/core/resources/res" "$resources/res"

# 3b. The macOS 26+ icon. nsh's AppIcon.icns (the PNG inset on a transparent canvas) is
# a legacy icon there, which the Dock shrinks onto a grey plate. An Icon Composer bundle
# (assets/AppIcon.icon: white fill, the logo full bleed) compiled by actool gives
# Assets.car and CFBundleIconName; macOS 14-15 keep using AppIcon.icns.
log "app icon (assets/AppIcon.icon)"
xcrun --find actool >/dev/null 2>&1 || die "actool not found: install Xcode 26 or later"
icon_out="$(mktemp -d)"
xcrun actool "$root/assets/AppIcon.icon" --app-icon AppIcon --compile "$icon_out" \
  --output-partial-info-plist "$icon_out/partial.plist" --platform macosx --target-device mac \
  --minimum-deployment-target 14.0 </dev/null >/dev/null || die "actool could not compile assets/AppIcon.icon"
[ -f "$icon_out/Assets.car" ] || die "actool wrote no Assets.car"
cp "$icon_out/Assets.car" "$resources/Assets.car"
/usr/libexec/PlistBuddy -c "Delete :CFBundleIconName" "$contents/Info.plist" >/dev/null 2>&1 || true
/usr/libexec/PlistBuddy -c "Add :CFBundleIconName string AppIcon" "$contents/Info.plist"
rm -rf "$icon_out"

# 4. Non-system libraries: copy, set install names to @rpath, point references at them.
rpath_of() { # the rpath the loader needs to find Frameworks/
  case "$1" in
    "$exe") echo "@executable_path/../Frameworks" ;;
    "$frameworks"/c_decoders/*) echo "@loader_path/.." ;;
    *) # a dylib or framework binary: back up to Frameworks
      local rel="${1#"$frameworks"/}" up="@loader_path"
      while [ "$rel" != "${rel#*/}" ]; do up="$up/.."; rel="${rel#*/}"; done
      echo "$up" ;;
  esac
}

# install_name_tool without its "invalidates the code signature" notice (everything is signed again below).
int() {
  local out
  out="$(install_name_tool "$@" 2>&1)" || { printf '%s\n' "$out" >&2; die "install_name_tool $*"; }
  printf '%s\n' "$out" | grep -v 'invalidate the code signature' | grep -v '^$' >&2 || true
}

is_system() { case "$1" in /System/*|/usr/lib/*) return 0 ;; *) return 1 ;; esac; }

# Resolve a dependency named in `file` to a real path ("" when it cannot be found).
resolve() { # resolve DEP FILE: FILE is where the reference was read; its copy in the bundle has moved
  local dep="$1" file="$2" dir candidate rp
  case "$dep" in
    @loader_path/*) candidate="$(dirname "$file")/${dep#@loader_path/}" ;;
    @executable_path/*) candidate="$(dirname "$exe")/${dep#@executable_path/}" ;;
    @rpath/*)
      candidate=""
      while IFS= read -r rp; do
        case "$rp" in
          @loader_path*) rp="$(dirname "$file")${rp#@loader_path}" ;;
          @executable_path*) rp="$(dirname "$exe")${rp#@executable_path}" ;;
        esac
        if [ -e "$rp/${dep#@rpath/}" ]; then candidate="$rp/${dep#@rpath/}"; break; fi
      done < <(otool -l "$file" | awk '/cmd LC_RPATH/{getline;getline;print $2}')
      if [ -z "$candidate" ]; then
        for dir in /opt/homebrew/lib /usr/local/lib; do
          [ -e "$dir/${dep#@rpath/}" ] && { candidate="$dir/${dep#@rpath/}"; break; }
        done
      fi ;;
    *) candidate="$dep" ;;
  esac
  [ -n "$candidate" ] && [ -e "$candidate" ] && realpath_of "$candidate"
}
realpath_of() { (cd "$(dirname "$1")" && printf '%s/%s\n' "$(pwd -P)" "$(basename "$1")"); }

# Where a library goes under Frameworks/: a framework keeps its folder, a dylib is flat.
dest_rel() { # real path -> relative path under Frameworks
  case "$1" in
    *.framework/*)
      local fw="${1%%.framework/*}.framework" tail="${1#*.framework/}"
      echo "$(basename "$fw")/$tail" ;;
    *) basename "$1" ;;
  esac
}

fix() { # fix FILE [ORIGIN]: rewrite and bundle its non-system dependencies, recursively
  local file="$1" origin="${2:-$1}" id dep real rel new fwdir
  id="$(otool -D "$file" | sed -n 2p)"
  while IFS= read -r dep; do
    is_system "$dep" && continue
    [ "$dep" = "$id" ] && continue
    real="$(resolve "$dep" "$origin")" || true
    [ -n "$real" ] || die "$file: cannot find $dep"
    rel="$(dest_rel "$real")"
    new="$frameworks/$rel"
    if [ ! -e "$new" ]; then
      log "bundling $rel (from $real)"
      case "$real" in
        *.framework/*)
          fwdir="${real%%.framework/*}.framework"
          [ -d "$frameworks/$(basename "$fwdir")" ] || {
            cp -R "$fwdir" "$frameworks/$(basename "$fwdir")"
            rm -rf "$frameworks/$(basename "$fwdir")/Headers" "$frameworks/$(basename "$fwdir")"/Versions/*/Headers
            chmod -R u+w "$frameworks/$(basename "$fwdir")"
          } ;;
        *) cp -L "$real" "$new"; chmod u+w "$new" ;;
      esac
      int -id "@rpath/$rel" "$new"
      add_rpath "$new"
      fix "$new" "$real"
    fi
    int -change "$dep" "@rpath/$rel" "$file"
  done < <(otool -L "$file" | tail -n +2 | awk '{print $1}')
}

add_rpath() {
  local file="$1" rp
  rp="$(rpath_of "$file")"
  otool -l "$file" | grep -q "path $rp " || int -add_rpath "$rp" "$file"
}

log "bundling libraries"
add_rpath "$exe"
fix "$exe"
for plugin in "$frameworks"/c_decoders/*.so; do
  add_rpath "$plugin"
  fix "$plugin"
done

# 5. Check: nothing may point outside the bundle or the system.
log "checking install names"
bad=0
while IFS= read -r f; do
  while IFS= read -r dep; do
    case "$dep" in
      /System/*|/usr/lib/*|@rpath/*) ;;
      *) echo "BAD reference in ${f#"$app"/}: $dep" >&2; bad=1 ;;
    esac
  done < <(otool -L "$f" | tail -n +2 | awk '{print $1}')
  while IFS= read -r rp; do
    case "$rp" in
      @loader_path*|@executable_path*) ;;
      *) echo "BAD rpath in ${f#"$app"/}: $rp" >&2; bad=1 ;;
    esac
  done < <(otool -l "$f" | awk '/cmd LC_RPATH/{getline;getline;print $2}')
done < <(find "$exe" "$frameworks" -type f | while IFS= read -r p; do file "$p" | grep -q 'Mach-O' && echo "$p"; done)
[ "$bad" = 0 ] || die "the bundle still references libraries outside itself"

# 6. Sign inside-out, then the app; verify.
sign_args=(--force --sign "$identity")
if [ "$identity" != "-" ]; then
  sign_args+=(--options runtime --timestamp)
fi
log "signing (identity: $identity)"
sign() { # codesign, without the notice that it replaced the linker's signature
  local out
  out="$(codesign "$@" 2>&1)" || { printf '%s\n' "$out" >&2; die "codesign $*"; }
}
while IFS= read -r -d '' f; do
  sign "${sign_args[@]}" "$f"
done < <(find "$frameworks" -type f \( -name '*.dylib' -o -name '*.so' \) -print0)
for fw in "$frameworks"/*.framework; do
  [ -d "$fw" ] && sign "${sign_args[@]}" "$fw"
done
app_args=("${sign_args[@]}" --deep)
[ -n "${PXSTUDIO_ENTITLEMENTS:-}" ] && app_args+=(--entitlements "$PXSTUDIO_ENTITLEMENTS")
sign "${app_args[@]}" "$app"
codesign --verify --deep --strict --verbose=2 "$app" 2>&1 | tail -n 2
[ "${PIPESTATUS[0]}" = 0 ] || die "codesign --verify --deep --strict failed"

log "done: $app ($(du -sh "$app" | awk '{print $1}'))"
