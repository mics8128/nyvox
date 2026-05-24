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
target_app="/Applications/$app_name"

cd "$repo_root"

pnpm package:mac

if [[ ! -d "$source_app" ]]; then
  echo "Built app not found: $source_app" >&2
  exit 1
fi

rm -rf "$target_app"
ditto "$source_app" "$target_app"
xattr -dr com.apple.quarantine "$target_app" 2>/dev/null || true
open "$target_app"

echo "Installed and opened $target_app"
