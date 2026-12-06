//! Automatic night mode between two local times.

use std::thread;
use std::time::Duration;

use windows::Win32::System::SystemInformation::GetLocalTime;

use crate::state::Schedule;

const CHECK_INTERVAL: Duration = Duration::from_secs(20);

/// Parses "HH:MM" into minutes since midnight.
pub fn parse_hm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Whether `now` (minutes since midnight) is inside the night window.
/// The window may wrap past midnight (e.g. 22:00–07:00).
pub fn is_night(schedule: &Schedule, now: u32) -> Option<bool> {
    let (start, end) = (parse_hm(&schedule.start)?, parse_hm(&schedule.end)?);
    Some(if start <= end {
        now >= start && now < end
    } else {
        now >= start || now < end
    })
}

pub fn now_minutes() -> u32 {
    let t = unsafe { GetLocalTime() };
    t.wHour as u32 * 60 + t.wMinute as u32
}

/// Calls `tick` periodically on a background thread.
pub fn spawn(tick: impl Fn() + Send + 'static) {
    thread::Builder::new()
        .name("schedule".into())
        .spawn(move || {
            loop {
                tick();
                thread::sleep(CHECK_INTERVAL);
            }
        })
        .expect("failed to start schedule thread");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sched(start: &str, end: &str) -> Schedule {
        Schedule {
            start: start.into(),
            end: end.into(),
        }
    }

    #[test]
    fn parses_times() {
        assert_eq!(parse_hm("22:00"), Some(1320));
        assert_eq!(parse_hm("07:05"), Some(425));
        assert_eq!(parse_hm("24:00"), None);
        assert_eq!(parse_hm("bad"), None);
    }

    #[test]
    fn window_wrapping_midnight() {
        let s = sched("22:00", "07:00");
        assert_eq!(is_night(&s, 23 * 60), Some(true));
        assert_eq!(is_night(&s, 3 * 60), Some(true));
        assert_eq!(is_night(&s, 7 * 60), Some(false));
        assert_eq!(is_night(&s, 12 * 60), Some(false));
    }

    #[test]
    fn window_same_day() {
        let s = sched("13:00", "15:00");
        assert_eq!(is_night(&s, 14 * 60), Some(true));
        assert_eq!(is_night(&s, 16 * 60), Some(false));
    }
}
