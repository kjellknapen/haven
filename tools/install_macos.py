import os
import plistlib
import shutil
import stat
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

APP_ID = "be.kjellknapen.haven"


def build_bundle(root):
    bundle = root / "target/Haven.app"
    if bundle.is_symlink():
        raise ValueError("The generated app bundle must not be a symlink.")
    if bundle.exists():
        shutil.rmtree(bundle)
    macos = bundle / "Contents/MacOS"
    resources = bundle / "Contents/Resources"
    macos.mkdir(parents=True)
    resources.mkdir()
    shutil.copy2(root / "target/release/haven", macos / "haven")
    shutil.copy2(root / "target/haven-camera-audio", macos / "haven-camera-audio")
    shutil.copy2(root / "tools/camera-audio/THIRD_PARTY_LICENSE", resources / "THIRD_PARTY_LICENSE")
    shutil.copy2(root / "assets/Haven.icns", resources / "Haven.icns")
    version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
    with (bundle / "Contents/Info.plist").open("wb") as handle:
        plistlib.dump({
            "CFBundleIdentifier": APP_ID,
            "CFBundleName": "Haven",
            "CFBundleDisplayName": "Haven",
            "CFBundleExecutable": "haven",
            "CFBundleIconFile": "Haven",
            "CFBundlePackageType": "APPL",
            "CFBundleShortVersionString": version,
            "CFBundleVersion": version,
            "NSHighResolutionCapable": True,
        }, handle)
    subprocess.run(["codesign", "--force", "--deep", "--sign", "-", str(bundle)], check=True)
    return bundle


def copy_configuration(source, support):
    if support.is_symlink():
        raise ValueError("The private application directory must not be a symlink.")
    support.mkdir(mode=0o700, parents=True, exist_ok=True)
    support.chmod(0o700)
    destination = support / "camera.json"
    if destination.is_symlink():
        raise ValueError("Installed camera configuration must not be a symlink.")
    if destination.exists():
        if not destination.is_file():
            raise ValueError("Installed camera configuration must be a file.")
        destination.chmod(0o600)
    elif source.exists():
        metadata = source.stat()
        if not source.is_file() or metadata.st_size > 65536 or stat.S_IMODE(metadata.st_mode) & 0o077:
            raise ValueError("Source camera configuration must be owner-only and at most 64 KiB.")
        with source.open("rb") as handle:
            data = handle.read(65537)
        if len(data) > 65536:
            raise ValueError("Source camera configuration is too large.")
        descriptor = os.open(destination, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
        try:
            with os.fdopen(descriptor, "wb") as output:
                output.write(data)
        except OSError:
            destination.unlink()
            raise


def install(root, applications, support):
    destination = applications / "Haven.app"
    if destination.is_symlink():
        raise ValueError("Refusing to replace an app symlink.")
    if destination.exists():
        with (destination / "Contents/Info.plist").open("rb") as handle:
            if plistlib.load(handle).get("CFBundleIdentifier") != APP_ID:
                raise ValueError("Refusing to replace another application named Haven.")
    bundle = build_bundle(root)
    source = Path(os.environ.get("HAVEN_CAMERA_CONFIG", root / "private/camera.json"))
    copy_configuration(source, support)
    applications.mkdir(parents=True, exist_ok=True)
    temporary = Path(tempfile.mkdtemp(prefix=".haven-install-", dir=applications))
    previous = temporary / "previous.app"
    installed = False
    try:
        staged = temporary / "Haven.app"
        shutil.copytree(bundle, staged)
        if destination.exists():
            destination.rename(previous)
        try:
            staged.rename(destination)
            installed = True
        except OSError:
            if previous.exists():
                previous.rename(destination)
            raise
    finally:
        if installed or not previous.exists():
            shutil.rmtree(temporary)
    return destination


if __name__ == "__main__":
    if sys.platform != "darwin":
        raise SystemExit("Haven's Applications installer requires macOS.")
    app = install(
        Path(__file__).resolve().parent.parent,
        Path("/Applications"),
        Path.home() / "Library/Application Support/Haven",
    )
    print(f"Installed {app}. Existing user configuration was preserved.")
