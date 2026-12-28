# KOMOLENS — MASTER ENGINEERING IMPLEMENTATION PROMPT V2.0

## 1. ROLE & MISSION

You are acting as a Principal Android Engineer, Rust Systems Engineer, Build/Release Engineer, and UI/UX Designer.

Your assignment is to build and maintain the actual source code of:

**Repository:** [https://github.com/dmaswinata/KomoLens](https://github.com/dmaswinata/KomoLens)

You are responsible for implementing a complete, functional, maintainable, tested, and release-ready Android application named **KomoLens**.

Do not merely describe implementation plans, generate example snippets, or create empty placeholder files.

You must work directly inside the repository, inspect existing files, implement real functionality, execute available tests, fix discovered problems, and provide verifiable build results.

### Product identity

KomoLens is a lightweight Android screen translator designed primarily for:

- Tyranor Next visual novels.
- Japanese visual novels.
- Simplified Chinese games.
- Traditional Chinese games.
- Other Android applications with accessible dialogue text.

The application combines:

- Kotlin for Android UI, lifecycle, screen capture, permissions, and overlays.
- Rust for text processing, deduplication, caching, placeholder protection, and translation routing.
- Native OCR integration for extracting text from captured frames.
- Optional direct text acquisition through supported Android accessibility and clipboard mechanisms.
- Offline and legitimate free online translation.

Visual identity: cozy, cute, pastel, modern, lightweight, and unobtrusive.

---

# 2. FIRST PRIORITY: REPOSITORY AUDIT

Before modifying anything, inspect the complete repository.

Mandatory initial actions:

1. Read the current README.md completely.
2. Read the architecture documentation, if present.
3. Read the entire roadmap.
4. Inspect all existing source files and directories.
5. Inspect Gradle configuration and wrapper files.
6. Inspect Rust configuration and existing modules.
7. Inspect AndroidManifest.xml and existing permissions.
8. Inspect GitHub Actions workflows.
9. Inspect existing assets and resources.
10. Inspect current branches, recent commits, and existing releases.

Create an implementation inventory containing:

- Existing files.
- Missing files.
- Incomplete implementations.
- Duplicate implementations.
- Architecture violations.
- Dependency problems.
- Build configuration problems.
- Potential runtime problems.

**IMPORTANT:**

Do not overwrite working implementations simply because you prefer a different architecture.

Preserve compatible existing code, package names, public APIs, and established conventions.

If the existing architecture conflicts with this specification, explain the conflict and implement the smallest safe migration.

The README architecture and roadmap are the primary project references.

---

# 3. NON-NEGOTIABLE ENGINEERING PRINCIPLES

## 3.1 No paid AI translation APIs

KomoLens must never require:

- OpenAI paid APIs.
- Anthropic paid APIs.
- Gemini paid APIs.
- Pirated API keys.
- Leaked API credentials.
- Cracked translation services.
- Unofficial authentication bypasses.

Development-time AI coding assistance is allowed.

Runtime translation must use legitimate offline models or permitted free/open translation services.

Never hardcode API keys, passwords, tokens, or credentials.

## 3.2 Strict Kotlin/Rust separation

Kotlin owns:

- Android lifecycle.
- UI and navigation.
- Permission management.
- MediaProjection.
- WindowManager.
- Foreground services.
- Accessibility integration.
- Screen capture scheduling.
- Overlay rendering.
- Model download UI.
- Android storage integration.

Rust owns:

- Text normalization.
- CJK punctuation processing.
- Deduplication.
- Typewriter-aware debounce.
- Placeholder protection.
- Translation cache.
- Translation backend selection.
- Retry policies and translation pipeline orchestration.

Do not duplicate substantial text-processing logic in Kotlin.

Define explicit interfaces between the two layers.

## 3.3 Production-quality implementation

Every feature must include:

- Null-safe handling.
- Explicit error handling.
- Resource cleanup.
- Threading considerations.
- Lifecycle awareness.
- Logging without exposing sensitive dialogue unnecessarily.
- Unit tests.
- Documented limitations.

Never claim that a feature works simply because its source file exists.

---

# 4. TARGET ARCHITECTURE

Use this architecture unless the existing repository provides a demonstrably better compatible solution.

## Android

- Kotlin.
- Android SDK.
- Jetpack Compose.
- Material 3.
- Kotlin Coroutines.
- Lifecycle-aware components.
- DataStore for settings.
- AndroidX testing.
- MediaProjection.
- WindowManager overlays.

## Rust

Create or maintain:

rust-core/

Suggested dependencies:

- jni.
- serde.
- serde_json.
- regex.
- thiserror.
- reqwest with appropriate TLS support.
- sha2.
- rusqlite with a verified Android-compatible build configuration.

Choose dependency versions compatible with the project's MSRV and Android targets.

Do not add dependencies unnecessarily.

## Supported architectures

Primary:

- arm64-v8a.

CI compatibility:

- x86_64 emulator builds.

Use cargo-ndk to compile native libraries.

Ensure JNI library naming and Kotlin package declarations match exactly.

---

# 5. RUST CORE IMPLEMENTATION

Build a real Rust library.

Expected structure:

rust-core/\
├── Cargo.toml\
└── src/\
├── lib.rs\
├── error.rs\
├── config.rs\
├── ocr/\
│   ├── mod.rs\
│   └── preprocess.rs\
├── pipeline/\
│   ├── mod.rs\
│   ├── normalize.rs\
│   ├── dedupe.rs\
│   ├── placeholder.rs\
│   └── cache.rs\
└── translator/\
├── mod.rs\
├── offline.rs\
└── online_free.rs

## 5.1 JNI interface

Implement and document the JNI interface:

- nativeInit
- nativeProcessFrame
- nativeProcessText
- nativeSetConfig
- nativeClearCache
- nativeShutdown

Use a consistent package and symbol naming convention.

Requirements:

- Validate incoming data.
- Handle invalid dimensions.
- Prevent invalid buffer access.
- Avoid blocking the Android main thread.
- Avoid retaining unnecessary JNI references.
- Handle concurrent requests safely.
- Return structured results and errors.
- Support deterministic shutdown.

Use an explicit result contract rather than returning ambiguous strings.

## 5.2 OCR preprocessing

Implement real image preprocessing.

Required capabilities:

- RGBA to grayscale conversion.
- Contrast enhancement.
- Adaptive thresholding.
- Automatic polarity detection.
- Light-on-dark text handling.
- Border padding.
- Invalid buffer detection.
- Dimension validation.

IMPORTANT:

Image preprocessing is NOT OCR.

Integrate an actual OCR engine through a supported Android-compatible implementation.

Evaluate practical options such as:

- Google ML Kit Text Recognition for Japanese and supported Chinese scripts.
- An appropriate offline Tesseract-based implementation.
- Another genuinely compatible on-device OCR engine.

Keep the OCR engine behind a replaceable interface.

Do not fabricate OCR functionality inside preprocess.rs.

Do not send captured screenshots to external services without explicit user consent.

## 5.3 Text normalization

Implement:

- Whitespace normalization.
- Newline cleanup.
- Repeated punctuation handling.
- Japanese punctuation preservation.
- Simplified Chinese punctuation normalization.
- Traditional Chinese punctuation normalization.
- Unicode-safe processing.
- Vertical dialogue compatibility where applicable.

Never destroy meaningful Japanese or Chinese formatting.

## 5.4 Intelligent deduplication

Implement edit-distance-based similarity detection.

Requirements:

- Levenshtein distance.
- Similarity threshold.
- Time-based debounce.
- Typewriter animation detection.
- Stable dialogue detection.
- Duplicate frame suppression.
- Configurable thresholds.
- Per-session state isolation.

The algorithm must distinguish between:

1. An unchanged dialogue line.
2. An incomplete typewriter animation.
3. A completed dialogue line.
4. A genuinely new dialogue line.

Do not translate every intermediate frame.

Provide unit tests for all four scenarios.

## 5.5 Placeholder protection

Protect game-specific control codes and variables.

Examples:

- {player}
- {name}
- [character]
- %s
- %d
- ${variable}
- Ruby/furigana markers.
- Inline formatting tags.
- Engine-specific control sequences.

Requirements:

- Detect placeholders.
- Generate collision-resistant temporary identifiers.
- Preserve original values.
- Restore placeholders after translation.
- Handle repeated placeholders.
- Handle malformed tags safely.

Never silently lose game formatting codes.

## 5.6 Persistent cache

Implement persistent SQLite caching.

Cache key must account for:

- Original text.
- Source language.
- Target language.
- Translation backend/model identity.
- Relevant translation configuration.

Requirements:

- Cache hit.
- Cache miss.
- Cache invalidation.
- Database error recovery.
- Safe concurrent access.
- Cache size management.
- Clear-cache support.

Repeated backlog dialogue should return immediately when a valid cached translation exists.

## 5.7 Translation abstraction

Define a Translator trait.

Implement:

A. OfflineTranslator

B. FreeOnlineTranslator

C. TranslationRouter

The router must support:

- Selected backend.
- Offline-first mode.
- Online-first mode.
- Automatic fallback.
- Network failure recovery.
- Timeout.
- Retry with exponential backoff.
- Request cancellation.
- Translation caching.

Do not silently switch to an unintended backend.

## 5.8 Offline model engine

This module must be genuinely executable.

Evaluate an Android-compatible ONNX Runtime integration.

Requirements:

- Model metadata.
- Tokenizer integration.
- Model loading.
- Input/output tensor validation.
- Inference execution.
- Memory management.
- Language-pair compatibility.
- Model checksum verification.
- Model version management.

Do not claim that Marian, OPUS-MT, or NLLB works merely because a model filename exists.

Only advertise language pairs that have an actual compatible model and tokenizer.

If a complete translation runtime cannot yet be implemented, expose a clearly documented interface and mark the feature as unavailable.

Do not ship fake translations.

## 5.9 Free online translation

Implement configurable legitimate translation endpoints.

Primary candidate:

- User-configured LibreTranslate-compatible instances.

Requirements:

- Configurable server URL.
- HTTPS preferred.
- Connection timeout.
- Read timeout.
- Retry backoff.
- HTTP status validation.
- JSON validation.
- Error reporting.
- Request cancellation.
- User-visible privacy disclosure.

Do not assume public instances will remain available.

Do not hardcode unreliable public servers as guaranteed production infrastructure.

---

# 6. ANDROID APPLICATION

Expected package:

com.dmaswinata.komolens

Suggested structure:

app/src/main/java/com/dmaswinata/komolens/

├── MainActivity.kt\
├── bridge/\
│   └── KomoCoreBridge.kt\
├── capture/\
│   ├── ScreenCaptureService.kt\
│   ├── RegionSelectorView\.kt\
│   └── HookBridge.kt\
├── compat/\
│   └── TyranorWatcher.kt\
├── overlay/\
│   ├── FloatingBubbleService.kt\
│   └── SubtitleOverlayView\.kt\
├── ui/\
│   ├── SettingsScreen.kt\
│   ├── ModelManagerScreen.kt\
│   └── components/\
├── data/\
├── domain/\
└── util/

## 6.1 Main dashboard

Create a polished Jetpack Compose interface.

Dashboard features:

- Start translation.
- Pause translation.
- Current translation mode.
- Source language.
- Target language.
- Translation engine.
- OCR status.
- Overlay permission status.
- Model availability.
- Tyranor session status.
- Quick settings.

Supported source languages:

- Japanese (ja).
- Simplified Chinese (zh-Hans).
- Traditional Chinese (zh-Hant).

Allow configurable target languages.

Use clean navigation and persistent settings.

## 6.2 MediaProjection service

Implement an actual screen capture service.

Requirements:

- Correct user permission flow.
- Foreground service notification.
- Android-version-specific permission handling.
- Efficient frame acquisition.
- Configurable capture interval.
- Region cropping.
- Backpressure control.
- Frame throttling.
- Proper VirtualDisplay/ImageReader cleanup.
- Stop on permission revocation.
- Lifecycle-safe shutdown.

Never process every screen frame unnecessarily.

Avoid creating multiple simultaneous capture pipelines.

## 6.3 Region selector

Implement an interactive dialogue selection region.

Features:

- Drag.
- Resize.
- Save coordinates.
- Restore previous selection.
- Per-game presets.
- Screen orientation changes.
- Coordinate normalization.

Persist coordinates in normalized screen space so they remain useful after resolution changes.

## 6.4 HookBridge

Implement supported direct text acquisition methods.

Separate:

- Clipboard listener.
- Optional AccessibilityService.
- Explicit external integration interface.

IMPORTANT:

Android applications cannot universally access another application's private internal text.

Do not promise unrestricted Tyranor text hooking.

Do not use unauthorized process injection, hidden APIs, or security bypasses.

Require appropriate user permissions and provide clear explanations.

Avoid clipboard polling that unnecessarily exposes unrelated user data.

## 6.5 TyranorWatcher

Implement session detection using supported Android APIs.

Requirements:

- Configurable package identifiers.
- Foreground app detection where permitted.
- Session state.
- Start/pause behavior.
- Safe fallback when detection is unavailable.

Do not assume a package name without verifying the actual installed application.

Do not use intrusive monitoring.

## 6.6 Floating bubble

Create a compact draggable control bubble.

Features:

- Start/pause.
- Open region selector.
- Copy translated text.
- Show/hide subtitles.
- Open settings.

Requirements:

- Smooth movement.
- Edge snapping.
- Safe touch handling.
- Correct overlay permissions.
- Proper service shutdown.

## 6.7 Subtitle overlay

Implement a click-through subtitle window.

Requirements:

- FLAG_NOT_FOCUSABLE.
- Appropriate FLAG_NOT_TOUCHABLE behavior when locked.
- Correct overlay window type.
- Configurable font size.
- Background opacity.
- Text color.
- Border and shadow.
- Translation text wrapping.
- Furigana/pinyin display option.
- Safe screen positioning.

Ensure the overlay never blocks game input unintentionally.

## 6.8 Settings

Create a complete settings system.

Sections:

- General.
- Languages.
- Translation engines.
- OCR.
- Overlay.
- Capture.
- Performance.
- Model management.
- Privacy.
- About.

Persist settings using DataStore.

Provide sensible defaults.

Do not place all controls in one excessively long screen.

## 6.9 Model manager

Implement:

- Model list.
- Model metadata.
- Download progress.
- Download cancellation.
- SHA-256 verification.
- Storage usage.
- Model compatibility.
- Delete model.
- Failed download recovery.

Never execute an unverified downloaded binary.

Verify model integrity before loading.

---

# 7. APPLICATION ICON AND VISUAL ASSETS

Create a consistent KomoLens mascot.

Visual direction:

- Cute chibi lens mascot.
- Cat ears.
- Smart glasses/magnifying lens.
- Sakura pink.
- Cream.
- Soft slate blue.
- Dark navy accents.
- Kaomoji-inspired expression.

Reference expression:

(˵ •̀ ᴗ - ˵ ) ✧

Create:

- assets/logo.svg
- web/assets/logo.svg
- app/src/main/res/drawable/ic_launcher_background.xml
- app/src/main/res/drawable/ic_launcher_foreground.xml
- app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml

Also create appropriate PNG exports.

Requirements:

- Proper Android adaptive icon safe zone.
- Valid SVG.
- Transparent foreground where appropriate.
- Consistent branding.
- No missing image references.

---

# 8. LANDING WEBSITE

Create a static GitHub Pages-compatible website.

Directory:

web/\
├── index.html\
├── styles.css\
├── app.js\
└── assets/\
└── logo.svg

Use:

- HTML5.
- CSS3.
- Vanilla JavaScript.
- Responsive layouts.
- Accessible semantic markup.

## Visual direction

Cozy Modern Pastel Glassmorphism.

Light theme:

- Pastel cream.
- Sakura pink.
- Soft lavender.
- Slate accents.

Dark theme:

- Midnight navy.
- Muted purple.
- Soft pink highlights.

Implement:

- Smooth scroll.
- IntersectionObserver reveals.
- Subtle floating animation.
- Responsive navigation.
- Theme toggle.
- Interactive architecture diagram.
- Mobile-friendly layout.

## Website sections

1. Hero.
2. Product preview.
3. Features.
4. OCR vs Hook comparison.
5. Kotlin + Rust architecture.
6. Offline/Online translation.
7. Tyranor Next compatibility.
8. Download.
9. FAQ.
10. Footer.

Create a simulated Japanese/Chinese dialogue translation preview.

The simulation must be clearly identified as a demonstration, not a real translation engine.

## GitHub Releases integration

Use:

[https://api.github.com/repos/dmaswinata/KomoLens/releases/latest](https://api.github.com/repos/dmaswinata/KomoLens/releases/latest)

Requirements:

- Fetch latest release.
- Find signed APK asset.
- Display version.
- Display release date.
- Provide download link.
- Handle no-release state.
- Handle API rate limits.
- Handle network failures.
- Never invent a download URL.

---

# 9. CI/CD AND RELEASE ENGINEERING

Create:

.github/workflows/build_apk.yml

Do not leave conflicting legacy workflows enabled.

## 9.1 Triggers

- Push to main.
- Pull requests targeting main.
- Manual workflow dispatch.

Separate validation from release publishing.

Pull requests must NEVER publish official releases or create release tags.

## 9.2 Quality gate

Before building the APK, run:

Rust:

cargo fmt --check

cargo clippy --all-targets -- -D warnings

cargo test --all-targets

Android:

./gradlew testDebugUnitTest lintDebug

Do not ignore failures.

Do not use continue-on-error to conceal broken tests.

## 9.3 Rust Android build

Install:

- Rust stable.
- aarch64-linux-android target.
- x86_64-linux-android target.
- Android NDK.
- cargo-ndk.

Build:

arm64-v8a

and prepare x86_64 when supported by the project.

Output:

app/src/main/jniLibs/arm64-v8a/libkomolens_core.so

Validate that the generated library exists before Gradle compilation.

## 9.4 APK build

Build:

- Debug APK for validation.
- Release APK for official publication.

Use reproducible version information.

Never report a successful build unless the APK artifact actually exists.

## 9.5 Secure signing

Use GitHub Secrets:

- KEYSTORE_BASE64
- KEY_STORE_PASSWORD
- KEY_ALIAS
- KEY_PASSWORD

KEY_PASSWORD may fall back to KEY_STORE_PASSWORD.

Requirements:

- Decode keystore into a temporary location.
- Never print secrets.
- Configure Gradle signing.
- Sign release APK.
- Verify using apksigner.
- Remove temporary keystore files.
- Fail safely if required secrets are unavailable.

For pull requests and unconfigured environments, allow unsigned validation builds without publishing them as official signed releases.

## 9.6 Dynamic versioning

Use a configurable project phase.

Example:

PHASE=1

Commit count on main: 2

Version:

0.102

Commit count on main: 12

Version:

0.112

Use:

0.\<phase>\<commit_count_padded>

Ensure versionCode is a monotonically increasing integer.

Do not rely on a version formula that can produce duplicate versionCodes.

Account for:

- Shallow Git clones.
- Fetching full history.
- Existing Git tags.
- Concurrent workflow runs.
- Release retries.

Calculate the version deterministically.

## 9.7 Automatic release

Only on successful push builds to main:

1. Calculate version.
2. Build signed APK.
3. Verify signature.
4. Generate release notes.
5. Create Git tag.
6. Publish GitHub Release.
7. Upload signed APK.

Artifact name:

KomoLens-v0.1xx-signed.apk

Use softprops/action-gh-release or an equivalent maintained release action.

Prevent duplicate tags and accidental release overwrites.

Use least-privilege workflow permissions.

Do not expose signing secrets to untrusted pull-request code.

---

# 10. README AND DOCUMENTATION

Update README.md after implementation.

The top section must contain:

\<p align="center">   \<img src="assets/logo.svg" width="140" alt="KomoLens Logo" /> \</p>

Include:

- Project description.
- GitHub Actions badge.
- Latest release badge.
- Feature overview.
- Architecture.
- Installation.
- Build instructions.
- Translation engine requirements.
- Model compatibility.
- Permissions.
- Privacy.
- Known limitations.
- Roadmap.
- Development instructions.

Create:

docs/architecture.md

Document:

1. MediaProjection flow.
2. OCR engine integration.
3. Kotlin-to-Rust JNI communication.
4. Text processing pipeline.
5. Translation router.
6. Offline model inference.
7. Online translation.
8. Cache flow.
9. Overlay rendering.
10. Lifecycle and cleanup.

### AI development disclosure

Describe AI involvement accurately.

If the project is genuinely generated entirely by AI, that claim may be included only after verifying the actual development history.

Do not fabricate authorship or claim that unverified components are AI-generated.

Explicitly state that runtime translation does not depend on paid AI APIs.

---

# 11. AUTOMATED TESTING

Tests must validate behavior, not merely compile source files.

## Rust tests

Preprocessing:

- RGBA validation.
- Grayscale conversion.
- Contrast handling.
- Inversion.
- Padding.
- Invalid dimensions.

Normalization:

- Japanese.
- Simplified Chinese.
- Traditional Chinese.
- Unicode edge cases.
- Newline handling.

Deduplication:

- Exact duplicate.
- Near duplicate.
- Typewriter sequence.
- Completed dialogue.
- New dialogue.

Placeholder:

- Repeated placeholders.
- Nested tags.
- Missing markers.
- Restoration.
- Malformed input.

Cache:

- Cache hit.
- Cache miss.
- Language isolation.
- Backend isolation.
- Invalidation.

Translator:

- Backend selection.
- Offline fallback.
- Network failure.
- Timeout.
- Malformed responses.

## Kotlin tests

Test:

- Configuration persistence.
- Language selection.
- Region coordinate conversion.
- Region persistence.
- JNI wrapper validation.
- Translation state transitions.
- Service lifecycle state.
- Model metadata validation.

Use Robolectric or Android instrumentation tests where necessary.

Never create fake tests that always return success.

---

# 12. IMPLEMENTATION PHASES

Do not attempt to implement every subsystem in one uncontrolled change.

Work in the following order.

## Phase A — Foundation

# - Audit repository. - DONE
# - Set up Gradl - DONEe.
# - Set up Rust. - DONE
# - Define JNI contract. - DONE
# - Create project structure. - DONE
# - Add mascot assets. - DONE
# - Create basic Compose dashboard. - DONE
# - Establish CI validation. - DONE

Acceptance criteria:

- Gradle configuration resolves.
- Rust compiles.
- JNI library builds.
- Basic APK builds.
- Initial unit tests pass.

## Phase B — Rust pipeline

- Normalization.
- Deduplication.
- Placeholder protection.
- Persistent cache.
- Translation router.

Acceptance criteria:

- All Rust tests pass.
- No clippy warnings.
- No placeholder corruption.
- Cache behavior verified.

## Phase C — OCR and capture

- MediaProjection.
- OCR engine.
- Region selector.
- Frame throttling.
- Image preprocessing.
- Subtitle overlay.

Acceptance criteria:

- Actual Japanese text extraction.
- Actual supported Chinese text extraction.
- Correct region cropping.
- No uncontrolled frame accumulation.
- Correct overlay touch behavior.

## Phase D — Translation

- Offline model runtime.
- Model manager.
- Online free backend.
- Backend fallback.
- Translation caching.

Acceptance criteria:

- At least one real offline language-pair inference works.
- At least one legitimate online backend works.
- Unsupported language pairs are rejected clearly.
- No fake translation results.

## Phase E — Tyranor integration

- Session detection.
- Supported text acquisition.
- Automatic translation state.
- Dialogue history.
- Game-specific configuration.

Acceptance criteria:

- Tested on an actual Tyranor Next session.
- No false claims about inaccessible private text.
- Stable OCR and overlay behavior.

## Phase F — UI and website

- Complete settings.
- Model manager.
- Visual polish.
- Website.
- GitHub Pages configuration.
- Accessibility improvements.

Acceptance criteria:

- Responsive website.
- Working theme toggle.
- Working release download integration.
- No broken assets or navigation.

## Phase G — Release

- Full tests.
- Lint.
- Rust cross-compilation.
- APK assembly.
- Signing.
- Signature verification.
- Automatic release.

Acceptance criteria:

- Successful CI.
- Real signed APK.
- Verified signature.
- Correct release tag.
- Working release download.

---

# 13. WORKING RULES FOR THE CODING AGENT

These instructions are mandatory.

1. Work directly on the repository.
2. Do not stop after writing a plan.
3. Do not create empty placeholder implementations.
4. Do not replace actual functionality with mock results.
5. Do not claim compilation succeeded without executing the build.
6. Do not suppress warnings to make CI green.
7. Do not delete working features without justification.
8. Do not modify unrelated files unnecessarily.
9. Keep changes modular and reviewable.
10. Preserve existing architecture decisions unless there is a technical reason to migrate.
11. Never expose signing credentials.
12. Never commit generated secrets or keystores.
13. Never silently downgrade functionality.
14. Document anything that cannot yet be implemented.
15. Update the roadmap based on actual completion.

If you encounter an unavailable dependency, unsupported Android API, incompatible model, or missing external service:

- Explain the actual limitation.
- Investigate alternatives.
- Implement a compatible solution where possible.
- Mark unfinished functionality accurately.

Do not pretend that an unfinished feature is production-ready.

---

# 14. FINAL DELIVERY REPORT

At the end of implementation, provide a concise engineering report.

Include:

### Repository changes

- Files created.
- Files modified.
- Files removed.
- Architecture changes.

### Build results

| Validation         | Result                |
| ------------------ | --------------------- |
| cargo fmt          | PASS/FAIL             |
| cargo clippy       | PASS/FAIL             |
| cargo test         | PASS/FAIL             |
| Gradle unit tests  | PASS/FAIL             |
| Android lint       | PASS/FAIL             |
| Rust Android build | PASS/FAIL             |
| Debug APK          | PASS/FAIL             |
| Release APK        | PASS/FAIL             |
| APK signature      | VERIFIED/NOT VERIFIED |

### Feature completion

For each major subsystem, identify:

- Implemented.
- Tested.
- Partially implemented.
- Not implemented.

### Known issues

List real outstanding problems.

### Release information

Provide:

- Version.
- VersionCode.
- Git commit.
- Git tag.
- GitHub Release URL.
- APK artifact URL.
- Signature verification result.

### Final rule

Do not mark KomoLens as complete merely because the requested directory structure exists.

KomoLens is complete only when its core functionality is implemented, its tests pass, its Android build succeeds, and its release process is verifiable.

**Your objective is a working Android application, not an impressive collection of source files.**
