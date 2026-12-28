package com.dmaswinata.komolens

import android.content.Intent
import android.media.projection.MediaProjectionManager
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

private val Plum = Color(0xFF4A3B52)
private val Rose = Color(0xFFD95F7E)
private val Colors = lightColorScheme(
    primary = Rose, onSurface = Plum, onBackground = Plum,
    secondaryContainer = Color(0xFFFFC8D7), surfaceVariant = Color.White,
)

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { MaterialTheme(colorScheme = Colors) { Home() } }
    }
}

@Composable
private fun Home() {
    val context = LocalContext.current
    var source by rememberSaveable { mutableStateOf("ja") }
    var target by rememberSaveable { mutableStateOf("id") }
    var bottomOnly by rememberSaveable { mutableStateOf(true) }
    var status by rememberSaveable { mutableStateOf("") }

    val capture = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        val data = it.data
        if (it.resultCode == android.app.Activity.RESULT_OK && data != null) {
            context.startForegroundService(
                Intent(context, CaptureService::class.java)
                    .putExtra("code", it.resultCode).putExtra("data", data)
                    .putExtra("source", source).putExtra("target", target)
                    .putExtra("bottomOnly", bottomOnly)
            )
            status = "Aktif! Buka game, lalu ketuk tombol 訳."
        } else {
            status = "Izin rekam layar ditolak."
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Brush.verticalGradient(listOf(Color(0xFFFFE3EC), Color(0xFFFFF8EC))))
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Image(painterResource(R.drawable.ic_launcher_foreground), null, Modifier.size(150.dp))
        Text("KomoLens", style = MaterialTheme.typography.headlineLarge, fontWeight = FontWeight.Bold)
        Panel("Bahasa game") {
            Choices(listOf("ja" to "Jepang", "zh" to "Mandarin"), source) { source = it }
        }
        Panel("Terjemahkan ke") {
            Choices(listOf("id" to "Indonesia", "en" to "English"), target) { target = it }
        }
        Panel("Area baca") {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Hanya area bawah (kotak dialog)", Modifier.weight(1f))
                Switch(bottomOnly, { bottomOnly = it })
            }
        }
        Button(
            modifier = Modifier.fillMaxWidth().height(54.dp),
            onClick = {
                if (!Settings.canDrawOverlays(context)) {
                    status = "Aktifkan “Tampil di atas aplikasi lain”, lalu tekan Mulai lagi."
                    context.startActivity(
                        Intent(
                            Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                            Uri.parse("package:${context.packageName}"),
                        )
                    )
                } else {
                    context.stopService(Intent(context, CaptureService::class.java))
                    val manager = context.getSystemService(MediaProjectionManager::class.java)
                    capture.launch(manager.createScreenCaptureIntent())
                }
            },
        ) { Text("Mulai ✧") }
        OutlinedButton(
            modifier = Modifier.fillMaxWidth(),
            onClick = {
                context.stopService(Intent(context, CaptureService::class.java))
                status = "Berhenti."
            },
        ) { Text("Berhenti") }
        if (status.isNotEmpty()) Text(status, textAlign = TextAlign.Center)
        Text(
            "Ketuk 訳: terjemahkan · geser: pindahkan · tahan: tutup · ketuk hasil: sembunyikan",
            style = MaterialTheme.typography.bodySmall, textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun Panel(title: String, content: @Composable () -> Unit) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(20.dp),
        colors = CardDefaults.cardColors(containerColor = Color.White),
    ) {
        Column(Modifier.padding(16.dp)) {
            Text(title, fontWeight = FontWeight.SemiBold)
            content()
        }
    }
}

@Composable
private fun Choices(options: List<Pair<String, String>>, selected: String, onPick: (String) -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        options.forEach { (code, label) ->
            FilterChip(selected == code, { onPick(code) }, { Text(label) })
        }
    }
}
