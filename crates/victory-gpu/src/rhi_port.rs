//! Title memory classified at birth (`VICTORY_RHI_PORT`, off by default,
//! NVIDIA only): memory the GPU never writes is never compared, fetched or
//! landed, and no step waits for a flight on its account.
//!
//! What the title does (game_scarlett_master.exe 1.0.2.1, the routine at
//! image +0x1e86440, see `port`): one reservation of five regions, split,
//! each region asked for with a protection of its own: 0x1004, 0x1404,
//! 0x8404, 0x2404, 0x2004 in order. The first two hold views, the third the
//! frame allocator's chunks (constants and view tables, `port_alloc`), the
//! last two what a planner (+0xcc8170) lays out for the GPU's work. The
//! title's 174 MB buffer is regions three to five; the skinning passes
//! write through one view of all of it (`host::card_steps`), so every
//! submission that runs them declares the whole buffer written, and its
//! compare, its landing and the waits of later steps on it cover the ring
//! of constants too.
//!
//! The protection's 0x2000 bit says the GPU may write the memory (an xmem
//! test of the console's protections; [guess] for the others). The first
//! three regions lack it. With `=1` a declared shader write of title memory
//! is cut to what lies outside memory without the bit ([`clip`]); with `=2`
//! nothing is cut, and what the compare finds changed in such memory is
//! counted as missed ([`moved`]), by protection: the cut is safe only if
//! that stays 0. `=2` also counts, per 64 KiB block of the big regions with
//! the bit, what was sent up (the CPU wrote it) and what was fetched (the
//! GPU wrote it), so the blocks that only the GPU writes can be told.
//!
//! The regions are told by xmem as the title asks for memory, with the
//! protection it asks for ([`title_memory_region`]), the parts of a
//! reservation it splits among them: no patch of the title.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, RwLock};

/// The console's protection bit for memory the GPU may write.
const GPU_WRITE: u32 = 0x2000;
/// Blocks counted in `=2`.
const BLOCK: u64 = 64 * 1024;
/// Regions counted block by block, and said one by one, in `=2`: the big
/// ones (the 174 MB buffer's last two regions).
const BIG: u64 = 32 << 20;

/// `VICTORY_RHI_PORT`: 0 off (the default); 1 the heap born write-watched
/// (below: xmem gives the pages mapped into the title's split GPU memory
/// write-watched memory of ours, found by the kernel with no guards) and
/// declared shader writes cut out of title memory the GPU never writes;
/// 2 the heap write-watched too, but nothing cut: what the cut would miss
/// is counted (`VICTORY_REFRESH_CHECK=1` checks the refreshes; run 305
/// found no miss in the heap in 4 minutes, but the check costs a run half
/// its frame rate). On
/// an NVIDIA card only; AMD keeps the old path. Untested on AMD.
pub(crate) fn mode() -> u8 {
    static MODE: OnceLock<u8> = OnceLock::new();
    *MODE.get_or_init(|| {
        let asked = match std::env::var("VICTORY_RHI_PORT").as_deref() {
            Ok("1") => 1,
            Ok("2") => 2,
            _ => 0,
        };
        if asked == 0 {
            return 0;
        }
        if !crate::switch::nvidia_card() {
            tracing::info!("VICTORY_RHI_PORT is for NVIDIA cards: off on this one");
            return 0;
        }
        tracing::info!(mode = asked, "title memory classified at birth (VICTORY_RHI_PORT)");
        asked
    })
}

/// A region of title memory and the protection it was asked for with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region {
    start: u64,
    end: u64,
    protect: u32,
}

impl Region {
    fn gpu_writes(&self) -> bool {
        self.protect & GPU_WRITE != 0
    }
}

/// The regions, by start; none overlaps another.
type Regions = BTreeMap<u64, Region>;

static REGIONS: RwLock<Regions> = RwLock::new(BTreeMap::new());

/// The regions that meet `[from, to)`, in order.
fn meeting(all: &Regions, from: u64, to: u64) -> impl Iterator<Item = &Region> {
    // The one that starts before `from` and may reach into it, then those
    // that start inside.
    let before = all.range(..from).next_back().map(|(_, r)| r).filter(|r| r.end > from);
    before.into_iter().chain(all.range(from..to).map(|(_, r)| r))
}

/// `[from, to)` out of the table (the parts of regions outside it stay).
fn remove(all: &mut Regions, from: u64, to: u64) {
    let met: Vec<Region> = meeting(all, from, to).copied().collect();
    for r in met {
        all.remove(&r.start);
        if r.start < from {
            all.insert(r.start, Region { end: from, ..r });
        }
        if r.end > to {
            all.insert(to, Region { start: to, ..r });
        }
    }
}

/// `region` in the table, over what it covers of the others.
fn insert(all: &mut Regions, region: Region) {
    remove(all, region.start, region.end);
    all.insert(region.start, region);
}

/// The title asked for `[at, at + len)` with the console's protection
/// `protect` (xmem's `XMemVirtualAlloc`; a part of a reservation it split
/// is asked for again, with a protection of its own). A protection without
/// access (0x1: a reservation the title asks for again in parts) says
/// nothing of the memory: what it covers is left out.
pub fn title_memory_region(at: usize, len: usize, protect: u32) {
    if len == 0 || mode() == 0 {
        return;
    }
    let region = Region { start: at as u64, end: (at + len) as u64, protect };
    let mut all = REGIONS.write().unwrap_or_else(|e| e.into_inner());
    if protect & 0xff == 0x1 {
        remove(&mut all, region.start, region.end);
        return;
    }
    // Said for the 1st, 2nd, 4th.. region of each protection.
    static SAID: Mutex<Option<HashMap<u32, u64>>> = Mutex::new(None);
    let n = {
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        let n = said.get_or_insert_with(Default::default).entry(protect).or_default();
        *n += 1;
        *n
    };
    if n.is_power_of_two() {
        tracing::info!(
            start = format_args!("{at:#x}"),
            len = format_args!("{len:#x}"),
            protect = format_args!("{protect:#x}"),
            gpu_writes = region.gpu_writes(),
            n,
            "a region of title memory, classified at birth (VICTORY_RHI_PORT)"
        );
    }
    insert(&mut all, region);
}

/// The title let go of `[at, at + len)` (`len` 0: of the allocation at `at`,
/// with the parts that follow it without a gap).
pub(crate) fn freed(at: usize, len: usize) {
    if mode() == 0 {
        return;
    }
    let mut all = REGIONS.write().unwrap_or_else(|e| e.into_inner());
    if len == 0 {
        let Some(first) = all.get(&(at as u64)).copied() else {
            return;
        };
        let mut end = first.end;
        while let Some(next) = all.get(&end) {
            end = next.end;
        }
        remove(&mut all, first.start, end);
        return;
    }
    remove(&mut all, at as u64, at.saturating_add(len) as u64);
}

/// The parts of `[from, to)` outside regions the GPU never writes, if any
/// such region meets it (`None`: all of it stays).
fn cut(regions: &Regions, from: u64, to: u64) -> Option<Vec<(u64, u64)>> {
    let mut parts = Vec::new();
    let mut at = from;
    let mut met = false;
    for r in meeting(regions, from, to).filter(|r| !r.gpu_writes()) {
        met = true;
        if r.start > at {
            parts.push((at, r.start));
        }
        at = at.max(r.end);
    }
    if !met {
        return None;
    }
    if at < to {
        parts.push((at, to));
    }
    Some(parts)
}

/// Bytes of declared shader writes since the last line: met memory the GPU
/// never writes, and the part of them in it, cut (`=1`) or that a cut
/// would take (`=2`).
static DECLARED: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// Whether declared writes are cut now: with `=1`, and with `VICTORY_AB`
/// naming `VICTORY_RHI_PORT` (diagnostics) in its phases with the switch
/// on, so that one run measures both sides. Turning the cut on or off
/// between submissions is as safe as the cut itself: what it leaves out is
/// memory no shader writes (what `=2` checks).
fn cutting(mode: u8) -> bool {
    #[cfg(all(windows, feature = "diagnostics"))]
    if mode == 1
        && let Some(on) = crate::ab::pick("VICTORY_RHI_PORT")
    {
        return on;
    }
    mode == 1
}

/// A shader may write `[address, address + len)` of title memory: the
/// parts that stay declared, as (address, len), or `None` for all of it.
pub(crate) fn clip(address: usize, len: usize) -> Option<Vec<(usize, usize)>> {
    let mode = mode();
    if mode == 0 || len == 0 {
        return None;
    }
    let (from, to) = (address as u64, (address + len) as u64);
    let parts = {
        let all = REGIONS.read().unwrap_or_else(|e| e.into_inner());
        cut(&all, from, to)?
    };
    let kept: u64 = parts.iter().map(|&(a, b)| b - a).sum();
    DECLARED[0].fetch_add(len as u64, Relaxed);
    DECLARED[1].fetch_add(len as u64 - kept, Relaxed);
    if !cutting(mode) {
        return None;
    }
    Some(parts.into_iter().map(|(a, b)| (a as usize, (b - a) as usize)).collect())
}

/// The title's own copies on the card into memory the GPU never writes,
/// the last [`COPIES`] of them as `[start, end)` (`=2`): what the compare
/// finds changed there is the copy's, not a shader's the cut would miss.
static COPIED: Mutex<std::collections::VecDeque<(u64, u64)>> = Mutex::new(std::collections::VecDeque::new());
const COPIES: usize = 4096;

/// A copy of the title's, done on the card, writes `[address, address +
/// len)` (not cut: a copy writes wherever the title tells it to).
pub(crate) fn copied(address: usize, len: usize) {
    if mode() != 2 || len == 0 {
        return;
    }
    let (from, to) = (address as u64, (address + len) as u64);
    let never = {
        let all = REGIONS.read().unwrap_or_else(|e| e.into_inner());
        meeting(&all, from, to).any(|r| !r.gpu_writes())
    };
    if never {
        let mut copied = COPIED.lock().unwrap_or_else(|e| e.into_inner());
        if copied.len() == COPIES {
            copied.pop_front();
        }
        copied.push_back((from, to));
        COPIED_BYTES.fetch_add(len as u64, Relaxed);
    }
}

/// Bytes of those copies since the start.
static COPIED_BYTES: AtomicU64 = AtomicU64::new(0);

/// Sent up: the CPU's bytes went to the card.
pub(crate) const UP: usize = 0;
/// Fetched: the compare found them changed on the card.
pub(crate) const FETCHED: usize = 1;

#[derive(Default)]
struct Counts {
    /// Since the last line, per region (by start): bytes sent up, fetched.
    bytes: HashMap<u64, [u64; 2]>,
    /// Per 64 KiB block of big regions the GPU may write: which ways it
    /// moved (bit 1 up, bit 2 fetched), since the start.
    blocks: HashMap<u64, u8>,
    /// Bytes fetched in memory the GPU never writes (what `=1` would miss)
    /// since the start, by the region's protection.
    missed: BTreeMap<u32, u64>,
    /// The first few of those, for the log.
    missed_at: Vec<(u64, u64, u32)>,
    /// Bytes fetched there that a copy of the title's had written.
    by_copies: u64,
}

static COUNTS: Mutex<Option<Counts>> = Mutex::new(None);

/// Offsets `ranges` of the copy of `span` (title address, bytes) went `way`
/// (`=2` only).
pub(crate) fn moved(way: usize, span: (u64, u64), ranges: impl Iterator<Item = (usize, usize)>) {
    if mode() != 2 {
        return;
    }
    let (start, end) = (span.0, span.0 + span.1);
    let mine: Vec<Region> = {
        let all = REGIONS.read().unwrap_or_else(|e| e.into_inner());
        meeting(&all, start, end).copied().collect()
    };
    if mine.is_empty() {
        return;
    }
    let copies: Vec<(u64, u64)> = if way == FETCHED && mine.iter().any(|r| !r.gpu_writes()) {
        COPIED.lock().unwrap_or_else(|e| e.into_inner()).iter().copied().collect()
    } else {
        Vec::new()
    };
    let mut counts = COUNTS.lock().unwrap_or_else(|e| e.into_inner());
    let counts = counts.get_or_insert_with(Default::default);
    for (lo, hi) in ranges.filter(|r| r.0 < r.1) {
        let (a, b) = (start + lo as u64, start + hi as u64);
        for r in mine.iter().filter(|r| r.start < b && r.end > a) {
            let (a, b) = (a.max(r.start), b.min(r.end));
            counts.bytes.entry(r.start).or_default()[way] += b - a;
            if r.gpu_writes() {
                if r.end - r.start >= BIG {
                    for block in (a - r.start) / BLOCK..=(b - 1 - r.start) / BLOCK {
                        *counts.blocks.entry(r.start + block * BLOCK).or_default() |= 1 << way;
                    }
                }
            } else if way == FETCHED && copies.iter().any(|&(c, e)| c < b && e > a) {
                counts.by_copies += b - a;
            } else if way == FETCHED {
                *counts.missed.entry(r.protect).or_default() += b - a;
                if counts.missed_at.len() < 8 {
                    counts.missed_at.push((a, b - a, r.protect));
                }
            }
        }
    }
}

/// For the log, over `frames` frames.
pub(crate) fn line(frames: f64) {
    private_line();
    pull_line(frames);
    if mode() == 0 || frames <= 0.0 {
        return;
    }
    let declared = DECLARED.each_ref().map(|d| d.swap(0, Relaxed) as f64 / frames / 1e6);
    tracing::info!(
        "VICTORY_RHI_PORT: declared shader writes per frame meeting memory the GPU never writes: {:.1} MB, {:.1} MB of them in it, {}",
        declared[0],
        declared[1],
        if mode() == 1 { "cut" } else { "that a cut would take" }
    );
    if mode() != 2 {
        return;
    }
    let regions: Vec<Region> = REGIONS.read().unwrap_or_else(|e| e.into_inner()).values().copied().collect();
    let mut counts = COUNTS.lock().unwrap_or_else(|e| e.into_inner());
    let counts = counts.get_or_insert_with(Default::default);
    // Per protection: bytes up and fetched, and the regions with either.
    let mut by: BTreeMap<u32, (u64, u64, u32)> = BTreeMap::new();
    for r in &regions {
        let [up, fetched] = counts.bytes.remove(&r.start).unwrap_or_default();
        if up + fetched > 0 {
            let e = by.entry(r.protect).or_default();
            *e = (e.0 + up, e.1 + fetched, e.2 + 1);
        }
        // The 174 MB buffer's regions, one by one (the GPU's with their
        // blocks): the big ones, and the frame ring.
        if r.end - r.start < BIG && r.protect != 0x8404 {
            continue;
        }
        let mut ways = [0u32; 4];
        for (_, w) in counts.blocks.iter().filter(|&(&b, _)| b >= r.start && b < r.end) {
            ways[*w as usize & 3] += 1;
        }
        tracing::info!(
            "VICTORY_RHI_PORT=2: region {:#x}+{:#x} (protection {:#x}, GPU {}): per frame {:.2} MB up, {:.2} MB fetched; 64 KiB blocks since the start: {} up only, {} fetched only, {} both",
            r.start,
            r.end - r.start,
            r.protect,
            if r.gpu_writes() { "writes" } else { "never writes" },
            up as f64 / frames / 1e6,
            fetched as f64 / frames / 1e6,
            ways[1],
            ways[2],
            ways[3]
        );
    }
    counts.bytes.clear();
    for (protect, (up, fetched, n)) in by {
        tracing::info!(
            "VICTORY_RHI_PORT=2: protection {protect:#x} (GPU {}): per frame {:.2} MB up, {:.2} MB fetched, in {n} regions",
            if protect & GPU_WRITE != 0 { "writes" } else { "never writes" },
            up as f64 / frames / 1e6,
            fetched as f64 / frames / 1e6,
        );
    }
    tracing::info!(
        by_copies = counts.by_copies,
        copied = COPIED_BYTES.load(Relaxed),
        missed = ?counts.missed.iter().map(|(p, n)| format!("{p:#x}: {n}")).collect::<Vec<_>>(),
        first = ?counts.missed_at.iter().map(|&(a, n, p)| format!("{a:#x}+{n:#x} ({p:#x})")).collect::<Vec<_>>(),
        "VICTORY_RHI_PORT=2: bytes the GPU changed where its protection says it never writes, since the start, apart from the title's copies' (missed: none, for =1 to be safe)"
    );
}

// ---------------------------------------------------------------------------
// The heap born write-watched (`VICTORY_RHI_PORT=1` or `=2`).
//
// Why: the 185 MB heap is a placeholder the title fills with its physical
// pages (`XMemMapPhysicalPages`), which the runtime maps as views of a
// section; the kernel's write watch refuses views, so the title's writes to
// the heap were found only by guards: every first write to a 64 KiB block
// after a refresh faulted on the title's thread, and each refresh asked the
// guards and made blocks read-only again. Run 163's timeline (all threads,
// per frame): 23.8 ms in faults looked at, 6.8 ms asking the guards, 4.9 ms
// in `VirtualProtect`, 6.6 ms waiting for the guards' lock; the fault book
// (`probes\faultbook`, 20261128-214153) put about half of the ~400 faults a
// frame in the heap.
//
// What: xmem gives the pages mapped into the heap's split parts private
// memory with the write watch (`MEM_WRITE_WATCH`), their bytes copied in,
// in place of a view; the kernel tells what was written, as for the title's
// other memory, and nothing is guarded there. A part goes back to a view of
// its pages, its bytes copied back first, when the title unmaps it, maps its
// pages at another address too, or has DirectStorage write them
// ([`title_memory_private`] is told each). Measured on this PC (a test of
// the calls, 2026-11-29 14:20): a split placeholder replaced by such memory
// is watched, and goes back to a placeholder and a view.
//
// [guess]: that the title maps the heap's pages once and leaves them (its
// creator maps them at start); a part given back while another thread of
// the title writes it would lose that write. The counts below say how often
// any part went back, and why.

/// Parts of title memory with private write-watched memory in place of a
/// view of their pages: start to end.
static PRIVATE: RwLock<BTreeMap<u64, u64>> = RwLock::new(BTreeMap::new());
/// How many parts [`PRIVATE`] holds (0: nothing to look at).
static PRIVATE_N: AtomicU64 = AtomicU64::new(0);
/// Since the start: parts made and their bytes; parts given back because
/// the title unmapped them, because their pages were mapped elsewhere, or
/// because DirectStorage wrote them.
static PRIVATE_COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// Why a part of [`PRIVATE`] changed ([`title_memory_private`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Private {
    /// Made: its pages' bytes copied in, write-watched from now on.
    Made = 0,
    /// Given back: the title unmapped it.
    Unmapped = 2,
    /// Given back: its pages are to be mapped at another address too.
    Aliased = 3,
    /// Given back: DirectStorage writes its pages.
    Streamed = 4,
}

/// Whether xmem gives the heap's split parts write-watched memory
/// ([`Private`]).
pub fn private_heap() -> bool {
    mode() != 0
}

/// xmem made `[at, at + len)` write-watched private memory, or gave it back
/// to a view of its pages, and why.
pub fn title_memory_private(at: usize, len: usize, what: Private) {
    if len == 0 {
        return;
    }
    let (from, to) = (at as u64, (at + len) as u64);
    let mut all = PRIVATE.write().unwrap_or_else(|e| e.into_inner());
    if what == Private::Made {
        all.insert(from, to);
        PRIVATE_COUNTS[0].fetch_add(1, Relaxed);
        PRIVATE_COUNTS[1].fetch_add(len as u64, Relaxed);
        if PRIVATE_COUNTS[0].load(Relaxed).is_power_of_two() {
            tracing::info!(
                start = format_args!("{at:#x}"),
                len = format_args!("{len:#x}"),
                "title memory write-watched in place of a view of its pages (VICTORY_RHI_PORT)"
            );
        }
    } else {
        let met: Vec<(u64, u64)> = all.range(..to).filter(|&(_, &e)| e > from).map(|(&s, &e)| (s, e)).collect();
        for (s, e) in met {
            all.remove(&s);
            if s < from {
                all.insert(s, from);
            }
            if e > to {
                all.insert(to, e);
            }
        }
        PRIVATE_COUNTS[what as usize].fetch_add(1, Relaxed);
        if what != Private::Unmapped {
            tracing::info!(
                start = format_args!("{at:#x}"),
                len = format_args!("{len:#x}"),
                why = ?what,
                "write-watched title memory given back to a view of its pages (VICTORY_RHI_PORT)"
            );
        }
    }
    PRIVATE_N.store(all.len() as u64, Relaxed);
}

/// Whether `[start, end)` meets write-watched private memory of the heap.
/// The write-watched parts that cover `[start, end)` whole, cut to it,
/// when there are two or more: the kernel refuses to be asked about a range
/// of several reservations, and the parts are each one (run 304: the 174 MB
/// buffer spans three, and every refresh of it copied it whole). `None` if
/// some of the range is no part.
pub(crate) fn private_parts(start: usize, end: usize) -> Option<Vec<(usize, usize)>> {
    if PRIVATE_N.load(Relaxed) == 0 {
        return None;
    }
    let all = PRIVATE.read().unwrap_or_else(|e| e.into_inner());
    let first = all.range(..=start as u64).next_back().map_or(start as u64, |(&s, _)| s);
    let mut parts = Vec::new();
    let mut at = start as u64;
    for (&s, &e) in all.range(first..end as u64) {
        if e <= at {
            continue;
        }
        if s > at {
            return None;
        }
        parts.push((at as usize, e.min(end as u64) as usize));
        at = e;
        if at >= end as u64 {
            break;
        }
    }
    (at >= end as u64 && parts.len() >= 2).then_some(parts)
}

/// Whether `at` is in a write-watched part.
pub(crate) fn private_at(at: usize) -> bool {
    private_meets(at, at + 1)
}

pub(crate) fn private_meets(start: usize, end: usize) -> bool {
    if PRIVATE_N.load(Relaxed) == 0 {
        return false;
    }
    let all = PRIVATE.read().unwrap_or_else(|e| e.into_inner());
    all.range(..end as u64).next_back().is_some_and(|(_, &e)| e > start as u64)
}

/// `VICTORY_RHI_GUARDS=1` (off by default; in one run with
/// `VICTORY_AB=<s>,VICTORY_RHI_GUARDS`, diagnostics builds): the heap's
/// write-watched memory is found by the guards all the same, as before, so
/// that one run compares the two finders on the same memory. Whether
/// `[start, end)` is to be guarded rather than asked of the kernel.
pub(crate) fn guard_instead(start: usize, end: usize) -> bool {
    if PRIVATE_N.load(Relaxed) == 0 {
        return false;
    }
    #[cfg(feature = "diagnostics")]
    if let Some(on) = crate::ab::pick("VICTORY_RHI_GUARDS") {
        return on && private_meets(start, end);
    }
    static ON: OnceLock<bool> = OnceLock::new();
    // Read here, once.
    *ON.get_or_init(|| std::env::var("VICTORY_RHI_GUARDS").is_ok_and(|v| v.trim() == "1")) && private_meets(start, end)
}

/// The part being given back now (start, end; 0, 0 when none), and parts
/// given back lately: an access of the title's that faulted there is made
/// again once the part is a view ([`wait_given_back`]).
static GIVING: [std::sync::atomic::AtomicUsize; 2] = [const { std::sync::atomic::AtomicUsize::new(0) }; 2];
static GIVEN: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());
/// Held for writing while a part is given back.
static GATE: RwLock<()> = RwLock::new(());

thread_local! {
    /// The address this thread's last access made again faulted at.
    static AGAIN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// xmem: `work` gives `[at, at + len)` back to a view of its pages. It
/// makes the part read-only first, then copies its bytes out, frees it and
/// maps the view: an access of the title's in between faults, waits here
/// and is made again on the view (no write is lost; [`wait_given_back`]).
pub fn title_memory_giving_back(at: usize, len: usize, work: impl FnOnce()) {
    let _gate = GATE.write().unwrap_or_else(|e| e.into_inner());
    GIVING[1].store(at + len, Relaxed);
    GIVING[0].store(at, Relaxed);
    work();
    {
        let mut given = GIVEN.lock().unwrap_or_else(|e| e.into_inner());
        given.push((at, at + len));
        let n = given.len();
        if n > 64 {
            given.drain(..n - 64);
        }
    }
    GIVING[0].store(0, Relaxed);
    GIVING[1].store(0, Relaxed);
}

/// The fault handler: an access to `at` faulted. Whether it is to be made
/// again: the part is being given back (then this waits until it is a
/// view), or was given back lately and this thread did not just make the
/// same access again.
pub(crate) fn wait_given_back(at: usize) -> bool {
    if PRIVATE_COUNTS[2..].iter().all(|n| n.load(Relaxed) == 0) && GIVING[1].load(Relaxed) == 0 {
        return false;
    }
    let (from, to) = (GIVING[0].load(Relaxed), GIVING[1].load(Relaxed));
    if at >= from && at < to {
        drop(GATE.read().unwrap_or_else(|e| e.into_inner()));
        AGAIN.set(at);
        return true;
    }
    if AGAIN.replace(0) == at {
        return false;
    }
    let lately = GIVEN.try_lock().is_ok_and(|g| g.iter().any(|&(s, e)| at >= s && at < e));
    if lately {
        AGAIN.set(at);
    }
    lately
}

// ---------------------------------------------------------------------------
// The writers' census (`VICTORY_RHI_CENSUS=<s>`, off by default).
//
// Who writes the title memory the GPU may write, for hooks that would tell
// those writes as the frame allocator's journal tells the ring's: for 1,200
// frames from `<s>` seconds after the first frame line, every guard fault in
// a region told by xmem is counted by region, by the faulting instruction,
// and, where that is outside the title's image (the runtime's memcpy, say),
// by the return address on top of the stack (the caller of a leaf copy
// routine; [guess] for others). Guard faults only: with the heap
// write-watched, its writers are seen in `VICTORY_RHI_GUARDS`'s phases.
// Also, all along: the title's page mappings into the regions, and those
// that map pages shown at another address too.

/// The title's image, for the census's names (told by the launcher).
static IMAGE: [std::sync::atomic::AtomicUsize; 2] = [const { std::sync::atomic::AtomicUsize::new(0) }; 2];

/// The launcher: the title's image is `[base, base + size)`.
pub fn title_image(base: usize, size: usize) {
    IMAGE[0].store(base, Relaxed);
    IMAGE[1].store(size, Relaxed);
}

/// Slots of the census's table: a key (the region's start over 64 KiB in
/// the upper 28 bits; the site in the lower 35, and bit 35 for "a caller,
/// not the faulting instruction") and a count. Open addressing; what finds
/// the table full is dropped and counted.
const SLOTS: usize = 4096;
static KEYS: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];
static HITS: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];
/// Faults counted, dropped (table full), and the census's first and last
/// frame (0: not begun).
static CENSUS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// The title's mappings into the regions, those of pages shown elsewhere too.
static MAPPINGS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// About a minute: with the heap write-watched its writers fault only in
/// `VICTORY_RHI_GUARDS`'s phases of `VICTORY_AB` (30 s each), so the census
/// spans one of each.
const CENSUS_FRAMES: u64 = 1200;

/// The census's start, seconds after the first frame line (`None`: off).
fn census_at() -> Option<u64> {
    static AT: OnceLock<Option<u64>> = OnceLock::new();
    // Read here, once: `VICTORY_RHI_CENSUS`.
    *AT.get_or_init(|| std::env::var("VICTORY_RHI_CENSUS").ok().and_then(|v| v.trim().parse().ok()))
}

/// The key of `site` in the region starting at `region`.
fn census_key(region: u64, site: u64, caller: bool) -> u64 {
    (region >> 16) << 36 | (site & ((1 << 35) - 1)) | u64::from(caller) << 35
}

fn census_count(key: u64) {
    let mut i = (key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 52) as usize % SLOTS;
    for _ in 0..SLOTS {
        match KEYS[i].compare_exchange(0, key, Relaxed, Relaxed) {
            Ok(_) => {
                HITS[i].fetch_add(1, Relaxed);
                return;
            }
            Err(k) if k == key => {
                HITS[i].fetch_add(1, Relaxed);
                return;
            }
            Err(_) => i = (i + 1) % SLOTS,
        }
    }
    CENSUS[1].fetch_add(1, Relaxed);
}

/// The guards' fault handler: the title wrote `at` with the instruction at
/// `rip`, its stack at `rsp`. Takes no lock that waits.
pub(crate) fn census_fault(at: usize, rip: usize, rsp: usize) {
    if census_at().is_none() {
        return;
    }
    let frame = crate::frame::current();
    let (first, last) = (CENSUS[2].load(Relaxed), CENSUS[3].load(Relaxed));
    if first == 0 || frame < first || frame > last {
        return;
    }
    let Ok(all) = REGIONS.try_read() else { return };
    let Some(region) = meeting(&all, at as u64, at as u64 + 1).next().map(|r| r.start) else { return };
    drop(all);
    CENSUS[0].fetch_add(1, Relaxed);
    let (base, size) = (IMAGE[0].load(Relaxed), IMAGE[1].load(Relaxed));
    let inside = |a: usize| base != 0 && a >= base && a < base + size;
    if inside(rip) {
        census_count(census_key(region, (rip - base) as u64, false));
        return;
    }
    census_count(census_key(region, rip as u64, false));
    // SAFETY: the faulting thread's stack, which is there: its top word.
    let back = unsafe { (rsp as *const usize).read_unaligned() };
    if inside(back) {
        census_count(census_key(region, (back - base) as u64, true));
    }
}

/// xmem: the title maps pages at `[at, at + len)`; `aliased`: some are shown
/// at another address too.
pub fn census_mapped(at: usize, len: usize, aliased: bool) {
    if mode() == 0 && census_at().is_none() {
        return;
    }
    let Ok(all) = REGIONS.try_read() else { return };
    if meeting(&all, at as u64, (at + len) as u64).next().is_none() {
        return;
    }
    MAPPINGS[0].fetch_add(1, Relaxed);
    MAPPINGS[1].fetch_add(u64::from(aliased), Relaxed);
}

/// The census's frames are set once the frame lines begin; its result is
/// said once, after its last frame.
fn census_line() {
    let Some(after) = census_at() else { return };
    static BEGAN: OnceLock<std::time::Instant> = OnceLock::new();
    let began = BEGAN.get_or_init(std::time::Instant::now);
    let frame = crate::frame::current();
    if CENSUS[2].load(Relaxed) == 0 {
        if began.elapsed().as_secs() >= after {
            CENSUS[3].store(frame + CENSUS_FRAMES, Relaxed);
            CENSUS[2].store(frame.max(1), Relaxed);
            tracing::info!(frame, "the writers' census begins, for {CENSUS_FRAMES} frames (VICTORY_RHI_CENSUS)");
        }
        return;
    }
    let last = CENSUS[3].load(Relaxed);
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if frame <= last || SAID.swap(true, Relaxed) {
        return;
    }
    let mut rows: Vec<(u64, u64)> = (0..SLOTS).map(|i| (KEYS[i].load(Relaxed), HITS[i].load(Relaxed))).filter(|r| r.0 != 0).collect();
    rows.sort_unstable_by_key(|r| std::cmp::Reverse(r.1));
    let regions: Vec<Region> = REGIONS.read().unwrap_or_else(|e| e.into_inner()).values().copied().collect();
    let protect_of = |start: u64| regions.iter().find(|r| r.start == start).map_or(0, |r| r.protect);
    let n = CENSUS_FRAMES as f64;
    tracing::info!(
        faults = CENSUS[0].load(Relaxed),
        dropped = CENSUS[1].load(Relaxed),
        sites = rows.len(),
        "the writers' census, {CENSUS_FRAMES} frames (VICTORY_RHI_CENSUS): guard faults in title memory xmem told of, by region and site, per frame"
    );
    let size = IMAGE[1].load(Relaxed) as u64;
    for (key, hits) in rows.iter().take(60) {
        let region = (key >> 36) << 16;
        let site = key & ((1 << 35) - 1);
        let caller = key >> 35 & 1 != 0;
        let named = if caller || site < size { format!("title+{site:#x}") } else { format!("{site:#x} (not the title's)") };
        tracing::info!(
            "census: {:8.2} a frame  region {region:#x} (protection {:#x})  {}{named}",
            *hits as f64 / n,
            protect_of(region),
            if caller { "called from " } else { "" }
        );
    }
}

/// The heap's write-watched memory and the census, for the frame lines.
fn private_line() {
    census_line();
    if mode() == 0 {
        return;
    }
    let c = PRIVATE_COUNTS.each_ref().map(|n| n.load(Relaxed));
    let now: u64 = PRIVATE.read().unwrap_or_else(|e| e.into_inner()).iter().map(|(s, e)| e - s).sum();
    tracing::info!(
        "VICTORY_RHI_PORT: title memory write-watched in place of views of its pages: {:.1} MB now, {} parts made ({:.1} MB) since the start; \
         given back: {} unmapped, {} aliased, {} streamed; the title's mappings into told regions {}, {} of pages shown elsewhere too",
        now as f64 / 1e6,
        c[0],
        c[1] as f64 / 1e6,
        c[2],
        c[3],
        c[4],
        MAPPINGS[0].load(Relaxed),
        MAPPINGS[1].load(Relaxed)
    );
}

// The full form (`VICTORY_RHI_PULL=1`, with `VICTORY_RHI_PORT`; off by
// default; A/B-able under diagnostics with `VICTORY_AB=<s>,VICTORY_RHI_PULL`).
//
// The heap's write-watched parts (above) are opened as heaps the card can
// read (`crate::inplace::open`). A copy in the card's memory (`crate::shadow`'s
// cards) whose refresh finds pages of a part written by the title's CPU does
// not copy them into its CPU side: the copy queue pulls them from the part
// into a buffer of ours on the card when the submission is prepared, and the
// drawing queue copies that to the card's side in its order, as
// `VICTORY_UP_QUEUE` does with the CPU side's bytes (`crate::host::upq`). So
// the bytes the CPU took into the CPU sides (10.6 ms a frame of all threads
// in timeline-163) are not taken.
//
// A pull reads title memory when the copy queue gets to it, not when the
// submission is prepared. For what the title's CPU writes that is as on the
// console (it does not write what the card still reads; `crate::host::send`).
// It is not for what we write into title memory for the title's lists when a
// submission is prepared (its buffer copies, `CopyMemoryToMemory`), nor for
// bytes shaders write (declared writes, landed results): a later
// submission's would be pulled for an earlier one. So a 64 KiB block that
// any of those ever wrote is never pulled again ([`layer_writes`], told when
// the title records them, before any submission that does them is
// prepared); its copies' CPU sides are taken whole again first.
// Untested on AMD; NVIDIA only, as the port.

/// Whether pulls are on now.
pub(crate) fn pulls_on() -> bool {
    if mode() == 0 || PRIVATE_N.load(Relaxed) == 0 {
        return false;
    }
    // Not while `VICTORY_RHI_GUARDS` is on: while the card has a part open,
    // the host refuses to make its pages read-only (the in-place probe on
    // WARP: "read-only inside the part false"), so no guard could stand
    // there ([`guards_close`] closes them when its phase begins).
    if guards_on() {
        return false;
    }
    #[cfg(feature = "diagnostics")]
    if let Some(on) = crate::ab::pick("VICTORY_RHI_PULL") {
        return on;
    }
    static ON: OnceLock<bool> = OnceLock::new();
    // Read here, once.
    *ON.get_or_init(|| std::env::var("VICTORY_RHI_PULL").is_ok_and(|v| v.trim() == "1"))
}

/// Whether `VICTORY_RHI_GUARDS` is on now (set, or its phase of `VICTORY_AB`).
fn guards_on() -> bool {
    #[cfg(feature = "diagnostics")]
    if let Some(on) = crate::ab::pick("VICTORY_RHI_GUARDS") {
        return on;
    }
    static ON: OnceLock<bool> = OnceLock::new();
    // Read here, once.
    *ON.get_or_init(|| std::env::var("VICTORY_RHI_GUARDS").is_ok_and(|v| v.trim() == "1"))
}

/// When `VICTORY_RHI_GUARDS` is on (its phase of `VICTORY_AB` began after one
/// of `VICTORY_RHI_PULL`'s): every part the card has open is closed, as
/// before it is freed, so its pages can be guarded again; the next pulls
/// open them anew. Called before a submission's copies in the card's memory
/// are gathered, with nothing of the pulls held.
pub(crate) fn guards_close() {
    if mode() == 0 || PRIVATE_N.load(Relaxed) == 0 || !guards_on() {
        return;
    }
    let open: Vec<(usize, usize)> = {
        let sources = SOURCES.lock().unwrap_or_else(|e| e.into_inner());
        sources.iter().filter(|(_, s)| s.buffer.is_some()).map(|(&start, s)| (start, s.end)).collect()
    };
    if open.is_empty() {
        return;
    }
    for &(start, end) in &open {
        crate::shadow::pulled_leaving(start, end);
    }
    let alone = PULLING.write().unwrap_or_else(|e| e.into_inner());
    crate::host::pulls_done();
    SOURCES.lock().unwrap_or_else(|e| e.into_inner()).clear();
    drop(alone);
    PULLS[6].fetch_add(open.len() as u64, Relaxed);
}

/// 64 KiB blocks (address / 64 KiB) of the parts that are never pulled.
static NEVER: RwLock<Option<std::collections::HashSet<usize>>> = RwLock::new(None);

/// A block of the pulls' books.
const PULL_BLOCK: usize = 64 << 10;

/// We, or shaders, write `[at, at + len)` of title memory for the title's
/// lists: its blocks in the parts are never pulled from now on.
pub(crate) fn layer_writes(at: usize, len: usize) {
    if len == 0 || mode() == 0 || !private_meets(at, at.saturating_add(len)) {
        return;
    }
    let blocks = at / PULL_BLOCK..at.saturating_add(len).div_ceil(PULL_BLOCK);
    if NEVER.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|n| blocks.clone().all(|b| n.contains(&b))) {
        return;
    }
    let new = {
        let mut guard = NEVER.write().unwrap_or_else(|e| e.into_inner());
        let never = guard.get_or_insert_with(Default::default);
        let before = never.len();
        never.extend(blocks);
        never.len() - before
    };
    PULLS[4].fetch_add(new as u64, Relaxed);
    // Copies that pulled these blocks take them whole on the CPU now, before
    // any flight or copy of ours there is submitted: their CPU sides are the
    // reference of the merges under flights from now on.
    if new > 0 {
        crate::shadow::pulled_leaving(at, at.saturating_add(len));
    }
}

/// Whether the block holding `at` may be pulled: in a part, and never
/// written by us or shaders.
pub(crate) fn pullable(at: usize) -> bool {
    private_at(at) && !NEVER.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|n| n.contains(&(at / PULL_BLOCK)))
}

/// A part opened for the card: its end, and a buffer placed over all of it
/// (`None`: the card refused it, at `refused`; asked again a second later).
struct Source {
    end: usize,
    buffer: Option<windows::Win32::Graphics::Direct3D12::ID3D12Resource>,
    _heap: Option<windows::Win32::Graphics::Direct3D12::ID3D12Heap>,
    refused: Option<std::time::Instant>,
}

// SAFETY: free-threaded D3D12 objects.
unsafe impl Send for Source {}

static SOURCES: Mutex<BTreeMap<usize, Source>> = Mutex::new(BTreeMap::new());

/// Held (shared) from a pull's source being asked for until the copy that
/// reads it is on the copy queue; [`title_memory_private_leaving`] takes it
/// alone, so a part is never freed under a pull being recorded.
pub(crate) static PULLING: RwLock<()> = RwLock::new(());

/// The buffer the card reads the part holding `at` through, the part's
/// start and end; the part is opened the first time. `None`: no part there,
/// or the card refused it. The caller holds [`PULLING`].
pub(crate) fn pull_source(
    device: &windows::Win32::Graphics::Direct3D12::ID3D12Device,
    at: usize,
) -> Option<(windows::Win32::Graphics::Direct3D12::ID3D12Resource, usize, usize)> {
    let (start, end) = {
        let all = PRIVATE.read().unwrap_or_else(|e| e.into_inner());
        let (&s, &e) = all.range(..=at as u64).next_back().filter(|(_, e)| **e > at as u64)?;
        (s as usize, e as usize)
    };
    {
        let sources = SOURCES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(source) = sources.get(&start).filter(|s| s.end == end)
            && (source.buffer.is_some() || source.refused.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(1)))
        {
            return source.buffer.clone().map(|b| (b, start, end));
        }
    }
    // The driver opens no allocation with a page read-only or PAGE_GUARD in
    // it (E_INVALIDARG; `inplace`'s test `card_parts_made_each_way_open_as_heaps`
    // on the RTX 5070 Ti): guards left from a phase of `VICTORY_RHI_GUARDS`
    // (306) are opened first. Their blocks are then not known clean, so
    // nothing written is lost; the kernel finds the part's writes here.
    crate::watch::writing(start, end - start);
    let opened = crate::inplace::open(device, crate::inplace::From::Region(start))
        .and_then(|heap| crate::inplace::place(device, &heap, 0, (end - start) as u64).map(|b| (heap, b)));
    let source = match opened {
        Ok((heap, buffer)) => {
            PULLS[5].fetch_add(1, Relaxed);
            Source { end, buffer: Some(buffer), _heap: Some(heap), refused: None }
        }
        Err(e) => {
            PULLS[7].fetch_add(1, Relaxed);
            static SAID: std::sync::Once = std::sync::Once::new();
            SAID.call_once(|| {
                tracing::warn!(
                    start = format_args!("{start:#x}"),
                    len = end - start,
                    error = %e,
                    "the card could not open the heap's write-watched memory (VICTORY_RHI_PULL): its copies go up as before \
                     until it opens (asked again each second; the count is in the pulls' line)"
                );
            });
            Source { end, buffer: None, _heap: None, refused: Some(std::time::Instant::now()) }
        }
    };
    let buffer = source.buffer.clone();
    SOURCES.lock().unwrap_or_else(|e| e.into_inner()).insert(start, source);
    buffer.map(|b| (b, start, end))
}

/// Before the write-watched memory `[at, at + len)` is freed (unmapped, or
/// given back to a view): no block of it is pulled again, the copies that
/// took bytes from it by pulls take them on the CPU now, and the pulls sent
/// are done, before the heap the card opened on it goes.
pub fn title_memory_private_leaving(at: usize, len: usize) {
    if len == 0 {
        return;
    }
    let end = at + len;
    let opened = {
        let sources = SOURCES.lock().unwrap_or_else(|e| e.into_inner());
        sources.range(..end).any(|(_, source)| source.end > at)
    };
    if !opened {
        return;
    }
    {
        let mut never = NEVER.write().unwrap_or_else(|e| e.into_inner());
        never.get_or_insert_with(Default::default).extend(at / PULL_BLOCK..end.div_ceil(PULL_BLOCK));
    }
    crate::shadow::pulled_leaving(at, end);
    let alone = PULLING.write().unwrap_or_else(|e| e.into_inner());
    crate::host::pulls_done();
    SOURCES.lock().unwrap_or_else(|e| e.into_inner()).retain(|&s, source| !(source.end > at && s < end));
    drop(alone);
    PULLS[6].fetch_add(1, Relaxed);
}

/// Since the last line: bytes and runs pulled, runs that went as before
/// (no source, too many), blocks taken whole again; blocks newly never
/// pulled; since the start: parts opened, parts let go, opens the card
/// refused.
pub(crate) static PULLS: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];

fn pull_line(frames: f64) {
    if mode() == 0 || frames <= 0.0 || SOURCES.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
        return;
    }
    let [bytes, runs, before, again] = [0, 1, 2, 3].map(|i| PULLS[i].swap(0, Relaxed) as f64 / frames);
    let newly = PULLS[4].swap(0, Relaxed);
    let never_all = NEVER.read().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(0, std::collections::HashSet::len);
    tracing::info!(
        "VICTORY_RHI_PULL: per frame {:.1} MB in {runs:.0} runs pulled from the heap's write-watched memory by the copy queue, \
         {before:.0} runs taken on the CPU instead, {again:.0} blocks taken whole again; blocks never pulled {never_all} \
         ({newly} new); parts opened {}, let go {}, refused {}; parts write-watched {}",
        bytes / 1048576.0,
        PULLS[5].load(Relaxed),
        PULLS[6].load(Relaxed),
        PULLS[7].load(Relaxed),
        PRIVATE_N.load(Relaxed),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pulls' whole path on a device, outside the game, with the calls
    /// the host makes: a write-watched part made as `xmem` makes it, told to
    /// the books; guarded by the watch, as a phase of `VICTORY_RHI_GUARDS`
    /// leaves it; opened by [`pull_source`] (which must lift the guards: the
    /// driver refuses an allocation with a read-only page, 306); pulled by a
    /// copy queue into a buffer of ours, then by the drawing queue after its
    /// fence into the card's side, back to common, and read; written again by
    /// the CPU with no call between and pulled again; let go as before a free
    /// (the title may then guard its pages again); opened again and pulled.
    fn pulls_end_to_end(device: &windows::Win32::Graphics::Direct3D12::ID3D12Device, who: &str) {
        use windows::Win32::Graphics::Direct3D12::*;
        use windows::core::Interface;
        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_PRESERVE_PLACEHOLDER, MEM_RELEASE, MEM_REPLACE_PLACEHOLDER, MEM_RESERVE, MEM_RESERVE_PLACEHOLDER,
            MEMORY_BASIC_INFORMATION, PAGE_NOACCESS, PAGE_READONLY, PAGE_READWRITE, VirtualAlloc2, VirtualFree, VirtualProtect,
            VirtualQuery,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        const MEM_WRITE_WATCH: u32 = 0x20_0000;
        const K64: usize = 64 << 10;
        const LEN: usize = 16 * K64;
        let fill = |at: usize, seed: u8| {
            // SAFETY: the part's committed pages.
            let bytes = unsafe { std::slice::from_raw_parts_mut(at as *mut u8, LEN) };
            for (i, b) in bytes.iter_mut().enumerate() {
                *b = (i as u8).wrapping_mul(31) ^ seed;
            }
        };
        let protect_of = |at: usize| {
            let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            // SAFETY: a query.
            unsafe { VirtualQuery(at as *const _, &mut info, std::mem::size_of_val(&info)) };
            info.Protect
        };
        // SAFETY (the whole test): D3D12 objects of ours, and memory made and
        // freed here.
        unsafe {
            let process = GetCurrentProcess();
            let room = VirtualAlloc2(process, std::ptr::null(), 2 * LEN, MEM_RESERVE | MEM_RESERVE_PLACEHOLDER, PAGE_NOACCESS, std::ptr::null_mut(), 0) as usize;
            assert_ne!(room, 0);
            VirtualFree(room as *mut _, LEN, MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER);
            let part = VirtualAlloc2(
                process,
                room as *const _,
                LEN,
                MEM_RESERVE | MEM_COMMIT | MEM_REPLACE_PLACEHOLDER | MEM_WRITE_WATCH,
                PAGE_READWRITE,
                std::ptr::null_mut(),
                0,
            ) as usize;
            assert_eq!(part, room);
            title_memory_private(part, LEN, Private::Made);
            fill(part, 5);

            // As a guards phase leaves it.
            let guarded = crate::watch::guard_for_test(part, part + LEN);
            let ro = protect_of(part + 4096) == PAGE_READONLY;
            eprintln!("{who}: the watch guarded the part: {} (a page read-only: {ro})", guarded.is_some());

            // The queues and buffers the host's path uses.
            let queue = |kind| -> ID3D12CommandQueue {
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: kind, ..Default::default() }).unwrap()
            };
            let (copy_q, draw_q) = (queue(D3D12_COMMAND_LIST_TYPE_COPY), queue(D3D12_COMMAND_LIST_TYPE_DIRECT));
            let buffer = |kind: D3D12_HEAP_TYPE| -> ID3D12Resource {
                let mut out: Option<ID3D12Resource> = None;
                device
                    .CreateCommittedResource(
                        &D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() },
                        D3D12_HEAP_FLAG_NONE,
                        &D3D12_RESOURCE_DESC {
                            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                            Width: LEN as u64,
                            Height: 1,
                            DepthOrArraySize: 1,
                            MipLevels: 1,
                            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                            ..Default::default()
                        },
                        if kind == D3D12_HEAP_TYPE_READBACK { D3D12_RESOURCE_STATE_COPY_DEST } else { D3D12_RESOURCE_STATE_COMMON },
                        None,
                        &mut out,
                    )
                    .unwrap();
                out.unwrap()
            };
            let (bounce, card, back) = (buffer(D3D12_HEAP_TYPE_DEFAULT), buffer(D3D12_HEAP_TYPE_DEFAULT), buffer(D3D12_HEAP_TYPE_READBACK));
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            let mut value = 0u64;
            let record = |kind, f: &dyn Fn(&ID3D12GraphicsCommandList)| -> ID3D12GraphicsCommandList {
                let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(kind).unwrap();
                let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, kind, &allocator, None).unwrap();
                f(&list);
                list.Close().unwrap();
                std::mem::forget(allocator); // (lives with the list for the test)
                list
            };
            let pull = |source: &ID3D12Resource, value: &mut u64| -> Vec<u8> {
                let up = record(D3D12_COMMAND_LIST_TYPE_COPY, &|l| l.CopyBufferRegion(&bounce, 0, source, 0, LEN as u64));
                copy_q.ExecuteCommandLists(&[Some(up.cast().unwrap())]);
                *value += 1;
                copy_q.Signal(&fence, *value).unwrap();
                draw_q.Wait(&fence, *value).unwrap();
                let down = record(D3D12_COMMAND_LIST_TYPE_DIRECT, &|l| {
                    l.CopyBufferRegion(&card, 0, &bounce, 0, LEN as u64);
                    l.ResourceBarrier(&[crate::host::transition(&card, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COMMON)]);
                    l.CopyBufferRegion(&back, 0, &card, 0, LEN as u64);
                });
                draw_q.ExecuteCommandLists(&[Some(down.cast().unwrap())]);
                *value += 1;
                draw_q.Signal(&fence, *value).unwrap();
                fence.SetEventOnCompletion(*value, windows::Win32::Foundation::HANDLE::default()).unwrap();
                let mut at = std::ptr::null_mut();
                back.Map(0, None, Some(&mut at)).unwrap();
                let got = std::slice::from_raw_parts(at as *const u8, LEN).to_vec();
                back.Unmap(0, None);
                got
            };
            let title = |at: usize| std::slice::from_raw_parts(at as *const u8, LEN).to_vec();

            // Opened, though guarded; the guards are gone after.
            let pulling = PULLING.read().unwrap();
            let (source, start, end) = pull_source(device, part + 100).expect("the part opens for the card");
            assert_eq!((start, end), (part, part + LEN));
            assert_eq!(protect_of(part + 4096), PAGE_READWRITE, "{who}: the guards were lifted");
            assert!(pull(&source, &mut value) == title(part), "{who}: the first pull has the part's bytes");
            // The CPU writes; pulled again with no call between.
            fill(part, 6);
            assert!(pull(&source, &mut value) == title(part), "{who}: the second pull has the bytes written after");
            drop(source);
            drop(pulling);

            // Let go (as before a free): the pages can be protected again.
            title_memory_private_leaving(part, LEN);
            assert!(SOURCES.lock().unwrap().get(&part).is_none());
            let mut old = 0;
            assert_ne!(VirtualProtect((part + 4096) as *const _, 4096, PAGE_READONLY, &mut old), 0, "{who}: protectable once let go");
            VirtualProtect((part + 4096) as *const _, 4096, PAGE_READWRITE, &mut old);
            // Opened again and pulled.
            fill(part, 7);
            let pulling = PULLING.read().unwrap();
            let (source, ..) = pull_source(device, part).expect("the part opens again");
            assert!(pull(&source, &mut value) == title(part), "{who}: the pull after reopening");
            drop(source);
            drop(pulling);
            eprintln!("{who}: opened {}, refused {}: the pull path ran end to end", PULLS[5].load(Relaxed), PULLS[7].load(Relaxed));

            title_memory_private_leaving(part, LEN);
            title_memory_private(part, LEN, Private::Unmapped);
            VirtualFree(part as *mut _, 0, MEM_RELEASE);
            VirtualFree((room + LEN) as *mut _, 0, MEM_RELEASE);
        }
    }

    #[test]
    fn warp_pulls_run_end_to_end() {
        let _turn = crate::indirect::tests::warp_turn();
        let Some(device) = crate::inplace::tests::warp() else { return };
        pulls_end_to_end(&device, "WARP");
    }

    /// The same on a card of this PC (`VICTORY_TEST_ADAPTER=NVIDIA`).
    #[test]
    fn card_pulls_run_end_to_end() {
        let _turn = crate::indirect::tests::warp_turn();
        let Some(device) = crate::inplace::tests::card() else { return };
        pulls_end_to_end(&device, "card");
    }

    fn table(regions: &[(u64, u64, u32)]) -> Regions {
        let mut all = Regions::new();
        for &(start, end, protect) in regions {
            insert(&mut all, Region { start, end, protect });
        }
        all
    }

    fn heap() -> Regions {
        table(&[(0x1000, 0x2000, 0x1004), (0x2000, 0x3000, 0x8404), (0x3000, 0x5000, 0x2404), (0x5000, 0x6000, 0x2004)])
    }

    #[test]
    fn cut_keeps_what_the_gpu_may_write() {
        let h = heap();
        // The whole buffer (regions two to four): only three and four stay.
        assert_eq!(cut(&h, 0x2000, 0x6000), Some(vec![(0x3000, 0x6000)]));
        // Inside the ring alone: nothing stays.
        assert_eq!(cut(&h, 0x2100, 0x2200), Some(vec![]));
        // Only memory the GPU may write: left as it is.
        assert_eq!(cut(&h, 0x3100, 0x5800), None);
        // Outside every region: left as it is.
        assert_eq!(cut(&h, 0x8000, 0x9000), None);
        // Across the start of the table and past its end.
        assert_eq!(cut(&h, 0x800, 0x7000), Some(vec![(0x800, 0x1000), (0x3000, 0x7000)]));
    }

    #[test]
    fn cut_between_two_regions_the_gpu_never_writes() {
        let h = table(&[(0x1000, 0x2000, 0x4), (0x2000, 0x3000, 0x2004), (0x3000, 0x4000, 0x404)]);
        assert_eq!(cut(&h, 0x1800, 0x3800), Some(vec![(0x2000, 0x3000)]));
    }

    #[test]
    fn a_region_asked_for_inside_another_splits_it() {
        // CPU memory, then a part of it asked for as GPU memory: the part is
        // the GPU's, the rest stays the CPU's.
        let mut h = table(&[(0x1000, 0x5000, 0x4), (0x2000, 0x3000, 0x2004)]);
        let v: Vec<_> = h.values().map(|r| (r.start, r.end, r.protect)).collect();
        assert_eq!(v, vec![(0x1000, 0x2000, 0x4), (0x2000, 0x3000, 0x2004), (0x3000, 0x5000, 0x4)]);
        assert_eq!(cut(&h, 0x1000, 0x5000), Some(vec![(0x2000, 0x3000)]));
        // The middle of the last part let go.
        remove(&mut h, 0x3800, 0x4000);
        let v: Vec<_> = h.values().map(|r| (r.start, r.end)).collect();
        assert_eq!(v, vec![(0x1000, 0x2000), (0x2000, 0x3000), (0x3000, 0x3800), (0x4000, 0x5000)]);
    }
}
