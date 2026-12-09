# First ELRO camera connection

## Current behavior

Haven connects one configured ELRO/Tuya camera to the Nursery slot. The home wall, camera overview, baby grid and manual focus view share the same receiver and latest frame. Other camera tiles remain demos. Normal interactive launches connect automatically; the Cameras page has connect/disconnect and focused mute controls. Headless previews and automated UI tests do not read credentials or connect to a camera.

`LIVE` requires a decoded frame. Connecting and offline states keep the branded placeholder, and an interrupted stream clears its retained picture. The home connection count reflects the real receiver. Cry detection and automatic focus remain disconnected.

The native receiver uses `libwebrtc` 0.5.0 for WebRTC and decoding. Its low latency factory avoids the camera's problematic presentation timing. Decoded video is converted to BGRA and delivered through Rune's `NativeSurface`; this includes CPU copies and is not an end-to-end zero-copy pipeline. macOS imports the resulting CoreVideo buffer for display. Other platforms have not been validated.

Audio output is implemented through CPAL using decoded mono 8 kHz PCM and bounded buffering. The grid stays silent. Only the focused configured camera can play, provided audio packets are arriving, output is available, mute is off, and, in the full app, the unlock confirmation is closed. Returning home, leaving focus, muting, disconnecting or closing the app stops listening. Missing audio shows `NO CAMERA AUDIO` and does not interrupt healthy video. Output-device failures show `AUDIO UNAVAILABLE`.

Decoded silence alone is insufficient to claim camera audio: WebRTC can generate concealment samples without incoming packets. Listening therefore requires advancing inbound audio RTP statistics. This camera's firmware starts sending those packets when a separate authenticated P2P preview is active. When `lan_audio` is configured, Haven maintains that preview through `target/haven-camera-audio`, a compiled helper using pinned `tuya-lan` 0.1.0. The official phone app can stay closed. The original Rust WebRTC receiver still decodes and plays audio; the helper discards its own media and does not record it. Without LAN configuration this camera still needs the official app streaming to enable its microphone.

The helper starts with the camera monitor, retries a failed or silent LAN session, and closes when the monitor disconnects or drops. Credentials travel through a private stdin pipe, never command-line arguments. Closing that pipe requests graceful shutdown, with forced termination after three seconds if necessary. LAN failure does not restart healthy WebRTC video. The helper starts a standard LAN video preview as well as audio, so the workaround consumes an extra camera connection and extra LAN bandwidth. It has been verified only for this camera's protocol 3.4 on macOS.

The camera negotiates PCMU/8000 on `m=audio`. The provider's reference connector reserves data-channel media (`datachannel_enable: true`) for HEVC cameras; this camera advertises H.264, so Haven offers standard audio and video RTP tracks and sends `datachannel_enable: false`.

## Connection lifecycle

Rust reuses the ELRO reference's Tuya Smart EU Central login exchange and TLS MQTT signaling. The native peer receives temporary ICE credentials, the SDP answer and candidates directly, with no browser bridge or local web server. The integration requests the main stream; actual observed resolution is 640×360.

Negotiation has a 45-second media deadline after signaling starts. An initial connection interruption has a 20-second recovery window. Missing decoded video for eight seconds triggers reconnection. Failed attempts use bounded exponential delays from two to thirty seconds and authenticate again. Audio absence is reported separately so it does not cause a video restart loop.

Frame delivery is latest-wins, and the native decoded-video queue holds two frames. Audio buffering is bounded to avoid accumulating stale sound. Dropping the monitor cancels its worker, removes media sinks, closes the peer and sends the Tuya disconnect message. Shutdown can briefly wait for that cleanup. Restart or disconnect/reconnect to load changed account configuration.

```mermaid
flowchart LR
    Config[Private configuration] --> Tuya[Tuya login and MQTT signaling]
    Config --> Helper[Compiled LAN helper]
    Helper -->|Authenticated preview enables microphone| Camera
    Tuya --> Receiver[Native WebRTC receiver]
    Camera[ELRO camera] -->|Encrypted media| Receiver
    Receiver --> Video[Decoded BGRA frames]
    Video --> Rune[Rune camera tile]
    Receiver --> Audio[Decoded PCM and RTP health]
    Audio -->|Focused and unmuted| Output[Audio output]
```

Internet access to Tuya is required. The selected WebRTC media route has not been measured; it can use Tuya TURN relays. The LAN helper issues preview and stream-clarity commands, but does not update firmware, pairing or persistent device data points. No pan/tilt commands are sent. Haven does not record camera media or access the computer's microphone or camera. This remains a development prototype, not a validated sole monitoring system.

## Private configuration

Development executables default to `private/camera.json` under this checkout. Installed `.app` launches default to `~/Library/Application Support/Haven/camera.json`; `task install` copies the current configuration there on first installation and preserves it on updates. `HAVEN_CAMERA_CONFIG` selects another path in either mode. The file follows the ELRO reference's configuration format:

```json
{
  "host": "protect-eu.ismartlife.me",
  "email": "YOUR_TUYA_SMART_EMAIL",
  "password": "YOUR_TUYA_SMART_PASSWORD",
  "cameras": [
    { "id": "YOUR_PAIRED_CAMERA_ID", "name": "Nursery" }
  ]
}
```

This trial accepts exactly one camera and the existing EU Central host. Pair in Tuya Smart first. The existing authorized reference configuration was copied locally without displaying it or changing the reference. This ignored file is machine-local and is not distributed with the source.

For this camera's microphone workaround, add `lan_audio` to that camera object:

```json
{
  "id": "YOUR_PAIRED_CAMERA_ID",
  "name": "Nursery",
  "lan_audio": {
    "address": "192.168.0.136",
    "local_key": "YOUR_16_BYTE_LOCAL_KEY",
    "password": "YOUR_DEVICE_P2P_PASSWORD",
    "uid": "YOUR_TUYA_ACCOUNT_UID"
  }
}
```

The address must be a private IPv4 address without a port. Use the paired camera's current LAN address; update it if DHCP changes it. The local key must contain exactly 16 bytes. The device P2P password is different from the account password and comes from the authenticated mobile RTC configuration. These credentials were recovered locally with the owner's explicit approval and configured without printing their values. The phone and mobile signing credentials are not required for subsequent launches. See [credential recovery](lan-audio-capture.md) for the result and earlier unsuccessful attempts.

Keep the directory owner-only (`chmod 700 private`) and the file owner-only (`chmod 600 private/camera.json`). Unix builds reject group or other file permissions. Configuration reads are limited to 64 KiB; invalid JSON, missing credentials, invalid camera identity and unsupported hosts fail before networking. The file contains a plaintext account password and, when configured, device LAN credentials. Distribution needs secure credential storage.

TLS and peer authentication remain enabled. HTTP redirects and unexpected MQTT broker domains are rejected. Account passwords, cookies, device IDs and signaling credentials are not exposed through UI snapshots or ordinary diagnostic output. Keep private reference material, configuration and detailed network logs outside version control.

## Run and diagnose

Close other camera previews before testing; competing clients can displace an account's MQTT session or consume camera resources.

```sh
task run
```

This builds the LAN helper when needed. Its source is under `tools/camera-audio/`, with a pinned Go module and checksum file. Building it requires Go 1.26.2 or newer; `HAVEN_GO=/path/to/newer/go task camera:audio:build` selects an existing newer toolchain. The installed system `go` on this workstation is older; the initial helper build used the already-downloaded toolchain under the private reference material. The built helper needs no Go runtime. `task camera:audio:test` runs its validation test. Direct `cargo run` does not build the helper, so build it first when `lan_audio` is configured.

Check authentication, the acknowledged MQTT subscription and camera WebRTC configuration without receiving media:

```sh
task camera:probe
```

Check actual decoded media without the GPU or audible playback:

```sh
cargo run --no-default-features --features camera --bin haven-camera-probe -- --media
```

The media probe requires at least ten decoded video frames, decoded audio samples and incoming audio RTP packets. It remains muted, prints connection phases, decoded resolution and non-secret media statistics, and has a two-minute deadline. Authentication success is reported separately from successful media reception. Failure returns a nonzero exit status. Successful runs report the decoded frame and audio-sample counts; earlier failures timed out while video continued.

## Boundaries

`src/camera/infrastructure/config.rs` owns private-file loading. `tuya.rs` owns provider authentication and signaling. `receiver.rs` owns native media negotiation, recovery and track lifetime; `video.rs` and `audio.rs` adapt decoded buffers and audio output. `lan_audio.rs` owns the helper executable, stdin configuration, restart and shutdown. Installed apps use the helper in their bundle; development uses the compiled checkout helper. `tools/camera-audio/` owns the authenticated protocol 3.4 preview using `tuya-lan`. `monitor.rs` owns both workers, cancellation, status and bounded delivery without Rune dependencies. This remains infrastructure integration without new business-domain rules.

`src/presentation/camera_connection.rs` owns the Rune surface and listening policy; `bootstrap.rs` starts and polls it. The companion navigation domain stays framework-free. These are integration and presentation responsibilities without a new business-domain model.

The `camera` Cargo feature also supports the standalone probe. The `ui` feature includes camera support. The Taskfile checks and tests all features; `test:camera` tests without Rune and `test:domain` still compiles without dependencies. The native SDK build downloads its pinned WebRTC bundle from LiveKit's official GitHub releases on first build; crate versions are recorded in `Cargo.lock`.

## Verification and limits

On 2026-12-07:

- The owner verified the private configuration with the authentication probe.
- Native WebRTC decoded real 640×360 video. Repeated diagnostic sessions delivered hundreds of frames, including a run beyond 350 frames after fixing presentation timing and removing audio-triggered video restarts.
- The owner confirmed that real video stays live for at least 30 seconds in the updated Haven focus view. This verifies the immediate video-drop fix; it is not a long-running stability result.
- The owner confirmed camera sound in Tuya Smart. Independent audio through the ELRO reference and native Haven WebRTC path remains unresolved.
- Automated checks cover configuration, provider requests, native frame color conversion, PCM buffering, latest-frame delivery, fresh audio-packet requirements, audio focus/mute policy and existing navigation/layout rules.
- Final checks passed: `cargo fmt --check`, `cargo check --all-targets --all-features` and `cargo test --all-features` (20 passed, one explicit CPU-preview test ignored). The dependency-free domain suite also passed all three tests.
- After removing the stale data-channel diagnostics, four bounded media probes ran on 2026-12-07. The main-stream (`stream_type: 0`) and substream (`stream_type: 1`) H.264 offers each decoded 640×360 video (775 and 779 frames) but reported zero inbound audio packets, so both timed out. A `recvonly` audio transceiver was rejected by the camera; the production `sendrecv` offer was restored. A fourth probe captured the fresh negotiation: the answer contains only `m=audio` (PCMU/8000, `sendrecv`) and `m=video` (H.264, `sendonly`) in one BUNDLE, with no `m=application` or `a=aes-key`.
- On 2026-12-08, after the owner replaced an APKPure build of Tuya Smart with the Play Store build and restored the phone's network settings, two further media probes passed. They decoded 640×360 video (247 and 11 frames) and real mono audio from inbound RTP packets (356,400 and 106,320 samples), with the audio-packet counter advancing. These runs depended on the official app streaming the camera. Subsequent comparisons with the app closed produced video but zero audio packets, including after silent outbound audio and signaling-control experiments. These successes verify the receiver's decoding ability, not independent camera audio.

The advertised capability metadata lists mono 16 kHz PCM, while the camera's WebRTC answer selects PCMU at 8 kHz. That mismatch did not prevent audio once the camera delivered packets. A separate data-channel negotiation was rejected, and an explicit main-stream request produced no audio packets in those earlier sessions. Those unsuccessful experiments were removed again after a diagnostic left the production offer without a video track and with data-channel mode enabled. The production path keeps the reference's H.264 media negotiation and default native audio codecs. Tuya documents different phone P2P and WebRTC paths and format constraints in its [live preview documentation](https://developer.tuya.com/en/docs/iot-device-dev/tuyaos-package-ipc-device?id=Kcn1px33iptn2).

macOS linking emits debug-map warnings from the prebuilt WebRTC archive. The executable links and runs; native SDK debug-symbol quality is limited. Android packaging, JNI initialization, device audio/lifecycle behavior, multiple cameras, long-running stability and cry detection remain unverified.

Later on 2026-12-08, recovery of the device P2P password enabled the LAN preview with Tuya Smart stopped. A 35-second LAN run received 1,685 audio frames / 539,200 mono samples. Haven's integrated receiver then decoded 14 video frames and 62,880 mono audio samples with advancing inbound audio RTP packets. Its helper exited when the probe closed; no helper process remained. All 21 Rust tests passed (one existing CPU-preview test ignored), the Go helper validation test passed, and formatting and all-target compilation checks passed. The owner subsequently confirmed clear camera audio in the native Haven Nursery focus view with the phone app stopped. Automated computer-use could not attach to the unbundled development executable; audible verification came from the owner.

## Alternate media routes

The camera's capability metadata reports H.264 video (`codecType: 2`) and mono 16 kHz PCM audio, with no HEVC flag. The local reference connector enables its `fmp4Stream` SCTP data channel only for HEVC (`codecType: 4`), and the fresh cloud answer has no application section, so that route cannot be negotiated with this camera.

Public reverse-engineering of other Tuya baby cameras describes a separate `imm`/AES-KCP media plane that can carry H.264 video and 16 kHz mono audio on a LAN WebRTC session ([PROTOCOL.md](https://github.com/leonardpitzu/aventproxy/blob/main/PROTOCOL.md), [media decoding notes](https://github.com/eisbaw/babymonitor-client/blob/master/re/media_decode_spec.md)). It requires an authenticated LAN session, custom ICE checks and a patched KCP receiver with per-segment AES-CBC/HMAC-SHA1 decryption and its own media demux. LAN discovery found this camera with TCP 6668 open, but the cloud session never negotiated `imm`. That path is a separate, larger project with firmware-specific unknowns, not a signaling flag in this receiver.

The authenticated LAN preview now supplies the microphone activation required by the WebRTC route. Earlier failed credential and capture attempts are preserved below; they were superseded by the successful recovery and integrated helper described above.

A bounded spike on 2026-12-07 used the open-source `tuya-lan` client against this camera. The protocol 3.4 LAN handshake succeeded with the stored local key; a deliberately wrong key failed. The LAN `imm` offer was accepted and ICE reached the camera once the account user ID was included in the signaling header. The camera then ended every session before delivering media: the KCP login messages received no answers, so no video or audio frames were produced. The connector requires a device P2P password from Tuya's mobile RTC configuration for that login, and neither the web configuration used by Haven nor the capability data includes it. The account password is not that credential. A helper using the public Philips Avent app's Mobile SDK credentials could not authenticate this account (`USER_PASSWD_WRONG`), and the web portal has no equivalent field, so the password would have to come from a capture of the app that owns this account. The spike established the signaling path but did not demonstrate audio; it adds no production code to Haven. A local mitmproxy/Frida capture setup for retrieving the credential from the owning app is described in [LAN audio capture](lan-audio-capture.md). That capture was also blocked: the app pins both its API and P2P TLS hosts, and ZygiskFrida injects the gadget into this phone's pre-initialized process rather than the app process, so the unpinning hooks never applied. At that stage no device password had been obtained and the LAN route was unproven. The subsequent recovery and integrated helper described above supersede that result.

## Reference

The provider formats come from `.context/elro/src-tauri/src/tuya.rs`; its browser receiver is in `.context/elro/src/camera.ts`. The reference documents historical single-camera macOS video and owner-confirmed sound, but that does not prove a later camera session has audio. Current receiver results are recorded independently above.
