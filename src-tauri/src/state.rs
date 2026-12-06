//! Application state, persisted to `settings.json` with tauri-plugin-store.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime};
use tauri_plugin_store::StoreExt;

use crate::gamma::{NEUTRAL_K, WARMEST_K};

const STORE_FILE: &str = "settings.json";
const STORE_KEY: &str = "state";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Schedule {
    /// "HH:MM", local time.
    pub start: String,
    /// "HH:MM", local time.
    pub end: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Tr,
    En,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub language: Language,
    pub brightness: u8,
    pub night_on: bool,
    pub kelvin: u32,
    /// Warmest temperature Windows accepted. Rediscovered on every run.
    #[serde(skip_deserializing)]
    pub min_kelvin: u32,
    pub schedule: Option<Schedule>,
    /// Newer version found by the update check (not persisted).
    #[serde(skip_deserializing)]
    pub update_version: Option<String>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            language: Language::Tr,
            brightness: 50,
            night_on: false,
            kelvin: 4000,
            min_kelvin: WARMEST_K,
            schedule: None,
            update_version: None,
        }
    }
}

impl AppState {
    pub fn load<R: Runtime>(app: &AppHandle<R>) -> Self {
        let mut state: AppState = app
            .store(STORE_FILE)
            .ok()
            .and_then(|s| s.get(STORE_KEY))
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        state.min_kelvin = WARMEST_K;
        state.kelvin = state.kelvin.clamp(WARMEST_K, NEUTRAL_K);
        state.brightness = state.brightness.min(100);
        state
    }

    /// Queues a save; the store debounces writes.
    pub fn save<R: Runtime>(&self, app: &AppHandle<R>) {
        if let (Ok(store), Ok(value)) = (app.store(STORE_FILE), serde_json::to_value(self)) {
            store.set(STORE_KEY, value);
        }
    }

    /// Writes pending changes to disk immediately (used on exit).
    pub fn flush<R: Runtime>(app: &AppHandle<R>) {
        if let Ok(store) = app.store(STORE_FILE) {
            let _ = store.save();
        }
    }
}
