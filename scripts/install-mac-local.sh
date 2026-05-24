#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "install:mac must run on macOS." >&2
  exit 1
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
app_name="Nyvox.app"
bundle_dir="$repo_root/target/aarch64-apple-darwin/release/bundle/macos"
source_app="$bundle_dir/$app_name"
dmg_dir="$repo_root/target/aarch64-apple-darwin/release/bundle/dmg"
target_app="/Applications/$app_name"
mount_dir=""

cleanup() {
  if [[ -n "$mount_dir" && -d "$mount_dir" ]]; then
    hdiutil detach "$mount_dir" -quiet >/dev/null 2>&1 || true
    rmdir "$mount_dir" >/dev/null 2>&1 || true
  fi
}
trap cleanup EXIT

cd "$repo_root"

pnpm package:mac

if [[ ! -d "$source_app" ]]; then
  dmg_path=""
  for candidate in "$dmg_dir"/*.dmg; do
    [[ -e "$candidate" ]] || continue
    if [[ -z "$dmg_path" || "$candidate" -nt "$dmg_path" ]]; then
      dmg_path="$candidate"
    fi
  done
  if [[ -z "$dmg_path" ]]; then
    echo "Built app not found: $source_app" >&2
    echo "Built DMG not found in: $dmg_dir" >&2
    exit 1
  fi

  mount_dir="$(mktemp -d "${TMPDIR:-/tmp}/nyvox-dmg.XXXXXX")"
  hdiutil attach "$dmg_path" -mountpoint "$mount_dir" -nobrowse -quiet
  source_app="$(find "$mount_dir" -maxdepth 2 -type d -name "$app_name" -print -quit)"
  if [[ -z "$source_app" || ! -d "$source_app" ]]; then
    echo "Mounted DMG does not contain $app_name: $dmg_path" >&2
    exit 1
  fi
fi

rm -rf "$target_app"
ditto "$source_app" "$target_app"
xattr -dr com.apple.quarantine "$target_app" 2>/dev/null || true
if open "$target_app"; then
  echo "Installed and opened $target_app"
else
  echo "Installed $target_app, but macOS refused to open it automatically." >&2
fi
