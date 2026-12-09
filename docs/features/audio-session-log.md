# Camera audio investigation log (2026-12-07 / 2026-12-08)

Chronological record of every attempt made in this session to obtain camera audio. Evidence logs stay under `target/` and are not version controlled. No credentials are included here.

## Current conclusion

**Audio now works in native Haven with the official phone app stopped, and the owner confirmed clear sound.** This camera needs an authenticated P2P preview to activate its microphone. Its missing device P2P password was recovered with the owner's explicit approval, and Haven now maintains the preview through a compiled LAN helper when `lan_audio` is configured. The existing Rust receiver decodes the resulting WebRTC audio. The helper is a macOS-verified workaround that consumes an additional LAN preview connection; Android packaging and long-running stability remain unverified. Section 12 records the successful recovery, integration and verification. Earlier sections preserve the unsuccessful attempts.

## 1. Restoring the clean negotiation

The source had been left in an experimental state from an earlier session:

- the video transceiver was removed from the offer,
- `datachannel_enable` was `true` (HEVC-only mode on an H.264 camera),
- a diagnostic `fmp4Stream` data channel, SDP dumps and PCM/inbound-RTP debug logging were present.

The clean H.264/RTP path was restored (`audio sendrecv` + `video recvonly`, `datachannel_enable: false`) and verified with:

```sh
cargo fmt --check
cargo check --all-targets --all-features
cargo test --all-features
```

All 20 tests passed. The production source matches the pre-experiment baseline exactly.

## 2. WebRTC probes (phone app closed)

| Probe | Result |
|---|---|
| Main stream (`stream_type: 0`) | 640×360 video, 775 frames, **0 audio RTP packets** |
| Substream (`stream_type: 1`) | 640×360 video, 779 frames, **0 audio RTP packets** |
| Audio `recvonly` offer | Camera answer rejected |
| Fresh SDP capture | Answer contains only `m=audio` (PCMU/8000, `sendrecv`) and `m=video` (H.264, `sendonly`), no `imm`/`a=aes-key` |

Logs: `target/audio-verification-main.log`, `target/audio-verification-substream.log`, `target/audio-verification-recvonly.log`, `target/negotiation-offer.sdp`, `target/negotiation-answer.sdp`.

## 3. LAN / `imm` route spike

An open-source `tuya-lan` client was used against the camera over TCP 6668.

- Protocol 3.4 LAN handshake **succeeded** with the stored local key; a deliberately wrong key failed.
- The LAN `imm` offer (`m=application 9 imm 6001`) was accepted and ICE reached the camera once the account user ID was included in the signaling header.
- The KCP media login never received answers (`StartupAnswered: 0`); the camera ended each session before delivering media.
- The missing credential is the device **P2P password** from Tuya's mobile RTC configuration.

Log: `target/audio-investigation/baseline.log`, spike binary and source under `private/tools/capture/spike/`.

## 4. P2P password hunt

| Attempt | Result |
|---|---|
| Values in local capability data (`auth`, `p2pConfig.auth`, id, localKey, account password) | All rejected by the KCP login |
| Base64-decoded variants of the two `auth` values | Rejected |
| Helper using the public Philips Avent app's Mobile SDK credentials | `USER_PASSWD_WRONG` — account is in the ELRO namespace, not Avent |
| Web portal endpoints (`/api/jarvis/config`, `configV4`, `/api/device/localkey`) | No password field anywhere |

The password can only come from the app that owns this camera's account.

## 5. mitmproxy / Frida capture attempt

- mitmproxy 12 + Frida tools installed under `private/tools/venv*`; HTTP Toolkit unpinning scripts downloaded and configured with the mitmproxy CA and proxy address.
- The CA was pushed into the phone's system trust store as a Magisk module; the system proxy and iptables `DNAT`/`REJECT` rules were set (including a reverse proxy on the API host and QUIC blocking).
- The app ignored the system proxy for Tuya API traffic, and its TLS to `a1.tuyaeu.com` and `h2-eu.iot-dns.com` never produced readable requests — the app pins both hosts.
- Frida 17 and 16 attach killed the app (anti-debug). ZygiskFrida installed and enabled, but the gadget only injected into the phone's pre-initialized process, never the actual app process.
- The official Play Store build later showed the same code path works when the app is functional; the earlier APKPure build failed with error `50516` (certificate pinning failure).

## 6. Phone cleanup and the "no internet" fix

After the capture attempt, all proxy rules, the trusted CA module, and ZygiskFrida were removed and the phone was rebooted.

The "no internet connection" indicator that remained was caused by leftover `global_http_proxy_host` and `global_http_proxy_port` settings pointing at the dead Mac proxy. Deleting only `http_proxy` was not enough; removing the four keys below and rebooting fixed it:

```sh
settings delete global global_http_proxy_host
settings delete global global_http_proxy_port
settings delete global global_http_proxy_exclusion_list
settings delete global global_proxy_pac_url
```

## 7. Audio correlation with the mobile app

| Condition | Probe result |
|---|---|
| Tuya Smart app streaming camera with sound | **Passed** — inbound audio RTP packets and decoded samples |
| App closed | Failed — video only, zero audio RTP packets |
| App closed + silent outbound audio track | Failed |
| App closed + `speaker` signaling command | Failed |
| App closed + both combined | Failed (one earlier pass was contaminated by the app still streaming) |

The decisive observation came from the raw WebRTC stats: with the app closed there is no inbound audio RTP stat at all, while the receiver still counts hundreds of thousands of "samples" — WebRTC concealment, not camera sound. With the app streaming, a real audio RTP stream appears within seconds.

Log: `target/audio-with-app.log`, `target/audio-after-app.log`, `target/audio-sender-only.log`, `target/audio-speaker-only2.log`, `target/audio-both-final.log`.

## 8. Code experiments and their removal

Two experiments were tried against the clean baseline, and **both were reverted** after they failed:

- a silent 48 kHz outbound audio track attached to the `sendrecv` audio transceiver,
- a `speaker` signaling message (`{"mode":"webrtc","cmdValue":1}`) sent over the existing MQTT connection when the peer connected.

Temporary debug logging of the monitor's audio counters and raw inbound RTP stats was also added and removed. The source is verified identical to the baseline and all checks pass again.

## 9. Remaining unknowns

- What exactly the Tuya mobile app sends or negotiates that turns the camera's microphone stream on for other peers. Candidates not yet captured: an MQTT message on session setup, an SDP attribute in the app's own offer, or a provider-side flag keyed to the app's session.
- Whether replicating that behavior is possible with the web-portal credentials Haven already has, or whether it requires the mobile app's signing keys.

## 10. Continuation: verified control messages (2026-12-08)

The authenticated connection probe passed. The paired camera remained reachable over TCP 6668. No Android device appeared in `adb devices`, so the working phone app could not be inspected or used for a new controlled app-open/app-closed comparison during this continuation.

The initial restricted native probes stalled during setup and were stopped. A probe with native audio access established live 640×360 video. The following bounded tests then ran sequentially, avoiding competing Haven signaling sessions:

| Probe | Result |
|---|---|
| Original receiver, 120-second deadline | 778 reported video frames; zero inbound audio packets; timed out |
| Protocol `312` speaker on, then off | 438 reported video frames; zero inbound audio packets; no control acknowledgment observed |
| Protocol `312` mic on, then off, with transaction IDs | 441 reported video frames; zero inbound audio packets; no control acknowledgment observed |
| Prefer PCMA on the audio transceiver | The camera still answered PCMU/8000; 433 reported video frames; zero inbound audio packets |
| Match the current web client's control envelope: millisecond timestamps, transaction IDs, empty subdevice ID and sequence fields | Speaker on/off and mic on/off all received `resCode: 0`; 425 reported video frames; zero inbound audio packets |
| The same envelope plus an actual generated 8 kHz silent outbound audio track | Both controls acknowledged; outgoing audio advanced to at least 2,825 RTP packets; 423 reported video frames; zero inbound audio packets |

Frame and packet counts are the last printed observations, not exact totals at shutdown. The experimental probes used 70-second deadlines. Playback stayed muted. The outbound track contained generated zeros; the Mac's microphone was not captured. The controls were toggled off before the test sessions ended.

The distinction between the first control tests and the acknowledged tests matters: Haven's shared publisher normally emits protocol `302`, whereas the upstream implementation uses protocol `312` for `speaker`. Merely changing the protocol and adding a transaction ID produced no acknowledgment in these probes. Matching the current web client's additional envelope fields and timestamp format produced success replies. These changes were tested together, so this does not isolate which field the camera required. A successful control reply still did not start microphone RTP.

Protocol evidence: [go2rtc Tuya signaling implementation](https://github.com/AlexxIT/go2rtc/blob/master/pkg/tuya/mqtt.go) and Tuya's public web client bundle loaded by its [EU portal](https://protect-eu.ismartlife.me), build `20261103-101724948-571d6425d8`, `playback-ee589419b84122a561b4.js`. The bundle defines `mic` in its control enum; the experiment tested whether this camera accepts it. Its normal H.264 transceiver setup is the same audio `sendrecv` / video `recvonly` layout used by Haven. Its enum maps `p2pType: 4` to the V3 client and `8` to V4, so this camera's value of 4 is not evidence that Haven should switch to the newer V4 signaling format.

A read-only `configV4` request using the older cached cookie file returned HTTP 501 and supplied no configuration. This response does not establish anything about the presence of a P2P password. No password was obtained.

Logs: `target/audio-continuation-native.log`, `target/audio-continuation-speaker312.log`, `target/audio-continuation-mic312.log`, `target/audio-continuation-pcma.log`, `target/audio-continuation-web-envelope.log`, `target/audio-continuation-combined312.log`. The earlier restricted probe log is `target/audio-continuation-baseline.log`. Transient source snapshots are under `target/audio-continuation-state/`.

All experiments were removed. The receiver, provider connector and probe source were compared byte-for-byte with their continuation-start copies. `cargo fmt --check`, `cargo check --all-targets --all-features` and `cargo test --all-features` passed: 20 tests passed, with the existing CPU-preview test ignored. No dependency, firmware, pairing, credential or phone-configuration changes were made. The README, first-camera documentation and LAN capture notes were corrected to remove the unsupported claim that independent audio was solved.

The next useful step requires the working Android phone over USB: inspect app logs and session setup read-only, then compare the app's microphone-start operation with Haven's now-acknowledged controls. Recovering the device P2P credential remains an alternative. Repeating the previous proxy/Frida setup without new evidence is not justified by these results.

## 11. Phone reconnection check (2026-12-08)

After the owner reported reconnecting the phone, `adb devices -l` still listed no devices, including outside the sandbox. macOS's USB registry and `system_profiler SPUSBHostDataType` showed only the built-in USB controllers, with no attached phone. Refreshing offline ADB transports and restarting the local ADB server did not change detection. App logs and session data could not be inspected. No phone or camera settings were changed; the physical USB data connection must be restored before this investigation can continue on the phone.

## 12. Successful credential recovery and native audio (2026-12-08)

The next reconnection succeeded. ADB saw the OnePlus 3T running Android 9, with root access and the Play Store Tuya Smart 7.13.6 installed. Scoped app logcat showed the camera opening a 16 kHz audio output, but contained no RTC password. The app's LAN relay log was empty. Camera-panel accessibility dumps returned a null root node. The installed base and ARM64 APKs were copied into the private workspace for offline inspection. No proxy, certificate-store changes, Frida attachment or phone software installation was used.

A read of the running app's library header succeeded without attaching a debugger. Automatic approval review then rejected the proposed extraction of its signing configuration as sensitive credential recovery beyond the authorization given so far. The owner explicitly approved recovery of the app signing configuration and camera P2P credential for this audio investigation before that work continued.

Read-only inspection of the small native authentication configuration recovered its signing configuration. A first read was rejected by the script's mapping-boundary assertion; combining adjacent readable mappings fixed that local check. The installed APK's DEX constants matched the running configuration's app secret. No credential values were printed; recovered values and API requests/responses were saved owner-only under ignored `private/phone-audio/`.

The first mobile API request failed with `SING_VALIDATE_FALED`; requests with incorrect channel-key/tenant construction failed with `ILLEGAL_CLIENT_ID`. Inspection of the installed native channel-key routine established its input/key ordering. With the matching app constants and channel-key construction, the time request, RSA-token request, existing-account password login and `smartlife.m.rtc.config.get` all succeeded. No MFA message or new account was needed. The RTC response contained the missing device `password`, saved owner-only in `private/p2p-password.txt`. This replaces the earlier assumption that proxy capture was the only practical way to obtain it.

An initial LAN probe delivered video and audio, but the phone app had restarted, so it was not treated as an independent result. The app was then force-stopped under Android user 0 and verified stopped with no running app process. The repeated 35-second LAN probe delivered 366 video frames, 1,685 audio frames and 539,200 mono samples, with zero media-decryption or malformed-packet errors. While that LAN preview ran, the original Haven receiver independently passed its media check: 25 video frames and 61,840 decoded audio samples with inbound RTP packets. This showed that a local P2P session can replace the phone app's microphone activation.

The production workaround adds `tools/camera-audio/`, a small compiled Go helper using pinned `tuya-lan` 0.1.0, and a Rust process-lifetime adapter. Optional `cameras[0].lan_audio` configuration supplies the private IPv4 address, local key, device P2P password and account UID. The existing owner-only configuration was updated locally. The helper receives those values through stdin, maintains an authenticated protocol 3.4 preview, discards its media, watches for absent audio and exits on stdin closure. Rust restarts a failed helper independently of healthy WebRTC video and bounds shutdown. The existing WebRTC negotiation, decoder, CPAL buffer and focus/mute policy are retained.

The integrated probe, with the phone app stopped and without manually starting another receiver, decoded 14 video frames and 62,880 mono audio samples; inbound audio packets were already advancing before the first video frame. No helper process remained after the probe dropped its monitor. The native Haven focus view was then launched, and the owner confirmed: **camera audio is clear**. Its process subsequently exited successfully.

Verification: Rust formatting, all-target/all-feature compilation and the development UI build passed; all 21 Rust tests passed with the existing CPU-preview test ignored. The Go helper configuration-validation test passed. The normal Task helper build was checked both with the newer private Go toolchain and as an up-to-date cached build using the default command. The new helper needs Go 1.26.2+ to build, but no Go runtime to run. The older system Go was not replaced. No firmware, pairing, pan/tilt or persistent device data-point changes were made.

Evidence: `target/audio-phone-open.log`, `target/audio-phone-lan-password.log`, `target/audio-phone-lan-independent.log`, `target/audio-phone-lan-assisted-webrtc.log`, `target/audio-integrated-phone-closed.log`, `target/audio-integrated-tests.log`, `target/audio-integrated-build.log`, `target/audio-integrated-ui-build.log`, and `target/haven-audio-live.log`. Sensitive recovery material remains in `private/phone-audio/`, excluded from source control. The helper consumes another camera connection and a LAN video stream; long-running stability, forced helper-restart recovery, multiple cameras and Android packaging were not tested.
