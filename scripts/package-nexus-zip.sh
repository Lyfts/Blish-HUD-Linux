#!/usr/bin/env bash
set -euo pipefail

# Packages blish_hud_nexus.dll and Blish HUD into a single zip ready to
# extract directly into <GW2>/addons/.
#
# Usage: ./scripts/package-nexus-zip.sh [BLISH_BUILD_DIR] [OUTPUT_ZIP]

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

if [[ $# -ge 1 ]]; then
  BLISH_BUILD_DIR="$(realpath -m "$1")"
else
  BLISH_BUILD_DIR="$REPO_ROOT/Blish HUD/bin/x64/Release/net472"
fi

if [[ $# -ge 2 ]]; then
  OUTPUT_ZIP="$(realpath -m "$2")"
else
  OUTPUT_ZIP="$REPO_ROOT/dist/Blish-HUD-Nexus.zip"
fi

if [[ ! -f "$BLISH_BUILD_DIR/Blish HUD.exe" ]]; then
  echo "Error: Blish HUD build not found at: $BLISH_BUILD_DIR/Blish HUD.exe" >&2
  echo "" >&2
  echo "Blish HUD (.NET Framework 4.7.2) must be built on Windows or downloaded from" >&2
  echo "GitHub Actions CI artifacts, then passed as the first argument:" >&2
  echo "  ./scripts/package-nexus-zip.sh /path/to/blish-build [OUTPUT_ZIP]" >&2
  exit 1
fi

if ! command -v zip >/dev/null 2>&1; then
  echo "Error: 'zip' command is required but not installed." >&2
  exit 1
fi

echo "==> Building blish_hud_nexus.dll for x86_64-pc-windows-gnu..."
export CXXSTDLIB_STATIC_x86_64_pc_windows_gnu="${CXXSTDLIB_STATIC_x86_64_pc_windows_gnu:-1}"
(
  cd "$REPO_ROOT"
  cargo +nightly build --release --target x86_64-pc-windows-gnu --manifest-path nexus-addon/Cargo.toml
)

DLL_PATH="$REPO_ROOT/nexus-addon/target/x86_64-pc-windows-gnu/release/blish_hud_nexus.dll"
if [[ ! -f "$DLL_PATH" ]]; then
  echo "Error: Expected built DLL not found at: $DLL_PATH" >&2
  exit 1
fi

STAGING_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGING_DIR"' EXIT

echo "==> Staging Nexus package..."
cp "$DLL_PATH" "$STAGING_DIR/blish_hud_nexus.dll"
mkdir -p "$STAGING_DIR/blish_hud"
cp -a "$BLISH_BUILD_DIR/." "$STAGING_DIR/blish_hud/"
rm -f "$STAGING_DIR/blish_hud/Blish HUD.xml"

mkdir -p "$(dirname "$OUTPUT_ZIP")"
rm -f "$OUTPUT_ZIP"

(
  cd "$STAGING_DIR"
  zip -r -q "$OUTPUT_ZIP" blish_hud_nexus.dll blish_hud
)

echo "==> Created: $OUTPUT_ZIP"
if command -v unzip >/dev/null 2>&1; then
  echo "==> Contents summary:"
  unzip -l "$OUTPUT_ZIP" | head -n 25
  TOTAL_ENTRIES="$(unzip -Z -1 "$OUTPUT_ZIP" | wc -l)"
  echo "Total zip entries: $TOTAL_ENTRIES"
else
  ls -lh "$OUTPUT_ZIP"
fi
