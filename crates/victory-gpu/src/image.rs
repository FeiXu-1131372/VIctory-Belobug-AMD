//! The card image (`VICTORY_CARD_IMAGE=1`; off by default; NVIDIA cards
//! only, with the relay on).
//!
//! The console's memory is one memory: the title's CPU and its GPU read and
//! write the same bytes. The host has two, and kept a host copy of every
//! title buffer and window the card used (`crate::shadow`), each with its own
//! refresh, its own snapshot or card side, its own compare after the lists
//! and its own landing. 8,049 such copies were alive in run 160 (4.4 GB), and
//! the frame's chain spent about 7 ms on the copies in the card's memory
//! alone, by copy (`[memsize-1129]`, the brief's `sizing-1129.md`).
//!
//! Here the card holds one image of the title's GPU memory instead: one
//! reserved buffer of [`IMAGE_BYTES`], laid out by title address, whose 64 KiB
//! tiles are mapped to heaps of ours as views are made. Every title buffer
//! and window the card uses is a view into it ([`view`]): a host copy in
//! form (`Shadow::imaged`), with nothing of its own to copy. What a
//! submission needs is done once for the submission, over the title memory
//! it touches, whatever views it went through:
//!
//! - **Up** ([`before`]): the pages the title wrote since they were sent
//!   (the write watch, or the guards for view memory: `crate::watch::writes`)
//!   are compared, dword by dword, with the image's reference (the CPU's
//!   mirror of what the image holds), and only the dwords that changed go up,
//!   by a scatter pass of ours ahead of the submission's lists. A dword that
//!   a flight in the air may write is never sent unless the title changed it:
//!   its reference is what the title still holds there, so what the card
//!   wrote stays (`merge_under_writes` is not needed for views).
//! - **Shader output** ([`Plan`], [`land`]): the ranges the submission's
//!   shaders may write (declared, and those picked views may write) are
//!   copied on the card before the lists (the snapshot) and compared with it
//!   after them, by 4 KiB page; a page that changed comes down whole with a
//!   mask of its changed dwords, into memory of ours the CPU reads. The relay
//!   lands it, before the title is told anything of the flight: the changed
//!   dwords go into title memory and into the reference, and nothing else,
//!   so bytes the title wrote since are never undone.
//!
//! What stays as it was: textures (they are detiled copies of their own),
//! the write watch and the guards, the line of flights and when the title
//! is told (`crate::host`'s `late` and `relay`), the waits of steps that
//! read title memory flights may write (the views' declared ranges are in
//! the line as any copy's).
//!
//! Layout: title addresses are cut into [`SLOT`]s of 256 MiB; each one the
//! card uses gets a slot of the image, next to its neighbour's where it can,
//! so that a view is one run of the image. A view across two slots that are
//! not neighbours is made as before (a copy).
//!
//! shortcut: pages the title shows at several addresses (its physical page
//! views) have a place in the image at each address, not one: as the host
//! copies were. A write through one address is seen at the others only by
//! the write watch and the guards, as before.
//! shortcut: tiles are never given back while the process runs; memory the
//! title frees is sent whole again when it is next used ([`freed`]).
//! shortcut: a title buffer copy whose destination is a view is done on the
//! card at its place in the list as for host copies (`host/place.rs`); one
//! done at submission puts its bytes into title memory, and they go up with
//! the submission's other writes, ahead of its lists.
//!
//! The idea of a tiled image of the title's memory whose tiles are mapped as
//! the title uses them, with the CPU's writes sent before the next
//! submission and only what changed against what was sent last, is xcl's
//! (github.com/xcl-dev/xcl, GPL-3.0, `hle/d3d12x/sparse.rs`, read through the
//! web in November 2026; no code taken). This is written for this layer.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

/// The image's bytes: 64 GiB of the card's address space (a reserved
/// buffer; the probe `[importprobe-1129]` made 4, 64 and 256 GiB ones on the
/// RTX 5070 Ti, and 1 TiB removed the device).
pub(crate) const IMAGE_BYTES: u64 = 64 << 30;

/// The image is laid out in slots of this many bytes of title addresses.
pub(crate) const SLOT: u64 = 256 << 20;

const SLOTS: usize = (IMAGE_BYTES / SLOT) as usize;

/// The card's tile.
const TILE: u64 = 64 << 10;

const PAGE: usize = 4096;

/// Tiles in one heap of ours (64 MiB).
const HEAP_TILES: u32 = 1024;

/// An entry of a plan's results: a header (the image page), a mask of the
/// page's dwords that changed, the page.
const ENTRY: usize = 16 + 128 + PAGE;

/// The bytes of the ring the sends come from.
const RING: u64 = 256 << 20;
/// Room for records kept after a plan's pages, per page (about 85 records;
/// more go into memory of their own).
const RECORD_ROOM: u64 = 1024;

/// The most bytes one record of the scatter pass moves.
const RECORD_MOST: usize = 64 << 10;

/// Whether the title's GPU memory is one image on the card
/// (`VICTORY_CARD_IMAGE=1`; off by default). Only on an NVIDIA card (the
/// only one it was written and measured on) and with the relay
/// (`crate::shadow::relay`), whose thread lands the image's results.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var_os("VICTORY_CARD_IMAGE").is_some_and(|v| v == "1");
        if !asked {
            return false;
        }
        let nvidia = crate::switch::nvidia_card();
        let relay = crate::shadow::relay();
        if !nvidia || !relay {
            tracing::warn!(nvidia, relay, "VICTORY_CARD_IMAGE=1 asked for, and left off: it needs an NVIDIA card and the relay");
            return false;
        }
        tracing::info!(
            gib = IMAGE_BYTES >> 30,
            slot_mib = SLOT >> 20,
            "the card image is on (VICTORY_CARD_IMAGE=1): title buffers and windows are views of one image of the title's memory"
        );
        true
    })
}

/// Whether title buffers (`window` false) or windows become views of the
/// image: title buffers only, windows outside buffers copies as before
/// (331-332: shaders wrote nothing in windows that landed, and their tiles
/// held about 4 GB). `VICTORY_CARD_IMAGE_KINDS=both` (or `=windows`,
/// diagnostics) also puts windows in, as 308-333 did.
pub(crate) fn kind_on(window: bool) -> bool {
    #[cfg(feature = "diagnostics")]
    {
        static KINDS: OnceLock<u8> = OnceLock::new();
        // Read here, once: 1 buffers only, 2 windows only, 3 both.
        let kinds = *KINDS.get_or_init(|| match std::env::var("VICTORY_CARD_IMAGE_KINDS").as_deref() {
            Ok("both") => 3,
            Ok("windows") => 2,
            _ => 1,
        });
        kinds & if window { 2 } else { 1 } != 0
    }
    #[cfg(not(feature = "diagnostics"))]
    {
        !window
    }
}

/// Since the last line (or since the start, where said): views made, views
/// alive (start), bytes of tiles mapped (start), calls of
/// `UpdateTileMappings`, their microseconds, pages looked at, pages sent
/// whole, pages compared, dwords sent, scatter records, plans, pages of
/// declared ranges, pages landed, dwords landed, landing microseconds,
/// up microseconds, sends from memory of their own (no room in the ring),
/// pages of memory not write-watched compared, views refused (no slot run),
/// result bytes alive (start).
static STATS: [AtomicU64; 59] = [const { AtomicU64::new(0) }; 59];

mod stat {
    pub(super) const MADE: usize = 0;
    /// Buffers over runs of slots made (since the start).
    pub(super) const ALIASES: usize = 20;
    /// Pages landed through our view of the title's pages.
    pub(super) const LANDED_BESIDE: usize = 21;
    /// Of those, marked sent as of the landing's note.
    pub(super) const LANDED_MARKED: usize = 22;
    /// The plan's steps, microseconds: asking the watch and choosing the
    /// pages; reading the title's bytes; comparing them.
    pub(super) const ASK_US: usize = 23;
    pub(super) const READ_US: usize = 24;
    pub(super) const COMPARE_US: usize = 25;
    /// Pages a plan walked to choose those to look at.
    pub(super) const WALKED: usize = 26;
    /// Watch pages left out as checked since their last write.
    pub(super) const SKIPPED: usize = 27;
    /// Pages walked as new or freed memory.
    pub(super) const DENSE: usize = 28;
    /// Of the asking, microseconds: the kernel asked ahead; the watch's
    /// answers range by range; the 4 KiB parts written.
    pub(super) const ASK_AHEAD_US: usize = 29;
    pub(super) const WRITES_US: usize = 30;
    pub(super) const PARTS_US: usize = 31;
    /// Ranges a plan asked about since its last plan of the same range, and
    /// the others (`VICTORY_CARD_IMAGE_SINCE`).
    pub(super) const SINCE_HITS: usize = 32;
    pub(super) const SINCE_MISSES: usize = 33;
    /// Compares whose results were written on the card, and the pieces of
    /// them that may have been copied back (`VICTORY_CARD_IMAGE_RESULTS_ON_CARD`).
    pub(super) const ON_CARD: usize = 34;
    pub(super) const CARD_COPIES: usize = 35;
    /// Dwords the landing left out as already in title memory
    /// (`VICTORY_CARD_IMAGE_LAND_SAME`).
    pub(super) const LANDED_SAME: usize = 36;
    /// Ranges asked through the queue, watch pages walked from it, and the
    /// pending ones a plan found (`VICTORY_CARD_IMAGE_QUEUE`).
    pub(super) const QUEUE_RANGES: usize = 37;
    pub(super) const QUEUE_PAGES: usize = 38;
    pub(super) const PENDING: usize = 39;
    /// Declared pages no refresh or fill covers.
    pub(super) const DECLARED_OUTSIDE: usize = 40;
    /// The check (`VICTORY_CARD_IMAGE_CHECK`): pages compared, those that
    /// differed, their dwords that did.
    pub(super) const CHECKED_PAGES: usize = 41;
    pub(super) const CHECK_STALE: usize = 42;
    pub(super) const CHECK_DWORDS: usize = 43;
    /// Results that overflowed: shader output not landed.
    pub(super) const OVERFLOWS: usize = 44;
    /// Of the check's pages that differed: written since their send after
    /// all, noted only when asked again.
    pub(super) const CHECK_MEANWHILE: usize = 45;
    /// Askings of the write watch a plan made (`VICTORY_CARD_IMAGE_ASK_JOINED`).
    pub(super) const ASKS: usize = 46;
    /// Of the asking, microseconds: the queue's log taken; the walk (the
    /// answers' calls inside it counted apart, `WRITES_US`); what is
    /// unsent picked out; the check.
    pub(super) const DRAIN_US: usize = 47;
    pub(super) const WALK_US: usize = 48;
    pub(super) const CANDIDATES_US: usize = 49;
    pub(super) const CHECK_US: usize = 50;
    /// Pages the compare read through our view (`VICTORY_CARD_IMAGE_READ_BESIDE`).
    pub(super) const READ_BESIDE: usize = 51;
    /// The plan's other stretches, microseconds: before the asking; the
    /// compare's chunks summed over its threads, and their count; after the
    /// compare, the records, snapshot and result buffers; the lists recorded.
    pub(super) const PRE_US: usize = 52;
    pub(super) const COMPARE_CPU_US: usize = 53;
    pub(super) const COMPARE_CHUNKS: usize = 54;
    pub(super) const BUFFERS_US: usize = 55;
    pub(super) const LISTS_US: usize = 56;
    /// The compare's kernel reads of runs of pages (`VICTORY_CARD_IMAGE_READ_RUNS`).
    pub(super) const READ_RUNS: usize = 57;
    /// Pages sent whole, not compared (`VICTORY_CARD_IMAGE_SEND_WHOLE`).
    pub(super) const SENT_WHOLE: usize = 58;
    pub(super) const ALIVE: usize = 1;
    pub(super) const MAPPED: usize = 2;
    pub(super) const MAP_CALLS: usize = 3;
    pub(super) const MAP_US: usize = 4;
    pub(super) const LOOKED: usize = 5;
    pub(super) const WHOLE: usize = 6;
    pub(super) const COMPARED: usize = 7;
    pub(super) const DWORDS: usize = 8;
    pub(super) const RECORDS: usize = 9;
    pub(super) const PLANS: usize = 10;
    pub(super) const DECLARED: usize = 11;
    pub(super) const LANDED: usize = 12;
    pub(super) const LANDED_DWORDS: usize = 13;
    pub(super) const LAND_US: usize = 14;
    pub(super) const UP_US: usize = 15;
    pub(super) const OWN_MEMORY: usize = 16;
    pub(super) const UNWATCHED: usize = 17;
    pub(super) const REFUSED: usize = 18;
    pub(super) const RESULTS: usize = 19;
}

fn add(which: usize, n: u64) {
    STATS[which].fetch_add(n, Ordering::Relaxed);
}

/// A view of the image: the buffer, the card address of the title address
/// it was asked for, and that address's offset in the image.
pub(crate) struct View {
    pub(crate) buffer: ID3D12Resource,
    pub(crate) gpu: u64,
    pub(crate) offset: u64,
}

/// Title addresses and the image's slots.
#[derive(Default)]
struct Slots {
    /// By title slot (address / [`SLOT`]): the image slot.
    of: HashMap<u64, u32>,
    /// By image slot: the title slot.
    title: Vec<Option<u64>>,
}

impl Slots {
    fn image_slot(&self, title: u64) -> Option<u32> {
        self.of.get(&title).copied()
    }

    /// Slots for the title slots `first..=last`, one run: those given keep
    /// theirs, the others are given the slots next to them. `None` if that
    /// cannot be done.
    fn run(&mut self, first: u64, last: u64) -> Option<u32> {
        if self.title.is_empty() {
            self.title = vec![None; SLOTS];
        }
        // Where the run would start, from a title slot that has one.
        let start = (first..=last).find_map(|t| self.of.get(&t).map(|&s| i64::from(s) - (t - first) as i64));
        let start = match start {
            Some(start) => start,
            None => {
                // A run of free slots, after the slot of the title slot below
                // if there is one (so that the next one up can join it), else
                // the first free run with a free slot after it.
                let n = (last - first + 1) as usize;
                let free = |at: usize| (at..at + n).all(|s| s < SLOTS && self.title[s].is_none());
                let below = first.checked_sub(1).and_then(|t| self.of.get(&t)).map(|&s| s as usize + 1);
                match below.filter(|&at| free(at)) {
                    Some(at) => at as i64,
                    None => (0..SLOTS).find(|&at| free(at) && (at + n >= SLOTS || self.title[at + n].is_none()))
                        .or_else(|| (0..SLOTS).find(|&at| free(at)))? as i64,
                }
            }
        };
        // Every title slot of the run at its place, or none.
        for t in first..=last {
            let s = start + (t - first) as i64;
            if s < 0 || s as usize >= SLOTS {
                return None;
            }
            match (self.of.get(&t), self.title[s as usize]) {
                (Some(&had), _) if i64::from(had) == s => {}
                (None, None) => {}
                _ => return None,
            }
        }
        for t in first..=last {
            let s = (start + (t - first) as i64) as usize;
            self.of.insert(t, s as u32);
            self.title[s] = Some(t);
        }
        Some(start as u32)
    }
}

/// A heap of ours whose tiles the image's are mapped to.
struct Heap {
    heap: ID3D12Heap,
    used: u32,
}

/// The image's tiles: which are mapped, and the heaps.
#[derive(Default)]
struct Tiles {
    /// One bit per tile of the image.
    mapped: Vec<u64>,
    heaps: Vec<Heap>,
}

impl Tiles {
    fn is_mapped(&self, tile: u64) -> bool {
        self.mapped.get((tile / 64) as usize).is_some_and(|w| w & (1 << (tile % 64)) != 0)
    }

    fn mark(&mut self, tile: u64) {
        let word = (tile / 64) as usize;
        if self.mapped.len() <= word {
            self.mapped.resize(word + 1, 0);
        }
        self.mapped[word] |= 1 << (tile % 64);
    }
}

/// What the submitting thread keeps: our lists, the pipelines, the ring,
/// the snapshot buffer and the result buffers.
struct Work {
    lists: Vec<(ID3D12CommandAllocator, ID3D12GraphicsCommandList)>,
    scatter: (ID3D12RootSignature, ID3D12PipelineState),
    compare: (ID3D12RootSignature, ID3D12PipelineState),
    /// The pass that says which pieces of results on the card are copied
    /// back (`None`: it could not be made; the results are in the PC's
    /// memory).
    pieces: Option<(ID3D12RootSignature, ID3D12PipelineState)>,
    ring: Ring,
    /// The snapshot of declared ranges, on the card, and its bytes. One for
    /// all submissions: each one's compare runs before the next one's
    /// snapshot on the queue.
    before: Option<(ID3D12Resource, u64)>,
    /// Result buffers given back: buffer, mapping, bytes.
    results: Vec<Results>,
}

/// What a landing gives back: its ring number, lists and results.
struct Given {
    number: Option<u64>,
    lists: Vec<(ID3D12CommandAllocator, ID3D12GraphicsCommandList)>,
    results: Option<Results>,
}

// SAFETY: as `Plan`'s.
unsafe impl Send for Given {}

/// See [`Given`].
static GIVEN: Mutex<Vec<Given>> = Mutex::new(Vec::new());

/// Ranges of views whose shader output stays on the card, never compared
/// nor landed (`crate::shadow`: `VICTORY_NO_BACK_LEN`, the upscaler's own
/// buffers, `VICTORY_WC_NO_BACK`), start to end. A plan sends no gap over
/// them, as over ranges flights may be writing: there the reference does
/// not hold the card's bytes, and the 16 unchanged bytes a gap may carry
/// would put the reference's over the shaders' output. [`freed`] forgets
/// what it touches.
static KEPT: Mutex<std::collections::BTreeMap<usize, usize>> = Mutex::new(std::collections::BTreeMap::new());

/// See [`KEPT`].
pub(crate) fn kept_on_card(at: usize, len: usize) {
    if len == 0 {
        return;
    }
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let end = kept.entry(at).or_insert(at + len);
    *end = (*end).max(at + len);
}

struct Results {
    buffer: ID3D12Resource,
    data: *mut u8,
    bytes: u64,
    /// With `VICTORY_CARD_IMAGE_RESULTS_ON_CARD`: the same bytes in the
    /// card's own memory, which the compare writes, and the predicates of
    /// the copies back (one 64-bit value per piece).
    card: Option<(ID3D12Resource, ID3D12Resource)>,
}

/// Upload memory the sends come from, handed out front to back, given back
/// in the order the plans land.
struct Ring {
    /// Kept alive while its mapping is written.
    _buffer: ID3D12Resource,
    data: *mut u8,
    gpu: u64,
    /// The next byte to hand out, and the first one still held.
    head: u64,
    tail: u64,
    /// Spans held, by plan: (plan, start, end).
    held: VecDeque<(u64, u64, u64)>,
}

impl Ring {
    /// `n` bytes in one run, or `None` if there is no such room.
    fn take(&mut self, plan: u64, n: u64) -> Option<u64> {
        let n = n.next_multiple_of(256);
        if n == 0 || n > RING / 2 {
            return None;
        }
        let empty = self.held.is_empty();
        let at = if empty {
            self.head = 0;
            self.tail = 0;
            0
        } else if self.head >= self.tail {
            if self.head + n <= RING {
                self.head
            } else if n < self.tail {
                0
            } else {
                return None;
            }
        } else if self.head + n < self.tail {
            self.head
        } else {
            return None;
        };
        self.head = at + n;
        self.held.push_back((plan, at, at + n));
        Some(at)
    }

    /// The span of the last plan is `used` bytes long.
    fn shrink(&mut self, plan: u64, used: u64) {
        if let Some(last) = self.held.back_mut()
            && last.0 == plan
        {
            last.2 = last.1 + used.next_multiple_of(256);
            self.head = last.2;
        }
    }

    fn give_back(&mut self, plan: u64) {
        self.held.retain(|h| h.0 != plan);
        self.tail = self.held.front().map_or(self.head, |h| h.1);
    }
}

/// The image.
struct Image {
    buffer: ID3D12Resource,
    gpu: u64,
    slots: RwLock<Slots>,
    tiles: Mutex<Tiles>,
    /// The reference: the CPU's mirror of the image (reserved, committed by
    /// tile as tiles are mapped), at the image's offsets.
    mirror: usize,
    /// By image page: the write-watch asking as of which the page was sent
    /// up (0: never). Reserved as the mirror.
    sent: usize,
    work: Mutex<Option<Work>>,
    /// The buffers the views are made of ([`Alias`]), under the tiles' lock
    /// when they are mapped.
    aliases: Mutex<Vec<Alias>>,
}

/// A reserved buffer over a run of the image's slots, its tiles mapped as
/// the image's are there (`CopyTileMappings`): what the copies' views are
/// made of. A typed buffer view counts its first element from its buffer's
/// start, and the host takes at most 2^27 elements there: views of the
/// image itself past its first 512 MiB removed the device (309, 311, 312:
/// "the application made a call that is invalid", while buffer views of
/// R32 formats at image slots 2 and up were made).
struct Alias {
    first: u64,
    slots: u64,
    buffer: ID3D12Resource,
    gpu: u64,
}

// SAFETY: D3D12 objects (free-threaded); the mirror and the page table are
// our own reservations, read and written under `LOCKS` and atomically.
unsafe impl Send for Image {}
// SAFETY: as above.
unsafe impl Sync for Image {}
// SAFETY: as above; the work is touched under its lock.
unsafe impl Send for Work {}

/// Locks of the reference, by 64 KiB of the image: an up and a landing of
/// the same page do not cross.
static LOCKS: [Mutex<()>; 64] = [const { Mutex::new(()) }; 64];

fn lock_of(offset: u64) -> std::sync::MutexGuard<'static, ()> {
    LOCKS[((offset / TILE) % 64) as usize].lock().unwrap_or_else(|e| e.into_inner())
}

/// Memory newly mapped: title ranges whose pages go up whole at the next
/// submission, whoever asks for them.
static FILL: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

/// The title ranges of views the lists being prepared refresh
/// (`crate::shadow::Shadow::update` of a view), taken by [`before`]: one
/// look per submission over the memory they touch, not one per copy.
static REFRESHED: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

/// A view's refresh of title memory `[at, at + len)`: noted for the
/// submission being prepared.
pub(crate) fn refreshed(at: usize, len: usize) {
    if len == 0 {
        return;
    }
    let mut all = REFRESHED.lock().unwrap_or_else(|e| e.into_inner());
    // Lists ask for the same ranges over and over.
    if all.last() != Some(&(at, at + len)) {
        all.push((at, at + len));
    }
}

/// The declared ranges of plans not landed yet (title pages, joined), by
/// plan: a dword there that the title did not change may hold what a
/// shader wrote on the card.
static FLYING: Mutex<Vec<(u64, Vec<(usize, usize)>)>> = Mutex::new(Vec::new());

fn image() -> Option<&'static Image> {
    static IMAGE: OnceLock<Option<Image>> = OnceLock::new();
    IMAGE
        .get_or_init(|| match make() {
            Ok(image) => Some(image),
            Err(e) => {
                tracing::warn!(error = %e, "no card image: buffers and windows are host copies as before");
                None
            }
        })
        .as_ref()
}

fn reserve(bytes: u64) -> windows::core::Result<usize> {
    use windows_sys::Win32::System::Memory::{MEM_RESERVE, PAGE_NOACCESS, VirtualAlloc};
    // SAFETY: a reservation of our own.
    let at = unsafe { VirtualAlloc(std::ptr::null(), bytes as usize, MEM_RESERVE, PAGE_NOACCESS) } as usize;
    if at == 0 {
        return Err(windows::core::Error::from_thread());
    }
    Ok(at)
}

fn commit(at: usize, bytes: usize) -> bool {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, PAGE_READWRITE, VirtualAlloc};
    // SAFETY: inside a reservation of our own (committing twice is allowed).
    !unsafe { VirtualAlloc(at as *const _, bytes, MEM_COMMIT, PAGE_READWRITE) }.is_null()
}

fn make() -> windows::core::Result<Image> {
    let host = crate::host::host().ok_or_else(windows::core::Error::empty)?;
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: IMAGE_BYTES,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation of a reserved buffer.
    unsafe { host.device.CreateReservedResource(&desc, D3D12_RESOURCE_STATE_COMMON, None, &mut made)? };
    let buffer = made.ok_or_else(windows::core::Error::empty)?;
    crate::host::name(&buffer, || "the card image of the title's memory".into());
    // SAFETY: a live buffer.
    let gpu = unsafe { buffer.GetGPUVirtualAddress() };
    let mirror = reserve(IMAGE_BYTES)?;
    let sent = reserve(IMAGE_BYTES / PAGE as u64 * 8)?;
    Ok(Image {
        buffer,
        gpu,
        slots: RwLock::default(),
        tiles: Mutex::default(),
        mirror,
        sent,
        work: Mutex::new(None),
        aliases: Mutex::new(Vec::new()),
    })
}

/// A reserved buffer of `bytes`, as the image is made.
fn reserved(bytes: u64) -> windows::core::Result<ID3D12Resource> {
    let host = crate::host::host().ok_or_else(windows::core::Error::empty)?;
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: bytes,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation of a reserved buffer.
    unsafe { host.device.CreateReservedResource(&desc, D3D12_RESOURCE_STATE_COMMON, None, &mut made)? };
    made.ok_or_else(windows::core::Error::empty)
}

impl Image {
    /// The image offset of a title address, if its slot has one.
    fn offset_of(&self, slots: &Slots, address: u64) -> Option<u64> {
        let s = slots.image_slot(address / SLOT)?;
        Some(u64::from(s) * SLOT + address % SLOT)
    }

    /// The title address of an image offset.
    fn title_of(&self, slots: &Slots, offset: u64) -> Option<u64> {
        let t = (*slots.title.get((offset / SLOT) as usize)?)?;
        Some(t * SLOT + offset % SLOT)
    }

    fn sent(&self, offset: u64) -> &AtomicU64 {
        // SAFETY: committed with the page's tile ([`Image::map`]); atomics of
        // the reservation's own.
        unsafe { &*((self.sent + (offset / PAGE as u64) as usize * 8) as *const AtomicU64) }
    }

    fn mirror(&self, offset: u64) -> *mut u8 {
        (self.mirror + offset as usize) as *mut u8
    }

    /// Gives `[offset, offset + len)` of the image tiles of ours, where it
    /// has none; `false` if the card had no room.
    fn map(&self, offset: u64, len: u64, title: u64) -> bool {
        let host = match crate::host::host() {
            Some(host) => host,
            None => return false,
        };
        let (first, last) = (offset / TILE, (offset + len).div_ceil(TILE));
        let mut tiles = self.tiles.lock().unwrap_or_else(|e| e.into_inner());
        let wanted: Vec<u64> = (first..last).filter(|&t| !tiles.is_mapped(t)).collect();
        if wanted.is_empty() {
            return true;
        }
        // Runs of the image's tiles, each onto a run of one heap's.
        let mut runs: Vec<(usize, u32, u32, u32)> = Vec::new();
        let mut i = 0;
        while i < wanted.len() {
            let heap = match tiles.heaps.iter().position(|h| h.used < HEAP_TILES) {
                Some(heap) => heap,
                None => {
                    let desc = D3D12_HEAP_DESC {
                        SizeInBytes: u64::from(HEAP_TILES) * TILE,
                        Properties: D3D12_HEAP_PROPERTIES {
                            Type: D3D12_HEAP_TYPE_DEFAULT,
                            ..Default::default()
                        },
                        Alignment: 0,
                        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
                    };
                    let mut made: Option<ID3D12Heap> = None;
                    // SAFETY: plain creation; the out pointer is ours.
                    if let Err(e) = unsafe { host.device.CreateHeap::<ID3D12Heap>(&raw const desc, &raw mut made) } {
                        tracing::warn!(error = %e, "no heap for the card image: memory there is a copy as before");
                        return false;
                    }
                    let Some(heap) = made else {
                        return false;
                    };
                    crate::host::name(&heap, || "tiles of the card image".into());
                    tiles.heaps.push(Heap { heap, used: 0 });
                    tiles.heaps.len() - 1
                }
            };
            let h = &mut tiles.heaps[heap];
            // Image tiles that follow each other, onto the heap's next ones.
            let mut n = 1;
            while i + n < wanted.len() && wanted[i + n] == wanted[i + n - 1] + 1 && h.used + (n as u32) < HEAP_TILES {
                n += 1;
            }
            runs.push((heap, wanted[i] as u32, h.used, n as u32));
            h.used += n as u32;
            i += n;
        }
        // The reference and the page table there first: the image is empty
        // of the title's bytes until its pages are sent ([`FILL`]).
        let (from, to) = (first * TILE, last * TILE);
        if !commit(self.mirror + from as usize, (to - from) as usize)
            || !commit(self.sent + (from / PAGE as u64) as usize * 8, ((to - from) / PAGE as u64 * 8) as usize)
        {
            tracing::warn!("no memory for the card image's reference: memory there is a copy as before");
            return false;
        }
        crate::host::before_tile_mappings();
        let began = std::time::Instant::now();
        let mut calls = 0;
        for (heap, h) in tiles.heaps.iter().enumerate() {
            let mine: Vec<&(usize, u32, u32, u32)> = runs.iter().filter(|r| r.0 == heap).collect();
            if mine.is_empty() {
                continue;
            }
            let at: Vec<D3D12_TILED_RESOURCE_COORDINATE> =
                mine.iter().map(|r| D3D12_TILED_RESOURCE_COORDINATE { X: r.1, ..Default::default() }).collect();
            let size: Vec<D3D12_TILE_REGION_SIZE> = mine.iter().map(|r| D3D12_TILE_REGION_SIZE { NumTiles: r.3, ..Default::default() }).collect();
            let starts: Vec<u32> = mine.iter().map(|r| r.2).collect();
            let counts: Vec<u32> = mine.iter().map(|r| r.3).collect();
            // SAFETY: a live reserved buffer and a live heap of ours; as many
            // regions as ranges, each the same number of tiles, in arrays
            // that live through the call.
            unsafe {
                host.queue().UpdateTileMappings(
                    &self.buffer,
                    at.len() as u32,
                    Some(at.as_ptr()),
                    Some(size.as_ptr()),
                    &h.heap,
                    starts.len() as u32,
                    None,
                    Some(starts.as_ptr()),
                    Some(counts.as_ptr()),
                    D3D12_TILE_MAPPING_FLAG_NONE,
                );
            }
            calls += 1;
        }
        add(stat::MAP_CALLS, calls);
        add(stat::MAP_US, began.elapsed().as_micros() as u64);
        for &t in &wanted {
            tiles.mark(t);
        }
        add(stat::MAPPED, wanted.len() as u64 * TILE);
        // The aliases over the new tiles map them as the image does.
        {
            let aliases = self.aliases.lock().unwrap_or_else(|e| e.into_inner());
            let mut k = 0;
            while k < wanted.len() {
                let mut n = 1;
                while k + n < wanted.len() && wanted[k + n] == wanted[k] + n as u64 {
                    n += 1;
                }
                let (a, b) = (wanted[k], wanted[k] + n as u64);
                for alias in aliases.iter() {
                    let (from, to) = (alias.first * SLOT / TILE, (alias.first + alias.slots) * SLOT / TILE);
                    let (x, y) = (a.max(from), b.min(to));
                    if x < y {
                        copy_tiles(host, &alias.buffer, x - from, &self.buffer, x, y - x);
                    }
                }
                k += n;
            }
        }
        drop(tiles);
        // What the title holds there goes up whole, at the next submission:
        // the title range of each run of new tiles.
        let mut fill = FILL.lock().unwrap_or_else(|e| e.into_inner());
        let mut k = 0;
        while k < wanted.len() {
            let mut n = 1;
            while k + n < wanted.len() && wanted[k + n] == wanted[k] + n as u64 {
                n += 1;
            }
            let at = title + (wanted[k] * TILE - offset.min(wanted[k] * TILE)).min(u64::MAX - title);
            let start = (title as i128 + (wanted[k] * TILE) as i128 - offset as i128).max(0) as usize;
            let _ = at;
            fill.push((start, start + n * TILE as usize));
            k += n;
        }
        true
    }
}

/// A view of the image for title memory `[start, start + len)`, its tiles
/// mapped; `None` if the image is off, or the memory cannot be one run of
/// it (memory is then copied as before).
pub(crate) fn view(start: u64, len: u64) -> Option<View> {
    if !on() || len == 0 {
        return None;
    }
    let image = image()?;
    let (first, last) = (start / SLOT, (start + len - 1) / SLOT);
    let offset = {
        let known = {
            let slots = image.slots.read().unwrap_or_else(|e| e.into_inner());
            (first..=last).all(|t| slots.image_slot(t).is_some()).then(|| image.offset_of(&slots, start)).flatten()
        };
        match known {
            Some(offset) => Some(offset),
            None => {
                let mut slots = image.slots.write().unwrap_or_else(|e| e.into_inner());
                slots.run(first, last).and_then(|_| image.offset_of(&slots, start))
            }
        }
    };
    let Some(offset) = offset.filter(|&o| {
        // One run: the end's offset follows the start's.
        let slots = image.slots.read().unwrap_or_else(|e| e.into_inner());
        image.offset_of(&slots, start + len - 1) == Some(o + len - 1)
    }) else {
        add(stat::REFUSED, 1);
        return None;
    };
    if !image.map(offset, len, start) {
        return None;
    }
    // Of the buffer over its run of slots ([`Alias`]).
    let (first_slot, last_slot) = (offset / SLOT, (offset + len - 1) / SLOT);
    let (buffer, gpu, base) = image.alias(first_slot, last_slot - first_slot + 1)?;
    add(stat::MADE, 1);
    add(stat::ALIVE, 1);
    let offset = offset - base;
    Some(View { buffer, gpu: gpu + offset, offset })
}

/// Copies `tiles` tiles' mappings of `from` at `from_tile` to `to` at
/// `to_tile`, on the drawing queue (in order with the image's own).
fn copy_tiles(host: &crate::host::Host, to: &ID3D12Resource, to_tile: u64, from: &ID3D12Resource, from_tile: u64, tiles: u64) {
    let (at, source) = (
        D3D12_TILED_RESOURCE_COORDINATE { X: to_tile as u32, ..Default::default() },
        D3D12_TILED_RESOURCE_COORDINATE { X: from_tile as u32, ..Default::default() },
    );
    let size = D3D12_TILE_REGION_SIZE { NumTiles: tiles as u32, ..Default::default() };
    // SAFETY: live reserved buffers; the regions lie in both.
    unsafe { host.queue().CopyTileMappings(to, &at, from, &source, &size, D3D12_TILE_MAPPING_FLAG_NONE) };
    add(stat::MAP_CALLS, 1);
}

impl Image {
    /// The buffer over `slots` image slots from `first` on ([`Alias`]):
    /// itself, its GPU address and the image offset it begins at. Made, and
    /// its tiles mapped as the image's, the first time.
    fn alias(&self, first: u64, slots: u64) -> Option<(ID3D12Resource, u64, u64)> {
        let host = crate::host::host()?;
        // (The tiles' lock first, as in `map`: no tile is mapped meanwhile.)
        let tiles = self.tiles.lock().unwrap_or_else(|e| e.into_inner());
        let mut aliases = self.aliases.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(a) = aliases.iter().find(|a| a.first <= first && first + slots <= a.first + a.slots) {
            return Some((a.buffer.clone(), a.gpu, a.first * SLOT));
        }
        let buffer = match reserved(slots * SLOT) {
            Ok(buffer) => buffer,
            Err(e) => {
                tracing::warn!(error = %e, "no buffer over the card image's slots: memory there is a copy as before");
                return None;
            }
        };
        crate::host::name(&buffer, || format!("the card image, slots {first} to {}", first + slots - 1));
        crate::host::before_tile_mappings();
        // Only runs of tiles mapped: the rest stays unmapped as made.
        let (from, to) = (first * SLOT / TILE, (first + slots) * SLOT / TILE);
        let mut t = from;
        while t < to {
            if !tiles.is_mapped(t) {
                t += 1;
                continue;
            }
            let mut n = 1;
            while t + n < to && tiles.is_mapped(t + n) {
                n += 1;
            }
            copy_tiles(host, &buffer, t - from, &self.buffer, t, n);
            t += n;
        }
        // SAFETY: a live buffer.
        let gpu = unsafe { buffer.GetGPUVirtualAddress() };
        add(stat::ALIASES, 1);
        aliases.push(Alias { first, slots, buffer: buffer.clone(), gpu });
        drop(tiles);
        Some((buffer, gpu, first * SLOT))
    }
}

/// A view let go.
pub(crate) fn view_gone() {
    STATS[stat::ALIVE].fetch_sub(1, Ordering::Relaxed);
}

/// The title frees, unmaps or maps anew `[at, at + len)`: what the image
/// holds there is not what will be there. Its pages go up whole when next
/// used.
pub(crate) fn freed(at: usize, len: usize) {
    if !on() || len == 0 {
        return;
    }
    let Some(image) = image() else {
        return;
    };
    let slots = image.slots.read().unwrap_or_else(|e| e.into_inner());
    let tiles = image.tiles.lock().unwrap_or_else(|e| e.into_inner());
    let (first, end) = (at / PAGE * PAGE, (at + len).div_ceil(PAGE) * PAGE);
    let mut page = first;
    while page < end {
        if let Some(offset) = image.offset_of(&slots, page as u64)
            && tiles.is_mapped(offset / TILE)
        {
            image.sent(offset).store(0, Ordering::Relaxed);
        }
        page += PAGE;
    }
    drop(tiles);
    {
        let mut checked = CHECKED.lock().unwrap_or_else(|e| e.into_inner());
        for p in first / crate::watch::PAGE..end.div_ceil(crate::watch::PAGE) {
            checked.remove(&p);
        }
    }
    RANGE_SEEN.lock().unwrap_or_else(|e| e.into_inner()).retain(|&(a, b), _| b <= first || end <= a);
    QUEUED.lock().unwrap_or_else(|e| e.into_inner()).retain(|&(a, b), _| b <= first || end <= a);
    KEPT.lock().unwrap_or_else(|e| e.into_inner()).retain(|&a, &mut b| b <= first || end <= a);
    // After the marks: a plan that takes the range finds them reset.
    UNSENT.lock().unwrap_or_else(|e| e.into_inner()).push((first, end));
}

/// By range of a plan (`[from, to)` of title memory, as joined): the asking
/// as of which a plan walked all of it. The next plan of the same range
/// asks the write watch only for pages written after that
/// (`crate::watch::writes_since`; `VICTORY_CARD_IMAGE_SINCE`, on with the
/// image; `=0` asks for all written since tracking began, as 308-344 did; it
/// can change while the title runs. 345's AB: the walk 0.9-1.4 ms a frame
/// with it, 2.3-2.8 without, the asking 10.5-13.3 against 13-14.2; the
/// journal still reads every note of the range, the answers unchanged.)
/// [`freed`] forgets the ranges it touches.
/// The queue's watch pages noted and not walked yet, with their asking
/// (`VICTORY_CARD_IMAGE_QUEUE`).
static PENDING: Mutex<std::collections::BTreeMap<usize, u64>> = Mutex::new(std::collections::BTreeMap::new());
/// The queue's ranges walked whole, with the number of the time the queue
/// was turned on when they were.
static QUEUED: Mutex<std::collections::HashMap<(usize, usize), u64, std::hash::BuildHasherDefault<std::collections::hash_map::DefaultHasher>>> =
    Mutex::new(std::collections::HashMap::with_hasher(std::hash::BuildHasherDefault::new()));
/// The times the queue was turned on, and whether it was on at the last plan.
static QUEUE_EPOCH: AtomicU64 = AtomicU64::new(0);
static QUEUE_WAS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

static RANGE_SEEN: Mutex<std::collections::HashMap<(usize, usize), u64, std::hash::BuildHasherDefault<std::collections::hash_map::DefaultHasher>>> =
    Mutex::new(std::collections::HashMap::with_hasher(std::hash::BuildHasherDefault::new()));

/// By watch page (`crate::watch::PAGE`, 64 KiB, of title memory): the
/// asking as of which a plan found every one of its 4 KiB pages sent or
/// looked at. A plan leaves out a watch page written no later than that
/// (`VICTORY_CARD_IMAGE_SPARSE`): the watch's answer names every page
/// written since tracking began, and 323 walked 1.5 million 4 KiB pages a
/// frame for 12,000 looked at. [`freed`] forgets the memory freed.
static CHECKED: Mutex<std::collections::HashMap<usize, u64, std::hash::BuildHasherDefault<std::collections::hash_map::DefaultHasher>>> =
    Mutex::new(std::collections::HashMap::with_hasher(std::hash::BuildHasherDefault::new()));

/// Title ranges whose pages may be marked never sent ([`freed`]), until a
/// plan has walked them page by page: elsewhere a plan walks only what the
/// write watch says was written (`VICTORY_CARD_IMAGE_SPARSE`).
static UNSENT: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

/// `ranges` less `less` (both sorted and joined).
fn less_ranges(ranges: &[(usize, usize)], less: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for &(mut a, b) in ranges {
        let mut i = less.partition_point(|r| r.1 <= a);
        while a < b {
            match less.get(i) {
                Some(&(x, y)) if x < b => {
                    if a < x {
                        out.push((a, x));
                    }
                    a = a.max(y);
                    i += 1;
                }
                _ => {
                    out.push((a, b));
                    break;
                }
            }
        }
    }
    out
}

/// A title buffer copy at its place in a list put `bytes` at `address`
/// into title memory at submission (`host/place.rs`): the card copies them
/// itself, so they are not sent up. The reference takes them.
pub(crate) fn placed_copy(address: usize, bytes: &[u8]) {
    let Some(image) = image() else {
        return;
    };
    let slots = image.slots.read().unwrap_or_else(|e| e.into_inner());
    let tiles = image.tiles.lock().unwrap_or_else(|e| e.into_inner());
    let mut at = 0;
    while at < bytes.len() {
        let address = address + at;
        let n = (PAGE - address % PAGE).min(bytes.len() - at);
        if let Some(offset) = image.offset_of(&slots, address as u64)
            && tiles.is_mapped(offset / TILE)
            && image.sent(offset).load(Ordering::Relaxed) != 0
        {
            let _lock = lock_of(offset);
            // SAFETY: a committed page of the reference.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr().add(at), image.mirror(offset), n) };
        }
        at += n;
    }
}

/// What a submission does with the image: its list ahead of the lists,
/// its compare behind them, and what the relay lands when it has run.
pub(crate) struct Plan {
    number: u64,
    prelude: Option<(ID3D12CommandAllocator, ID3D12GraphicsCommandList)>,
    check: Option<(ID3D12CommandAllocator, ID3D12GraphicsCommandList)>,
    results: Option<Results>,
    /// Entries the results hold at most.
    most: usize,
    /// Memory of its own its sends came from (no room in the ring).
    own: Option<ID3D12Resource>,
    /// The snapshot buffer it used (kept alive while it may be in use).
    _before: Option<ID3D12Resource>,
    in_ring: bool,
}

// SAFETY: D3D12 objects (free-threaded) and our mapping of the results,
// which only the landing reads, once the card is done.
unsafe impl Send for Plan {}

impl Plan {
    /// Its list ahead of the submission's lists.
    pub(crate) fn ahead(&self) -> Option<ID3D12CommandList> {
        self.prelude.as_ref().and_then(|p| p.1.cast().ok())
    }

    /// Its compare behind them.
    pub(crate) fn behind(&self) -> Option<ID3D12CommandList> {
        self.check.as_ref().and_then(|p| p.1.cast().ok())
    }
}

const SCATTER: &str = r#"
#define RS "RootConstants(num32BitConstants=1, b0), SRV(t0), SRV(t1), UAV(u0)"
cbuffer Records : register(b0) {
    uint first;  // the first record of this dispatch
};
// The bytes sent, and the records: (where in the slot, where in `ring`, bytes).
ByteAddressBuffer ring : register(t0);
ByteAddressBuffer records : register(t1);
// The image, from the slot's start.
RWByteAddressBuffer slot : register(u0);
[RootSignature(RS)]
[numthreads(64, 1, 1)]
void main(uint3 g : SV_GroupID, uint t : SV_GroupIndex) {
    uint3 r = records.Load3((first + g.x) * 12u);
    [loop]
    for (uint at = t * 4u; at < r.z; at += 256u) {
        slot.Store(r.x + at, ring.Load(r.y + at));
    }
}
"#;

/// After a submission's lists: each 4 KiB page of a declared range is
/// compared with its snapshot, dword by dword, and a page that changed
/// is written whole into the results with a mask of its changed dwords.
const COMPARE: &str = r#"
#define RS "RootConstants(num32BitConstants=3, b0), SRV(t0), SRV(t1), UAV(u0)"
cbuffer Range : register(b0) {
    uint pages;  // pages in this dispatch
    uint page;   // the image page of the first
    uint most;   // entries the results hold
};
ByteAddressBuffer now : register(t0);     // the image, from the first page
ByteAddressBuffer before : register(t1);  // its snapshot, from the first page
// Dword 0: entries written; entries from byte 16: the page (dword 0),
// a mask of 1,024 bits (from byte 16), the page's bytes (from byte 144).
RWByteAddressBuffer results : register(u0);
groupshared uint mask[32];
groupshared uint slot;
[RootSignature(RS)]
[numthreads(64, 1, 1)]
void main(uint3 g : SV_GroupID, uint t : SV_GroupIndex) {
    if (t < 32u) mask[t] = 0u;
    GroupMemoryBarrierWithGroupSync();
    uint base = g.x * 4096u;
    uint4 v[4];
    [unroll]
    for (uint i = 0u; i < 4u; ++i) {
        uint at = base + i * 1024u + t * 16u;
        v[i] = now.Load4(at);
        uint4 b = before.Load4(at);
        uint nib = (v[i].x != b.x ? 1u : 0u) | (v[i].y != b.y ? 2u : 0u) | (v[i].z != b.z ? 4u : 0u) | (v[i].w != b.w ? 8u : 0u);
        // Dword i * 256 + t * 4 + k of the page: bit (t % 8) * 4 + k of word i * 8 + t / 8.
        if (nib != 0u) InterlockedOr(mask[i * 8u + t / 8u], nib << ((t % 8u) * 4u));
    }
    GroupMemoryBarrierWithGroupSync();
    if (t == 0u) {
        uint changed = 0u;
        [loop]
        for (uint k = 0u; k < 32u; ++k) changed |= mask[k];
        uint s = 0xFFFFFFFFu;
        if (changed != 0u) {
            results.InterlockedAdd(0u, 1u, s);
            if (s >= most) s = 0xFFFFFFFFu;
        }
        slot = s;
    }
    GroupMemoryBarrierWithGroupSync();
    if (slot == 0xFFFFFFFFu) return;
    uint entry = 16u + slot * 4240u;
    if (t == 0u) results.Store(entry, page + g.x);
    if (t < 32u) results.Store(entry + 16u + t * 4u, mask[t]);
    [unroll]
    for (uint j = 0u; j < 4u; ++j) results.Store4(entry + 144u + j * 1024u + t * 16u, v[j]);
}
"#;

/// After the compare, its results on the card: which pieces of them hold
/// entries (`per` entries each), as the predicates of their copies back
/// (64 bits each, not 0: copied).
const PIECES: &str = r#"
#define RS "RootConstants(num32BitConstants=3, b0), UAV(u0), UAV(u1)"
cbuffer Pieces : register(b0) {
    uint pieces;
    uint per;
    uint most;
};
RWByteAddressBuffer results : register(u0);
RWByteAddressBuffer copied : register(u1);
[RootSignature(RS)]
[numthreads(64, 1, 1)]
void main(uint3 d : SV_DispatchThreadID) {
    if (d.x >= pieces) return;
    uint n = min(results.Load(0u), most);
    copied.Store2(d.x * 8u, uint2(n > d.x * per ? 1u : 0u, 0u));
}
"#;

/// Pieces the results on the card are copied back in, at most: each copy
/// is recorded, and a piece copies up to `most / PIECES_MOST` entries more
/// than were written.
const PIECES_MOST: usize = 256;

fn pipeline(host: &crate::host::Host, source: &str) -> windows::core::Result<(ID3D12RootSignature, ID3D12PipelineState)> {
    let code = crate::host::compile(source, windows::core::s!("main"), windows::core::s!("cs_5_1"))?;
    // SAFETY: the shader's bytes; the root signature is inside it.
    unsafe {
        let root: ID3D12RootSignature = host.device.CreateRootSignature(0, &code)?;
        let pso: ID3D12PipelineState = host.device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::transmute_copy(&root),
            CS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: code.as_ptr().cast(),
                BytecodeLength: code.len(),
            },
            ..Default::default()
        })?;
        Ok((root, pso))
    }
}

fn make_work(host: &crate::host::Host) -> windows::core::Result<Work> {
    let scatter = pipeline(host, SCATTER)?;
    let compare = pipeline(host, COMPARE)?;
    let pieces = pipeline(host, PIECES).inspect_err(|e| tracing::warn!(error = %e, "the card image's results stay in the PC's memory")).ok();
    let (buffer, data) = host.shared_buffer(RING).ok_or_else(windows::core::Error::empty)?;
    crate::host::name(&buffer, || "the card image's sends".into());
    // SAFETY: a live buffer.
    let gpu = unsafe { buffer.GetGPUVirtualAddress() };
    Ok(Work {
        lists: Vec::new(),
        scatter,
        compare,
        pieces,
        ring: Ring {
            _buffer: buffer,
            data,
            gpu,
            head: 0,
            tail: 0,
            held: VecDeque::new(),
        },
        before: None,
        results: Vec::new(),
    })
}

fn list(host: &crate::host::Host, work: &mut Work) -> Option<(ID3D12CommandAllocator, ID3D12GraphicsCommandList)> {
    let pair = match work.lists.pop() {
        Some(pair) => pair,
        None => {
            // SAFETY: plain object creation.
            let made = unsafe {
                (|| -> windows::core::Result<_> {
                    let allocator: ID3D12CommandAllocator = host.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
                    let list: ID3D12GraphicsCommandList =
                        host.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
                    list.Close()?;
                    Ok((allocator, list))
                })()
            };
            match made {
                Ok(pair) => pair,
                Err(e) => {
                    tracing::warn!(error = %e, "no list for the card image");
                    return None;
                }
            }
        }
    };
    // SAFETY: the pair's last run is done (it came back from a landing).
    let reset = unsafe { pair.0.Reset().and_then(|()| pair.1.Reset(&pair.0, None)) };
    match reset {
        Ok(()) => Some(pair),
        Err(e) => {
            tracing::warn!(error = %e, "a list of the card image could not be reset");
            None
        }
    }
}

/// Everything before is done, and seen, by what follows.
///
/// # Safety
/// An open list.
unsafe fn wait_for_all(host: &crate::host::Host, list: &ID3D12GraphicsCommandList) {
    static ENHANCED: OnceLock<bool> = OnceLock::new();
    let enhanced = *ENHANCED.get_or_init(|| {
        let mut o = D3D12_FEATURE_DATA_D3D12_OPTIONS12::default();
        // SAFETY: a feature structure of its size.
        let known = unsafe {
            host.device.CheckFeatureSupport(
                D3D12_FEATURE_D3D12_OPTIONS12,
                (&raw mut o).cast(),
                size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS12>() as u32,
            )
        };
        known.is_ok() && o.EnhancedBarriersSupported.as_bool()
    });
    // SAFETY: the caller's.
    unsafe {
        if enhanced && let Ok(list) = list.cast::<ID3D12GraphicsCommandList7>() {
            let all = [D3D12_GLOBAL_BARRIER {
                SyncBefore: D3D12_BARRIER_SYNC_ALL,
                SyncAfter: D3D12_BARRIER_SYNC_ALL,
                AccessBefore: D3D12_BARRIER_ACCESS_COMMON,
                AccessAfter: D3D12_BARRIER_ACCESS_COMMON,
            }];
            list.Barrier(&[D3D12_BARRIER_GROUP {
                Type: D3D12_BARRIER_TYPE_GLOBAL,
                NumBarriers: 1,
                Anonymous: D3D12_BARRIER_GROUP_0 { pGlobalBarriers: all.as_ptr() },
            }]);
            return;
        }
        let alias = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_ALIASING,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Aliasing: std::mem::ManuallyDrop::new(D3D12_RESOURCE_ALIASING_BARRIER {
                    pResourceBefore: std::mem::ManuallyDrop::new(None),
                    pResourceAfter: std::mem::ManuallyDrop::new(None),
                }),
            },
        };
        let uav = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                    pResource: std::mem::ManuallyDrop::new(None),
                }),
            },
        };
        list.ResourceBarrier(&[alias, uav]);
    }
}

/// `ranges` sorted, joined where they touch, and cut to whole pages.
pub(crate) fn pages_joined(mut ranges: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    for r in &mut ranges {
        *r = (r.0 / PAGE * PAGE, r.1.div_ceil(PAGE) * PAGE);
    }
    ranges.retain(|r| r.0 < r.1);
    // (The sort that finds runs already in order: what is joined here is
    // mostly lists joined before, put one after another, the flights' ranges
    // and the kept ones. With an unstable sort, 346's profile had a fifth of
    // the plan's time on the submitting thread in here.)
    ranges.sort();
    let mut joined: Vec<(usize, usize)> = Vec::with_capacity(ranges.len());
    for (a, e) in ranges {
        match joined.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(e),
            _ => joined.push((a, e)),
        }
    }
    joined
}

/// Whether `[from, to)` touches one of `ranges` (sorted, joined).
fn touches(ranges: &[(usize, usize)], from: usize, to: usize) -> bool {
    let i = ranges.partition_point(|r| r.1 <= from);
    ranges.get(i).is_some_and(|r| r.0 < to)
}

/// The dword runs in which `now` differs from `was` (one page), joined
/// across gaps of up to `gap` dwords; as (first dword, dwords).
#[cfg(test)]
fn changed_dwords(now: &[u8], was: &[u8], gap: usize) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    changed_dwords_into(now, was, gap, &mut runs);
    runs
}

/// [`changed_dwords`] into `runs` (emptied first by the caller), no memory
/// made for a page.
fn changed_dwords_into(now: &[u8], was: &[u8], gap: usize, runs: &mut Vec<(usize, usize)>) {
    let words = now.len() / 4;
    let mut i = 0;
    while i < words {
        // Sixty-four bytes, then eight, at a time over what is the same.
        if i % 16 == 0 && i + 16 <= words && now[i * 4..i * 4 + 64] == was[i * 4..i * 4 + 64] {
            i += 16;
            continue;
        }
        if i % 2 == 0 && i + 2 <= words && now[i * 4..i * 4 + 8] == was[i * 4..i * 4 + 8] {
            i += 2;
            continue;
        }
        if now[i * 4..i * 4 + 4] == was[i * 4..i * 4 + 4] {
            i += 1;
            continue;
        }
        match runs.last_mut() {
            Some(last) if i - (last.0 + last.1) <= gap => last.1 = i + 1 - last.0,
            _ => runs.push((i, 1)),
        }
        i += 1;
    }
}

/// A send: where in the image, where in the memory sent from, bytes.
struct Sending {
    to: u64,
    from: u64,
    bytes: u64,
}

/// What a submission sends up and compares, its lists recorded: the title
/// ranges of views its lists refreshed ([`refreshed`]), and `written`,
/// those its shaders may write. Under the submission lock, in the order of
/// the submissions. `None` if it has nothing to do with the image.
pub(crate) fn before(number: u64, written: Vec<(usize, usize)>) -> Option<Plan> {
    if !on() {
        return None;
    }
    let image = image()?;
    let host = crate::host::host()?;
    let began = std::time::Instant::now();
    let refreshed = std::mem::take(&mut *REFRESHED.lock().unwrap_or_else(|e| e.into_inner()));
    let fill = std::mem::take(&mut *FILL.lock().unwrap_or_else(|e| e.into_inner()));
    if refreshed.is_empty() && written.is_empty() && fill.is_empty() {
        return None;
    }
    let _span = crate::timeline::span("the card image: up");
    let written = pages_joined(written);
    // Declared pages go up as refreshed ones do: the shaders start from the
    // title's bytes, and a page never sent holds whatever the tile held.
    let new_pages = fill.clone();
    // (How much of what is declared no refresh or fill covers: what asking
    // for the declared ranges adds to the asking. Counted with the check,
    // `VICTORY_CARD_IMAGE_CHECK=1`, alone.)
    if check_on() {
        let covered = pages_joined(refreshed.iter().chain(fill.iter()).copied().collect());
        let outside: usize = less_ranges(&written, &covered).iter().map(|r| r.1 - r.0).sum();
        add(stat::DECLARED_OUTSIDE, (outside / PAGE) as u64);
    }
    let up = pages_joined(refreshed.into_iter().chain(fill).chain(written.iter().copied()).collect());
    // What earlier plans in the air may have written on the card.
    let flying: Vec<(usize, usize)> = {
        let flying = FLYING.lock().unwrap_or_else(|e| e.into_inner());
        let kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        pages_joined(flying.iter().flat_map(|(_, r)| r.iter().copied()).chain(kept.iter().map(|(&a, &b)| (a, b))).collect())
    };
    let mut guard = image.work.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        match make_work(host) {
            Ok(work) => *guard = Some(work),
            Err(e) => {
                tracing::warn!(error = %e, "the card image's passes could not be made");
                return None;
            }
        }
    }
    let work = guard.as_mut()?;
    // What the landings gave back, in the order they landed.
    for given in std::mem::take(&mut *GIVEN.lock().unwrap_or_else(|e| e.into_inner())) {
        if let Some(number) = given.number {
            work.ring.give_back(number);
        }
        work.lists.extend(given.lists);
        work.results.extend(given.results);
    }
    let slots = image.slots.read().unwrap_or_else(|e| e.into_inner());
    add(stat::PRE_US, began.elapsed().as_micros() as u64);
    // The pages to look at, with the asking each was last written at
    // (`u64::MAX`: memory not write-watched, always compared), and the
    // asking that stands. The write watch is asked for every range first,
    // and the 4 KiB parts written once for all of them, outside the tiles'
    // lock (316 asked range by range and part by part inside it).
    let step = std::time::Instant::now();
    // The kernel asked about all of them at once, ranges close together in
    // one call, as a flush's refreshes are (`crate::watch::ask_ahead`): each
    // `writes` then answers from the journal. Asked one by one, 321's plans
    // spent about 89 ms a frame here, most of the plan.
    // (`VICTORY_CARD_IMAGE_ASK_AHEAD`, on with the image; `=0` asks range by
    // range, as 308-321 did; it can change while the title runs.)
    let ahead = up.len() > 1 && crate::toggled!("VICTORY_CARD_IMAGE_ASK_AHEAD");
    if ahead {
        crate::watch::ask_ahead(&up);
        add(stat::ASK_AHEAD_US, step.elapsed().as_micros() as u64);
    }
    let mut asked: Vec<(u64, usize, u64, u64, bool)> = Vec::new();
    // Walked page by page: memory new to the image, and memory freed since
    // it was last walked. Elsewhere every page has been sent (`sent` is not
    // 0), so only the watch pages written since can hold one to look at:
    // 322 walked every 4 KiB page of every range, some 70 ms a frame.
    let sparse = crate::toggled!("VICTORY_CARD_IMAGE_SPARSE");
    let unsent = std::mem::take(&mut *UNSENT.lock().unwrap_or_else(|e| e.into_inner()));
    let dense = pages_joined(new_pages.into_iter().chain(unsent.iter().copied()).collect());
    let mut walked = 0u64;
    let (mut skipped, mut dense_walked) = (0u64, 0u64);
    let mut to_check: Vec<(usize, u64)> = Vec::new();
    let since_on = crate::toggled!("VICTORY_CARD_IMAGE_SINCE");
    // The queue of written pages (`VICTORY_CARD_IMAGE_QUEUE=1`; off by
    // default, as 308-332 did: every page written since tracking began
    // listed, range by range; with `=1` it can change while the title runs,
    // `VICTORY_AB`). Every
    // note that makes a page newly written is kept in the journal's log
    // (`crate::watch::noted_log`); a plan asks the watch for its ranges as
    // before, so the kernel and the guards are asked and their finds noted,
    // but without a list (`crate::watch::writes_noting`), then takes the
    // log, and walks only the watch pages noted since the last plan, kept
    // in `PENDING` until a plan walks a range that holds them. A range is
    // walked so only once a plan has walked all of it since the queue was
    // turned on (`QUEUED`). 332's plans spent 26 ms of 39.5 asking, most
    // of it on lists of every page ever written in the ranges.
    // (Opt-in, `VICTORY_CARD_IMAGE_QUEUE=1`: 338's check found pages taken
    // as unchanged that differed from title memory with no write noted
    // since their send, 0.01-0.08 a frame of about 130 looked at, where 336
    // without the queue found none. Not understood yet.)
    let queue_on = !since_on
        && std::env::var_os("VICTORY_CARD_IMAGE_QUEUE").is_some_and(|v| v == "1")
        && crate::toggled!("VICTORY_CARD_IMAGE_QUEUE");
    let epoch = {
        let was = QUEUE_WAS.swap(queue_on, Ordering::Relaxed);
        if queue_on && !was {
            PENDING.lock().unwrap_or_else(|e| e.into_inner()).clear();
            QUEUE_EPOCH.fetch_add(1, Ordering::Relaxed) + 1
        } else {
            QUEUE_EPOCH.load(Ordering::Relaxed)
        }
    };
    crate::watch::noted_log(queue_on);
    let seen_before: Vec<u64> = {
        let seen = RANGE_SEEN.lock().unwrap_or_else(|e| e.into_inner());
        up.iter().map(|r| if since_on { seen.get(r).copied().unwrap_or(0) } else { 0 }).collect()
    };
    let queued: Vec<bool> = {
        let q = QUEUED.lock().unwrap_or_else(|e| e.into_inner());
        up.iter().map(|r| queue_on && q.get(r).is_some_and(|&e| e == epoch)).collect()
    };
    // Every range asked first, then the log taken: what the askings noted
    // is in it.
    let mut answers: Vec<Option<(u64, Vec<(usize, u64)>)>> = Vec::with_capacity(up.len());
    // The queued ranges asked about together, one asking for each run of
    // them with no whole watch page between (`VICTORY_CARD_IMAGE_ASK_JOINED`,
    // on with the queue; `=0` asks range by range, as 333 did; it can change
    // while the title runs): 336 asked about some 1,700 ranges a plan, 13-14
    // ms. Joined so, an asking holds no watch page that none of its ranges
    // touches: nothing more is guarded or asked about than before.
    // (Ranges asked whole are joined the same way, `writes` asked once for
    // the run and its list split among them; ranges asked since a plan,
    // `VICTORY_CARD_IMAGE_SINCE`, are not.)
    // (Opt-in, `VICTORY_CARD_IMAGE_ASK_JOINED=1`: 341 asked 395 times a frame
    // with it, 550 without, and the answers took 4-5 ms either way.)
    let joined_on = std::env::var_os("VICTORY_CARD_IMAGE_ASK_JOINED").is_some_and(|v| v == "1") && crate::toggled!("VICTORY_CARD_IMAGE_ASK_JOINED");
    let mut group_of: Vec<usize> = vec![usize::MAX; up.len()];
    // (start, end, queued)
    let mut groups: Vec<(usize, usize, bool)> = Vec::new();
    if joined_on {
        for (r, &(from, to)) in up.iter().enumerate() {
            if !queued[r] && seen_before[r] != 0 {
                continue;
            }
            let last_group = groups.len().wrapping_sub(1);
            match groups.last_mut() {
                Some(g) if g.2 == queued[r] && group_of.get(r.wrapping_sub(1)) == Some(&last_group) && from / crate::watch::PAGE <= g.1.div_ceil(crate::watch::PAGE) => {
                    g.1 = g.1.max(to);
                }
                _ => groups.push((from, to, queued[r])),
            }
            group_of[r] = groups.len() - 1;
        }
    }
    let mut group_answers: Vec<Option<Option<u64>>> = vec![None; groups.len()];
    let mut group_lists: Vec<Option<Option<(u64, Vec<(usize, u64)>)>>> = vec![None; groups.len()];
    for (r, &(from, to)) in up.iter().enumerate() {
        let answering = std::time::Instant::now();
        let since = seen_before[r];
        // (Memory new or freed is walked whole whatever the watch says.)
        let answer = if queued[r] {
            add(stat::QUEUE_RANGES, 1);
            let now = match group_of[r] {
                usize::MAX => {
                    add(stat::ASKS, 1);
                    crate::watch::writes_noting(from, to, true)
                }
                g => *group_answers[g].get_or_insert_with(|| {
                    add(stat::ASKS, 1);
                    crate::watch::writes_noting(groups[g].0, groups[g].1, true)
                }),
            };
            now.map(|now| (now, Vec::new()))
        } else if since != 0 {
            add(stat::SINCE_HITS, 1);
            add(stat::ASKS, 1);
            crate::watch::writes_since(from, to, true, since)
        } else if group_of[r] != usize::MAX {
            add(stat::SINCE_MISSES, 1);
            let g = group_of[r];
            let answer = group_lists[g].get_or_insert_with(|| {
                add(stat::ASKS, 1);
                crate::watch::writes(groups[g].0, groups[g].1, true)
            });
            // This range's watch pages of the run's list.
            answer.as_ref().map(|(now, list)| {
                let (a, b) = (from / crate::watch::PAGE, to.div_ceil(crate::watch::PAGE));
                let (i, j) = (list.partition_point(|e| e.0 < a), list.partition_point(|e| e.0 < b));
                (*now, list[i..j].to_vec())
            })
        } else {
            add(stat::SINCE_MISSES, 1);
            add(stat::ASKS, 1);
            crate::watch::writes(from, to, true)
        };
        add(stat::WRITES_US, answering.elapsed().as_micros() as u64);
        answers.push(answer);
    }
    let draining = std::time::Instant::now();
    let pending_now: Vec<(usize, u64)> = if queue_on {
        let mut drained = Vec::new();
        crate::watch::drain_noted(&mut drained);
        let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        for (p, w) in drained {
            let at = pending.entry(p).or_insert(0);
            *at = (*at).max(w);
        }
        add(stat::PENDING, pending.len() as u64);
        // Those in a queued range, in page order (a watch page across two
        // ranges is in both).
        let mut out: Vec<(usize, u64)> = Vec::new();
        for (r, &(from, to)) in up.iter().enumerate() {
            if queued[r] {
                out.extend(pending.range(from / crate::watch::PAGE..to.div_ceil(crate::watch::PAGE)).map(|(&p, &w)| (p, w)));
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    } else {
        Vec::new()
    };
    add(stat::DRAIN_US, draining.elapsed().as_micros() as u64);
    let walking = std::time::Instant::now();
    let mut seen_now: Vec<((usize, usize), u64)> = Vec::new();
    let mut walked_ranges: Vec<(usize, usize)> = Vec::new();
    for (r, (&(from, to), answer)) in up.iter().zip(answers).enumerate() {
        let (now, writes): (u64, Vec<(usize, u64)>) = match answer {
            Some((now, _)) if queued[r] => {
                let (a, b) = (from / crate::watch::PAGE, to.div_ceil(crate::watch::PAGE));
                let i = pending_now.partition_point(|e| e.0 < a);
                let j = pending_now.partition_point(|e| e.0 < b);
                add(stat::QUEUE_PAGES, (j - i) as u64);
                (now, pending_now[i..j].to_vec())
            }
            Some((now, writes)) => (now, writes),
            None => (1, Vec::new()),
        };
        let queued_range = queued[r];
        let watched = answer_watched(&writes, now);
        // (The watch answers by its own page, `crate::watch::PAGE`, 64 KiB:
        // a 4 KiB page here is written as of its watch page's asking.)
        let w_of = |page: usize| writes.binary_search_by_key(&(page / crate::watch::PAGE), |e| e.0).map_or(0, |i| writes[i].1);
        let mut put = |page: usize, w: u64, asked: &mut Vec<(u64, usize, u64, u64, bool)>| {
            walked += 1;
            if let Some(offset) = image.offset_of(&slots, page as u64) {
                // (A page of the queue may have been noted after this
                // asking's number: its bytes are read after the note.)
                let as_of = if queued_range { now.max(w) } else { now };
                asked.push((offset, page, as_of, if watched { w } else { u64::MAX }, watched));
            }
        };
        if !watched || !sparse {
            let mut page = from;
            while page < to {
                put(page, w_of(page), &mut asked);
                page += PAGE;
            }
        } else {
            let mut i = dense.partition_point(|r| r.1 <= from);
            while let Some(&(a, b)) = dense.get(i) {
                if a >= to {
                    break;
                }
                let mut page = a.max(from);
                while page < b.min(to) {
                    put(page, w_of(page), &mut asked);
                    dense_walked += 1;
                    page += PAGE;
                }
                i += 1;
            }
            // (Held only here: no watch call is made under it.)
            let checked = CHECKED.lock().unwrap_or_else(|e| e.into_inner());
            for &(p, w) in &writes {
                let (whole_a, whole_b) = (p * crate::watch::PAGE, (p + 1) * crate::watch::PAGE);
                let (a, b) = (whole_a.max(from), whole_b.min(to));
                if a >= b {
                    continue;
                }
                if checked.get(&p).is_some_and(|&c| w <= c) {
                    skipped += 1;
                    continue;
                }
                let mut page = a;
                while page < b {
                    if !touches(&dense, page, page + PAGE) {
                        put(page, w, &mut asked);
                    }
                    page += PAGE;
                }
                // All of it walked here: checked as of this asking once the
                // plan is made.
                if (a, b) == (whole_a, whole_b) && !touches(&dense, whole_a, whole_b) {
                    to_check.push((p, if queued_range { now.max(w) } else { now }));
                }
            }
        }
        if !watched {
            add(stat::UNWATCHED, ((to - from) / PAGE) as u64);
        } else {
            seen_now.push(((from, to), now));
            walked_ranges.push((from, to));
        }
    }
    if queue_on {
        // Walked: the ranges are queued from now on, and the watch pages
        // wholly inside them leave the pending ones.
        let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        let mut q = QUEUED.lock().unwrap_or_else(|e| e.into_inner());
        for &(from, to) in &walked_ranges {
            q.insert((from, to), epoch);
            let (a, b) = (from.div_ceil(crate::watch::PAGE), to / crate::watch::PAGE);
            if a < b {
                let inside: Vec<usize> = pending.range(a..b).map(|(&p, _)| p).collect();
                for p in inside {
                    pending.remove(&p);
                }
            }
        }
    }
    if ahead {
        crate::watch::ask_ahead_done();
    }
    add(stat::WALK_US, walking.elapsed().as_micros() as u64);
    let picking_out = std::time::Instant::now();
    add(stat::WALKED, walked);
    add(stat::SKIPPED, skipped);
    add(stat::DENSE, dense_walked);
    // What this plan walked is not to be walked again; the rest stays.
    {
        let rest = if sparse { less_ranges(&pages_joined(unsent), &up) } else { Vec::new() };
        UNSENT.lock().unwrap_or_else(|e| e.into_inner()).extend(rest);
    }
    // Those mapped and written since their send, with the send's asking
    // (tiles are never unmapped: what is mapped here stays so).
    let mut candidates: Vec<(u64, usize, u64, u64, bool, u64)> = Vec::with_capacity(asked.len());
    // (`VICTORY_CARD_IMAGE_CHECK=1`, off by default: a few pages a plan of
    // those it takes as unchanged since their send are compared with title
    // memory; see `check_unchanged`.)
    let check = check_on();
    let mut unchanged: Vec<(u64, usize)> = Vec::new();
    {
        let tiles = image.tiles.lock().unwrap_or_else(|e| e.into_inner());
        for &(offset, page, now, w, watched) in &asked {
            if tiles.is_mapped(offset / TILE) {
                let sent = image.sent(offset).load(Ordering::Relaxed);
                if sent == 0 || w > sent {
                    candidates.push((offset, page, now, w, watched, sent));
                } else if check && watched && !touches(&flying, page, page + PAGE) {
                    unchanged.push((offset, page));
                }
            }
        }
    }
    add(stat::CANDIDATES_US, picking_out.elapsed().as_micros() as u64);
    if check {
        let checking = std::time::Instant::now();
        check_unchanged(image, &unchanged);
        add(stat::CHECK_US, checking.elapsed().as_micros() as u64);
    }
    drop(asked);
    // Of a watch page written since the send, only its 4 KiB parts written
    // since (`crate::watch::parts_written`, all of them where the journal
    // does not know): one asking for all.
    let wanted: Vec<(usize, u64)> = {
        let mut wanted: Vec<(usize, u64)> =
            candidates.iter().filter(|c| c.5 != 0 && c.4).map(|c| (c.1 / crate::watch::PAGE, c.5)).collect();
        wanted.sort_unstable();
        wanted.dedup();
        wanted
    };
    let picking = std::time::Instant::now();
    let parts = crate::watch::parts_written(&wanted);
    add(stat::PARTS_US, picking.elapsed().as_micros() as u64);
    let mut look: Vec<(u64, usize, u64, u64)> = Vec::with_capacity(candidates.len());
    for &(offset, page, now, w, watched, sent) in &candidates {
        let written = sent == 0 || !watched || {
            let key = (page / crate::watch::PAGE, sent);
            let part = (page % crate::watch::PAGE) / PAGE;
            wanted.binary_search(&key).map_or(true, |i| parts[i] & (1 << part) != 0)
        };
        if written {
            look.push((offset, page, now, w));
        }
    }
    drop(candidates);
    // (Before any page is compared: a watch page `freed` meanwhile is in
    // `UNSENT`, walked whole whatever this says.)
    if !to_check.is_empty() {
        let mut checked = CHECKED.lock().unwrap_or_else(|e| e.into_inner());
        for (p, now) in to_check {
            let c = checked.entry(p).or_insert(0);
            *c = (*c).max(now);
        }
    }
    // (The same: a range `freed` meanwhile is in `UNSENT` and walked whole.)
    if !seen_now.is_empty() {
        let mut seen = RANGE_SEEN.lock().unwrap_or_else(|e| e.into_inner());
        for (r, now) in seen_now {
            let s = seen.entry(r).or_insert(0);
            *s = (*s).max(now);
        }
    }
    add(stat::LOOKED, look.len() as u64);
    add(stat::ASK_US, step.elapsed().as_micros() as u64);
    let step = std::time::Instant::now();
    // Room for every page whole, in the ring or in memory of its own, and
    // for records after them.
    let whole_pages = (look.len() * PAGE) as u64;
    let bound = whole_pages + look.len() as u64 * RECORD_ROOM;
    let (mut sends, mut records): (Vec<Sending>, Vec<u8>) = (Vec::new(), Vec::new());
    let (mut own, mut in_ring) = (None, false);
    let (base, data_at): (u64, *mut u8) = if bound == 0 {
        (0, std::ptr::null_mut())
    } else if let Some(at) = work.ring.take(number, bound) {
        in_ring = true;
        // SAFETY: inside the ring's mapping.
        (work.ring.gpu + at, unsafe { work.ring.data.add(at as usize) })
    } else {
        let (buffer, data) = host.shared_buffer(bound.next_multiple_of(1 << 16))?;
        add(stat::OWN_MEMORY, 1);
        // SAFETY: a live buffer.
        let gpu = unsafe { buffer.GetGPUVirtualAddress() };
        own = Some(buffer);
        (gpu, data)
    };
    // The title's bytes of every page looked at, read straight into the
    // memory the sends go up from (write-back memory: compared there), in
    // runs of pages that follow each other, one kernel call each. What is
    // not there reads as zeros.
    add(stat::READ_US, step.elapsed().as_micros() as u64);
    let step = std::time::Instant::now();
    // Compared with the reference on several threads, in chunks of pages;
    // a send goes up from the page's own bytes where they lie.
    const CHUNK: usize = 32;
    let chunks = look.len().div_ceil(CHUNK);
    let outs: Vec<Mutex<Vec<Sending>>> = (0..chunks).map(|_| Mutex::new(Vec::new())).collect();
    let data = data_at as usize;
    let (look_ref, flying_ref) = (&look, &flying);
    // The title's page read through our own view of its physical memory
    // where there is one (`VICTORY_CARD_IMAGE_READ_BESIDE`, on with the
    // image; `=0` reads every page through the kernel, as 334-341 did; it can
    // change while the title runs): the kernel's read
    // (`crate::host::copy_mapped`) is a call a page, some 10,000 a frame in
    // 341, where comparing took 6-10 ms. Under the mapping lock, as the
    // landing writes through the same view: the title remaps nothing
    // meanwhile. Where the lock is busy or there is no view, the kernel
    // reads as before.
    // (Opt-in, `VICTORY_CARD_IMAGE_READ_BESIDE=1`: 342 read about half the
    // pages so, and comparing took 8-10 ms a frame with it, 6.5-10 without.)
    let read_beside = std::env::var_os("VICTORY_CARD_IMAGE_READ_BESIDE").is_some_and(|v| v == "1") && crate::toggled!("VICTORY_CARD_IMAGE_READ_BESIDE");
    // Pages that follow each other in title memory and in one tile of the
    // image (one lock) read in one call of the kernel's, under the tile's
    // lock held for all of them (`VICTORY_CARD_IMAGE_READ_RUNS`, on with the
    // image; `=0` reads page by page, as 334-343 did; it can change while
    // the title runs): 343's compare spent about 4 us a page on its threads,
    // 32-44 ms a frame, a kernel call and a lock each.
    let read_runs = !read_beside && crate::toggled!("VICTORY_CARD_IMAGE_READ_RUNS");
    // A page written since its send and under no flight is sent whole, not
    // compared with the reference (`VICTORY_CARD_IMAGE_SEND_WHOLE=1`, off by
    // default; it can change while the title runs, `VICTORY_AB`), as the
    // copies send what was written: 343-348 compared some 9-10k pages a frame
    // (about 40 MB of title memory and 40 MB of the reference read) to send
    // about 5 MB, 4.4-9 ms of the submitting thread and 27-44 ms on the
    // compare's threads. Whole, the reference is written, not read.
    let send_whole = std::env::var_os("VICTORY_CARD_IMAGE_SEND_WHOLE").is_some_and(|v| v == "1") && crate::toggled!("VICTORY_CARD_IMAGE_SEND_WHOLE");
    crate::land::each_under(chunks, &|c| {
        let (mut out, mut runs) = (Vec::new(), Vec::new());
        let (mut whole, mut compared, mut dwords, mut beside_reads, mut sent_whole) = (0u64, 0u64, 0u64, 0u64, 0u64);
        let chunk_began = std::time::Instant::now();
        let chunk_end = ((c + 1) * CHUNK).min(look_ref.len());
        // (The index after the run read, and its tile's lock.)
        let mut held: Option<(usize, std::sync::MutexGuard<'static, ()>)> = None;
        for (i, &(offset, page, now, w)) in look_ref.iter().enumerate().skip(c * CHUNK).take(CHUNK) {
            if read_runs && held.as_ref().is_none_or(|h| i >= h.0) {
                // (Let go first: the next run's lock may be the same.)
                drop(held.take());
                let mut j = i + 1;
                while j < chunk_end
                    && look_ref[j].1 == look_ref[j - 1].1 + PAGE
                    && look_ref[j].0 == look_ref[j - 1].0 + PAGE as u64
                    && look_ref[j].0 / TILE == offset / TILE
                {
                    j += 1;
                }
                let guard = lock_of(offset);
                crate::host::copy_mapped((data + i * PAGE) as *mut u8, page as *const u8, (j - i) * PAGE, false);
                add(stat::READ_RUNS, 1);
                held = Some((j, guard));
            }
            // The title's bytes read under the page's lock, on the threads
            // that compare: a landing (which takes the lock) never comes
            // between the read and the compare. Read before the lock (as
            // 321-333 did), a landing in between left the reference at the
            // card's bytes and the read at the title's old ones, which went
            // up as the title's change: the card and the reference stale.
            // (What is not there reads as zeros.)
            let _lock = (!read_runs).then(|| lock_of(offset));
            let reading = if read_beside { crate::watch::title_memory_reading_now() } else { None };
            match reading.as_ref().and_then(|_| crate::inplace::beside(page, PAGE)) {
                _ if read_runs => {}
                Some(view) => {
                    // SAFETY: our view of the page's physical memory, mapped
                    // while the mapping lock is held; page `i` of the memory
                    // handed out for this plan.
                    unsafe { std::ptr::copy_nonoverlapping(view as *const u8, (data + i * PAGE) as *mut u8, PAGE) };
                    beside_reads += 1;
                }
                None => crate::host::copy_mapped((data + i * PAGE) as *mut u8, page as *const u8, PAGE, false),
            }
            drop(reading);
            // SAFETY: page `i` of the memory handed out for this plan, just
            // read; nothing else writes it.
            let page_bytes = unsafe { std::slice::from_raw_parts((data + i * PAGE) as *const u8, PAGE) };
            let sent = image.sent(offset);
            // SAFETY: a committed page of the reference, under its lock.
            let was = unsafe { std::slice::from_raw_parts_mut(image.mirror(offset), PAGE) };
            runs.clear();
            if sent.load(Ordering::Relaxed) == 0 {
                whole += 1;
                runs.push((0, PAGE / 4));
            } else if send_whole && !touches(flying_ref, page, page + PAGE) {
                // Sent whole, not compared: no flight may have written the
                // card there, so the page's bytes over it are right whatever
                // changed.
                sent_whole += 1;
                runs.push((0, PAGE / 4));
            } else {
                compared += 1;
                // Gaps are sent with what they hold only where no flight may
                // have written the card: there the reference is the card's.
                let gap = if touches(flying_ref, page, page + PAGE) { 0 } else { 16 };
                changed_dwords_into(page_bytes, was, gap, &mut runs);
            }
            for &(first, n) in &runs {
                let (at, bytes) = (first * 4, n * 4);
                was[at..at + bytes].copy_from_slice(&page_bytes[at..at + bytes]);
                out.push(Sending {
                    to: offset + at as u64,
                    from: (i * PAGE + at) as u64,
                    bytes: bytes as u64,
                });
                dwords += n as u64;
            }
            // As of this asking (memory not watched: marked sent).
            sent.store(if w == u64::MAX { 1 } else { now.max(1) }, Ordering::Relaxed);
        }
        add(stat::WHOLE, whole);
        add(stat::COMPARED, compared);
        add(stat::READ_BESIDE, beside_reads);
        add(stat::SENT_WHOLE, sent_whole);
        add(stat::DWORDS, dwords);
        add(stat::COMPARE_CPU_US, chunk_began.elapsed().as_micros() as u64);
        add(stat::COMPARE_CHUNKS, 1);
        *outs[c].lock().unwrap_or_else(|e| e.into_inner()) = out;
    });
    for out in outs {
        sends.extend(out.into_inner().unwrap_or_else(|e| e.into_inner()));
    }
    let mut used = whole_pages;
    add(stat::COMPARE_US, step.elapsed().as_micros() as u64);
    let step = std::time::Instant::now();
    // The records, after the bytes, by slot of the image; sends that follow
    // each other in both joined, none over [`RECORD_MOST`].
    let mut joined: Vec<Sending> = Vec::with_capacity(sends.len());
    for s in sends {
        match joined.last_mut() {
            Some(last)
                if last.to + last.bytes == s.to
                    && last.from + last.bytes == s.from
                    && (last.to / SLOT) == (s.to / SLOT)
                    && last.bytes + s.bytes <= RECORD_MOST as u64 =>
            {
                last.bytes += s.bytes;
            }
            _ => joined.push(s),
        }
    }
    let mut by_slot: Vec<(u64, u32, u32)> = Vec::new();
    for s in &joined {
        let slot = s.to / SLOT;
        let i = (records.len() / 12) as u32;
        match by_slot.last_mut() {
            Some(last) if last.0 == slot => last.2 += 1,
            _ => by_slot.push((slot, i, 1)),
        }
        for v in [(s.to % SLOT) as u32, s.from as u32, s.bytes as u32] {
            records.extend_from_slice(&v.to_le_bytes());
        }
    }
    add(stat::RECORDS, joined.len() as u64);
    // The records go into memory after the bytes: the ring or memory of
    // their own.
    let records_gpu = if records.is_empty() {
        0
    } else {
        let at = used.next_multiple_of(16);
        let room = if in_ring { bound } else { bound.next_multiple_of(1 << 16) };
        if at + records.len() as u64 <= room {
            // SAFETY: inside the memory handed out for this plan.
            unsafe { std::ptr::copy_nonoverlapping(records.as_ptr(), data_at.add(at as usize), records.len()) };
            used = at + records.len() as u64;
            base + at
        } else {
            let (buffer, data) = host.shared_buffer((records.len() as u64).next_multiple_of(1 << 16))?;
            // SAFETY: a fresh mapping of that many bytes.
            unsafe { std::ptr::copy_nonoverlapping(records.as_ptr(), data, records.len()) };
            // SAFETY: a live buffer.
            let gpu = unsafe { buffer.GetGPUVirtualAddress() };
            // (Kept with the plan: the sends' memory of its own if there is
            // none.)
            if own.is_none() {
                own = Some(buffer);
            } else {
                crate::host::retire(buffer);
            }
            gpu
        }
    };
    if in_ring {
        work.ring.shrink(number, used);
    }
    // The declared pages: one snapshot run each, cut at the image's slots.
    let mut declared: Vec<(u64, u64)> = Vec::new();
    for &(from, to) in &written {
        let mut at = from;
        while at < to {
            let end = to.min((at / SLOT as usize + 1) * SLOT as usize);
            if let Some(offset) = image.offset_of(&slots, at as u64) {
                declared.push((offset, (end - at) as u64));
            }
            at = end;
        }
    }
    drop(slots);
    let declared_bytes: u64 = declared.iter().map(|d| d.1).sum();
    add(stat::DECLARED, declared_bytes / PAGE as u64);
    // The snapshot buffer, grown if need be (the old one is held by the
    // plans that used it).
    let before = if declared_bytes == 0 {
        None
    } else {
        if work.before.as_ref().is_none_or(|b| b.1 < declared_bytes) {
            let bytes = declared_bytes.next_power_of_two().max(64 << 20);
            let Some(buffer) = host.uav_buffer(bytes) else {
                tracing::warn!(bytes, "no snapshot for the card image's compare");
                return None;
            };
            crate::host::name(&buffer, || "the card image's snapshot of declared ranges".into());
            work.before = Some((buffer, bytes));
        }
        work.before.as_ref().map(|b| b.0.clone())
    };
    // The results: room for four times the most entries a plan has landed,
    // at least 16,384 (69 MB), at most every declared page. Sized for every
    // declared page (308-333), each plan in the air held 256-512 MB twice,
    // 1.7-2.1 GB in all, and 332's card evicted textures. A plan that finds
    // more is counted and warned of: what does not fit is not landed.
    let most = ((declared_bytes / PAGE as u64) as usize).min((PEAK_ENTRIES.load(Ordering::Relaxed) as usize * 4).max(16_384));
    let results = if most == 0 {
        None
    } else {
        let need = (16 + most * ENTRY) as u64;
        let found = work.results.iter().enumerate().filter(|(_, r)| r.bytes >= need).min_by_key(|(_, r)| r.bytes).map(|(i, _)| i);
        let r = match found {
            Some(i) => work.results.swap_remove(i),
            None => {
                let bytes = need.next_multiple_of(16 << 20);
                let (buffer, data) = host.shared_buffer(bytes)?;
                crate::host::name(&buffer, || "the card image's results".into());
                add(stat::RESULTS, bytes);
                Results { buffer, data, bytes, card: None }
            }
        };
        // SAFETY: the mapping's first dword, which no pass in the air uses
        // (the buffer was given back by a landing, or is new).
        unsafe { r.data.cast::<u32>().write_volatile(0) };
        Some(r)
    };
    // The compare writes its results in the card's own memory, and they
    // come back in one copy per piece that holds entries, the pieces with
    // none left out by predication: the compare's stores into the PC's
    // memory waited for the bus (326: the card 2.6-24 ms a frame, at about
    // 0.2 GB/s for stores, `[importprobe-1129]`).
    // (`VICTORY_CARD_IMAGE_RESULTS_ON_CARD`, on with the image; `=0` writes
    // them in the PC's memory, as 308-330 did; it can change while the
    // title runs.)
    let mut results = results;
    let on_card = work.pieces.is_some() && crate::toggled!("VICTORY_CARD_IMAGE_RESULTS_ON_CARD") && {
        match results.as_mut() {
            Some(r) if r.card.is_none() => {
                let made = host.uav_buffer(r.bytes).zip(host.uav_buffer(1 << 16));
                if let Some((card, copied)) = &made {
                    crate::host::name(card, || "the card image's results on the card".into());
                    crate::host::name(copied, || "the card image's results: pieces copied back".into());
                    add(stat::RESULTS, r.bytes);
                }
                r.card = made;
                r.card.is_some()
            }
            Some(_) => true,
            None => false,
        }
    };
    add(stat::BUFFERS_US, step.elapsed().as_micros() as u64);
    let step = std::time::Instant::now();
    // Our list ahead of the lists.
    let prelude = if joined.is_empty() && declared.is_empty() {
        None
    } else {
        let pair = list(host, work)?;
        let l = &pair.1;
        // SAFETY: an open list; live buffers; the sends lie in the image's
        // mapped tiles and in the memory just written; the snapshot holds
        // every declared run.
        unsafe {
            // (Behind the last submission's compare, which reads the image
            // and the snapshot this list writes.)
            wait_for_all(host, l);
            if !joined.is_empty() {
                l.SetComputeRootSignature(&work.scatter.0);
                l.SetPipelineState(&work.scatter.1);
                l.SetComputeRootShaderResourceView(1, base);
                l.SetComputeRootShaderResourceView(2, records_gpu);
                for &(slot, first, n) in &by_slot {
                    l.SetComputeRootUnorderedAccessView(3, image.gpu + slot * SLOT);
                    let mut done = 0;
                    while done < n {
                        let k = (n - done).min(D3D12_CS_DISPATCH_MAX_THREAD_GROUPS_PER_DIMENSION);
                        l.SetComputeRoot32BitConstant(0, first + done, 0);
                        l.Dispatch(k, 1, 1);
                        done += k;
                    }
                }
                wait_for_all(host, l);
            }
            if let Some(before) = &before {
                let mut at = 0;
                for &(offset, bytes) in &declared {
                    l.CopyBufferRegion(before, at, &image.buffer, offset, bytes);
                    at += bytes;
                }
                wait_for_all(host, l);
            }
            if let Err(e) = l.Close() {
                tracing::warn!(error = %e, "the card image's list could not be closed");
                return None;
            }
        }
        Some(pair)
    };
    // The compare behind them.
    let check = match (&before, &results) {
        (Some(before), Some(r)) => {
            let pair = list(host, work)?;
            let l = &pair.1;
            // SAFETY: as above; the results hold `most` entries.
            let card = if on_card { r.card.as_ref() } else { None };
            unsafe {
                wait_for_all(host, l);
                if let Some((card, _)) = card {
                    // Its count zeroed on the card (the buffer is in the
                    // common state: new, or decayed after its last list).
                    let Ok(l2) = l.cast::<ID3D12GraphicsCommandList2>() else {
                        return None;
                    };
                    l.ResourceBarrier(&[crate::host::transition(card, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST)]);
                    l2.WriteBufferImmediate(1, &D3D12_WRITEBUFFERIMMEDIATE_PARAMETER { Dest: card.GetGPUVirtualAddress(), Value: 0 }, None);
                    l.ResourceBarrier(&[crate::host::transition(card, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
                }
                l.SetComputeRootSignature(&work.compare.0);
                l.SetPipelineState(&work.compare.1);
                l.SetComputeRootUnorderedAccessView(3, card.map_or_else(|| r.buffer.GetGPUVirtualAddress(), |c| c.0.GetGPUVirtualAddress()));
                let before_gpu = before.GetGPUVirtualAddress();
                let mut at = 0;
                for &(offset, bytes) in &declared {
                    let pages = (bytes / PAGE as u64) as u32;
                    let mut done = 0;
                    while done < pages {
                        let k = (pages - done).min(D3D12_CS_DISPATCH_MAX_THREAD_GROUPS_PER_DIMENSION);
                        let o = offset + u64::from(done) * PAGE as u64;
                        l.SetComputeRootShaderResourceView(1, image.gpu + o);
                        l.SetComputeRootShaderResourceView(2, before_gpu + at + u64::from(done) * PAGE as u64);
                        let constants = [k, (o / PAGE as u64) as u32, most as u32];
                        l.SetComputeRoot32BitConstants(0, 3, constants.as_ptr().cast(), 0);
                        l.Dispatch(k, 1, 1);
                        done += k;
                    }
                    at += bytes;
                }
                if let (Some((card, copied)), Some(pieces)) = (card, work.pieces.as_ref()) {
                    // Which pieces hold entries, then each copied back
                    // under its predicate; the header always.
                    let count = most.min(PIECES_MOST);
                    let per = most.div_ceil(count);
                    let count = most.div_ceil(per);
                    wait_for_all(host, l);
                    l.SetComputeRootSignature(&pieces.0);
                    l.SetPipelineState(&pieces.1);
                    let constants = [count as u32, per as u32, most as u32];
                    l.SetComputeRoot32BitConstants(0, 3, constants.as_ptr().cast(), 0);
                    l.SetComputeRootUnorderedAccessView(1, card.GetGPUVirtualAddress());
                    l.SetComputeRootUnorderedAccessView(2, copied.GetGPUVirtualAddress());
                    l.Dispatch(count.div_ceil(64) as u32, 1, 1);
                    l.ResourceBarrier(&[
                        crate::host::transition(card, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE),
                        crate::host::transition(copied, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_PREDICATION),
                    ]);
                    l.CopyBufferRegion(&r.buffer, 0, card, 0, 16);
                    for k in 0..count {
                        let first = k * per;
                        let n = per.min(most - first);
                        l.SetPredication(copied, (k * 8) as u64, D3D12_PREDICATION_OP_EQUAL_ZERO);
                        l.CopyBufferRegion(&r.buffer, (16 + first * ENTRY) as u64, card, (16 + first * ENTRY) as u64, (n * ENTRY) as u64);
                    }
                    l.SetPredication(None, 0, D3D12_PREDICATION_OP_EQUAL_ZERO);
                    l.ResourceBarrier(&[
                        crate::host::transition(card, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COMMON),
                        crate::host::transition(copied, D3D12_RESOURCE_STATE_PREDICATION, D3D12_RESOURCE_STATE_COMMON),
                    ]);
                    add(stat::ON_CARD, 1);
                    add(stat::CARD_COPIES, count as u64);
                }
                // (Its reads done before any list after it writes the image
                // or the snapshot.)
                wait_for_all(host, l);
                if let Err(e) = l.Close() {
                    tracing::warn!(error = %e, "the card image's compare could not be closed");
                    return None;
                }
            }
            Some(pair)
        }
        _ => None,
    };
    if !written.is_empty() {
        FLYING.lock().unwrap_or_else(|e| e.into_inner()).push((number, written));
    }
    add(stat::PLANS, 1);
    add(stat::LISTS_US, step.elapsed().as_micros() as u64);
    add(stat::UP_US, began.elapsed().as_micros() as u64);
    Some(Plan {
        number,
        prelude,
        check,
        results,
        most,
        own,
        _before: before,
        in_ring,
    })
}

/// `VICTORY_CARD_IMAGE_CHECK=1` (off by default): see [`check_unchanged`].
fn check_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_CARD_IMAGE_CHECK").is_some_and(|v| v == "1"))
}

/// Of the pages a plan takes as unchanged since their send (watched, sent,
/// no write noted since, no flight in the air over them), a few compared
/// with title memory: their reference should hold what title memory does,
/// as the watch was just asked about them. A page that differs is one the
/// card holds stale: a write not seen, or a landing that put into the
/// reference what it did not put into title memory. Counted; the first few
/// logged.
fn check_unchanged(image: &Image, pages: &[(u64, usize)]) {
    const SAMPLE: usize = 32;
    let step = pages.len().div_ceil(SAMPLE).max(1);
    let start = CHECK_TURN.fetch_add(1, Ordering::Relaxed) as usize % step;
    let mut title = vec![0u8; PAGE];
    for &(offset, page) in pages.iter().skip(start).step_by(step).take(SAMPLE) {
        let (differ, sent, first) = {
            let _lock = lock_of(offset);
            crate::host::copy_mapped(title.as_mut_ptr(), page as *const u8, PAGE, false);
            // SAFETY: a committed page of the reference, under its lock.
            let was = unsafe { std::slice::from_raw_parts(image.mirror(offset), PAGE) };
            let word = |b: &[u8], k: usize| u32::from_le_bytes([b[k * 4], b[k * 4 + 1], b[k * 4 + 2], b[k * 4 + 3]]);
            let differing: Vec<usize> = (0..PAGE / 4).filter(|&k| word(&title, k) != word(was, k)).collect();
            // (Up to four: dword index, title memory's, the reference's.)
            let first: Vec<(usize, u32, u32)> = differing.iter().take(4).map(|&k| (k, word(&title, k), word(was, k))).collect();
            (differing.len(), image.sent(offset).load(Ordering::Relaxed), first)
        };
        add(stat::CHECKED_PAGES, 1);
        if differ == 0 {
            continue;
        }
        // The title's threads run meanwhile: a write after the plan's
        // asking is noted only when asked. Asked again: a page written since
        // its send is not stale, the next plan sends it.
        let noted = crate::watch::writes(page, page + PAGE, true)
            .and_then(|(_, w)| w.iter().find(|e| e.0 == page / crate::watch::PAGE).map(|e| e.1))
            .unwrap_or(0);
        if noted > sent {
            add(stat::CHECK_MEANWHILE, 1);
            continue;
        }
        add(stat::CHECK_STALE, 1);
        add(stat::CHECK_DWORDS, differ as u64);
        if CHECK_LOGGED.fetch_add(1, Ordering::Relaxed) < 40 {
            let zeros = title.iter().all(|&b| b == 0);
            let beside = {
                let reading = crate::watch::title_memory_reading_now();
                reading.as_ref().and_then(|_| crate::inplace::beside(page, PAGE)).is_some()
            };
            // Other addresses the title shows the page at (a CPU write there
            // is noted there), the frame the page last landed in and now.
            let aliases: Vec<String> =
                crate::inplace::shown_elsewhere(page, page + PAGE).into_iter().flat_map(|(_, o)| o).map(|a| format!("{a:#x}")).collect();
            let landed = LANDED_IN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&offset).copied());
            tracing::warn!(
                page = format_args!("{page:#x}"),
                differ,
                sent,
                noted,
                zeros,
                beside,
                aliases = ?aliases,
                landed_in = ?landed,
                frame = crate::frame::current(),
                first = ?first,
                "the card image: a page taken as unchanged differs from title memory, no write noted since its send"
            );
        }
    }
}

static CHECK_TURN: AtomicU64 = AtomicU64::new(0);
/// For the check's warnings (`VICTORY_CARD_IMAGE_CHECK=1`): the frame each
/// image page last landed in, through which view (`into`, or `None`: title
/// memory through its own address).
static LANDED_IN: Mutex<Option<HashMap<u64, u64>>> = Mutex::new(None);
/// The most entries a plan's results have held (see `before`).
static PEAK_ENTRIES: AtomicU64 = AtomicU64::new(0);
static CHECK_LOGGED: AtomicU64 = AtomicU64::new(0);

/// Whether a write-watch answer came from memory that is watched (an
/// answer of `crate::watch::writes` with no number is one that was not).
fn answer_watched(_writes: &[(usize, u64)], now: u64) -> bool {
    now != 1 || !_writes.is_empty()
}

/// The card has run the plan's submission (the relay, in the order of the
/// submissions, before the title is told of it): what its shaders changed
/// goes into title memory and into the reference, dword by dword; its
/// memory and lists are given back.
pub(crate) fn land(plan: Plan) {
    let Some(image) = image() else {
        return;
    };
    let began = std::time::Instant::now();
    if let Some(r) = &plan.results {
        let _span = crate::timeline::span("the card image: landing");
        // SAFETY: the results the compare wrote, which has run.
        let count = unsafe { r.data.cast::<u32>().read_volatile() } as usize;
        PEAK_ENTRIES.fetch_max(count as u64, Ordering::Relaxed);
        if count > plan.most {
            add(stat::OVERFLOWS, 1);
            tracing::warn!(count, most = plan.most, "the card image's results overflowed: shader output lost");
        }
        let slots = image.slots.read().unwrap_or_else(|e| e.into_inner());
        // Landed through our own view of the title's pages, the 4 KiB pages
        // noted once for the whole landing (`crate::watch::landed_beside`)
        // and the image's pages so landed marked sent as of that note
        // (`VICTORY_CARD_IMAGE_LAND_BESIDE`, on with the image, `=0`: through
        // the title's addresses, every run of dwords noted on its own and
        // its whole 64 KiB, as 308-316 did). 316 landed 12,000-18,000 pages
        // a frame that way, and every one of them made its 64 KiB written:
        // the next plan compared all 16 pages of it again, its own landing.
        let beside_on = crate::toggled!("VICTORY_CARD_IMAGE_LAND_BESIDE");
        // A dword whose title memory already holds the card's value is not
        // put again: where the title's CPU and its shaders both rewrite a
        // buffer, most of what the shaders wrote equals what the CPU wrote
        // since the send, and the copies' path, which compares with title
        // memory as it is, put back about 3 MB a frame (325) where the image
        // landed 11-12 MB (326, 331), the census by view (331) all in
        // buffers. Putting a value that is there is no change, so leaving it
        // out is safe; read through our view, so only pages landed through
        // it (`VICTORY_CARD_IMAGE_LAND_SAME`, on with the image; `=0` puts
        // every changed dword, as 308-331 did; it can change while the title
        // runs). The reference takes the card's value either way.
        let same_on = beside_on && crate::toggled!("VICTORY_CARD_IMAGE_LAND_SAME");
        // The entries landed on the landing threads, in chunks
        // (`VICTORY_CARD_IMAGE_LAND_SPREAD`, on with the image; `=0` all on
        // the relay's thread, as 308-331 did, 28-41 ms a frame in 331; it
        // can change while the title runs). Each page under its own lock.
        let spread = crate::toggled!("VICTORY_CARD_IMAGE_LAND_SPREAD");
        let entries = count.min(plan.most);
        const LAND_CHUNK: usize = 64;
        let chunks = entries.div_ceil(LAND_CHUNK);
        // Per chunk: (pages put through our view, dwords put, dwords left out
        // as already there).
        type Landed = (Vec<(usize, u64, u64)>, u64, u64);
        let outs: Vec<Mutex<Landed>> = (0..chunks).map(|_| Mutex::new((Vec::new(), 0, 0))).collect();
        let (slots_ref, data) = (&slots, r.data as usize);
        let land_chunk = |c: usize| {
            let (mut beside, mut dwords, mut same) = (Vec::new(), 0u64, 0u64);
            for e in c * LAND_CHUNK..((c + 1) * LAND_CHUNK).min(entries) {
                // SAFETY: an entry the compare wrote, inside the mapping.
                let entry = unsafe { std::slice::from_raw_parts((data + 16 + e * ENTRY) as *const u8, ENTRY) };
                let page = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]);
                let offset = u64::from(page) * PAGE as u64;
                let Some(title) = image.title_of(slots_ref, offset) else {
                    continue;
                };
                let mask = &entry[16..144];
                let bytes = &entry[144..];
                let bit = |d: usize| mask[d / 8] & (1 << (d % 8)) != 0;
                let _lock = lock_of(offset);
                let mirror = image.mirror(offset);
                // (No mapping changes while the page is put through our view.)
                let reading = if beside_on { crate::watch::title_memory_reading_now() } else { None };
                let into = reading.as_ref().and_then(|_| crate::inplace::beside(title as usize, PAGE));
                let (mut put, mut page_dwords) = (false, 0u64);
                let mut d = 0;
                while d < PAGE / 4 {
                    if !bit(d) {
                        d += 1;
                        continue;
                    }
                    let mut n = 1;
                    while d + n < PAGE / 4 && bit(d + n) {
                        n += 1;
                    }
                    let (at, len) = (d * 4, n * 4);
                    match into {
                        Some(into) if same_on => {
                            // Runs of the dwords that differ from title memory.
                            let word = |k: usize| u32::from_le_bytes([bytes[k * 4], bytes[k * 4 + 1], bytes[k * 4 + 2], bytes[k * 4 + 3]]);
                            // SAFETY: our view of the page's physical memory, aligned.
                            let there = |k: usize| unsafe { ((into + k * 4) as *const u32).read_volatile() };
                            let mut k = d;
                            while k < d + n {
                                if word(k) == there(k) {
                                    same += 1;
                                    k += 1;
                                    continue;
                                }
                                let mut m = 1;
                                while k + m < d + n && word(k + m) != there(k + m) {
                                    m += 1;
                                }
                                // SAFETY: as above.
                                unsafe { std::ptr::copy_nonoverlapping(bytes[k * 4..].as_ptr(), (into + k * 4) as *mut u8, m * 4) };
                                put = true;
                                page_dwords += m as u64;
                                k += m;
                            }
                        }
                        Some(into) => {
                            // SAFETY: our view of the page's physical memory.
                            unsafe { std::ptr::copy_nonoverlapping(bytes[at..].as_ptr(), (into + at) as *mut u8, len) };
                            put = true;
                            page_dwords += n as u64;
                        }
                        None => {
                            crate::host::copy_mapped((title as usize + at) as *mut u8, bytes[at..].as_ptr(), len, true);
                            put = true;
                            page_dwords += n as u64;
                        }
                    }
                    // SAFETY: a committed page of the reference.
                    unsafe { std::ptr::copy_nonoverlapping(bytes[at..].as_ptr(), mirror.add(at), len) };
                    d += n;
                }
                drop(reading);
                dwords += page_dwords;
                #[cfg(feature = "diagnostics")]
                if page_dwords != 0 {
                    census_note(title as usize, page_dwords);
                }
                if put && into.is_some() {
                    beside.push((title as usize, offset, image.sent(offset).load(Ordering::Relaxed)));
                }
                if put && check_on() {
                    LANDED_IN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(offset, crate::frame::current());
                }
            }
            *outs[c].lock().unwrap_or_else(|e| e.into_inner()) = (beside, dwords, same);
        };
        if spread {
            crate::land::each(chunks, &land_chunk);
        } else {
            (0..chunks).for_each(land_chunk);
        }
        let mut beside: Vec<(usize, u64, u64)> = Vec::new();
        let (mut dwords, mut same) = (0u64, 0u64);
        for out in outs {
            let (b, d, s) = out.into_inner().unwrap_or_else(|e| e.into_inner());
            beside.extend(b);
            dwords += d;
            same += s;
        }
        add(stat::LANDED_SAME, same);
        drop(slots);
        if !beside.is_empty() {
            beside.sort_unstable_by_key(|b| b.0);
            let pages: Vec<usize> = beside.iter().map(|b| b.0 / PAGE).collect();
            let spans: Vec<(usize, usize)> = beside.iter().map(|b| (b.0, PAGE)).collect();
            // After the bytes are in, never before (see `landed_beside`).
            let (noted, blocks) = crate::watch::landed_beside(&pages, &spans);
            let before: HashMap<usize, u64> = blocks.into_iter().collect();
            let mut marked = 0;
            // Marked sent as of the landing's note only with
            // `VICTORY_CARD_IMAGE_LAND_MARK=1` (off by default). An asking
            // takes its number before it asks the kernel and notes what it
            // found after: a landing between the two notes with a higher
            // number, and its mark then stands above the CPU's write the
            // asking notes later, which no plan sends. 338 and 340's check
            // found one page (0xad23b0000, written by the CPU and the
            // shaders) stale so, `sent` equal to its last note every time.
            // Unmarked, the next plan compares the 4 KiB pages landed again
            // (the journal's parts name them).
            let mark = std::env::var_os("VICTORY_CARD_IMAGE_LAND_MARK").is_some_and(|v| v == "1");
            for &(title, offset, was) in &beside {
                // Only where nothing the title wrote to the 64 KiB around it
                // was noted after the page was last sent: then title memory
                // holds what the reference does, the landing in both.
                let last = before.get(&(title / crate::watch::PAGE)).copied().unwrap_or(u64::MAX);
                if mark && was > 1 && last <= was {
                    let _lock = lock_of(offset);
                    let sent = image.sent(offset);
                    if sent.load(Ordering::Relaxed) == was {
                        sent.store(noted, Ordering::Relaxed);
                        marked += 1;
                    }
                }
            }
            add(stat::LANDED_BESIDE, beside.len() as u64);
            add(stat::LANDED_MARKED, marked);
        }
        add(stat::LANDED, count.min(plan.most) as u64);
        add(stat::LANDED_DWORDS, dwords);
    }
    FLYING.lock().unwrap_or_else(|e| e.into_inner()).retain(|f| f.0 != plan.number);
    // Given back to the next plan, which takes them under the work's lock:
    // the landing does not wait for a plan that holds it (332's landings
    // waited there for the submitting thread).
    GIVEN.lock().unwrap_or_else(|e| e.into_inner()).push(Given {
        number: plan.in_ring.then_some(plan.number),
        lists: plan.prelude.into_iter().chain(plan.check).collect(),
        results: plan.results,
    });
    if let Some(own) = plan.own {
        crate::host::retire(own);
    }
    add(stat::LAND_US, began.elapsed().as_micros() as u64);
}

/// The landing census (diagnostics): which views land most. Views declared
/// as written, by title start: (length, window, ranges declared since the
/// last line); and dwords landed by view start (`usize::MAX`: in no view
/// declared) since the last line.
#[cfg(feature = "diagnostics")]
#[derive(Default)]
struct Census {
    views: std::collections::BTreeMap<usize, (usize, bool, u64)>,
    landed: HashMap<usize, u64>,
}

#[cfg(feature = "diagnostics")]
static CENSUS: Mutex<Option<Census>> = Mutex::new(None);

/// The views of a submission declared as written, with their ranges
/// declared (`crate::host`, diagnostics).
#[cfg(feature = "diagnostics")]
pub(crate) fn declared_views(views: Vec<((usize, usize, bool), usize)>) {
    let mut c = CENSUS.lock().unwrap_or_else(|e| e.into_inner());
    let c = c.get_or_insert_with(Census::default);
    for ((start, len, window), ranges) in views {
        let v = c.views.entry(start).or_insert((len, window, 0));
        (v.0, v.1) = (len, window);
        v.2 += ranges as u64;
    }
}

#[cfg(feature = "diagnostics")]
fn census_note(title: usize, dwords: u64) {
    let mut c = CENSUS.lock().unwrap_or_else(|e| e.into_inner());
    let c = c.get_or_insert_with(Census::default);
    let key = match c.views.range(..=title).next_back() {
        Some((&start, &(len, _, _))) if title < start + len => start,
        _ => usize::MAX,
    };
    *c.landed.entry(key).or_insert(0) += dwords;
}

/// The census's line (diagnostics): by kind, by size, and the views that
/// land most, per frame.
#[cfg(feature = "diagnostics")]
fn census_line(frames: f64) {
    let mut guard = CENSUS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(c) = guard.as_mut() else {
        return;
    };
    let landed = std::mem::take(&mut c.landed);
    let mb = |d: u64| d as f64 * 4.0 / 1048576.0 / frames.max(1.0);
    // Buffers, windows, in no view; buffers under 64 KiB, under 4 MiB, from
    // 4 MiB (on a 16 GB card the old path keeps title buffers of 4 MiB to
    // 2 GiB on the card, `crate::shadow::cards`).
    let mut by = [0u64; 6];
    let mut top: Vec<(usize, u64)> = landed.into_iter().collect();
    for &(start, d) in &top {
        match c.views.get(&start) {
            None => by[2] += d,
            Some(&(_, true, _)) => by[1] += d,
            Some(&(len, false, _)) => {
                by[0] += d;
                by[if len < 64 << 10 { 3 } else if len < 4 << 20 { 4 } else { 5 }] += d;
            }
        }
    }
    top.sort_unstable_by_key(|t| std::cmp::Reverse(t.1));
    let shown: Vec<String> = top
        .iter()
        .take(12)
        .map(|&(start, d)| match c.views.get(&start) {
            Some(&(len, window, ranges)) => format!(
                "{start:#x} {} {:.1} MiB ({:.0} ranges declared): {:.2} MB",
                if window { "window" } else { "buffer" },
                len as f64 / 1048576.0,
                ranges as f64 / frames.max(1.0),
                mb(d)
            ),
            None => format!("in no view: {:.2} MB", mb(d)),
        })
        .collect();
    let views = c.views.len();
    let (all_buffers, all_windows) = c.views.values().fold((0u64, 0u64), |(b, w), v| if v.1 { (b, w + 1) } else { (b + 1, w) });
    tracing::info!(
        "the card image's landing per frame by view: buffers {:.2} MB (under 64 KiB {:.2}, under 4 MiB {:.2}, 4 MiB and more {:.2}), \
         windows {:.2} MB, in no view {:.2} MB; {views} views declared since the start ({all_buffers} buffers, {all_windows} windows); the most: {}",
        mb(by[0]),
        mb(by[3]),
        mb(by[4]),
        mb(by[5]),
        mb(by[1]),
        mb(by[2]),
        shown.join("; ")
    );
    c.views.values_mut().for_each(|v| v.2 = 0);
}

/// The frame-rate line's words on the image (diagnostics).
#[cfg(feature = "diagnostics")]
pub(crate) fn line(frames: f64) {
    if !on() {
        return;
    }
    let take = |i: usize| STATS[i].swap(0, Ordering::Relaxed) as f64 / frames.max(1.0);
    let now = |i: usize| STATS[i].load(Ordering::Relaxed);
    let made = take(stat::MADE);
    let (calls, map_us) = (take(stat::MAP_CALLS), take(stat::MAP_US));
    let (looked, whole, compared) = (take(stat::LOOKED), take(stat::WHOLE), take(stat::COMPARED));
    let (dwords, records, plans) = (take(stat::DWORDS), take(stat::RECORDS), take(stat::PLANS));
    let declared = take(stat::DECLARED);
    let (landed, landed_dwords, land_us, up_us) = (take(stat::LANDED), take(stat::LANDED_DWORDS), take(stat::LAND_US), take(stat::UP_US));
    let (own, unwatched, refused) = (take(stat::OWN_MEMORY), take(stat::UNWATCHED), take(stat::REFUSED));
    let (beside, marked) = (take(stat::LANDED_BESIDE), take(stat::LANDED_MARKED));
    let (ask_us, read_us, compare_us) = (take(stat::ASK_US), take(stat::READ_US), take(stat::COMPARE_US));
    let walked = take(stat::WALKED);
    census_line(frames);
    let (since_hits, since_misses) = (take(stat::SINCE_HITS), take(stat::SINCE_MISSES));
    let (on_card, card_copies) = (take(stat::ON_CARD), take(stat::CARD_COPIES));
    let landed_same = take(stat::LANDED_SAME);
    let (queue_ranges, queue_pages, pending) = (take(stat::QUEUE_RANGES), take(stat::QUEUE_PAGES), take(stat::PENDING));
    let declared_outside = take(stat::DECLARED_OUTSIDE);
    let (checked_pages, check_stale, check_dwords) = (take(stat::CHECKED_PAGES), take(stat::CHECK_STALE), take(stat::CHECK_DWORDS));
    let overflows = take(stat::OVERFLOWS);
    let meanwhile = take(stat::CHECK_MEANWHILE);
    let asks = take(stat::ASKS);
    let (drain_us, walk_us, cand_us, check_us) = (take(stat::DRAIN_US), take(stat::WALK_US), take(stat::CANDIDATES_US), take(stat::CHECK_US));
    let read_beside = take(stat::READ_BESIDE);
    let (pre_us, cpu_us, chunks, buffers_us, lists_us) =
        (take(stat::PRE_US), take(stat::COMPARE_CPU_US), take(stat::COMPARE_CHUNKS), take(stat::BUFFERS_US), take(stat::LISTS_US));
    let read_runs = take(stat::READ_RUNS);
    let sent_whole = take(stat::SENT_WHOLE);
    tracing::info!(
        "the card image's plan per frame, ms: before the asking {:.2}; the compare's chunks {:.2} on its threads in {:.0} chunks, \
         {:.0} runs read (VICTORY_CARD_IMAGE_READ_RUNS), {:.0} pages sent whole uncompared (VICTORY_CARD_IMAGE_SEND_WHOLE);          records and buffers {:.2}; lists {:.2}",
        pre_us / 1e3,
        cpu_us / 1e3,
        chunks,
        read_runs,
        sent_whole,
        buffers_us / 1e3,
        lists_us / 1e3
    );
    tracing::info!(
        "the card image's asking per frame, ms: the log taken {:.2}, the walk {:.2}, the unsent picked out {:.2}, the check {:.2}; \
         {:.0} pages compared read through our view (VICTORY_CARD_IMAGE_READ_BESIDE)",
        drain_us / 1e3,
        walk_us / 1e3,
        cand_us / 1e3,
        check_us / 1e3,
        read_beside
    );
    tracing::info!(
        "the card image's queue and check, per frame: {queue_ranges:.0} ranges asked through the queue in {asks:.0} askings of the watch in all (VICTORY_CARD_IMAGE_ASK_JOINED), {queue_pages:.0} watch pages walked from it, \
         {:.0} pending at a plan (VICTORY_CARD_IMAGE_QUEUE); {:.1} MB declared that no refresh or fill covers; \
         {checked_pages:.1} pages taken as unchanged compared with title memory, {check_stale:.2} differed with no write noted since their send ({check_dwords:.1} dwords), {meanwhile:.2} more written meanwhile (VICTORY_CARD_IMAGE_CHECK); \
         {overflows:.2} results overflowed, the most entries a plan held {} (room for four times that)",
        pending / plans.max(1.0),
        declared_outside * PAGE as f64 / 1048576.0,
        PEAK_ENTRIES.load(Ordering::Relaxed),
    );
    let (skipped, dense) = (take(stat::SKIPPED), take(stat::DENSE));
    let (ahead_us, writes_us, parts_us) = (take(stat::ASK_AHEAD_US), take(stat::WRITES_US), take(stat::PARTS_US));
    tracing::info!(
        "the card image (VICTORY_CARD_IMAGE=1), per frame: {made:.1} views made ({} alive, {} MB of tiles mapped, {} MB of results kept); \
         {calls:.1} tile mappings in {map_us:.0} us; {plans:.1} plans, up {:.2} ms (asking {:.2}: ahead {:.2}, answers {:.2}, parts {:.2}; reading {:.2}, comparing {:.2}): {walked:.0} pages walked ({dense:.0} as new or freed; {skipped:.0} watch pages left out as checked; VICTORY_CARD_IMAGE_SPARSE; {since_hits:.0} ranges asked since their last plan, {since_misses:.0} whole, VICTORY_CARD_IMAGE_SINCE), {looked:.0} pages looked at, {whole:.0} sent whole, \
         {compared:.0} compared, {:.2} MB sent in {records:.0} records, {own:.2} sends from memory of their own, {unwatched:.0} pages not watched; \
         {:.1} MB declared; {landed:.0} pages landed ({:.2} MB changed) in {:.2} ms; {refused:.2} views refused (no run of slots); buffers over runs of slots {};          {beside:.0} pages landed through our view, {marked:.0} of them marked sent (VICTORY_CARD_IMAGE_LAND_BESIDE), {:.2} MB of changed dwords left out as already there (VICTORY_CARD_IMAGE_LAND_SAME); \
         {on_card:.1} compares with their results on the card, {card_copies:.0} pieces recorded to copy back, those with entries copied (VICTORY_CARD_IMAGE_RESULTS_ON_CARD)",
        now(stat::ALIVE),
        now(stat::MAPPED) >> 20,
        now(stat::RESULTS) >> 20,
        up_us / 1e3,
        ask_us / 1e3,
        ahead_us / 1e3,
        writes_us / 1e3,
        parts_us / 1e3,
        read_us / 1e3,
        compare_us / 1e3,
        dwords * 4.0 / 1048576.0,
        declared * PAGE as f64 / 1048576.0,
        landed_dwords * 4.0 / 1048576.0,
        land_us / 1e3,
        now(stat::ALIASES),
        landed_same * 4.0 / 1048576.0,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The image end to end on the host's own device, outside the game
    /// (run with `VICTORY_TEST_ADAPTER=NVIDIA VICTORY_CARD_IMAGE=1
    /// VICTORY_RELAY=2 VICTORY_D3D12_ADAPTER=NVIDIA`; skipped otherwise):
    /// a view of write-watched title memory; a first submission sends its
    /// pages whole and the card reads the title's bytes there; a "shader"
    /// (a copy on the card) writes a declared range, and the landing puts
    /// exactly that into title memory; the title then changes a few dwords,
    /// and the next submission sends only those, and the card holds them;
    /// the title's own write under a declared range is not undone.
    #[test]
    fn the_image_runs_end_to_end_on_the_card() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree};
        if std::env::var_os("VICTORY_TEST_ADAPTER").is_none() || !on() {
            return;
        }
        let host = crate::host::host().expect("the host's device");
        const LEN: usize = 256 << 10;
        const MEM_WRITE_WATCH: u32 = 0x20_0000;
        // SAFETY (the whole test): title memory of the test's own, and D3D12
        // objects of ours; the card is waited for before each look.
        unsafe {
            let title = VirtualAlloc(std::ptr::null(), LEN, MEM_RESERVE | MEM_COMMIT | MEM_WRITE_WATCH, PAGE_READWRITE) as usize;
            assert_ne!(title, 0);
            let bytes = |at: usize, n: usize| std::slice::from_raw_parts((title + at) as *const u8, n).to_vec();
            for i in 0..LEN / 4 {
                ((title + i * 4) as *mut u32).write((i as u32).wrapping_mul(2654435761));
            }
            let view = view(title as u64, LEN as u64).expect("a view of the image");
            let fence: ID3D12Fence = host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            let mut value = 0u64;
            let back = host.shared_buffer(LEN as u64);
            let run = |lists: Vec<Option<ID3D12CommandList>>, value: &mut u64| {
                let lists: Vec<Option<ID3D12CommandList>> = lists.into_iter().filter(Option::is_some).collect();
                host.queue().ExecuteCommandLists(&lists);
                *value += 1;
                host.queue().Signal(&fence, *value).unwrap();
                fence.SetEventOnCompletion(*value, windows::Win32::Foundation::HANDLE::default()).unwrap();
            };
            let record = |f: &dyn Fn(&ID3D12GraphicsCommandList)| -> ID3D12CommandList {
                let allocator: ID3D12CommandAllocator = host.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
                let list: ID3D12GraphicsCommandList =
                    host.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
                f(&list);
                list.Close().unwrap();
                std::mem::forget(allocator);
                list.cast().unwrap()
            };
            let card = |value: &mut u64| -> Vec<u8> {
                let (back, data) = back.as_ref().expect("read-back memory");
                let l = record(&|l| {
                    wait_for_all(host, l);
                    l.CopyBufferRegion(back, 0, &view.buffer, view.offset, LEN as u64);
                });
                run(vec![Some(l)], value);
                std::slice::from_raw_parts(*data, LEN).to_vec()
            };

            // 1. Sent whole; the card holds the title's bytes.
            refreshed(title, LEN);
            let plan = before(1, Vec::new()).expect("a plan");
            run(vec![plan.ahead(), plan.behind()], &mut value);
            land(plan);
            assert!(card(&mut value) == bytes(0, LEN), "the first send: the card holds the title's bytes");

            // 2. A "shader" writes a declared range (a copy on the card from
            //    upload memory); the title writes one dword in it meanwhile,
            //    which the card does not change.
            const W: usize = 64 << 10;
            let (upload, up) = host.shared_buffer(4096).unwrap();
            for i in 0..1024 {
                (up as *mut u32).add(i).write(0xC0DE_0000 | i as u32);
            }
            refreshed(title, LEN);
            let plan = before(2, vec![(title + W, title + W + 4096)]).expect("a plan");
            let shader = record(&|l| {
                wait_for_all(host, l);
                // Dwords 0..512 of the page change; 512.. stay.
                l.CopyBufferRegion(&view.buffer, view.offset + W as u64, &upload, 0, 2048);
                wait_for_all(host, l);
            });
            let title_dword = (title + W + 3000) as *mut u32;
            run(vec![plan.ahead(), Some(shader), plan.behind()], &mut value);
            title_dword.write(0x7777_7777);
            land(plan);
            let page = bytes(W, 4096);
            for i in 0..1024 {
                let got = u32::from_le_bytes(page[i * 4..i * 4 + 4].try_into().unwrap());
                if i < 512 {
                    assert_eq!(got, 0xC0DE_0000 | i as u32, "dword {i}: landed from the card");
                } else if i == 750 {
                    assert_eq!(got, 0x7777_7777, "the title's own write is not undone");
                } else {
                    assert_eq!(got, ((W / 4 + i) as u32).wrapping_mul(2654435761), "dword {i}: untouched");
                }
            }

            // 3. The title changes a few dwords: only those go up.
            for k in [5usize, 6, 7, 40_000] {
                ((title + k * 4) as *mut u32).write(0xABCD_0000 | k as u32);
            }
            let dwords_before = STATS[stat::DWORDS].load(Ordering::Relaxed);
            refreshed(title, LEN);
            let plan = before(3, Vec::new()).expect("a plan");
            run(vec![plan.ahead(), plan.behind()], &mut value);
            land(plan);
            let sent = STATS[stat::DWORDS].load(Ordering::Relaxed) - dwords_before;
            let (got, want) = (card(&mut value), bytes(0, LEN));
            let differ: Vec<usize> = (0..LEN / 4).filter(|&i| got[i * 4..i * 4 + 4] != want[i * 4..i * 4 + 4]).collect();
            eprintln!("the image end to end: after the third send {} dwords differ, first {:?}", differ.len(), &differ[..differ.len().min(12)]);
            assert!(differ.is_empty(), "after the third send the card holds the title's bytes");
            eprintln!("the image end to end: the third submission sent {sent} dwords for 4 changed (plus the title's own write of step 2)");
            // (With `VICTORY_CARD_IMAGE_SEND_WHOLE=1` the pages written go up
            // whole: the card's bytes above are what is checked.)
            if std::env::var_os("VICTORY_CARD_IMAGE_SEND_WHOLE").is_none_or(|v| v != "1") {
                assert!(sent <= 64, "only what changed goes up: {sent} dwords");
            }
            VirtualFree(title as *mut _, 0, MEM_RELEASE);
        }
    }

    #[test]
    fn slots_are_given_in_runs_and_neighbours_join() {
        let mut s = Slots::default();
        assert_eq!(s.run(10, 10), Some(0));
        // The next title slot up joins it.
        assert_eq!(s.run(11, 11), Some(1));
        // A run over both and a new one.
        assert_eq!(s.run(10, 12), Some(0));
        assert_eq!(s.image_slot(12), Some(2));
        // Far away: elsewhere, with room after it.
        let far = s.run(1000, 1001).unwrap();
        assert!(far >= 3);
        assert_eq!(s.image_slot(1001), Some(far + 1));
        // The slot below a given one is taken by someone else: no run.
        let mut t = Slots::default();
        assert_eq!(t.run(5, 5), Some(0));
        assert_eq!(t.run(4, 5), None, "title slot 4 would need image slot -1");
        assert_eq!(t.run(4, 4), Some(1), "alone: the first free slot with a free one after it");
    }

    #[test]
    fn less_ranges_cuts_out_what_was_walked() {
        let r = [(0, 100), (200, 300), (400, 500)];
        assert_eq!(less_ranges(&r, &[]), r.to_vec());
        assert_eq!(less_ranges(&r, &[(50, 250)]), vec![(0, 50), (250, 300), (400, 500)]);
        assert_eq!(less_ranges(&r, &[(0, 500)]), Vec::<(usize, usize)>::new());
        assert_eq!(less_ranges(&r, &[(410, 420), (430, 440)]), vec![(0, 100), (200, 300), (400, 410), (420, 430), (440, 500)]);
    }

    #[test]
    fn changed_dwords_finds_runs_and_joins_small_gaps() {
        let was = vec![0u8; PAGE];
        let mut now = was.clone();
        now[8] = 1; // dword 2
        now[12] = 1; // dword 3
        now[40] = 1; // dword 10
        assert_eq!(changed_dwords(&now, &was, 0), vec![(2, 2), (10, 1)]);
        assert_eq!(changed_dwords(&now, &was, 16), vec![(2, 9)]);
        now[PAGE - 1] = 7;
        assert_eq!(changed_dwords(&now, &was, 0).last(), Some(&(1023, 1)));
        assert!(changed_dwords(&was, &was, 16).is_empty());
    }

    #[test]
    fn pages_are_joined() {
        let j = pages_joined(vec![(5000, 5001), (100, 200), (4096, 4097), (9000, 12288)]);
        assert_eq!(j, vec![(0, 4096), (4096, 12288)].into_iter().fold(Vec::new(), |mut v: Vec<(usize, usize)>, r| {
            match v.last_mut() {
                Some(l) if r.0 <= l.1 => l.1 = l.1.max(r.1),
                _ => v.push(r),
            }
            v
        }));
        assert!(touches(&j, 0, 1));
        assert!(!touches(&j, 12288, 20000));
    }

    #[test]
    fn the_ring_hands_out_in_order_and_takes_back() {
        // A ring without a buffer: only its arithmetic.
        let mut head = 0u64;
        let mut tail = 0u64;
        let mut held: VecDeque<(u64, u64, u64)> = VecDeque::new();
        let take = |plan: u64, n: u64, head: &mut u64, tail: &mut u64, held: &mut VecDeque<(u64, u64, u64)>| {
            let mut r = RingMath { head: *head, tail: *tail, held: std::mem::take(held) };
            let at = r.take(plan, n);
            (*head, *tail, *held) = (r.head, r.tail, r.held);
            at
        };
        assert_eq!(take(1, 1000, &mut head, &mut tail, &mut held), Some(0));
        assert_eq!(take(2, RING / 2, &mut head, &mut tail, &mut held), Some(1024));
        // No room at the end, and the start is held.
        assert_eq!(take(3, RING / 2, &mut head, &mut tail, &mut held), None);
        let mut r = RingMath { head, tail, held };
        r.give_back(1);
        r.give_back(2);
        assert!(r.held.is_empty());
        assert_eq!(r.take(4, 10), Some(0), "empty: from the start");
    }

    /// [`Ring`]'s arithmetic without its buffer.
    struct RingMath {
        head: u64,
        tail: u64,
        held: VecDeque<(u64, u64, u64)>,
    }

    impl RingMath {
        fn take(&mut self, plan: u64, n: u64) -> Option<u64> {
            let n = n.next_multiple_of(256);
            if n == 0 || n > RING / 2 {
                return None;
            }
            let at = if self.held.is_empty() {
                self.head = 0;
                self.tail = 0;
                0
            } else if self.head >= self.tail {
                if self.head + n <= RING {
                    self.head
                } else if n < self.tail {
                    0
                } else {
                    return None;
                }
            } else if self.head + n < self.tail {
                self.head
            } else {
                return None;
            };
            self.head = at + n;
            self.held.push_back((plan, at, at + n));
            Some(at)
        }

        fn give_back(&mut self, plan: u64) {
            self.held.retain(|h| h.0 != plan);
            self.tail = self.held.front().map_or(self.head, |h| h.1);
        }
    }
}
