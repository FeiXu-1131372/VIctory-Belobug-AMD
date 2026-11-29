//! The frame allocator's journal (`VICTORY_ALLOC_JOURNAL`, off by default;
//! read in [`mode`]): the title's frame allocator tells the layer each piece
//! of memory it hands out. `=2` checks that against what the guards see
//! written, and nothing else changes: the guards still do the work. `=1`
//! trusts it: the blocks inside the allocator's chunks lose their guards,
//! and an asking finds their written 4 KiB parts in the journal (below).
//!
//! What the title does (game_scarlett_master.exe; `victory-loader`'s
//! `alloc_sites` has the code): its frame allocator's memory is the placed
//! shader-visible view heap (renderer port #2's heap,
//! [`crate::port_descriptors`]). It hands out each draw's and dispatch's
//! descriptor tables, constants and list nodes there, from two bump routines
//! entered by three stubs; the stubs are patched to call [`noted`] with each
//! piece.
//!
//! Why: the guards make the heap's 64 KiB blocks read-only at each asking,
//! and the title's first write to each faults again: 145 faults a frame and
//! 13.9 ms of fault time there, 99.5 % of them by code that had just
//! allocated (run 89a's fault book). A journal of the pieces handed out
//! could stand for those faults (`=1`) if every write into the heap lands in
//! a piece handed out since its block's last asking.
//!
//! The check (`=2`) looks at that rule two ways:
//! - **The guards' first writes:** a write fault in the heap is classed by
//!   the 64 bytes it lands in: *on time* (a piece covering them was handed
//!   out since its block's last asking began; *by another thread* counted
//!   apart), *late* (handed out before that, in this frame or the two
//!   before), *missed* (no piece that recent). The instructions of late and
//!   missed ones are counted.
//! - **The bytes:** at each asking, each written block of the heap is
//!   compared with its bytes at the last asking that compared it, 64 bytes
//!   at a time, and each changed 64 bytes classed the same way. This sees
//!   every write, not only a block's first, but not who wrote. Blocks where
//!   shaders' writes landed lately are kept and not classed (not the
//!   title's writes).
//!
//! Limits: an asking's own few hundred microseconds blur the order of a
//! write and the asking; 64 bytes shared by two pieces count as handed out
//! with either. The heap is the first one port #2 adopted; with port #2 off
//! nothing is classed. The comparison costs the asking thread about a copy
//! and a compare of each written block (~145 a frame) [EST 1-3 ms a frame].
//!
//! The trusted journal (`=1`): the chunk-node hook tells each new chunk of
//! the main allocator (its first byte, and its node's end), and the heap's
//! blocks wholly inside one are the allocator's from then on
//! ([`owned_word`]). The guards leave such a block open once a write has
//! opened it (that block is reported whole at its next two askings), and an
//! asking reports the block's 4 KiB parts that a piece was handed out in, or
//! that our own descriptor calls wrote ([`wrote`]), since the block's last
//! [`keep`] askings began ([`journaled`]). The rest of the heap keeps its
//! guards: every block no chunk wholly holds (the title's lists that live
//! on, the chunks' edges). What a trusted block misses: a write into it by
//! code other than the allocator's callers and ours, or later than that
//! window. `=2` counts the late and missed writes in the allocator's blocks
//! apart, which is that loss.
//!
//! A piece handed out to be filled over a long time (a list that grows
//! through the frame) breaks that window. With `VICTORY_ALLOC_JOURNAL_LARGE_KB`
//! set ([`large`]), a piece of at least that size keeps its blocks guarded
//! in the frame it was handed out in and the next ([`owned_word`]); the
//! journal tells their noted parts all the same, so a block the guards took
//! back an asking late is not lost meanwhile.
//!
//! `VICTORY_AB` switches the trust on and off while the title runs, so that
//! one run measures both in the same scene: under `=1`, with
//! `VICTORY_ALLOC_TRUST` named there, the journal stands in for the guards
//! in that switch's phases only, and the guards keep the allocator's blocks
//! in the others; `VICTORY_ALLOC_KEEP_ONE` named there makes [`keep`] 1 in
//! its phases ([`trusted`], [`keep`]). The patches, the marks, the notes and
//! the askings' counts go on in the guards' phases, so those cost a little
//! more than the default does.
//!
//! AMD: off by default, and the patches are byte-checked against this build
//! of the title, so nothing changes there. Not run on AMD.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering::{Acquire, Relaxed, Release, SeqCst}};

/// The journal's mode (`VICTORY_ALLOC_JOURNAL`): 0 off, 1 trusted in place
/// of the guards on the allocator's blocks, 2 the check.
pub fn mode() -> u8 {
    static MODE: OnceLock<u8> = OnceLock::new();
    // Read once, here: the switch of the frame allocator's journal. `2` is
    // the check (the guards do the work, the journal is compared with them);
    // `1` the journal trusted in place of the guards on the blocks wholly
    // inside the allocator's chunks.
    *MODE.get_or_init(|| match std::env::var("VICTORY_ALLOC_JOURNAL").as_deref().map(str::trim) {
        Ok("2") => 2,
        Ok("1") => 1,
        _ => 0,
    })
}

/// Whether the journal is kept (`=1` or `=2`): the title's entries are to
/// be patched.
pub fn on() -> bool {
    mode() != 0
}

/// The least alignment the frame allocator hands its pieces out with
/// (`VICTORY_ALLOC_ALIGN`, in bytes: a power of two from 8 to 256; off by
/// default, 0), by its patched entries (`victory_loader::alloc_sites`).
///
/// Why: the allocator places the title's buffer views at ring positions in
/// its 174 MB heap, many on 4 or 8 bytes. A host raw view starts on 16
/// bytes (D3D12's raw view alignment), and a card without raw twins makes
/// structured views raw: each such view got a copy of its own bytes
/// (`shadow::exact`, some 350 new a frame in the world, each its own
/// refreshed copy). With pieces on 16 bytes, a view at a piece's start is
/// on an element of the heap's copy. Costs at most 12 bytes a piece (some
/// 22,000 pieces a frame) of the allocator's chunks.
///
/// [guess]: the title's callers take each piece where the routine put it
/// (the routine masks the piece's offset from its base with the alignment
/// it is given, so any power of two is the routine's own way); nothing was
/// found that lays two pieces out as one. Off until a run shows the
/// picture unchanged.
pub fn align() -> u32 {
    static ALIGN: OnceLock<u32> = OnceLock::new();
    // Read once, here.
    *ALIGN.get_or_init(|| {
        let align = std::env::var("VICTORY_ALLOC_ALIGN")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .filter(|a| a.is_power_of_two() && (8..=256).contains(a))
            .unwrap_or(0);
        if align != 0 {
            tracing::info!(align, "the frame allocator's pieces handed out on at least this many bytes (VICTORY_ALLOC_ALIGN)");
        }
        align
    })
}

/// With [`align`]: pieces handed out and their bytes, those not on the
/// alignment (0 if the patch works), since the last line; the bytes of the
/// frame under way, its number, and the most of a frame since the start
/// (the ring's high-water mark, to set against its size).
static ALIGNED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
static FRAME_BYTES: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

fn aligned(piece: usize, size: u32, entry: u32) {
    ALIGNED[0].fetch_add(1, Relaxed);
    ALIGNED[1].fetch_add(u64::from(size), Relaxed);
    // (The third entry hands out on 16 bytes of its own.)
    let wanted = if entry == 2 { 16 } else { align() as usize };
    if !piece.is_multiple_of(wanted) {
        ALIGNED[2].fetch_add(1, Relaxed);
    }
    let frame = crate::frame::current();
    if FRAME_BYTES[1].swap(frame, Relaxed) != frame {
        let last = FRAME_BYTES[0].swap(0, Relaxed);
        FRAME_BYTES[2].fetch_max(last, Relaxed);
    }
    FRAME_BYTES[0].fetch_add(u64::from(size), Relaxed);
}

/// The line of [`align`] alone: what was handed out, and the most of a
/// frame against the frame ring the title made (its chunk count and bytes
/// as the heap creator's caller stored them, image +0x75df158 and
/// +0x75df160, game_scarlett_master.exe 1.0.2.1; see `crate::rhi_port`).
fn aligned_line(frames: f64) {
    let [pieces, bytes, off] = ALIGNED.each_ref().map(|n| n.swap(0, Relaxed));
    let base = IMAGE[0].load(Relaxed);
    let ring = (base != 0 && IMAGE[1].load(Relaxed) > 0x75df168).then(|| {
        // SAFETY: two words of the title's image's data, mapped while it runs.
        unsafe { (std::ptr::read_volatile((base + 0x75df158) as *const u64), std::ptr::read_volatile((base + 0x75df160) as *const u64)) }
    });
    let (chunks, chunk) = ring.unwrap_or_default();
    tracing::info!(
        "frame allocator, pieces on {} bytes (VICTORY_ALLOC_ALIGN) per frame: {:.0} pieces, {:.2} MB, {:.1} not on it; the most in one frame {:.2} MB,          of a ring of {chunks} chunks of {} KiB ({:.1} MB)",
        align(),
        pieces as f64 / frames,
        bytes as f64 / frames / 1e6,
        off as f64 / frames,
        FRAME_BYTES[2].load(Relaxed) as f64 / 1e6,
        chunk >> 10,
        (chunks * chunk) as f64 / 1e6
    );
}

/// Whether the title's allocator entries are to be patched: for the
/// journal, or for [`align`].
pub fn patched() -> bool {
    on() || align() != 0
}

/// Whether the check runs (`=2`).
fn check() -> bool {
    mode() == 2
}

/// Whether the journal stands in for the guards on the allocator's blocks
/// (`=1`), now: in `VICTORY_ALLOC_TRUST`'s phases only, if `VICTORY_AB`
/// names it.
fn trusted() -> bool {
    mode() == 1 && switched(&TRUST, "VICTORY_ALLOC_TRUST") != Some(false)
}

/// The numbers of the journal's switches among `VICTORY_AB`'s, once looked
/// for: `VICTORY_ALLOC_TRUST` and `VICTORY_ALLOC_KEEP_ONE` (diagnostics; they
/// go by `VICTORY_AB` only, and have no variable of their own).
static TRUST: OnceLock<Option<u32>> = OnceLock::new();
static KEEP_ONE: OnceLock<Option<u32>> = OnceLock::new();

/// Whether `name`, a switch of `VICTORY_AB`'s (its number kept in `bit`),
/// is on now; `None` if `VICTORY_AB` does not name it (or this is not a
/// diagnostics build, which has no `VICTORY_AB`).
fn switched(bit: &OnceLock<Option<u32>>, name: &'static str) -> Option<bool> {
    #[cfg(all(windows, feature = "diagnostics"))]
    {
        bit.get_or_init(|| crate::ab::bit(name)).map(crate::ab::on)
    }
    #[cfg(not(all(windows, feature = "diagnostics")))]
    {
        let _ = (bit, name);
        None
    }
}

/// The frame before which the journal still tells the allocator's blocks
/// after `VICTORY_ALLOC_TRUST` went off ([`untrusting`]).
static DRAIN: AtomicU64 = AtomicU64::new(0);

/// `VICTORY_AB`: `VICTORY_ALLOC_TRUST` goes off at this present (called
/// before the switch changes). The guards take the allocator's open blocks
/// back at their next askings, whole; but an asking under way may have left
/// a block to the journal before the switch changed, and look for it in the
/// journal after. So the journal goes on telling its blocks for the next two
/// frames too (in the phase's first second, which the phase's figures leave
/// out), as well as the guards: more than either alone, nothing less.
pub fn untrusting() {
    DRAIN.store(crate::frame::current() + 3, SeqCst);
}

/// Whether an asking finds the allocator's written blocks in the journal
/// ([`journaled`]): trusted now, or just after it was ([`untrusting`]).
fn journal_runs() -> bool {
    trusted() || (mode() == 1 && crate::frame::current() < DRAIN.load(SeqCst))
}

/// Over how many of a trusted block's askings a piece handed out counts as
/// written (`VICTORY_ALLOC_JOURNAL_KEEP`, 1 to 4; 2 by default): with 2, a
/// write that lands a little after the asking its piece was handed out at
/// is found at the next, for about twice the parts reported. (`=2` counts
/// what each of 1, 2 and 4 would not tell.)
fn keep() -> u32 {
    // (`VICTORY_ALLOC_KEEP_ONE`, a switch of `VICTORY_AB`'s: 1 in its phases.)
    if switched(&KEEP_ONE, "VICTORY_ALLOC_KEEP_ONE") == Some(true) {
        return 1;
    }
    static KEEP: OnceLock<u32> = OnceLock::new();
    // Read once, here; anything else is 2.
    *KEEP.get_or_init(|| {
        std::env::var("VICTORY_ALLOC_JOURNAL_KEEP")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .filter(|keep| (1..=4).contains(keep))
            .unwrap_or(2)
    })
}

/// The settings of [`keep`] the check counts the losses of.
const KEEPS: [u32; 3] = [1, 2, 4];

/// The size from which a piece handed out keeps its blocks guarded under
/// `=1` for its frame and the next (`VICTORY_ALLOC_JOURNAL_LARGE_KB`, in
/// KiB; unset or 0: never, the default until measured).
fn large() -> usize {
    static LARGE: OnceLock<usize> = OnceLock::new();
    // Read once, here.
    *LARGE.get_or_init(|| {
        std::env::var("VICTORY_ALLOC_JOURNAL_LARGE_KB").ok().and_then(|v| v.trim().parse::<usize>().ok()).map_or(0, |kb| kb << 10)
    })
}

/// The size from which the line counts a piece as large, whatever
/// [`large`] is: 4 KiB.
const COUNTED_LARGE: usize = 4 << 10;

/// The bytes of a block (the guards' 64 KiB).
const BLOCK: usize = crate::watch::PAGE;

/// The bytes a mark of the maps stands for.
const PIECE: usize = 64;

/// The bytes of a part of a block, as the guards' answers have them (a bit
/// each in a `u16`), and the parts of a block.
const PART: usize = 4096;
const PARTS: usize = BLOCK / PART;
const _: () = assert!(PARTS == 16);

/// The patched entries, in `victory_loader::alloc_sites::SITES`' order, then
/// the chunk nodes (`alloc_sites::NODES`, told as entry `SITES.len()`).
const ENTRIES: usize = 4;
const NODE: u32 = (ENTRIES - 1) as u32;

/// The title's image (base, size) and how many entries were patched.
static IMAGE: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

/// Told by the launcher: `patched` of the allocator's entries and chunk-node
/// stores of the title's image at `base` (`size` bytes) call [`noted`].
pub fn hooked(base: usize, size: usize, patched: usize) {
    IMAGE[0].store(base, Relaxed);
    IMAGE[1].store(size, Relaxed);
    IMAGE[2].store(patched, Relaxed);
}

/// Where the patched entries call, for `alloc_sites::apply`.
pub fn noted_address() -> usize {
    noted as *const () as usize
}

/// What the title's marked writers read (`victory_loader::alloc_sites`'s
/// `LISTS`, `CELLS_LEN` bytes): the heap's first block's first byte, its
/// bytes (0: none, nothing is marked), the map of marks (a byte per 4 KiB
/// part from the first, set by those writers after they wrote; taken by the
/// askings).
#[repr(C)]
pub struct Cells {
    base: AtomicUsize,
    len: AtomicUsize,
    map: AtomicPtr<AtomicU64>,
}

const _: () = assert!(size_of::<Cells>() == 24);

static CELLS: Cells = Cells { base: AtomicUsize::new(0), len: AtomicUsize::new(0), map: AtomicPtr::new(std::ptr::null_mut()) };

/// Where the marked writers' cells are, for `alloc_sites::apply_marks`.
pub fn cells_address() -> usize {
    std::ptr::from_ref(&CELLS) as usize
}

/// The heap's maps: whole blocks from `base`, `blocks` of them.
struct Maps {
    base: usize,
    blocks: usize,
    /// Per 64 bytes: the asking count when a piece covering them was last
    /// handed out (the upper 32 bits) and the thread it went to; 0: never.
    pieces: Box<[AtomicU64]>,
    /// Per block: the count of the asking that last took it.
    asked: Box<[AtomicU32]>,
    /// Per block: whether `seen` holds its bytes; whether a comparison has it.
    have: Box<[AtomicBool]>,
    busy: Box<[AtomicBool]>,
    /// The address of the blocks' bytes as the last comparison left them
    /// (leaked, `blocks` blocks; the check's only, else 0).
    seen: usize,
    /// Per 4 KiB: the asking count when a piece in it was last handed out or
    /// our own calls last wrote it; 0: never. Per block: the highest of its.
    parts: Box<[AtomicU32]>,
    last: Box<[AtomicU32]>,
    /// Per block, two words each ([`ring`]): the counts of its last four
    /// journal askings (`=1`), and of its last four askings (the check's,
    /// [`asking`]); at how many of its next askings it is to be reported
    /// whole.
    took: Box<[AtomicU64]>,
    history: Box<[AtomicU64]>,
    whole: Box<[AtomicU8]>,
    /// The blocks wholly inside a chunk of the allocator's, a bit each, by
    /// words of 64 block numbers from `first_word * 64`.
    owned: Box<[AtomicU64]>,
    first_word: usize,
    /// Per block (`=1` with [`large`]): the last frame a large piece handed
    /// out in it keeps it guarded through; 0: none.
    held: Box<[AtomicU64]>,
    /// The map of marks ([`Cells`]): a byte per part, two words a block and
    /// a spare two (a record's last byte past the heap). Leaked: the marked
    /// writers may mark it for as long as the title runs.
    marked: &'static [AtomicU64],
    /// Port #2's heap the maps are of (start, length): another, and nothing
    /// is trusted.
    heap: (u64, u64),
}

static MAPS: OnceLock<Maps> = OnceLock::new();

/// The first block and the count of whole blocks that hold `[start, start + len)`.
fn geometry(start: usize, len: usize) -> (usize, usize) {
    (start - start % BLOCK, (start + len).div_ceil(BLOCK) - start / BLOCK)
}

/// The maps of the heap port #2 adopted, made the first time it is known.
fn maps() -> Option<&'static Maps> {
    if let Some(maps) = MAPS.get() {
        return Some(maps);
    }
    let (start, len) = crate::port_descriptors::heap()?;
    let m = MAPS.get_or_init(|| {
        let (base, blocks) = geometry(start as usize, len as usize);
        let bytes = blocks * BLOCK;
        let first_word = base / BLOCK / 64;
        let words = (base / BLOCK + blocks).div_ceil(64) - first_word;
        tracing::info!(
            start = format_args!("{base:#x}"),
            blocks,
            mode = mode(),
            "frame allocator journal: the view heap's pieces are noted from now on (VICTORY_ALLOC_JOURNAL: 2 checks its writes, 1 trusts it \
             on the blocks of the allocator's chunks)"
        );
        Maps {
            base,
            blocks,
            pieces: (0..bytes / PIECE).map(|_| AtomicU64::new(0)).collect(),
            asked: (0..blocks).map(|_| AtomicU32::new(0)).collect(),
            have: (0..blocks).map(|_| AtomicBool::new(false)).collect(),
            busy: (0..blocks).map(|_| AtomicBool::new(false)).collect(),
            // (Never freed: a comparison may be running as the heap goes.)
            seen: if check() { Box::leak(vec![0u8; bytes].into_boxed_slice()).as_mut_ptr() as usize } else { 0 },
            parts: (0..blocks * PARTS).map(|_| AtomicU32::new(0)).collect(),
            last: (0..blocks).map(|_| AtomicU32::new(0)).collect(),
            took: (0..2 * blocks).map(|_| AtomicU64::new(0)).collect(),
            history: (0..2 * blocks).map(|_| AtomicU64::new(0)).collect(),
            whole: (0..blocks).map(|_| AtomicU8::new(0)).collect(),
            owned: (0..words).map(|_| AtomicU64::new(0)).collect(),
            first_word,
            held: (0..blocks).map(|_| AtomicU64::new(0)).collect(),
            marked: Box::leak((0..2 * blocks + 2).map(|_| AtomicU64::new(0)).collect()),
            heap: (start, len),
        }
    });
    publish_marks(m);
    Some(m)
}

/// The map of marks of `m` given to the marked writers ([`Cells`]) and to
/// port #2's record stores (`crate::port_descriptors::touch`). (By each
/// thread that found no maps yet: the same values.)
fn publish_marks(m: &'static Maps) {
    CELLS.map.store(m.marked.as_ptr().cast_mut(), Relaxed);
    CELLS.base.store(m.base, Relaxed);
    // Last: a writer that sees a length sees the rest.
    CELLS.len.store(m.blocks * BLOCK, Release);
    let ported = crate::port_descriptors::touch(m.heap.0, m.base, m.marked.as_ptr());
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        tracing::info!(
            ported,
            "frame allocator journal: the title's marked writers mark the parts they write from now on (port 2's record stores too if \
             ported)"
        );
    }
}

/// The marks of a block's parts (its two words of the map), a bit each,
/// taken.
fn take_marks(words: &[AtomicU64]) -> u16 {
    marks_of(words, |word| word.swap(0, SeqCst))
}

/// The same, looked at and left (`=2`: those marked since this asking took
/// them, told at the next).
fn peek_marks(words: &[AtomicU64]) -> u16 {
    marks_of(words, |word| word.load(SeqCst))
}

fn marks_of(words: &[AtomicU64], read: impl Fn(&AtomicU64) -> u64) -> u16 {
    let mut bits = 0u16;
    for (w, word) in words.iter().enumerate() {
        if word.load(Relaxed) == 0 {
            continue;
        }
        for (i, b) in read(word).to_le_bytes().iter().enumerate() {
            if *b != 0 {
                bits |= 1 << (8 * w + i);
            }
        }
    }
    bits
}

impl Maps {
    /// The heap's block (its number in the maps) holding `at`.
    fn block_of(&self, at: usize) -> Option<usize> {
        let k = at.checked_sub(self.base)? / BLOCK;
        (k < self.blocks).then_some(k)
    }

    /// Whether a large piece keeps the heap's block `k` guarded in frame
    /// `frame`.
    fn held(&self, k: usize, frame: u64) -> bool {
        let until = self.held[k].load(Relaxed);
        until != 0 && frame <= until
    }

    /// Whether the heap's block `k` (its number in the maps) lies wholly in
    /// a chunk of the allocator's.
    fn owns(&self, k: usize) -> bool {
        let block = self.base / BLOCK + k;
        self.owned[block / 64 - self.first_word].load(SeqCst) >> (block % 64) & 1 != 0
    }
}

/// The count of askings of the heap's blocks: the first is 2, so a piece
/// mark's 0 is never.
static ASKINGS: AtomicU32 = AtomicU32::new(1);

/// The first asking of each of the last four frames (by frame number % 4),
/// and the frame the last asking was in.
static FRAME_FIRST: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
static LAST_FRAME: AtomicU64 = AtomicU64::new(u64::MAX);

/// The first asking of the frame before last: older pieces are not late but
/// missed.
fn floor() -> u32 {
    let frame = crate::frame::current();
    if frame < 2 {
        return 0;
    }
    FRAME_FIRST[((frame - 2) % 4) as usize].load(Relaxed)
}

fn thread() -> u32 {
    // SAFETY: a question about this thread.
    unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }
}

/// How a write stands, into 64 bytes whose piece mark is `piece`, in a block
/// last taken by asking `asked`; `floor` as [`floor`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    OnTime = 0,
    Late = 1,
    Missed = 2,
}

fn class(piece: u64, asked: u32, floor: u32) -> Class {
    let when = (piece >> 32) as u32;
    if piece == 0 {
        Class::Missed
    } else if when >= asked {
        Class::OnTime
    } else if when >= floor {
        Class::Late
    } else {
        Class::Missed
    }
}

/// Since the last line: pieces handed out by each entry, of their bytes
/// those in the heap, pieces outside it (or before it was known).
static HANDED: [AtomicU64; ENTRIES] = [const { AtomicU64::new(0) }; ENTRIES];
static BYTES: AtomicU64 = AtomicU64::new(0);
static OUTSIDE: AtomicU64 = AtomicU64::new(0);
/// Since the last line: the guards' first writes in the heap, on time, late,
/// missed, and on time by another thread.
static FAULTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
const ANOTHER: usize = 3;
/// Since the last line: changed 64 bytes found at askings, on time, late,
/// missed.
static CHANGED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// The same two, of the allocator's blocks only.
static FAULTS_OWNED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
static CHANGED_OWNED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Of those in the allocator's blocks, what `=1` would not tell with each of
/// [`KEEPS`]: first writes, changed 64 bytes.
static FAULTS_UNTOLD: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
static CHANGED_UNTOLD: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Of the changed 64 bytes `=1` would not tell at the asking that found them,
/// those whose part a marked writer marked after the asking took the marks:
/// told at the next asking by `=1`, as the guards tell a write after their
/// look (the asking compares after its look), so not lost.
static CHANGED_NEXT: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Since the last line: our own writes noted ([`wrote`]); journal askings
/// (`=1`), the parts they told written, the blocks told whole, the
/// allocator's blocks looked at. Since the start: the allocator's blocks.
static OURS: AtomicU64 = AtomicU64::new(0);
/// Since the last line: the title's copies into the heap noted ([`copied`]);
/// the guards' askings that took blocks of the heap, their nanoseconds; the
/// questions to Windows whether the heap is a view, their nanoseconds.
static COPIED: AtomicU64 = AtomicU64::new(0);
static GUARDS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Since the last line: pieces of [`COUNTED_LARGE`] or more, their bytes;
/// pieces of [`large`] or more that held blocks guarded.
static LARGE: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
static JOURNAL: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static OWNED: AtomicU64 = AtomicU64::new(0);
/// Since the last line: parts told by their marks alone (`=1`), parts
/// marked at the check's askings (`=2`).
static MARKED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Since the last line: askings of the heap, written blocks compared, first
/// looks, blocks with shaders' writes, blocks not read or busy, nanoseconds
/// comparing.
static LOOKS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

/// Called by the patched entries (`victory_loader::alloc_sites`): `size`
/// bytes at `piece` were handed out by entry `entry`; by the patched
/// chunk-node stores too, of the 24 bytes they are about to write, with the
/// chunk's first byte in `chunk` (the entries leave there what their routine
/// did: not read).
extern "system" fn noted(piece: usize, size: u32, entry: u32, chunk: usize) {
    // With the alignment, counted ([`aligned_line`]); patched for it
    // alone, nothing else.
    if align() != 0 && entry != NODE {
        aligned(piece, size, entry);
    }
    if !on() {
        return;
    }
    HANDED[(entry as usize).min(ENTRIES - 1)].fetch_add(1, Relaxed);
    let end = piece.saturating_add(size as usize);
    let Some(m) = maps().filter(|m| size != 0 && piece >= m.base && end <= m.base + m.blocks * BLOCK) else {
        OUTSIDE.fetch_add(1, Relaxed);
        return;
    };
    BYTES.fetch_add(u64::from(size), Relaxed);
    if size as usize >= COUNTED_LARGE && entry != NODE {
        LARGE[0].fetch_add(1, Relaxed);
        LARGE[1].fetch_add(u64::from(size), Relaxed);
    }
    if trusted() && large() != 0 && size as usize >= large() && entry != NODE {
        // Held guarded through the next frame: it is filled over time.
        LARGE[2].fetch_add(1, Relaxed);
        let until = crate::frame::current() + 1;
        for h in &m.held[(piece - m.base) / BLOCK..=(end - 1 - m.base) / BLOCK] {
            h.fetch_max(until, Relaxed);
        }
    }
    note(m, piece, end);
    if entry == NODE {
        own(m, chunk, end);
    }
}

/// `[from, end)`, in the heap, was handed out or written now: its 64-byte
/// marks (the check's), and its parts' and blocks' counts (`=1`'s).
///
/// The counts and an asking ([`journaled`]) meet as two threads' flags
/// do: this stores the counts, then reads the asking count again; the
/// asking adds to the count, then reads the counts (all `SeqCst`). So either
/// the asking sees these counts, or this sees its count and notes the parts
/// as of it, and the block's next asking finds them.
fn note(m: &Maps, from: usize, end: usize) {
    let asking = ASKINGS.load(SeqCst);
    let mark = u64::from(asking) << 32 | u64::from(thread());
    for p in &m.pieces[(from - m.base) / PIECE..=(end - 1 - m.base) / PIECE] {
        p.store(mark, Relaxed);
    }
    let count = |asking: u32| {
        // (Most pieces share their part with the one before: a look first.)
        let parts = &m.parts[(from - m.base) / PART..=(end - 1 - m.base) / PART];
        let blocks = &m.last[(from - m.base) / BLOCK..=(end - 1 - m.base) / BLOCK];
        for c in parts.iter().chain(blocks) {
            if c.load(SeqCst) < asking {
                c.fetch_max(asking, SeqCst);
            }
        }
    };
    count(asking);
    let now = ASKINGS.load(SeqCst);
    if now != asking {
        count(now);
    }
}

/// The main allocator took the chunk `[chunk, end)` (the chunk-node hook's
/// `rax`, and its node's end): the heap's blocks wholly inside it are the
/// allocator's from now on. One new to it is reported whole at its next two
/// askings (`=1`): written while still guarded and opened, it may not have
/// been told yet.
fn own(m: &Maps, chunk: usize, end: usize) {
    let Some((first, last)) = inside(chunk, end, m.base, m.blocks) else {
        return;
    };
    for block in first..last {
        let (word, bit) = (&m.owned[block / 64 - m.first_word], 1u64 << (block % 64));
        if word.load(SeqCst) & bit == 0 {
            m.whole[block - m.base / BLOCK].store(2, SeqCst);
            if word.fetch_or(bit, SeqCst) & bit == 0 {
                OWNED.fetch_add(1, Relaxed);
            }
        }
    }
}

/// The blocks (block numbers) wholly inside `[chunk, end)`, if that is a
/// chunk of the heap of `blocks` blocks at `base` (at most 64 MiB).
fn inside(chunk: usize, end: usize, base: usize, blocks: usize) -> Option<(usize, usize)> {
    if chunk >= end || end - chunk > 64 << 20 || chunk < base || end > base + blocks * BLOCK {
        return None;
    }
    let (first, last) = (chunk.div_ceil(BLOCK), end / BLOCK);
    (first < last).then_some((first, last))
}

/// Our own calls wrote, or are about to write, `[at, at + len)` of title
/// memory (the views and copies of views the title asks for): noted as
/// handed out now, if it lies in the heap. Called before (`=2` counts its
/// write on time) and after (an asking that came between finds it, `=1`).
pub(crate) fn wrote(at: usize, len: usize) {
    noted_write(at, len, &OURS);
}

/// The title's `memcpy` or `memmove` (by renderer port #2's binding of
/// them) copies, or has copied, into `[at, at + len)`: noted as [`wrote`]
/// notes, the part of it in the heap.
pub(crate) fn copied(at: usize, len: usize) {
    noted_write(at, len, &COPIED);
}

fn noted_write(at: usize, len: usize, count: &AtomicU64) {
    if !on() || len == 0 {
        return;
    }
    let Some(m) = maps() else { return };
    let (from, to) = (at.max(m.base), at.saturating_add(len).min(m.base + m.blocks * BLOCK));
    if from >= to {
        return;
    }
    count.fetch_add(1, Relaxed);
    note(m, from, to);
}

/// Whether the journal answers for block `block` (a block number of the
/// guards', `address / BLOCK`) in place of the guards: [`owned_word`].
pub(crate) fn trusts(block: usize) -> bool {
    (owned_word(block / 64) >> (block % 64)) & 1 != 0
}

/// The guards answered an asking that took blocks of the heap, in `took`.
pub(crate) fn guarded(took: std::time::Duration) {
    GUARDS[0].fetch_add(1, Relaxed);
    GUARDS[1].fetch_add(took.as_nanos() as u64, Relaxed);
}

/// The guards asked Windows whether the range at `start` is a view, in
/// `took`: counted if `start` is in the heap.
pub(crate) fn viewed(start: usize, took: std::time::Duration) {
    if !on() {
        return;
    }
    let Some(m) = MAPS.get() else { return };
    if (m.base..m.base + m.blocks * BLOCK).contains(&start) {
        GUARDS[2].fetch_add(1, Relaxed);
        GUARDS[3].fetch_add(took.as_nanos() as u64, Relaxed);
    }
}

/// Of the 64 blocks of word `word` (block numbers `64 * word..`), those the
/// journal answers for in place of the guards (`=1`): wholly inside a chunk
/// of the allocator's, while port #2's heap is the one the maps are of.
pub(crate) fn owned_word(word: usize) -> u64 {
    if !trusted() {
        return 0;
    }
    let Some(m) = MAPS.get() else { return 0 };
    let Some(bits) = word.checked_sub(m.first_word).and_then(|i| m.owned.get(i)) else {
        return 0;
    };
    if crate::port_descriptors::heap() != Some(m.heap) {
        return 0;
    }
    let mut bits = bits.load(SeqCst);
    if large() != 0 && bits != 0 {
        // (Held by a large piece: the guards', for now.)
        let frame = crate::frame::current();
        let base = m.base / BLOCK;
        let mut left = bits;
        while left != 0 {
            let bit = left.trailing_zeros() as usize;
            left &= left - 1;
            if (64 * word + bit).checked_sub(base).is_some_and(|k| k < m.blocks && m.held(k, frame)) {
                bits &= !(1 << bit);
            }
        }
    }
    bits
}

/// An asking of blocks `[first, last)` (block numbers) with the journal
/// trusted (`=1`): the allocator's blocks among them that were written, each
/// with its 4 KiB parts a piece was handed out in, or our calls wrote, since
/// its last [`keep`] askings began (all its parts if it is to be reported
/// whole), in block order. The caller holds the range: no other asking of
/// these blocks runs meanwhile.
pub(crate) fn journaled(first: usize, last: usize) -> Vec<(usize, u16)> {
    let mut out = Vec::new();
    if !journal_runs() {
        return out;
    }
    let Some(m) = MAPS.get() else { return out };
    let base = m.base / BLOCK;
    let (from, to) = (first.max(base), last.min(base + m.blocks));
    if from >= to || crate::port_descriptors::heap() != Some(m.heap) {
        return out;
    }
    let now = ASKINGS.fetch_add(1, SeqCst) + 1;
    let keep = keep();
    let mut counts = [0u64; 3];
    let mut marks_told = 0;
    for block in from..to {
        let k = block - base;
        if !m.owns(k) {
            continue;
        }
        counts[2] += 1;
        // (Taken first: what is marked after is told at the next asking.)
        let marked = take_marks(&m.marked[2 * k..2 * k + 2]);
        let took = &m.took[2 * k..2 * k + 2];
        let before = ring(took);
        set_ring(took, pushed(before, now));
        let since = since(before, keep);
        let parts = if take_whole(&m.whole[k]) {
            counts[1] += 1;
            u16::MAX
        } else if m.last[k].load(SeqCst) < since.max(1) {
            0
        } else {
            parts_since(&m.parts[k * PARTS..(k + 1) * PARTS], since)
        };
        marks_told += u64::from((marked & !parts).count_ones());
        let parts = parts | marked;
        if parts != 0 {
            counts[0] += u64::from(parts.count_ones());
            out.push((block, parts));
        }
    }
    JOURNAL[0].fetch_add(1, Relaxed);
    for (sum, n) in JOURNAL[1..].iter().zip(counts) {
        sum.fetch_add(n, Relaxed);
    }
    MARKED[0].fetch_add(marks_told, Relaxed);
    out
}

/// A block's last four asking counts, the newest first, from its two words
/// (the newest in the first word's low half).
fn ring(words: &[AtomicU64]) -> [u32; 4] {
    let (a, b) = (words[0].load(Relaxed), words[1].load(Relaxed));
    [a as u32, (a >> 32) as u32, b as u32, (b >> 32) as u32]
}

/// Stores them back (by the one asking of the block that runs).
fn set_ring(words: &[AtomicU64], counts: [u32; 4]) {
    words[0].store(u64::from(counts[0]) | u64::from(counts[1]) << 32, Relaxed);
    words[1].store(u64::from(counts[2]) | u64::from(counts[3]) << 32, Relaxed);
}

/// The last four once asking `now` has taken the block.
fn pushed(counts: [u32; 4], now: u32) -> [u32; 4] {
    [now, counts[0], counts[1], counts[2]]
}

/// From which asking count a piece counts as written at a block's asking,
/// its last four askings being `before` (the newest first): since the
/// `keep`-th last began; 0 if there were not that many.
fn since(before: [u32; 4], keep: u32) -> u32 {
    before[keep.clamp(1, 4) as usize - 1]
}

/// Whether a part noted at `part` (0: never) is told written at an asking
/// from `since` on.
fn told(part: u32, since: u32) -> bool {
    part != 0 && part >= since
}

/// Of the parts whose counts are `parts`, a bit for each noted at or after
/// `since` (never noted, 0: none).
fn parts_since(parts: &[AtomicU32], since: u32) -> u16 {
    parts.iter().enumerate().fold(0, |bits, (i, p)| {
        if told(p.load(SeqCst), since) { bits | 1 << i } else { bits }
    })
}

/// Whether a block is to be reported whole at this asking (counting one
/// down).
fn take_whole(whole: &AtomicU8) -> bool {
    whole.fetch_update(SeqCst, SeqCst, |n| n.checked_sub(1)).is_ok()
}

/// The instructions of late and missed first writes since the start: a
/// table filled in the fault handler, with no lock.
const WRITERS: usize = 32;
static WRITER_AT: [AtomicUsize; WRITERS] = [const { AtomicUsize::new(0) }; WRITERS];
static WRITER_N: [AtomicU64; WRITERS] = [const { AtomicU64::new(0) }; WRITERS];
/// Per writer outside the title's image: the last word at `rsp` when it
/// wrote, which is its caller's return address when it is a leaf routine
/// (the runtime's `memmove`: no push before its stores).
static WRITER_FROM: [AtomicUsize; WRITERS] = [const { AtomicUsize::new(0) }; WRITERS];
/// Per writer: how many of its late and missed writes were in the
/// allocator's blocks (what `=1` would lose of it).
static WRITER_OWNED: [AtomicU64; WRITERS] = [const { AtomicU64::new(0) }; WRITERS];
/// Per writer: how many of those `=1` would not tell with `KEEP=1` (what
/// noting it exactly would save).
static WRITER_UNTOLD: [AtomicU64; WRITERS] = [const { AtomicU64::new(0) }; WRITERS];
/// Late and missed first writes whose instruction found no room in it.
static WRITER_OTHERS: AtomicU64 = AtomicU64::new(0);

fn count_writer(rip: usize, from: usize, owned: bool, untold: bool) {
    for ((((at, n), last), in_owned), not_told) in WRITER_AT.iter().zip(&WRITER_N).zip(&WRITER_FROM).zip(&WRITER_OWNED).zip(&WRITER_UNTOLD) {
        let mut seen = at.load(Relaxed);
        if seen == 0 {
            seen = match at.compare_exchange(0, rip, Relaxed, Relaxed) {
                Ok(_) => rip,
                Err(other) => other,
            };
        }
        if seen == rip {
            n.fetch_add(1, Relaxed);
            if owned {
                in_owned.fetch_add(1, Relaxed);
            }
            if untold {
                not_told.fetch_add(1, Relaxed);
            }
            if from != 0 {
                last.store(from, Relaxed);
            }
            return;
        }
    }
    WRITER_OTHERS.fetch_add(1, Relaxed);
}

/// A write fault of the title's at `at`, by its instruction at `rip` (`rsp`
/// the stack then), on a block the guards hold: classed, if it lies in the
/// heap. (In the fault handler: atomics only.)
pub(crate) fn faulted(at: usize, rip: usize, rsp: usize) {
    if !on() {
        return;
    }
    let Some(m) = MAPS.get() else { return };
    let Some(block) = m.block_of(at) else { return };
    let owned = m.owns(block);
    if owned && mode() == 1 {
        // Still guarded, its first write since it became the allocator's:
        // reported whole at its next two askings (the guards leave it open
        // from now on). (In `VICTORY_ALLOC_TRUST`'s off phases too: the
        // guards tell it whole at their next asking, but a block they leave
        // open when the switch goes on is the journal's from then on, and
        // told whole by it likewise. Blocks guarded again meanwhile are told
        // whole for nothing then, once.)
        m.whole[block].store(2, SeqCst);
    }
    let piece = m.pieces[(at - m.base) / PIECE].load(Relaxed);
    let class = class(piece, m.asked[block].load(Relaxed), floor());
    FAULTS[class as usize].fetch_add(1, Relaxed);
    // (Whether `=1` with `KEEP=1` would not tell it, for the writers.)
    let mut untold_first = false;
    if owned {
        FAULTS_OWNED[class as usize].fetch_add(1, Relaxed);
        // Told at the block's next asking, from its `keep`-th last on (the
        // last is the newest of its four).
        let part = m.parts[(at - m.base) / PART].load(SeqCst);
        let before = ring(&m.history[2 * block..2 * block + 2]);
        // (A store of code of ours made at run time, the marked writers'
        // stubs or port #2's: its part is marked just after the store, which
        // faulted first.)
        let (base, size) = (IMAGE[0].load(Relaxed), IMAGE[1].load(Relaxed));
        let marks = !(base..base + size).contains(&rip) && crate::titlewrite::place(rip).is_none();
        for (untold, keep) in FAULTS_UNTOLD.iter().zip(KEEPS) {
            if !marks && !told(part, since(before, keep)) {
                untold.fetch_add(1, Relaxed);
                untold_first |= keep == 1;
            }
        }
    }
    if class != Class::OnTime {
        let (base, size) = (IMAGE[0].load(Relaxed), IMAGE[1].load(Relaxed));
        let from = if (base..base + size).contains(&rip) || !rsp.is_multiple_of(8) {
            0
        } else {
            // SAFETY: the faulting thread's stack at its `rsp`, which holds at
            // least the word there (a return address or a pushed register).
            unsafe { (rsp as *const usize).read() }
        };
        count_writer(rip, from, owned, untold_first);
    } else if piece as u32 != thread() {
        FAULTS[ANOTHER].fetch_add(1, Relaxed);
    }
}

/// An asking of the guards that takes blocks of the heap: its count, its
/// first block in the maps, and the counts of the askings that took each of
/// its blocks before it.
pub(crate) struct Look {
    first: usize,
    before: Vec<u32>,
    /// Per block, its last four askings before this one (the newest first).
    rings: Vec<[u32; 4]>,
}

/// The guards are asked about `[start, end)`: if that takes blocks of the
/// heap, the asking is counted and its blocks noted as taken by it, before
/// they are looked at. For [`asked`] after.
pub(crate) fn asking(start: usize, end: usize) -> Option<Look> {
    if !on() {
        return None;
    }
    let m = maps()?;
    let (from, to) = (start.max(m.base), end.min(m.base + m.blocks * BLOCK));
    if from >= to {
        return None;
    }
    let (first, last) = ((from - m.base) / BLOCK, (to - 1 - m.base) / BLOCK + 1);
    let seq = ASKINGS.fetch_add(1, Relaxed) + 1;
    let frame = crate::frame::current();
    if LAST_FRAME.swap(frame, Relaxed) != frame {
        FRAME_FIRST[(frame % 4) as usize].store(seq, Relaxed);
    }
    LOOKS[0].fetch_add(1, Relaxed);
    let before = m.asked[first..last].iter().map(|a| a.swap(seq, Relaxed)).collect();
    // (Askings answered by the published bits come without the range held:
    // two at once may lose one's count here, a blur of the check's only.)
    let rings = (first..last)
        .map(|k| {
            let words = &m.history[2 * k..2 * k + 2];
            let before = ring(words);
            set_ring(words, pushed(before, seq));
            before
        })
        .collect();
    if check() {
        // The marked writers' parts (`victory_loader::alloc_sites`'s
        // `LISTS`, port #2's record stores): noted at this asking, as a
        // piece handed out now is (`=1` tells them at its asking, `journaled`).
        let mut n = 0;
        for k in first..last {
            let marked = take_marks(&m.marked[2 * k..2 * k + 2]);
            if marked == 0 {
                continue;
            }
            n += u64::from(marked.count_ones());
            for (i, part) in m.parts[k * PARTS..(k + 1) * PARTS].iter().enumerate() {
                if marked >> i & 1 != 0 {
                    part.fetch_max(seq, SeqCst);
                }
            }
            m.last[k].fetch_max(seq, SeqCst);
        }
        MARKED[1].fetch_add(n, Relaxed);
    }
    Some(Look { first, before, rings })
}

/// The end of an asking ([`asking`]): of the blocks it found written
/// (`written`, block numbers), each of the heap's is compared with its bytes
/// at the last comparison, and each changed 64 bytes classed.
pub(crate) fn asked(look: Look, written: &[usize]) {
    let Some(m) = MAPS.get() else { return };
    if written.is_empty() || !check() || m.seen == 0 {
        return;
    }
    let began = std::time::Instant::now();
    let floor = floor();
    let mut changed = [0u64; 3];
    let mut changed_owned = [0u64; 3];
    let mut untold = [0u64; 3];
    let mut next = [0u64; 3];
    let mut looks = [0u64; 6];
    let mut now: Vec<u8> = Vec::new();
    for &block in written {
        let Some(k) = (block * BLOCK).checked_sub(m.base).map(|off| off / BLOCK) else { continue };
        let Some(&before) = k.checked_sub(look.first).and_then(|i| look.before.get(i)) else { continue };
        let Some(&rings) = k.checked_sub(look.first).and_then(|i| look.rings.get(i)) else { continue };
        if m.busy[k].swap(true, Acquire) {
            looks[4] += 1;
            continue;
        }
        let at = m.base + k * BLOCK;
        // SAFETY: `seen` holds `blocks` blocks, leaked; this one is ours
        // while its `busy` is.
        let seen = unsafe { std::slice::from_raw_parts_mut((m.seen + k * BLOCK) as *mut u8, BLOCK) };
        now.resize(BLOCK, 0);
        // SAFETY: title memory, by the copy that fails instead of faulting
        // (asked for first); into a Vec of ours.
        let read = crate::safecopy::on() && unsafe { crate::safecopy::copy(now.as_mut_ptr(), at as *const u8, BLOCK) };
        if !read {
            m.have[k].store(false, Relaxed);
            looks[4] += 1;
        } else if !m.have[k].load(Relaxed) || crate::watch::landed_lately(at, BLOCK, 1) {
            // A first look, or shaders' writes landed in it: its bytes are
            // kept, not classed.
            looks[if m.have[k].load(Relaxed) { 3 } else { 2 }] += 1;
            seen.copy_from_slice(&now);
            m.have[k].store(true, Relaxed);
        } else {
            looks[1] += 1;
            let owned = m.owns(k);
            for (p, (was, is)) in seen.chunks_exact_mut(PIECE).zip(now.chunks_exact(PIECE)).enumerate() {
                if *was != *is {
                    let piece = m.pieces[k * (BLOCK / PIECE) + p].load(Relaxed);
                    let class = class(piece, before, floor) as usize;
                    changed[class] += 1;
                    if owned {
                        changed_owned[class] += 1;
                        // Told at this asking by `=1`, from its `keep`-th
                        // last asking on?
                        let part = m.parts[k * PARTS + p * PIECE / PART].load(SeqCst);
                        // (Or at the next, marked since this asking took the marks.)
                        let later = peek_marks(&m.marked[2 * k..2 * k + 2]) >> (p * PIECE / PART) & 1 != 0;
                        for ((n, at_next), keep) in untold.iter_mut().zip(next.iter_mut()).zip(KEEPS) {
                            if !told(part, since(rings, keep)) {
                                *if later { at_next } else { n } += 1;
                            }
                        }
                    }
                    was.copy_from_slice(is);
                }
            }
        }
        m.busy[k].store(false, Release);
    }
    looks[5] = began.elapsed().as_nanos() as u64;
    for (sum, n) in CHANGED.iter().zip(changed) {
        sum.fetch_add(n, Relaxed);
    }
    for (sum, n) in CHANGED_OWNED.iter().zip(changed_owned) {
        sum.fetch_add(n, Relaxed);
    }
    for (sum, n) in CHANGED_UNTOLD.iter().zip(untold) {
        sum.fetch_add(n, Relaxed);
    }
    for (sum, n) in CHANGED_NEXT.iter().zip(next) {
        sum.fetch_add(n, Relaxed);
    }
    for (sum, n) in LOOKS.iter().zip(looks).skip(1) {
        sum.fetch_add(n, Relaxed);
    }
}

/// The busiest late and missed writers since the start, as offsets in the
/// title's image where they lie in it, else in the image they lie in (ours,
/// the runtime's), else as they are (code made at run time: our hooks').
fn writers() -> String {
    let (base, size) = (IMAGE[0].load(Relaxed), IMAGE[1].load(Relaxed));
    let name = |rip: usize| {
        if (base..base + size).contains(&rip) {
            format!("title+{:#x}", rip - base)
        } else if let Some((image, offset)) = crate::titlewrite::place(rip) {
            format!("{image}+{offset:#x}")
        } else {
            format!("{rip:#x}")
        }
    };
    let mut by: Vec<(usize, u64, usize, u64, u64)> = WRITER_AT
        .iter()
        .zip(&WRITER_N)
        .zip(&WRITER_FROM)
        .zip(&WRITER_OWNED)
        .zip(&WRITER_UNTOLD)
        .map(|((((at, n), from), owned), untold)| {
            (at.load(Relaxed), n.load(Relaxed), from.load(Relaxed), owned.load(Relaxed), untold.load(Relaxed))
        })
        .filter(|&(at, n, ..)| at != 0 && n != 0)
        .collect();
    by.sort_unstable_by_key(|&(_, n, ..)| std::cmp::Reverse(n));
    let mut out: Vec<String> = by
        .iter()
        .take(10)
        .map(|&(rip, n, from, owned, untold)| {
            let mut one = format!("{} {n}", name(rip));
            if owned != 0 {
                one.push_str(&format!(" ({owned} in the allocator's blocks, {untold} untold with KEEP=1)"));
            }
            if from != 0 {
                one.push_str(&format!(" ([rsp] {})", name(from)));
            }
            one
        })
        .collect();
    let others = WRITER_OTHERS.load(Relaxed);
    if others != 0 {
        out.push(format!("others {others}"));
    }
    if out.is_empty() { "none".into() } else { out.join(", ") }
}

/// With the frame line: the journal per frame over `frames`.
pub(crate) fn line(frames: f64) {
    if align() != 0 && frames > 0.0 {
        aligned_line(frames);
    }
    if !on() {
        return;
    }
    let mode = mode();
    if IMAGE[2].load(Relaxed) == 0 {
        tracing::info!("frame allocator journal (VICTORY_ALLOC_JOURNAL={mode}): not working, no entry of the title's allocator was patched");
        return;
    }
    let per = |n: u64| n as f64 / frames;
    let take = |n: &AtomicU64| per(n.swap(0, Relaxed));
    let handed = HANDED.each_ref().map(take);
    let Some(m) = MAPS.get() else {
        tracing::info!(
            "frame allocator journal (VICTORY_ALLOC_JOURNAL={mode}) per frame: {:.0} pieces handed out; nothing done, the view heap is not known \
             (renderer port 2's, VICTORY_PORT_DESCRIPTORS=1, not on or its heap not adopted yet)",
            handed.iter().sum::<f64>()
        );
        OUTSIDE.store(0, Relaxed);
        return;
    };
    let bytes = take(&BYTES);
    let outside = take(&OUTSIDE);
    let ours = take(&OURS);
    let copies = take(&COPIED);
    let guards = GUARDS.each_ref().map(take);
    let faults = FAULTS.each_ref().map(take);
    let faults_owned = FAULTS_OWNED.each_ref().map(take);
    let changed = CHANGED.each_ref().map(take);
    let changed_owned = CHANGED_OWNED.each_ref().map(take);
    let faults_untold = FAULTS_UNTOLD.each_ref().map(take);
    let changed_untold = CHANGED_UNTOLD.each_ref().map(take);
    let changed_next = CHANGED_NEXT.each_ref().map(take);
    let looks = LOOKS.each_ref().map(take);
    let journal = JOURNAL.each_ref().map(take);
    let marked = MARKED.each_ref().map(take);
    let big = LARGE.each_ref().map(take);
    let owned = OWNED.load(Relaxed);
    let phase = match switched(&TRUST, "VICTORY_ALLOC_TRUST") {
        Some(on) => format!(" in VICTORY_ALLOC_TRUST's phases of VICTORY_AB (on now: {on})"),
        None => String::new(),
    };
    let how = if mode == 1 {
        format!(
            "trusted{phase}, keep {} now: {:.1} journal askings looked at {:.1} of the allocator's blocks and told {:.0} 4 KiB parts written ({:.2} MB; \
             {:.0} by their marks alone), {:.2} blocks whole",
            keep(),
            journal[0],
            journal[3],
            journal[1],
            journal[1] * PART as f64 / (1 << 20) as f64,
            marked[0],
            journal[2]
        )
    } else {
        format!(
            "a check: at {:.1} askings of the heap, {:.1} written blocks compared ({:.1} first looks, {:.1} with shaders' writes kept, \
             {:.1} not read or busy), {:.3} ms: changed 64-byte pieces {:.0} on time, {:.2} late, {:.2} missed \
             (in the allocator's blocks {:.0}, {:.2}, {:.2}; =1 would not tell {:.2} of them with KEEP=1, {:.2} with 2, {:.2} with 4, \
             and {:.2}, {:.2}, {:.2} more only at the next asking, marked after this one took the marks); \
             {:.0} parts marked by the title's writers",
            looks[0],
            looks[1],
            looks[2],
            looks[3],
            looks[4],
            looks[5] / 1e6,
            changed[0],
            changed[1],
            changed[2],
            changed_owned[0],
            changed_owned[1],
            changed_owned[2],
            changed_untold[0],
            changed_untold[1],
            changed_untold[2],
            changed_next[0],
            changed_next[1],
            changed_next[2],
            marked[1]
        )
    };
    tracing::info!(
        "frame allocator journal (VICTORY_ALLOC_JOURNAL={mode}, {how}) per frame: {:.0} pieces handed out ({:.0} main, {:.0} sibling, \
         {:.0} 16-byte, {:.0} chunk nodes), {:.2} MB of them in the view heap, {:.0} pieces outside it, {:.1} of 4 KiB or more ({:.2} MB; \
         {:.1} held guarded, VICTORY_ALLOC_JOURNAL_LARGE_KB={}), {:.0} writes of our own calls and {:.0} title copies noted; \
         the guards' askings of the heap {:.1} in {:.2} ms, {:.1} questions to Windows whether it is a view in {:.3} ms; \
         {owned} of the heap's {} blocks are the allocator's; the guards' first writes in the heap: {:.1} on time ({:.1} of them by another \
         thread), {:.2} late, {:.2} missed (in the allocator's blocks {:.1}, {:.2}, {:.2}; =1 would not tell {:.2} of them with KEEP=1, \
         {:.2} with 2, {:.2} with 4); late or missed writers since the start: {}",
        handed.iter().sum::<f64>(),
        handed[0],
        handed[1],
        handed[2],
        handed[3],
        bytes / (1 << 20) as f64,
        outside,
        big[0],
        big[1] / (1 << 20) as f64,
        big[2],
        large() >> 10,
        ours,
        copies,
        guards[0],
        guards[1] / 1e6,
        guards[2],
        guards[3] / 1e6,
        m.blocks,
        faults[0],
        faults[ANOTHER],
        faults[1],
        faults[2],
        faults_owned[0],
        faults_owned[1],
        faults_owned[2],
        faults_untold[0],
        faults_untold[1],
        faults_untold[2],
        writers(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_is_classed_by_when_its_piece_was_handed_out() {
        let piece = |asking: u32, thread: u32| u64::from(asking) << 32 | u64::from(thread);
        // Never handed out.
        assert_eq!(class(0, 5, 3), Class::Missed);
        // At or after its block's last asking (5) began.
        assert_eq!(class(piece(5, 8), 5, 3), Class::OnTime);
        assert_eq!(class(piece(9, 8), 5, 3), Class::OnTime);
        // Before it, from the first asking of the frame before last (3).
        assert_eq!(class(piece(4, 8), 5, 3), Class::Late);
        assert_eq!(class(piece(3, 8), 5, 3), Class::Late);
        // Before that.
        assert_eq!(class(piece(2, 8), 5, 3), Class::Missed);
    }

    #[test]
    fn a_chunk_owns_the_blocks_wholly_inside_it() {
        let base = 16 * BLOCK;
        // Two whole blocks and the edges of two more.
        assert_eq!(inside(base + 0x100, base + 3 * BLOCK + 0x100, base, 8), Some((17, 19)));
        // Block-aligned: all of them.
        assert_eq!(inside(base, base + 2 * BLOCK, base, 8), Some((16, 18)));
        // Within one block: none.
        assert_eq!(inside(base + 0x100, base + 0x200, base, 8), None);
        // Outside the heap, backwards, past its end: none.
        assert_eq!(inside(base - BLOCK, base + BLOCK, base, 8), None);
        assert_eq!(inside(base + BLOCK, base, base, 8), None);
        assert_eq!(inside(base, base + 9 * BLOCK, base, 8), None);
    }

    #[test]
    fn a_trusted_block_reports_the_parts_noted_since_its_last_askings() {
        // Askings 5 then 9 took the block.
        let before = pushed(pushed([0; 4], 5), 9);
        assert_eq!(before, [9, 5, 0, 0]);
        assert_eq!(since(before, 1), 9);
        assert_eq!(since(before, 2), 5);
        assert_eq!(since(before, 4), 0);
        let words = [AtomicU64::new(0), AtomicU64::new(0)];
        set_ring(&words, pushed(pushed(before, 11), 14));
        assert_eq!(ring(&words), [14, 11, 9, 5]);
        assert!(told(9, 9) && !told(8, 9) && !told(0, 0));
        let parts: Vec<AtomicU32> = [0, 4, 5, 8, 9, 12].into_iter().map(AtomicU32::new).collect();
        // Noted at 9 or later; at 5 or later; never noted is never told.
        assert_eq!(parts_since(&parts, 9), 0b11_0000);
        assert_eq!(parts_since(&parts, 5), 0b11_1100);
        assert_eq!(parts_since(&parts, 0), 0b11_1110);
        // Whole at two askings, then not.
        let whole = AtomicU8::new(2);
        assert!(take_whole(&whole));
        assert!(take_whole(&whole));
        assert!(!take_whole(&whole));
    }

    #[test]
    fn the_maps_hold_whole_blocks() {
        assert_eq!(geometry(3 * BLOCK + 0x100, 2 * BLOCK), (3 * BLOCK, 3));
        assert_eq!(geometry(3 * BLOCK, 2 * BLOCK), (3 * BLOCK, 2));
        assert_eq!(geometry(3 * BLOCK, 1), (3 * BLOCK, 1));
    }

    #[test]
    fn writers_fill_the_table_once_each() {
        // (Addresses no other test of this module counts.)
        count_writer(0x7f00_0000_1234, 0, false, false);
        count_writer(0x7f00_0000_1234, 0x7f00_0000_9abc, true, true);
        count_writer(0x7f00_0000_5678, 0, false, false);
        let n = |rip: usize| WRITER_AT.iter().zip(&WRITER_N).find(|(at, _)| at.load(Relaxed) == rip).map(|(_, n)| n.load(Relaxed));
        assert_eq!(n(0x7f00_0000_1234), Some(2));
        assert_eq!(n(0x7f00_0000_5678), Some(1));
        let from = |rip: usize| WRITER_AT.iter().zip(&WRITER_FROM).find(|(at, _)| at.load(Relaxed) == rip).map(|(_, f)| f.load(Relaxed));
        assert_eq!(from(0x7f00_0000_1234), Some(0x7f00_0000_9abc));
        assert_eq!(from(0x7f00_0000_5678), Some(0));
        let owned = |rip: usize| WRITER_AT.iter().zip(&WRITER_OWNED).find(|(at, _)| at.load(Relaxed) == rip).map(|(_, o)| o.load(Relaxed));
        assert_eq!(owned(0x7f00_0000_1234), Some(1));
        assert_eq!(owned(0x7f00_0000_5678), Some(0));
        let untold = |rip: usize| WRITER_AT.iter().zip(&WRITER_UNTOLD).find(|(at, _)| at.load(Relaxed) == rip).map(|(_, u)| u.load(Relaxed));
        assert_eq!(untold(0x7f00_0000_1234), Some(1));
        assert_eq!(untold(0x7f00_0000_5678), Some(0));
    }

    #[test]
    fn marks_are_taken_once_a_bit_a_part() {
        let words = [AtomicU64::new(0), AtomicU64::new(0)];
        // Parts 0, 7 and 9 marked as the stubs mark: a byte each.
        words[0].store(u64::from_le_bytes([1, 0, 0, 0, 0, 0, 0, 1]), Relaxed);
        words[1].store(u64::from_le_bytes([0, 1, 0, 0, 0, 0, 0, 0]), Relaxed);
        assert_eq!(peek_marks(&words), 1 | 1 << 7 | 1 << 9);
        assert_eq!(take_marks(&words), 1 | 1 << 7 | 1 << 9);
        assert_eq!(take_marks(&words), 0);
        assert_eq!(peek_marks(&words), 0);
        assert!(words.iter().all(|w| w.load(Relaxed) == 0));
    }
}
