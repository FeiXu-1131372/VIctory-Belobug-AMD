//! Causal probes: a known delay put into one stage of the frame, to see whether the frame grows by as
//! much. If it does, the frame waits for that stage, and making the stage faster can show; if the frame
//! hardly moves, the stage has slack, and no cut to it can show (as tonight's cuts to the submitting
//! thread did not: `VICTORY_SEND_BESIDE` took 6.6-6.9 ms off it, and its other parts grew by as much).
//! The method is the one causal profilers such as Coz use, by slowing down instead of speeding up.
//!
//! A third, [`told`], delays what tells the title the card is done (the relay's read-backs, bottom-of-pipe writes
//! and fence signals): the title's frame throttle waits on those (`[bc-prof-1128]`), so it asks whether the
//! loop title, submission, card, landing and back to the title is what the frame waits for, and not one stage's
//! work. A timeline cannot say: it does not see who ends a wait on memory.
//!
//! Diagnostics only, never for play: all are off unless set, and a run with one says so in its log.
//! Either can join the in-run alternation (`VICTORY_AB=30,VICTORY_DELAY_SUBMIT_US`, [`crate::ab`]): it is
//! then on in every other phase, with its own variable's microseconds or its default, and one run
//! measures both sides in the same scene.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Microseconds spun, since the start, by [`submit`], [`present`] and [`told`].
static SPUN: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// The probe's microseconds: its variable's, or `default` when only the in-run alternation names it
/// (`alternated`); 0, off, otherwise. At most 0.1 s.
fn read(name: &'static str, value: Option<String>, alternated: bool, default: u64) -> u64 {
    let set = value.and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0);
    let us = (if set > 0 { set } else if alternated { default } else { 0 }).min(100_000);
    if us > 0 {
        let how = if alternated { "in every other phase of VICTORY_AB" } else { "always" };
        tracing::warn!("causal probe on: {name}={us} {how} (a delay put in on purpose, for measuring only)");
    }
    us
}

/// Whether the probe acts now: in its phases when the alternation names it, else whenever it has
/// microseconds. (The alternation is in diagnostics builds only.)
fn now(name: &str) -> bool {
    #[cfg(all(windows, feature = "diagnostics"))]
    return crate::ab::pick(name).unwrap_or(true);
    #[cfg(not(all(windows, feature = "diagnostics")))]
    return !name.is_empty();
}

/// Whether the in-run alternation names the probe.
fn alternated(name: &str) -> bool {
    #[cfg(all(windows, feature = "diagnostics"))]
    return crate::ab::bit(name).is_some();
    #[cfg(not(all(windows, feature = "diagnostics")))]
    return name.is_empty();
}

fn spin(us: u64, spun: &AtomicU64) -> u64 {
    if us == 0 {
        return 0;
    }
    let end = Instant::now() + Duration::from_micros(us);
    while Instant::now() < end {
        std::hint::spin_loop();
    }
    spun.fetch_add(us, Ordering::Relaxed) / us + 1
}

/// Said at the 1,024th delay and each doubling after it: the probe acted.
fn say(name: &str, n: u64, spun: &AtomicU64) {
    if n >= 1024 && n.is_power_of_two() {
        tracing::info!("causal probe {name}: {n} delays so far, {:.0} ms spun", spun.load(Ordering::Relaxed) as f64 / 1e3);
    }
}

/// `VICTORY_DELAY_SUBMIT_US=<n>` (off by default; for measuring only): the submitting thread spins `n`
/// microseconds at the start of each submission it prepares (`Host::submit`, under the submission
/// lock), as `n` more microseconds of its own work would take. About 17 submissions a frame: 600 (the
/// default in the alternation) is about 10 ms a frame.
pub(crate) fn submit() {
    const NAME: &str = "VICTORY_DELAY_SUBMIT_US";
    static US: OnceLock<u64> = OnceLock::new();
    let us = *US.get_or_init(|| read(NAME, std::env::var("VICTORY_DELAY_SUBMIT_US").ok(), alternated(NAME), 600));
    if us > 0 && now(NAME) {
        say(NAME, spin(us, &SPUN[0]), &SPUN[0]);
    }
}

/// `VICTORY_DELAY_PRESENT_US=<n>` (off by default; for measuring only): the title's thread spins `n`
/// microseconds when its present call comes in, before anything of the present is done
/// (`queue::present`): the title's own frame is longer by as much (10,000, 10 ms, in the alternation
/// by default).
pub(crate) fn present() {
    const NAME: &str = "VICTORY_DELAY_PRESENT_US";
    static US: OnceLock<u64> = OnceLock::new();
    let us = *US.get_or_init(|| read(NAME, std::env::var("VICTORY_DELAY_PRESENT_US").ok(), alternated(NAME), 10_000));
    if us > 0 && now(NAME) {
        say(NAME, spin(us, &SPUN[1]), &SPUN[1]);
    }
}

/// `VICTORY_DELAY_TOLD_US=<n>` (off by default; for measuring only): the relay's thread spins `n` microseconds
/// before it tells the title what a landing finished (`Host::relay_land`): its read-backs, bottom-of-pipe writes
/// and fence signals all come that much later, and so do the landings behind it on that thread. About 10
/// landings a frame: 1,000 (the default in the alternation) is about 10 ms a frame. The relay's thread works
/// some 12-19 ms of a 41-78 ms frame (run 130), so that much more leaves it time to spare: what the frame does
/// is the delay's, not a thread out of time.
pub(crate) fn told() {
    const NAME: &str = "VICTORY_DELAY_TOLD_US";
    static US: OnceLock<u64> = OnceLock::new();
    let us = *US.get_or_init(|| read(NAME, std::env::var("VICTORY_DELAY_TOLD_US").ok(), alternated(NAME), 1_000));
    if us > 0 && now(NAME) {
        say(NAME, spin(us, &SPUN[2]), &SPUN[2]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_probe_is_off_unless_set_and_capped() {
        assert_eq!(read("X", None, false, 600), 0);
        assert_eq!(read("X", Some("junk".into()), false, 600), 0);
        assert_eq!(read("X", Some(" 300 ".into()), false, 600), 300);
        assert_eq!(read("X", Some("999999999".into()), false, 600), 100_000);
        // In the alternation: its own number, or the default.
        assert_eq!(read("X", None, true, 600), 600);
        assert_eq!(read("X", Some("300".into()), true, 600), 300);
        assert!(now("VICTORY_NONE_SUCH"));
        assert!(!alternated("VICTORY_NONE_SUCH"));
        let spun = AtomicU64::new(0);
        let at = Instant::now();
        assert_eq!(spin(200, &spun), 1);
        assert!(at.elapsed() >= Duration::from_micros(200));
        assert_eq!(spin(200, &spun), 2);
        assert_eq!(spin(0, &spun), 0);
        assert_eq!(spun.load(Ordering::Relaxed), 400);
    }
}
