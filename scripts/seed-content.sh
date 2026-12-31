#!/usr/bin/env bash
set -euo pipefail

# Populates "Blish HUD/Content/bin/Windows/Content/" with prebuilt MonoGame
# assets (.xnb shaders, fonts, textures) so Blish HUD can be built natively
# on Linux without running MGCB / DirectX fxc.
#
# Usage:
#   ./scripts/seed-content.sh                          # Download latest release zip via gh CLI
#   ./scripts/seed-content.sh /path/to/release.zip     # Extract from a local Blish-HUD-Nexus or Blish HUD zip
#   ./scripts/seed-content.sh /path/to/Content         # Copy from an existing Content (or blish_hud) directory

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
TARGET_DIR="$REPO_ROOT/Blish HUD/Content/bin/Windows/Content"

TMP_DIR="$(mktemp -d)"
cleanup() {
  if [[ -d "$TMP_DIR" ]]; then
    chmod -R u+rwX "$TMP_DIR" 2>/dev/null || true
    rm -rf "$TMP_DIR"
  fi
}
trap cleanup EXIT

copy_content_dir() {
  local src="$1"
  if [[ ! -d "$src/effects" ]]; then
    echo "Error: Expected compiled shaders under '$src/effects', but none were found." >&2
    exit 1
  fi
  mkdir -p "$TARGET_DIR"
  cp -a "$src/." "$TARGET_DIR/"
}

extract_from_zip() {
  local zip_path="$1"
  if ! command -v unzip >/dev/null 2>&1; then
    echo "Error: 'unzip' is required but not installed." >&2
    exit 1
  fi
  local rc=0
  unzip -q "$zip_path" -d "$TMP_DIR/extracted" || rc=$?
  # unzip returns 1 on non-fatal warnings (e.g. backslash separators in Windows-built zips)
  if [[ "$rc" -gt 1 ]]; then
    exit "$rc"
  fi
  # Windows-built zips can omit Unix execute bits on directories
  chmod -R u+rwX "$TMP_DIR/extracted"
  if [[ -d "$TMP_DIR/extracted/blish_hud/Content" ]]; then
    copy_content_dir "$TMP_DIR/extracted/blish_hud/Content"
  elif [[ -d "$TMP_DIR/extracted/Content" ]]; then
    copy_content_dir "$TMP_DIR/extracted/Content"
  else
    echo "Error: Could not find 'blish_hud/Content' or 'Content' inside '$zip_path'." >&2
    exit 1
  fi
}

if [[ $# -ge 1 ]]; then
  SOURCE="$(realpath "$1")"
  if [[ -f "$SOURCE" && "$SOURCE" == *.zip ]]; then
    echo "==> Extracting prebuilt Content from $SOURCE..."
    extract_from_zip "$SOURCE"
  elif [[ -d "$SOURCE/Content" ]]; then
    echo "==> Copying prebuilt Content from $SOURCE/Content..."
    copy_content_dir "$SOURCE/Content"
  elif [[ -d "$SOURCE" ]]; then
    echo "==> Copying prebuilt Content from $SOURCE..."
    copy_content_dir "$SOURCE"
  else
    echo "Error: Source not found: $1" >&2
    exit 1
  fi
else
  if ! command -v gh >/dev/null 2>&1; then
    echo "Error: 'gh' CLI is required to download the latest release, or pass a local zip/directory:" >&2
    echo "  ./scripts/seed-content.sh /path/to/Blish-HUD-Nexus.zip" >&2
    echo "  ./scripts/seed-content.sh /path/to/<GW2>/addons/blish_hud/Content" >&2
    exit 1
  fi
  REPO="${GITHUB_REPOSITORY:-Lyfts/Blish-HUD-Linux}"
  echo "==> Downloading latest release archive from $REPO..."
  gh release download --repo "$REPO" --pattern 'Blish-HUD-Nexus-*.zip' --dir "$TMP_DIR"
  ZIP_FILE="$(find "$TMP_DIR" -maxdepth 1 -name 'Blish-HUD-Nexus-*.zip' | head -n 1)"
  if [[ -z "$ZIP_FILE" ]]; then
    echo "Error: Failed to download a Blish-HUD-Nexus-*.zip archive from $REPO." >&2
    exit 1
  fi
  extract_from_zip "$ZIP_FILE"
fi

EFFECT_COUNT="$(find "$TARGET_DIR/effects" -maxdepth 1 -name '*.xnb' | wc -l)"
echo "==> Seeded $TARGET_DIR ($EFFECT_COUNT compiled shaders in effects/)."
