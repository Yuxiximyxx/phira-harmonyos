#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PHIRA_DIR="$ROOT_DIR/phira"
OHOS_APP_DIR="$ROOT_DIR/phira-ohos"

# Auto-detect OHOS_NDK_HOME if not provided
if [[ -z "${OHOS_NDK_HOME:-}" ]]; then
  if [[ -d "$ROOT_DIR/.sdk/openharmony/native" ]]; then
    export OHOS_NDK_HOME="$ROOT_DIR/.sdk/openharmony"
  elif [[ -d "/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/native" ]]; then
    export OHOS_NDK_HOME="/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony"
  else
    echo "Error: OHOS_NDK_HOME is not set and OpenHarmony SDK (API 20+) was not found." >&2
    echo "Set OHOS_NDK_HOME to your OpenHarmony SDK directory (containing native/)." >&2
    exit 1
  fi
fi

export PATH="$HOME/.cargo/bin:$OHOS_NDK_HOME/native/build-tools/cmake/bin:$PATH"
export CMAKE="$OHOS_NDK_HOME/native/build-tools/cmake/bin/cmake"
export CMAKE_TOOLCHAIN_FILE_aarch64_unknown_linux_ohos="$OHOS_NDK_HOME/native/build/cmake/ohos.toolchain.cmake"
export CMAKE_GENERATOR="Ninja"
export CMAKE_MAKE_PROGRAM="$OHOS_NDK_HOME/native/build-tools/cmake/bin/ninja"

# If DevEco Studio's proprietary HMS SDK is adjacent, copy libopengtx.so into sysroot;
# otherwise generate a link-time ELF stub.
HMS_LIB="$OHOS_NDK_HOME/../hms/native/sysroot/usr/lib/aarch64-linux-ohos/libopengtx.so"
SYSROOT_LIB="$OHOS_NDK_HOME/native/sysroot/usr/lib/aarch64-linux-ohos/libopengtx.so"
if [[ -f "$HMS_LIB" && ! -f "$SYSROOT_LIB" ]]; then
  cp -f "$HMS_LIB" "$SYSROOT_LIB"
elif [[ ! -f "$SYSROOT_LIB" ]]; then
  "$ROOT_DIR/scripts/gen_opengtx_stub.sh" "$OHOS_NDK_HOME"
fi

echo "==> Using OHOS_NDK_HOME: $OHOS_NDK_HOME"
echo "==> Building libphira.so for aarch64-unknown-linux-ohos..."

(
  cd "$PHIRA_DIR/phira"
  ohrs build --release --arch aarch "$@"
)

SO_SRC="$PHIRA_DIR/phira/dist/arm64-v8a/libphira.so"
if [[ ! -f "$SO_SRC" ]]; then
  SO_SRC="$PHIRA_DIR/target/aarch64-unknown-linux-ohos/release/libphira.so"
fi

if [[ ! -f "$SO_SRC" ]]; then
  echo "Error: Built libphira.so not found." >&2
  exit 1
fi

SO_DEST="$OHOS_APP_DIR/entry/libs/arm64-v8a/libphira.so"
mkdir -p "$(dirname "$SO_DEST")"
cp -f "$SO_SRC" "$SO_DEST"
echo "==> Copied libphira.so to $SO_DEST"

ASSETS_DEST="$OHOS_APP_DIR/entry/src/main/resources/resfile/assets"
mkdir -p "$ASSETS_DEST"
cp -R "$PHIRA_DIR/assets/." "$ASSETS_DEST/"
if [[ -d "$ROOT_DIR/assets-custom" ]]; then
  cp -R "$ROOT_DIR/assets-custom/." "$ASSETS_DEST/"
fi
echo "==> Synced assets (+ assets-custom) to $ASSETS_DEST"

if [[ ! -f "$OHOS_APP_DIR/build-profile.json5" && -f "$OHOS_APP_DIR/build-profile-nosigncfg.json5" ]]; then
  cp "$OHOS_APP_DIR/build-profile-nosigncfg.json5" "$OHOS_APP_DIR/build-profile.json5"
  echo "==> Initialized build-profile.json5 from build-profile-nosigncfg.json5"
fi

echo "==> Done! Open $OHOS_APP_DIR in DevEco Studio to sign and run on your HarmonyOS device."
