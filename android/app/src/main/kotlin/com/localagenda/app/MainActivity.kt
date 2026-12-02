package com.localagenda.app

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import com.localagenda.app.ui.AgendaTheme
import com.localagenda.app.ui.UpcomingScreen

class MainActivity : ComponentActivity() {
    private val model: UpcomingViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            val state by model.state.collectAsState()
            // The tree picker: the grant is persisted so the folder opens again after a restart.
            val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
                if (uri != null) {
                    contentResolver.takePersistableUriPermission(
                        uri,
                        Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                    )
                    model.setFolder(uri)
                }
            }
            AgendaTheme {
                UpcomingScreen(state = state, onPickFolder = { pick.launch(null) })
            }
        }
    }

    override fun onResume() {
        super.onResume()
        // The folder may have changed under us (a sync tool): read it again on coming back.
        model.reload()
    }
}
