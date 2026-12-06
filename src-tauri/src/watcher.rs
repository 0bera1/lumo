//! Notifies about display mode changes and resume from sleep.
//!
//! Uses a hidden top-level window: message-only windows (HWND_MESSAGE) do not receive
//! broadcast messages such as WM_DISPLAYCHANGE and WM_POWERBROADCAST.

use std::sync::OnceLock;
use std::thread;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, PBT_APMRESUMEAUTOMATIC,
    PBT_APMRESUMESUSPEND, RegisterClassW, WM_DISPLAYCHANGE, WM_POWERBROADCAST, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

static CALLBACK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let resumed = msg == WM_POWERBROADCAST
        && (wparam.0 as u32 == PBT_APMRESUMEAUTOMATIC || wparam.0 as u32 == PBT_APMRESUMESUSPEND);
    if (msg == WM_DISPLAYCHANGE || resumed)
        && let Some(cb) = CALLBACK.get()
    {
        cb();
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Starts the watcher thread; `on_change` runs on that thread for every event.
pub fn spawn(on_change: impl Fn() + Send + Sync + 'static) {
    if CALLBACK.set(Box::new(on_change)).is_err() {
        return;
    }
    thread::Builder::new()
        .name("display-watch".into())
        .spawn(|| unsafe {
            let Ok(module) = GetModuleHandleW(None) else {
                return;
            };
            let class = w!("LumoDisplayWatcher");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: module.into(),
                lpszClassName: class,
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                return;
            }
            // Never shown; WS_EX_TOOLWINDOW keeps it out of Alt+Tab.
            let Ok(_hwnd) = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class,
                w!("Lumo"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(module.into()),
                None,
            ) else {
                return;
            };
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        })
        .expect("failed to start display watcher");
}
