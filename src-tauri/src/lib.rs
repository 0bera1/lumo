mod ddc;
mod gamma;
mod schedule;
mod state;
mod update;
mod watcher;

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Rect, RunEvent, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use ddc::Ddc;
use gamma::{FADE_ADJUST, FADE_TOGGLE, NEUTRAL_K, Night};
use state::{AppState, Language, Schedule};

const BRIGHTNESS_STEP: i16 = 10;

/// Tray menu items, kept so their labels can follow the UI language.
struct TrayMenu {
    night: MenuItem<tauri::Wry>,
    autostart: CheckMenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

/// (night toggle, run at startup, quit)
fn tray_labels(lang: Language) -> [&'static str; 3] {
    match lang {
        Language::Tr => ["Gece modu aç/kapat", "Başlangıçta çalıştır", "Çıkış"],
        Language::En => ["Toggle night mode", "Run at startup", "Quit"],
    }
}

struct Core {
    state: Mutex<AppState>,
    /// Last night/day value the schedule decided. A manual toggle stays in effect
    /// until the schedule's decision changes (the next boundary).
    schedule_last: Mutex<Option<bool>>,
    ddc: Mutex<Ddc>,
    night: Mutex<Night>,
    /// When the popup was last hidden by losing focus (see `toggle_popup`).
    last_hide: Mutex<Instant>,
    tray_menu: Mutex<Option<TrayMenu>>,
}

fn core(app: &AppHandle) -> State<'_, Core> {
    app.state::<Core>()
}

/// Applies `f` to the state, persists it and notifies the frontend.
fn update(app: &AppHandle, f: impl FnOnce(&mut AppState)) -> AppState {
    let snapshot = {
        let core = core(app);
        let mut s = core.state.lock().unwrap();
        f(&mut s);
        s.clone()
    };
    snapshot.save(app);
    let _ = app.emit("state-changed", &snapshot);
    snapshot
}

fn apply_brightness(app: &AppHandle, value: u8) -> AppState {
    let value = value.min(100);
    let s = update(app, |s| s.brightness = value);
    core(app).ddc.lock().unwrap().set_percent(value);
    s
}

fn step_brightness(app: &AppHandle, delta: i16) {
    let current = core(app).state.lock().unwrap().brightness as i16;
    apply_brightness(app, (current + delta).clamp(0, 100) as u8);
}

fn apply_night(app: &AppHandle, on: bool) -> AppState {
    let s = update(app, |s| s.night_on = on);
    core(app)
        .night
        .lock()
        .unwrap()
        .set(on.then_some(s.kelvin), FADE_TOGGLE);
    s
}

fn toggle_night(app: &AppHandle) {
    let on = core(app).state.lock().unwrap().night_on;
    apply_night(app, !on);
}

fn apply_kelvin(app: &AppHandle, kelvin: u32) -> AppState {
    let s = update(app, |s| s.kelvin = kelvin.clamp(s.min_kelvin, NEUTRAL_K));
    if s.night_on {
        core(app)
            .night
            .lock()
            .unwrap()
            .set(Some(s.kelvin), FADE_ADJUST);
    }
    s
}

fn schedule_tick(app: &AppHandle) {
    let core = core(app);
    let (schedule, night_on) = {
        let s = core.state.lock().unwrap();
        (s.schedule.clone(), s.night_on)
    };
    let desired = schedule.and_then(|s| schedule::is_night(&s, schedule::now_minutes()));
    let changed = {
        let mut last = core.schedule_last.lock().unwrap();
        let changed = desired.is_some() && *last != desired;
        *last = desired;
        changed
    };
    if let (true, Some(night)) = (changed, desired)
        && night != night_on
    {
        apply_night(app, night);
    }
}

// ---------------------------------------------------------------------------
// Commands

#[tauri::command]
fn get_state(core: State<'_, Core>) -> AppState {
    core.state.lock().unwrap().clone()
}

#[tauri::command]
fn set_brightness(app: AppHandle, value: u8) -> AppState {
    apply_brightness(&app, value)
}

#[tauri::command]
fn set_night_mode(app: AppHandle, on: bool) -> AppState {
    apply_night(&app, on)
}

#[tauri::command]
fn set_kelvin(app: AppHandle, value: u32) -> AppState {
    apply_kelvin(&app, value)
}

#[tauri::command]
fn set_language(app: AppHandle, language: Language) -> AppState {
    let s = update(&app, |s| s.language = language);
    if let Some(menu) = core(&app).tray_menu.lock().unwrap().as_ref() {
        let [night, autostart, quit] = tray_labels(language);
        let _ = menu.night.set_text(night);
        let _ = menu.autostart.set_text(autostart);
        let _ = menu.quit.set_text(quit);
    }
    s
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    let handle = app.clone();
    let result = update::download_and_install(&app, move || shutdown(&handle)).await;
    if result.is_err() {
        // Workers may already be stopped; start fresh.
        app.restart();
    }
    result
}

#[tauri::command]
fn set_schedule(app: AppHandle, schedule: Option<Schedule>) -> Result<AppState, String> {
    if let Some(s) = &schedule
        && (schedule::parse_hm(&s.start).is_none() || schedule::parse_hm(&s.end).is_none())
    {
        return Err("invalid time".into());
    }
    update(&app, |s| s.schedule = schedule);
    *core(&app).schedule_last.lock().unwrap() = None;
    schedule_tick(&app);
    Ok(core(&app).state.lock().unwrap().clone())
}

// ---------------------------------------------------------------------------
// Popup window

fn show_popup(app: &AppHandle, tray_rect: Option<Rect>) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    if let Some(rect) = tray_rect {
        let scale = win.scale_factor().unwrap_or(1.0);
        let pos = rect.position.to_physical::<f64>(scale);
        let size = rect.size.to_physical::<f64>(scale);
        let (cx, cy) = (pos.x + size.width / 2.0, pos.y + size.height / 2.0);
        if let (Ok(Some(mon)), Ok(win_size)) = (win.monitor_from_point(cx, cy), win.outer_size()) {
            let area = mon.work_area();
            let (w, h) = (win_size.width as i32, win_size.height as i32);
            let margin = (12.0 * mon.scale_factor()) as i32;
            let min_x = area.position.x + margin;
            let max_x = area.position.x + area.size.width as i32 - w - margin;
            let x = (cx as i32 - w / 2).clamp(min_x, max_x.max(min_x));
            // Taskbar at the bottom (usual) → open above it, otherwise below it.
            let y = if cy as i32 > area.position.y + area.size.height as i32 / 2 {
                area.position.y + area.size.height as i32 - h - margin
            } else {
                area.position.y + margin
            };
            let _ = win.set_position(PhysicalPosition::new(x, y));
        }
    }
    let _ = win.show();
    let _ = win.unminimize();
    let _ = win.set_focus();
}

fn toggle_popup(app: &AppHandle, tray_rect: Rect) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    // Clicking the tray icon first blurs (and hides) the popup; don't reopen it.
    let just_hidden = core(app).last_hide.lock().unwrap().elapsed() < Duration::from_millis(300);
    if win.is_visible().unwrap_or(false) {
        let _ = win.hide();
    } else if !just_hidden {
        show_popup(app, Some(tray_rect));
    }
}

// ---------------------------------------------------------------------------
// Setup

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let [night_label, autostart_label, quit_label] =
        tray_labels(core(app).state.lock().unwrap().language);
    let night = MenuItem::with_id(app, "night", night_label, true, None::<&str>)?;
    let autostart_on = app.autolaunch().is_enabled().unwrap_or(false);
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        autostart_label,
        true,
        autostart_on,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &night,
            &autostart,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let autostart_item = autostart.clone();
    *core(app).tray_menu.lock().unwrap() = Some(TrayMenu {
        night: night.clone(),
        autostart: autostart.clone(),
        quit: quit.clone(),
    });
    TrayIconBuilder::with_id("lumo")
        .icon(
            app.default_window_icon()
                .cloned()
                .expect("missing app icon"),
        )
        .tooltip("Lumo")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "night" => toggle_night(app),
            "autostart" => {
                let launcher = app.autolaunch();
                let enable = !launcher.is_enabled().unwrap_or(false);
                let _ = if enable {
                    launcher.enable()
                } else {
                    launcher.disable()
                };
                let _ = autostart_item.set_checked(launcher.is_enabled().unwrap_or(enable));
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                toggle_popup(tray.app_handle(), rect);
            }
        })
        .build(app)?;
    Ok(())
}

fn shortcuts() -> [Shortcut; 3] {
    let mods = Some(Modifiers::CONTROL | Modifiers::ALT);
    [
        Shortcut::new(mods, Code::ArrowUp),
        Shortcut::new(mods, Code::ArrowDown),
        Shortcut::new(mods, Code::KeyN),
    ]
}

fn on_shortcut(app: &AppHandle, shortcut: &Shortcut) {
    let [up, down, night] = shortcuts();
    if *shortcut == up {
        step_brightness(app, BRIGHTNESS_STEP);
    } else if *shortcut == down {
        step_brightness(app, -BRIGHTNESS_STEP);
    } else if *shortcut == night {
        toggle_night(app);
    }
}

/// Restores colours if the process is stopped from a console (Ctrl+C in dev).
fn install_console_handler() {
    use windows::Win32::System::Console::SetConsoleCtrlHandler;
    use windows::core::BOOL;
    unsafe extern "system" fn handler(_ctrl_type: u32) -> BOOL {
        gamma::restore_original();
        false.into() // let the default handler terminate the process
    }
    unsafe {
        let _ = SetConsoleCtrlHandler(Some(handler), true);
    }
}

fn setup(app: &AppHandle) -> tauri::Result<()> {
    let mut state = AppState::load(app);

    let ddc = Ddc::spawn();
    if let Some(b) = ddc.read_percent() {
        state.brightness = b;
    }

    let handle = app.clone();
    let night = Night::spawn(move |min_kelvin| {
        update(&handle, |s| {
            s.min_kelvin = min_kelvin;
            s.kelvin = s.kelvin.max(min_kelvin);
        });
    });
    if state.night_on {
        night.set(Some(state.kelvin), FADE_TOGGLE);
    }

    app.manage(Core {
        state: Mutex::new(state),
        schedule_last: Mutex::new(None),
        ddc: Mutex::new(ddc),
        night: Mutex::new(night),
        last_hide: Mutex::new(Instant::now() - Duration::from_secs(1)),
        tray_menu: Mutex::new(None),
    });

    let handle = app.clone();
    watcher::spawn(move || {
        let core = core(&handle);
        core.night.lock().unwrap().reapply();
        core.ddc.lock().unwrap().reenumerate();
    });

    let handle = app.clone();
    schedule::spawn(move || schedule_tick(&handle));

    update::spawn_checker(app.clone(), |app, version| {
        update(app, |s| s.update_version = Some(version));
    });

    setup_tray(app)?;
    for sc in shortcuts() {
        if let Err(e) = app.global_shortcut().register(sc) {
            eprintln!("could not register shortcut {sc}: {e}");
        }
    }
    Ok(())
}

fn shutdown(app: &AppHandle) {
    if let Some(core) = app.try_state::<Core>() {
        core.night.lock().unwrap().shutdown();
        core.ddc.lock().unwrap().shutdown();
    }
    gamma::restore_original();
    AppState::flush(app);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Must happen before anything changes the ramp.
    gamma::save_original();
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        gamma::restore_original();
        default_hook(info);
    }));
    install_console_handler();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_popup(app, None)
        }))
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        on_shortcut(app, shortcut);
                    }
                })
                .build(),
        )
        .setup(|app| Ok(setup(app.handle())?))
        .on_window_event(|win, event| match event {
            WindowEvent::Focused(false) => {
                *core(win.app_handle()).last_hide.lock().unwrap() = Instant::now();
                let _ = win.hide();
            }
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = win.hide();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            set_brightness,
            set_night_mode,
            set_kelvin,
            set_schedule,
            set_language,
            install_update
        ])
        .build(tauri::generate_context!())
        .expect("error while building the app");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            shutdown(app);
        }
    });
}
