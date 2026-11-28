//! Renderer port #5: the title's constant buffers read by the card where the
//! title has them (`VICTORY_PORT_CBV=1`, off by default; read in [`on`]).
//!
//! What the console allows: a constant buffer anywhere on 16 bytes. What
//! D3D12 asks: a constant buffer view on 256. So the layer made every
//! constant buffer a draw's tables name afresh at each submission: a copy of
//! its bytes (out of title memory, on the CPU) into upload memory of its own
//! on 256, and a view of that ([`crate::draw`]'s tables, `defer_constants`):
//! ~23,000 a frame of the city, ~9 MB, and as many steps of the submitting
//! thread. With renderer port 1 (`VICTORY_PORT_CONSTANTS=1`) the memory they
//! are copied out of is the card's to read in place already.
//!
//! What is done here instead: shaders are translated to read constant buffers
//! as raw bytes (`victory_shader::emit::constants_raw`): a table's through
//! the raw twin of its slot, a root one as a root SRV. A raw view starts on 16
//! bytes, a root SRV on 4. So a constant buffer of a table in title memory in
//! place is a raw view of the title's bytes, made in the twin of its slot,
//! and nothing is copied or done at submission; a root one is bound at its
//! address as root SRVs are. Constant buffers anywhere else are copied as
//! before (the twin of their slot is a raw view of the copy, as it was).
//! The twin of a title slot that holds a constant buffer view is a raw view
//! of its bytes too (it was a constant buffer view: a raw read through one
//! on AMD has no end).
//!
//! A host whose view heap has no raw twins (`victory_shader::emit::raw_views`
//! is 0: a card that caps the heap at 1,000,000 views) has no twin to make
//! that view in. There a table's constant buffer is copied as before and
//! read as a constant buffer view; only root ones gain. With
//! `VICTORY_PORT_CBV_SLOT=1` ([`in_slot_on`]; off by default, not measured)
//! such a host's shaders read a table's constant buffer as raw bytes through
//! its slot itself, and that slot is made the raw view: the table is made
//! afresh for each draw in slots the host fills, so the slot is its own.
//! [`path`] names the way a buffer takes; the frame-rate line counts by it.
//!
//! What it assumes: what the card reads of a constant buffer at a draw is
//! what the title's CPU wrote before it submitted, as for every other title
//! buffer in place (renderer port 1): before, the copy at submission was
//! taken then whatever the title wrote after. The title writes its constants
//! into a ring it waits on its fences for.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Whether renderer port #5 is on: the shaders' side
/// (`victory_shader::emit::constants_raw`) and the host's views follow the
/// same switch.
pub(crate) fn on() -> bool {
    victory_shader::emit::constants_raw()
}

/// Whether a table's constant buffer in title memory in place is given to the
/// card where it is (on with the port; `VICTORY_PORT_CBV_PLACE=0`: copied as
/// before, and read through the raw twin all the same). With
/// `VICTORY_AB=<s>,VICTORY_PORT_CBV_PLACE` (diagnostics builds) on and off
/// while the title runs: both sides measured in one run.
pub(crate) fn in_place_on() -> bool {
    on() && crate::toggled!("VICTORY_PORT_CBV_PLACE")
}

/// Whether, on a host without raw twins, a table's constant buffer is read as
/// raw bytes through its slot itself, which the host then makes a raw view of
/// its bytes (`VICTORY_PORT_CBV_SLOT=1` with the port; off by default, and not
/// measured). Read in `victory_shader::emit::constants_raw_in_slot`: the
/// shaders' side follows the same switch. Nothing changes where the host has
/// twins.
pub(crate) fn in_slot_on() -> bool {
    victory_shader::emit::constants_raw_in_slot()
}

/// Whether this host's shaders read a table's constant buffer as raw bytes
/// through its slot itself: [`in_slot_on`] on a host without raw twins. A
/// table such a shader reads must then be one the host made afresh: the
/// title's own slots hold constant buffer views.
pub(crate) fn slot_route() -> bool {
    in_slot_on() && victory_shader::emit::raw_views() == 0
}

/// The way a table's constant buffer goes to the card with the port on
/// ([`path`]): what [`took`] counts by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Path {
    /// Read where the title has it, through the raw twin of its slot.
    InPlaceTwin,
    /// Copied as before: not title memory in place.
    CopiedNotInPlace,
    /// Copied as before: in place, but not on 16 bytes.
    CopiedNotOnSixteen,
    /// Copied as before, and read as a constant buffer view: the host's view
    /// heap has no raw twins (`victory_shader::emit::raw_views` is 0: a host
    /// whose heaps have no room for them, or `VICTORY_RAW_VIEWS=0`).
    CopiedNoTwin,
    /// Without twins, with [`in_slot_on`]: read where the title has it,
    /// through a raw view made in its slot itself.
    InPlaceSlot,
    /// Without twins, with [`in_slot_on`]: copied (not in place, or not on 16
    /// bytes), and the copy read as raw bytes through its slot itself.
    CopiedRawSlot,
}

/// The way of a table's constant buffer. `twins`: the host's view heap has
/// raw twins; `in_slot`: [`in_slot_on`]; `in_place`: its bytes are title
/// memory in place; `on_sixteen`: a raw view of them was made where they are
/// (they begin on 16 bytes). With twins `in_slot` changes nothing; without
/// twins and without it nothing else is asked.
pub(crate) fn path(twins: bool, in_slot: bool, in_place: bool, on_sixteen: bool) -> Path {
    match (twins, in_slot, in_place, on_sixteen) {
        (true, _, false, _) => Path::CopiedNotInPlace,
        (true, _, true, false) => Path::CopiedNotOnSixteen,
        (true, _, true, true) => Path::InPlaceTwin,
        (false, false, ..) => Path::CopiedNoTwin,
        (false, true, true, true) => Path::InPlaceSlot,
        (false, true, ..) => Path::CopiedRawSlot,
    }
}

/// Since the last line: tables' constant buffers given in place, their bytes;
/// copied as before because not in place, because not on 16 bytes; title
/// slots' constant buffers whose twin is a raw view; tables' constant buffers
/// copied as before because the host has no raw twins; copied and read as raw
/// bytes through their own slot; tables that declare a constant buffer and
/// were not made afresh, whose draw was dropped ([`not_afresh`]).
static STATS: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];

/// With [`slot_route`]: a table that declares a constant buffer could not be
/// made afresh (no table at the root, no heap, a sampler heap or a table off
/// 32 bytes, no host heap, or longer than the dynamic slots), so its draw is
/// dropped rather than read the title's own slot, a constant buffer view, as
/// raw bytes. The draw also counts among the frame line's dropped ones, where
/// nothing tells it from a draw without a pipeline; here it has a number of
/// its own and a warning the first time.
pub(crate) fn not_afresh() {
    STATS[7].fetch_add(1, Relaxed);
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        tracing::warn!(
            "a table that declares a constant buffer was not made afresh: its draw is dropped (VICTORY_PORT_CBV_SLOT=1)"
        )
    });
}

/// A table's constant buffer of `size` bytes went `path`.
pub(crate) fn took(path: Path, size: u32) {
    let stat = match path {
        Path::InPlaceTwin | Path::InPlaceSlot => {
            STATS[1].fetch_add(u64::from(size), Relaxed);
            0
        }
        Path::CopiedNotInPlace => 2,
        Path::CopiedNotOnSixteen => 3,
        Path::CopiedNoTwin => 5,
        Path::CopiedRawSlot => 6,
    };
    STATS[stat].fetch_add(1, Relaxed);
}

/// Says once, when a view heap is made with the port on, which way this host
/// takes tables' constant buffers: `twins`, whether the heap has raw twins.
pub(crate) fn say_path(twins: bool) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if !on() {
        return;
    }
    ONCE.call_once(|| {
        if twins {
            tracing::info!(
                "renderer port 5 (VICTORY_PORT_CBV=1): tables' constant buffers are read through the raw twins of their slots, \
                 in place where the title has them on 16 bytes{}",
                if in_slot_on() { " (VICTORY_PORT_CBV_SLOT=1 changes nothing on a host with twins)" } else { "" }
            );
        } else if in_slot_on() {
            tracing::info!(
                "renderer port 5 (VICTORY_PORT_CBV=1): this host's view heap has no raw twins (no room for them, or \
                 VICTORY_RAW_VIEWS=0); with VICTORY_PORT_CBV_SLOT=1 tables' constant buffers are read as raw bytes through \
                 their own slots, in place where the title has them on 16 bytes"
            );
        } else {
            tracing::info!(
                "renderer port 5 (VICTORY_PORT_CBV=1): tables' constant buffers are copied as before and read as constant buffer \
                 views: this host's view heap has no raw twins (no room for them, or VICTORY_RAW_VIEWS=0)"
            );
        }
    });
}

/// A title slot's constant buffer view got a raw twin.
pub(crate) fn twinned() {
    STATS[4].fetch_add(1, Relaxed);
}

/// Whether a constant buffer at host address `gpu` can be a raw view of
/// those bytes: on 16 bytes.
pub(crate) fn raw_ok(gpu: u64) -> bool {
    gpu.is_multiple_of(16)
}

/// For the frame-rate line.
pub(crate) fn log(frames: f64) {
    if !on() {
        return;
    }
    // The dropped draws as a count since the start, not a mean per frame: a
    // few in a thousand frames would print as 0, and one is one too many.
    let dropped = STATS[7].load(Relaxed);
    let s: Vec<f64> = STATS[..7].iter().map(|s| s.swap(0, Relaxed) as f64 / frames.max(1e-9)).collect();
    tracing::info!(
        "renderer port 5 (VICTORY_PORT_CBV=1) per frame: {:.0} tables' constant buffers read by the card in place ({:.1} KB not copied, \
         no step at submission); copied as before: {:.0} not in place, {:.0} not on 16 bytes, {:.0} because the host has no raw twins; \
         {:.0} copied and read as raw bytes through their own slot (VICTORY_PORT_CBV_SLOT=1), \
         {} tables not made afresh whose draw was dropped for it since the start (a count, not per frame); \
         {:.0} title slots' constant buffers with a raw twin",
        s[0],
        s[1] / 1024.0,
        s[2],
        s[3],
        s[5],
        s[6],
        dropped,
        s[4],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_views_need_sixteen_bytes() {
        assert!(raw_ok(0x3500_0010));
        assert!(raw_ok(0x3500_0100));
        assert!(!raw_ok(0x3500_0008));
        assert!(!raw_ok(0x3500_0004));
    }

    /// Every combination, for a host with raw twins and for one without.
    #[test]
    fn a_tables_constant_buffer_takes_the_path_its_host_has() {
        // With twins: in place and on 16 bytes, or copied and why. The switch
        // for a host without them changes nothing.
        for in_slot in [false, true] {
            assert_eq!(path(true, in_slot, true, true), Path::InPlaceTwin);
            assert_eq!(path(true, in_slot, true, false), Path::CopiedNotOnSixteen);
            assert_eq!(path(true, in_slot, false, true), Path::CopiedNotInPlace);
            assert_eq!(path(true, in_slot, false, false), Path::CopiedNotInPlace);
        }
        // Without twins and without the switch: copied, whatever the rest.
        for (in_place, on_sixteen) in [(true, true), (true, false), (false, true), (false, false)] {
            assert_eq!(path(false, false, in_place, on_sixteen), Path::CopiedNoTwin, "{in_place} {on_sixteen}");
        }
        // Without twins, with the switch: in place and on 16 bytes through
        // the slot itself, else a copy read as raw bytes there.
        assert_eq!(path(false, true, true, true), Path::InPlaceSlot);
        assert_eq!(path(false, true, true, false), Path::CopiedRawSlot);
        assert_eq!(path(false, true, false, true), Path::CopiedRawSlot);
        assert_eq!(path(false, true, false, false), Path::CopiedRawSlot);
    }
}
