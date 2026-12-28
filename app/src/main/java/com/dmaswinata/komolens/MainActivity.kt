package com.dmaswinata.komolens

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.readonly.readOnlyString
import androidx.compose.ui.semantics.Semantics
import androidx.compose.ui.systemsystem
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.px
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.compose.viewModelStore
import com.dmaswinata.komolens.ui.components.{TranslationModeToggle, LanguagePicker, QuickSettings, SubtitleOverlay}
import com.dmaswinata.komolens.ui.theme.KomoLensTheme
import com.dmaswinata.komolens.ui.screen.{SettingsScreen, ModelManagerScreen}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            KomoLensTheme {
                // Initialize core Rust library
                val context = LocalContext
                // TODO: Initialize JNI bridge with Rust core
                // TODO: Setup MediaProjection, overlays, and UI state
                Surface(
                    modifier = Modifier.fillMaxSize(),
                    color = MaterialTheme.colorScheme.background
                ) {
                    // Dashboard UI
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(dp(16))
                    ) {
                        // Placeholder for dashboard content
                        // TODO: Implement full dashboard with:
                        // - Start/pause translation
                        // - Language selection
                        // - Engine mode picker
                        // - OCR status
                        // - Overlay permission status
                        // - Model availability
                        // - Tyranor session status
                    }
                }
            }
        }
    }
}