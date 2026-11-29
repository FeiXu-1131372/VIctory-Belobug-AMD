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

/// Since the last line (or since the start, where said): views made, views
/// alive (start), bytes of tiles mapped (start), calls of
/// `UpdateTileMappings`, their microseconds, pages looked at, pages sent
/// whole, pages compared, dwords sent, scatter records, plans, pages of
/// declared ranges, pages landed, dwords landed, landing microseconds,
/// up microseconds, sends from memory of their own (no room in the ring),
/// pages of memory not write-watched compared, views refused (no slot run),
/// result bytes alive (start).
static STATS: [AtomicU64; 20] = [const { AtomicU64::new(0) }; 20];

mod stat {
    pub(super) const MADE: usize = 0;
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
    ring: Ring,
    /// The snapshot of declared ranges, on the card, and its bytes. One for
    /// all submissions: each one's compare runs before the next one's
    /// snapshot on the queue.
    before: Option<(ID3D12Resource, u64)>,
    /// Result buffers given back: buffer, mapping, bytes.
    results: Vec<Results>,
}

struct Results {
    buffer: ID3D12Resource,
    data: *mut u8,
    bytes: u64,
}

/// Upload memory the sends come from, handed out front to back, given back
/// in the order the plans land.
struct Ring {
    buffer: ID3D12Resource,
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
    })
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
    add(stat::MADE, 1);
    add(stat::ALIVE, 1);
    Some(View {
        buffer: image.buffer.clone(),
        gpu: image.gpu + offset,
        offset,
    })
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
    let (buffer, data) = host.shared_buffer(RING).ok_or_else(windows::core::Error::empty)?;
    crate::host::name(&buffer, || "the card image's sends".into());
    // SAFETY: a live buffer.
    let gpu = unsafe { buffer.GetGPUVirtualAddress() };
    Ok(Work {
        lists: Vec::new(),
        scatter,
        compare,
        ring: Ring {
            buffer,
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
    ranges.sort_unstable();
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
pub(crate) fn changed_dwords(now: &[u8], was: &[u8], gap: usize) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let words = now.len() / 4;
    let mut i = 0;
    while i < words {
        // Eight bytes at a time over what is the same.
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
    runs
}

/// A send: where in the image, where in the memory sent from, bytes.
struct Send {
    to: u64,
    from: u64,
    bytes: u64,
}

/// What a submission sends up and compares, its lists recorded:
/// `refreshed`, the title ranges of views its lists refresh; `written`,
/// those its shaders may write. Under the submission lock, in the order of
/// the submissions. `None` if it has nothing to do with the image.
pub(crate) fn before(number: u64, refreshed: Vec<(usize, usize)>, written: Vec<(usize, usize)>) -> Option<Plan> {
    if !on() {
        return None;
    }
    let image = image()?;
    let host = crate::host::host()?;
    let began = std::time::Instant::now();
    let fill = std::mem::take(&mut *FILL.lock().unwrap_or_else(|e| e.into_inner()));
    if refreshed.is_empty() && written.is_empty() && fill.is_empty() {
        return None;
    }
    let _span = crate::timeline::span("the card image: up");
    let written = pages_joined(written);
    // Declared pages go up as refreshed ones do: the shaders start from the
    // title's bytes, and a page never sent holds whatever the tile held.
    let up = pages_joined(refreshed.into_iter().chain(fill).chain(written.iter().copied()).collect());
    // What earlier plans in the air may have written on the card.
    let flying: Vec<(usize, usize)> = {
        let flying = FLYING.lock().unwrap_or_else(|e| e.into_inner());
        pages_joined(flying.iter().flat_map(|(_, r)| r.iter().copied()).collect())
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
    let slots = image.slots.read().unwrap_or_else(|e| e.into_inner());
    // The pages to look at, with the asking each was last written at
    // (`u64::MAX`: memory not write-watched, always compared), and the
    // asking that stands.
    let mut look: Vec<(u64, usize, u64, u64)> = Vec::new();
    {
        let tiles = image.tiles.lock().unwrap_or_else(|e| e.into_inner());
        for &(from, to) in &up {
            let answer = crate::watch::writes(from, to, true);
            let (now, writes): (u64, Vec<(usize, u64)>) = match answer {
                Some((now, writes)) => (now, writes),
                None => (1, Vec::new()),
            };
            let watched = answer_watched(&writes, now);
            let mut writes = writes.into_iter().peekable();
            let mut page = from;
            while page < to {
                let p = page / PAGE;
                let w = match writes.peek() {
                    Some(&(q, w)) if q == p => {
                        writes.next();
                        w
                    }
                    Some(&(q, _)) if q < p => {
                        writes.next();
                        continue;
                    }
                    _ => 0,
                };
                if let Some(offset) = image.offset_of(&slots, page as u64)
                    && tiles.is_mapped(offset / TILE)
                {
                    let sent = image.sent(offset).load(Ordering::Relaxed);
                    let w = if watched { w } else { u64::MAX };
                    if sent == 0 || w > sent {
                        look.push((offset, page, now, w));
                    }
                }
                page += PAGE;
            }
            if !watched {
                add(stat::UNWATCHED, ((to - from) / PAGE) as u64);
            }
        }
    }
    add(stat::LOOKED, look.len() as u64);
    // Room for every page whole, in the ring or in memory of its own.
    let bound = (look.len() * PAGE) as u64;
    let (mut sends, mut records): (Vec<Send>, Vec<u8>) = (Vec::new(), Vec::new());
    let (mut own, mut in_ring, mut used) = (None, false, 0u64);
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
    let mut page_bytes = [0u8; PAGE];
    for &(offset, page, now, w) in &look {
        // (What is not there reads as zeros.)
        crate::host::copy_mapped(page_bytes.as_mut_ptr(), page as *const u8, PAGE, false);
        let _lock = lock_of(offset);
        let sent = image.sent(offset);
        let mirror = image.mirror(offset);
        // SAFETY: a committed page of the reference.
        let was = unsafe { std::slice::from_raw_parts_mut(mirror, PAGE) };
        let runs: Vec<(usize, usize)> = if sent.load(Ordering::Relaxed) == 0 {
            add(stat::WHOLE, 1);
            vec![(0, PAGE / 4)]
        } else {
            add(stat::COMPARED, 1);
            // Gaps are sent with what they hold only where no flight may
            // have written the card: there the reference is the card's.
            let gap = if touches(&flying, page, page + PAGE) { 0 } else { 16 };
            changed_dwords(&page_bytes, was, gap)
        };
        for &(first, n) in &runs {
            let (at, bytes) = (first * 4, n * 4);
            // SAFETY: inside the memory handed out for this plan (every page
            // whole fits); the page's own bytes.
            unsafe { std::ptr::copy_nonoverlapping(page_bytes.as_ptr().add(at), data_at.add(used as usize), bytes) };
            was[at..at + bytes].copy_from_slice(&page_bytes[at..at + bytes]);
            sends.push(Send {
                to: offset + at as u64,
                from: used,
                bytes: bytes as u64,
            });
            used += bytes as u64;
            add(stat::DWORDS, n as u64);
        }
        // As of this asking (memory not watched: marked sent).
        sent.store(if w == u64::MAX { 1 } else { now.max(1) }, Ordering::Relaxed);
    }
    // The records, after the bytes, by slot of the image; sends that follow
    // each other in both joined, none over [`RECORD_MOST`].
    let mut joined: Vec<Send> = Vec::with_capacity(sends.len());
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
    // The results: room for every declared page.
    let most = (declared_bytes / PAGE as u64) as usize;
    let results = if most == 0 {
        None
    } else {
        let need = (16 + most * ENTRY) as u64;
        let found = work.results.iter().enumerate().filter(|(_, r)| r.bytes >= need).min_by_key(|(_, r)| r.bytes).map(|(i, _)| i);
        let r = match found {
            Some(i) => work.results.swap_remove(i),
            None => {
                let bytes = need.next_power_of_two().max(1 << 20);
                let (buffer, data) = host.shared_buffer(bytes)?;
                crate::host::name(&buffer, || "the card image's results".into());
                add(stat::RESULTS, bytes);
                Results { buffer, data, bytes }
            }
        };
        // SAFETY: the mapping's first dword, which no pass in the air uses
        // (the buffer was given back by a landing, or is new).
        unsafe { r.data.cast::<u32>().write_volatile(0) };
        Some(r)
    };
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
            unsafe {
                wait_for_all(host, l);
                l.SetComputeRootSignature(&work.compare.0);
                l.SetPipelineState(&work.compare.1);
                l.SetComputeRootUnorderedAccessView(3, r.buffer.GetGPUVirtualAddress());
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
        if count > plan.most {
            tracing::warn!(count, most = plan.most, "the card image's results overflowed: shader output lost");
        }
        let slots = image.slots.read().unwrap_or_else(|e| e.into_inner());
        let mut dwords = 0u64;
        for e in 0..count.min(plan.most) {
            // SAFETY: an entry the compare wrote, inside the mapping.
            let entry = unsafe { std::slice::from_raw_parts(r.data.add(16 + e * ENTRY), ENTRY) };
            let page = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]);
            let offset = u64::from(page) * PAGE as u64;
            let Some(title) = image.title_of(&slots, offset) else {
                continue;
            };
            let mask = &entry[16..144];
            let bytes = &entry[144..];
            let bit = |d: usize| mask[d / 8] & (1 << (d % 8)) != 0;
            let _lock = lock_of(offset);
            let mirror = image.mirror(offset);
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
                crate::host::copy_mapped((title as usize + at) as *mut u8, bytes[at..].as_ptr(), len, true);
                // SAFETY: a committed page of the reference.
                unsafe { std::ptr::copy_nonoverlapping(bytes[at..].as_ptr(), mirror.add(at), len) };
                dwords += n as u64;
                d += n;
            }
        }
        add(stat::LANDED, count.min(plan.most) as u64);
        add(stat::LANDED_DWORDS, dwords);
    }
    FLYING.lock().unwrap_or_else(|e| e.into_inner()).retain(|f| f.0 != plan.number);
    let mut guard = image.work.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(work) = guard.as_mut() {
        if plan.in_ring {
            work.ring.give_back(plan.number);
        }
        work.lists.extend(plan.prelude);
        work.lists.extend(plan.check);
        work.results.extend(plan.results);
    }
    drop(guard);
    if let Some(own) = plan.own {
        crate::host::retire(own);
    }
    add(stat::LAND_US, began.elapsed().as_micros() as u64);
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
    tracing::info!(
        "the card image (VICTORY_CARD_IMAGE=1), per frame: {made:.1} views made ({} alive, {} MB of tiles mapped, {} MB of results kept); \
         {calls:.1} tile mappings in {map_us:.0} us; {plans:.1} plans, up {:.2} ms: {looked:.0} pages looked at, {whole:.0} sent whole, \
         {compared:.0} compared, {:.2} MB sent in {records:.0} records, {own:.2} sends from memory of their own, {unwatched:.0} pages not watched; \
         {:.1} MB declared; {landed:.0} pages landed ({:.2} MB changed) in {:.2} ms; {refused:.2} views refused (no run of slots)",
        now(stat::ALIVE),
        now(stat::MAPPED) >> 20,
        now(stat::RESULTS) >> 20,
        up_us / 1e3,
        dwords * 4.0 / 1048576.0,
        declared * PAGE as f64 / 1048576.0,
        landed_dwords * 4.0 / 1048576.0,
        land_us / 1e3,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(t.run(4, 4), Some(2), "alone it is put where the next one up has room");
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
        let mut take = |plan: u64, n: u64, head: &mut u64, tail: &mut u64, held: &mut VecDeque<(u64, u64, u64)>| {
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
