# macOS installation

Run `task install` from the checkout. The task builds the release executable and the compiled LAN audio helper, creates a locally signed `target/Haven.app`, and installs it at `/Applications/Haven.app`. Open Haven from Applications afterward. This is a local development installation, not a notarized distribution package.

Building requires Rust, Go 1.26.2 or newer, Task, Python 3.11 or newer, and Apple's command-line tools. `HAVEN_GO=/path/to/newer/go task install` selects a newer existing Go toolchain when the system Go is older. Existing compiled helper artifacts are reused when current. Installing requires write access to `/Applications` and the current user's Application Support directory.

The app bundle contains the release executable, the audio helper, the `Haven.icns` app icon, bundle metadata and the helper's third-party license. Fonts are already embedded in the Rust executable. No camera credentials, account/session captures or private reference files are packaged. The bundled audio helper is located beside the main executable, so the installed app can run without the checkout. The icon is part of the bundle metadata (`CFBundleIconFile`), so Finder and Dock show the Haven mark when the app is opened from Applications; running the bare development executable does not.

## Camera configuration

On first installation, the installer copies `private/camera.json`, if present, to `~/Library/Application Support/Haven/camera.json`. If `HAVEN_CAMERA_CONFIG` is set for the installer, that file is the copy source instead. The source must be owner-only and at most 64 KiB. The user directory is mode 0700 and the installed file is created as mode 0600. A missing source leaves the app's camera unconfigured.

Subsequent installations preserve the installed configuration. Editing the checkout's configuration does not update the installed copy. Edit the Application Support file to change credentials or the camera's LAN address. The [first-camera guide](first-camera.md) describes its fields.

Installed `.app` launches default to the Application Support file. Direct development executables continue to default to the checkout's `private/camera.json`. `HAVEN_CAMERA_CONFIG` remains an explicit runtime override when it is present in the launched process's environment.

## Updates and checks

The installer refuses to replace an unrelated app named Haven or an app/configuration symlink. It stages a replacement before moving the old bundle aside and restores the old app if activation fails. If restoration itself fails, the previous bundle is retained under the `.haven-install-` directory in Applications for recovery.

`python3 -m unittest discover -s tools -p 'test_install_macos.py'` checks package contents including the icon and its `CFBundleIconFile` entry, credential permissions, preservation of existing configuration, refusal to replace unrelated apps, and retention of the old app after a failed update. Rust tests check bundled versus development configuration and helper paths. Signing and real launch are checked separately against the generated app.

Related paths: `Taskfile.yml`, `tools/install_macos.py`, `tools/test_install_macos.py`, `src/camera/infrastructure/config.rs`, and `src/camera/infrastructure/lan_audio.rs`.

On 2026-12-08, `task install` installed `/Applications/Haven.app`; signature verification and plist validation passed, and the app launched from that installed bundle. The installer suite passed four tests and the Rust suite passed 23 tests with one rendering test intentionally ignored. Installed configuration permissions were checked as 0600 under a 0700 directory. Playback from the installed bundle has not yet been separately confirmed; the earlier audible-camera confirmation used the development app.
