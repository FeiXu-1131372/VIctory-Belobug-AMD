//! Diagnostics: switches that change while the title runs, so that one run
//! measures both sides in the same scene. `VICTORY_AB=<seconds>,<switch>[,<switch>..]`:
//! every so many seconds, at a present, the next phase begins; switch number
//! n is on in the phases whose number has bit n, so that all combinations
//! come one after another, again and again, every other round in the reverse
//! order ([`combination`]). Each phase's frame times are
//! logged at its end (the frames of its first second left out). A switch
//! named here does not go by its own variable any more. Switches joined by
//! `+` (`VICTORY_AB=30,VICTORY_A+VICTORY_B`) are one group: on and off
//! together, as one bit, for the effect of the two together at the precision
//! of one switch.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

struct Asked {
    seconds: f64,
    switches: Vec<String>,
}

fn parse(text: &str) -> Option<Asked> {
    let mut parts = text.split(',').map(str::trim);
    let seconds = parts.next()?.parse::<f64>().ok().filter(|s| *s > 1.0)?;
    let switches: Vec<String> = parts.filter(|s| !s.is_empty()).map(str::to_string).collect();
    (!switches.is_empty() && switches.len() <= 8).then_some(Asked { seconds, switches })
}

fn asked() -> Option<&'static Asked> {
    static ASKED: OnceLock<Option<Asked>> = OnceLock::new();
    ASKED.get_or_init(|| parse(&std::env::var("VICTORY_AB").ok()?)).as_ref()
}

/// The switches that are on now, a bit each.
static BITS: AtomicU32 = AtomicU32::new(0);

/// Called at each phase change, for each switch, with what it was and is
/// ([`listen`]).
type Listener = fn(&str, bool, bool);
static LISTENERS: Mutex<Vec<Listener>> = Mutex::new(Vec::new());

/// `f` is called at each phase change, after the switches changed, with each
/// switch and what it was and is: for what is set once and must be set
/// again when its switch changes (the title's thread priorities,
/// `victory-hle`).
pub(crate) fn listen(f: Listener) {
    let mut all = LISTENERS.lock().unwrap_or_else(|e| e.into_inner());
    if !all.contains(&f) {
        all.push(f);
    }
}

/// Whether `switch` is on now, if it is one of those that change.
pub(crate) fn pick(switch: &str) -> Option<bool> {
    bit(switch).map(on)
}

/// The number of `switch` among those that change.
pub(crate) fn bit(switch: &str) -> Option<u32> {
    group_of(asked()?, switch)
}

/// The number of the group that holds `switch` (one switch, or several
/// joined by `+`).
fn group_of(asked: &Asked, switch: &str) -> Option<u32> {
    Some(asked.switches.iter().position(|s| s.split('+').any(|one| one.trim() == switch))? as u32)
}

/// Whether the switch of that number is on now.
pub(crate) fn on(bit: u32) -> bool {
    BITS.load(Relaxed) >> bit & 1 != 0
}

/// What the run has seen of the phase under way.
struct Phase {
    started: std::time::Instant,
    number: u64,
    began: std::time::Instant,
    last: std::time::Instant,
    drawn: u64,
    frames: Vec<f32>,
    draws: u64,
}

/// The switches on in phase `number` of `switches`: the phase's place in its
/// round, counted up in even rounds and down in odd ones. Counted up only, the
/// last switch was on in the second half of every round alone, and a scene
/// that grew lighter through each round read as that switch's gain: run 122,
/// `VICTORY_JOIN_PARTS` -7.2 ms fitted, -1.6 to -1.9 with the scene's draws
/// taken into account (in its round, 4,774 draws a frame down to 2,063).
/// Reversed every other round, each combination's mean place in a round is
/// the same, and a steady drift falls out over two rounds.
fn combination(number: u64, switches: usize) -> u32 {
    let n = 1u64 << switches;
    let place = number % n;
    (if (number / n).is_multiple_of(2) { place } else { n - 1 - place }) as u32
}

/// The frames' mean, median and nine tenths.
fn summary(frames: &mut [f32]) -> (f32, f32, f32) {
    if frames.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let mean = frames.iter().sum::<f32>() / frames.len() as f32;
    frames.sort_by(f32::total_cmp);
    (mean, frames[frames.len() / 2], frames[frames.len() * 9 / 10])
}

/// The title's present ends on this thread. `change`: called when another
/// phase begins, before any switch changes, with what `switch` is and what it
/// will be.
pub(crate) fn presented(change: impl Fn(&str, bool, bool)) {
    let Some(asked) = asked() else {
        return;
    };
    if ENDED.load(Relaxed) {
        return;
    }
    static PHASE: Mutex<Option<Phase>> = Mutex::new(None);
    let now = std::time::Instant::now();
    let drawn = crate::draw::drawn();
    let mut phase = PHASE.lock().unwrap_or_else(|e| e.into_inner());
    // `VICTORY_AB_DRAWS=<n>`: the phases begin at the first frame of at least
    // so many draws (the world), every switch off until then. Loading is
    // when the title crashed in 352-355 and 360 (a null write in its own
    // code), with switches that change our timing flipped meanwhile.
    if phase.is_none() {
        static LEAST: OnceLock<u64> = OnceLock::new();
        static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let least = *LEAST.get_or_init(|| std::env::var("VICTORY_AB_DRAWS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0));
        let this = drawn.saturating_sub(LAST.swap(drawn, Relaxed));
        if this < least {
            return;
        }
    }
    let p = phase.get_or_insert_with(|| Phase {
        started: now,
        number: 0,
        began: now,
        last: now,
        drawn,
        frames: Vec::new(),
        draws: 0,
    });
    if (now - p.began).as_secs_f64() > 1.0 {
        p.frames.push((now - p.last).as_secs_f32() * 1000.0);
        p.draws += drawn.saturating_sub(p.drawn);
    }
    (p.last, p.drawn) = (now, drawn);
    let number = ((now - p.started).as_secs_f64() / asked.seconds) as u64;
    if number == p.number {
        return;
    }
    let bits = |number: u64| combination(number, asked.switches.len());
    let over = most_phases().is_some_and(|most| number >= most);
    let (was, will) = (bits(p.number), if over { 0 } else { bits(number) });
    let (mean, median, most) = summary(&mut p.frames);
    let on: Vec<&str> = asked.switches.iter().enumerate().filter(|(n, _)| was >> n & 1 != 0).map(|(_, s)| s.as_str()).collect();
    tracing::info!(
        "A/B phase {} bits {was} on [{}]: {} frames, mean {mean:.1} ms, median {median:.1}, p90 {most:.1}, {:.0} draws a frame",
        p.number,
        on.join(" "),
        p.frames.len(),
        p.draws as f64 / p.frames.len().max(1) as f64
    );
    // (Each switch of a group on its own: callers know single names.)
    for (n, group) in asked.switches.iter().enumerate() {
        for switch in group.split('+').map(str::trim) {
            change(switch, was >> n & 1 != 0, will >> n & 1 != 0);
        }
    }
    BITS.store(will, Relaxed);
    let listeners = LISTENERS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for (n, group) in asked.switches.iter().enumerate() {
        for switch in group.split('+').map(str::trim) {
            for f in &listeners {
                f(switch, was >> n & 1 != 0, will >> n & 1 != 0);
            }
        }
    }
    (p.number, p.began, p.draws) = (number, now, 0);
    p.frames.clear();
    if over {
        ENDED.store(true, Relaxed);
        tracing::info!("A/B phases over after {number} (VICTORY_AB_PHASES): every switch off from here");
    }
}

/// `VICTORY_AB_PHASES=<n>`: after so many phases every switch is off for the
/// rest of the run, and [`ended`] says so (for a look that would spoil the
/// phases' timing, such as `VICTORY_UPCOPY_CHECK=rest`). Unset, the phases
/// go on to the end.
fn most_phases() -> Option<u64> {
    static MOST: OnceLock<Option<u64>> = OnceLock::new();
    *MOST.get_or_init(|| std::env::var("VICTORY_AB_PHASES").ok().and_then(|v| v.trim().parse().ok()).filter(|&n| n > 0))
}

static ENDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the phases are over ([`most_phases`]).
pub(crate) fn ended() -> bool {
    ENDED.load(Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_and_seconds_are_read_and_frames_summed_up() {
        let a = parse("10, VICTORY_A,VICTORY_B").unwrap();
        assert_eq!((a.seconds, a.switches), (10.0, vec!["VICTORY_A".to_string(), "VICTORY_B".to_string()]));
        assert!(parse("10").is_none());
        assert!(parse("x,VICTORY_A").is_none());
        assert!(parse("0,VICTORY_A").is_none());
        assert_eq!(summary(&mut [30.0, 10.0, 20.0]), (20.0, 20.0, 30.0));
        assert_eq!(summary(&mut []), (0.0, 0.0, 0.0));
        // Two switches: up, then down, then up again.
        let order: Vec<u32> = (0..12).map(|n| combination(n, 2)).collect();
        assert_eq!(order, [0, 1, 2, 3, 3, 2, 1, 0, 0, 1, 2, 3]);
        // Over two rounds every combination's places add up to the same.
        for switches in 1..=3 {
            let n = 1u64 << switches;
            let mut places = vec![0u64; n as usize];
            for number in 0..2 * n {
                places[combination(number, switches) as usize] += number % n;
            }
            assert!(places.iter().all(|&p| p == n - 1), "{switches}: {places:?}");
        }
        assert_eq!(pick("VICTORY_NONE_SUCH"), None);
        // A group: its switches share one bit; a name inside another does not match.
        let g = parse("30,VICTORY_A+VICTORY_B, VICTORY_C").unwrap();
        assert_eq!(g.switches, vec!["VICTORY_A+VICTORY_B".to_string(), "VICTORY_C".to_string()]);
        assert_eq!((group_of(&g, "VICTORY_A"), group_of(&g, "VICTORY_B"), group_of(&g, "VICTORY_C")), (Some(0), Some(0), Some(1)));
        assert_eq!(group_of(&g, "VICTORY_A+VICTORY_B"), None);
        assert_eq!(group_of(&g, "VICTORY_AB"), None);
    }
}
