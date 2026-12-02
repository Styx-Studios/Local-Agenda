package com.localagenda.app

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import com.localagenda.app.ffi.AgendaCalendar
import com.localagenda.app.saf.SafDir
import java.io.File
import java.security.MessageDigest

/** Opens the calendar behind a folder the user picked (a SAF tree) through the Rust core. */
object CalendarSource {

    /**
     * The label's last segment is the folder name: the core uses it as the calendar name when the
     * folder has no `calendar.json` yet. The index (a parse cache) lives in app-private storage,
     * one file per folder, outside the synced folder.
     */
    fun open(context: Context, tree: Uri): AgendaCalendar {
        val resolver = context.contentResolver
        val label = "saf/" + folderName(context, tree)
        val index = File(context.filesDir, "index/${sha1(tree.toString())}.json").path
        return AgendaCalendar.open(SafDir(resolver, tree), label, index)
    }

    /** The display name of the picked folder; a neutral name when the provider does not say. */
    fun folderName(context: Context, tree: Uri): String {
        val root = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))
        val name = context.contentResolver.query(root, arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst() && !it.isNull(0)) it.getString(0) else null
        }
        return (name ?: "Calendar").replace('/', '_').ifBlank { "Calendar" }
    }

    private fun sha1(text: String): String =
        MessageDigest.getInstance("SHA-1").digest(text.toByteArray()).joinToString("") { "%02x".format(it) }
}
