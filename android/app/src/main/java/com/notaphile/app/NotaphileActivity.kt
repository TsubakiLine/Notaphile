package com.notaphile.app

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ImageDecoder
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.text.InputType
import android.view.MotionEvent
import android.view.inputmethod.EditorInfo
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.Keep
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.google.androidgamesdk.GameActivity
import java.io.File
import java.nio.ByteBuffer

class NotaphileActivity : GameActivity() {

    companion object {
        private const val FLOAT_STRIDE = 9
        private const val FLAG_IS_HISTORICAL = 0x10000
        private const val MAX_PDF_IMPORT_BYTES = 128 * 1024 * 1024
        private const val MAX_PDF_RENDER_DIM = 4096
        private const val MAX_PDF_RENDER_PIXELS = 16_777_216L
        private const val EXPORT_CACHE_MAX_AGE_MS = 600_000L
        private const val EXPORT_CACHE_MAX_FILES = 3

        init {
            System.loadLibrary("c++_shared")
            System.loadLibrary("notaphile")
        }

        @JvmStatic
        external fun nativePushMotionBatch(
            floats: FloatArray,
            timestampsUs: LongArray,
            count: Int
        )

        @JvmStatic
        external fun nativeSetDisplayMetrics(density: Float, refreshRateHz: Float)

        @JvmStatic
        external fun nativeOnImagePicked(bytes: ByteArray)

        @JvmStatic
        external fun nativeOnTranscriptSegment(text: String, isFinal: Boolean)

        @JvmStatic
        external fun nativeOnPdfPicked(bytes: ByteArray, fileName: String)
    }

    private var floatBuf = FloatArray(FLOAT_STRIDE * 256)
    private var timeBuf = LongArray(256)
    private var pendingExportBytes: ByteArray? = null

    private val openImageLauncher =
        registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
            if (uri != null) {
                try {
                    val src = ImageDecoder.createSource(contentResolver, uri)
                    val bitmap = ImageDecoder.decodeBitmap(src) { decoder, info, _ ->
                        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                        val w = info.size.width
                        val h = info.size.height
                        val maxDim = maxOf(w, h)
                        if (maxDim > 1280) {
                            val scale = 1280.0f / maxDim.toFloat()
                            decoder.setTargetSize(
                                (w * scale).toInt().coerceAtLeast(1),
                                (h * scale).toInt().coerceAtLeast(1)
                            )
                        }
                    }
                    try {
                        val baos = java.io.ByteArrayOutputStream()
                        bitmap.compress(Bitmap.CompressFormat.PNG, 100, baos)
                        val pngBytes = baos.toByteArray()
                        if (pngBytes.isNotEmpty()) {
                            nativeOnImagePicked(pngBytes)
                        }
                    } finally {
                        bitmap.recycle()
                    }
                } catch (t: Throwable) {
                    android.util.Log.e("NotaphileActivity", "Image import failed", t)
                }
            }
        }

    private val openPdfLauncher =
        registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
            if (uri != null) {
                try {
                    val fileName = resolveDisplayName(uri) ?: "Imported.pdf"
                    contentResolver.openInputStream(uri)?.use { stream ->
                        val bytes = readStreamBounded(stream, MAX_PDF_IMPORT_BYTES)
                        if (bytes == null) {
                            android.util.Log.w("NotaphileActivity", "PDF import rejected: exceeds max size")
                        } else if (bytes.isNotEmpty()) {
                            nativeOnPdfPicked(bytes, fileName)
                        }
                    }
                } catch (t: Throwable) {
                    android.util.Log.e("NotaphileActivity", "PDF import failed", t)
                }
            }
        }

    private fun readStreamBounded(stream: java.io.InputStream, maxBytes: Int): ByteArray? {
        val out = java.io.ByteArrayOutputStream()
        val buf = ByteArray(64 * 1024)
        var total = 0
        while (true) {
            val read = stream.read(buf)
            if (read <= 0) break
            total += read
            if (total > maxBytes) return null
            out.write(buf, 0, read)
        }
        return out.toByteArray()
    }

    private val createPdfLauncher =
        registerForActivityResult(ActivityResultContracts.CreateDocument("application/pdf")) { uri ->
            writePendingExportToUri(uri)
        }

    private val createPngLauncher =
        registerForActivityResult(ActivityResultContracts.CreateDocument("image/png")) { uri ->
            writePendingExportToUri(uri)
        }

    private fun resolveDisplayName(uri: Uri): String? {
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) {
                val idx = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0) return c.getString(idx)
            }
        }
        return null
    }

    private fun writePendingExportToUri(uri: Uri?) {
        val data = synchronized(this) {
            val tmp = pendingExportBytes
            pendingExportBytes = null
            tmp
        } ?: return
        if (uri == null) return
        try {
            contentResolver.openOutputStream(uri)?.use { out ->
                out.write(data)
                out.flush()
            }
        } catch (t: Throwable) {
            android.util.Log.e("NotaphileActivity", "Export save failed", t)
        }
    }

    @Keep
    fun requestPickImage() {
        runOnUiThread {
            openImageLauncher.launch(arrayOf("image/*"))
        }
    }

    @Keep
    fun copyTextToClipboard(text: String) {
        runOnUiThread {
            try {
                val cm = getSystemService(CLIPBOARD_SERVICE) as android.content.ClipboardManager
                cm.setPrimaryClip(android.content.ClipData.newPlainText("Transcript", text))
            } catch (e: Exception) {
                android.util.Log.w("NotaphileClipboard", "copy failed: ${e.message}")
            }
        }
    }

    private var speechRecognizer: SpeechRecognizer? = null
    @Volatile
    private var speechActive = false
    private var sttPipeRead: ParcelFileDescriptor? = null
    private var sttPipeWrite: java.io.OutputStream? = null
    private val sttExecutor = java.util.concurrent.Executors.newSingleThreadExecutor()

    private fun closeSttPipe() {
        try { sttPipeWrite?.close() } catch (_: Exception) {}
        try { sttPipeRead?.close() } catch (_: Exception) {}
        sttPipeWrite = null
        sttPipeRead = null
    }

    @Volatile
    private var sttRestarting = false

    @Keep
    fun pushSpeechPcmChunk(pcm16Le: ByteArray) {
        if (!speechActive || pcm16Le.isEmpty()) return
        val out = sttPipeWrite ?: return
        sttExecutor.execute {
            try {
                out.write(pcm16Le)
                out.flush()
            } catch (e: Exception) {
                if (speechActive && !sttRestarting) {
                    sttRestarting = true
                    android.util.Log.w("NotaphileSTT", "pipe write error (${e.message}), restarting")
                    runOnUiThread {
                        if (speechActive) {
                            restartSpeechListen()
                        }
                        sttRestarting = false
                    }
                }
            }
        }
    }

    @Keep
    fun startLiveSpeechRecognition() {
        runOnUiThread {
            if (!SpeechRecognizer.isRecognitionAvailable(this)) {
                android.util.Log.w("NotaphileSTT", "SpeechRecognizer not available on this device")
                return@runOnUiThread
            }
            speechActive = true
            sttRestarting = false
            if (speechRecognizer == null) {
                speechRecognizer = SpeechRecognizer.createSpeechRecognizer(this).apply {
                    setRecognitionListener(object : RecognitionListener {
                        override fun onReadyForSpeech(params: Bundle?) {}
                        override fun onBeginningOfSpeech() {}
                        override fun onRmsChanged(rmsdB: Float) {}
                        override fun onBufferReceived(buffer: ByteArray?) {}
                        override fun onEndOfSpeech() {}
                        override fun onEvent(eventType: Int, params: Bundle?) {}
                        override fun onError(error: Int) {
                            android.util.Log.w("NotaphileSTT", "SpeechRecognizer error=$error")
                            if (speechActive && (
                                    error == SpeechRecognizer.ERROR_NO_MATCH ||
                                    error == SpeechRecognizer.ERROR_SPEECH_TIMEOUT ||
                                    error == SpeechRecognizer.ERROR_RECOGNIZER_BUSY ||
                                    error == SpeechRecognizer.ERROR_AUDIO
                                )
                            ) {
                                window.decorView.postDelayed({ restartSpeechListen() }, 150L)
                            }
                        }
                        override fun onPartialResults(partialResults: Bundle?) {
                            val list = partialResults?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                            val text = list?.firstOrNull()?.trim().orEmpty()
                            if (text.isNotEmpty()) {
                                nativeOnTranscriptSegment(text, false)
                            }
                        }
                        override fun onSegmentResults(segmentResults: Bundle) {
                            val list = segmentResults.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                            val text = list?.firstOrNull()?.trim().orEmpty()
                            if (text.isNotEmpty()) {
                                nativeOnTranscriptSegment(text, true)
                            }
                        }
                        override fun onEndOfSegmentedSession() {
                            if (speechActive) {
                                window.decorView.postDelayed({ restartSpeechListen() }, 100L)
                            }
                        }
                        override fun onResults(results: Bundle?) {
                            val list = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                            val text = list?.firstOrNull()?.trim().orEmpty()
                            if (text.isNotEmpty()) {
                                nativeOnTranscriptSegment(text, true)
                            }
                            if (speechActive) {
                                window.decorView.postDelayed({ restartSpeechListen() }, 100L)
                            }
                        }
                    })
                }
            }
            restartSpeechListen()
        }
    }

    private fun restartSpeechListen() {
        if (!speechActive) return
        val sr = speechRecognizer ?: return
        val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, java.util.Locale.getDefault().toLanguageTag())
            putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            if (Build.VERSION.SDK_INT >= 33) {
                closeSttPipe()
                try {
                    val pipe = ParcelFileDescriptor.createPipe()
                    sttPipeRead = pipe[0]
                    sttPipeWrite = ParcelFileDescriptor.AutoCloseOutputStream(pipe[1])
                    putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE, pipe[0])
                    putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_CHANNEL_COUNT, 1)
                    putExtra(
                        RecognizerIntent.EXTRA_AUDIO_SOURCE_ENCODING,
                        android.media.AudioFormat.ENCODING_PCM_16BIT
                    )
                    putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_SAMPLING_RATE, 16000)
                    putExtra(
                        RecognizerIntent.EXTRA_SEGMENTED_SESSION,
                        RecognizerIntent.EXTRA_AUDIO_SOURCE
                    )
                } catch (e: Exception) {
                    android.util.Log.w("NotaphileSTT", "pipe create failed: ${e.message}")
                    closeSttPipe()
                }
            }
        }
        try {
            sr.startListening(intent)
        } catch (e: Exception) {
            android.util.Log.w("NotaphileSTT", "startListening failed: ${e.message}")
        }
    }

    @Keep
    fun stopLiveSpeechRecognition() {
        runOnUiThread {
            speechActive = false
            closeSttPipe()
            try {
                speechRecognizer?.stopListening()
                speechRecognizer?.cancel()
                speechRecognizer?.destroy()
            } catch (_: Exception) {
            }
            speechRecognizer = null
        }
    }

    override fun onDestroy() {
        stopLiveSpeechRecognition()
        super.onDestroy()
    }

    @Keep
    fun requestPickPdf() {
        runOnUiThread {
            openPdfLauncher.launch(arrayOf("application/pdf"))
        }
    }

    @Keep
    fun requestSaveExport(suggestedName: String, isPng: Boolean, bytes: ByteArray) {
        synchronized(this) {
            pendingExportBytes = bytes
        }
        runOnUiThread {
            if (isPng) {
                createPngLauncher.launch(suggestedName)
            } else {
                createPdfLauncher.launch(suggestedName)
            }
        }
    }

    @Keep
    fun shareExportedFile(fileName: String, mimeType: String, bytes: ByteArray) {
        try {
            val exportsDir = File(cacheDir, "exports").apply { mkdirs() }
            val canonicalDir = exportsDir.canonicalFile
            pruneExportCache(exportsDir)

            val rawName = File(fileName).name
            val cleaned = rawName.map { ch ->
                if (ch.isLetterOrDigit() || ch == '.' || ch == '_' || ch == '-') ch else '_'
            }.joinToString("")
            val safeName = if (cleaned.isBlank() || cleaned.all { it == '.' }) {
                "Notaphile_Export"
            } else {
                cleaned
            }

            val target = File(exportsDir, safeName)
            val canonicalTarget = target.canonicalFile
            if (!canonicalTarget.path.startsWith(canonicalDir.path + File.separator)) {
                android.util.Log.w("NotaphileActivity", "Rejected export path outside cache dir")
                return
            }

            target.writeBytes(bytes)
            val uri = FileProvider.getUriForFile(this, "${packageName}.fileprovider", target)
            runOnUiThread {
                try {
                    val sendIntent = Intent(Intent.ACTION_SEND).apply {
                        type = mimeType
                        putExtra(Intent.EXTRA_STREAM, uri)
                        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    }
                    startActivity(Intent.createChooser(sendIntent, "Share Note"))
                } catch (t: Throwable) {
                    android.util.Log.e("NotaphileActivity", "Share intent launch failed", t)
                }
            }
        } catch (t: Throwable) {
            android.util.Log.e("NotaphileActivity", "Share export failed", t)
        }
    }

    private fun pruneExportCache(exportsDir: File) {
        val files = exportsDir.listFiles()?.filter { it.isFile } ?: return
        val cutoff = System.currentTimeMillis() - EXPORT_CACHE_MAX_AGE_MS
        val remaining = mutableListOf<File>()
        for (f in files) {
            if (f.lastModified() < cutoff) {
                f.delete()
            } else {
                remaining.add(f)
            }
        }
        if (remaining.size > EXPORT_CACHE_MAX_FILES) {
            val sortedOldestFirst = remaining.sortedBy { it.lastModified() }
            val deleteCount = remaining.size - EXPORT_CACHE_MAX_FILES
            for (i in 0 until deleteCount) {
                sortedOldestFirst[i].delete()
            }
        }
    }

    @Keep
    fun renderPdfPageRgba(filePath: String, pageIndex: Int, widthPx: Int, heightPx: Int): ByteArray? {
        val file = File(filePath)
        if (!file.exists() || widthPx <= 0 || heightPx <= 0 || pageIndex < 0) return null
        if (widthPx > MAX_PDF_RENDER_DIM || heightPx > MAX_PDF_RENDER_DIM) return null
        if (widthPx.toLong() * heightPx.toLong() > MAX_PDF_RENDER_PIXELS) return null
        return try {
            ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use { pfd ->
                PdfRenderer(pfd).use { renderer ->
                    if (pageIndex >= renderer.pageCount) return null
                    renderer.openPage(pageIndex).use { page ->
                        val bitmap = Bitmap.createBitmap(widthPx, heightPx, Bitmap.Config.ARGB_8888)
                        try {
                            Canvas(bitmap).drawColor(Color.WHITE)
                            page.render(bitmap, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                            val buf = ByteBuffer.allocate(bitmap.byteCount)
                            bitmap.copyPixelsToBuffer(buf)
                            buf.array()
                        } finally {
                            bitmap.recycle()
                        }
                    }
                }
            }
        } catch (_: Throwable) {
            null
        }
    }

    @Keep
    fun hasAudioPermission(): Boolean {
        return ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.RECORD_AUDIO
        ) == PackageManager.PERMISSION_GRANTED
    }

    @Keep
    fun requestAudioPermission() {
        runOnUiThread {
            ActivityCompat.requestPermissions(
                this,
                arrayOf(Manifest.permission.RECORD_AUDIO),
                1001
            )
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        WindowCompat.setDecorFitsSystemWindows(window, false)
        val insetsController = WindowCompat.getInsetsController(window, window.decorView)
        insetsController.systemBarsBehavior =
            WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        insetsController.hide(WindowInsetsCompat.Type.statusBars())

        val selectedHz = selectHighestDisplayRefreshRate()
        nativeSetDisplayMetrics(resources.displayMetrics.density, selectedHz)

        setImeEditorInfoFields(
            InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE,
            EditorInfo.IME_ACTION_NONE,
            EditorInfo.IME_FLAG_NO_EXTRACT_UI or EditorInfo.IME_FLAG_NO_ENTER_ACTION
        )
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        forwardMotionEvent(ev)
        return super.dispatchTouchEvent(ev)
    }

    override fun dispatchGenericMotionEvent(ev: MotionEvent): Boolean {
        val action = ev.actionMasked
        if (action == MotionEvent.ACTION_HOVER_ENTER ||
            action == MotionEvent.ACTION_HOVER_MOVE ||
            action == MotionEvent.ACTION_HOVER_EXIT
        ) {
            forwardMotionEvent(ev)
            return true
        }
        return super.dispatchGenericMotionEvent(ev)
    }

    private fun selectHighestDisplayRefreshRate(): Float {
        val currentDisplay = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            display
        } else {
            @Suppress("DEPRECATION")
            windowManager.defaultDisplay
        } ?: return 120f

        val bestMode = currentDisplay.supportedModes.maxByOrNull { it.refreshRate }
        if (bestMode != null) {
            val lp = window.attributes
            if (lp.preferredDisplayModeId != bestMode.modeId) {
                lp.preferredDisplayModeId = bestMode.modeId
                window.attributes = lp
            }
            return bestMode.refreshRate
        }
        return currentDisplay.refreshRate
    }

    private fun ensureCapacity(sampleCount: Int) {
        if (sampleCount > timeBuf.size) {
            val next = maxOf(sampleCount, timeBuf.size * 2)
            floatBuf = FloatArray(next * FLOAT_STRIDE)
            timeBuf = LongArray(next)
        }
    }

    private fun packSample(
        idx: Int,
        pointerId: Int,
        toolType: Int,
        action: Int,
        x: Float,
        y: Float,
        pressure: Float,
        tilt: Float,
        orientation: Float,
        flagsAndButtons: Int,
        timestampUs: Long
    ) {
        val base = idx * FLOAT_STRIDE
        floatBuf[base] = pointerId.toFloat()
        floatBuf[base + 1] = toolType.toFloat()
        floatBuf[base + 2] = action.toFloat()
        floatBuf[base + 3] = x
        floatBuf[base + 4] = y
        floatBuf[base + 5] = pressure
        floatBuf[base + 6] = tilt
        floatBuf[base + 7] = orientation
        floatBuf[base + 8] = flagsAndButtons.toFloat()
        timeBuf[idx] = timestampUs
    }

    private fun forwardMotionEvent(event: MotionEvent) {
        val action = event.actionMasked
        val buttonState = event.buttonState and 0xFFFF

        when (action) {
            MotionEvent.ACTION_MOVE, MotionEvent.ACTION_HOVER_MOVE -> {
                val historySize = event.historySize
                val pointerCount = event.pointerCount
                val total = (historySize + 1) * pointerCount
                if (total <= 0) return
                ensureCapacity(total)

                var count = 0
                for (h in 0 until historySize) {
                    val tsUs = event.getHistoricalEventTime(h) * 1000L
                    for (p in 0 until pointerCount) {
                        packSample(
                            idx = count++,
                            pointerId = event.getPointerId(p),
                            toolType = event.getToolType(p),
                            action = action,
                            x = event.getHistoricalX(p, h),
                            y = event.getHistoricalY(p, h),
                            pressure = event.getHistoricalPressure(p, h),
                            tilt = event.getHistoricalAxisValue(MotionEvent.AXIS_TILT, p, h),
                            orientation = event.getHistoricalAxisValue(
                                MotionEvent.AXIS_ORIENTATION,
                                p,
                                h
                            ),
                            flagsAndButtons = buttonState or FLAG_IS_HISTORICAL,
                            timestampUs = tsUs
                        )
                    }
                }

                val curTsUs = event.eventTime * 1000L
                for (p in 0 until pointerCount) {
                    packSample(
                        idx = count++,
                        pointerId = event.getPointerId(p),
                        toolType = event.getToolType(p),
                        action = action,
                        x = event.getX(p),
                        y = event.getY(p),
                        pressure = event.getPressure(p),
                        tilt = event.getAxisValue(MotionEvent.AXIS_TILT, p),
                        orientation = event.getAxisValue(MotionEvent.AXIS_ORIENTATION, p),
                        flagsAndButtons = buttonState,
                        timestampUs = curTsUs
                    )
                }

                nativePushMotionBatch(floatBuf, timeBuf, count)
            }

            MotionEvent.ACTION_DOWN,
            MotionEvent.ACTION_UP,
            MotionEvent.ACTION_CANCEL,
            MotionEvent.ACTION_POINTER_DOWN,
            MotionEvent.ACTION_POINTER_UP,
            MotionEvent.ACTION_HOVER_ENTER,
            MotionEvent.ACTION_HOVER_EXIT -> {
                val pIdx = if (action == MotionEvent.ACTION_POINTER_DOWN ||
                    action == MotionEvent.ACTION_POINTER_UP
                ) {
                    event.actionIndex
                } else {
                    0
                }
                if (pIdx < 0 || pIdx >= event.pointerCount) return
                ensureCapacity(1)
                packSample(
                    idx = 0,
                    pointerId = event.getPointerId(pIdx),
                    toolType = event.getToolType(pIdx),
                    action = action,
                    x = event.getX(pIdx),
                    y = event.getY(pIdx),
                    pressure = event.getPressure(pIdx),
                    tilt = event.getAxisValue(MotionEvent.AXIS_TILT, pIdx),
                    orientation = event.getAxisValue(MotionEvent.AXIS_ORIENTATION, pIdx),
                    flagsAndButtons = buttonState,
                    timestampUs = event.eventTime * 1000L
                )
                nativePushMotionBatch(floatBuf, timeBuf, 1)
            }
        }
    }
}
