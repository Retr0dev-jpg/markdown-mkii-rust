//! Commands about protected notes. Passwords and codes cross the interface only when the user types or reads them.

use mkii_core::{
    Error, Result,
    store::{Note, Store, VaultStatus},
};
use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_biometry::{BiometryExt, DataOptions, GetDataOptions, SetDataOptions};
use zeroize::Zeroizing;

use crate::state::{State, background, with};

/// Every note with the new state: unlocking and locking change what their titles show.
#[derive(Serialize)]
pub struct Vault {
    status: VaultStatus,
    notes: Vec<Note>,
    /// The recovery code, only when it has just been created.
    code: Option<Zeroizing<String>>,
}

fn after(store: &Store, code: Option<Zeroizing<String>>) -> Result<Vault> {
    Ok(Vault { status: store.vault_status()?, notes: store.catalog()?, code })
}

#[tauri::command]
pub async fn touch(app: AppHandle) -> Result<()> {
    // After a long sleep the notes lock first: waking the device up is not a sign that its owner was here.
    with(&app, |_| Ok(())).await?;
    app.state::<State>().touch();
    Ok(())
}

#[tauri::command]
pub async fn notes_protect(app: AppHandle, ids: Vec<String>, on: bool) -> Result<Vec<Note>> {
    with(&app, move |store| store.protect(&ids, on)).await
}

#[tauri::command]
pub async fn vault_setup(app: AppHandle, password: Zeroizing<String>, hint: String) -> Result<Vault> {
    app.state::<State>().touch();
    with(&app, move |store| {
        let code = store.setup_vault(&password, &hint)?;
        after(store, Some(code))
    })
    .await
}

#[tauri::command]
pub async fn vault_unlock(app: AppHandle, password: Zeroizing<String>) -> Result<Vault> {
    app.state::<State>().touch();
    with(&app, move |store| {
        store.unlock(&password)?;
        after(store, None)
    })
    .await
}

#[tauri::command]
pub async fn vault_recover(app: AppHandle, code: Zeroizing<String>, password: Zeroizing<String>, hint: String) -> Result<Vault> {
    app.state::<State>().touch();
    with(&app, move |store| {
        let code = store.recover(&code, &password, &hint)?;
        after(store, Some(code))
    })
    .await
}

#[tauri::command]
pub async fn vault_change(app: AppHandle, old: Zeroizing<String>, password: Zeroizing<String>, hint: String) -> Result<Vault> {
    app.state::<State>().touch();
    with(&app, move |store| {
        store.change_password(&old, &password, &hint)?;
        after(store, None)
    })
    .await
}

#[tauri::command]
pub async fn vault_new_code(app: AppHandle, password: Zeroizing<String>) -> Result<Vault> {
    with(&app, move |store| {
        let code = store.new_recovery_code(&password)?;
        after(store, Some(code))
    })
    .await
}

/// The hint is not a secret: it is read before unlocking.
#[tauri::command]
pub async fn vault_hint(app: AppHandle) -> Result<Option<String>> {
    with(&app, |store| store.hint()).await
}

#[tauri::command]
pub async fn vault_set_hint(app: AppHandle, password: Zeroizing<String>, hint: String) -> Result<Vault> {
    with(&app, move |store| {
        store.set_hint(&password, &hint)?;
        after(store, None)
    })
    .await
}

/// Gives every protected note back in the clear and forgets the password, with the key the device kept.
#[tauri::command]
pub async fn vault_remove(app: AppHandle, password: Zeroizing<String>) -> Result<Vault> {
    let vault = with(&app, move |store| {
        store.remove_vault(&password)?;
        after(store, None)
    })
    .await?;
    let handle = app.clone();
    background(move || forget_device(&handle)).await?;
    Ok(vault)
}

#[tauri::command]
pub async fn vault_lock(app: AppHandle) -> Result<Vault> {
    with(&app, |store| {
        store.lock();
        after(store, None)
    })
    .await
}

#[tauri::command]
pub async fn vault_hide(app: AppHandle, hide: bool) -> Result<Vault> {
    with(&app, move |store| {
        store.set_hide_details(hide)?;
        after(store, None)
    })
    .await
}

// The device keeps a random key that opens the archive, and gives it back only after Windows Hello or the
// biometrics of Android. The interface never sees it.

const DOMAIN: &str = "vault";
const NAME: &str = "device-key";

pub fn device_available(app: &AppHandle) -> bool {
    app.biometry().status().is_ok_and(|s| s.is_available)
}

/// Nothing to remove is not an error.
pub fn forget_device(app: &AppHandle) -> Result<()> {
    let _ = app.biometry().remove_data(DataOptions { domain: DOMAIN.into(), name: NAME.into() });
    Ok(())
}

fn refused(error: impl std::fmt::Display) -> Error {
    Error::Device(error.to_string())
}

/// Turns the unlock with the device on or off.
#[tauri::command]
pub async fn vault_device(app: AppHandle, window: WebviewWindow, on: bool) -> Result<Vault> {
    if on {
        let key = with(&app, |store| store.enable_device()).await?;
        let handle = app.clone();
        let stored = background(move || {
            forget_device(&handle)?;
            let options = SetDataOptions { domain: DOMAIN.into(), name: NAME.into(), data: key.to_string() };
            handle.biometry().set_data(window, options).map_err(refused)
        })
        .await;
        if let Err(error) = stored {
            with(&app, |store| store.disable_device()).await?;
            return Err(error);
        }
    } else {
        with(&app, |store| store.disable_device()).await?;
        let handle = app.clone();
        background(move || forget_device(&handle)).await?;
    }
    with(&app, |store| after(store, None)).await
}

/// `reason` is the sentence the system shows while it asks for the face, the finger or the PIN.
#[tauri::command]
pub async fn vault_unlock_device(app: AppHandle, window: WebviewWindow, reason: String, cancel: String) -> Result<Vault> {
    let handle = app.clone();
    let key = background(move || {
        let options = GetDataOptions { domain: DOMAIN.into(), name: NAME.into(), reason, cancel_title: Some(cancel) };
        handle.biometry().get_data(window, options).map(|d| Zeroizing::new(d.data)).map_err(refused)
    })
    .await?;
    app.state::<State>().touch();
    with(&app, move |store| {
        store.unlock_device(&key)?;
        after(store, None)
    })
    .await
}
