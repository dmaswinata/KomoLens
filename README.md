# KomoLens (˵ •̀ ᴗ - ˵ ) ✧

A cute, lightweight, and fast **Android screen OCR & text-injection translator** inspired by LunaTranslator — built with **Kotlin + Rust** for smooth real-time translation while playing **Tyranor Next** visual novels and games.

No paid AI APIs. No cracked or scraped API keys. Just clean, free **offline and online** translation right on your phone! (づ｡◕‿‿◕｡)づ

> **Made with AI (｡•̀ᴗ-)✧**: This project is designed and developed with AI coding assistance (human-directed architecture, specs, and review; AI-assisted code generation, refactoring, and documentation). Note: AI is used only to *build* this repository — the app itself never uses paid AI/LLM translation APIs at runtime.

---

## ✨ Features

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

---

## 🧠 Architecture & Data Flow (For AI Coding Assistants)

If you are an AI assistant working on `dmaswinata/KomoLens`, follow this pipeline and keep strict boundaries between the Android layer (`app/`) and the Rust core (`rust-core/`):

1. **Capture Layer (`app/.../capture/`)**
   - Receives frames from `MediaProjection` (cropped to the user's selected dialogue box) **or** raw text events from the Hook/Inject bridge.
   - Detects when the active foreground app matches **Tyranor Next** (configurable package list) to enable auto-translate mode.
2. **Preprocess & OCR Layer (`rust-core/src/ocr/` + Android OCR adapter)**
   - Rust preprocesses cropped RGBA buffers (grayscale, contrast threshold, border padding) to improve CJK glyph recognition.
   - Runs OCR for `ja`, `zh-Hans`, or `zh-Hant` and emits normalized UTF-8 text.
3. **Text Pipeline & Guard (`rust-core/src/pipeline/`)**
   - Normalizes whitespace and line breaks typical of VN text boxes.
   - Skips unchanged or near-duplicate frames (edit-distance threshold) to avoid re-translating typewriter animations while a line is still printing.
   - Protects inline control codes, speaker tags, and placeholders before translation, then restores them afterward.
   - Checks the local SQLite/sled translation cache before hitting any translator backend.
4. **Translation Router (`rust-core/src/translator/`)**
   - **Offline Backend**: Runs local on-device translation models (e.g., quantized Marian/OPUS-MT or NLLB via ONNX Runtime / CTranslate2-compatible bindings).
   - **Online Backend**: Sends requests only to legitimate free/open translation endpoints (e.g., user-configured LibreTranslate server or free non-AI web translation providers). **Never add OpenAI/Gemini/Claude paid APIs or cracked/unofficial stolen keys.**
5. **Overlay Renderer (`app/.../overlay/`)**
   - Displays the translated text in a non-focusable `TYPE_APPLICATION_OVERLAY` window so touch input still passes through to Tyranor Next.

### Hard Constraints for Contributors & AI Agents
- Keep all heavy string processing, deduplication, caching, and backend routing inside `rust-core/`.
- Keep Android permissions minimal (`SYSTEM_ALERT_WINDOW`, foreground service for `MediaProjection`, optional Accessibility/hook service).
- Do not introduce paid AI API dependencies, API-key paywalls, or cracked API bypasses.
- Target `arm64-v8a` first for Android builds (with `armeabi-v7a` / `x86_64` optional).

---

## 📁 Project Structure

```text
KomoLens/
├── .github/
│   └── workflows/
│       └── build-apk.yml          # CI build for Rust (.so) + Android APK
├── app/                           # Kotlin Android application module
│   ├── build.gradle.kts
│   └── src/
│       └── main/
│           ├── AndroidManifest.xml
│           ├── jniLibs/
│           │   └── arm64-v8a/     # Compiled libkomolens_core.so output
│           ├── java/com/dmaswinata/komolens/
│           │   ├── MainActivity.kt
│           │   ├── capture/
│           │   │   ├── ScreenCaptureService.kt   # MediaProjection frame grabber
│           │   │   ├── RegionSelectorView.kt     # Dialogue box crop selector
│           │   │   └── HookBridge.kt             # Inject / text-hook receiver
│           │   ├── compat/
│           │   │   └── TyranorWatcher.kt         # Auto-detect Tyranor Next session
│           │   ├── overlay/
│           │   │   ├── FloatingBubbleService.kt  # Draggable control bubble
│           │   │   └── SubtitleOverlayView.kt    # Click-through translation box
│           │   ├── bridge/
│           │   │   └── KomoCoreBridge.kt         # JNI / UniFFI bindings to Rust
│           │   └── ui/
│           │       ├── SettingsScreen.kt         # Language, mode & backend picker
│           │       └── ModelManagerScreen.kt     # Offline language pack manager
│           └── res/
│               ├── layout/
│               └── values/
├── rust-core/                     # Rust shared library (cdylib)
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs                 # Exported JNI / UniFFI entry points
│       ├── ocr/
│       │   ├── mod.rs
│       │   └── preprocess.rs      # Grayscale, threshold & crop helpers
│       ├── pipeline/
│       │   ├── mod.rs
│       │   ├── dedupe.rs          # Typewriter animation & duplicate filter
│       │   ├── normalize.rs       # CJK cleanup (ja / zh-Hans / zh-Hant)
│       │   ├── placeholder.rs     # Tag & variable protection
│       │   └── cache.rs           # Local line cache for instant replay
│       └── translator/
│           ├── mod.rs             # Translator trait & fallback router
│           ├── offline.rs         # On-device offline model runner
│           └── online_free.rs     # Free/open online translator (no AI/cracked keys)
├── models/                        # Local dev folder for offline packs (gitignored)
├── docs/
│   └── architecture.md            # Extended notes for OCR & hook integration
├── build.gradle.kts
├── settings.gradle.kts
└── README.md
```

---

## 🛠️ Tech Stack

- **Android App**: Kotlin, Android SDK (`MediaProjection`, `WindowManager` overlay, Foreground Service)
- **Core Engine**: Rust (`cdylib` compiled with `cargo-ndk` to `arm64-v8a`)
- **Bridge**: JNI / UniFFI
- **Source Languages**: Japanese (`ja`), Simplified Chinese (`zh-Hans`), Traditional Chinese (`zh-Hant`)
- **Translation Modes**: Free Offline (on-device models) + Free Online (open/non-AI endpoints)

---

## 🚀 Build Overview

1. **Build the Rust core for Android (`arm64-v8a`)**:
   ```bash
   cargo ndk -t arm64-v8a -o app/src/main/jniLibs build --release --manifest-path rust-core/Cargo.toml
   ```
2. **Build the Android APK**:
   ```bash
   ./gradlew assembleDebug
   ```
3. **Run on device**:
   - Grant overlay permission (`Display over other apps`).
   - Pick your source language (`ja`, `zh-Hans`, or `zh-Hant`) and target language.
   - Choose **Offline** or **Free Online** mode, launch **Tyranor Next**, and place the capture box over the dialogue area. (｡•̀ᴗ-)✧

---

## 🗺️ Roadmap

### Phase 1 — Foundation & Core Bridge (v0.1) ( •̀ ω •́ )✧
- [ ] Set up Kotlin Android project (`build.gradle.kts`) targeting `arm64-v8a`
- [ ] Set up `rust-core` (`cdylib`) compiled via `cargo-ndk` into `app/src/main/jniLibs/arm64-v8a/`
- [ ] Define clean JNI / UniFFI contract between `KomoCoreBridge.kt` and `rust-core/src/lib.rs`
- [ ] Add GitHub Actions workflow (`build-apk.yml`) to compile Rust `.so` and build APKs automatically
- [ ] Build basic settings screen for source language (`ja`, `zh-Hans`, `zh-Hant`), target language, and backend mode

### Phase 2 — Screen OCR & Floating Overlay (v0.2) (づ｡◕‿‿◕｡)づ
- [ ] Implement foreground `MediaProjection` capture service (`ScreenCaptureService.kt`)
- [ ] Build draggable floating control bubble (`FloatingBubbleService.kt`) with quick start/pause/hide toggles
- [ ] Add resizable dialogue region selector (`RegionSelectorView.kt`) with per-game saved box coordinates
- [ ] Add Rust image preprocessing (`preprocess.rs`): grayscale conversion, adaptive contrast thresholding, inversion for light-on-dark VN text, and border padding
- [ ] Support Japanese (`ja`), Simplified Chinese (`zh-Hans`), and Traditional Chinese (`zh-Hant`) OCR pipelines
- [ ] Render non-focusable, click-through subtitle overlay (`SubtitleOverlayView.kt`) with font size, color, outline, and background opacity controls

### Phase 3 — Tyranor Next Auto-Translate & Smart Pipeline (v0.3) (ﾉ◕ヮ◕)ﾉ*:･ﾟ✧
- [ ] Implement `TyranorWatcher.kt` to detect active **Tyranor Next** sessions and auto-enable/auto-pause translation
- [ ] Add typewriter-aware debounce in `dedupe.rs` so lines finish printing before triggering translation
- [ ] Filter duplicate frames, speaker-name-only flickers, and UI button noise
- [ ] Support vertical Japanese text layout and Simplified/Traditional Chinese punctuation normalization in `normalize.rs`
- [ ] Protect inline tags, variables, and formatting markers in `placeholder.rs` before translation and restore them after
- [ ] Add persistent local line cache (`cache.rs`) so re-read lines and backlog jumps translate instantly

### Phase 4 — Free Offline & Online Translation Engines (v0.4) (｡•̀ᴗ-)✧
- [ ] Define unified `Translator` trait in `rust-core/src/translator/mod.rs` with automatic fallback rules
- [ ] Build free online adapter (`online_free.rs`) supporting open/self-hosted LibreTranslate-compatible endpoints and legitimate free non-AI providers (strictly no paid AI APIs and no cracked keys)
- [ ] Add request throttling, retry backoff, and timeout handling for unstable mobile connections
- [ ] Build on-device offline runner (`offline.rs`) for quantized open translation models (`ja`, `zh-Hans`, `zh-Hant`)
- [ ] Implement `ModelManagerScreen.kt` with download progress, SHA-256 checksum verification, storage usage view, and one-tap pack removal
- [ ] Add automatic Offline fallback when mobile data or Wi-Fi drops mid-session

### Phase 5 — Text Hook / Inject Mode (v0.5) ( •̀ ᴗ - ) ✧
- [ ] Build `HookBridge.kt` to receive direct text events without running OCR
- [ ] Add optional Accessibility text-node reader for compatible Android views and overlays
- [ ] Add clipboard-watch fallback mode for engines or tools that copy active dialogue lines
- [ ] Support per-game capture mode selection (`OCR` vs `Hook/Inject` vs `Auto`)
- [ ] Add regex text-cleaning rules per game to strip repeated characters or hook artifacts

### Phase 6 — Visual Novel Quality-of-Life & Polish (v0.6+) (♡ˊ͈ ꒳ ˋ͈)
- [ ] Add per-game glossary and character name dictionary (consistent pronouns, honorifics, and terms)
- [ ] Add scrollable dialogue history / backlog drawer with one-tap copy and re-translate
- [ ] Add optional furigana / pinyin reading helper above source text
- [ ] Add tap-a-word quick dictionary lookup (offline dictionary pack support)
- [ ] Add import/export for per-game presets, OCR regions, regex rules, and glossaries (JSON)
- [ ] Add battery-saver frame-rate throttling during static scenes and CG galleries

---

## 🤖 AI-Assisted Development

KomoLens is built in collaboration with AI coding tools:

- **Human role**: Product vision, Tyranor Next testing, architecture rules, and final code review.
- **AI role**: Scaffolding Kotlin & Rust modules, drafting JNI/UniFFI glue, writing CI workflows, and maintaining documentation.
- **Runtime rule**: AI is strictly a *development tool* here — no paid AI APIs are required or bundled to translate games.

---

## 💖 Inspiration

Inspired by **LunaTranslator** — reimagined as a pocket-sized, cute, and honest Android companion with Kotlin + Rust.
