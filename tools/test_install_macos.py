import os
import plistlib
import stat
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from install_macos import APP_ID, install


class InstallationTest(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name) / "checkout"
        self.applications = Path(self.temporary.name) / "Applications"
        self.support = Path(self.temporary.name) / "Application Support/Haven"
        for directory in ["target/release", "private", "tools/camera-audio", "assets"]:
            (self.root / directory).mkdir(parents=True, exist_ok=True)
        for name in ["target/release/haven", "target/haven-camera-audio"]:
            path = self.root / name
            path.write_bytes(b"executable")
            path.chmod(0o755)
        (self.root / "assets/Haven.icns").write_bytes(b"icon")
        (self.root / "Cargo.toml").write_text('[package]\nversion = "0.1.0"\n')
        (self.root / "tools/camera-audio/THIRD_PARTY_LICENSE").write_text("license")
        config = self.root / "private/camera.json"
        config.write_text('{"password":"test-secret"}')
        config.chmod(0o600)
        self.addCleanup(patch.stopall)
        patch("install_macos.subprocess.run").start()
        patch.dict(os.environ, {}, clear=True).start()

    def test_installs_both_executables_and_preserves_private_configuration_on_update(self):
        app = install(self.root, self.applications, self.support)
        with (app / "Contents/Info.plist").open("rb") as handle:
            plist = plistlib.load(handle)
        self.assertEqual(plist["CFBundleIdentifier"], APP_ID)
        self.assertEqual(plist["CFBundleIconFile"], "Haven")
        self.assertEqual((app / "Contents/Resources/Haven.icns").read_bytes(), b"icon")
        self.assertTrue((app / "Contents/MacOS/haven-camera-audio").is_file())
        self.assertFalse(any("test-secret" in p.read_text() for p in app.rglob("*") if p.is_file()))
        config = self.support / "camera.json"
        self.assertEqual(stat.S_IMODE(config.stat().st_mode), 0o600)
        self.assertEqual(stat.S_IMODE(self.support.stat().st_mode), 0o700)
        config.write_text("installed preferences")
        (self.root / "target/release/haven").write_bytes(b"updated executable")
        install(self.root, self.applications, self.support)
        self.assertEqual(config.read_text(), "installed preferences")
        self.assertEqual((app / "Contents/MacOS/haven").read_bytes(), b"updated executable")

    def test_refuses_to_replace_an_unrelated_application(self):
        contents = self.applications / "Haven.app/Contents"
        contents.mkdir(parents=True)
        with (contents / "Info.plist").open("wb") as handle:
            plistlib.dump({"CFBundleIdentifier": "another.application"}, handle)
        with self.assertRaises(ValueError):
            install(self.root, self.applications, self.support)
        self.assertTrue((contents / "Info.plist").is_file())

    def test_refuses_to_copy_publicly_readable_credentials(self):
        (self.root / "private/camera.json").chmod(0o644)
        with self.assertRaises(ValueError):
            install(self.root, self.applications, self.support)
        self.assertFalse((self.support / "camera.json").exists())

    def test_retains_the_previous_app_if_installation_and_restoration_both_fail(self):
        install(self.root, self.applications, self.support)
        rename = Path.rename

        def fail_activation(path, target):
            if path.parent.name.startswith(".haven-install-"):
                raise OSError("simulated installation failure")
            return rename(path, target)

        with patch.object(Path, "rename", fail_activation), self.assertRaises(OSError):
            install(self.root, self.applications, self.support)
        previous = list(self.applications.glob(".haven-install-*/previous.app/Contents/MacOS/haven"))
        self.assertEqual(len(previous), 1)
        self.assertEqual(previous[0].read_bytes(), b"executable")


if __name__ == "__main__":
    unittest.main()
