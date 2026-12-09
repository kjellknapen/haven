# Rune evaluation prototype

## Product direction

Haven opens as a home companion. Baby monitoring is a dedicated mode inside the home app, with an explicit navigation lock for an Android tablet. The source designs are the phone home, laptop home, tablet baby-camera grid and tablet crying-focus images in `.context/`.

The prototype implements the Rose home dashboard, Home/Cameras/Baby/Controls navigation, sample light switches and scenes, six camera slots including one configured live receiver, a dark four-camera baby view, full-frame manual focus with back and mute controls, and confirmed exit from locked baby mode. A separate Android tablet host renders only the baby-camera grid and its focused detail, with no page navigation or exit control. See [visual design](visual-design.md) for the Vale brand validation, source boards and bundled fonts.

Home controls remain demos. The garage reports unknown position and has no transmit action. The thermostat is a sample reading. Home Assistant is disconnected. Interactive launches now read the private camera configuration and start the [first-camera receiver](first-camera.md). The authentication-only probe remains separate; it does not prove media reception.

## Navigation lock

`companion/domain/session.rs` owns the navigation invariant: once baby mode is locked, ordinary navigation cannot leave the Baby page. Only the explicit confirmed-exit operation clears the lock and returns Home. Cancelling the confirmation keeps the lock.

The presentation hides normal navigation while locked. In the full app, Escape, including Android Back when routed through Rune, first leaves camera focus, then requests unlock; it does not confirm an unlock. Escape cancels a visible unlock confirmation. The tablet host has no unlock flow, so Escape only leaves camera focus there.

This is an accidental-navigation guard. It does not authenticate a parent, prevent Android Home or task switching, survive process termination, or configure Android screen pinning/device-owner lock task mode. App state resets to Home on restart. OS kiosk behavior requires separate implementation and device validation.

## Rust boundaries

The framework-free `companion` context models the session navigation rule. The domain owns no Rune handles, file access, protocols, process execution or clock. Presentation modules own rendering, sample data and local demo state. `bootstrap.rs` composes the Rune application, bundled fonts and headless scenes.

The `camera` module owns private configuration, Tuya authentication/signaling, native WebRTC and media decoding, recovery and worker lifetime. It delivers typed decoded buffers and status without Rune dependencies. Presentation adapts those buffers into Rune and applies focused audio policy. The session domain remains unchanged and owns no external effects. This first connection is infrastructure and UI integration without a new business-domain model.

## Native media trial

The [first-camera integration](first-camera.md) now uses LiveKit's native `libwebrtc` bindings to decode the configured camera. The Nursery slot can display real 640×360 video in the home wall, overview, baby grid and focused view. Other slots remain branded disconnected demos. Snapshot scenes stay offline and deterministic.

The camera's initial connection interruption has a recovery window. Native low latency playout avoids a video presentation stall. Missing audio is reported independently and keeps healthy video running. With the optional authenticated LAN helper configured, the native receiver now receives audio with Tuya Smart stopped, and the owner confirmed clear sound in Haven's focused Nursery view. The helper and its required private device credentials are documented in the first-camera integration. Focus and mute policy remain in Rust presentation.

Rune's native surfaces supply a rendering destination; they do not implement WebRTC. The receiver currently copies decoded pixels into BGRA buffers and then Rune's surface. This is not a measured zero-copy or multi-camera performance result. See the integration document for protocol, resource lifetime, security and verification details.

Cry detection, automatic focus, cooldowns, simultaneous-cry handling and the two-minute quiet return remain disconnected.

## Android target

The selected tablet platform is Android. The Rust library includes a conditional `rune::android_main!` entry point and `cdylib` output. The view applies safe-area insets, exposes focusable labeled controls, and uses touch targets of at least 48 points for ordinary buttons.

The legacy API-15 ARMv7 tablet now has an APK build and Java host. `task android:build` builds release Rust/Go assets and packages them with Gradle; `task android:install` updates the connected tablet and provisions its private LAN configuration. The tablet host shares the desktop presentation and session domain, uses CPU rendering with immediate layout transitions, and delegates media to legacy Android APIs. See the [tablet guide](android-tablet.md) for build inputs, measurements and verification limits. It does not use Rune's modern Kotlin/GPU host.

On 2026-12-08, the connected AN7HG3 tablet reported Android 4.0.3 (API 15), ARMv7, an 800×480 display, about 354 MiB of system RAM and Linux 3.0.8. ADB can restart as root. A statically linked Rust executable successfully exercised allocation, threads and monotonic timing. An ARM build of the existing Go LAN camera stack also ran and received 153 video packets and 238,720 audio samples directly from the camera over Wi-Fi in a 15-second probe. The temporary device credential file was removed afterward. Rust execution itself is viable; the later legacy host now supplies display and media adapters, with the remaining verification limits recorded in the tablet guide.

This tablet predates the current GPU and audio backends: Rune enables Vulkan on non-Apple/non-Windows native targets, and CPAL's Android backend uses AAudio. Android documents [Vulkan device support from Android 7](https://developer.android.com/ndk/guides/graphics/getting-started), [AAudio from Android 8](https://developer.android.com/ndk/guides/audio/aaudio/aaudio), and [lock task mode from Android 5](https://developer.android.com/work/dpc/dedicated-devices/lock-task-mode). Root access does not add those APIs. A legacy host must use software rendering and older platform media/lifecycle APIs, and its system-navigation behavior must be described separately from Haven's in-app lock.

The requested dedicated profile and remaining deployment checks are tracked in the [nursery-tablet plan](../../plans/rune-trial.md#dedicated-nursery-tablet). The owner selected audio only in focus; the boot grid should remain muted.

## Verification

The root `Taskfile.yml` provides the development commands. `task` or `task build` builds the release desktop binary, `task run` launches a development build, `task check` checks formatting and all compilation targets and features, `task test` runs the suite with all features including the camera diagnostic, `task test:domain` runs the framework-free tests without downloading dependencies, and `task preview` renders the four documented GPU scenes. `task preview:cpu` renders six brand previews without a GPU, including phone and portrait-tablet layouts. `task camera:probe` runs the opt-in connection diagnostic, and `task test:camera` tests it without the UI. Android packaging and device checks use the separate tablet commands documented above.

## Dependency pin

Rune and all eight patches use commit `e08594ce74a1e9100e5842ab44be0ec5794a76c3`. The later `85e5c183` commit changed the macOS `fn_key` and `media_keys` methods to require an event loop, but left two calls in the hide-window lifecycle without that argument. This caused the subsequent `9983027` pin to fail macOS compilation. Haven does not use the immediate keyboard-dispatch feature introduced by that change, so the trial uses its immediate predecessor instead of maintaining a Rune fork.

`Cargo.lock` records the resolved graph. The Linux accessibility dependency is locked to the compatible upstream pair (`accesskit_unix` 0.24.1 and the patched `accesskit_atspi_common` 0.21.1) so the vendored patch is used. All eight patch entries were checked against this revision's package manifests and lockfile; there are no unused patches.

## Verification results

Initial UI checks on 2026-12-07 used cached dependencies in offline mode:

- `task check`: Rust formatting and compilation of all macOS targets.
- `task test`: domain rules, lock/confirmation interaction and Back/Escape handling pass, along with resolved-font and responsive-layout checks. The CPU rendering test runs separately through `task preview:cpu`.
- Domain test compilation with warnings denied.
- Built the macOS development executable and attempted `task preview`. The renderer stops because the restricted execution environment exposes no Metal device; this is separate from compilation and dependency resolution.
- Resolved and retained `Cargo.lock`, with all eight patches selected at the same Rune commit.
- The visual-design pass rendered and inspected six CPU previews; the scoped results and remaining native checks are recorded in [visual design](visual-design.md).

The later camera pass ran with network access and reached real decoded video in the native window. On 2026-12-08, the owner also confirmed clear native Haven audio with the phone app stopped, using the configured LAN helper. Current camera checks and hardware results are recorded in [first-camera verification](first-camera.md).

Pending:

- Render and inspect the native GPU versions of the home, baby, focus and unlock scenes.
- Verify a visible native window on macOS and the release build.
- Complete TalkBack, safe-area, rotation, physical reboot and sustained media/recovery validation on Android; the legacy APK build and basic focus/Back checks are covered by the tablet guide.
- Validate sustained camera playback and recovery, then repeat video and audible-sound checks on the target Android devices before adopting Rune for the rest of Haven.

## Sources

- [Rune setup and dependency patches](https://github.com/anomalyco/rune/blob/dev/crates/rune/README.md).
- [Rune native-surface example](https://github.com/anomalyco/rune/blob/dev/examples/video-tiles/src/main.rs).
- Local `.context/elro/docs/features/app.md` and `.context/smart-home/docs/features/dashboard.md` describe reference integration behavior and its known limits. The referenced Flipper sibling script is not included in this repository.
