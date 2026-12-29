package com.dmaswinata.komolens.bridge

import org.json.JSONObject

/**
 * Kotlin boundary for the Rust pipeline.
 *
 * Native methods are synchronous. Call processText from a worker thread, never
 * from Compose or the Android main thread. Rust returns a structured JSON
 * envelope; errors remain visible to the caller instead of being mistaken for
 * translated text.
 */
object KomoCoreBridge {
    init {
        System.loadLibrary("komolens_core")
    }

    @JvmStatic
    private external fun nativeInit(configJson: String): String

    @JvmStatic
    private external fun nativeProcessText(text: String, timestampMs: Long): String

    @JvmStatic
    private external fun nativeSetConfig(configJson: String): String

    @JvmStatic
    private external fun nativeClearCache(): String

    @JvmStatic
    private external fun nativeShutdown(): String

    fun initialize(source: String, target: String, cachePath: String): JSONObject {
        val config = JSONObject()
            .put("source_language", source)
            .put("target_language", target)
            .put("backend_mode", "offline_first")
            .put("ocr_enabled", true)
            .put("placeholder_protection", true)
            .put("cache_db_path", cachePath)
        return JSONObject(nativeInit(config.toString()))
    }

    fun processText(text: String, timestampMs: Long): JSONObject {
        require(text.isNotBlank()) { "Text must not be blank" }
        return JSONObject(nativeProcessText(text, timestampMs.coerceAtLeast(0L)))
    }

    fun updateConfig(source: String, target: String): JSONObject {
        val config = JSONObject()
            .put("source_language", source)
            .put("target_language", target)
            .put("backend_mode", "offline_first")
            .put("ocr_enabled", true)
            .put("placeholder_protection", true)
        return JSONObject(nativeSetConfig(config.toString()))
    }

    fun clearCache(): JSONObject = JSONObject(nativeClearCache())

    fun shutdown(): JSONObject = JSONObject(nativeShutdown())
}
