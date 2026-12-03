package com.localagenda.app

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import com.localagenda.app.data.CalendarRef
import com.localagenda.app.ffi.AgendaCalendar
import com.localagenda.app.saf.SafDir
import java.io.File
import java.io.IOException
import java.security.MessageDigest

/** Opens the calendar behind a folder the user picked (a SAF tree) through the Rust core. */
object CalendarSource {

    /** A reference to the folder the user just picked as a calendar (the tree root is the folder). */
    fun refOf(context: Context, tree: Uri): CalendarRef =
        CalendarRef(tree.toString(), DocumentsContract.getTreeDocumentId(tree), folderName(context, tree, DocumentsContract.getTreeDocumentId(tree)), null)

    /** Whether the app still holds a persisted read and write grant on [tree]. */
    fun hasGrant(context: Context, tree: String): Boolean =
        context.contentResolver.persistedUriPermissions.any { it.uri.toString() == tree && it.isReadPermission && it.isWritePermission }

    /**
     * The label's last segment is the folder name: the core uses it as the calendar name when the
     * folder has no `calendar.json` yet. The index (a parse cache) lives in app-private storage,
     * one file per calendar, outside the synced folder.
     */
    fun open(context: Context, ref: CalendarRef): AgendaCalendar {
        val tree = Uri.parse(ref.tree)
        val label = "saf/" + folderName(context, tree, ref.root)
        return AgendaCalendar.open(SafDir(context.contentResolver, tree, ref.root), label, indexPath(context, ref.key))
    }

    /**
     * Make a calendar: a new folder [name] inside the picked [parentTree], marked with `calendar.json`.
     * Returns the reference to it (the grant stays on the parent tree).
     */
    fun create(context: Context, parentTree: Uri, name: String, color: String?): CalendarRef {
        val resolver = context.contentResolver
        val parentId = DocumentsContract.getTreeDocumentId(parentTree)
        val parentDoc = DocumentsContract.buildDocumentUriUsingTree(parentTree, parentId)
        val child = DocumentsContract.createDocument(resolver, parentDoc, DocumentsContract.Document.MIME_TYPE_DIR, safeFolderName(name))
            ?: throw IOException("the provider did not create the folder")
        val childId = DocumentsContract.getDocumentId(child)
        val ref = CalendarRef(parentTree.toString(), childId, name, color)
        AgendaCalendar.create(SafDir(resolver, parentTree, childId), "saf/${safeFolderName(name)}", name, color, indexPath(context, ref.key))
        return ref
    }

    /**
     * Make a subscription: a new folder [name] inside the picked [parentTree], read-only, filled from [url] by the
     * first refresh. Returns the reference to it.
     */
    fun createSubscription(context: Context, parentTree: Uri, name: String, color: String?, url: String, refreshMinutes: UInt): CalendarRef {
        val resolver = context.contentResolver
        val parentId = DocumentsContract.getTreeDocumentId(parentTree)
        val parentDoc = DocumentsContract.buildDocumentUriUsingTree(parentTree, parentId)
        val child = DocumentsContract.createDocument(resolver, parentDoc, DocumentsContract.Document.MIME_TYPE_DIR, safeFolderName(name))
            ?: throw IOException("the provider did not create the folder")
        val childId = DocumentsContract.getDocumentId(child)
        val ref = CalendarRef(parentTree.toString(), childId, name, color)
        AgendaCalendar.createSubscription(SafDir(resolver, parentTree, childId), "saf/${safeFolderName(name)}", name, color, url, refreshMinutes, indexPath(context, ref.key))
        return ref
    }

    /** The display name of the folder document; a neutral name when the provider does not say. */
    fun folderName(context: Context, tree: Uri, docId: String): String {
        val doc = DocumentsContract.buildDocumentUriUsingTree(tree, docId)
        val name = context.contentResolver.query(doc, arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst() && !it.isNull(0)) it.getString(0) else null
        }
        return safeFolderName(name ?: "Calendar")
    }

    private fun safeFolderName(name: String): String = name.replace('/', '_').replace('\\', '_').trim().ifBlank { "Calendar" }

    private fun indexPath(context: Context, key: String): String = File(context.filesDir, "index/${sha1(key)}.json").path

    private fun sha1(text: String): String =
        MessageDigest.getInstance("SHA-1").digest(text.toByteArray()).joinToString("") { "%02x".format(it) }
}
