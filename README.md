<p align="center">
  <img src="assets/logo.svg" width="160" alt="KomoLens mascot: a winking cat holding a magnifying glass" />
</p>

<h1 align="center">KomoLens (˵ •̀ ᴗ - ˵ ) ✧</h1>

<p align="center">
  <a href="https://github.com/dmaswinata/KomoLens/actions/workflows/build_apk.yml"><img src="https://github.com/dmaswinata/KomoLens/actions/workflows/build_apk.yml/badge.svg" alt="Build APK" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-pink" alt="MIT License" /></a>
</p>

A cute, lightweight, and fast **Android screen OCR & text-injection translator** built with **Kotlin + Rust** for smooth real-time translation while playing a visual novels or games.

No paid AI APIs. No cracked or scraped API keys. Just clean, free **offline and online** translation right on your phone! (づ｡◕‿‿◕｡)づ

---

> 🚧 **Status: early alpha.** Tap-to-translate uses on-device ML Kit OCR and translation. The Android-to-Rust JNI bridge now routes recognized text through Rust normalization and duplicate suppression before ML Kit translation. Simplified and Traditional Chinese are selectable separately. Custom region selection, automatic game detection, direct text access, and a complete offline model runtime remain in development.

---

## ✨ Planned Features

- **Dual Capture Modes (OCR & Hook/Inject)**
  - **Screen OCR Mode**: Captures dialogue regions via Android `MediaProjection` and extracts text cleanly without lagging the game.
  - **Text Hook / Inject Mode**: Reads dialogue strings directly when supported (e.g., accessible text nodes, clipboard/hook bridge, or compatible runtime hooks) for instant, zero-typo capture.
- **Built for Tyranor Next Gaming**
  - Designed to float neatly over **Tyranor Next** sessions with auto-detect dialogue change, debouncing, and duplicate-line filtering.
  - Tuned for common visual novel source languages:
    - **Japanese (`ja`)**
    - **Simplified Chinese (`zh-Hans`)**
    - **Traditional Chinese (`zh-Hant`)**
- **100% Free Offline & Online Translation**
  - **Offline Engine**: On-device neural translation models (bundled or downloadable model packs) so you can play anywhere with zero internet.
  - **Free Online Engine**: Standard public/free translation endpoints and open self-hostable engines (such as LibreTranslate-compatible instances) — **strictly no paid LLM/AI APIs and no pirated/cracked keys**.
- **Kotlin + Rust Architecture**
  - **Kotlin** handles Android UI, floating overlay bubble, `MediaProjection`, accessibility/hook integration, and lifecycle management.
  - **Rust** handles performance-critical tasks via JNI/UniFFI: image preprocessing, text deduplication, regex/placeholder protection, caching, and translation pipeline routing.
- **Cozy Floating Overlay**
  - Compact draggable bubble, customizable subtitle box (font size, opacity, ruby/furigana toggle), tap-to-pause, and copy-line shortcut.

## 🧠 Architecture & Data Flow

KomoLens combines Kotlin and Rust to deliver a lightweight, fast screen translator:

- **Kotlin layer** (`app/`): Android UI, lifecycle, MediaProjection, overlay windows, permissions, and Accessibility/hook integration.
- **Rust layer** (`rust-core/`): Text normalization, CJK punctuation processing, deduplication, placeholder protection, translation caching, and translation pipeline routing.

### Data Flow

1. **Capture**: Screen frames from `MediaProjection` (cropped to user-selected dialogue box) or raw text events from Hook/Inject bridge.
2. **Preprocess & OCR**: Rust preprocessing (grayscale, contrast threshold, border padding). OCR integration via supported Android-compatible engine (ML Kit / Tesseract).
3. **Text Pipeline**: Whitespace normalization, CJK punctuation handling, edit-distance deduplication, placeholder protection/restoration, SQLite cache check.
4. **Translation Router**: Offline model inference → Free online backend (LibreTranslate-compatible) → Automatic fallback on failure.
5. **Overlay**: Non-focusable `TYPE_APPLICATION_OVERLAY` window displaying translated text, click-through to let game input pass through.

### Hard Constraints

- Keep all heavy string processing, deduplication, caching, and backend routing inside `rust-core/`.
- Keep Android permissions minimal (`SYSTEM_ALERT_WINDOW`, foreground service for `MediaProjection`, optional Accessibility/hook service).
- No paid AI API dependencies, API-key paywalls, or cracked API bypasses.
- Target `arm64-v8a` first for Android builds.

---

## 🛠️ Build

**Automatic (GitHub Actions):** every push to `main` builds the APK and, if the build succeeds, publishes it on the [Releases](https://github.com/dmaswinata/KomoLens/releases) page. Just download and install.

- With signing secrets set: the release has a signed `app-release.apk` and `app-debug.apk`.
- Without them: the release is marked *pre-release* and has `app-debug.apk` only. Uninstall the previous build before installing a newer one.

**Locally** (JDK 17, Android SDK 34 + NDK, Rust, Gradle 8.9; the repo has no Gradle wrapper yet):

```bash
rustup target add aarch64-linux-android
cargo install cargo-ndk --locked
(cd rust-core && cargo ndk -t arm64-v8a --platform 26 -o ../app/src/main/jniLibs build --release)
gradle assembleDebug
```

**Signed release (optional):** add these repository secrets to get a signed release APK.

| Secret | Value |
| --- | --- |
| `KEYSTORE_BASE64` | `base64 -w 0 your-key.jks` |
| `KEY_STORE_PASSWORD` | Keystore password |
| `KEY_ALIAS` | Key alias (default `komolens`) |
| `KEY_PASSWORD` | Key password (defaults to the store password) |

Never commit the keystore to the repository.

---

## 🗺️ Roadmap

### Phase 1 — Foundation & Core Bridge (v0.1) 🚧

- [x] Set up Kotlin Android project (`build.gradle.kts`) targeting `arm64-v8a`
- [x] Set up `rust-core` (`cdylib`) with JNI exports in `rust-core/src/lib.rs`
- [x] Add GitHub Actions workflow (`build_apk.yml`) to compile the Rust `.so` and build APKs
- [x] Add the Kotlin side of the JNI contract (`KomoCoreBridge.kt`) and connect OCR text to Rust normalization/deduplication
- [ ] Build the settings screen for source language (`ja`, `zh-Hans`, `zh-Hant`), target language, and backend mode

### Phase 2 — Screen OCR & Floating Overlay (v0.2)

- [ ] Implement foreground `MediaProjection` capture service (`ScreenCaptureService.kt`)
- [ ] Build draggable floating control bubble (`FloatingBubbleService.kt`) with quick start/pause/hide toggles
- [ ] Add resizable dialogue region selector (`RegionSelectorView.kt`) with per-game saved box coordinates
- [ ] Add Rust image preprocessing: grayscale conversion, adaptive contrast thresholding, inversion for light-on-dark VN text, and border padding
- [x] Expose Japanese (`ja`), Simplified Chinese (`zh-Hans`), and Traditional Chinese (`zh-Hant`) OCR selection through the shared Chinese ML Kit recognizer
- [ ] Render non-focusable, click-through subtitle overlay with font size, color, outline, and background opacity controls

### Phase 3 — Tyranor Next Auto-Translate & Smart Pipeline (v0.3)

- [ ] Implement `TyranorWatcher.kt` to detect active **Tyranor Next** sessions and auto-enable/auto-pause translation
- [ ] Add typewriter-aware debounce in `dedupe.rs` so lines finish printing before triggering translation
- [ ] Filter duplicate frames, speaker-name-only flickers, and UI button noise
- [ ] Support vertical Japanese text layout and Simplified/Traditional Chinese punctuation normalization
- [ ] Protect inline tags, variables, and formatting markers before translation and restore them after
- [ ] Add persistent local line cache so re-read lines and backlog jumps translate instantly

### Phase 4 — Free Offline & Online Translation Engines (v0.4)

- [ ] Define unified `Translator` trait with automatic fallback rules
- [ ] Build free online adapter supporting open/self-hosted LibreTranslate-compatible endpoints and legitimate free non-AI providers (strictly no paid AI APIs and no cracked keys)
- [ ] Add request throttling, retry backoff, and timeout handling for unstable mobile connections
- [ ] Build on-device offline runner for quantized open translation models (`ja`, `zh-Hans`, `zh-Hant`)
- [ ] Add ModelManagerScreen with download progress, SHA-256 checksum verification, storage usage view, and one-tap pack removal
- [ ] Add automatic Offline fallback when mobile data or Wi-Fi drops mid-session

### Phase 5 — Text Hook / Inject Mode (v0.5)

- [ ] Build `HookBridge.kt` to receive direct text events without running OCR
- [ ] Add optional Accessibility text-node reader for compatible Android views and overlays
- [ ] Add clipboard-watch fallback mode
- [ ] Support per-game capture mode selection (`OCR` vs `Hook/Inject` vs `Auto`)
- [ ] Add regex text-cleaning rules per game

### Phase 6 — Visual Novel Quality-of-Life & Polish (v0.6+)

- [ ] Add per-game glossary and character name dictionary
- [ ] Add scrollable dialogue history / backlog drawer with one-tap copy and re-translate
- [ ] Add optional furigana / pinyin reading helper above source text
- [ ] Add tap-a-word quick dictionary lookup (offline dictionary pack support)
- [ ] Add import/export for per-game presets, OCR regions, regex rules, and glossaries (JSON)
- [ ] Add battery-saver frame-rate throttling during static scenes and CG galleries

### Phase 7 — Game Profiles & Library (v0.7)

- [ ] Add a game library with cover art and one-tap profile switching
- [ ] Auto-load OCR region, language, and glossary per game
- [ ] Share community profiles as importable files

### Phase 8 — Smarter Reading Tools (v0.8)

- [ ] Add text-to-speech for source lines using Android's built-in voices
- [ ] Save words to a personal vocabulary list
- [ ] Export vocabulary as CSV for Anki

### Phase 9 — Cute Customization (v0.9)

- [ ] Add pastel themes (Sakura, Matcha, Lavender, Night)
- [ ] Add mascot reactions on the floating bubble
- [ ] Add custom subtitle fonts and bubble skins

### Phase 10 — Stable Release (v1.0)

- [ ] Test on a range of devices and Android versions
- [ ] Profile battery, memory, and OCR latency
- [ ] Add in-app onboarding and a troubleshooting guide
- [ ] Localize the UI (English, Indonesian, Japanese, Chinese)

---

## 🤖 AI-Assisted Development

KomoLens is built in collaboration with AI coding tools:

- **Human role**: Product vision, Tyranor Next testing, architecture rules, and final code review.
- **AI role**: Scaffolding Kotlin & Rust modules, drafting JNI/UniFFI glue, writing CI workflows, and maintaining documentation.
- **Runtime rule**: AI is strictly a *development tool* here — no paid AI APIs are required or bundled to translate games.

---

## 💖 Inspiration

Inspired by **LunaTranslator** — reimagined as a pocket-sized, cute, and honest Android companion with Kotlin + Rust.
