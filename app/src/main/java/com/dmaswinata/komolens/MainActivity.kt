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
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.SportsEsports
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

private val Plum = Color(0xFF4A3B52)
private val Rose = Color(0xFFD95F7E)
private val Colors = lightColorScheme(
    primary = Rose,
    onSurface = Plum,
    onBackground = Plum,
    secondaryContainer = Color(0xFFFFC8D7),
    surfaceVariant = Color.White,
)

private enum class AppTab { HOME, GAMES, SETTINGS }

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { MaterialTheme(colorScheme = Colors) { KomoLensApp() } }
    }
}

@Composable
private fun KomoLensApp() {
    val context = LocalContext.current
    var tab by rememberSaveable { mutableStateOf(AppTab.HOME) }
    var source by rememberSaveable { mutableStateOf("ja") }
    var target by rememberSaveable { mutableStateOf("id") }
    var bottomOnly by rememberSaveable { mutableStateOf(true) }
    var overlayOpacity by rememberSaveable { mutableFloatStateOf(0.92f) }
    var status by rememberSaveable { mutableStateOf("") }

    val capture = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        val data = it.data
        if (it.resultCode == android.app.Activity.RESULT_OK && data != null) {
            context.startForegroundService(
                Intent(context, CaptureService::class.java)
                    .putExtra("code", it.resultCode)
                    .putExtra("data", data)
                    .putExtra("source", source)
                    .putExtra("target", target)
                    .putExtra("bottomOnly", bottomOnly)
                    .putExtra("overlayOpacity", overlayOpacity)
            )
            status = "Capture is active. Open a game and tap the floating translate button."
        } else {
            status = "Screen capture permission was denied."
        }
    }

    Scaffold(
        containerColor = Color.Transparent,
        bottomBar = {
            NavigationBar(containerColor = Color.White.copy(alpha = 0.96f)) {
                NavigationBarItem(
                    selected = tab == AppTab.HOME,
                    onClick = { tab = AppTab.HOME },
                    icon = { Icon(Icons.Outlined.Home, contentDescription = null) },
                    label = { Text("Home") },
                )
                NavigationBarItem(
                    selected = tab == AppTab.GAMES,
                    onClick = { tab = AppTab.GAMES },
                    icon = { Icon(Icons.Outlined.SportsEsports, contentDescription = null) },
                    label = { Text("Games") },
                )
                NavigationBarItem(
                    selected = tab == AppTab.SETTINGS,
                    onClick = { tab = AppTab.SETTINGS },
                    icon = { Icon(Icons.Outlined.Settings, contentDescription = null) },
                    label = { Text("Settings") },
                )
            }
        },
    ) { insets ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(Brush.verticalGradient(listOf(Color(0xFFFFE3EC), Color(0xFFFFF8EC))))
                .padding(insets)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 18.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text("KomoLens", style = MaterialTheme.typography.headlineLarge, fontWeight = FontWeight.Bold)
            Text(
                when (tab) {
                    AppTab.HOME -> "Screen translator"
                    AppTab.GAMES -> "Your game library"
                    AppTab.SETTINGS -> "Translation settings"
                },
                style = MaterialTheme.typography.titleMedium,
                color = Rose,
            )

            when (tab) {
                AppTab.HOME -> {
                    Panel("Translation") {
                        Text("Translate supported game text into your chosen language using on-device OCR.")
                        Spacer(Modifier.height(12.dp))
                        Button(
                            modifier = Modifier.fillMaxWidth().height(52.dp),
                            onClick = {
                                if (!Settings.canDrawOverlays(context)) {
                                    status = "Allow KomoLens to display over other apps, then press Start again."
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
                        ) { Text("Start screen translation") }
                        OutlinedButton(
                            modifier = Modifier.fillMaxWidth(),
                            onClick = {
                                context.stopService(Intent(context, CaptureService::class.java))
                                status = "Translation stopped."
                            },
                        ) { Text("Stop") }
                    }
                    Panel("Current profile") {
                        Text("Source: ${sourceLabel(source)}")
                        Text("Target: ${targetLabel(target)}")
                        Text("Overlay opacity: ${(overlayOpacity * 100).toInt()}%")
                    }
                    if (status.isNotBlank()) {
                        Text(status, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth())
                    }
                    Text(
                        "Tap the floating translate button to scan. Long-press it to stop capture.",
                        style = MaterialTheme.typography.bodySmall,
                        textAlign = TextAlign.Center,
                    )
                }

                AppTab.GAMES -> {
                    Panel("Game profiles") {
                        Text("No game profiles have been saved yet.")
                        Spacer(Modifier.height(8.dp))
                        Text(
                            "Game discovery, cover artwork, and per-game presets are not implemented in this build. " +
                                "KomoLens will not pretend an installed app is a supported game.",
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                }

                AppTab.SETTINGS -> {
                    Panel("Source language") {
                        LanguageChoices(
                            options = listOf("ja" to "Japanese", "zh-Hans" to "Chinese (Simplified)", "zh-Hant" to "Chinese (Traditional)", "en" to "English"),
                            selected = source,
                            onPick = { source = it },
                        )
                    }
                    Panel("Target language") {
                        LanguageChoices(
                            options = listOf("id" to "Indonesian", "en" to "English"),
                            selected = target,
                            onPick = { target = it },
                        )
                    }
                    Panel("OCR area") {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text("Bottom area only", fontWeight = FontWeight.Medium)
                                Text("Use the lower part of the screen as the dialogue area.", style = MaterialTheme.typography.bodySmall)
                            }
                            Switch(checked = bottomOnly, onCheckedChange = { bottomOnly = it })
                        }
                    }
                    Panel("Overlay appearance") {
                        Text("Translation panel opacity: ${(overlayOpacity * 100).toInt()}%")
                        Slider(
                            value = overlayOpacity,
                            onValueChange = { overlayOpacity = it },
                            valueRange = 0.25f..1f,
                        )
                        Text(
                            "Changes apply the next time screen translation starts.",
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                }
            }
        }
    }
}

private fun sourceLabel(code: String): String = when (code) {
    "ja" -> "Japanese"
    "zh-Hans" -> "Chinese (Simplified)"
    "zh-Hant" -> "Chinese (Traditional)"
    else -> "English"
}

private fun targetLabel(code: String): String = if (code == "id") "Indonesian" else "English"

@Composable
private fun Panel(title: String, content: @Composable ColumnScope.() -> Unit) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(20.dp),
        colors = CardDefaults.cardColors(containerColor = Color.White.copy(alpha = 0.96f)),
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
            content = {
                Text(title, fontWeight = FontWeight.SemiBold, style = MaterialTheme.typography.titleSmall)
                content()
            },
        )
    }
}

@Composable
private fun LanguageChoices(
    options: List<Pair<String, String>>,
    selected: String,
    onPick: (String) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        options.forEach { (code, label) ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                RadioButton(selected = selected == code, onClick = { onPick(code) })
                Text(label)
            }
        }
    }
}
