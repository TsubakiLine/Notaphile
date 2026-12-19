# Rusty Notes

A lightweight, offline-first note-taking and infinite-canvas app for Android built with **Rust**, **wgpu**, and **egui**.

## Features

- Low-latency stylus inking with note brush, art brush, highlighter, and configurable eraser (part/whole, constant screen-size reticle)
- Page-based notebooks with PDF import, multi-page background rendering, and high-resolution previews
- Infinite canvas workspace with draggable cards, groups, images/GIFs, and linked notes
- Multi-recording audio capture with synced playback and live on-device speech-to-text transcripts
- Sticky notes, text boxes, eyedropper loupe, customizable favorite colors, and zoom lock
- Library organization with drag-and-drop subjects, dividers, and per-subject color themes
- Export to PDF and PNG via Android's Storage Access Framework and Share Sheet

## Privacy & Permissions

- **Minimal permissions:** Requests only `android.permission.RECORD_AUDIO` (for optional voice recording). No `INTERNET`, location, camera, or broad storage permissions.
- **Offline-first & no telemetry:** All notes, PDFs, and recordings remain local on the device.
- **File access:** Imports and exports go through Android's Storage Access Framework (`OpenDocument` / `CreateDocument`).
- **Backups disabled:** `android:allowBackup="false"` is set to prevent unintended cloud or ADB backup of private notes and audio.
- **No transcript logging:** Live speech-to-text transcripts are never written to Android logcat.

## Prerequisites

- Rust toolchain with the `aarch64-linux-android` target and `cargo-ndk`
- Android SDK (API 35) and NDK `27.2.12479018`
- JDK 17+

## Building

Run the Rust workspace checks and unit tests:

```bash
cargo check --workspace
cargo test --workspace
```

Build the Android **debug** APK:

```bash
cd android
./gradlew assembleDebug
```

Build the Android **release** APK (R8/ProGuard enabled with JNI keep rules in `android/app/proguard-rules.pro`):

```bash
cd android
./gradlew assembleRelease
```

### Signing Release APKs

To publish a downloadable APK, always sign a **release** build (never distribute `app-debug.apk`). Provide signing credentials via either an untracked `android/keystore.properties` file:

```properties
storeFile=/path/to/upload.jks
storePassword=...
keyAlias=...
keyPassword=...
```

or environment variables:

```bash
export RUSTNOTE_KEYSTORE_PATH=/path/to/upload.jks
export RUSTNOTE_KEYSTORE_PASSWORD=...
export RUSTNOTE_KEY_ALIAS=...
export RUSTNOTE_KEY_PASSWORD=...
```

> **Never commit keystores, `keystore.properties`, or secrets to git.** These paths and extensions are ignored in `.gitignore`.

## License

This project is licensed under the [MIT License](LICENSE).

### Third-Party Attribution

UI vector icons are inspired by [Lucide](https://lucide.dev/) (ISC License).
