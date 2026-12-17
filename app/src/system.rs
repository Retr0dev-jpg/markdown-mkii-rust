//! The window and the few things asked to the system.

use std::path::Path;

use mkii_core::{Error, Result, markdown::safe_url};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;

/// The archive cannot be opened: better to say it and stop than to start with an empty one.
pub fn fatal(app: &AppHandle, error: &Error, dir: &Path) {
    let italian = sys_locale::get_locale().is_some_and(|l| l.starts_with("it"));
    let text = if italian {
        format!("L’archivio delle note non si apre.\n\n{error}\n\nCartella: {}", dir.display())
    } else {
        format!("The notes archive cannot be opened.\n\n{error}\n\nFolder: {}", dir.display())
    };
    app.dialog().message(text).title("Markdown MkII").kind(MessageDialogKind::Error).blocking_show();
}

#[cfg(desktop)]
pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Puts the window where it was, then waits for the interface to be drawn before showing it.
pub fn window(app: &AppHandle) -> tauri::Result<()> {
    #[cfg(desktop)]
    {
        use mkii_core::settings::Settings;
        use tauri_plugin_window_state::{StateFlags, WindowExt};

        use crate::state::with;

        let app = app.clone();
        tauri::async_runtime::block_on(async {
            let remember = with(&app, |store| Ok(Settings::read(store.settings()?.as_deref()).remember_window)).await.unwrap_or(false);
            if let Some(window) = app.get_webview_window("main").filter(|_| remember) {
                let _ = window.restore_state(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED);
            }
        });
    }
    #[cfg(mobile)]
    let _ = app;
    Ok(())
}

#[tauri::command]
pub fn window_ready(app: AppHandle) {
    #[cfg(desktop)]
    show(&app);
    #[cfg(mobile)]
    let _ = app;
}

#[tauri::command]
pub async fn open_url(app: AppHandle, url: String) -> Result<()> {
    if !safe_url(&url) {
        return Err(Error::Invalid("this address cannot be opened".into()));
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| Error::Invalid(e.to_string()))
}

/// Opens the share sheet of Android with the text of a note.
#[tauri::command]
pub async fn share(app: AppHandle, title: String, text: String) -> Result<()> {
    #[cfg(target_os = "android")]
    {
        let window = app.get_webview_window("main").ok_or(Error::NotFound)?;
        let (done, result) = std::sync::mpsc::channel();
        window
            .with_webview(move |webview| {
                webview.jni_handle().exec(move |env, activity, _| {
                    let _ = done.send(android::share(env, activity, &title, &text).map_err(|e| e.to_string()));
                });
            })
            .map_err(|e| Error::Invalid(e.to_string()))?;
        crate::state::background(move || result.recv().unwrap_or_else(|e| Err(e.to_string())).map_err(Error::Invalid)).await
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, title, text);
        Err(Error::Unsupported)
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::{JNIEnv, errors::Result, objects::JObject};

    /// `startActivity(Intent.createChooser(new Intent(ACTION_SEND).setType("text/plain").putExtra(…), null))`
    pub fn share(env: &mut JNIEnv, activity: &JObject, title: &str, text: &str) -> Result<()> {
        let action = env.new_string("android.intent.action.SEND")?;
        let intent = env.new_object("android/content/Intent", "(Ljava/lang/String;)V", &[(&action).into()])?;
        let mime = env.new_string("text/plain")?;
        env.call_method(&intent, "setType", "(Ljava/lang/String;)Landroid/content/Intent;", &[(&mime).into()])?;
        for (key, value) in [("android.intent.extra.SUBJECT", title), ("android.intent.extra.TEXT", text)] {
            let (key, value) = (env.new_string(key)?, env.new_string(value)?);
            let signature = "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;";
            env.call_method(&intent, "putExtra", signature, &[(&key).into(), (&value).into()])?;
        }
        let signature = "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;";
        let chooser = env
            .call_static_method("android/content/Intent", "createChooser", signature, &[(&intent).into(), (&JObject::null()).into()])?
            .l()?;
        env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[(&chooser).into()])?;
        Ok(())
    }
}
