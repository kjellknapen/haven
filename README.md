# Haven

A home companion for phone and laptop, plus a dedicated Android tablet app. The full app starts at the home dashboard and can enter a locked baby-camera mode with an explicit exit. The tablet app only shows the baby-camera grid and focused detail, with no home dashboard or navigation.

This repository contains a **Rune evaluation prototype** styled from the Vale/Haven brand boards. One configured ELRO/Tuya camera supplies live video and audio in the Nursery slot. This camera needs an authenticated LAN companion session to enable its microphone; Haven starts that helper automatically when LAN audio credentials are configured. The official phone app can stay closed. The remaining camera tiles and home controls are demos. See the [first-camera integration](docs/features/first-camera.md) for private setup, diagnostics and verification limits. Home Assistant and Flipper are not connected.

## Run

With [Task](https://taskfile.dev/), Rust and Go 1.26.2 or newer installed:

```sh
task build
task run
```

On macOS, `task install` builds the release app and installs `/Applications/Haven.app`, including its audio helper. It copies the current camera configuration into your private `~/Library/Application Support/Haven/camera.json` on first install and preserves that installed configuration on updates. Finder launches use that file; development runs keep using the checkout's `private/camera.json`. The installer requires Python 3.11 or newer. See [macOS installation](docs/features/macos-installation.md).

`task` also builds the release desktop binary at `target/release/haven`. `task build` and `task run` build the compiled LAN helper at `target/haven-camera-audio` when needed. `HAVEN_GO` can select an existing newer Go executable if `go` on PATH is older; no Go runtime is required to run the compiled helper. Other commands are `task check`, `task test`, `task test:domain`, `task camera:audio:test`, `task preview` and `task preview:cpu`. The GPU preview task saves four scenes under `target/`; the CPU task also renders phone and portrait-tablet layouts without requiring a Metal device. These tasks use the toolchains' normal cache and network settings; the first build requires access to GitHub, crates.io and Go modules. For the legacy API-15 ARMv7 nursery tablet, `task android:build` builds the dedicated grid/detail app and `task android:install` updates the connected tablet and provisions its private LAN camera settings. See the [tablet guide](docs/features/android-tablet.md) for toolchains, measurements and limits.

With Rust installed and access to GitHub and crates.io:

```sh
cargo run
```

If LAN audio is configured, first build its helper with `task camera:audio:build`. The local helper is a macOS-verified prototype workaround and is not packaged for Android.

Rune is a pre-release dependency pinned to commit `e08594ce74a1e9100e5842ab44be0ec5794a76c3`, immediately before an upstream keyboard-dispatch regression that prevents macOS compilation. All eight dependency patches use the same commit and are selected in `Cargo.lock`. Keep the lockfile in version control. `accesskit_unix` uses crates.io because this revision does not vendor that package.

## Check

```sh
cargo fmt --check
cargo test --all-features
```

The framework-free domain checks also run without fetching dependencies:

```sh
mkdir -p target
rustc --edition 2024 -D warnings --test src/lib.rs -o target/haven-domain-tests
./target/haven-domain-tests
```

Rune provides headless preview scenes for visual evaluation once the UI builds:

```sh
cargo run -- --snap target/home.png
cargo run -- --scene baby --size 1280x800 --snap target/baby.png
cargo run -- --scene focus --size 1280x800 --snap target/focus.png
cargo run -- --scene unlock --size 1280x800 --snap target/unlock.png
```

The macOS development binary builds, formatting and compilation checks pass, and the domain/UI interaction and responsive-layout tests pass. CPU-rendered previews have been visually inspected, including the updated tablet grid and full-frame detail. The owner has seen real camera video in the native window. With its configured LAN helper, Haven's media probe decodes video and real audio while the official Tuya app is stopped. The legacy Android APK builds and runs on the connected tablet; the [tablet guide](docs/features/android-tablet.md) records the current device checks and remaining media/lifecycle limits. See the [Vale brand validation](docs/features/visual-design.md) and [first-camera verification](docs/features/first-camera.md) for the inspected states and remaining limits.

See the [documentation](docs/README.md) and [Rune trial plan](plans/rune-trial.md).
