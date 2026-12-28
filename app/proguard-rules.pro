# Preserve KomoLens JNI entry points called from Rust
-keepclasseswithmembernames class com.dmaswinata.komolens.bridge.KomoCoreBridge {
    native <methods>;
}

# Preserve ML Kit text recognition classes
-keep class com.google.mlkit.vision.text.** { *; }
