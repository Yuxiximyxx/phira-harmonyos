# Phira HarmonyOS NEXT (OpenHarmony) Workspace

Native HarmonyOS NEXT (`aarch64-unknown-linux-ohos`, API 20 / HarmonyOS 6.0) porting workspace for [TeamFlos/phira](https://github.com/TeamFlos/phira) and [TeamFlos/phira-ohos](https://github.com/TeamFlos/phira-ohos).

## Workspace Layout

```text
phira-ohos-workspace/
├── phira/                    # Rust core engine (v0.8.3, upstream OHOS NAPI + OHAudio + XComponent/OpenGTX)
├── phira-ohos/               # HarmonyOS NEXT ArkTS Stage-model project (DevEco Studio)
│   └── entry/
│       ├── libs/arm64-v8a/   # Built libphira.so (gitignored)
│       └── src/main/resources/resfile/assets/  # Bundled runtime assets (gitignored)
└── scripts/
    ├── build_ohos.sh         # One-command macOS/Linux build & sync script
    └── gen_opengtx_stub.sh   # Generates link-time libopengtx.so stub for OpenHarmony Public SDK
```

## Architecture Highlights

Upstream `phira` (v0.8.3) + `prpr-miniquad` + `sasa` already implement the native HarmonyOS backend:

- **Graphics & Multi-Touch (`prpr-miniquad/src/native/ohos.rs`)**: `XComponent` (`SURFACE`) + EGL RGBA8888 render thread, `OH_Input_AddInputEventInterceptor` (`setInterceptorState`), `OpenGTX` 120–144 Hz LTPO support, `UserInteractive` QoS, and HiLog stdio redirection.
- **Audio (`sasa` with `features = ["ohos"]`)**: Native `OHAudio` low-latency backend with configurable buffer size (`128`/`256`/`512`) in Phira settings.
- **Video BGA (`prpr-avc`)**: Automatically downloads prebuilt `aarch64-unknown-linux-ohos` FFmpeg static libraries during `cargo`/`ohrs` build.
- **Assets & Storage**: Bundled assets are loaded from `/data/storage/el1/bundle/entry/resources/resfile/assets`, and user data/cache/charts are stored under `/data/storage/el2/base`.
- **NAPI Bridge (`phira-ohos/entry/src/main/rs/libphira/index.d.ts`)**: `registerArktsCallback`, `registerInputboxCallback`, `onInputboxResponse`, `setInterceptorState`, `setInputText`, `setChosenFile`, `markAutoImport`, `processExportFdOhos`, `onForeground`, `onBackground`.

## Prerequisites (macOS Apple Silicon / Linux)

1. **Rust Toolchain** (matches `phira/rust-toolchain.toml`):
   ```bash
   rustup toolchain install nightly-2026-01-01 --target aarch64-unknown-linux-ohos
   cargo install ohrs
   ```
2. **OpenHarmony / HarmonyOS SDK (API 20 / 6.0.0+)**:
   - Either install **DevEco Studio 6.0.0+** (macOS ARM64 default SDK path: `/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony`),
   - Or extract the OpenHarmony 6.0 Public SDK (`L2-SDK-MAC-M1-PUBLIC.tar.gz`) into `.sdk/openharmony/`.

## Build & Sync

```bash
./scripts/build_ohos.sh
```

This script:
1. Auto-detects `OHOS_NDK_HOME` (or uses your exported `OHOS_NDK_HOME`).
2. Links Huawei HMS `libopengtx.so` if adjacent, or generates a link-time ELF stub via `scripts/gen_opengtx_stub.sh` when using the OpenHarmony Public SDK.
3. Compiles `libphira.so` (`aarch64-unknown-linux-ohos`, release) using `ohrs build --release --arch aarch`.
4. Copies `libphira.so` to `phira-ohos/entry/libs/arm64-v8a/libphira.so`, syncs `phira/assets/` into `phira-ohos/entry/src/main/resources/resfile/assets/`, and initializes `phira-ohos/build-profile.json5`.

## HarmonyOS 7 Immersive Light & Compliance

- **HarmonyOS 7 Immersive Light (`沉浸光感`)**:
  - Declares `ohos.arkui.UIMaterial.state = "enable"` in `entry/src/main/module.json5`.
  - Uses system-managed translucent optical dialogs (`customStyle: false`, `cornerRadius: 32`, `BlurStyle.COMPONENT_ULTRA_THICK`, no conflicting manual `.shadow()`) and `@kit.UIDesignKit` `hdsEffect` interactive `pointLight` on buttons (`ImmersiveMaterialUtil.ets`).
  - Includes `phira-ohos/build-profile-hm7.json5` targeting `targetSdkVersion: "26.0.0"` for DevEco Studio 7.0+ builds.
- **Full-Screen Game Immersion & UX Standards**:
  - Hides status bar, navigation bar, and bottom gesture indicator (`navigationIndicator`), sets transparent system bar properties, pure black window background (no cold-start flash), and edge-to-edge `expandSafeArea`.
  - Uses centralized `hilog` (`Logger.ets`), AppGallery-compliant localized strings and permission reasons, responsive phone/tablet/2-in-1 dialog layout, and `.zip`/`.pez` file association.

## System Font & Bundled Runtime Assets (`assets-custom/`)

On HarmonyOS NEXT, Phira automatically loads the device's static system font (`/system/fonts/HarmonyOS_Sans_SC_Regular.ttf` / `Medium.ttf`, automatically skipping variable fonts that `ab_glyph` cannot weight-interpolate) and falls back to `assets-custom/font.ttf`:

- `assets-custom/font.ttf`: Static **HarmonyOS Sans SC Regular** (weight 400, non-variable TTF for crisp `ab_glyph` rendering)
- `assets-custom/background.jpg`: Original 16:9 dark futuristic rhythm-game menu wallpaper

Both `scripts/build_ohos.sh` and the GitHub Actions workflow automatically overlay `assets-custom/` into `phira-ohos/entry/src/main/resources/resfile/assets/`. You can swap either file with your own `.ttf` or `.jpg` at any time.

## Automated `.hap` Build & Releases (GitHub Actions)

The workflow `.github/workflows/build-hap.yml` compiles `libphira.so` and assembles `phira-harmonyos-v0.8.3-arm64-unsigned.hap` using HarmonyOS Command Line Tools 6.0.1 (API 21) and publishes both to **GitHub Releases**.

> **HarmonyOS NEXT Signing Requirement**: Retail HarmonyOS NEXT devices require every `.hap` to be signed with a valid Huawei Developer certificate and device-bound profile (`.p12` + `.cer` + `.p7b`). Sign the released `.hap` with `hap-sign-tool` (see Release notes) or auto-sign in DevEco Studio before installing via `hdc install`.

## Sign & Run on HarmonyOS Tablet/Device

1. Open `phira-ohos/` in **DevEco Studio 6.0.0+**.
2. Go to **File → Project Structure → Signing Configs**, connect your HarmonyOS device, check **Automatically generate signature**, and click **Apply**.
3. Click **Run** to build, sign, and deploy the `.hap`.
4. (Optional) Push `.pez` charts via `hdc`:
   ```bash
   hdc file send ./test_chart.pez /data/app/el2/100/base/org.flos.phira.hmos.game/haps/entry/files/
   ```

## License

Based on [TeamFlos/phira](https://github.com/TeamFlos/phira) and [TeamFlos/phira-ohos](https://github.com/TeamFlos/phira-ohos), licensed under **GPL-3.0-only**.
