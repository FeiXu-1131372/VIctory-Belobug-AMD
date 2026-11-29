//! The `VICTORY_*` on/off switches (`VICTORY_D3D12_DEBUG=1` and its siblings).

use std::ffi::OsStr;

/// Whether a switch's value turns it on: it is set, and is not `0`.
///
/// A switch used to be on whenever its variable existed, so `VICTORY_D3D12_WARP=0` (typed to switch it off, or left
/// over from comparing two runs) still selected the software adapter. Any other value keeps the old meaning.
fn value_is_on(value: Option<&OsStr>) -> bool {
    value.is_some_and(|v| v != "0")
}

/// Whether the environment variable `name` switches something on.
pub(crate) fn on(name: &str) -> bool {
    value_is_on(std::env::var_os(name).as_deref())
}

/// A switch that is on unless its variable is `0`, read once; with
/// `VICTORY_AB` naming it (diagnostics builds, `crate::ab`), on and off while
/// the title runs.
#[cfg(windows)]
#[macro_export]
#[doc(hidden)]
macro_rules! toggled {
    ($name:literal) => {{
        #[cfg(feature = "diagnostics")]
        {
            static BIT: std::sync::OnceLock<Result<bool, u32>> = std::sync::OnceLock::new();
            match BIT.get_or_init(|| match $crate::ab::bit($name) {
                Some(bit) => Err(bit),
                None => Ok(std::env::var_os($name).is_none_or(|v| v != "0")),
            }) {
                Ok(on) => *on,
                Err(bit) => $crate::ab::on(*bit),
            }
        }
        #[cfg(not(feature = "diagnostics"))]
        {
            static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            *ON.get_or_init(|| std::env::var_os($name).is_none_or(|v| v != "0"))
        }
    }};
}

/// Whether the card the host will use is an NVIDIA one (vendor `0x10de`),
/// asked once and before the device is made
/// (`victory_shader::emit::host::preferred_adapter_vendor`), so that the
/// settings read early can depend on it.
#[cfg(windows)]
pub(crate) fn nvidia_card() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| victory_shader::emit::host::preferred_adapter_vendor() == Some(0x10de))
}

/// The settings that are on by default on an NVIDIA card, as (name, value).
///
/// Measured on an RTX 5070 Ti (docs/findings-nvidia.md, "win4096 three
/// times, and the two together", and the A/B/A/B after it): the windows on
/// the card and small title buffers' card copies take the shaders' reads of
/// them off the bus (the card had 4.4 GB of them in the PC's memory, read
/// over PCIe with resizable BAR off), and renderer ports 2, 6 and 7 lighten
/// the submitting thread; together 8.9-10.5 fps in the room became 13-14.
/// Port 1 is not among them: on NVIDIA it puts the title's view heap in the
/// PC's memory, and the frame took twice as long. Untested on AMD, where
/// none of this changes. `VICTORY_WC_NO_BACK` (shader writes into the
/// title's write-combined memory, copies of 1 MiB and more, left on the card)
/// joined after four A/B pairs on the RTX 5070 Ti, each in its favour: about
/// +9 % (13.9 against 12.8 fps), the copies in the card's memory about 3 ms
/// less a frame. `VICTORY_RESOURCE_WATCH` (the title's blocks of 1 MiB and
/// more in write-watched memory; read in victory-hle's xmem) joined after two
/// A/B pairs, both in its favour: 15.7 against 14.4 fps, the 20 MB buffer's
/// whole copies (6 ms and 42 MB a frame) and its 21 MB a frame sent up gone.
/// `VICTORY_WINDOWS_BAR_MB=4096` (windows in card memory the CPU maps and
/// fills, `D3D12_HEAP_TYPE_GPU_UPLOAD`) joined after one A/B pair with
/// resizable BAR on: 19.3 against 17.7 fps, the copies in the card's memory
/// about 2 ms less a frame. Without resizable BAR the driver offers no such
/// memory and the windows go to the card as before.
#[cfg(windows)]
pub(crate) const NVIDIA_DEFAULTS: [(&str, &str); 12] = [
    ("VICTORY_CARD_WINDOWS_MB", "4096"),
    ("VICTORY_CARD_BUFFERS_MIN_KB", "64"),
    ("VICTORY_PORT_DESCRIPTORS", "1"),
    ("VICTORY_PORT_GUARD", "1"),
    ("VICTORY_PORT_JOURNAL", "1"),
    ("VICTORY_WC_NO_BACK", "1"),
    ("VICTORY_RESOURCE_WATCH", "1"),
    ("VICTORY_WINDOWS_BAR_MB", "4096"),
    // Joined after one in-run alternation (124, 20 phases of 20 s with the
    // scene's draws as covariate): -2.7 to -3.0 +-0.9 ms a frame. The lists'
    // closing moves to the thread that settles flights.
    ("VICTORY_CLOSED_LISTS", "1"),
    // Joined after two in-run alternations (366, 367; `[touched-take-1130]`):
    // the copies in the card's memory 2.5-3.7 ms a frame less on the
    // submitting thread, the walk over some 3,600 copies 16 times a frame
    // gone, the same ranges taken, the picture right. The frame's own
    // figure did not settle (few calm seconds per combination).
    ("VICTORY_CARD_TOUCHED", "1"),
    // With the ray-tracing structure builder (`VICTORY_BVH_BUILDER=1`): the
    // 2,048 pages taken from faults were gone at frame 1,957 (eyes-rt), and
    // from then on the structures read zeros and the card took 167 ms a
    // frame (2.7 fps). 16,384 (rt-faults) ran out at frame 3,403, and taking
    // fewer (a page on its second fault, rt-repeat) or giving the oldest back
    // (rt-evict) darkened the rooms: the pages are the title's structures.
    // With 49,152, the most held at all (rt-cap), 25,314 were taken by frame
    // ~5,500, the rooms right, 55-58 ms a frame late in the run; up to 3 GiB
    // of card memory. Without the builder nothing faults this many pages.
    ("VICTORY_MEMORY_FAULT_PAGES", "49152"),
    // Joined after two in-run alternations (379, 380; `[written-only-1130]`):
    // the refresh rounds halved (40 to 20 a frame), the submitting thread's
    // work 1.7 ms a frame less in 380's calm seconds (45.2 to 43.5, 21 and
    // 17 seconds), the picture right.
    ("VICTORY_ROUND_WRITTEN_ONLY", "1"),
];

/// The value of the setting `name`: as set, or else, on an NVIDIA card and
/// unless `VICTORY_NVIDIA_DEFAULTS=0`, its value in [`NVIDIA_DEFAULTS`].
#[cfg(windows)]
pub(crate) fn or_nvidia(name: &str) -> Option<String> {
    if let Ok(value) = std::env::var(name) {
        return Some(value);
    }
    // Tests see what they set, whatever card the machine running them has.
    if cfg!(test) {
        return None;
    }
    let (_, value) = NVIDIA_DEFAULTS.iter().find(|(n, _)| *n == name)?;
    nvidia_defaults().then(|| (*value).to_owned())
}

/// Whether [`NVIDIA_DEFAULTS`] apply: an NVIDIA card, and not
/// `VICTORY_NVIDIA_DEFAULTS=0`. Said once, with what is set by hand.
#[cfg(windows)]
fn nvidia_defaults() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var_os("VICTORY_NVIDIA_DEFAULTS").is_none_or(|v| v != "0");
        let on = asked && nvidia_card();
        if on {
            let by_hand: Vec<&str> =
                NVIDIA_DEFAULTS.iter().filter(|(n, _)| std::env::var_os(n).is_some()).map(|(n, _)| *n).collect();
            tracing::info!(
                ?by_hand,
                "NVIDIA card: {} on by default (VICTORY_NVIDIA_DEFAULTS=0 turns them off; what is set by hand stays)",
                NVIDIA_DEFAULTS.iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join(" ")
            );
        } else if !asked && nvidia_card() {
            tracing::info!("NVIDIA card: its default settings off (VICTORY_NVIDIA_DEFAULTS=0)");
        }
        on
    })
}

#[cfg(test)]
mod tests {
    use super::value_is_on;
    use std::ffi::OsStr;

    #[test]
    fn unset_is_off() {
        assert!(!value_is_on(None));
    }

    #[test]
    fn zero_is_off() {
        assert!(!value_is_on(Some(OsStr::new("0"))));
    }

    #[test]
    fn one_is_on() {
        assert!(value_is_on(Some(OsStr::new("1"))));
    }

    #[test]
    fn other_values_keep_their_old_meaning() {
        // Documented as `=1`; anything else that was on before stays on: only `0` is new.
        for value in ["", "true", "yes", "2", "00", " 0", "0 "] {
            assert!(value_is_on(Some(OsStr::new(value))), "{value:?}");
        }
    }
}
