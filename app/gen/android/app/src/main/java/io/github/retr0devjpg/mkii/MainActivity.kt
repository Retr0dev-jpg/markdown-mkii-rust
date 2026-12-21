package io.github.retr0devjpg.mkii

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.graphics.drawable.ColorDrawable
import android.os.Bundle
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.print.PageRange
import android.print.PrintAttributes
import android.print.PrintDocumentAdapter
import android.print.PrintManager
import android.view.View
import android.view.WindowManager
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.content.FileProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import java.io.File

class MainActivity : TauriActivity() {
  /** Space taken by the system bars and the camera: top, right, bottom and left, in the pixels of the page. */
  @Volatile private var bars = "0 0 0 0"

  /** The icon the user chose and the launcher does not show yet. */
  @Volatile private var wanted: String? = null

  private var page: WebView? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  // The system closes an app whose icon changes, so the change waits until the app leaves the screen.
  override fun onStop() {
    super.onStop()
    wanted?.let(::showIcon)
    wanted = null
  }

  /** The names in the manifest that start this activity, one for each icon: `…IconA01`, `…IconA02`. */
  private fun aliases(): List<ActivityInfo> {
    val flags = PackageManager.GET_ACTIVITIES or PackageManager.MATCH_DISABLED_COMPONENTS
    return packageManager.getPackageInfo(packageName, flags).activities.orEmpty().filter { it.targetActivity != null }
  }

  private fun idOf(alias: String) = alias.substringAfterLast(".Icon").lowercase()

  private fun shownIcon(): String {
    val on = aliases().firstOrNull {
      when (packageManager.getComponentEnabledSetting(ComponentName(this, it.name))) {
        PackageManager.COMPONENT_ENABLED_STATE_ENABLED -> true
        PackageManager.COMPONENT_ENABLED_STATE_DEFAULT -> it.enabled
        else -> false
      }
    }
    return on?.let { idOf(it.name) } ?: ""
  }

  private fun showIcon(id: String) {
    val names = aliases().map { it.name }
    val chosen = names.firstOrNull { idOf(it) == id } ?: return
    // The new one goes on before the others go off, so the app always has an icon.
    for (name in listOf(chosen) + (names - chosen)) {
      val state = if (name == chosen) PackageManager.COMPONENT_ENABLED_STATE_ENABLED else PackageManager.COMPONENT_ENABLED_STATE_DISABLED
      packageManager.setComponentEnabledSetting(ComponentName(this, name), state, PackageManager.DONT_KILL_APP)
    }
  }

  /**
   * Gives the page, as its print styles draw it, to the print service of the system. The page hears `printed`
   * when the system has finished with it, which can be long after: the sheet has to stay there until then.
   */
  private fun print(name: String) {
    val view = page
    val tell = { done: Boolean -> view?.evaluateJavascript("dispatchEvent(new CustomEvent('printed', { detail: $done }))", null) }
    try {
      val sheets = view!!.createPrintDocumentAdapter(name)
      val told = object : PrintDocumentAdapter() {
        override fun onStart() = sheets.onStart()

        override fun onLayout(old: PrintAttributes?, new: PrintAttributes?, stop: CancellationSignal?, answer: LayoutResultCallback?, more: Bundle?) =
          sheets.onLayout(old, new, stop, answer, more)

        override fun onWrite(pages: Array<out PageRange>?, file: ParcelFileDescriptor?, stop: CancellationSignal?, answer: WriteResultCallback?) =
          sheets.onWrite(pages, file, stop, answer)

        override fun onFinish() {
          sheets.onFinish()
          tell(true)
        }
      }
      (getSystemService(Context.PRINT_SERVICE) as PrintManager).print(name, told, null)
    } catch (e: Exception) {
      tell(false)
    }
  }

  /**
   * Hands a downloaded package to the installer of the system, which asks the user. Called from Rust,
   * by name: see `proguard-rules.pro`.
   */
  fun installUpdate(path: String): Boolean = try {
    val file = FileProvider.getUriForFile(this, "$packageName.fileprovider", File(path))
    val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK
    startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(file, "application/vnd.android.package-archive").addFlags(flags))
    true
  } catch (e: Exception) {
    false
  }

  override fun onWebViewCreate(webView: WebView) {
    page = webView
    webView.addJavascriptInterface(Screen(), "androidScreen")
    webView.overScrollMode = View.OVER_SCROLL_NEVER
    val content = findViewById<View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val taken = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      val keyboard = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom
      // The page ends where the keyboard begins. Not every WebView does this by itself.
      view.setPadding(0, 0, 0, keyboard)
      val density = resources.displayMetrics.density
      val bottom = if (keyboard > 0) 0 else taken.bottom
      bars = listOf(taken.top, taken.right, bottom, taken.left).joinToString(" ") { (it / density).toString() }
      webView.evaluateJavascript("dispatchEvent(new Event('bars'))", null)
      WindowInsetsCompat.CONSUMED
    }
  }

  /** What the page may ask about the screen. */
  inner class Screen {
    @JavascriptInterface fun bars(): String = this@MainActivity.bars

    /** The icons of the system bars follow the theme of the app, which can differ from the one of the device. */
    @JavascriptInterface fun dark(on: Boolean) = runOnUiThread {
      WindowCompat.getInsetsController(window, window.decorView).run {
        isAppearanceLightStatusBars = !on
        isAppearanceLightNavigationBars = !on
      }
      // Seen beside the keyboard when the phone is on its side.
      window.setBackgroundDrawable(ColorDrawable(getColor(if (on) R.color.window_dark else R.color.window_light)))
    }

    /** Keeps protected text out of screenshots and of the list of recent apps. */
    @JavascriptInterface fun secret(on: Boolean) = runOnUiThread {
      window.setFlags(if (on) WindowManager.LayoutParams.FLAG_SECURE else 0, WindowManager.LayoutParams.FLAG_SECURE)
    }

    /** The icon in the launcher, as in `appicons.json`. */
    @JavascriptInterface fun icon(): String = wanted ?: shownIcon()

    @JavascriptInterface fun setIcon(id: String) {
      wanted = id
    }

    /** `name` is what the system calls the print, and the file when it becomes a PDF. */
    @JavascriptInterface fun print(name: String) = runOnUiThread { this@MainActivity.print(name) }
  }
}
