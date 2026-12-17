/*
 * DocumentSaver.kt
 * Family Connect (Android)
 *
 * Putting an attachment into a document the person has just created with
 * the system's own save screen (ACTION_CREATE_DOCUMENT) — Android's "Save
 * to…" (#79 for voice messages, #138 for every kind).
 *
 * The save screen makes the document BEFORE the app has the bytes, so
 * every failure after it must take the empty document away again, or the
 * person finds a 0-byte file with the right name where they saved it.
 *
 * Shared by the chat and the thread screen, which both save from the
 * viewer.
 */

package me.nettrash.familyconnect.data.repo

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

object DocumentSaver {

    /** Copy [file] into [destination]; false — and the document removed — on any failure. */
    suspend fun copy(resolver: ContentResolver, file: File, destination: Uri): Boolean {
        val copied = withContext(Dispatchers.IO) {
            runCatching {
                resolver.openOutputStream(destination, "w")?.use { output ->
                    file.inputStream().use { input -> input.copyTo(output) }
                } != null
            }.getOrDefault(false)
        }
        if (!copied) discard(resolver, destination)
        return copied
    }

    /**
     * Remove a document the save screen made but nothing was put in — a
     * failed save, or one whose attachment was lost. Best effort: a provider
     * that refuses keeps it, and there is nothing more to say.
     */
    suspend fun discard(resolver: ContentResolver, destination: Uri) {
        withContext(Dispatchers.IO) {
            runCatching {
                if (destination.scheme == ContentResolver.SCHEME_FILE) {
                    destination.path?.let { File(it).delete() }
                } else {
                    DocumentsContract.deleteDocument(resolver, destination)
                }
            }
        }
    }
}
