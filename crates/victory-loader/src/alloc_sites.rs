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
    /// Whether the routine takes the piece's alignment in `r8d` (one less
    /// than it is masked off the piece's offset from the allocator's base,
    /// +0x75df1b8, so a power of two: `dec r8d` ; `andn`).
    pub aligns: bool,
}

/// The three entries (game_scarlett_master.exe 1.0.2.1, image offsets), in
/// the order `victory-gpu`'s `port_alloc` names them.
pub const SITES: [Site; 3] = [
    // The main allocator (+0x12780 of its context), any alignment;
    // `mov r10, [rcx+0x90]` first.
    Site { at: 0x4d9d990, add: 0x12780, routine: 0x4d9d9a0, first: &[0x4c, 0x8b, 0x91, 0x90, 0x00, 0x00, 0x00], aligns: true },
    // The sibling allocator (+0x12300), the same routine.
    Site { at: 0x555df00, add: 0x12300, routine: 0x4d9d9a0, first: &[0x4c, 0x8b, 0x91, 0x90, 0x00, 0x00, 0x00], aligns: true },
    // The main allocator, 16 bytes (the vertex helper's blocks);
    // `mov r9, [rcx+0x90]` first.
    Site { at: 0x4e3cbf0, add: 0x12780, routine: 0x4e3cc00, first: &[0x4c, 0x8b, 0x89, 0x90, 0x00, 0x00, 0x00], aligns: false },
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

/// A writer of the title's to mark: a store of records into a piece handed
/// out earlier, at an asking before (the per-thread lists' leaf +0x325b4f0
/// and +0x399ca0, and a copy of a whole table in +0x4d9efd0, whose writes
/// `VICTORY_ALLOC_JOURNAL=2` found late in the allocator's blocks: run 118). The window's offset in the image and its
/// bytes; the stores' offset in it and their length; how many bytes the jump
/// takes over (the stores, and a `jmp` after them if any); where our code
/// goes back to (an image offset) and the bytes expected there (none: the
/// window's own, after the stores); `lea rax, [..]` of the record's first
/// byte, and its length. The stores address by registers only, the flags are
/// set again before they are read after them (checked as part of the bytes),
/// and nothing jumps inside the bytes taken over.
#[derive(Clone, Copy)]
pub struct Mark {
    pub window: usize,
    pub bytes: &'static [u8],
    pub store: usize,
    pub stores: usize,
    pub len: usize,
    pub back: usize,
    pub then: &'static [u8],
    pub lea: &'static [u8],
    pub span: u8,
}

/// The list writers (game_scarlett_master.exe 1.0.2.1, image offsets).
pub const LISTS: [Mark; 6] = [
    // +0x325b4f0, a 48-byte record at [rsi]: three `vmovaps`, then a `jmp` to
    // +0x325bc8f, whose `xor r10d, r10d` sets the flags.
    Mark {
        window: 0x325bbf3,
        bytes: &[
            0xc4, 0xe3, 0x69, 0x21, 0xcb, 0xb0, 0xc5, 0xf8, 0x29, 0x06, 0xc5, 0xf8, 0x29, 0x66, 0x10, 0xc5, 0xf8, 0x29, 0x4e, 0x20, 0xe9,
            0x83, 0x00, 0x00, 0x00,
        ],
        store: 6,
        stores: 14,
        len: 19,
        back: 0x325bc8f,
        then: &[0x45, 0x31, 0xd2],
        lea: &[0x48, 0x8d, 0x06],
        span: 48,
    },
    // The same leaf, 12 bytes of a record at [rcx+r8*8]: three `mov`s; then
    // `mov`s and a `shl` that sets the flags.
    Mark {
        window: 0x325bd69,
        bytes: &[
            0x44, 0x09, 0xcb, 0x42, 0x89, 0x1c, 0xc1, 0x46, 0x89, 0x54, 0xc1, 0x04, 0x42, 0xc7, 0x44, 0xc1, 0x08, 0x00, 0x00, 0x00, 0x00,
            0x41, 0x89, 0xf2, 0x44, 0x89, 0xdb, 0x44, 0x8b, 0x88, 0xa8, 0x08, 0x00, 0x00, 0x41, 0xc1, 0xe2, 0x14,
        ],
        store: 3,
        stores: 18,
        len: 18,
        back: 0x325bd7e,
        then: &[],
        lea: &[0x4a, 0x8d, 0x04, 0xc1],
        span: 12,
    },
    // The same leaf, a 24-byte record at [r9] in a loop: six `mov`s; then
    // `add r9, 0x18` sets the flags.
    Mark {
        window: 0x325bef5,
        bytes: &[
            0x09, 0xd9, 0x41, 0x89, 0x09, 0x45, 0x89, 0x61, 0x04, 0x45, 0x89, 0x79, 0x08, 0x45, 0x89, 0x51, 0x0c, 0x45, 0x89, 0x41, 0x10,
            0x41, 0x89, 0x41, 0x14, 0x49, 0x83, 0xc1, 0x18,
        ],
        store: 2,
        stores: 23,
        len: 23,
        back: 0x325bf0e,
        then: &[],
        lea: &[0x49, 0x8d, 0x01],
        span: 24,
    },
    // +0x399ca0, a 44-byte header at [r15]: four `mov`s; then two `mov`s and
    // a `test` that sets the flags.
    Mark {
        window: 0x399c96,
        bytes: &[
            0x48, 0xb8, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x41, 0x89, 0x17, 0x49, 0x89, 0x47, 0x04, 0x45, 0x89, 0x47, 0x20,
            0x49, 0x89, 0x47, 0x24, 0xb8, 0x00, 0x00, 0x00, 0x00, 0x48, 0x8b, 0x89, 0xf0, 0x08, 0x00, 0x00, 0x48, 0x85, 0xc9,
        ],
        store: 10,
        stores: 15,
        len: 15,
        back: 0x399caf,
        then: &[],
        lea: &[0x49, 0x8d, 0x07],
        span: 44,
    },
    // +0x325b4f0 again, a 48-byte record at [rdx+rax]: three `vmovaps`; then
    // `mov rdx, r8` and the `xor r10d, r10d` that sets the flags.
    Mark {
        window: 0x325bc77,
        bytes: &[
            0xc5, 0xd8, 0x5c, 0xc0, 0xc5, 0xf8, 0x29, 0x0c, 0x02, 0xc5, 0xf8, 0x29, 0x54, 0x02, 0x10, 0xc5, 0xf8, 0x29, 0x44, 0x02, 0x20,
            0x4c, 0x89, 0xc2, 0x45, 0x31, 0xd2,
        ],
        store: 4,
        stores: 17,
        len: 17,
        back: 0x325bc8c,
        then: &[],
        lea: &[0x48, 0x8d, 0x04, 0x02],
        span: 48,
    },
    // +0x4d9efd0 (port 2's graphics table filler), 128 bytes of a table at
    // [rbx] at once: four `vmovups` of `ymm`, which are not of the record
    // stores' shape; then three `mov`s and the `xor r9d, r9d` that sets the
    // flags.
    Mark {
        window: 0x4d9f258,
        bytes: &[
            0xc4, 0xc1, 0x7c, 0x10, 0x5c, 0x24, 0x60, 0xc5, 0xfc, 0x11, 0x5b, 0x60, 0xc5, 0xfc, 0x11, 0x53, 0x40, 0xc5, 0xfc, 0x11, 0x4b,
            0x20, 0xc5, 0xfc, 0x11, 0x03, 0x4c, 0x89, 0xf9, 0x48, 0x89, 0xf2, 0x49, 0x89, 0xd8, 0x45, 0x31, 0xc9,
        ],
        store: 7,
        stores: 19,
        len: 19,
        back: 0x4d9f272,
        then: &[],
        lea: &[0x48, 0x8d, 0x03],
        span: 128,
    },
];

/// Our code for the writer `mark` of the image at `base`, at `to`: its
/// stores, then, if the record lies in the heap the cells at `cells` name
/// (`victory-gpu`'s `port_alloc::Cells`: first byte, length, map), the
/// marks of its first and last bytes' parts; back to `back`. `rax` and
/// `rdx` are put back, the flags are not (dead there, see [`Mark`]).
fn mark_code(mark: &Mark, to: usize, base: usize, cells: usize) -> Option<Vec<u8>> {
    if !(1..=128).contains(&mark.span) {
        return None;
    }
    let mut out = mark.bytes.get(mark.store..mark.store + mark.stores)?.to_vec();
    out.extend([0x50, 0x52]); // push rax ; push rdx
    out.extend(mark.lea); // lea rax, [the record]
    out.extend([0x48, 0xba]); // mov rdx, cells
    out.extend((cells as u64).to_le_bytes());
    out.extend([0x48, 0x2b, 0x02]); // sub rax, [rdx]
    out.extend([0x48, 0x3b, 0x42, 0x08]); // cmp rax, [rdx+8]
    out.extend([0x73, 0x1a]); // jae past the marks
    out.extend([0x48, 0x8b, 0x52, 0x10]); // mov rdx, [rdx+16]: the map
    out.push(0x50); // push rax
    out.extend([0x48, 0xc1, 0xe8, 0x0c]); // shr rax, 12: the first byte's part
    out.extend([0xc6, 0x04, 0x02, 0x01]); // mov byte [rdx+rax], 1
    out.push(0x58); // pop rax
    out.extend([0x48, 0x83, 0xc0, mark.span - 1]); // add rax, span - 1
    out.extend([0x48, 0xc1, 0xe8, 0x0c]); // shr rax, 12: the last byte's
    out.extend([0xc6, 0x04, 0x02, 0x01]); // mov byte [rdx+rax], 1
    out.extend([0x5a, 0x58]); // pop rdx ; pop rax
    let back = crate::console_insn::jump(to + out.len(), base + mark.back)?;
    out.extend(back);
    Some(out)
}

/// Hooks the writers `marks` in the image of `size` bytes at `base`; our
/// code reads the cells at `cells` (24 bytes). What became of each, said in
/// the log too.
///
/// # Safety
/// As [`apply`]; `cells` stays valid for as long as the image runs.
pub unsafe fn apply_marks(base: usize, size: usize, cells: usize, marks: &[Mark]) -> Vec<Hooked> {
    let mut room: Room = None;
    let mut out = Vec::new();
    for mark in marks {
        let done = (|| {
            if mark.window.checked_add(mark.bytes.len()).is_none_or(|end| end > size)
                || mark.back.checked_add(mark.then.len()).is_none_or(|end| end > size)
                || mark.store + mark.len.max(mark.stores) > mark.bytes.len()
                || mark.len < 5
            {
                return Hooked::Failed("outside the image");
            }
            let window = base + mark.window;
            // SAFETY: inside the mapped image (checked above).
            let (there, then) = unsafe {
                (
                    std::slice::from_raw_parts(window as *const u8, mark.bytes.len()),
                    std::slice::from_raw_parts((base + mark.back) as *const u8, mark.then.len()),
                )
            };
            if there != mark.bytes || then != mark.then {
                return Hooked::Differs;
            }
            let at = window + mark.store;
            // SAFETY: the stores, in the mapped image (checked above), which
            // nothing runs yet.
            unsafe { place(&mut room, at, mark.len, |to| mark_code(mark, to, base, cells)) }
        })();
        say("a list's record stores (marked)", mark.window + mark.store, done);
        out.push(done);
    }
    out
}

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
/// piece was handed out, and back to the stub's caller. With `align` (a
/// power of two, 0: none) and a routine that takes its alignment in `r8d`
/// ([`Site::aligns`]), an alignment below `align` is raised to it first.
///
/// The stack: entered with `rsp` 8 past a multiple of 16 (the caller's
/// return address on top); 0x28 below it for the routine's home space and
/// the size, so the routine is called as its caller would; then [`save`].
fn ours(site: &Site, which: u32, base: usize, noted: usize, align: u32) -> Vec<u8> {
    let mut out: Vec<u8> = vec![0x48, 0x81, 0xc1]; // add rcx, add
    out.extend(site.add.to_le_bytes());
    if align > 1 && site.aligns {
        out.extend([0x41, 0x81, 0xf8]); // cmp r8d, align
        out.extend(align.to_le_bytes());
        out.extend([0x73, 0x06]); // jae past the move
        out.extend([0x41, 0xb8]); // mov r8d, align
        out.extend(align.to_le_bytes());
    }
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
/// What became of each, said in the log too. `align`: the least alignment
/// the routines that take one hand out with (0: theirs; see [`ours`]).
///
/// # Safety
/// The image stays mapped and no thread runs its code yet; `noted` is such
/// a function and stays valid for as long as the image runs.
pub unsafe fn apply(base: usize, size: usize, noted: usize, sites: &[Site], align: u32) -> Vec<Hooked> {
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
            unsafe { place(&mut room, at, 12, |_| Some(ours(site, which as u32, base, noted, align))) }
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
    /// Held by the tests whose stubs call [`seen`]: they run on threads of
    /// their own at once, and each counts the calls it made.
    static SEEING: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
        let _one = SEEING.lock().unwrap_or_else(|e| e.into_inner());
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        type F = unsafe extern "system" fn(usize, usize, u32) -> usize;
        for (routine, full) in [(&HANDS_OUT[..], false), (&FULL[..], true)] {
            // SAFETY: fresh memory for code, changed before it runs again.
            unsafe {
                let place = VirtualAlloc(std::ptr::null(), 0x10000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize;
                assert_ne!(place, 0);
                std::ptr::copy_nonoverlapping(routine.as_ptr(), (place + 0x110) as *mut u8, routine.len());
                let site = Site { at: 0x100, add: 0x12780, routine: 0x110, first: routine, aligns: false };
                let stub = stub_bytes(&site).unwrap();
                std::ptr::copy_nonoverlapping(stub.as_ptr(), (place + 0x100) as *mut u8, stub.len());
                let call = std::mem::transmute::<usize, F>(place + 0x100);
                let piece = if full { 0 } else { 0x1000 + 0x12780 + 0x40 };
                assert_eq!(call(0x1000, 0x40, 16), piece, "the stub as the title has it");
                let before = SEEN[0].load(Relaxed);
                assert_eq!(apply(place, 0x10000, seen as *const () as usize, std::slice::from_ref(&site), 0), [Hooked::Done]);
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

    /// A stand-in that hands out its alignment as the piece (`mov eax, r8d`
    /// ; `ret`), hooked with an alignment of 16: an alignment under 16 comes
    /// to the routine as 16, one above it as it was; and with none asked of
    /// the hook, or for a routine that takes none, as the caller gave it.
    #[test]
    fn a_hooked_stub_raises_the_alignment() {
        let _one = SEEING.lock().unwrap_or_else(|e| e.into_inner());
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        type F = unsafe extern "system" fn(usize, usize, u32) -> usize;
        static GIVES_ALIGN: [u8; 4] = [0x44, 0x89, 0xc0, 0xc3];
        for (align, aligns, asked, given) in [(16, true, 4, 16), (16, true, 8, 16), (16, true, 64, 64), (0, true, 4, 4), (16, false, 4, 4)] {
            // SAFETY: fresh memory for code, changed before it runs again.
            unsafe {
                let place = VirtualAlloc(std::ptr::null(), 0x10000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize;
                assert_ne!(place, 0);
                std::ptr::copy_nonoverlapping(GIVES_ALIGN.as_ptr(), (place + 0x110) as *mut u8, GIVES_ALIGN.len());
                let site = Site { at: 0x100, add: 0x12780, routine: 0x110, first: &GIVES_ALIGN, aligns };
                let stub = stub_bytes(&site).unwrap();
                std::ptr::copy_nonoverlapping(stub.as_ptr(), (place + 0x100) as *mut u8, stub.len());
                assert_eq!(apply(place, 0x10000, seen as *const () as usize, std::slice::from_ref(&site), align), [Hooked::Done]);
                let call = std::mem::transmute::<usize, F>(place + 0x100);
                assert_eq!(call(0x1000, 0x40, asked), given, "align {align}, asked {asked}");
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

    /// Each list writer: the bytes taken over are its stores, and a `jmp` to
    /// where our code goes back if they are more; its `lea` is of the first
    /// store's base register.
    #[test]
    fn the_list_writers_take_their_stores() {
        for m in &LISTS {
            assert!(m.len >= 5 && m.stores <= m.len && m.store + m.len <= m.bytes.len());
            if m.stores < m.len {
                let jmp = &m.bytes[m.store + m.stores..m.store + m.len];
                assert_eq!((jmp[0], jmp.len()), (0xe9, 5));
                let rel = i32::from_le_bytes([jmp[1], jmp[2], jmp[3], jmp[4]]);
                assert_eq!((m.window + m.store + m.len) as i64 + i64::from(rel), m.back as i64);
            } else {
                assert_eq!(m.back, m.window + m.store + m.len);
                assert!(m.then.is_empty());
            }
        }
        // The base registers: rsi, rcx (r8 the index), r9, r15, rdx (rax the
        // index), rbx.
        assert_eq!(LISTS[0].lea, &[0x48, 0x8d, 0x06]);
        assert_eq!(LISTS[1].lea, &[0x4a, 0x8d, 0x04, 0xc1]);
        assert_eq!(LISTS[2].lea, &[0x49, 0x8d, 0x01]);
        assert_eq!(LISTS[3].lea, &[0x49, 0x8d, 0x07]);
        assert_eq!(LISTS[4].lea, &[0x48, 0x8d, 0x04, 0x02]);
        assert_eq!(LISTS[5].lea, &[0x48, 0x8d, 0x03]);
    }

    /// A writer of a test's (`fn(record, value) -> value`: `mov [rsi], eax` ;
    /// `mov [rsi+0x2c], eax` ; `pop rsi` ; `ret`), hooked and run: the record
    /// is written as before, `rax` comes back, and the parts of its first and
    /// last bytes are marked when it lies in the heap the cells name, not
    /// otherwise.
    #[test]
    fn a_marked_writer_writes_and_marks_its_parts() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, PAGE_READWRITE, VirtualAlloc};
        type F = unsafe extern "system" fn(usize, u32) -> u64;
        #[repr(C)]
        struct Cells {
            base: usize,
            len: usize,
            map: *mut u8,
        }
        // push rsi ; mov rsi, rcx ; mov eax, edx
        let head: [u8; 6] = [0x56, 0x48, 0x89, 0xce, 0x89, 0xd0];
        static BYTES: [u8; 7] = [0x89, 0x06, 0x89, 0x46, 0x2c, 0x5e, 0xc3];
        // SAFETY: fresh memory for code and data, changed before it runs again.
        unsafe {
            let place = VirtualAlloc(std::ptr::null(), 0x10000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize;
            let heap = VirtualAlloc(std::ptr::null(), 0x30000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) as usize;
            assert!(place != 0 && heap != 0);
            let window = 0x100;
            std::ptr::copy_nonoverlapping(head.as_ptr(), (place + window - head.len()) as *mut u8, head.len());
            std::ptr::copy_nonoverlapping(BYTES.as_ptr(), (place + window) as *mut u8, BYTES.len());
            let mark = Mark { window, bytes: &BYTES, store: 0, stores: 5, len: 5, back: window + 5, then: &[], lea: &[0x48, 0x8d, 0x06], span: 48 };
            // The heap: two blocks from 0x10000 into the memory.
            let mut map = vec![0u8; 2 * 16 + 16];
            let cells = Box::new(Cells { base: heap + 0x10000, len: 0x20000, map: map.as_mut_ptr() });
            assert_eq!(apply_marks(place, 0x10000, &raw const *cells as usize, &[mark]), [Hooked::Done]);
            assert_eq!(*((place + window) as *const u8), 0xe9);
            let run = std::mem::transmute::<usize, F>(place + window - head.len());
            // Across parts 1 and 2 of the heap.
            let record = heap + 0x10000 + 0x1ff0;
            assert_eq!(run(record, 0x5eed_f00d), 0x5eed_f00d);
            assert_eq!(*(record as *const u32), 0x5eed_f00d);
            assert_eq!(*((record + 0x2c) as *const u32), 0x5eed_f00d);
            assert_eq!((map[1], map[2]), (1, 1));
            assert_eq!(map.iter().filter(|&&b| b != 0).count(), 2);
            // Before the heap: written, not marked.
            map.fill(0);
            let below = heap + 0x100;
            assert_eq!(run(below, 7), 7);
            assert_eq!(*(below as *const u32), 7);
            assert!(map.iter().all(|&b| b == 0));
            // No heap yet (length 0): not marked.
            let none = Box::new(Cells { base: 0, len: 0, map: map.as_mut_ptr() });
            let again = Mark { window: 0x200, back: 0x205, ..mark };
            std::ptr::copy_nonoverlapping(head.as_ptr(), (place + 0x200 - head.len()) as *mut u8, head.len());
            std::ptr::copy_nonoverlapping(BYTES.as_ptr(), (place + 0x200) as *mut u8, BYTES.len());
            assert_eq!(apply_marks(place, 0x10000, &raw const *none as usize, &[again]), [Hooked::Done]);
            let run = std::mem::transmute::<usize, F>(place + 0x200 - head.len());
            assert_eq!(run(record, 9), 9);
            assert!(map.iter().all(|&b| b == 0));
            drop((cells, none));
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
            let site = Site { at: 0x100, add: 0x12300, routine: 0x110, first: &HANDS_OUT, aligns: false };
            // Another offset added: left alone.
            let mut stub = stub_bytes(&site).unwrap();
            stub[5] ^= 1;
            std::ptr::copy_nonoverlapping(stub.as_ptr(), (place + 0x100) as *mut u8, stub.len());
            assert_eq!(apply(place, 0x10000, 0, std::slice::from_ref(&site), 0), [Hooked::Differs]);
            assert_eq!(std::slice::from_raw_parts((place + 0x100) as *const u8, 16), &stub[..]);
            // The stub as expected, its routine another: left alone.
            let stub = stub_bytes(&site).unwrap();
            std::ptr::copy_nonoverlapping(stub.as_ptr(), (place + 0x100) as *mut u8, stub.len());
            let other = Site { first: &FULL, ..site };
            assert_eq!(apply(place, 0x10000, 0, std::slice::from_ref(&other), 0), [Hooked::Differs]);
            assert_eq!(std::slice::from_raw_parts((place + 0x100) as *const u8, 16), &stub[..]);
            // Past the image's end.
            let outside = Site { at: 0xfff8, add: 0x12300, routine: 0x110, first: &HANDS_OUT, aligns: false };
            assert!(matches!(apply(place, 0x10000, 0, std::slice::from_ref(&outside), 0)[..], [Hooked::Failed(_)]));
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
