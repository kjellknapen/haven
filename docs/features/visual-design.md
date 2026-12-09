# Haven visual design and Vale validation

## Source authority

Validation on 2026-12-07 used the `vale-brand` skill from Cairn and the current Vale checkout's `brand-guide/Main.dc.html` (SPEC 01 / V1.3), `HavenLaptop.dc.html`, `HavenPhone.dc.html`, `HavenTabletGrid.dc.html` and `HavenTabletFocus.dc.html`, alongside the four supplied `.context/` screenshots.

The live guide is newer than the imported skill's V1.1 snapshot. It explicitly adopts Haven as the home-companion identity, with Rose `#FF9FB8` and the sheltered-frame mark `M6 14L16 6H42V42H6ZM18 18H30V30H18Z`. Those current boards govern Haven-specific identity and composition. The stored skill itself was not changed.

## Shared-rule corrections

The initial source used fallback display/monospace fonts, approximate palette values, a punctuation character in the wordmark, rectangular primary buttons, and no structural canvas grid. The corrected shared components in `src/presentation/components.rs`, `palette.rs` and `bootstrap.rs` provide:

- Bundled Chakra Petch Bold for display type and wordmarks, Inter for interface copy, and JetBrains Mono for controls and metadata. Wordmarks use 700 weight and a separate square terminal; controls use 0.04em tracking.
- The exact Rose, Ink, Concrete, Bone and supporting neutral colors, converted to Rune's linear-sRGB color representation. Signal-filled controls use Ink text. Yellow is no longer used as decoration for a disconnected home.
- The canonical Haven vector mark, including its interior cutout, reused in headers and disconnected camera tiles.
- An 80-point background grid and flat hairline-bordered cells on an 8-point layout rhythm, with optical spacing adapted from the Haven boards.
- A 10-point lower-right button chamfer drawn at the measured size. Keyboard focus rings remain outside the button's painted silhouette. Ordinary controls retain at least 48-point touch targets; phone navigation uses 64-point targets.

The fonts and their SIL Open Font licenses are included under `assets/fonts/`. They are copied from the Vale-family Cove app's existing local font assets. Runtime font downloads and machine-installed fonts are not required.

The macOS app icon is generated from `assets/HavenIcon.svg` (an Ink rounded tile with the Rose Haven mark, matching the Vale family's shared tile geometry) into `assets/Haven.icns` by `sh tools/generate_icon.sh`, also available as `task icons` (requires ImageMagick). `task install` copies it into the bundle and sets `CFBundleIconFile`, so Finder and Dock use the Haven mark for the installed app.

## Haven composition corrections

`home.rs` replaces the vertically stacked prototype layout with the laptop board's two-line greeting, compact adjoining metrics, three-column camera wall, scene sidebar and compact control row. Narrow layouts use the phone board's single nursery preview, two-column controls and bottom navigation. The rest of the home content remains locally scrollable.

`cameras.rs` now serves two hosts. The full app uses the boards' composition for its baby view: a wordmark and `MONITORING` header, a two-by-two grid of large tiles, and a detail layout with the focused camera beside an `OTHER CAMERAS` sidebar. The legacy Android tablet app has its own compact full-area grid and viewport-filling detail, with only a back arrow and the Nursery mute control. Only the full app keeps the unlock flow; the tablet app has no page navigation or exit control. Video uses a centered crop to fill each rectangle.

The former rainbow synthetic frames were diagnostic content, not camera feeds. They have been replaced with the boards' dark scanline/mark empty-state treatment. Tiles say **DEMO** and **CAMERA NOT CONNECTED**. The design's LIVE labels, All quiet status, cry measurements, temperature/humidity and doorbell warnings are not presented as real information when no integration supplies them. The full app shows `MONITORING` instead of `ALL QUIET`; auto-focus, cry level, temperature/humidity, talk, lullaby, night light and snapshot remain labelled or rendered as not connected. Focus is labelled manual. Home demo switches, scenes, camera selection and the full app's explicit baby-mode unlock flow remain functional.

## Verification

- The font test checks the actual resolved font family for display, technical and body text.
- Layout tests verify that all four baby-camera tiles fit at 1280×800 and 800×1280, that the home control row fits at 1440×900, and that phone controls remain inside the 390-point viewport with accessible touch heights.
- Existing interaction tests cover entering/locking baby mode, cancelling and confirming exit, and Back/Escape behavior in the full app. The tablet host tests cover the muted grid, focused detail, its two controls and the pixel-preserving renderer.
- `task preview:cpu` renders the same Rune view, text atlas and vector geometry through Rune's CPU painter. The ignored rendering test writes `target/home.png`, `phone.png`, `baby.png`, `baby-portrait.png`, `focus.png`, `unlock.png`, `tablet-grid.png` and `tablet-detail.png`; it is run explicitly by that task.
- All CPU previews were visually inspected against the applicable boards. `task preview` retains the native GPU snapshot route.

This is a scoped validation of the home, baby grid, manual focus and unlock layouts. The initial pass did not verify native hover/focus appearance, the running GPU window, physical Android behavior or real camera imagery. Later legacy-tablet rendering and interaction checks are recorded in the [tablet guide](android-tablet.md). The native preview service timed out, and the execution environment does not expose a Metal device. CPU previews do not prove GPU/native-surface performance.

## First real camera

The native camera integration replaces the Nursery placeholder with real frames only after decoding succeeds, updates its connection badge and the home live count, and keeps the remaining slots as demos. Configured camera names replace the Nursery label. Missing camera audio is identified separately from video, and cry detection remains disconnected. Offline preview scenes continue to use placeholders so rendering tests do not authenticate or capture private camera imagery. See [first-camera integration](first-camera.md) for the current hardware results.
