//! The frame allocator's journal (`VICTORY_ALLOC_JOURNAL`, read in
//! `victory-gpu`'s `port_alloc`): the title's frame allocator tells the
//! layer each piece of memory it hands out.
//!
//! What the title does (game_scarlett_master.exe 1.0.2.1, image offsets):
//! the allocator's memory is the placed shader-visible view heap (renderer
//! port #2's heap, `descriptor_sites`), and two bump routines hand it out:
//! +0x4d9d9a0 (size `edx`, alignment `r8d`) and +0x4e3cc00 (size `edx`, 16
//! bytes). Each returns the piece's first byte in `rax` (0 when the chunk is
//! full: the caller takes a new chunk and asks again through the same
//! entry), lowers the cursor at `[rcx+0x90]` and the bytes left at
//! `[rcx+0x98]`, reads no stack argument and leaves `rcx` as it was. Three
//! stubs of 12 bytes, each followed by 4 bytes of `int3`, enter them: `add
//! rcx` (the allocator's place in its context) and a jump. No other rel32
//! call or jump reaches either routine, and the only other code that reads
//! the allocator's base global is its own helpers and fillers (a search of
//! `.text` for both); an inlined bump that never reads it would escape, and
//! the check counts what it writes as missed.
//!
//! Each stub becomes a jump to code of ours that does the stub's `add`,
//! calls the routine, and, if a piece was handed out, calls the layer's
//! function with it (`rcx` its first byte, `edx` its size, `r8d` the
//! entry's number in [`SITES`]), then returns to the stub's caller. Every
//! register but `rax` comes back as the routine left it, `xmm0`-`xmm5`
//! too; the flags do not (the routine's caller reads none after a call).
//!
//! One more writer is the allocator's own (run 100-allocj2: the busiest late
//! or missed first writer, 29,080 since the start): when the main
//! allocator takes a new chunk (+0x4e9b480), the chunk's last 24 bytes
//! become its node (next, owner, the owner's fence value), written through
//! `r14` outside every piece handed out. Its first two stores ([`NODES`])
//! become a jump to code of ours that tells the layer of the node's 24 bytes
//! (as entry `SITES.len()`, with the chunk's first byte, `rax` there, in
//! `r9`) before doing them, every register put back.
//!
//! Each stub's 16 bytes and its routine's first instruction, and the node
//! store's window, are compared before anything is written; a site whose
//! bytes differ is left alone and said so (another build of the title).

pub use crate::descriptor_sites::Hooked;

/// An entry of the allocator's to hook: the stub's offset in the image,
/// what it adds to `rcx`, the routine it enters (offset in the image) and
/// that routine's first instruction's bytes.
pub struct Site {
    pub at: usize,
    pub add: u32,
    pub routine: usize,
    pub first: &'static [u8],
}

/// The three entries (game_scarlett_master.exe 1.0.2.1, image offsets), in
/// the order `victory-gpu`'s `port_alloc` names them.
pub const SITES: [Site; 3] = [
    // The main allocator (+0x12780 of its context), any alignment;
    // `mov r10, [rcx+0x90]` first.
    Site { at: 0x4d9d990, add: 0x12780, routine: 0x4d9d9a0, first: &[0x4c, 0x8b, 0x91, 0x90, 0x00, 0x00, 0x00] },
    // The sibling allocator (+0x12300), the same routine.
    Site { at: 0x555df00, add: 0x12300, routine: 0x4d9d9a0, first: &[0x4c, 0x8b, 0x91, 0x90, 0x00, 0x00, 0x00] },
    // The main allocator, 16 bytes (the vertex helper's blocks);
    // `mov r9, [rcx+0x90]` first.
    Site { at: 0x4e3cbf0, add: 0x12780, routine: 0x4e3cc00, first: &[0x4c, 0x8b, 0x89, 0x90, 0x00, 0x00, 0x00] },
];

/// A chunk-node store to hook: the window's offset in the image, the stores'
/// offset in the window and their length, and the window's bytes. The node's
/// first byte is in `r14` (checked as part of the window).
#[derive(Clone, Copy)]
pub struct Node {
    pub window: usize,
    pub store: usize,
    pub len: usize,
    pub bytes: &'static [u8],
}

/// The main allocator's handoff of a new chunk (+0x4e9b480): `lea r14,
/// [r15+rax-0x18]` (the chunk's end less 24), `mov rcx, rbx`, `mov qword
/// [r14], 0` and `mov [r14+8], rbx` (the two stores, 11 bytes, replaced),
/// then a call. The flags are dead there (the next to read them is set
/// after the call), `rsp` is 16-aligned, and nothing jumps inside the stores.
pub const NODES: [Node; 1] = [Node {
    window: 0x4e9b4da,
    store: 8,
    len: 11,
    bytes: &[
        0x4d, 0x8d, 0x74, 0x07, 0xe8, 0x48, 0x89, 0xd9, 0x49, 0xc7, 0x06, 0x00, 0x00, 0x00, 0x00, 0x49, 0x89, 0x5e, 0x08, 0xe8, 0x2e,
        0x00, 0x00, 0x00,
    ],
}];

/// The 16 bytes expected at a stub: `add rcx, add`, `jmp routine`, 4 bytes
/// of `int3`. `None` if the routine is out of a jump's reach.
fn stub_bytes(site: &Site) -> Option<[u8; 16]> {
    let rel = i32::try_from(site.routine as i64 - (site.at as i64 + 12)).ok()?;
    let mut out = [0xcc; 16];
    out[..3].copy_from_slice(&[0x48, 0x81, 0xc1]);
    out[3..7].copy_from_slice(&site.add.to_le_bytes());
    out[7] = 0xe9;
    out[8..12].copy_from_slice(&rel.to_le_bytes());
    Some(out)
}

/// Pushes the volatile registers and saves `xmm0`-`xmm5`, with home space
/// below them for a call: from `rsp` a multiple of 16 to one again (7 pushes
/// and 0x88).
fn save(out: &mut Vec<u8>) {
    // push rax ; push rcx ; push rdx ; push r8 ; push r9 ; push r10 ; push r11
    out.extend([0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53]);
    out.extend([0x48, 0x81, 0xec, 0x88, 0x00, 0x00, 0x00]); // sub rsp, 0x88
    for k in 0..6u8 {
        out.extend([0x0f, 0x11, 0x44 | k << 3, 0x24, 0x20 + 0x10 * k]); // movups [rsp+0x20+16k], xmm<k>
    }
}

/// What [`save`] saved, put back.
fn restore(out: &mut Vec<u8>) {
    for k in 0..6u8 {
        out.extend([0x0f, 0x10, 0x44 | k << 3, 0x24, 0x20 + 0x10 * k]); // movups xmm<k>, [rsp+0x20+16k]
    }
    out.extend([0x48, 0x81, 0xc4, 0x88, 0x00, 0x00, 0x00]); // add rsp, 0x88
    // pop r11 ; pop r10 ; pop r9 ; pop r8 ; pop rdx ; pop rcx ; pop rax
    out.extend([0x41, 0x5b, 0x41, 0x5a, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59, 0x58]);
}

/// `mov r8d, which` ; `mov rax, noted` ; `call rax`.
fn call_noted(out: &mut Vec<u8>, which: u32, noted: usize) {
    out.extend([0x41, 0xb8]);
    out.extend(which.to_le_bytes());
    out.extend([0x48, 0xb8]);
    out.extend((noted as u64).to_le_bytes());
    out.extend([0xff, 0xd0]);
}

/// Our code for `site` (entry number `which`) of the image at `base`: the
/// stub's `add`, a call of the routine, `noted(piece, size, which)` if a
/// piece was handed out, and back to the stub's caller.
///
/// The stack: entered with `rsp` 8 past a multiple of 16 (the caller's
/// return address on top); 0x28 below it for the routine's home space and
/// the size, so the routine is called as its caller would; then [`save`].
fn ours(site: &Site, which: u32, base: usize, noted: usize) -> Vec<u8> {
    let mut out: Vec<u8> = vec![0x48, 0x81, 0xc1]; // add rcx, add
    out.extend(site.add.to_le_bytes());
    out.extend([0x48, 0x83, 0xec, 0x28]); // sub rsp, 0x28
    out.extend([0x48, 0x89, 0x54, 0x24, 0x20]); // mov [rsp+0x20], rdx: the size
    out.extend([0x48, 0xb8]); // mov rax, the routine
    out.extend(((base + site.routine) as u64).to_le_bytes());
    out.extend([0xff, 0xd0]); // call rax
    out.extend([0x48, 0x85, 0xc0]); // test rax, rax
    let mut tell: Vec<u8> = Vec::new();
    save(&mut tell);
    tell.extend([0x48, 0x89, 0xc1]); // mov rcx, rax: the piece
    tell.extend([0x8b, 0x94, 0x24, 0xe0, 0x00, 0x00, 0x00]); // mov edx, [rsp+0xe0]: its size
    call_noted(&mut tell, which, noted);
    restore(&mut tell);
    out.extend([0x0f, 0x84]); // jz past the telling: nothing handed out
    out.extend((tell.len() as u32).to_le_bytes());
    out.extend(tell);
    out.extend([0x48, 0x83, 0xc4, 0x28]); // add rsp, 0x28
    out.push(0xc3); // ret
    out
}

/// Our code at `to` for the node stores `stores` at `at`: `noted(r14, 24,
/// which, rax)` (the node, and the chunk's first byte), the stores, back to
/// `at + stores.len()`.
fn node_code(stores: &[u8], at: usize, to: usize, which: u32, noted: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    save(&mut out);
    out.extend([0x4c, 0x89, 0xf1]); // mov rcx, r14: the node
    out.extend([0xba, 0x18, 0x00, 0x00, 0x00]); // mov edx, 24
    out.extend([0x49, 0x89, 0xc1]); // mov r9, rax: the chunk
    call_noted(&mut out, which, noted);
    restore(&mut out);
    out.extend(stores);
    let back = crate::console_insn::jump(to + out.len(), at + stores.len())?;
    out.extend(back);
    Some(out)
}

/// Room for our code near the title's: where it is and the bytes used.
type Room = Option<(usize, usize)>;

/// Puts `body` (made for its place by `make`) in `room` near `at` and the
/// jump to it at `at` over `len` bytes (the rest `int3`).
///
/// # Safety
/// `at` is in the mapped image and no thread runs its code yet.
unsafe fn place(room: &mut Room, at: usize, len: usize, make: impl FnOnce(usize) -> Option<Vec<u8>>) -> Hooked {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if room.is_none() {
        *room = crate::console_insn::near(at).map(|start| (start, 0));
    }
    let Some((start, used)) = room.as_mut() else {
        return Hooked::Failed("no room for code near the title's");
    };
    let to = *start + *used;
    let (Some(body), Some(jump)) = (make(to), crate::console_insn::jump(at, to)) else {
        return Hooked::Failed("out of reach");
    };
    if *used + body.len() > crate::console_insn::STUBS_LEN {
        return Hooked::Failed("no room for code near the title's");
    }
    let mut old = 0;
    // SAFETY: our own code memory, which nothing runs yet; then the title's
    // code, whose page is made writable for it and put back, and which
    // nothing runs either.
    unsafe {
        std::ptr::copy_nonoverlapping(body.as_ptr(), to as *mut u8, body.len());
        if VirtualProtect(at as *const _, len, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Hooked::Failed("Windows would not make it writable");
        }
        std::ptr::write_bytes(at as *mut u8, 0xcc, len);
        std::ptr::copy_nonoverlapping(jump.as_ptr(), at as *mut u8, jump.len());
        VirtualProtect(at as *const _, len, old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), at as *const _, len);
    }
    *used += body.len().next_multiple_of(16);
    Hooked::Done
}

fn say(what: &str, offset: usize, done: Hooked) {
    let site = format_args!("{:#x}", offset);
    match done {
        Hooked::Done => tracing::info!(site = %site, what, "frame allocator journal: the title's code at title+site patched to tell the layer what it hands out (VICTORY_ALLOC_JOURNAL)"),
        Hooked::Differs => tracing::warn!(site = %site, what, "frame allocator journal: not patched, the title's bytes there are not the ones expected (another build?)"),
        Hooked::Failed(why) => tracing::warn!(site = %site, what, why, "frame allocator journal: not patched"),
    }
}

/// Hooks `sites` in the image of `size` bytes at `base`; our code calls
/// `noted` (`extern "system" fn(piece: usize, size: u32, entry: u32, chunk:
/// usize)`; `chunk` is the node hook's, the entries leave the routine's `r9`).
/// What became of each, said in the log too.
///
/// # Safety
/// The image stays mapped and no thread runs its code yet; `noted` is such
/// a function and stays valid for as long as the image runs.
pub unsafe fn apply(base: usize, size: usize, noted: usize, sites: &[Site]) -> Vec<Hooked> {
    let mut room: Room = None;
    let mut out = Vec::new();
    for (which, site) in sites.iter().enumerate() {
        let done = (|| {
            let Some(expected) = stub_bytes(site) else {
                return Hooked::Failed("the routine is out of the stub's reach");
            };
            if site.at.checked_add(16).is_none_or(|end| end > size)
                || site.routine.checked_add(site.first.len()).is_none_or(|end| end > size)
            {
                return Hooked::Failed("outside the image");
            }
            let at = base + site.at;
            // SAFETY: inside the mapped image (checked above).
            let (there, first) = unsafe {
                (
                    std::slice::from_raw_parts(at as *const u8, 16),
                    std::slice::from_raw_parts((base + site.routine) as *const u8, site.first.len()),
                )
            };
            if there != &expected[..] || first != site.first {
                return Hooked::Differs;
            }
            // SAFETY: the stub, in the mapped image (checked above), which
            // nothing runs yet.
            unsafe { place(&mut room, at, 12, |_| Some(ours(site, which as u32, base, noted))) }
        })();
        say("an entry", site.at, done);
        out.push(done);
    }
    out
}

/// Hooks the chunk-node stores `nodes` as [`apply`] does the entries; each
/// tells `noted` of its node as entry `SITES.len()`.
///
/// # Safety
/// As [`apply`].
pub unsafe fn apply_nodes(base: usize, size: usize, noted: usize, nodes: &[Node]) -> Vec<Hooked> {
    let mut room: Room = None;
    let mut out = Vec::new();
    for node in nodes {
        let done = (|| {
            if node.window.checked_add(node.bytes.len()).is_none_or(|end| end > size) || node.store + node.len > node.bytes.len() {
                return Hooked::Failed("outside the image");
            }
            let window = base + node.window;
            // SAFETY: inside the mapped image (checked above).
            let there = unsafe { std::slice::from_raw_parts(window as *const u8, node.bytes.len()) };
            if there != node.bytes {
                return Hooked::Differs;
            }
            let at = window + node.store;
            let stores = &node.bytes[node.store..node.store + node.len];
            // SAFETY: the stores, in the mapped image (checked above), which
            // nothing runs yet.
            unsafe { place(&mut room, at, node.len, |to| node_code(stores, at, to, SITES.len() as u32, noted)) }
        })();
        say("a chunk node's stores", node.window + node.store, done);
        out.push(done);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    /// A stand-in for a bump routine: `lea rax, [rcx+rdx]` ; `ret`.
    static HANDS_OUT: [u8; 5] = [0x48, 0x8d, 0x04, 0x11, 0xc3];
    /// One whose chunk is full: `xor eax, eax` ; `ret`.
    static FULL: [u8; 3] = [0x31, 0xc0, 0xc3];

    /// What [`seen`] was told: calls, the last piece, size and entry.
    static SEEN: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

    extern "system" fn seen(piece: usize, size: u32, entry: u32) {
        SEEN[0].fetch_add(1, Relaxed);
        SEEN[1].store(piece as u64, Relaxed);
        SEEN[2].store(u64::from(size), Relaxed);
        SEEN[3].store(u64::from(entry), Relaxed);
    }

    /// The same for the node test (the tests run at once), and the chunk.
    static SEEN_NODE: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

    extern "system" fn seen_node(piece: usize, size: u32, entry: u32, chunk: usize) {
        SEEN_NODE[0].fetch_add(1, Relaxed);
        SEEN_NODE[1].store(piece as u64, Relaxed);
        SEEN_NODE[2].store(u64::from(size), Relaxed);
        SEEN_NODE[3].store(u64::from(entry), Relaxed);
        SEEN_NODE[4].store(chunk as u64, Relaxed);
    }

    #[test]
    fn the_sites_are_stubs_of_their_routines() {
        for s in &SITES {
            let b = stub_bytes(s).unwrap();
            assert_eq!(&b[..3], &[0x48, 0x81, 0xc1]);
            assert_eq!(b[7], 0xe9);
            assert_eq!(&b[12..], &[0xcc; 4]);
        }
        // The main allocator's two stubs jump to the routine right after them.
        assert_eq!(&stub_bytes(&SITES[0]).unwrap()[7..12], &[0xe9, 4, 0, 0, 0]);
        assert_eq!(&stub_bytes(&SITES[2]).unwrap()[7..12], &[0xe9, 4, 0, 0, 0]);
        // The sibling's goes back to the first routine.
        assert_eq!(&stub_bytes(&SITES[1]).unwrap()[3..7], &0x12300u32.to_le_bytes());
        assert_eq!(SITES[1].routine, SITES[0].routine);
        // The node's window: the `lea` into r14 first, the two stores through r14.
        let n = &NODES[0];
        assert_eq!(&n.bytes[..3], &[0x4d, 0x8d, 0x74]);
        assert_eq!(&n.bytes[n.store..n.store + 3], &[0x49, 0xc7, 0x06]);
        assert_eq!(&n.bytes[n.store + 7..n.store + n.len], &[0x49, 0x89, 0x5e, 0x08]);
        assert_eq!(n.bytes[n.store + n.len], 0xe8, "a call after the stores");
    }

    /// A stub and a stand-in for its routine in memory of a test's, called
    /// before and after it is hooked: the same piece comes back, and a piece
    /// handed out is told with its size and entry; none is told for a full
    /// chunk.
    #[test]
    fn a_hooked_stub_returns_the_routines_piece_and_tells_it() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        type F = unsafe extern "system" fn(usize, usize, u32) -> usize;
        for (routine, full) in [(&HANDS_OUT[..], false), (&FULL[..], true)] {
            // SAFETY: fresh memory for code, changed before it runs again.
            unsafe {
                let place = VirtualAlloc(std::ptr::null(), 0x10000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize;
                assert_ne!(place, 0);
                std::ptr::copy_nonoverlapping(routine.as_ptr(), (place + 0x110) as *mut u8, routine.len());
                let site = Site { at: 0x100, add: 0x12780, routine: 0x110, first: routine };
                let stub = stub_bytes(&site).unwrap();
                std::ptr::copy_nonoverlapping(stub.as_ptr(), (place + 0x100) as *mut u8, stub.len());
                let call = std::mem::transmute::<usize, F>(place + 0x100);
                let piece = if full { 0 } else { 0x1000 + 0x12780 + 0x40 };
                assert_eq!(call(0x1000, 0x40, 16), piece, "the stub as the title has it");
                let before = SEEN[0].load(Relaxed);
                assert_eq!(apply(place, 0x10000, seen as *const () as usize, std::slice::from_ref(&site)), [Hooked::Done]);
                assert_eq!(*((place + 0x100) as *const u8), 0xe9);
                assert_eq!(call(0x1000, 0x40, 16), piece, "hooked");
                if full {
                    assert_eq!(SEEN[0].load(Relaxed), before);
                } else {
                    assert_eq!(SEEN[0].load(Relaxed), before + 1);
                    assert_eq!(SEEN[1].load(Relaxed), piece as u64);
                    assert_eq!(SEEN[2].load(Relaxed), 0x40);
                    assert_eq!(SEEN[3].load(Relaxed), 0);
                }
            }
        }
    }

    /// The node's window in a function of a test's (`fn(chunk, size, owner)
    /// -> node`, with the window's call going to `mov eax, [rcx+8]` ; `ret`
    /// as the title's does), run before and after it is hooked: the node is
    /// written the same, and told as 24 bytes of entry `SITES.len()`, with
    /// the chunk's first byte.
    #[test]
    fn a_hooked_node_store_writes_the_node_and_tells_it() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        type F = unsafe extern "system" fn(usize, usize, usize) -> usize;
        let n = NODES[0];
        // push r14 ; push r15 ; push rbx (rsp a multiple of 16 at the window,
        // as in the title) ; mov r15, rdx ; mov rax, rcx ; mov rbx, r8
        let head: [u8; 14] = [0x41, 0x56, 0x41, 0x57, 0x53, 0x49, 0x89, 0xd7, 0x48, 0x89, 0xc8, 0x4c, 0x89, 0xc3];
        // mov [r14+0x10], eax ; mov rax, r14 ; pop rbx ; pop r15 ; pop r14 ; ret
        let tail: [u8; 13] = [0x41, 0x89, 0x46, 0x10, 0x4c, 0x89, 0xf0, 0x5b, 0x41, 0x5f, 0x41, 0x5e, 0xc3];
        // SAFETY: fresh memory for code and data, changed before it runs again.
        unsafe {
            let place = VirtualAlloc(std::ptr::null(), 0x10000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize;
            assert_ne!(place, 0);
            let window = 0x100;
            let start = window - head.len();
            std::ptr::copy_nonoverlapping(head.as_ptr(), (place + start) as *mut u8, head.len());
            std::ptr::copy_nonoverlapping(n.bytes.as_ptr(), (place + window) as *mut u8, n.bytes.len());
            std::ptr::copy_nonoverlapping(tail.as_ptr(), (place + window + n.bytes.len()) as *mut u8, tail.len());
            // The call's target: 0x2e past its end, the window's.
            let callee = window + n.bytes.len() + 0x2e;
            std::ptr::copy_nonoverlapping([0x8b, 0x41, 0x08, 0xc3].as_ptr(), (place + callee) as *mut u8, 4);
            let run = std::mem::transmute::<usize, F>(place + start);
            let owner = [0u32, 0, 0x5eed_f00d, 0];
            let mut chunk = vec![0xaau8; 256];
            let node = run(chunk.as_mut_ptr() as usize, chunk.len(), owner.as_ptr() as usize);
            assert_eq!(node, chunk.as_ptr() as usize + chunk.len() - 24, "the chunk's last 24 bytes");
            let expect = |chunk: &[u8]| {
                assert_eq!(&chunk[232..240], &[0; 8]);
                assert_eq!(&chunk[240..248], &(owner.as_ptr() as u64).to_le_bytes());
                assert_eq!(&chunk[248..252], &0x5eed_f00du32.to_le_bytes());
                assert!(chunk[..232].iter().all(|&b| b == 0xaa));
            };
            expect(&chunk[..]);
            let mine = Node { window, ..n };
            assert_eq!(apply_nodes(place, 0x10000, seen_node as *const () as usize, &[mine]), [Hooked::Done]);
            assert_eq!(*((place + window + n.store) as *const u8), 0xe9);
            chunk.fill(0xaa);
            let before = SEEN_NODE[0].load(Relaxed);
            assert_eq!(run(chunk.as_mut_ptr() as usize, chunk.len(), owner.as_ptr() as usize), node);
            expect(&chunk[..]);
            assert_eq!(SEEN_NODE[0].load(Relaxed), before + 1);
            assert_eq!(SEEN_NODE[1].load(Relaxed), node as u64);
            assert_eq!(SEEN_NODE[2].load(Relaxed), 24);
            assert_eq!(SEEN_NODE[3].load(Relaxed), SITES.len() as u64);
            assert_eq!(SEEN_NODE[4].load(Relaxed), chunk.as_ptr() as u64, "the chunk's first byte");
        }
    }

    #[test]
    fn other_bytes_are_left_alone() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        // SAFETY: fresh memory of our own.
        unsafe {
            let place = VirtualAlloc(std::ptr::null(), 0x10000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize;
            assert_ne!(place, 0);
            std::ptr::copy_nonoverlapping(HANDS_OUT.as_ptr(), (place + 0x110) as *mut u8, HANDS_OUT.len());
            let site = Site { at: 0x100, add: 0x12300, routine: 0x110, first: &HANDS_OUT };
            // Another offset added: left alone.
            let mut stub = stub_bytes(&site).unwrap();
            stub[5] ^= 1;
            std::ptr::copy_nonoverlapping(stub.as_ptr(), (place + 0x100) as *mut u8, stub.len());
            assert_eq!(apply(place, 0x10000, 0, std::slice::from_ref(&site)), [Hooked::Differs]);
            assert_eq!(std::slice::from_raw_parts((place + 0x100) as *const u8, 16), &stub[..]);
            // The stub as expected, its routine another: left alone.
            let stub = stub_bytes(&site).unwrap();
            std::ptr::copy_nonoverlapping(stub.as_ptr(), (place + 0x100) as *mut u8, stub.len());
            let other = Site { first: &FULL, ..site };
            assert_eq!(apply(place, 0x10000, 0, std::slice::from_ref(&other)), [Hooked::Differs]);
            assert_eq!(std::slice::from_raw_parts((place + 0x100) as *const u8, 16), &stub[..]);
            // Past the image's end.
            let outside = Site { at: 0xfff8, add: 0x12300, routine: 0x110, first: &HANDS_OUT };
            assert!(matches!(apply(place, 0x10000, 0, std::slice::from_ref(&outside))[..], [Hooked::Failed(_)]));
            // A node window whose stores go through another register: left alone.
            let mut bytes = NODES[0].bytes.to_vec();
            bytes[10] = 0x07; // mov qword [r15], 0
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), (place + 0x200) as *mut u8, bytes.len());
            let node = Node { window: 0x200, ..NODES[0] };
            assert_eq!(apply_nodes(place, 0x10000, 0, &[node]), [Hooked::Differs]);
            assert_eq!(std::slice::from_raw_parts((place + 0x200) as *const u8, bytes.len()), &bytes[..]);
        }
    }
}
