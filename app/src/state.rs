//! What the running app holds: the open archive and the timer that locks protected notes.

use std::{
    path::PathBuf,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicI64, Ordering::Relaxed},
    },
    time::Duration,
};

use mkii_core::{
    Error, Result,
    legacy::Legacy,
    settings::Settings,
    store::{Store, now},
    update::Update,
};
use tauri::{AppHandle, Emitter, Manager};

pub struct State {
    store: Mutex<Store>,
    /// Private folder for copies that live only for a moment.
    pub work: PathBuf,
    /// When the user last did something, in wall-clock time: it goes on while the device sleeps.
    touched: AtomicI64,
    idle: AtomicI64,
    pub legacy: Mutex<Option<Legacy>>,
    /// Files dropped on the window and not used yet. The interface knows only their names.
    pub dropped: Mutex<Vec<PathBuf>>,
    /// The newer version the last check found. The interface never sees its addresses.
    pub update: Mutex<Option<Update>>,
}

/// A panic in the middle of a command rolls its transaction back, so the archive is still good.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl State {
    pub fn new(store: Store, work: PathBuf) -> Self {
        let state = State {
            store: Mutex::new(store),
            work,
            touched: AtomicI64::new(now()),
            idle: AtomicI64::new(0),
            legacy: Mutex::new(None),
            dropped: Mutex::new(Vec::new()),
            update: Mutex::new(None),
        };
        let settings = Settings::read(lock(&state.store).settings().ok().flatten().as_deref());
        state.apply(&settings);
        state
    }

    pub fn apply(&self, settings: &Settings) {
        self.idle.store(i64::from(settings.idle_minutes.clamp(1, 240)) * 60_000, Relaxed);
    }

    pub fn touch(&self) {
        self.touched.store(now(), Relaxed);
    }

    /// Locks the protected notes after too long without activity, or if the clock went back.
    fn expire(&self, app: &AppHandle, store: &mut Store) {
        let quiet = now() - self.touched.load(Relaxed);
        if (quiet > self.idle.load(Relaxed) || quiet < -60_000) && store.vault_status().is_ok_and(|v| v.unlocked) {
            store.lock();
            let _ = app.emit("vault-locked", ());
        }
    }
}

/// The page is loaded while `setup` still opens the archive, and on a slow phone it asks first: its
/// commands wait here instead of failing.
fn opened(app: &AppHandle) -> Result<tauri::State<'_, State>> {
    for _ in 0..3000 {
        if let Some(state) = app.try_state() {
            return Ok(state);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(Error::Invalid("the archive did not open".into()))
}

/// Runs `work` on the archive, away from the thread of the interface.
pub async fn with<T: Send + 'static>(app: &AppHandle, work: impl FnOnce(&mut Store) -> Result<T> + Send + 'static) -> Result<T> {
    let app = app.clone();
    background(move || {
        let state = opened(&app)?;
        let mut store = lock(&state.store);
        state.expire(&app, &mut store);
        work(&mut store)
    })
    .await
}

pub async fn background<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work).await.unwrap_or_else(|_| Err(Error::Invalid("the operation was interrupted".into())))
}

/// Commands check the timer by themselves; this covers an app left open with nothing happening.
pub fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let state = app.state::<State>();
            let mut store = lock(&state.store);
            state.expire(&app, &mut store);
        }
    });
}
