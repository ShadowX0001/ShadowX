# ShadowX

ShadowX is an independent Minecraft client and launcher project based on the Starling source tree, with Horizon upstream compatibility work. Upstream notices and third-party licenses remain in this repository; see `LICENSE`, `NOTICE`, and `THIRD_PARTY_NOTICES.md`.

## Project components

| Component | Current implementation |
| --- | --- |
| Android launcher/client | Native Rust launcher rendered by the Android game process. Includes game setup/preparation, account panel, touch controls, content catalogs, mods, shaders, skins/wardrobe, device/display/performance settings, diagnostics and import inbox. |
| Desktop launcher | Separate Rust/GPUI application for Windows, macOS and Linux. Includes account, Java instance/version, mod-loader, modpack, server and game-management flows. |
| Android accounts | Microsoft device-code sign-in and saved-account selection use the shared account store; Ely.by and offline profile paths are represented in the Android launcher. Provider availability and live sign-in still require network/device verification. |
| Touch controls | Native touch state machine, editable layouts, custom controls, Bedrock-style controls and strict JSON import/export validation. |
| Pojav/Mojo layout import | Dedicated converter for supported `mControlDataList` JSON layouts, with explicit reporting for unsupported controls and invalid expressions. It is not a complete emulator of every Pojav control type. |
| Mod tooling | Rust CLI exposed as `cargo shadowx-mod`; supports content mods and code-mod workflows (WASM and native templates). |
| Android mods | Android loads native mod libraries built for the target Android ABI and matching game build. Desktop binaries and arbitrary WASM mods are not assumed to run on Android. |

## CI builds and downloads

- **ShadowX CI** runs Rust formatting, workspace/launcher checks, tests and optimized desktop launcher compilation.
- **ShadowX bootstrap and build** produces Android APK and desktop artifacts. Open a completed run, then download the `shadowx-launcher-android-arm64-v8a` artifact for the primary 64-bit Android target.
- **ShadowX release builds** builds desktop packages and Android APKs for ARM64, ARM32, x86 and x86_64. A GitHub Release is published when a `launcher@*` tag is pushed.
- CI APKs use a development/debug signing key unless a release keystore is configured. They are for installation/testing, not Play Store production signing.

## Mod SDK quick start

```sh
cargo build --release -p cargo-horizon-mod --bin cargo-shadowx-mod
cargo shadowx-mod new my-mod --template wasm
cd my-mod
cargo shadowx-mod check
cargo shadowx-mod build --wasm
```

For native code mods, use `--template native`. Native mods are platform-specific and should only use declared/stable mod APIs; pin and check the target game build before distributing them.

## Platform scope and release status

The Android launcher/client and desktop Java launcher are separate front ends over the shared project. Android has its own native launcher/setup flow; it is not a general-purpose JVM-based Pojav replacement and does not promise compatibility with every unmodified Mojang Java Edition version/mod-loader combination. The desktop launcher owns the broader Java installation and loader workflow. Check the in-app compatibility information for the selected Android game build and installed native mods.

A successful CI compile proves source/build compatibility only. It does not replace first-run device testing, Microsoft sign-in verification, actual gameplay, multiplayer checks, graphics-driver checks, storage/import tests, or release installer/signing tests. See [Android release smoke checklist](docs/ANDROID_RELEASE_CHECKLIST.md).

## License and attribution

ShadowX retains the upstream project licenses, copyright notices and third-party notices. Branding changes do not transfer ownership of upstream code or assets.
