//! The title's heap born write-watched (`VICTORY_RHI_PORT`, on NVIDIA
//! only; see `victory_gpu::rhi_port` for why).
//!
//! A part of a placeholder the title split, asked for with the console's GPU
//! bits (the heap's five regions, and other pools split the same way), is
//! given private memory with the host's write watch when the title maps its
//! physical pages there, in place of a view of them: their bytes are copied
//! in, and the kernel then tells the GPU side what the title wrote, with no
//! guard. The pages' section keeps what they held at the mapping; the title
//! sees and writes the private memory. So:
//!
//! - an unmapping copies the bytes back to the pages and frees the memory
//!   (the title unmaps what it no longer touches, as on the console);
//! - before the pages are mapped at another address too, the part is given
//!   back to a view of them, so both addresses show the same bytes
//!   (`victory_gpu::title_memory_giving_back`: made read-only, copied out,
//!   freed, the view mapped; an access in between waits and is made again);
//! - a write of DirectStorage's to the pages is made to the private memory
//!   too ([`mirror`]), and none decodes in place there ([`shown_private`]).
//!
//! A part given back for another address, or remapped more than
//! [`MOST_UNMAPS`] times (a streaming pool, not the heap), stays a view from
//! then on. Off: nothing here is reached ([`victory_gpu::private_heap`]).

use super::{
    GetCurrentProcess, MEM_COMMIT, MEM_PRESERVE_PLACEHOLDER, MEM_RELEASE, MEM_REPLACE_PLACEHOLDER,
    MEM_RESERVE, MEM_WRITE_WATCH, PAGE, PAGE_READWRITE, Physical, SHOWN, Slice, View, VirtualAlloc2,
    VirtualFree, c_void, on_wine, show, split,
};
use std::collections::BTreeMap;
use std::sync::Mutex;
use victory_gpu::Private;

/// Whether parts are given write-watched memory: the switch (or a test).
fn on() -> bool {
    #[cfg(test)]
    if FORCED.get() {
        return true;
    }
    victory_gpu::private_heap()
}

#[cfg(test)]
thread_local! {
    /// [`on`] for this thread's calls.
    static FORCED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A split part that may be given write-watched memory.
struct Piece {
    end: usize,
    /// Its mappings unmapped so far.
    unmaps: u32,
    /// Given back for another address: a view from now on.
    refused: bool,
}

/// After this many unmappings a part stays a view: it is remapped as a pool
/// is, and each mapping would copy its pages in and out.
const MOST_UNMAPS: u32 = 4;

static PIECES: Mutex<BTreeMap<usize, Piece>> = Mutex::new(BTreeMap::new());

/// The console's protection bits above the host's: the GPU's.
const GPU_BITS: u32 = !0x1ff;

/// The title asked for `[base, base + size)`, a part of a placeholder it
/// split, with protection `asked`.
pub(super) fn piece_asked(base: usize, size: usize, asked: u32) {
    if size == 0 || asked & GPU_BITS == 0 || on_wine() || !on() {
        return;
    }
    PIECES.lock().unwrap_or_else(|e| e.into_inner()).insert(base, Piece { end: base + size, unmaps: 0, refused: false });
}

/// The part that holds `[base, base + len)` whole and may be given
/// write-watched memory: its start.
fn piece_of(base: usize, len: usize) -> Option<usize> {
    let pieces = PIECES.lock().unwrap_or_else(|e| e.into_inner());
    let (&start, piece) = pieces.range(..=base).next_back()?;
    (piece.end >= base + len && !piece.refused && piece.unmaps < MOST_UNMAPS).then_some(start)
}

/// Notes of the part holding `at`: an unmapping, or a giving back for
/// another address.
fn piece_note(at: usize, refuse: bool) {
    let mut pieces = PIECES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, piece)) = pieces.range_mut(..=at).next_back().filter(|(_, p)| p.end > at) {
        piece.unmaps += 1;
        piece.refused |= refuse;
    }
}

/// The `n` pages from `slice` on, one at a time.
fn pages_of(slice: &Slice, n: usize) -> impl Iterator<Item = Slice> + '_ {
    (0..n).map(move |k| Slice { section: slice.section.clone(), index: slice.index + k })
}

/// Copies `len` bytes between `at` and the pages from `slice` on: into the
/// pages (`out`), or from them. False if the host gave no view of them.
fn copy_pages(at: usize, len: usize, slice: &Slice, out: bool) -> bool {
    let n = len / PAGE;
    let mut own = None;
    let pages = match slice.section.window(slice.index, n) {
        Some(window) => window,
        None => match View::map(slice, n) {
            Some(mut view) => {
                let p = view.bytes().as_mut_ptr() as usize;
                own = Some(view);
                p
            }
            None => return false,
        },
    };
    let (from, to) = if out { (at, pages) } else { (pages, at) };
    // SAFETY: `len` committed bytes at both: the part (ours, read-write or
    // read-only to the title while it is given back) and the pages' view.
    unsafe { std::ptr::copy_nonoverlapping(from as *const u8, to as *mut u8, len) };
    drop(own);
    true
}

/// Maps the pages from `slice` on at `[base, base + len)` as write-watched
/// memory, if the part there may be and no page is shown elsewhere now.
/// `own`: the placeholder at `base` is `len` long already. Whether it did:
/// if not, nothing changed but a split of the placeholder.
pub(super) fn try_map(physical: &mut Physical, base: usize, len: usize, slice: &Slice, own: bool) -> bool {
    if !on() || piece_of(base, len).is_none() {
        return false;
    }
    {
        let shown = SHOWN.read().unwrap_or_else(|e| e.into_inner());
        if pages_of(slice, len / PAGE).any(|page| !shown.at(&page).is_empty()) {
            return false;
        }
    }
    if !own {
        split(base, len);
    }
    // SAFETY: replaces the placeholder `[base, base + len)` with memory of
    // our own; nothing else is there.
    let at = unsafe {
        VirtualAlloc2(
            GetCurrentProcess(),
            base as *const c_void,
            len,
            MEM_RESERVE | MEM_COMMIT | MEM_REPLACE_PLACEHOLDER | MEM_WRITE_WATCH,
            PAGE_READWRITE,
            std::ptr::null_mut(),
            0,
        )
    } as usize;
    if at != base {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::warn!(
                address = format_args!("{base:#x}"),
                len,
                error = %std::io::Error::last_os_error(),
                "write-watched memory refused in place of a view (VICTORY_RHI_PORT): views as before"
            );
        });
        return false;
    }
    if !copy_pages(base, len, slice, false) {
        // SAFETY: ours, back to a placeholder.
        unsafe { VirtualFree(base as *mut c_void, len, MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER) };
        return false;
    }
    physical.private.insert(base);
    victory_gpu::title_memory_private(base, len, Private::Made);
    true
}

/// The title unmaps the write-watched part at `at` (`len` bytes, showing the
/// pages from `slice` on): its bytes back to the pages, and the memory
/// back to a placeholder. Whether `at` was such a part (else it is a view,
/// for the caller to unmap).
pub(super) fn unmap(physical: &mut Physical, at: usize, len: usize, slice: &Slice) -> bool {
    if !physical.private.remove(&at) {
        return false;
    }
    // (The card may read it in place: not after this, `victory_gpu`'s pulls.)
    victory_gpu::title_memory_private_leaving(at, len);
    copy_pages(at, len, slice, true);
    // SAFETY: memory of ours; it becomes a placeholder again.
    unsafe { VirtualFree(at as *mut c_void, len, MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER) };
    piece_note(at, false);
    victory_gpu::title_memory_private(at, len, Private::Unmapped);
    true
}

/// Before the pages from `slice` on (`n`) are mapped at another address:
/// every write-watched part that shows any of them is given back to a view
/// of its pages. Whether any page was shown elsewhere.
pub(super) fn before_alias(physical: &mut Physical, slice: &Slice, n: usize) -> bool {
    // (Off: nothing looked at; the title's mappings are many.)
    if !on() {
        return false;
    }
    let shown: Vec<usize> = {
        let s = SHOWN.read().unwrap_or_else(|e| e.into_inner());
        pages_of(slice, n).flat_map(|page| s.at(&page)).map(|(at, _)| at).collect()
    };
    if shown.is_empty() || physical.private.is_empty() {
        return !shown.is_empty();
    }
    let mut parts: Vec<usize> = shown
        .iter()
        .filter_map(|&at| {
            let (&base, (size, _)) = physical.views.range(..=at).next_back()?;
            (at < base + size && physical.private.contains(&base)).then_some(base)
        })
        .collect();
    parts.sort_unstable();
    parts.dedup();
    for base in parts {
        give_back(physical, base, Private::Aliased);
    }
    true
}

/// Gives the write-watched part at `base` back to a view of its pages,
/// with no write of the title's lost (`victory_gpu::title_memory_giving_back`).
fn give_back(physical: &mut Physical, base: usize, why: Private) {
    let Some((len, slice)) = physical.views.get(&base).cloned() else {
        return;
    };
    if !physical.private.remove(&base) {
        return;
    }
    // (The card may read it in place: not after this, `victory_gpu`'s pulls.)
    victory_gpu::title_memory_private_leaving(base, len);
    victory_gpu::title_memory_giving_back(base, len, || {
        use windows_sys::Win32::System::Memory::{PAGE_READONLY, VirtualProtect};
        let mut was = 0;
        // SAFETY: memory of ours: the title's writes fault from now on, and
        // wait for the view.
        unsafe { VirtualProtect(base as *const c_void, len, PAGE_READONLY, &mut was) };
        copy_pages(base, len, &slice, true);
        // SAFETY: memory of ours; it becomes a placeholder, the view's.
        unsafe { VirtualFree(base as *mut c_void, len, MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER) };
        if !show(base, len, &slice, true) {
            tracing::error!(address = format_args!("{base:#x}"), len, "write-watched title memory given back, and no view could be mapped there");
        }
    });
    piece_note(base, true);
    victory_gpu::title_memory_private(base, len, why);
    // A view now: new to the GPU side, as a mapping is.
    victory_gpu::title_memory_remapped(base, len);
    victory_gpu::title_memory_view(base, len, slice.section.handle as usize, (slice.index * PAGE) as u64);
}

/// The write-watched addresses that show the pages from `slice` on (`n`):
/// (address, page from the first). Empty when there are none (the usual).
fn shown_private(slice: &Slice, n: usize) -> Vec<(usize, usize)> {
    if !on() {
        return Vec::new();
    }
    let physical_private = PRIVATE_AT.read().unwrap_or_else(|e| e.into_inner());
    if physical_private.is_empty() {
        return Vec::new();
    }
    let s = SHOWN.read().unwrap_or_else(|e| e.into_inner());
    let mut out = Vec::new();
    for (k, page) in pages_of(slice, n).enumerate() {
        for (at, _) in s.at(&page) {
            if physical_private.range(..=at).next_back().is_some_and(|(_, &end)| at < end) {
                out.push((at, k));
            }
        }
    }
    out
}

/// The write-watched parts, start to end, for those who do not hold the
/// views' lock (DirectStorage's writes): kept with [`Physical::private`].
static PRIVATE_AT: std::sync::RwLock<BTreeMap<usize, usize>> = std::sync::RwLock::new(BTreeMap::new());

/// Keeps [`PRIVATE_AT`] as [`Physical::private`] says.
pub(super) fn sync_private(physical: &Physical) {
    if !on() {
        return;
    }
    let now: BTreeMap<usize, usize> =
        physical.private.iter().filter_map(|&at| physical.views.get(&at).map(|(len, _)| (at, at + len))).collect();
    *PRIVATE_AT.write().unwrap_or_else(|e| e.into_inner()) = now;
}

/// Whether DirectStorage may decode in place into the pages from `slice`
/// on (`n`): not if a write-watched part shows any (the part would not
/// see it).
pub(super) fn may_decode_in_place(slice: &Slice, n: usize) -> bool {
    shown_private(slice, n).is_empty()
}

/// DirectStorage wrote `data` into the pages from `slice` on, from byte
/// `within` of the first: the same bytes into every write-watched part that
/// shows them (which the title reads, not the pages).
pub(super) fn mirror(slice: &Slice, n: usize, within: usize, data: &[u8]) {
    for (at, k) in shown_private(slice, n) {
        // The bytes of page `k`: [k * PAGE, (k + 1) * PAGE) of the run, less
        // `within` from its start.
        let (page_from, page_to) = ((k * PAGE).max(within), ((k + 1) * PAGE).min(within + data.len()));
        if page_from >= page_to {
            continue;
        }
        let (src, dst) = (page_from - within, at + page_from - k * PAGE);
        // SAFETY: write-watched memory of ours the title sees; its writes
        // to the same bytes race as on the console.
        unsafe { std::ptr::copy_nonoverlapping(data[src..].as_ptr(), dst as *mut u8, page_to - page_from) };
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        MEM_REPLACE_PLACEHOLDER, MEM_RESERVE, PAGE, PAGES_64K, XMemAllocatePhysicalPages,
        XMemFreePhysicalPages, XMemMapPhysicalPages, XMemVirtualAlloc, c_void, physical, write_physical,
    };
    use super::FORCED;

    fn allocate(n: usize) -> Vec<usize> {
        let (mut pages, mut given) = (vec![0; n], n);
        assert_eq!(XMemAllocatePhysicalPages(0, &mut given, pages.as_mut_ptr()), 1);
        assert_eq!(given, n);
        pages
    }

    /// The host's type of the memory at `at`.
    fn kind(at: *mut c_void) -> u32 {
        use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
        // SAFETY: plain data filled in by the query.
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: a valid out pointer of the right size.
        assert_ne!(unsafe { VirtualQuery(at, &mut info, size_of_val(&info)) }, 0);
        info.Type
    }

    /// Pages written in the kernel's books at `[at, at + len)` since the
    /// last look (and reset).
    fn watched(at: *mut c_void, len: usize) -> Option<usize> {
        use windows_sys::Win32::System::Memory::GetWriteWatch;
        let mut found = vec![std::ptr::null_mut::<c_void>(); len / 4096];
        let (mut n, mut granularity) = (found.len(), 0);
        // SAFETY: the answer buffer holds `n` entries.
        let failed = unsafe { GetWriteWatch(1, at, len, found.as_mut_ptr(), &mut n, &mut granularity) } != 0;
        (!failed).then_some(n)
    }

    const PRIVATE: u32 = 0x2_0000;
    const MAPPED: u32 = 0x4_0000;

    /// A split part of the console's GPU memory takes its pages as
    /// write-watched memory with their bytes; unmapped, the bytes go back to
    /// the pages; mapped at another address too, the part becomes a view
    /// first and both addresses show the same bytes.
    #[test]
    fn a_split_part_is_write_watched_and_keeps_its_pages_bytes() {
        FORCED.set(true);
        let pages = allocate(2);
        assert!(write_physical(&pages, 8, &[0x5a; 16]));
        let a = XMemVirtualAlloc(std::ptr::null_mut(), 8 * PAGE, MEM_RESERVE | PAGES_64K, 0, 0x04);
        assert!(!a.is_null());
        // The title's split part, asked for with the GPU's bits.
        assert_eq!(XMemVirtualAlloc(a, 4 * PAGE, MEM_RESERVE | MEM_REPLACE_PLACEHOLDER | PAGES_64K, 0, 0x2004), a);
        assert_eq!(XMemMapPhysicalPages(a, 2, pages.as_ptr()), a);
        assert_eq!(kind(a), PRIVATE);
        assert!(physical().private.contains(&(a as usize)));
        let at = a.cast::<u8>();
        // SAFETY: mapped read-write, two pages.
        unsafe {
            assert_eq!(at.add(8).read(), 0x5a);
            watched(a, 2 * PAGE).expect("watched");
            at.add(PAGE + 100).write(0x77);
        }
        assert_eq!(watched(a, 2 * PAGE), Some(1));
        // DirectStorage writes the second page: the part shows it.
        assert!(write_physical(&pages[1..], 200, &[0x33; 4]));
        // SAFETY: as above.
        assert_eq!(unsafe { at.add(PAGE + 200).read() }, 0x33);
        // The first page mapped at another address (outside the part): the
        // part is a view first, with what the title wrote.
        let b = a.wrapping_byte_add(6 * PAGE);
        assert_eq!(XMemMapPhysicalPages(b, 1, pages.as_ptr()), b);
        assert_eq!(kind(a), MAPPED);
        assert!(!physical().private.contains(&(a as usize)));
        // SAFETY: both mapped read-write.
        unsafe {
            assert_eq!(b.cast::<u8>().add(8).read(), 0x5a);
            at.add(16).write(0x11);
            assert_eq!(b.cast::<u8>().add(16).read(), 0x11);
            assert_eq!(at.add(PAGE + 100).read(), 0x77);
        }
        assert_eq!(XMemMapPhysicalPages(b, 1, std::ptr::null()), b);
        assert_eq!(XMemMapPhysicalPages(a, 2, std::ptr::null()), a);
        assert_eq!(XMemFreePhysicalPages(2, pages.as_ptr()), 1);
        FORCED.set(false);
    }

    #[test]
    fn unmapped_write_watched_memory_leaves_its_bytes_in_the_pages() {
        FORCED.set(true);
        let pages = allocate(1);
        let a = XMemVirtualAlloc(std::ptr::null_mut(), 4 * PAGE, MEM_RESERVE | PAGES_64K, 0, 0x04);
        assert!(!a.is_null());
        assert_eq!(XMemVirtualAlloc(a, 2 * PAGE, MEM_RESERVE | MEM_REPLACE_PLACEHOLDER | PAGES_64K, 0, 0x2404), a);
        assert_eq!(XMemMapPhysicalPages(a, 1, pages.as_ptr()), a);
        assert_eq!(kind(a), PRIVATE);
        // SAFETY: mapped read-write.
        unsafe { a.cast::<u64>().add(3).write(0xfeed) };
        assert_eq!(XMemMapPhysicalPages(a, 1, std::ptr::null()), a);
        // Mapped again outside any part: a view, with the bytes.
        let c = a.wrapping_byte_add(3 * PAGE);
        assert_eq!(XMemMapPhysicalPages(c, 1, pages.as_ptr()), c);
        assert_eq!(kind(c), MAPPED);
        // SAFETY: mapped read-write.
        assert_eq!(unsafe { c.cast::<u64>().add(3).read() }, 0xfeed);
        assert_eq!(XMemMapPhysicalPages(c, 1, std::ptr::null()), c);
        assert_eq!(XMemFreePhysicalPages(1, pages.as_ptr()), 1);
        FORCED.set(false);
    }

    #[test]
    fn a_part_shows_its_pages_in_both_ways() {
        // A run of three pages, the second written by DirectStorage from
        // 100 bytes before its start: what lands where.
        let within = PAGE - 100;
        let data = vec![7u8; 300];
        let k = 1;
        let (page_from, page_to) = ((k * PAGE).max(within), ((k + 1) * PAGE).min(within + data.len()));
        assert_eq!((page_from - within, page_to - page_from), (100, 200));
        assert_eq!(page_from - k * PAGE, 0);
    }
}
