# Security changelog

## 2026-12-08 — Split the tablet interface from the full app

- Type: Config
- Severity: Low
- What changed: The Android tablet host now renders only the baby-camera grid and focused detail. Its presentation modules no longer import the full app's screen or camera views, and its state no longer depends on the companion session. The full app keeps Home/Cameras/Baby/Controls and the explicit baby-mode unlock flow. The tablet app exposes no unlock, exit or page navigation.
- Why: A tablet-only surface keeps the dedicated display focused on monitoring. Removing the unlock control also removes the only in-app escape from that display.
- Affected files: `android/native/src/main.rs`, `android/native/src/bootstrap.rs`, `android/native/src/presentation/`, `src/presentation/cameras.rs`, `src/presentation/previews.rs`, `README.md`, `docs/features/tablet-app-split.md`, `docs/features/android-tablet.md`, `docs/features/visual-design.md`, `docs/features/rune-trial.md`, `plans/rune-trial.md`.
- Action required: Leaving the tablet app now requires Android system navigation or ADB; keep ADB available. This remains a dedicated display, not an authenticated kiosk or Android lock-task mode.
- Reference: `docs/features/tablet-app-split.md` and `docs/features/android-tablet.md`.

## 2026-12-08 — Apply the owner-approved dedicated tablet interface

- Type: Config
- Severity: Low
- What changed: Disabled the Android SystemUI package on the connected nursery tablet through root-capable ADB, with explicit owner approval. The system APK and app data remain installed. Notifications, Recents and the system bar are hidden device-wide; the setting persists across boots. Documented ADB restoration and retained the original package-state report locally.
- Why: Android 4.0 restores its ordinary hidden-navigation flag on touch. The dedicated profile gives Haven the full screen without consuming the first tap.
- Affected files: Device package-manager configuration, `docs/features/android-tablet.md`, `docs/features/rune-trial.md`, `plans/rune-trial.md`.
- Action required: Keep ADB available for restoration. Enable `com.android.systemui` and restart its service or reboot to restore normal Android navigation. This is a dedicated-display configuration, not an authenticated kiosk or Android lock-task mode.
- Reference: Explicit owner approval on 2026-12-08 and `docs/features/android-tablet.md`.

## 2026-12-08 — Unify the legacy tablet development package

- Type: Config
- Severity: Low
- What changed: Both Android build entry points now package the same API-15 host and staged native executables through Gradle, using its local debug signing key. The manifest keeps only Internet and boot-receiver permissions, disables backup, and omits the unused foreground service. Private camera provisioning remains separate from the APK. The connected installation was updated in place with its existing signing identity.
- Why: Prevent divergent tablet hosts and signing paths from replacing a working local setup with incompatible code or encouraging data-erasing reinstall workarounds.
- Affected files: `tools/android.py`, `android/app/build.gradle`, `android/app/src/main/AndroidManifest.xml`, `android/java/`, `android/gradle.properties`.
- Action required: Keep the matching debug signing key for local updates and keep camera configuration owner-only. Do not uninstall to bypass a signature mismatch. This remains a development APK.
- Reference: `docs/features/android-tablet.md`.

## 2026-12-08 — Keep installed application credentials in private user storage

- Type: Config
- Severity: Low
- What changed: The macOS installation task packages only executables, metadata and a license. Camera credentials are copied separately on first install into a mode-0700 Application Support directory and a mode-0600 file. Updates preserve existing configuration. The installer rejects public source permissions, unrelated app bundles and app/configuration symlinks, and retains the old app if both replacement and restoration fail.
- Why: Allow Finder launches with the bundled audio helper without including account or device credentials in the shared Applications bundle or depending on the checkout.
- Affected files: `Taskfile.yml`, `tools/install_macos.py`, `tools/test_install_macos.py`, `src/camera/infrastructure/config.rs`, `src/camera/infrastructure/lan_audio.rs`, `.gitignore`, `README.md`, `docs/features/macos-installation.md`, `docs/features/first-camera.md`.
- Action required: Run `task install`. Edit `~/Library/Application Support/Haven/camera.json` for installed-app configuration changes; `HAVEN_CAMERA_CONFIG` remains an explicit runtime override.
- Reference: `docs/features/macos-installation.md`.

## 2026-12-08 — Configure authenticated LAN microphone activation

- Type: Config
- Severity: Low
- What changed: Added optional owner-only LAN audio credentials and a compiled local helper for the paired camera. Configuration is bounded and restricted to a private IPv4 target with complete device credentials. Credentials reach the fixed helper executable through stdin, with no command-line exposure or raw provider errors in ordinary logs. The helper stops with the monitor and opens no public listener. Device credential recovery was performed locally only after the owner explicitly approved it; recovered signing/session material stays outside version control.
- Why: The camera enables WebRTC microphone packets only while an authenticated P2P preview is active. The helper supplies that preview without keeping the phone app open or weakening TLS/peer authentication.
- Affected files: `src/camera/infrastructure/config.rs`, `src/camera/infrastructure/lan_audio.rs`, `src/camera/monitor.rs`, `tools/camera-audio/`, `Cargo.toml`, `Cargo.lock`, `Taskfile.yml`, `.gitignore`, `docs/features/first-camera.md`, `docs/features/lan-audio-capture.md`, `docs/features/audio-session-log.md`.
- Action required: Keep the camera configuration and recovery artifacts private and owner-only. Configure the paired device's current LAN address and credentials, build the helper, and update the LAN address if DHCP changes it. Distribution still requires secure credential storage.
- Reference: `docs/features/first-camera.md` and the successful recovery and verification in `docs/features/audio-session-log.md`.

## 2026-12-07 — Connect the first native camera receiver

- Type: Dependency
- Severity: Low
- What changed: Interactive Haven launches now load the owner-only camera configuration, authenticate to Tuya and negotiate encrypted media through the native `libwebrtc` SDK. Added bounded frame/audio delivery, cancellation and explicit missing-audio status. The UI receives only the camera name, decoded media and redacted status; account credentials stay in Rust. Headless previews remain offline. No microphone capture, camera recording or camera-control commands were added.
- Why: Establish the first real camera while preserving credential boundaries and avoiding a false healthy-audio indication from synthetic concealment samples. Missing audio does not repeatedly terminate healthy video.
- Affected files: `Cargo.toml`, `Cargo.lock`, `src/camera/`, `src/camera_probe.rs`, `src/bootstrap.rs`, `src/presentation/`, `README.md`, `docs/features/first-camera.md`.
- Action required: Keep private configuration and diagnostic network logs ignored and owner-only. Review the current media verification limits before relying on the prototype. The native SDK's first build downloads its pinned bundle from LiveKit's official GitHub releases.
- Reference: `docs/features/first-camera.md` and the local ELRO reference's provider protocol.

## 2026-12-07 — Add an opt-in first-camera connection probe

- Type: Config
- Severity: Low
- What changed: Added an opt-in Tuya diagnostic with bounded, owner-only private configuration; reused the reference login encryption, TLS validation, redirect rejection, and Tuya broker restriction. Credentials and signaling responses are not printed. Added `/private/` to the ignore rules. The existing camera configuration was copied locally with mode 0600 into a mode-0700 directory.
- Why: Test the existing paired camera's authentication and signaling prerequisites without exposing credentials or representing successful authentication as live media. The normal UI remains disconnected and does not read the file.
- Affected files: `src/camera/`, `src/camera_probe.rs`, `Cargo.toml`, `Cargo.lock`, `.gitignore`, `Taskfile.yml`, `docs/features/first-camera.md`.
- Action required: Keep `private/camera.json` out of version control; close competing experimental viewers before probing. The development file stores a plaintext password and is not a distribution credential store.
- Reference: `docs/features/first-camera.md` and the local ELRO reference's authentication implementation.

## 2026-12-07 — Pin Rune before the macOS keyboard regression

- Type: Dependency
- Severity: Low
- What changed: Pinned Rune and all eight dependency patches to `e08594ce74a1e9100e5842ab44be0ec5794a76c3` and retained the resolved `Cargo.lock`. Selected the compatible Linux accessibility versions so the vendored AT-SPI patch is used.
- Why: The prior pin contains an upstream function-signature mismatch that prevents macOS compilation. This pin precedes the breaking change without adding a local framework fork or removing its dependency patches.
- Affected files: `Cargo.toml`, `Cargo.lock`, `README.md`, `docs/features/rune-trial.md`, `plans/rune-trial.md`.
- Action required: Retry `task run`; retain `Cargo.lock` in version control. No global cache edits or cleanup are needed.
- Reference: Rune commits `85e5c1830a65e26a2bfbad221d79fdc04558b6d2` (regression) and `e08594ce74a1e9100e5842ab44be0ec5794a76c3` (selected predecessor), verified against the cached source and Git history.

## 2026-12-07 — Align Rune patches with the pinned source

- Type: Dependency
- Severity: Low
- What changed: Pinned Rune and all eight patches to full commit `9983027377bb666599b34c803adefc6e968e6b9b`. Removed the `accesskit_unix` patch because that package is not vendored in this commit; its upstream registry dependency remains in use.
- Why: The patch list must match the pinned source so Cargo can resolve dependencies while retaining this revision's upstream fixes.
- Affected files: `Cargo.toml`, `README.md`, `docs/features/rune-trial.md`.
- Action required: Retry `task run`; no cache deletion is needed.
- Reference: The pinned Rune workspace manifest and its eight vendored package manifests.

## 2026-12-07 — Define the local Rune trial boundary

- Type: Config
- Severity: Low
- What changed: `.context/`, local Cargo cache and build outputs are ignored. The prototype uses synthetic frames and in-memory demo controls; it does not load reference-project credentials or send physical commands. The documented baby-mode lock guards accidental in-app navigation only and is not authentication or an OS kiosk restriction.
- Why: The reference material includes private integration data, and an app navigation lock must not be mistaken for a device security boundary.
- Affected files: `.gitignore`, `src/companion/domain/session.rs`, `src/presentation/`, `docs/features/rune-trial.md`.
- Action required: Keep private reference data out of version control. Use separate Android kiosk controls if preventing system navigation is required.
- Reference: `docs/features/rune-trial.md`.
