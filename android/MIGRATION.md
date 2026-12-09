# Android build layout

Use `task android:build` and `task android:install` from the repository root. The build stages the Rust/Go executables, then calls Gradle to package the Java host in `android/java/`. The only packaged manifest is `android/app/src/main/AndroidManifest.xml`; `android/app/src/main/java/` is no longer a second implementation.

The connected API-15 ARMv7 tablet remains supported. Modern AndroidX UI components and a higher minimum SDK are not required. Existing APK updates use the same local Gradle debug key and preserve app data. Do not uninstall the app to bypass a signing mismatch: retain the matching key and private camera configuration.

See the [tablet guide](../docs/features/android-tablet.md) for setup, tests and limitations.
