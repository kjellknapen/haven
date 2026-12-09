# Legacy Android nursery tablet

Haven has a dedicated host for the connected AN7HG3: Android 4.0.3/API 15, ARMv7, an 800×480 screen and about 354 MiB of system RAM. This host uses Rune's CPU renderer for the interface, Android MediaPlayer for video and AudioTrack for audio. It does not require Vulkan or AAudio. Other Android versions and architectures have not been validated.

## Build and install

From the repository root:

```sh
task android:build
task android:install
```

The build requires Rust with `armv7-unknown-linux-musleabihf`, an installed Android NDK, Android SDK platform/build tools 34, JDK 17, and Go 1.26.2 or newer. `ANDROID_HOME` or `ANDROID_SDK_ROOT` can select the SDK. `HAVEN_GO` selects a newer Go executable when the default is too old. The Gradle wrapper downloads its pinned distribution and Android build plugin on the first build.

`tools/android.py` builds release Rust and Go executables into `target/android/assets/`, including the camera helper's license, then packages them with Gradle. Both Task and `android/gradlew assembleDebug` compile the single Java host under `android/java/`. Gradle alone only repackages the staged native assets; run the root build after native changes. The manifest is `android/app/src/main/AndroidManifest.xml`. The output is `target/android/Haven.apk`, signed with Gradle's local Android debug key. This is a local development APK. Keep the same signing key for updates; a signature mismatch must be resolved without uninstalling and losing app data.

Installation selects the only connected ADB device, or `HAVEN_ANDROID_SERIAL` when supplied. It checks API 15 and ARMv7, updates the APK in place, provisions the first camera's LAN settings from the owner-only `private/camera.json`, and starts Haven. Provisioning requires root-capable ADB. Credentials remain in the app's mode-0700 files directory as a mode-0600 `camera.json`, separate from the APK. Backup is disabled. See [first-camera configuration](first-camera.md) for the source settings.

## Rendering and interaction

The tablet app opens on the baby-camera grid, muted. It has no home dashboard, page navigation or unlock control: it only shows the grid and a focused camera detail. Focusing Nursery enables audio when the stream and player is ready; returning to the grid, muting or pausing disables listening. Boot startup remains separate from Android's system navigation; this is not Android lock-task mode.

Baby mode uses an edge-to-edge two-by-two grid below a compact header. Video covers each camera tile with an aspect-preserving center crop; edges of the source image may be trimmed. Camera name, connection state and audio state remain overlaid on the image. Focusing a camera fills the app viewport. Nursery detail has a back-arrow control and a mic mute/unmute control; the tablet app has no unlock or exit control. The mute control changes listening/playback, not camera-side microphone capture. Demo-camera detail has only the back arrow.

The Android video surface sits below the UI window. The Rune bitmap leaves a video cutout and paints the labeled overlays and controls above it. The surface scales to cover that cutout in Baby mode, using the decoded video's dimensions. Outside Baby mode, video retains its aspect-fit placement. A connecting/offline player is parked at one pixel behind the UI until real video is ready, so placeholders and controls stay visible during connection.

The UI is event-driven. Before emitting a frame, the host settles Rune's transitions and layout measurements. It also invalidates external camera-status changes through that settle step. The previous two fixed animation ticks left old elements fading indefinitely until another event arrived. Navigation now shows its completed layout immediately, without continuous software animation on this device. Video plays through its own Android surface and does not trigger a full Rune bitmap render for every video frame. Each LAN connection gets 15 seconds to deliver its first video frame before the stale-video watchdog can restart it. A previous connection's old timestamp no longer aborts a new connection on the first one-second status tick. This grace period does not mark the source live: live status still requires recent received video. The CPU painter retains its framebuffer between events, preserving unchanged regions instead of treating a fresh empty buffer as the previous image.

Each delivered bitmap owns its pixels until the UI thread replaces and recycles it. BGRA bytes are read in bulk through a little-endian integer buffer. There is no shared mutable bitmap across the stream and UI threads, no arbitrary 60-FPS frame dropping, and no placeholder buttons with guessed hit regions. Transparent Android buttons use Rune's exact accessible labels and bounds. An unchanged button layout is retained rather than recreated on every render. Accessible Android buttons send one atomic tap to Rune, emitting one completed frame per click. Raw pointer-down updates tracking without painting; release emits the resulting frame. This avoids queueing an unchanged press frame ahead of the visible action.

Extracted executables are cached against the installed APK path, modification time and size. They are replaced atomically once after an APK update and reused on subsequent activity/process restarts. The first launch after an update still includes extraction. Failed extraction is not marked cached.

## Dedicated system-bar profile

The owner approved globally hiding Android's system bar on this nursery tablet. Its `com.android.systemui` package is disabled through the package manager; no system APK was removed or modified. This device-wide profile also removes Android's notification tray and Recents for other apps. It persists across boots and Haven updates. It is not authentication, Android lock-task mode or an additional session-domain rule. The tablet app exposes no in-app exit; restore the system interface through ADB to leave Haven.

This setup is separate from ordinary app installation. `task android:install` does not disable SystemUI on another device. For the approved root-capable API-15 tablet, the applied commands were:

```sh
adb root
adb shell pm disable com.android.systemui
adb shell am force-stop com.android.systemui
adb reboot
```

Restore the normal Android interface through ADB:

```sh
adb root
adb shell pm enable com.android.systemui
adb shell am startservice -n com.android.systemui/.SystemUIService
adb reboot
```

Keep ADB available to restore the normal interface. The original package state is saved locally in `target/tablet-systemui-before.txt`; the system APK remains installed. With SystemUI enabled, the host uses low-profile mode and clamps its viewport to Android's usable display height so bottom controls fit inside 800×444. With the dedicated profile, the host uses its full 800×480 window. This firmware continues reporting a 444-pixel usable display height even after the bar disappears, so the host checks the disabled SystemUI package state before applying that inset. The app avoids Android 4.0's temporary hide-navigation flag because touch restores it and consumes the first tap, as described in the [Android navigation-bar guidance](https://developer.android.com/training/system-ui/navigation).

## Verification

Checks on 2026-12-08:

- The full Rust/Go/Gradle pipeline built and updated the connected tablet without uninstalling or changing its signing identity.
- Nine native tests cover the session lock, bounded message transport, initial muted grid, completed focus/Back layouts, external camera-status rendering, and full pixel preservation across repeated frames and viewport resizes, full camera bounds, and the detail view's back/mute-only controls at landscape and portrait tablet sizes, and actual taps on those overlaid controls.
- Go helper tests cover the initial/reconnected startup grace period, live video and stalled/absent video, alongside the existing transport/configuration checks.
- An on-device Java self-check validates BGRA colors, metadata offsets, independent bitmap ownership, video cutouts that preserve overlay pixels, and normal/dedicated viewport heights.
- A device microbenchmark at 800×480 measured the old pixel loop at 49–51 ms and bulk conversion at 30–32 ms. These timings cover pixel conversion and bitmap construction, not whole-app frame rate.
- The previous installed app took about 10.3 seconds to show its first real screen on a process restart and repeatedly logged native-host `IllegalStateException` failures.
- Three unchanged-APK process restarts reached a visible screen in 6.17, 6.07 and 5.58 seconds with ADB screenshot polling included. Both extracted executable inodes stayed unchanged, confirming the cache was used. These are end-to-end checks with diagnostic overhead, not pure initialization timings.
- Device checks delivered single taps, verified focus and Android Back, then verified visible mute/unmute changes and the back arrow after reboot with the full-height dedicated profile. The app was left on the muted grid.
- The owner confirmed that opening/tapping feels faster and live video is visible on the repaired tablet. The host also logged camera decoder and focus-only audio playback startup. Audible sound was not independently confirmed in this repair; the hardware video overlay can appear black in screenshots.

The shared Rust suite passed 24 tests, and the tablet host suite passed 6 tests. CPU previews of the 800×480 grid and detail were inspected. A real reboot verified that the final app automatically returns to the muted grid, keeps the system bar hidden and fills all 800×480 pixels. Long-duration playback, recovery after network loss and TalkBack have not been revalidated in this repair.

Run the native checks with:

```sh
cargo test --manifest-path android/native/Cargo.toml --release
cargo fmt --manifest-path android/native/Cargo.toml -- --check
task camera:audio:test
```

The Java check can run on the connected tablet without AndroidX or a test-runner dependency:

```sh
mkdir -p target/android/host-checks/classes target/android/host-checks/dex
javac -source 8 -target 8 -bootclasspath "$ANDROID_HOME/platforms/android-34/android.jar" -d target/android/host-checks/classes android/java/be/kjellknapen/haven/*.java android/tests/be/kjellknapen/haven/*.java
"$ANDROID_HOME/build-tools/34.0.0/d8" --min-api 15 --lib "$ANDROID_HOME/platforms/android-34/android.jar" --output target/android/host-checks/dex target/android/host-checks/classes/be/kjellknapen/haven/*.class
jar cf target/android/host-checks/checks.jar -C target/android/host-checks/dex classes.dex
adb root
adb wait-for-device
adb push target/android/host-checks/checks.jar /data/local/tmp/haven-host-checks.jar
adb shell 'CLASSPATH=/data/local/tmp/haven-host-checks.jar app_process /system/bin be.kjellknapen.haven.HavenHostChecks'
```
