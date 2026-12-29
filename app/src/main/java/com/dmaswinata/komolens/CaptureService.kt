package com.dmaswinata.komolens

import android.app.*
import android.content.Intent
import android.content.pm.ServiceInfo
import android.content.res.Configuration
import android.graphics.*
import android.graphics.drawable.GradientDrawable
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.ImageReader
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.*
import com.dmaswinata.komolens.bridge.KomoCoreBridge
import android.util.DisplayMetrics
import android.view.*
import android.widget.TextView
import com.google.mlkit.nl.translate.Translation
import com.google.mlkit.nl.translate.Translator
import com.google.mlkit.nl.translate.TranslatorOptions
import com.google.mlkit.vision.common.InputImage
import com.google.mlkit.vision.text.TextRecognition
import com.google.mlkit.vision.text.TextRecognizer
import com.google.mlkit.vision.text.chinese.ChineseTextRecognizerOptions
import com.google.mlkit.vision.text.japanese.JapaneseTextRecognizerOptions
import com.google.mlkit.vision.text.latin.TextRecognizerOptions
import kotlin.math.abs

class CaptureService : Service() {
    private var projection: MediaProjection? = null
    private var display: VirtualDisplay? = null
    private var reader: ImageReader? = null
    private var recognizer: TextRecognizer? = null
    private var translator: Translator? = null
    private var bubble: TextView? = null
    private var card: TextView? = null
    private var bottomOnly = true
    private var busy = false
    private val main = Handler(Looper.getMainLooper())
    private val windows by lazy { getSystemService(WindowManager::class.java) }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (projection != null) return START_NOT_STICKY
        val data: Intent? = intent?.getParcelableExtra("data")
        if (intent == null || data == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        goForeground()
        val source = intent.getStringExtra("source") ?: "ja"
        val target = intent.getStringExtra("target") ?: "id"
        val rustSource = if (source == "zh") "zh-Hans" else source
        val coreInit = runCatching { KomoCoreBridge.initialize(rustSource, target, java.io.File(filesDir, "komolens-cache.db").absolutePath) }.getOrElse { stopSelf(); return START_NOT_STICKY }
        if (!coreInit.optBoolean("ok", false)) { stopSelf(); return START_NOT_STICKY }
        bottomOnly = intent.getBooleanExtra("bottomOnly", true)
        serviceOpacity = intent.getFloatExtra("overlayOpacity", 0.92f).coerceIn(0.25f, 1f)
        recognizer = when (source) {
            "ja" -> TextRecognition.getClient(JapaneseTextRecognizerOptions.Builder().build())
            "zh", "zh-Hans", "zh-Hant" -> TextRecognition.getClient(ChineseTextRecognizerOptions.Builder().build())
            else -> TextRecognition.getClient(TextRecognizerOptions.DEFAULT_OPTIONS)
        }
        val mlKitSource = if (source == "zh-Hans" || source == "zh-Hant") "zh" else source
        translator = Translation.getClient(
            TranslatorOptions.Builder().setSourceLanguage(mlKitSource).setTargetLanguage(target).build()
        )
        val manager = getSystemService(MediaProjectionManager::class.java)
        val p = manager.getMediaProjection(intent.getIntExtra("code", Activity.RESULT_CANCELED), data)
        if (p == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        projection = p
        p.registerCallback(object : MediaProjection.Callback() {
            override fun onStop() = stopSelf()
        }, main)
        val m = metrics()
        val r = newReader(m)
        display = p.createVirtualDisplay(
            "komolens", m.widthPixels, m.heightPixels, m.densityDpi,
            DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, r.surface, null, main
        )
        showOverlay()
        return START_NOT_STICKY
    }

    private fun goForeground() {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel("capture", "KomoLens", NotificationManager.IMPORTANCE_LOW)
        )
        val note = Notification.Builder(this, "capture")
            .setSmallIcon(R.drawable.ic_launcher_foreground)
            .setContentTitle("KomoLens aktif")
            .setContentText("Tahan tombol 訳 untuk berhenti")
            .build()
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(1, note, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION)
        } else {
            startForeground(1, note)
        }
    }

    @Suppress("DEPRECATION")
    private fun metrics() = DisplayMetrics().also { windows.defaultDisplay.getRealMetrics(it) }

    private fun newReader(m: DisplayMetrics): ImageReader =
        ImageReader.newInstance(m.widthPixels, m.heightPixels, PixelFormat.RGBA_8888, 3)
            .also { reader = it }

    // Games usually rotate to landscape, so the capture surface has to follow.
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        val d = display ?: return
        val old = reader
        val m = metrics()
        val r = newReader(m)
        d.resize(m.widthPixels, m.heightPixels, m.densityDpi)
        d.surface = r.surface
        old?.close()
    }

    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()

    private fun rounded(color: Int, radius: Int) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = dp(radius).toFloat()
        setStroke(dp(2), Color.parseColor("#FF9FB5"))
    }

    private fun params(w: Int, h: Int) = WindowManager.LayoutParams(
        w, h, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
        WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE, PixelFormat.TRANSLUCENT
    )

    private fun intentOpacity(): Float = serviceOpacity

    private var serviceOpacity: Float = 0.92f

    private fun showOverlay() {
        val text = TextView(this).apply {
            setTextColor(Color.WHITE)
            textSize = 16f
            maxWidth = dp(320)
            setPadding(dp(16), dp(12), dp(16), dp(12))
            background = rounded(Color.parseColor("#E62C2438"), 18)
            visibility = View.GONE
        }
        text.alpha = intentOpacity().coerceIn(0.25f, 1f)
        val cardParams = params(dp(320), -2).apply {
            gravity = Gravity.TOP or Gravity.START
            x = dp(16)
            y = dp(72)
        }
        var cardDownX = 0f
        var cardDownY = 0f
        var cardStartX = cardParams.x
        var cardStartY = cardParams.y
        var cardMoved = false
        text.setOnTouchListener { view, event ->
            when (event.action) {
                MotionEvent.ACTION_DOWN -> {
                    cardDownX = event.rawX
                    cardDownY = event.rawY
                    cardStartX = cardParams.x
                    cardStartY = cardParams.y
                    cardMoved = false
                    true
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = event.rawX - cardDownX
                    val dy = event.rawY - cardDownY
                    if (abs(dx) > dp(5) || abs(dy) > dp(5)) cardMoved = true
                    if (cardMoved) {
                        cardParams.x = (cardStartX + dx).toInt().coerceAtLeast(0)
                        cardParams.y = (cardStartY + dy).toInt().coerceAtLeast(0)
                        windows.updateViewLayout(view, cardParams)
                    }
                    true
                }
                MotionEvent.ACTION_UP -> {
                    if (!cardMoved) view.visibility = View.GONE
                    true
                }
                MotionEvent.ACTION_CANCEL -> true
                else -> false
            }
        }
        windows.addView(text, cardParams)
        card = text

        val button = TextView(this).apply {
            this.text = "訳"
            textSize = 22f
            gravity = Gravity.CENTER
            setTextColor(Color.parseColor("#4A3B52"))
            background = rounded(Color.parseColor("#FFC8D7"), 28)
        }
        val lp = params(dp(56), dp(56)).apply {
            gravity = Gravity.TOP or Gravity.START
            x = dp(8)
            y = dp(120)
        }
        var downX = 0f
        var downY = 0f
        var startX = 0
        var startY = 0
        var moved = false
        val stop = Runnable { stopSelf() }
        button.setOnTouchListener { _, e ->
            when (e.action) {
                MotionEvent.ACTION_DOWN -> {
                    downX = e.rawX; downY = e.rawY; startX = lp.x; startY = lp.y; moved = false
                    main.postDelayed(stop, 900)
                }
                MotionEvent.ACTION_MOVE -> {
                    if (abs(e.rawX - downX) > dp(8) || abs(e.rawY - downY) > dp(8)) {
                        moved = true
                        main.removeCallbacks(stop)
                        lp.x = startX + (e.rawX - downX).toInt()
                        lp.y = startY + (e.rawY - downY).toInt()
                        windows.updateViewLayout(button, lp)
                    }
                }
                MotionEvent.ACTION_UP -> {
                    main.removeCallbacks(stop)
                    if (!moved) translateScreen()
                }
                MotionEvent.ACTION_CANCEL -> main.removeCallbacks(stop)
            }
            true
        }
        windows.addView(button, lp)
        bubble = button
    }

    private fun translateScreen() {
        if (busy) return
        busy = true
        reader?.acquireLatestImage()?.close()
        bubble?.visibility = View.INVISIBLE
        card?.visibility = View.GONE
        main.postDelayed({
            val shot = grab()
            bubble?.visibility = View.VISIBLE
            if (shot == null) show("Layar belum tertangkap, coba ketuk lagi.") else recognize(shot)
        }, 350)
    }

    private fun grab(): Bitmap? {
        val image = reader?.acquireLatestImage() ?: return null
        return image.use {
            val plane = it.planes[0]
            val full = Bitmap.createBitmap(
                plane.rowStride / plane.pixelStride, it.height, Bitmap.Config.ARGB_8888
            )
            full.copyPixelsFromBuffer(plane.buffer)
            val top = if (bottomOnly) it.height * 55 / 100 else 0
            Bitmap.createBitmap(full, 0, top, it.width, it.height - top)
        }
    }

    private fun recognize(shot: Bitmap) {
        val ocr = recognizer ?: return
        val tr = translator ?: return
        show("Membaca teks…", done = false)
        ocr.process(InputImage.fromBitmap(shot, 0))
            .addOnSuccessListener { result ->
                val recognizedText = result.textBlocks.joinToString("\n") { it.text }
                if (recognizedText.isBlank()) {
                    show("Tidak ada teks. Coba ubah area OCR.")
                } else {
                    Thread({
                        val pipeline = runCatching {
                            KomoCoreBridge.processText(recognizedText, SystemClock.elapsedRealtime())
                        }.getOrNull()
                        main.post {
                            if (pipeline == null) {
                                show("Rust text pipeline unavailable. Check the installed native library.")
                                return@post
                            }
                            if (pipeline.optString("status") == "skipped_unchanged") {
                                show("Dialog belum berubah.", done = true)
                                return@post
                            }
                            val normalized = pipeline.optString("normalized_text", recognizedText)
                                .takeIf { it.isNotBlank() } ?: recognizedText
                            show("Menerjemahkan…", done = false)
                            tr.downloadModelIfNeeded()
                                .onSuccessTask { tr.translate(normalized) }
                                .addOnSuccessListener { show(it) }
                                .addOnFailureListener { show("Gagal menerjemahkan: " + it.message) }
                        }
                    }, "KomoLens-Rust-Pipeline").start()
                }
            }
            .addOnFailureListener { show("OCR gagal: ${it.message}") }
    }

    private fun show(message: String, done: Boolean = true) {
        card?.text = message
        card?.visibility = View.VISIBLE
        if (done) busy = false
    }

    override fun onDestroy() {
        main.removeCallbacksAndMessages(null)
        bubble?.let { windows.removeView(it) }
        card?.let { windows.removeView(it) }
        bubble = null
        card = null
        display?.release()
        projection?.stop()
        reader?.close()
        recognizer?.close()
        translator?.close()
        runCatching { KomoCoreBridge.shutdown() }
        super.onDestroy()
    }
}
