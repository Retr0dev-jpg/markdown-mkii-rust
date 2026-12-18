//! Looks for a newer version among the releases on GitHub, and installs it.

use std::{sync::Arc, time::Duration};

use mkii_core::{
    Error, Result,
    settings::Settings,
    update::{self, Channel, Update},
};
use serde::Serialize;
use tauri::{AppHandle, Manager, ipc::Channel as Pipe};
use tauri_plugin_opener::OpenerExt;

use crate::state::{State, background, lock, with};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What the interface knows about a new version. Its addresses stay here.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    version: String,
    beta: bool,
    notes: String,
    /// The app can install it by itself. Otherwise the user takes it from the page of the release.
    direct: bool,
}

/// Bytes downloaded so far, and how many they will be.
#[derive(Clone, Serialize)]
pub struct Progress {
    done: u64,
    total: Option<u64>,
}

/// The list of the releases and the address their files start with. A debug build can use a trial server.
fn source() -> (String, String) {
    #[cfg(debug_assertions)]
    if let Ok(server) = std::env::var("MKII_UPDATE_URL") {
        return (format!("{server}releases.json"), format!("{server}releases/"));
    }
    (update::LIST.into(), update::RELEASES.into())
}

/// The check at the start is for the installed app: a debug build and trial data stay off the network,
/// unless they bring a trial server.
fn automatic() -> bool {
    if cfg!(debug_assertions) {
        std::env::var_os("MKII_UPDATE_URL").is_some()
    } else {
        std::env::var_os("MKII_DATA_DIR").is_none_or(|dir| dir.is_empty())
    }
}

fn network(error: impl std::fmt::Display) -> Error {
    Error::Network(error.to_string())
}

fn agent(whole: Option<Duration>) -> ureq::Agent {
    // rustls now prefers aws-lc-rs, but the updater of Tauri still brings ring: one set of ciphers is enough.
    #[allow(deprecated)]
    let ciphers = rustls::crypto::ring::default_provider();
    let tls = ureq::tls::TlsConfig::builder().unversioned_rustls_crypto_provider(Arc::new(ciphers));
    // Android has no ready way to ask the system about a certificate: there the roots come with the app.
    #[cfg(not(target_os = "android"))]
    let tls = tls.root_certs(ureq::tls::RootCerts::PlatformVerifier);
    ureq::Agent::config_builder()
        .user_agent(concat!("markdown-mkii-rust/", env!("CARGO_PKG_VERSION")))
        .https_only(!cfg!(debug_assertions))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_global(whole)
        .tls_config(tls.build())
        .build()
        .new_agent()
}

/// Without the public key in `tauri.conf.json` an installer cannot be checked, so it is not started.
#[cfg(windows)]
fn key(app: &AppHandle) -> bool {
    let key = app.config().plugins.0.get("updater").and_then(|updater| updater.get("pubkey")).and_then(|key| key.as_str());
    key.is_some_and(|key| !key.trim().is_empty())
}

fn direct(app: &AppHandle, found: &Update) -> bool {
    #[cfg(windows)]
    return found.package.is_some() && found.manifest.is_some() && key(app);
    #[cfg(not(windows))]
    {
        let _ = app;
        cfg!(target_os = "android") && found.package.is_some()
    }
}

/// Asks GitHub for the releases. The only thing sent is the request itself, with the version of the app.
/// `quiet` is the check the app makes by itself at the start, which the settings can turn off.
#[tauri::command]
pub async fn update_check(app: AppHandle, quiet: bool) -> Result<Option<Offer>> {
    let settings = with(&app, |store| Ok(Settings::read(store.settings()?.as_deref()))).await?;
    if quiet && !(settings.auto_update && automatic()) {
        return Ok(None);
    }
    let channel = settings.update_channel;
    let found = background(move || {
        let (list, releases) = source();
        let mut answer =
            agent(Some(Duration::from_secs(45))).get(&list).header("Accept", "application/vnd.github+json").call().map_err(network)?;
        let text = answer.body_mut().with_config().limit(4 << 20).read_to_string().map_err(network)?;
        update::newest(&text, VERSION, Channel::read(&channel, VERSION), update::platform(), &releases).map_err(network)
    })
    .await?;
    let offer = found.as_ref().map(|found| Offer {
        version: found.version.clone(),
        beta: found.beta,
        notes: found.notes.clone(),
        direct: direct(&app, found),
    });
    #[cfg(target_os = "android")]
    if found.is_none() {
        // The package of the version now installed is of no use any more.
        if let Ok(cache) = app.path().app_cache_dir() {
            let _ = std::fs::remove_dir_all(cache.join("update"));
        }
    }
    *lock(&app.state::<State>().update) = found;
    Ok(offer)
}

/// Downloads the version found by the last check and starts its installation.
#[tauri::command]
pub async fn update_install(app: AppHandle, progress: Pipe<Progress>) -> Result<()> {
    let found = lock(&app.state::<State>().update).clone().ok_or(Error::NotFound)?;
    install(&app, found, progress).await
}

/// Opens the page of the release found, or the list of all of them.
#[tauri::command]
pub async fn update_page(app: AppHandle) -> Result<()> {
    let page = lock(&app.state::<State>().update).as_ref().map_or_else(|| source().1, |found| found.page.clone());
    app.opener().open_url(page, None::<&str>).map_err(|e| Error::Invalid(e.to_string()))
}

/// The updater of Tauri downloads the installer, checks its signature and runs it. On Windows that ends
/// the app, and the installer starts it again.
#[cfg(desktop)]
async fn install(app: &AppHandle, found: Update, progress: Pipe<Progress>) -> Result<()> {
    use tauri_plugin_updater::{Error as Failure, UpdaterExt};

    let failed = |error: Failure| match error {
        Failure::Reqwest(_) | Failure::Network(_) | Failure::ReleaseNotFound => network(error),
        _ => Error::Update(error.to_string()),
    };
    let signatures = found.manifest.as_deref().and_then(|address| address.parse().ok()).ok_or(Error::Unsupported)?;
    let updater = app.updater_builder().endpoints(vec![signatures]).map_err(failed)?.build().map_err(failed)?;
    let update = updater.check().await.map_err(failed)?.ok_or(Error::NotFound)?;
    let mut done = 0;
    let step = |part: usize, total: Option<u64>| {
        done += part as u64;
        let _ = progress.send(Progress { done, total });
    };
    update.download_and_install(step, || ()).await.map_err(failed)
}

/// Downloads the package and hands it to the installer of the system, which checks that it is signed
/// like the app and asks the user.
#[cfg(target_os = "android")]
async fn install(app: &AppHandle, found: Update, progress: Pipe<Progress>) -> Result<()> {
    let package = found.package.ok_or(Error::Unsupported)?;
    let folder = app.path().app_cache_dir().map_err(|e| Error::Update(e.to_string()))?.join("update");
    let file = folder.join("markdown-mkii.apk");
    let path = file.to_string_lossy().into_owned();
    background(move || {
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder)?;
        let answer = agent(None).get(&package.url).call().map_err(network)?;
        let total = Some(package.size).filter(|size| *size > 0);
        update::save(answer.into_body().into_reader(), &package, &file, |done| {
            let _ = progress.send(Progress { done, total });
        })
    })
    .await?;

    let window = app.get_webview_window("main").ok_or(Error::NotFound)?;
    let (done, result) = std::sync::mpsc::channel();
    window
        .with_webview(move |webview| {
            webview.jni_handle().exec(move |env, activity, _| {
                let path = env.new_string(&path);
                let started =
                    path.and_then(|path| env.call_method(activity, "installUpdate", "(Ljava/lang/String;)Z", &[(&path).into()])?.z());
                let _ = done.send(started.unwrap_or(false));
            });
        })
        .map_err(|e| Error::Update(e.to_string()))?;
    background(move || match result.recv() {
        Ok(true) => Ok(()),
        _ => Err(Error::Update("the installer of the system did not start".into())),
    })
    .await
}
