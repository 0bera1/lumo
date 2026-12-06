//! Update check against the latest GitHub release (signed `latest.json`).

use std::thread;
use std::time::Duration;

use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(10);

/// Checks now and then every few hours; reports a newer version through `on_found`.
pub fn spawn_checker(app: AppHandle, on_found: impl Fn(&AppHandle, String) + Send + 'static) {
    thread::Builder::new()
        .name("update-check".into())
        .spawn(move || {
            thread::sleep(FIRST_CHECK_DELAY);
            loop {
                if let Some(version) = tauri::async_runtime::block_on(available_version(&app)) {
                    on_found(&app, version);
                }
                thread::sleep(CHECK_INTERVAL);
            }
        })
        .expect("failed to start update checker");
}

async fn available_version(app: &AppHandle) -> Option<String> {
    let update = app.updater().ok()?.check().await.ok()??;
    Some(update.version)
}

/// Downloads the update, runs `before_install` (restore colours etc.) and starts the
/// installer. On Windows the installer closes this process and relaunches the new version.
pub async fn download_and_install(
    app: &AppHandle,
    before_install: impl FnOnce(),
) -> Result<(), String> {
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?
        .ok_or("no update available")?;
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    before_install();
    update.install(bytes).map_err(|e| e.to_string())
}
