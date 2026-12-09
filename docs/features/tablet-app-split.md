# Full app and tablet app

Haven has two user interfaces built from one repository.

## Hosts

- `haven` is the full app for phone, laptop and macOS. It includes the home dashboard, `Home`, `Cameras`, `Baby` and `Controls` navigation, the demo home controls, a six-camera wall and baby mode with an explicit unlock flow.
- `haven-tablet` is the legacy Android API-15 host. It renders only the baby-camera grid and the focused camera detail. It has no home dashboard, page navigation, unlock control or exit control.

Both hosts still use the same camera credentials and media integration. The desktop host runs the native WebRTC receiver and LAN audio helper; the tablet host runs the LAN helper in tablet mode.

## Presentation boundaries

- `src/presentation/screen.rs` and `src/presentation/cameras.rs` belong to the full app. Their baby view uses the source boards' composition: a local clock, centered `MONITORING` status, a two-by-two grid, and a detail layout with a cry-status panel, three camera thumbnails and a camera action row. Phone and portrait detail stack these sections and scroll locally.
- `android/native/src/presentation/screen.rs`, `cameras.rs` and `state.rs` belong to the tablet app. They keep the compact edge-to-edge grid and viewport-filling detail, with only a back arrow and the Nursery mute control.
- `src/presentation/components.rs` and `palette.rs` are shared by path on the tablet. Unused full-app helpers are allowed there with a module-level lint allowance.
- `android/native/src/presentation/camera_connection.rs` remains tablet-specific because the Android host draws video on a native surface rather than through Rune.

The tablet `State` only carries the connection, the focused index and the camera list. It does not depend on the companion session or the page enum.

## Behavior

- The full app keeps the navigation lock: once baby mode is locked, ordinary navigation cannot leave the Baby page. Only the explicit confirmed exit clears the lock.
- The tablet app starts on the grid, keeps the same focused-audio rule, and uses Android Back to leave camera focus. Back on the grid does nothing because the tablet app has no unlock flow.
- The tablet app carries no `ALL QUIET`, cry-level, temperature/humidity or talk/lullaby/night-light/snapshot behavior. The full app identifies unavailable cry detection in its status panel and renders talk, lullaby, night light and snapshot as disabled controls. It does not show invented alerts or measurements.

## Verification

- `cargo test --all-features` covers the full app, including lock/confirmation behavior and the board-family layout checks.
- `cargo test --manifest-path android/native/Cargo.toml --release` covers the tablet host, including the muted grid, focused detail, its two controls and pixel-preserving rendering.
- `task preview:cpu` writes the full app's scenes, including phone, portrait and small landscape layouts. The `tablet-grid.png` and `tablet-detail.png` filenames describe full-app viewport sizes, not the dedicated tablet host. The tablet host has no preview renderer; its layout is covered by the device and host tests.
