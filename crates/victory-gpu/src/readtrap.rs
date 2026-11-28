//! Who reads the title memory of a copy whose shader writes are landed
//! there every frame (`VICTORY_READ_TRAP_LEN=<bytes>`; off, a diagnostic).
//!
//! Run 124 (`[joincl-1129]`): one copy in the card's memory, 21 MB, was
//! fetched whole every frame and landed in title memory, some 27 ms a frame
//! of the landing threads' time, and nothing of it went up after the first
//! frames: the title does not write it. Whether the title's CPU reads it
//! decides whether the landing may be left out, and the write watch cannot
//! tell (it sees writes only).
//!
//! With the switch, the title memory of copies in the card's memory of
//! exactly that many bytes gets guard pages (`PAGE_GUARD`), one 4 KiB page
//! in `VICTORY_READ_TRAP_EVERY` (16 if not given: one in each 64 KiB), after
//! each landing through the copy and once more after the next refresh of it
//! (whose look at what was landed reads the pages). The first access to such
//! a page, by anyone, is a guard fault: the system has taken the guard off
//! by then, [`caught`] counts it by instruction and thread, and the access
//! goes on. Ours are the landing's merge and the refresh's look (their
//! threads and our module say so in the line); any other read is the
//! title's.
//!
//! Costs: an exception for each armed page touched (some microseconds), and
//! a query and a protection change for each page armed. Only committed
//! read-write pages are armed, of a copy's first 256 MiB, of at most
//! [`RANGES`] copies; a copy stays known to the end, so a guard page still
//! armed when its copy goes is taken here all the same. A system call given
//! an armed page (a file read into it) fails where it would have faulted.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

/// The kernel's page.
const PAGE: usize = 4096;
/// Copies the trap knows at most.
const RANGES: usize = 4;
/// Words of page bits per copy: 256 MiB of 4 KiB pages.
const WORDS: usize = 1024;
/// Places faults are said to come from, at most.
const SITES: usize = 256;

/// The copies' title memory: start (0: no copy) and bytes.
static START: [AtomicUsize; RANGES] = [const { AtomicUsize::new(0) }; RANGES];
static BYTES: [AtomicUsize; RANGES] = [const { AtomicUsize::new(0) }; RANGES];
/// Per copy, a bit per page guarded by us and not touched since.
static ARMED: [[AtomicU64; WORDS]; RANGES] = [const { [const { AtomicU64::new(0) }; WORDS] }; RANGES];
/// Per copy: a landing armed it since a refresh last did.
static LANDED: [AtomicBool; RANGES] = [const { AtomicBool::new(false) }; RANGES];
/// Whether a page was ever armed (the handler looks no further before).
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Since the last frame-rate line: armings, pages armed, faults caught
/// (reads, writes, others), those of them in our own copies
/// (`crate::safecopy`), and those no room was left to place.
static COUNTS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];
const ARMINGS: usize = 0;
const PAGES: usize = 1;
const READS: usize = 2;
const WRITES: usize = 3;
const OTHERS: usize = 4;
const OURS: usize = 5;
const UNPLACED: usize = 6;

/// Where faults came from, since the start: the instruction; the thread and
/// what it did (`thread << 8 | 0x80 | ours << 4 | kind`); how many.
static SITE_AT: [AtomicUsize; SITES] = [const { AtomicUsize::new(0) }; SITES];
static SITE_WHO: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
static SITE_COUNT: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];

/// The size in bytes of the copies the trap is for (`VICTORY_READ_TRAP_LEN`;
/// unset or 0: off). It needs our copies of title memory to be our own
/// (`VICTORY_SAFE_COPY`, on by default): through the kernel an armed page
/// fails them.
fn trap_len() -> Option<u64> {
    static LEN: OnceLock<Option<u64>> = OnceLock::new();
    *LEN.get_or_init(|| {
        let len = std::env::var("VICTORY_READ_TRAP_LEN").ok().and_then(|v| v.trim().parse::<u64>().ok()).filter(|&n| n > 0)?;
        if !crate::safecopy::on() {
            tracing::warn!("VICTORY_READ_TRAP_LEN is left unused: our copies of title memory go through the kernel (VICTORY_SAFE_COPY=0)");
            return None;
        }
        tracing::info!(len, every = every(), "read trap: copies in the card's memory of this many bytes get guard pages after each landing");
        Some(len)
    })
}

/// One page in this many of a copy is armed (`VICTORY_READ_TRAP_EVERY`, 16
/// if not given: one in each 64 KiB; 1: every page).
fn every() -> usize {
    static EVERY: OnceLock<usize> = OnceLock::new();
    *EVERY.get_or_init(|| std::env::var("VICTORY_READ_TRAP_EVERY").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(16usize).max(1))
}

/// Whether a copy of `len` bytes is one the trap is for.
pub(crate) fn wanted(len: u64) -> bool {
    trap_len() == Some(len)
}

/// The copy's slot, if it has one.
fn find(start: usize, len: usize) -> Option<usize> {
    (0..RANGES).find(|&r| START[r].load(Ordering::Acquire) == start && BYTES[r].load(Ordering::Acquire) == len)
}

/// The copy's slot, taken if it has none (`None`: none left).
fn slot(start: usize, len: usize) -> Option<usize> {
    if let Some(r) = find(start, len) {
        return Some(r);
    }
    for r in 0..RANGES {
        if START[r].compare_exchange(0, start, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            BYTES[r].store(len, Ordering::Release);
            return Some(r);
        }
    }
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Ordering::Relaxed) {
        tracing::warn!(start = format_args!("{start:#x}"), len, "read trap: no room for another copy, left unguarded");
    }
    None
}

/// After a landing through the copy at `start`: its pages are armed, before
/// the title is told the card is done.
pub(crate) fn landed(start: u64, len: u64) {
    if !wanted(len) {
        return;
    }
    if let Some(r) = slot(start as usize, len as usize) {
        arm(r, start as usize, len as usize);
        LANDED[r].store(true, Ordering::Release);
    }
}

/// Arms the copy again when dropped, if a landing armed it since a refresh
/// last did ([`Refresh::of`]).
pub(crate) struct Refresh(usize, usize, usize);

impl Refresh {
    /// For a refresh of the copy at `start`, held until it is done.
    pub(crate) fn of(start: u64, len: u64) -> Option<Refresh> {
        if !wanted(len) {
            return None;
        }
        find(start as usize, len as usize).map(|r| Refresh(r, start as usize, len as usize))
    }
}

impl Drop for Refresh {
    fn drop(&mut self) {
        if LANDED[self.0].swap(false, Ordering::AcqRel) {
            arm(self.0, self.1, self.2);
        }
    }
}

/// Guards the copy's pages that are committed, read-write and not armed yet.
fn arm(r: usize, start: usize, len: usize) {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_READWRITE, VirtualProtect, VirtualQuery,
    };
    ACTIVE.store(true, Ordering::Release);
    let pages = (len / PAGE).min(WORDS * 64);
    let mut armed = 0u64;
    for page in (0..pages).step_by(every()) {
        let at = start + page * PAGE;
        let (word, bit) = (&ARMED[r][page / 64], 1u64 << (page % 64));
        // SAFETY: plain data filled in by the query.
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: a valid out pointer of the right size.
        if unsafe { VirtualQuery(at as *const _, &mut info, size_of_val(&info)) } == 0 || info.State != MEM_COMMIT {
            word.fetch_and(!bit, Ordering::AcqRel);
            continue;
        }
        if info.Protect == PAGE_READWRITE | PAGE_GUARD && word.load(Ordering::Acquire) & bit != 0 {
            // Still armed.
            continue;
        }
        if info.Protect != PAGE_READWRITE {
            // Not ours to guard (another guard, or another protection).
            word.fetch_and(!bit, Ordering::AcqRel);
            continue;
        }
        // The bit first: a fault right after the change finds it.
        word.fetch_or(bit, Ordering::AcqRel);
        let mut old = 0;
        // SAFETY: a committed read-write page of title memory; only the
        // guard flag is added, which the first access takes off again.
        if unsafe { VirtualProtect(at as *const _, PAGE, PAGE_READWRITE | PAGE_GUARD, &mut old) } == 0 {
            word.fetch_and(!bit, Ordering::AcqRel);
            continue;
        }
        armed += 1;
    }
    COUNTS[ARMINGS].fetch_add(1, Ordering::Relaxed);
    COUNTS[PAGES].fetch_add(armed, Ordering::Relaxed);
}

/// From the fault handler (`crate::watch`): a guard page fault at `at` by
/// the instruction at `rip` (`kind` as the system gives it: 0 a read, 1 a
/// write, 8 a run), `ours` if in one of our copies. Whether the page was one
/// this trap armed; then it is counted, and the access may go on (the
/// system took the guard off). Allocates nothing and takes no lock.
pub(crate) fn caught(at: usize, kind: usize, rip: usize, ours: bool) -> bool {
    if !ACTIVE.load(Ordering::Acquire) {
        return false;
    }
    let mut hit = false;
    for r in 0..RANGES {
        let start = START[r].load(Ordering::Acquire);
        if start == 0 || at < start || (at - start) / PAGE >= WORDS * 64 {
            continue;
        }
        let page = (at - start) / PAGE;
        let bit = 1u64 << (page % 64);
        if ARMED[r][page / 64].fetch_and(!bit, Ordering::AcqRel) & bit != 0 {
            hit = true;
        }
    }
    if !hit {
        return false;
    }
    let kind = match kind {
        0 => 0u64,
        1 => 1,
        _ => 2,
    };
    COUNTS[[READS, WRITES, OTHERS][kind as usize]].fetch_add(1, Ordering::Relaxed);
    if ours {
        COUNTS[OURS].fetch_add(1, Ordering::Relaxed);
    }
    // SAFETY: a plain query.
    let thread = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
    note(rip, u64::from(thread) << 8 | 0x80 | u64::from(ours) << 4 | kind);
    true
}

/// Counts a fault of `who` at instruction `rip` in [`SITE_COUNT`].
fn note(rip: usize, who: u64) {
    let mut i = (rip ^ (rip >> 17) ^ (who as usize).wrapping_mul(0x9e37_79b9)) % SITES;
    for _ in 0..16 {
        let mut at = SITE_AT[i].load(Ordering::Acquire);
        if at == 0 {
            at = match SITE_AT[i].compare_exchange(0, rip, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => rip,
                Err(now) => now,
            };
        }
        if at == rip {
            let mut was = SITE_WHO[i].load(Ordering::Acquire);
            if was == 0 {
                was = match SITE_WHO[i].compare_exchange(0, who, Ordering::AcqRel, Ordering::Acquire) {
                    Ok(_) => who,
                    Err(now) => now,
                };
            }
            if was == who {
                SITE_COUNT[i].fetch_add(1, Ordering::Relaxed);
                return;
            }
        }
        i = (i + 1) % SITES;
    }
    COUNTS[UNPLACED].fetch_add(1, Ordering::Relaxed);
}

/// The module holding `address` and where in it, or the address alone.
fn place(address: usize) -> String {
    use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
        GetModuleHandleExW,
    };
    let mut module = std::ptr::null_mut();
    let mut path = [0u16; 260];
    // SAFETY: an address, no name; plain queries into buffers of their size.
    unsafe {
        let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        if GetModuleHandleExW(flags, address as *const u16, &mut module) == 0 {
            return format!("{address:#x}");
        }
        let len = GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) as usize;
        let path = String::from_utf16_lossy(&path[..len]);
        let file = path.rsplit('\\').next().unwrap_or("?").to_string();
        format!("{file}+{:#x}", address - module as usize)
    }
}

/// The thread's name, if it has one and is still there.
fn thread_name(thread: u32) -> String {
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree};
    use windows_sys::Win32::System::Threading::{GetThreadDescription, OpenThread, THREAD_QUERY_LIMITED_INFORMATION};
    // SAFETY: a handle opened and closed here; the name is the system's,
    // freed as asked.
    unsafe {
        let handle = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, thread);
        if handle.is_null() {
            return "?".into();
        }
        let mut name = std::ptr::null_mut();
        let mut text = String::new();
        if GetThreadDescription(handle, &mut name) >= 0 && !name.is_null() {
            let len = (0..).take_while(|&i| *name.add(i) != 0).count();
            text = String::from_utf16_lossy(std::slice::from_raw_parts(name, len));
            LocalFree(name.cast());
        }
        CloseHandle(handle);
        if text.is_empty() { "no name".into() } else { text }
    }
}

/// For the frame-rate line: what the trap armed and caught, per frame, and
/// where the faults since the last line came from.
pub(crate) fn log(frames: f64) {
    let Some(len) = trap_len() else { return };
    let c: Vec<u64> = COUNTS.iter().map(|c| c.swap(0, Ordering::Relaxed)).collect();
    if c[ARMINGS] == 0 && c[READS] + c[WRITES] + c[OTHERS] == 0 {
        return;
    }
    /// Counts at the last line, and the names of threads seen.
    static SAID: Mutex<(Vec<u64>, Vec<(u32, String)>)> = Mutex::new((Vec::new(), Vec::new()));
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    let (counts, names) = &mut *said;
    counts.resize(SITES, 0);
    let mut grew: Vec<(u64, usize, u64)> = Vec::new();
    for i in 0..SITES {
        let n = SITE_COUNT[i].load(Ordering::Relaxed);
        if n > counts[i] {
            grew.push((n - counts[i], SITE_AT[i].load(Ordering::Relaxed), SITE_WHO[i].load(Ordering::Relaxed)));
            counts[i] = n;
        }
    }
    grew.sort_unstable_by_key(|g| std::cmp::Reverse(g.0));
    let places: Vec<String> = grew
        .iter()
        .take(12)
        .map(|&(n, rip, who)| {
            let thread = (who >> 8) as u32;
            let name = match names.iter().find(|(t, _)| *t == thread) {
                Some((_, name)) => name.clone(),
                None => {
                    let name = thread_name(thread);
                    names.push((thread, name.clone()));
                    name
                }
            };
            let kind = ["read", "write", "other"][(who & 3).min(2) as usize];
            let ours = if who & 0x10 != 0 { ", in our copy" } else { "" };
            format!("{n} {kind} at {} by thread {thread} ({name}){ours}", place(rip))
        })
        .collect();
    let per = |i: usize| c[i] as f64 / frames;
    tracing::info!(
        "read trap (VICTORY_READ_TRAP_LEN={len}, one page in {}): per frame {:.1} armings of {:.0} pages; caught {:.1} reads, \
         {:.1} writes, {:.1} others, {:.1} of them in our own copies, {:.1} not placed; since the last line: {}",
        every(),
        per(ARMINGS),
        per(PAGES),
        per(READS),
        per(WRITES),
        per(OTHERS),
        per(OURS),
        per(UNPLACED),
        if places.is_empty() { "none".to_string() } else { places.join("; ") },
    );
}
