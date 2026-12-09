# Android host repair — 2026-12-08

The tablet build now shares one Java host and one set of staged release native assets. The duplicate activity, AndroidX dependencies, unused XML layout and foreground service have been removed from the build. API 15 remains the supported minimum and target.

The repair fixes cross-thread bitmap reuse, repeated executable extraction, overlapping fallback controls, unfinished Rune transitions, discarded unchanged framebuffer regions, the system navigation mode swallowing the first tap, and premature camera reconnect timeouts. Previous percentage improvements and frame-rate tables in this file were unsupported estimates and have been removed.

See the [tablet guide](../docs/features/android-tablet.md) for measurements and verification limits.

The Baby grid and detail now use full-frame camera images with labeled overlays and an aspect-preserving center crop. Detail has back and mic mute controls, while unlock stays on the grid. SurfaceView composition preserves the Rune overlays above live video.

The owner-approved dedicated device profile keeps Android SystemUI disabled across reboots. Haven fills the physical 800×480 window despite the firmware retaining a 444-pixel usable-height report. The tablet guide includes restoration commands and the device-wide notification/Recents effect.
