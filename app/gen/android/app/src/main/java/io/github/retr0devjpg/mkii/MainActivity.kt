package io.github.retr0devjpg.mkii

import android.graphics.drawable.ColorDrawable
import android.os.Bundle
import android.view.View
import android.view.WindowManager
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  /** Space taken by the system bars and the camera: top, right, bottom and left, in the pixels of the page. */
  @Volatile private var bars = "0 0 0 0"

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewCreate(webView: WebView) {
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
  }
}
