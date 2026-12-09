# Capturing the Tuya device P2P password

This records the one-time local recovery of the device-specific P2P password needed for `imm`/KCP media login. Normal Haven launches now use the recovered credential in the owner-only camera configuration; they do not depend on the phone or the recovery tools.

**Successful recovery (2026-12-08):** after the owner explicitly approved credential recovery, read-only access to the rooted phone's running Tuya app supplied its authentication configuration. Its app constants were verified against the installed Play Store APK. An authenticated mobile `smartlife.m.rtc.config.get` request then returned the device P2P password. The value was saved owner-only in `private/p2p-password.txt` and copied into the owner-only `private/camera.json`. No credential values were printed. No proxy, trust-store changes or debugger attachment were needed.

The LAN preview now works with Tuya Smart stopped. Haven starts a compiled LAN helper automatically and receives audio through its existing WebRTC receiver. The owner confirmed clear native Haven sound. See the [integration and configuration](first-camera.md) and [full investigation log](audio-session-log.md). Rooted-phone access is a recovery step, not a runtime requirement. Recovery scripts and account-scoped artifacts remain ignored under `private/phone-audio/`; do not share that directory.

**Earlier proxy/Frida result (2026-12-08): unsuccessful.** The app pins TLS for both `a1.tuyaeu.com` and its P2P host, so the proxy never saw an API response. Frida attach killed the app through anti-debug, and ZygiskFrida injected the gadget into this phone's pre-initialized process instead of the app process, so the unpinning scripts never ran against the app. No password was captured. The app's error 50516 was associated with certificate pinning failure and persisted after the proxy rules, trusted CA and Frida modules were removed. Replacing the APKPure build with the Play Store build subsequently restored the app's camera preview and sound. The setup below is kept as a record; the phone's proxy and trust changes were removed. No phone configuration was changed in the continuation tests.

## What is already prepared

- `private/tools/venv`: Python environment with `mitmproxy` and `frida-tools`.
- `private/tools/capture/config.js`: HTTP Toolkit Frida config preloaded with Haven's mitmproxy CA and the proxy address `192.168.0.241:8081`.
- `private/tools/capture/android-*.js`: HTTP Toolkit unpinning, proxy override and system-certificate injection scripts.
- `private/tools/capture/extract_rtc_password.py`: mitmproxy addon that recognizes `smartlife.m.rtc.config.get`, saves the response owner-only, and writes `result.password` to `private/p2p-password.txt` (mode 600). It never prints the value.
- `private/tools/capture/spike/`: the compiled `tuya-lan` spike used to test the password.

If the Mac's LAN address changes, update `PROXY_HOST` in `config.js`.

## Requirements

- A rooted Android phone with the app that owns this camera (ELRO/Tuya Smart) installed, USB debugging enabled, and connected by USB.
- `frida-server` on the phone matching the workstation Frida version (17.31.0). Check the architecture with `adb shell getprop ro.product.cpu.abi`, then install the matching `frida-server-17.31.0-android-<arch>` from the [Frida releases](https://github.com/frida/frida/releases/tag/17.31.0):

```sh
adb push frida-server /data/local/tmp/frida-server
adb shell 'chmod 755 /data/local/tmp/frida-server'
adb shell 'su -c "/data/local/tmp/frida-server &"'
```

- Verify the connection and find the app package:

```sh
adb devices
private/tools/venv/bin/frida-ps -U
adb shell pm list packages | grep -i -E 'elro|tuya|smart'
```

## Capture

Start the proxy in one terminal:

```sh
private/tools/venv/bin/mitmdump --listen-port 8081 \
  -s private/tools/capture/extract_rtc_password.py
```

Start the app under Frida in another terminal. The proxy override and certificate injection scripts mean the phone's Wi-Fi settings do not need changing.

```sh
private/tools/venv/bin/frida -U --no-pause -f <package> \
  -l private/tools/capture/config.js \
  -l private/tools/capture/android-proxy-override.js \
  -l private/tools/capture/android-system-certificate-injection.js \
  -l private/tools/capture/android-certificate-unpinning.js
```

In the app, sign in if needed and open the camera's live preview. That triggers `smartlife.m.rtc.config.get`. The addon prints either a success line or a note that the response needs inspection.

- Success: `private/p2p-password.txt` now holds the device password; `private/tools/capture/rtc-config-response.json` holds the raw response.
- "not JSON" or "no password field": the app likely sent an encrypted response (`et=3`). The raw response is still saved; a Frida hook inside the app is then needed to read its decrypted result. Do not paste that file into chat.

## Test the password

From `private/tools/capture/spike`, with the account user ID captured earlier from the web login:

```sh
UID_VALUE=$(sed -n 's/^SPIKE_UID=//p' uid-capture.txt | head -1)
SPIKE_UID="$UID_VALUE" ./spike stream file cap
```

A working password should change `StartupAnswered` from 0 and produce video and audio frame counts instead of `camera ended the session`. Close other camera previews first.

## Cleanup

Clearing the proxy also requires removing `global_http_proxy_host`, `global_http_proxy_port`, `global_http_proxy_exclusion_list` and `global_proxy_pac_url`, not just `http_proxy`, followed by a reboot. Otherwise Android's network validator keeps using the dead proxy and reports "no internet" even though raw TCP and HTTPS work.

Both the capture file and the password file contain device credentials. Delete them after the experiment:

```sh
rm -f private/p2p-password.txt private/tools/capture/rtc-config-response.json
```
