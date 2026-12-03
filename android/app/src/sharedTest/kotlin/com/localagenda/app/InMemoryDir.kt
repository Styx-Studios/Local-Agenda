package com.localagenda.app

import com.localagenda.app.ffi.DirCallback
import com.localagenda.app.ffi.DirEntryRec
import com.localagenda.app.ffi.DirException

/** A calendar folder in memory, for the bridge tests: the Kotlin side of [DirCallback] without SAF. */
class InMemoryDir : DirCallback {
    private val files = LinkedHashMap<Pair<String, String>, ByteArray>()
    private val ticks = HashMap<Pair<String, String>, Long>()
    private val dirs = HashSet<String>()
    private var clock = 0L

    /** Names in the folder (or in [sub]), for assertions. */
    fun names(sub: String? = null): Set<String> = files.keys.filter { it.first == sub.orEmpty() }.map { it.second }.toSet()

    fun put(name: String, text: String, sub: String? = null) = store(sub.orEmpty() to name, text.toByteArray())

    private fun store(key: Pair<String, String>, bytes: ByteArray) {
        files[key] = bytes
        ticks[key] = ++clock
    }

    private fun check(name: String) {
        if (name.isEmpty() || name == "." || name == ".." || name.any { it == '/' || it == '\\' }) {
            throw DirException.InvalidInput(reason = "`$name` is not a plain name")
        }
    }

    private fun requireFolder(sub: String?) {
        if (sub != null && sub !in dirs) throw DirException.NotFound(reason = "$sub not found")
    }

    private fun entry(name: String, bytes: ByteArray, tick: Long) =
        DirEntryRec(name = name, isDir = false, size = bytes.size.toULong(), modifiedSecs = tick, modifiedNanos = 0u)

    override fun list(sub: String?): List<DirEntryRec> {
        requireFolder(sub)
        val inFolder = files.entries.filter { it.key.first == sub.orEmpty() }.map { entry(it.key.second, it.value, ticks.getValue(it.key)) }
        val folders = if (sub == null) dirs.map { DirEntryRec(name = it, isDir = true, size = 0uL, modifiedSecs = 0L, modifiedNanos = 0u) } else emptyList()
        return inFolder + folders
    }

    override fun stat(sub: String?, name: String): DirEntryRec? {
        check(name)
        val key = sub.orEmpty() to name
        return files[key]?.let { entry(name, it, ticks.getValue(key)) }
    }

    override fun read(sub: String?, name: String): ByteArray {
        check(name)
        return files[sub.orEmpty() to name] ?: throw DirException.NotFound(reason = "$name not found")
    }

    override fun write(sub: String?, name: String, bytes: ByteArray) {
        check(name)
        requireFolder(sub)
        store(sub.orEmpty() to name, bytes)
    }

    override fun rename(fromSub: String?, from: String, toSub: String?, to: String) {
        check(from)
        check(to)
        requireFolder(toSub)
        val bytes = files.remove(fromSub.orEmpty() to from) ?: throw DirException.NotFound(reason = "$from not found")
        store(toSub.orEmpty() to to, bytes)
    }

    override fun copy(fromSub: String?, from: String, toSub: String?, to: String) {
        check(from)
        check(to)
        requireFolder(toSub)
        store(toSub.orEmpty() to to, read(fromSub, from))
    }

    override fun remove(sub: String?, name: String) {
        check(name)
        files.remove(sub.orEmpty() to name) ?: throw DirException.NotFound(reason = "$name not found")
    }

    override fun createDir(sub: String) {
        check(sub)
        dirs.add(sub)
    }
}
