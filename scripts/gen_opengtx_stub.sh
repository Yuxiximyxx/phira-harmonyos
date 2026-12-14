#!/usr/bin/env bash
set -euo pipefail

# Generates a link-time ELF stub for Huawei HMS Graphics Accelerate Kit's
# libopengtx.so when compiling against the OpenHarmony Public SDK (which does
# not bundle the proprietary DevEco Studio `hms/` directory).
# At runtime on HarmonyOS NEXT devices, the system provides /system/lib64/libopengtx.so.

OHOS_NDK_HOME="${1:-${OHOS_NDK_HOME:-}}"
if [[ -z "$OHOS_NDK_HOME" ]]; then
  echo "Usage: $0 <OHOS_NDK_HOME>" >&2
  exit 1
fi

CLANG="$OHOS_NDK_HOME/native/llvm/bin/clang"
SYSROOT="$OHOS_NDK_HOME/native/sysroot"
OUT_SO="$SYSROOT/usr/lib/aarch64-linux-ohos/libopengtx.so"

if [[ -f "$OUT_SO" ]]; then
  echo "libopengtx.so already exists at $OUT_SO"
  exit 0
fi

TMP_C="$(mktemp /tmp/opengtx_stub.XXXXXX.c)"
trap 'rm -f "$TMP_C"' EXIT

cat > "$TMP_C" <<'EOF'
#include <stdint.h>

void *HMS_OpenGTX_CreateContext(void *cb) { (void)cb; return 0; }
uint32_t HMS_OpenGTX_SetConfiguration(void *ctx, const void *cfg) { (void)ctx; (void)cfg; return 0; }
uint32_t HMS_OpenGTX_DestroyContext(void **ctx) { (void)ctx; return 0; }
uint32_t HMS_OpenGTX_Activate(void *ctx) { (void)ctx; return 0; }
uint32_t HMS_OpenGTX_Deactivate(void *ctx) { (void)ctx; return 0; }
uint32_t HMS_OpenGTX_DispatchFrameRenderInfo(void *ctx, const void *info) { (void)ctx; (void)info; return 0; }
uint32_t HMS_OpenGTX_DispatchGameSceneInfo(void *ctx, const void *info) { (void)ctx; (void)info; return 0; }
uint32_t HMS_OpenGTX_DispatchNetworkInfo(void *ctx, const void *info) { (void)ctx; (void)info; return 0; }
EOF

"$CLANG" \
  --target=aarch64-linux-ohos \
  --sysroot="$SYSROOT" \
  -shared -fPIC \
  -Wl,-soname,libopengtx.so \
  -o "$OUT_SO" \
  "$TMP_C"

echo "Generated link-time stub: $OUT_SO"
