# Native Libraries

This directory should contain the compiled native libraries for Haven.

## Required Libraries

The following libraries need to be compiled and placed in the appropriate architecture directories:

- `libhaven-camera-audio.so` - Camera and audio capture library
- `libhaven-tablet.so` - Main Haven application library

## Architecture Directories

- `armeabi/` - ARMv5 and below (legacy)
- `armeabi-v7a/` - ARMv7 (32-bit)
- `arm64-v8a/` - ARMv8 (64-bit)
- `x86/` - x86 (32-bit)
- `x86_64/` - x86 (64-bit)

## Building

The native libraries are built using Rust/Cargo from the `android/native/` directory.
After building, copy the `.so` files to the appropriate architecture directories.

## Gradle Configuration

The build.gradle file is configured to automatically include all .so files from this directory
in the final APK under `lib/<abi>/`.
