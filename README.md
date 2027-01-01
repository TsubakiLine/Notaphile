# Notaphile

A lightweight, offline-first note-taking and infinite-canvas app for Android built in **Rust**, **wgpu**, and **egui** (~13 MB release APK).

## Highlights

- **Small footprint:** ~13 MB release APK with compact binary note storage (`MessagePack` + SQLite).
- **Versatile:** Combines handwritten notebooks, PDF annotation, rich typed notes, audio-synced transcripts, and an **Obsidian-style infinite canvas** in one app.
- **Adaptive UI:** Full split-view workspace on tablets, plus a scrollable mobile layout for phones and foldables (portrait and landscape).
- **Offline & private:** Local-first storage with no accounts, no telemetry, and no `INTERNET` permission.

## Features

- **Inking & Markup:** Low-latency stylus/finger drawing, Note Brush + 8 Art Brushes (pressure curves, smoothing, width presets), pencil, highlighter (straight-line snap), partial/whole eraser toggle, auto-shapes, freeform/box lasso, laser pointer, zoom loupe, zoom lock, S Pen-only mode, and toggleable 2-finger tap undo.
- **Obsidian-Style Infinite Canvas:** Spatial boards with draggable rich-text cards, color-coded groups, embedded images/GIFs, linked notes that jump straight into notebooks and back, directional labeled connecting edges, and grid snapping.
- **Text & Media:** Rich text boxes (fonts, formatting, lists, interactive checklists), sticky notes, images/GIFs, and an eyedropper with saved/recent colors.
- **Notebooks & PDFs:** Blank, ruled, grid, dotted, and Cornell templates (light/dark paper), Page Manager, PDF import/annotation, and PDF/PNG export via Android's Storage Access Framework and Share Sheet.
- **Audio & Transcripts:** Multi-recording capture, scrubbable waveform, variable playback speed, stroke-synced replay dimming, and live on-device speech-to-text.
- **Library:** Drag-and-drop subjects, collapsible dividers, color themes, favorites, trash, search, split view, and light/dark mode.

## Privacy & Permissions

- Only requests `android.permission.RECORD_AUDIO` (for optional voice recording).
- `android:allowBackup="false"` prevents cloud/ADB backup of local notes and audio.
- Imports/exports use Android's Storage Access Framework; live transcripts are never written to logcat.

## Building

Requires Rust (`aarch64-linux-android` + `cargo-ndk`), Android SDK (API 35), NDK `27.2.12479018`, and JDK 17+.

```bash
cargo check --workspace
cargo test --workspace
```

```bash
cd android
./gradlew assembleDebug    # debug APK
./gradlew assembleRelease  # release APK (R8/ProGuard enabled)
```

## License

[MIT License](LICENSE). UI vector icons are inspired by [Lucide](https://lucide.dev/) (ISC License).
