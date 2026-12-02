package com.localagenda.app.saf

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import com.localagenda.app.ffi.DirCallback
import com.localagenda.app.ffi.DirEntryRec
import com.localagenda.app.ffi.DirException
import java.io.FileNotFoundException
import java.io.IOException
import java.util.UUID

/**
 * A calendar folder over the Storage Access Framework: [treeUri] is the tree the user picked
 * (`OpenDocumentTree`, permission persisted). The Rust core sees it through [DirCallback].
 *
 * Shape of the folder: files live directly under the tree root; the only subfolder is the trash
 * (`sub`), one level deep. Names are plain (the core checks, and [checkName] refuses the rest here
 * too).
 *
 * ## Atomic writes, as close as SAF allows
 *
 * SAF has no atomic replace. [write] does:
 *
 * 1. write the whole content to a hidden temporary document (`.<name>.tmp-<id>`; the core and sync
 *    tools ignore dot-files) and check that its size is right;
 * 2. if `name` exists, rename it to `.<name>.old-<id>`;
 * 3. rename the temporary document to `name` ([DocumentsContract.renameDocument]);
 * 4. delete the old copy.
 *
 * What a reader can see: never a half-written `name` (the content is complete before it takes the
 * name). What can still go wrong: a crash between 2 and 3 leaves no `name` for a moment, with the
 * old content in `.<name>.old-*` and the new in `.<name>.tmp-*` (both hidden, nothing lost); there
 * is no compare-and-swap, so a sync tool writing `name` at the same instant can be overwritten
 * (the core's conflict copies cover the usual case, a change that arrived earlier). A provider that
 * cannot rename (no `FLAG_SUPPORTS_RENAME`, or one that fails) gets the fallback: the content is
 * written in place with mode `"wt"` (truncate, which Keys also needs: plain `"w"` leaves trailing
 * bytes of a longer old file), which is NOT atomic. Document ids can change on rename (the local
 * storage provider derives them from the path), so ids are never kept across a mutation.
 */
class SafDir(
    private val resolver: ContentResolver,
    private val treeUri: Uri,
    /** The document that is the calendar folder: the tree root, or a folder inside the tree (a calendar made in a picked folder). */
    private val rootId: String = DocumentsContract.getTreeDocumentId(treeUri),
) : DirCallback {

    private class Doc(val id: String, val entry: DirEntryRec, val flags: Int)


    /** `subfolder or ""` → name → document, from the last listing of that folder. */
    private val listings = HashMap<String, Map<String, Doc>>()

    // ── DirCallback ──────────────────────────────────────────────────────────────────────────────

    @Synchronized
    override fun list(sub: String?): List<DirEntryRec> = guard {
        checkSub(sub)
        refresh(sub).values.map { it.entry }
    }

    @Synchronized
    override fun stat(sub: String?, name: String): DirEntryRec? = guard {
        checkSub(sub)
        checkName(name)
        // A missing trash folder is "no such entry", not an error.
        val folder = try { refresh(sub) } catch (e: DirException.NotFound) { return@guard null }
        folder[name]?.entry
    }

    @Synchronized
    override fun read(sub: String?, name: String): ByteArray = guard {
        checkSub(sub)
        checkName(name)
        val doc = find(sub, name) ?: throw notFound(sub, name)
        try {
            openRead(doc)
        } catch (e: FileNotFoundException) {
            // The id went stale (the file was renamed or replaced from outside): look again once.
            val fresh = refresh(sub)[name] ?: throw notFound(sub, name)
            openRead(fresh)
        }
    }

    @Synchronized
    override fun write(sub: String?, name: String, bytes: ByteArray) = guard {
        checkSub(sub)
        checkName(name)
        val parent = folderId(sub) ?: throw notFound(sub, "")
        val existing = refresh(sub)[name]
        val tmpName = ".$name.tmp-${shortId()}"
        val tmp = create(parent, tmpName, isDir = false)
        try {
            writeContent(tmp, bytes)
            val size = querySize(tmp)
            if (size != null && size != bytes.size.toLong()) {
                throw IOException("short write to $tmpName: $size of ${bytes.size} bytes")
            }
        } catch (e: IOException) {
            runCatching { DocumentsContract.deleteDocument(resolver, tmp) }
            throw e
        }
        replace(parent, sub, name, existing, tmp, bytes)
        forget(sub)
    }

    @Synchronized
    override fun rename(fromSub: String?, from: String, toSub: String?, to: String) = guard {
        checkSub(fromSub)
        checkSub(toSub)
        checkName(from)
        checkName(to)
        val source = find(fromSub, from) ?: throw notFound(fromSub, from)
        // rename() replaces, like std::fs::rename and the core's MemDir.
        refresh(toSub)[to]?.takeIf { fromSub != toSub || from != to }?.let { DocumentsContract.deleteDocument(resolver, docUri(it.id)) }
        if (fromSub == toSub) {
            if (from != to) renameTo(source.id, to)
        } else {
            move(source, fromSub, toSub, from, to)
        }
        forget(fromSub)
        forget(toSub)
    }

    @Synchronized
    override fun copy(fromSub: String?, from: String, toSub: String?, to: String) = guard {
        checkSub(fromSub)
        checkSub(toSub)
        checkName(from)
        checkName(to)
        val source = find(fromSub, from) ?: throw notFound(fromSub, from)
        val bytes = openRead(source)
        val parent = folderId(toSub) ?: throw notFound(toSub, "")
        val doc = create(parent, to, isDir = false)
        try {
            writeContent(doc, bytes)
        } catch (e: IOException) {
            runCatching { DocumentsContract.deleteDocument(resolver, doc) }
            throw e
        }
        forget(toSub)
    }

    @Synchronized
    override fun remove(sub: String?, name: String) = guard {
        checkSub(sub)
        checkName(name)
        val doc = find(sub, name) ?: throw notFound(sub, name)
        if (!DocumentsContract.deleteDocument(resolver, docUri(doc.id))) throw IOException("the provider did not delete $name")
        forget(sub)
    }

    @Synchronized
    override fun createDir(sub: String) = guard {
        checkName(sub)
        if (refresh(null)[sub] != null) return@guard
        create(rootId, sub, isDir = true)
        forget(null)
    }

    // ── Listing ──────────────────────────────────────────────────────────────────────────────────

    private fun docUri(id: String): Uri = DocumentsContract.buildDocumentUriUsingTree(treeUri, id)

    /** The document id of the folder itself (`null` sub) or of the subfolder; `null` when it does not exist. */
    private fun folderId(sub: String?): String? {
        if (sub == null) return rootId
        val doc = (listings[""] ?: refresh(null))[sub] ?: refresh(null)[sub]
        return doc?.takeIf { it.entry.isDir }?.id
    }

    private fun find(sub: String?, name: String): Doc? =
        listings[sub.orEmpty()]?.get(name) ?: refresh(sub)[name]

    private fun forget(sub: String?) {
        listings.remove(sub.orEmpty())
        // Moving into or out of the trash changes the root listing too, and ids may change on rename.
        listings.remove("")
    }

    /** One query: names, kinds, sizes and times of the children of the folder; remembers the ids. */
    private fun refresh(sub: String?): Map<String, Doc> {
        val parent = folderId(sub) ?: throw notFound(sub, "")
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, parent)
        val found = LinkedHashMap<String, Doc>()
        val cursor = resolver.query(children, PROJECTION, null, null, null) ?: throw IOException("the provider returned no listing")
        cursor.use {
            while (it.moveToNext()) {
                val name = it.getString(1) ?: continue
                val isDir = it.getString(2) == Document.MIME_TYPE_DIR
                val ms = if (it.isNull(4)) 0L else it.getLong(4)
                val entry = DirEntryRec(
                    name = name,
                    isDir = isDir,
                    size = if (it.isNull(3)) 0UL else it.getLong(3).coerceAtLeast(0).toULong(),
                    modifiedSecs = Math.floorDiv(ms, 1000L),
                    modifiedNanos = (Math.floorMod(ms, 1000L) * 1_000_000L).toUInt(),
                )
                found[name] = Doc(it.getString(0), entry, it.getInt(5))
            }
        }
        listings[sub.orEmpty()] = found
        return found
    }

    // ── Content ──────────────────────────────────────────────────────────────────────────────────

    private fun openRead(doc: Doc): ByteArray {
        val input = resolver.openInputStream(docUri(doc.id)) ?: throw IOException("cannot open ${doc.entry.name}")
        return input.use { it.readBytes() }
    }

    private fun writeContent(doc: Uri, bytes: ByteArray) {
        // "wt": truncate. Plain "w" does not truncate on some providers and a shorter file keeps old tail bytes.
        val out = resolver.openOutputStream(doc, "wt") ?: throw IOException("cannot open $doc for writing")
        out.use { it.write(bytes) }
    }

    private fun querySize(doc: Uri): Long? =
        resolver.query(doc, arrayOf(Document.COLUMN_SIZE), null, null, null)?.use {
            if (it.moveToFirst() && !it.isNull(0)) it.getLong(0) else null
        }

    private fun create(parentId: String, name: String, isDir: Boolean): Uri {
        val mime = if (isDir) Document.MIME_TYPE_DIR else BINARY
        return DocumentsContract.createDocument(resolver, docUri(parentId), mime, name)
            ?: throw IOException("the provider did not create $name")
    }

    /** Give [tmp] the name [name]; keeps the old document aside until the swap is done. */
    private fun replace(parent: String, sub: String?, name: String, existing: Doc?, tmp: Uri, bytes: ByteArray) {
        var aside: Uri? = null
        try {
            if (existing != null) {
                aside = DocumentsContract.renameDocument(resolver, docUri(existing.id), ".$name.old-${shortId()}")
                    ?: throw UnsupportedOperationException("rename refused")
            }
            DocumentsContract.renameDocument(resolver, tmp, name) ?: throw UnsupportedOperationException("rename refused")
            aside?.let { runCatching { DocumentsContract.deleteDocument(resolver, it) } }
        } catch (e: IOException) {
            // Put the old content back under its name; the new content stays hidden as .tmp-*.
            aside?.let { runCatching { DocumentsContract.renameDocument(resolver, it, name) } }
            throw e
        } catch (e: UnsupportedOperationException) {
            // No rename here: undo what was done and write in place (not atomic, see the class doc).
            aside?.let { runCatching { DocumentsContract.renameDocument(resolver, it, name) } }
            runCatching { DocumentsContract.deleteDocument(resolver, tmp) }
            forget(sub)
            writeInPlace(parent, sub, name, bytes)
        }
    }

    private fun writeInPlace(parent: String, sub: String?, name: String, bytes: ByteArray) {
        val doc = refresh(sub)[name]?.let { docUri(it.id) } ?: create(parent, name, isDir = false)
        writeContent(doc, bytes)
    }

    private fun renameTo(id: String, name: String) {
        try {
            DocumentsContract.renameDocument(resolver, docUri(id), name) ?: throw IOException("the provider did not rename to $name")
        } catch (e: UnsupportedOperationException) {
            throw IOException("this provider cannot rename documents", e)
        }
    }

    /** Move between the folder and the trash; by copy and delete when the provider cannot move. */
    private fun move(source: Doc, fromSub: String?, toSub: String?, from: String, to: String) {
        val srcParent = folderId(fromSub) ?: throw notFound(fromSub, "")
        val dstParent = folderId(toSub) ?: throw notFound(toSub, "")
        val canMove = source.flags and Document.FLAG_SUPPORTS_MOVE != 0
        val moved = if (canMove) {
            try {
                DocumentsContract.moveDocument(resolver, docUri(source.id), docUri(srcParent), docUri(dstParent))
            } catch (e: UnsupportedOperationException) {
                null
            }
        } else null
        if (moved != null) {
            if (from != to) renameTo(DocumentsContract.getDocumentId(moved), to)
            return
        }
        val bytes = openRead(source)
        val copy = create(dstParent, to, isDir = false)
        try {
            writeContent(copy, bytes)
        } catch (e: IOException) {
            runCatching { DocumentsContract.deleteDocument(resolver, copy) }
            throw e
        }
        if (!DocumentsContract.deleteDocument(resolver, docUri(source.id))) throw IOException("copied $from but could not delete the original")
    }

    // ── Errors ───────────────────────────────────────────────────────────────────────────────────

    private fun notFound(sub: String?, name: String): DirException =
        DirException.NotFound(reason = listOfNotNull(sub, name.ifEmpty { null }).joinToString("/").ifEmpty { "folder" } + " not found")

    /** Map what the platform throws to the error kinds the core understands; nothing is swallowed. */
    private inline fun <T> guard(block: () -> T): T = try {
        block()
    } catch (e: DirException) {
        throw e
    } catch (e: FileNotFoundException) {
        throw DirException.NotFound(reason = e.message ?: "not found")
    } catch (e: SecurityException) {
        throw DirException.Other(reason = "no permission for the folder (pick it again): ${e.message}")
    } catch (e: IOException) {
        throw DirException.Other(reason = e.message ?: e.javaClass.simpleName)
    } catch (e: IllegalArgumentException) {
        throw DirException.Other(reason = e.message ?: e.javaClass.simpleName)
    } catch (e: UnsupportedOperationException) {
        throw DirException.Other(reason = e.message ?: "operation not supported by this provider")
    }

    private fun shortId(): String = UUID.randomUUID().toString().take(8)

    private companion object {
        /** Not `text/calendar`: providers append the extension for known types ("a.ics" stays "a.ics" either way, but never trust it). */
        const val BINARY = "application/octet-stream"

        val PROJECTION = arrayOf(
            Document.COLUMN_DOCUMENT_ID,
            Document.COLUMN_DISPLAY_NAME,
            Document.COLUMN_MIME_TYPE,
            Document.COLUMN_SIZE,
            Document.COLUMN_LAST_MODIFIED,
            Document.COLUMN_FLAGS,
        )
    }
}

/** Refuse a name that is empty, climbs or carries a separator (same rule as the core's `check_name`). */
internal fun checkName(name: String) {
    val bad = name.isEmpty() || name == "." || name == ".." || name.any { it == '/' || it == '\\' || it == '\u0000' }
    if (bad) throw DirException.InvalidInput(reason = "`$name` is not a plain name")
}

private fun checkSub(sub: String?) {
    if (sub != null) checkName(sub)
}
