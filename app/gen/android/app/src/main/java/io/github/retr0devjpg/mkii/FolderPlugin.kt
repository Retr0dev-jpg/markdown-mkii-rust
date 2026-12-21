package io.github.retr0devjpg.mkii

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/** Lets the user choose a folder and says which files are in it. Rust asks, and then reads the ones it wants. */
@TauriPlugin
class FolderPlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun pick(invoke: Invoke) {
    startActivityForResult(invoke, Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), "picked")
  }

  /** Answers with `files`, each with its `path` inside the folder and its `uri`; with nothing if no folder was chosen. */
  @ActivityCallback
  fun picked(invoke: Invoke, result: ActivityResult) {
    val folder = result.data?.data
    if (result.resultCode != Activity.RESULT_OK || folder == null) return invoke.resolve(JSObject())
    // A folder can be large and far away, and this is the thread that draws.
    Thread {
      try {
        invoke.resolve(JSObject().put("files", files(folder)))
      } catch (e: Exception) {
        invoke.reject(e.message ?: e.toString())
      }
    }.start()
  }

  /** As on a computer, hidden things and the packages of a project stay out. */
  private fun files(folder: Uri): JSArray {
    val found = JSArray()
    val columns = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_FLAGS)
    val open = ArrayDeque(listOf(DocumentsContract.getTreeDocumentId(folder) to ""))
    while (open.isNotEmpty()) {
      val (id, path) = open.removeLast()
      val inside = DocumentsContract.buildChildDocumentsUriUsingTree(folder, id)
      activity.contentResolver.query(inside, columns, null, null, null)?.use { rows ->
        while (rows.moveToNext()) {
          val name = rows.getString(1) ?: continue
          if (name.startsWith(".")) continue
          if (rows.getString(2) == Document.MIME_TYPE_DIR) {
            if (name != "node_modules") open.add(rows.getString(0) to "$path$name/")
          } else if (rows.getInt(3) and Document.FLAG_VIRTUAL_DOCUMENT == 0) {
            // A virtual document, such as one kept by an online service, has no bytes to read.
            val uri = DocumentsContract.buildDocumentUriUsingTree(folder, rows.getString(0))
            found.put(JSObject().put("path", path + name).put("uri", uri.toString()))
          }
        }
      }
    }
    return found
  }
}
