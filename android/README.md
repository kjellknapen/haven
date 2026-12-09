# Haven Android host

The supported target is the API-15 ARMv7 nursery tablet. The Java host is under `java/`; the native Rune host is under `native/`. Gradle packages that same Java source and the native executables staged by the root build.

From the repository root:

```sh
task android:build
task android:install
```

See the [Android tablet guide](../docs/features/android-tablet.md) for prerequisites, private camera provisioning, rendering behavior, tests and measured verification limits. `./gradlew assembleDebug` repackages the staged native assets; it does not rebuild Rust or Go.
