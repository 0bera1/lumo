//! Night mode via the display gamma ramp.
//!
//! A worker thread owns the active ramp: it fades between temperatures, re-applies
//! the ramp when Windows/the driver resets it, and restores the original ramp on exit.

use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};

pub const NEUTRAL_K: u32 = 6500;
pub const WARMEST_K: u32 = 2700;

/// Fade steps used when toggling night mode (20 × 50 ms ≈ 1 s).
pub const FADE_TOGGLE: u32 = 20;
/// Fade steps used when moving the temperature slider.
pub const FADE_ADJUST: u32 = 5;

const FADE_TICK: Duration = Duration::from_millis(50);
const POLL_INTERVAL: Duration = Duration::from_secs(3);

/// R[256], G[256], B[256] — the layout expected by `SetDeviceGammaRamp`.
pub type Ramp = [[u16; 256]; 3];

// ---------------------------------------------------------------------------
// Colour maths

/// Tanner Helland's blackbody approximation, returning RGB in 0..=255.
fn helland(kelvin: f64) -> [f64; 3] {
    let t = kelvin / 100.0;
    let r = if t <= 66.0 {
        255.0
    } else {
        329.698727446 * (t - 60.0).powf(-0.1332047592)
    };
    let g = if t <= 66.0 {
        99.4708025861 * t.ln() - 161.1195681661
    } else {
        288.1221695283 * (t - 60.0).powf(-0.0755148492)
    };
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.5177312231 * (t - 10.0).ln() - 305.0447927307
    };
    [r, g, b].map(|c| c.clamp(0.0, 255.0))
}

/// Per-channel multipliers relative to 6500 K, so 6500 K is exactly neutral (1.0).
pub fn kelvin_to_multipliers(kelvin: u32) -> [f64; 3] {
    if kelvin >= NEUTRAL_K {
        return [1.0; 3];
    }
    let white = helland(NEUTRAL_K as f64);
    let c = helland(kelvin as f64);
    [0, 1, 2].map(|i| (c[i] / white[i]).clamp(0.0, 1.0))
}

pub fn build_ramp(kelvin: u32) -> Ramp {
    let m = kelvin_to_multipliers(kelvin);
    let mut ramp = [[0u16; 256]; 3];
    for (ch, row) in ramp.iter_mut().enumerate() {
        for (i, v) in row.iter_mut().enumerate() {
            *v = ((i as f64 * 257.0) * m[ch]).round().clamp(0.0, 65535.0) as u16;
        }
    }
    ramp
}

// ---------------------------------------------------------------------------
// Device access

static ORIGINAL: OnceLock<Ramp> = OnceLock::new();

fn read_ramp() -> Option<Ramp> {
    let mut ramp = [[0u16; 256]; 3];
    unsafe {
        let dc = GetDC(None);
        let ok = GetDeviceGammaRamp(dc, ramp.as_mut_ptr().cast()).as_bool();
        ReleaseDC(None, dc);
        ok.then_some(ramp)
    }
}

fn write_ramp(ramp: &Ramp) -> bool {
    unsafe {
        let dc = GetDC(None);
        let ok = SetDeviceGammaRamp(dc, ramp.as_ptr().cast()).as_bool();
        ReleaseDC(None, dc);
        ok
    }
}

/// Remembers the ramp in use at startup. Call once before changing anything.
pub fn save_original() {
    let current = read_ramp();
    // A clearly warm ramp is most likely left over from a killed previous run,
    // not a calibration: use neutral instead and clear the tint right away.
    let leftover = current.is_some_and(|r| (r[2][255] as f64) < 0.97 * r[0][255] as f64);
    let ramp = match current {
        Some(r) if !leftover => r,
        _ => build_ramp(NEUTRAL_K),
    };
    if leftover {
        write_ramp(&ramp);
    }
    let _ = ORIGINAL.set(ramp);
}

/// Puts the startup ramp back. Safe to call from any thread, panic hooks included.
pub fn restore_original() {
    let ramp = ORIGINAL
        .get()
        .copied()
        .unwrap_or_else(|| build_ramp(NEUTRAL_K));
    write_ramp(&ramp);
}

// ---------------------------------------------------------------------------
// Worker

enum Cmd {
    /// `None` turns night mode off (fades back to neutral, then restores the original ramp).
    Target {
        kelvin: Option<u32>,
        steps: u32,
    },
    Reapply,
    Quit,
}

pub struct Night {
    tx: Sender<Cmd>,
    thread: Option<JoinHandle<()>>,
}

impl Night {
    /// `on_min_kelvin` is called when Windows rejects a ramp and a new warmest
    /// accepted temperature is discovered.
    pub fn spawn(on_min_kelvin: impl Fn(u32) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("gamma".into())
            .spawn(move || Worker::new(Box::new(on_min_kelvin)).run(rx))
            .expect("failed to start gamma thread");
        Self {
            tx,
            thread: Some(thread),
        }
    }

    pub fn set(&self, kelvin: Option<u32>, steps: u32) {
        let _ = self.tx.send(Cmd::Target { kelvin, steps });
    }

    pub fn reapply(&self) {
        let _ = self.tx.send(Cmd::Reapply);
    }

    pub fn shutdown(&mut self) {
        let _ = self.tx.send(Cmd::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Worker {
    on_min_kelvin: Box<dyn Fn(u32) + Send>,
    min_kelvin: u32,
    active: bool,
    current: f64,
    target: f64,
    step: f64,
    steps_left: u32,
    applied: Option<Ramp>,
}

impl Worker {
    fn new(on_min_kelvin: Box<dyn Fn(u32) + Send>) -> Self {
        Self {
            on_min_kelvin,
            min_kelvin: WARMEST_K,
            active: false,
            current: NEUTRAL_K as f64,
            target: NEUTRAL_K as f64,
            step: 0.0,
            steps_left: 0,
            applied: None,
        }
    }

    fn run(mut self, rx: Receiver<Cmd>) {
        let mut next_tick = Instant::now() + POLL_INTERVAL;
        loop {
            match rx.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
                Ok(Cmd::Target { kelvin, steps }) => {
                    let was_fading = self.steps_left > 0;
                    self.active = kelvin.is_some();
                    self.target = kelvin.unwrap_or(NEUTRAL_K) as f64;
                    if steps == 0 {
                        self.current = self.target;
                        self.steps_left = 0;
                        self.render();
                    } else {
                        self.step = (self.target - self.current) / steps as f64;
                        self.steps_left = steps;
                        if !was_fading {
                            next_tick = Instant::now();
                        }
                    }
                }
                Ok(Cmd::Reapply) => {
                    if self.active || self.steps_left > 0 {
                        self.applied = None;
                        self.render();
                    }
                }
                Ok(Cmd::Quit) | Err(RecvTimeoutError::Disconnected) => {
                    restore_original();
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {
                    if self.steps_left > 0 {
                        self.steps_left -= 1;
                        self.current = if self.steps_left == 0 {
                            self.target
                        } else {
                            self.current + self.step
                        };
                        self.render();
                    } else if self.active {
                        self.verify();
                    }
                    let interval = if self.steps_left > 0 {
                        FADE_TICK
                    } else {
                        POLL_INTERVAL
                    };
                    next_tick = Instant::now() + interval;
                }
            }
        }
    }

    fn render(&mut self) {
        let kelvin = self.current.round() as u32;
        if !self.active && kelvin >= NEUTRAL_K {
            restore_original();
            self.applied = None;
        } else {
            self.apply(kelvin);
        }
    }

    /// Applies `kelvin`; if Windows rejects the ramp, warms less (+100 K) until accepted.
    fn apply(&mut self, kelvin: u32) {
        let mut k = kelvin.clamp(self.min_kelvin, NEUTRAL_K);
        loop {
            let ramp = build_ramp(k);
            if write_ramp(&ramp) {
                self.applied = Some(ramp);
                if k > self.min_kelvin && k > kelvin {
                    self.min_kelvin = k;
                    (self.on_min_kelvin)(k);
                }
                return;
            }
            if k >= NEUTRAL_K {
                return;
            }
            k = ((k / 100 + 1) * 100).min(NEUTRAL_K);
        }
    }

    /// Cheap fallback for ramp resets we did not get a message for.
    fn verify(&mut self) {
        let expected = self.applied;
        if expected.is_none() || read_ramp() != expected {
            self.applied = None;
            self.render();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_is_identity() {
        assert_eq!(kelvin_to_multipliers(NEUTRAL_K), [1.0; 3]);
        let ramp = build_ramp(NEUTRAL_K);
        for row in ramp {
            for (i, v) in row.iter().enumerate() {
                assert_eq!(*v as usize, i * 257);
            }
        }
    }

    #[test]
    fn warm_reduces_blue_more_than_green() {
        for k in [2700, 3400, 4500, 5500] {
            let [r, g, b] = kelvin_to_multipliers(k);
            assert_eq!(r, 1.0, "{k} K red");
            assert!(g < 1.0 && b < g, "{k} K: g={g} b={b}");
        }
    }

    #[test]
    fn warmer_is_monotonic() {
        let mut prev = kelvin_to_multipliers(NEUTRAL_K);
        for k in (WARMEST_K..NEUTRAL_K).rev().step_by(100) {
            let m = kelvin_to_multipliers(k);
            assert!(m[1] <= prev[1] && m[2] <= prev[2], "{k} K");
            prev = m;
        }
    }

    #[test]
    fn ramp_is_increasing_and_bounded() {
        let ramp = build_ramp(WARMEST_K);
        for row in ramp {
            assert_eq!(row[0], 0);
            assert!(row.windows(2).all(|w| w[0] <= w[1]));
        }
        assert_eq!(ramp[0][255], 65535);
        assert!(ramp[2][255] < ramp[1][255]);
    }
}
