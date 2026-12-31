#!/usr/bin/env bash
set -euo pipefail

# Builds Blish HUD (natively via dotnet, reusing prebuilt MonoGame Content/)
# and blish_hud_nexus.dll (via cargo cross-compilation), then packages them
# into a zip ready to extract into <GW2>/addons/ (or deploys directly).
#
# Usage:
#   ./scripts/package-nexus-zip.sh [OPTIONS] [BLISH_BUILD_DIR] [OUTPUT_ZIP]
#
# Options:
#   --deploy <GW2_ADDONS_DIR>  Copy built files directly into <GW2>/addons/ (skips zip)
#   --no-build-blish           Skip building Blish HUD.csproj (use existing BLISH_BUILD_DIR)
#   --no-build-nexus           Skip building blish_hud_nexus.dll (use existing DLL)
#   -c, --configuration <CFG>  Blish HUD build configuration (default: Release)

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

DEPLOY_DIR=""
BUILD_BLISH=1
BUILD_NEXUS=1
CONFIG="Release"
POSITIONAL=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    --deploy)
      DEPLOY_DIR="$(realpath -m "${2:?--deploy requires a target addons directory}")"
      shift 2
      ;;
    --no-build-blish)
      BUILD_BLISH=0
      shift
      ;;
    --no-build-nexus)
      BUILD_NEXUS=0
      shift
      ;;
    -c|--configuration)
      CONFIG="${2:?--configuration requires a value}"
      shift 2
      ;;
    -h|--help)
      sed -n '4,16p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      POSITIONAL+=("$1")
      shift
      ;;
  esac
done

if [[ ${#POSITIONAL[@]} -ge 1 ]]; then
  BLISH_BUILD_DIR="$(realpath -m "${POSITIONAL[0]}")"
  BUILD_BLISH=0
else
  BLISH_BUILD_DIR="$REPO_ROOT/Blish HUD/bin/x64/$CONFIG/net472"
fi

if [[ ${#POSITIONAL[@]} -ge 2 ]]; then
  OUTPUT_ZIP="$(realpath -m "${POSITIONAL[1]}")"
else
  OUTPUT_ZIP="$REPO_ROOT/dist/Blish-HUD-Nexus.zip"
fi

if [[ "$BUILD_BLISH" -eq 1 ]]; then
  if ! command -v dotnet >/dev/null 2>&1; then
    echo "Error: 'dotnet' SDK is required to build Blish HUD locally." >&2
    exit 1
  fi
  echo "==> Building Blish HUD ($CONFIG|x64, SkipContentBuild=true)..."
  dotnet build "$REPO_ROOT/Blish HUD/Blish HUD.csproj" \
    -c "$CONFIG" \
    -p:Platform=x64 \
    -p:SkipContentBuild=true \
    -v minimal
fi

if [[ ! -f "$BLISH_BUILD_DIR/Blish HUD.exe" ]]; then
  echo "Error: Blish HUD build not found at: $BLISH_BUILD_DIR/Blish HUD.exe" >&2
  exit 1
fi

if [[ ! -f "$BLISH_BUILD_DIR/Content/effects/gw2master.xnb" ]]; then
  echo "Warning: Compiled shaders not found under $BLISH_BUILD_DIR/Content/effects/." >&2
  echo "         Run './scripts/seed-content.sh' once to populate prebuilt Content/ assets." >&2
fi

DLL_PATH="$REPO_ROOT/nexus-addon/target/x86_64-pc-windows-gnu/release/blish_hud_nexus.dll"
if [[ "$BUILD_NEXUS" -eq 1 ]]; then
  echo "==> Building blish_hud_nexus.dll for x86_64-pc-windows-gnu..."
  export CXXSTDLIB_STATIC_x86_64_pc_windows_gnu="${CXXSTDLIB_STATIC_x86_64_pc_windows_gnu:-1}"
  (
    cd "$REPO_ROOT"
    cargo +nightly build --release --target x86_64-pc-windows-gnu --manifest-path nexus-addon/Cargo.toml
  )
fi

if [[ ! -f "$DLL_PATH" ]]; then
  echo "Error: Expected built DLL not found at: $DLL_PATH" >&2
  exit 1
fi

if [[ -n "$DEPLOY_DIR" ]]; then
  echo "==> Deploying directly to $DEPLOY_DIR..."
  mkdir -p "$DEPLOY_DIR/blish_hud"
  cp "$DLL_PATH" "$DEPLOY_DIR/blish_hud_nexus.dll"
  cp -a "$BLISH_BUILD_DIR/." "$DEPLOY_DIR/blish_hud/"
  rm -f "$DEPLOY_DIR/blish_hud/Blish HUD.xml"
  echo "==> Deployed to $DEPLOY_DIR"
  exit 0
fi

if ! command -v zip >/dev/null 2>&1; then
  echo "Error: 'zip' command is required but not installed." >&2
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
