//! Markdown MkII: the window, the system dialogs and the commands the interface can call.

mod commands;
mod files;
mod state;
mod system;
mod update;
mod vault;

use std::{borrow::Cow, path::PathBuf};

use mkii_core::{Error, legacy, store::Store};
use tauri::{
    AppHandle, Manager,
    http::{Response, StatusCode, header},
};

use state::{State, with};

/// `MKII_DATA_DIR` keeps trial data away from the real notes.
fn data_dir(app: &AppHandle) -> Result<PathBuf, Box<dyn std::error::Error>> {
    Ok(match std::env::var_os("MKII_DATA_DIR") {
        Some(dir) if !dir.is_empty() => dir.into(),
        _ => app.path().app_local_data_dir()?,
    })
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let dir = data_dir(&handle)?;
    let work = dir.join("temp");
    std::fs::create_dir_all(&work)?;
    legacy::clean_up(&work);
    let store = Store::open(&dir.join("notes.mkii")).inspect_err(|e| system::fatal(&handle, e, &dir))?;
    app.manage(State::new(store, work));
    state::watch(handle.clone());
    system::window(&handle)?;
    Ok(())
}

/// The window shows only the app: a link that would replace it is refused.
fn own_page(url: &tauri::Url) -> bool {
    matches!(url.host_str(), Some("tauri.localhost"))
        || url.scheme() == "tauri"
        || cfg!(debug_assertions) && url.host_str() == Some("localhost")
}

/// Serves the pictures of the notes as `att://localhost/<id>` (`http://att.localhost/<id>` on Windows and Android).
async fn picture(app: AppHandle, path: String) -> Response<Cow<'static, [u8]>> {
    let id = path.trim_start_matches('/').to_owned();
    let found = with(&app, move |store| store.file(&id)).await;
    let (status, mime, data) = match found {
        Ok((info, data)) if info.mime.starts_with("image/") => (StatusCode::OK, info.mime, data),
        Ok(_) | Err(Error::NotFound) => (StatusCode::NOT_FOUND, String::new(), Vec::new()),
        Err(_) => (StatusCode::FORBIDDEN, String::new(), Vec::new()),
    };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(Cow::Owned(data))
        .unwrap_or_default()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    #[cfg(desktop)]
    {
        // A second start shows the window already open. Trial data may run beside the real app.
        if std::env::var_os("MKII_DATA_DIR").is_none() {
            builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| system::show(app)));
        }
        builder = builder.plugin(tauri_plugin_window_state::Builder::default().skip_initial_state("main").build());
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    #[cfg(target_os = "android")]
    {
        builder = builder.plugin(files::android::plugin());
    }
    builder = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_biometry::init())
        .plugin(tauri::plugin::Builder::<_, ()>::new("own-page").on_navigation(|_, url| own_page(url)).build());
    let result = builder
        .register_asynchronous_uri_scheme_protocol("att", |context, request, responder| {
            let (app, path) = (context.app_handle().clone(), request.uri().path().to_owned());
            tauri::async_runtime::spawn(async move { responder.respond(picture(app, path).await) });
        })
        .setup(setup)
        .on_window_event(files::on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::boot,
            commands::settings_set,
            commands::note_open,
            commands::note_create,
            commands::note_save,
            commands::notes_patch,
            commands::notes_delete,
            commands::note_duplicate,
            commands::note_links,
            commands::versions,
            commands::version_text,
            commands::version_restore,
            commands::search,
            commands::rename_category,
            commands::rename_tag,
            commands::render,
            commands::outline,
            commands::slides,
            commands::tool,
            commands::csv_table,
            vault::notes_protect,
            vault::vault_setup,
            vault::vault_unlock,
            vault::vault_unlock_device,
            vault::vault_recover,
            vault::vault_change,
            vault::vault_new_code,
            vault::vault_hint,
            vault::vault_set_hint,
            vault::vault_remove,
            vault::vault_lock,
            vault::vault_hide,
            vault::vault_device,
            vault::touch,
            files::import_files,
            files::import_folder,
            files::import_dropped,
            files::attach_files,
            files::attach_dropped,
            files::attach_bytes,
            files::file_save,
            files::export_markdown,
            files::export_html,
            files::backup_create,
            files::backup_restore,
            files::reset_all,
            files::old_archive_find,
            files::old_archive_pick,
            files::old_archive_import,
            files::old_archive_cancel,
            update::update_check,
            update::update_install,
            update::update_page,
            system::open_url,
            system::share,
            system::window_ready,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
