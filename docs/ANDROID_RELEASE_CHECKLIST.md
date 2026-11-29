# Android release smoke checklist

Run this on a physical Android device for each candidate APK. CI success is not a substitute for these checks.

## Install and first start
- [ ] Confirm the APK ABI matches the device (ARM64 is the primary target for modern phones).
- [ ] Install cleanly and confirm the ShadowX icon/name are shown.
- [ ] Launch from the home screen; the native Rust launcher should appear, not the old Java placeholder.
- [ ] Rotate/reopen the app and verify the launcher process recovers without a blank screen.
- [ ] Open Diagnostics and export a report after any failed start.

## Launcher flows
- [ ] Complete first-run game setup and verify download/extraction progress reaches completion.
- [ ] Open the account panel; verify offline profile creation/selection.
- [ ] Complete Microsoft device-code sign-in on a test account and verify selected account persists after restart.
- [ ] Switch between saved profiles and verify the selected profile is used by Play.
- [ ] Open game/version/profile management and verify the selected install and game directory are shown correctly.
- [ ] Open Mods, resource packs, shader packs, skins/wardrobe and verify catalogs, import, enable/disable and persistence.
- [ ] Import a supported Pojav/Mojo JSON control layout; verify unsupported controls are reported and existing presets are not overwritten.
- [ ] Edit touch controls, save, restart and verify the layout persists.
- [ ] Change renderer, resolution/UI scale, orientation, memory/performance and audio settings; restart and verify persistence.

## Gameplay
- [ ] Press Play with a valid prepared install; verify loading reaches the title screen.
- [ ] Create/open a world and verify movement, touch controls, inventory, chat, pause and return-to-launcher.
- [ ] Test suspend/resume, app backgrounding, screen rotation and low-memory recovery.
- [ ] Test a multiplayer server, DNS/SRV resolution and account/session renewal.
- [ ] Verify logs and crash reports are available after a controlled failed launch.

## Release gates
- [ ] Android ARM64 CI APK installs and launches on a physical ARM64 device.
- [ ] No crash on first launch, Play, return-to-launcher or restart.
- [ ] Account and game setup flows pass with real network access.
- [ ] Desktop Windows, macOS and Linux packages start and can launch a supported Java instance.
- [ ] Release signing key is configured and verified separately from CI debug signing.

## Known platform boundary
Android is the native ShadowX/Starling game client and its native launcher/setup UI. It is not a general-purpose JVM/Pojav runtime for arbitrary vanilla Java Edition versions and mod-loader combinations. Do not mark that compatibility as complete unless a dedicated JVM runtime, game-version installation pipeline and end-to-end launch tests are implemented.
