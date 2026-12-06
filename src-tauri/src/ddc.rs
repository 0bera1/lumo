//! DDC/CI brightness control (VCP code 0x10).
//!
//! All I2C traffic runs on a single worker thread. Writes are coalesced (only the
//! latest queued value is sent) and throttled to one per 100 ms. Some monitors return
//! stale values when read right after a write, so the value is only read once at
//! startup; the app state is the source of truth afterwards.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, GetVCPFeatureAndVCPFeatureReply, PHYSICAL_MONITOR,
    SetVCPFeature,
};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows::core::BOOL;

const VCP_BRIGHTNESS: u8 = 0x10;
const RETRIES: u32 = 3;
const RETRY_DELAY: Duration = Duration::from_millis(200);
const MIN_WRITE_INTERVAL: Duration = Duration::from_millis(100);

enum Cmd {
    Read(Sender<Option<(u32, u32)>>),
    Set(u8),
    Reenumerate,
    Quit,
}

/// Handle to the DDC worker thread.
pub struct Ddc {
    tx: Sender<Cmd>,
    thread: Option<JoinHandle<()>>,
}

impl Ddc {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("ddc".into())
            .spawn(move || worker(rx))
            .expect("failed to start DDC thread");
        Self {
            tx,
            thread: Some(thread),
        }
    }

    /// Reads brightness as a 0–100 percentage. Blocking; use only at startup.
    pub fn read_percent(&self) -> Option<u8> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx.send(Cmd::Read(reply_tx)).ok()?;
        let (cur, max) = reply_rx.recv_timeout(Duration::from_secs(3)).ok()??;
        let max = max.max(1);
        Some(((cur.min(max) * 100 + max / 2) / max) as u8)
    }

    /// Queues a brightness change (0–100 %). Returns immediately.
    pub fn set_percent(&self, value: u8) {
        let _ = self.tx.send(Cmd::Set(value.min(100)));
    }

    /// Drops cached monitor handles (after display changes or resume).
    pub fn reenumerate(&self) {
        let _ = self.tx.send(Cmd::Reenumerate);
    }

    pub fn shutdown(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Physical monitor handles plus each monitor's max brightness value.
struct Monitors {
    list: Vec<PHYSICAL_MONITOR>,
    max: Vec<u32>,
}

impl Monitors {
    fn enumerate() -> Self {
        let mut hmonitors: Vec<HMONITOR> = Vec::new();
        unsafe extern "system" fn collect(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
            unsafe { (*(data.0 as *mut Vec<HMONITOR>)).push(h) };
            true.into()
        }
        unsafe {
            let _ = EnumDisplayMonitors(
                None,
                None,
                Some(collect),
                LPARAM(&mut hmonitors as *mut _ as isize),
            );
        }

        let mut list = Vec::new();
        for h in hmonitors {
            let mut count = 0u32;
            if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(h, &mut count) }.is_err()
                || count == 0
            {
                continue;
            }
            let mut phys = vec![PHYSICAL_MONITOR::default(); count as usize];
            if unsafe { GetPhysicalMonitorsFromHMONITOR(h, &mut phys) }.is_ok() {
                list.extend(phys);
            }
        }
        let max = vec![100; list.len()];
        Self { list, max }
    }

    fn read(&mut self) -> Result<(u32, u32)> {
        for (i, m) in self.list.iter().enumerate() {
            for attempt in 0..RETRIES {
                let (mut cur, mut max) = (0u32, 0u32);
                let ok = unsafe {
                    GetVCPFeatureAndVCPFeatureReply(
                        m.hPhysicalMonitor,
                        VCP_BRIGHTNESS,
                        None,
                        &mut cur,
                        Some(&mut max),
                    )
                };
                if ok != 0 && max > 0 {
                    self.max[i] = max;
                    return Ok((cur, max));
                }
                if attempt + 1 < RETRIES {
                    thread::sleep(RETRY_DELAY);
                }
            }
        }
        bail!("no monitor answered the brightness read")
    }

    fn write(&self, percent: u8) -> Result<()> {
        if self.list.is_empty() {
            bail!("no DDC/CI monitors");
        }
        let mut all_ok = true;
        for (m, &max) in self.list.iter().zip(&self.max) {
            let value = (percent as u32 * max + 50) / 100;
            let ok = (0..RETRIES).any(|attempt| {
                if attempt > 0 {
                    thread::sleep(RETRY_DELAY);
                }
                unsafe { SetVCPFeature(m.hPhysicalMonitor, VCP_BRIGHTNESS, value) != 0 }
            });
            all_ok &= ok;
        }
        if all_ok {
            Ok(())
        } else {
            bail!("SetVCPFeature failed")
        }
    }
}

impl Drop for Monitors {
    fn drop(&mut self) {
        if !self.list.is_empty() {
            unsafe {
                let _ = DestroyPhysicalMonitors(&self.list);
            }
        }
    }
}

fn worker(rx: Receiver<Cmd>) {
    let mut monitors = Monitors::enumerate();
    let mut last_write = Instant::now() - MIN_WRITE_INTERVAL;
    let mut pending: Option<u8> = None;

    loop {
        // Wait for a command; if a write is pending, only until the throttle allows it.
        let cmd = match pending {
            Some(_) => {
                let wait = MIN_WRITE_INTERVAL.saturating_sub(last_write.elapsed());
                match rx.recv_timeout(wait) {
                    Ok(c) => Some(c),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            None => match rx.recv() {
                Ok(c) => Some(c),
                Err(_) => return,
            },
        };

        match cmd {
            Some(Cmd::Set(v)) => pending = Some(v), // coalesce: newest value wins
            Some(Cmd::Read(reply)) => {
                let mut r = monitors.read();
                if r.is_err() {
                    monitors = Monitors::enumerate();
                    r = monitors.read();
                }
                let _ = reply.send(r.ok());
            }
            Some(Cmd::Reenumerate) => {
                monitors = Monitors::enumerate();
                let _ = monitors.read(); // refresh max values; the value itself is ignored
            }
            Some(Cmd::Quit) => return,
            None => {}
        }

        if let Some(v) = pending
            && last_write.elapsed() >= MIN_WRITE_INTERVAL
        {
            pending = None;
            if monitors.write(v).is_err() {
                // Handles go stale after sleep, mode changes or replugging.
                monitors = Monitors::enumerate();
                let _ = monitors.write(v);
            }
            last_write = Instant::now();
        }
    }
}
