import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "target/android"
PACKAGE = "be.kjellknapen.haven"
TARGET = "armv7-unknown-linux-musleabihf"


def run(*arguments, **options):
    return subprocess.run([str(a) for a in arguments], check=True, **options)


def build():
    sdk = Path(os.environ.get("ANDROID_HOME", os.environ.get("ANDROID_SDK_ROOT", Path.home() / "Library/Android/sdk")))
    ndk_root = sdk / "ndk"
    ndk = max(ndk_root.iterdir(), key=lambda p: tuple(int(n) for n in p.name.split(".")))
    native = ndk / "toolchains/llvm/prebuilt/darwin-x86_64/bin"
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    host = re.search(r"host: (\S+)", subprocess.check_output(["rustc", "-vV"], text=True)).group(1)
    if not (sysroot / "lib/rustlib" / TARGET).is_dir():
        raise ValueError(f"Install the Rust target first: rustup target add {TARGET}")
    link = ROOT / "target/tablet-native"
    link.mkdir(parents=True, exist_ok=True)
    for name in ["xkbcommon", "dl"]:
        run(native / "llvm-ar", "crs", link / f"lib{name}.a")
    environment = dict(os.environ)
    environment.update({
        "CARGO_TARGET_DIR": str(OUTPUT / "native"),
        "CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_LINKER": str(sysroot / "lib/rustlib" / host / "bin/rust-lld"),
        "CC_armv7_unknown_linux_musleabihf": f"{native / 'clang'} --target={TARGET}",
        "AR_armv7_unknown_linux_musleabihf": str(native / "llvm-ar"),
        "RUSTFLAGS": os.environ.get("RUSTFLAGS", "") + f" -C target-feature=+crt-static -L native={link}",
    })
    run("cargo", "build", "--manifest-path", ROOT / "android/native/Cargo.toml", "--locked", "--release", "--target", TARGET, env=environment)
    assets = OUTPUT / "assets"
    assets.mkdir(parents=True, exist_ok=True)
    shutil.copy2(OUTPUT / "native" / TARGET / "release/haven-tablet", assets / "haven-tablet")
    go = dict(os.environ, GOOS="linux", GOARCH="arm", GOARM="7", CGO_ENABLED="0")
    run(os.environ.get("HAVEN_GO", "go"), "build", "-C", ROOT / "tools/camera-audio", "-o", assets / "haven-camera-audio", ".", env=go)
    shutil.copyfile(ROOT / "tools/camera-audio/THIRD_PARTY_LICENSE", assets / "camera-helper-license.txt")
    run(ROOT / "android/gradlew", "assembleDebug", cwd=ROOT / "android")
    apk = OUTPUT / "Haven.apk"
    shutil.copy2(ROOT / "android/app/build/outputs/apk/debug/app-debug.apk", apk)
    print(f"Built {apk}")


def install():
    devices = [line.split()[0] for line in subprocess.check_output(["adb", "devices"], text=True).splitlines()[1:] if line.endswith("\tdevice")]
    serial = os.environ.get("HAVEN_ANDROID_SERIAL")
    if serial is None:
        if len(devices) != 1:
            raise ValueError("Connect one tablet or set HAVEN_ANDROID_SERIAL")
        serial = devices[0]
    adb = ["adb", "-s", serial]

    def shell(command):
        output = subprocess.check_output([*adb, "shell", command + "; echo __HAVEN_STATUS:$?"], text=True, timeout=20)
        body, marker, status = output.rpartition("__HAVEN_STATUS:")
        if not marker or status.strip() != "0":
            raise ValueError(f"Tablet command failed: {command}")
        return body.strip()

    if shell("getprop ro.build.version.sdk") != "15" or shell("getprop ro.product.cpu.abi") != "armeabi-v7a":
        raise ValueError("This legacy host is validated only for the API-15 ARMv7 tablet")
    source = ROOT / "private/camera.json"
    if source.stat().st_size > 65536 or source.stat().st_mode & 0o077:
        raise ValueError("Owner-only camera configuration required")
    camera = json.loads(source.read_text())["cameras"][0]
    config = dict(camera["lan_audio"], device_id=camera["id"])
    run(*adb, "install", "-r", OUTPUT / "Haven.apk")
    run(*adb, "root")
    run(*adb, "wait-for-device", timeout=20)
    if "uid=0(" not in shell("id"):
        raise ValueError("Root-capable ADB is required to provision the private tablet configuration")
    info = shell(f"dumpsys package {PACKAGE}")
    uid = re.search(r"userId=(\d+)", info).group(1)
    destination = f"/data/data/{PACKAGE}/files"
    shell(f"am force-stop {PACKAGE}")
    shell(f"mkdir -p {destination}")
    shell(f"chmod 700 {destination}")
    shell(f"chown {uid}.{uid} {destination}")
    stage = "/data/local/tmp/haven-provision"
    shell(f"mkdir -p {stage}")
    shell(f"chmod 700 {stage}")
    try:
        with tempfile.NamedTemporaryFile(mode="w", dir=ROOT / "private", suffix=".json") as temporary:
            json.dump(config, temporary)
            temporary.flush()
            run(*adb, "push", temporary.name, stage + "/camera.json")
        shell(f"cat {stage}/camera.json > {destination}/camera.json")
        shell(f"chmod 600 {destination}/camera.json")
        shell(f"chown {uid}.{uid} {destination}/camera.json")
    finally:
        shell(f"if [ -e {stage}/camera.json ]; then rm {stage}/camera.json; fi")
    run(*adb, "shell", "am", "start", "-n", PACKAGE + "/.HavenActivity")
    print("Installed Haven with private LAN configuration and boot startup enabled")


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in {"build", "install"}:
        raise SystemExit("Usage: python3 tools/android.py build|install")
    try:
        {"build": build, "install": install}[sys.argv[1]]()
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        raise SystemExit(f"Android {sys.argv[1]} failed: {error}")
