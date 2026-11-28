//! The stages of a precompiled pipeline as shader containers the translator takes.
//!
//! A precompiled stage is two pieces: GFX10 code, and its program metadata. The code is
//! the final program the console runs, not what a shader container holds: it is compiled
//! again for the pipeline, with the same 16-byte shader hash in its two leading `v_nop`s
//! as the container's program has (the title's containers hold a program for every
//! probed stage, by that hash). What differs from a container's program:
//!
//! * **a vertex program fetches its vertices itself**, where a container's calls a fetch
//!   routine and finds them in registers. `s[0:1]` holds the address of the vertex buffer
//!   table (40 bits; the code masks the rest of `s1` away), 16 bytes a slot, each a buffer
//!   descriptor; `s2` the first vertex, added to the index in `v0`. Each element is then one
//!   indexed load from its slot's descriptor at the element's byte offset: dwords as they
//!   are (`buffer_load_dword*`) or converted from a format (`tbuffer_load_format_*`).
//! * **a pixel program exports each colour in its target's export format**
//!   (`SPI_SHADER_COL_FORMAT`), where a container's has a patch for every format: mostly
//!   two 16-bit floats a dword (`compr`).
//!
//! The metadata (offsets in bytes):
//!
//! ```text
//! +0x00 u32 not understood, u32 size - 0xc, u32 code size in dwords (the code piece is
//!       padded past it), u32: bits 0-14 not understood, bits 15-31 the number of records
//! +0x10 records of 32 B, each a u32 tag:
//!   0x41 a resource the code reads, at +4 as an `FSSM` used-resource entry (u8 resource
//!        type, u8 root type, u16 0, u32 table offset in dwords, u32 register, u32 stride,
//!        u8 descriptor dwords, u8 user-data dword, u8 root slot, u8 0), then 8 B not read
//!   0x42 a view declaration (not read)
//!   0x43 the shader hash, 16 B; the last record
//! ```
//!
//! What is not understood of the header is held to what the first program of the run
//! had there, vertex and pixel programs each to their own first (`super::baseline`): a
//! program whose header differs is refused. Those values are not in this source.
//!
//! So that everything made for the title's containers takes these programs unchanged
//! (the translation and its cache, the pipelines, the book of them), each becomes a
//! container of our own: the program as a `DXIL` part with one unpacked `FSSM` blob
//! (`victory_shader::native`), and the signatures the translation declares. For that the
//! code is rewritten, nothing else of the translator is touched:
//!
//! * the vertex fetch becomes vertex inputs. The loads from the vertex buffer table are
//!   replaced by moves from registers past the program's own, which the stage data names
//!   as the inputs (as a fetch routine would have left them); the host's input layout
//!   reads the same bytes. An element loaded as dwords is given to the host in the
//!   format the title names if that is one of whole 32-bit components, else as unsigned
//!   32-bit values, so that the bits arrive as they are.
//! * a compressed export is unpacked into four registers and exported plain.
//!
//! Whatever is not exactly one of the forms seen refuses the stage ([`Refused`]): a
//! pipeline that is not made is counted, one that draws wrong is not.
//!
//! shortcut: both stages are taken as 64-lane programs: every program of the title's
//! containers with a probed hash is, the pixel programs move the whole of EXEC, and the
//! pixel stage's register that would say 32 (`SPI_PS_IN_CONTROL`) must hold the count of
//! interpolants and nothing else (`super::state`). Where the vertex stage's would be is
//! not known.
//! shortcut: attribute k of the pixel program is taken to be parameter k of the vertex
//! program. The three words of the register block that read as `SPI_PS_INPUT_CNTL` must
//! say so, and the counts must agree (`super::state`), or the description is refused.

use std::collections::{HashMap, HashSet};

use victory_shader::gfx10::{self, Encoding, Fields, Instruction, NULL, Operand};
use victory_shader::ir::{self, Reg, Value};
use victory_shader::native::{PsInput, StageIo, Usage, VsInput, VsOutput};
use victory_shader::{HwStage, NativeProgram, ResourceType, RootParam, RootType, UsedResource};

use super::baseline::Learned;

/// Why a description is not taken: the first thing in it that was not understood.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Refused {
    /// The kind a refusal is counted and logged by.
    pub(crate) what: &'static str,
    /// Where (an offset in the piece or the code), or which value.
    pub(crate) detail: u32,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({:#x})", self.what, self.detail)
    }
}

pub(crate) fn refused<T>(what: &'static str, detail: u32) -> Result<T, Refused> {
    Err(Refused { what, detail })
}

/// One stage as the description gives it.
pub(crate) struct Stage<'a> {
    pub(crate) code: &'a [u8],
    pub(crate) meta: &'a [u8],
    /// The VGPRs it has, from its `SPI_SHADER_PGM_RSRC1`.
    pub(crate) vgprs: u16,
}

/// An element of the title's input layout, its byte offset worked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Element {
    pub(crate) name: String,
    pub(crate) index: u32,
    /// The PC format number.
    pub(crate) format: u32,
    /// The format's size in bytes.
    pub(crate) bytes: u32,
    pub(crate) slot: u32,
    pub(crate) offset: u32,
    pub(crate) per_instance: bool,
}

/// What the register state says of the stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Link {
    /// `SPI_SHADER_COL_FORMAT`: four bits a render target.
    pub(crate) col_format: u32,
    /// `SPI_PS_INPUT_ADDR`: which system values the pixel program finds in VGPRs.
    pub(crate) input_addr: u32,
    /// Parameters the vertex program exports for the pixel program.
    pub(crate) params: u8,
    /// Clip distances the clipper reads from `pos1`.
    pub(crate) clip_distances: u8,
    /// Interpolants flat shaded (bit k: interpolant k, `SPI_PS_INPUT_CNTL_k`).
    pub(crate) flat_shaded: u32,
    /// Render targets of an integer format (bit n: target n).
    pub(crate) integer_targets: u8,
}

/// The containers of a pipeline's stages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Made {
    pub(crate) vertex: Vec<u8>,
    pub(crate) pixel: Option<Vec<u8>>,
    /// The elements the vertex program fetches, by their place in the title's layout,
    /// each with the format the host's layout must give it.
    pub(crate) fetched: Vec<(usize, u32)>,
}

/// The stages of a precompiled pipeline as containers. `first`: what the headers of
/// the run's first vertex and first pixel program's metadata held, to which these are
/// held.
pub(crate) fn containers(
    vertex: &Stage,
    pixel: Option<&Stage>,
    elements: &[Element],
    link: &Link,
    first: &[Learned; 2],
) -> Result<Made, Refused> {
    let pixel = match pixel {
        Some(stage) => Some((stage, decoded(stage, &first[1])?)),
        None => None,
    };
    let reads = match &pixel {
        Some((_, d)) => Some(attribute_reads(d)?),
        None => None,
    };
    // A parameter the pixel program only ever reads one vertex's value of is passed as
    // an integer on both sides: its bits then arrive whatever they are.
    let flat = reads.as_ref().map_or(0, |reads| {
        reads
            .iter()
            .enumerate()
            .filter(|(_, r)| r.0 == 0 && r.1 != 0)
            .fold(0u32, |m, (k, _)| m | 1 << k)
    });
    // Flat shading gives the three vertices of a primitive the provoking vertex's value:
    // read one vertex at a time it is the host's flat input, which is the first
    // vertex's (`super::state` refuses flat shading from the last). Interpolated it is
    // not translated.
    if let Some(reads) = &reads
        && let Some(k) = (0..reads.len()).find(|&k| {
            link.flat_shaded.checked_shr(k as u32).unwrap_or(0) & 1 != 0 && reads[k].0 != 0
        })
    {
        return refused(
            "a flat shaded interpolant the pixel program interpolates",
            k as u32,
        );
    }
    let vertex = vertex_stage(vertex, elements, link, flat, &first[0])?;
    let pixel = match (pixel, reads) {
        (Some((stage, d)), Some(reads)) => {
            Some(pixel_stage(stage, &d, &reads, &vertex.params, flat, link)?)
        }
        _ => None,
    };
    Ok(Made {
        vertex: vertex.container,
        pixel,
        fetched: vertex.fetched,
    })
}

const META_HEADER: usize = 0x10;
const RECORD: usize = 32;
const RECORD_USED: u32 = 0x41;
const RECORD_VIEW: u32 = 0x42;
const RECORD_HASH: u32 = 0x43;

/// A stage's metadata.
#[derive(Debug, PartialEq, Eq)]
struct Meta {
    /// The size of the code without the padding of its piece.
    code_bytes: usize,
    hash: [u8; 16],
    layout: Vec<RootParam>,
    used: Vec<UsedResource>,
}

fn le32(bytes: &[u8], at: usize) -> u32 {
    bytes
        .get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// A program's metadata. What is not understood of its header is held to `first`.
fn metadata(meta: &[u8], first: &Learned) -> Result<Meta, Refused> {
    if meta.len() < META_HEADER + RECORD || !(meta.len() - META_HEADER).is_multiple_of(RECORD) {
        return refused("program metadata of a size not seen", meta.len() as u32);
    }
    let records = meta[META_HEADER..].as_chunks::<RECORD>().0;
    let counts = le32(meta, 12);
    if le32(meta, 4) as usize != meta.len() - 0xc || (counts >> 15) as usize != records.len() {
        return refused("a program metadata header not understood", counts);
    }
    let (mut layout, mut used, mut hash) = (Vec::<RootParam>::new(), Vec::new(), None);
    for (n, r) in records.iter().enumerate() {
        if hash.is_some() {
            return refused("a program metadata record after the hash", n as u32);
        }
        match le32(r, 0) {
            RECORD_VIEW => continue,
            RECORD_HASH => {
                hash = r[4..].first_chunk::<16>().copied();
                continue;
            }
            RECORD_USED => {}
            tag => return refused("a program metadata record of an unknown kind", tag),
        }
        let root = match r[5] {
            1 => RootType::Descriptor,
            3 => RootType::Table,
            4 => RootType::ImmediateSampler,
            other => return refused("a resource of a root type not seen", other.into()),
        };
        let u = UsedResource {
            kind: match r[4] {
                0 => ResourceType::Srv,
                1 => ResourceType::Sampler,
                2 => ResourceType::Cbv,
                3 => ResourceType::Uav,
                n => ResourceType::Other(n),
            },
            root,
            table_offset_dwords: le32(r, 8),
            lower_bound: le32(r, 12),
            stride: le32(r, 16),
            dwords: r[20],
            user_data: r[21],
            slot: r[22],
        };
        // As for the compute programs that come with the same records
        // (`victory_shader::native::fspx_program`): one entry a root parameter, the user
        // SGPRs its kind takes; an immediate sampler's words are in the code.
        let sgprs = match root {
            RootType::Table => 1,
            RootType::Descriptor => 2,
            _ => 0,
        };
        if sgprs > 0 && !layout.iter().any(|p| p.slot == u.slot) {
            layout.push(RootParam {
                root,
                table_offset_dwords: 0,
                sgprs,
                base_register: u.lower_bound,
                user_data: u.user_data,
                slot: u.slot,
            });
        }
        used.push(u);
    }
    let Some(hash) = hash else {
        return refused(
            "program metadata without the shader hash",
            records.len() as u32,
        );
    };
    // Last, so that the first program is one whose metadata was understood.
    if let Some(n) = first.differs(&[le32(meta, 0), counts & 0x7FFF]) {
        return refused(
            "a program metadata header that differs from the first program's",
            [0, 12][n.min(1)],
        );
    }
    Ok(Meta {
        code_bytes: le32(meta, 8) as usize * 4,
        hash,
        layout,
        used,
    })
}

/// A stage's code without its padding, decoded, and its metadata.
struct Decoded<'a> {
    code: &'a [u8],
    list: Vec<Instruction>,
    meta: Meta,
}

fn decoded<'a>(stage: &Stage<'a>, first: &Learned) -> Result<Decoded<'a>, Refused> {
    let meta = metadata(stage.meta, first)?;
    let Some(code) = stage.code.get(..meta.code_bytes).filter(|c| c.len() >= 24) else {
        return refused(
            "code shorter than its metadata says",
            stage.code.len() as u32,
        );
    };
    // The hash the metadata names is the one in the code's two leading `v_nop`s: eight
    // bytes each, in the low half of the first dword, the low bytes of two operand
    // fields of the second, and the literal.
    let word = |n: usize| le32(code, 4 * n);
    let half = |n: usize| {
        let (a, b, c) = (word(n), word(n + 1), word(n + 2));
        [
            a as u8,
            (a >> 8) as u8,
            b as u8,
            (b >> 9) as u8,
            c as u8,
            (c >> 8) as u8,
            (c >> 16) as u8,
            (c >> 24) as u8,
        ]
    };
    if [half(0), half(3)].concat() != meta.hash {
        return refused(
            "code that does not begin with the hash its metadata names",
            0,
        );
    }
    let Ok(list) = gfx10::decode(code) else {
        return refused("code that does not decode", 0);
    };
    for i in &list {
        match i.name() {
            None => return refused("an instruction that is not known", i.offset as u32),
            // The code is moved: nothing in it may depend on where it lies.
            Some("s_getpc_b64" | "s_setpc_b64" | "s_swappc_b64" | "s_call_b64" | "s_rfe_b64") => {
                return refused("code addressed by its place", i.offset as u32);
            }
            // (their operands are whole ranges of registers)
            Some(n) if n.contains("movrel") || n.contains("swaprel") => {
                return refused("registers addressed through m0", i.offset as u32);
            }
            _ => {}
        }
    }
    Ok(Decoded { code, list, meta })
}

/// The first stage of the translation over a stage's code, as 64-lane code.
fn program(d: &Decoded, vgprs: u16) -> Result<ir::Program, Refused> {
    let Ok(p) = ir::build(d.code, true, vgprs) else {
        return refused("code the translator's first stage does not take", 0);
    };
    let named = p
        .blocks
        .iter()
        .flat_map(|b| &b.insts)
        .flat_map(|i| i.reads.iter().chain(&i.writes));
    let past = named.filter_map(|r| match r.0 {
        Reg::V(n) if u16::from(n) >= vgprs => Some(n),
        _ => None,
    });
    match past.max() {
        Some(n) => refused("a vector register past those the registers count", n.into()),
        None => Ok(p),
    }
}

/// The VGPRs an instruction reads as operands. A register it only writes is not one
/// (the IR has such a write read the old value, for the lanes that keep it), unless the
/// operation is one that changes the value in place.
fn vector_sources(inst: &ir::Inst) -> Vec<u8> {
    let mut out = Vec::new();
    let mut add = |op: &Operand| {
        if let Operand::Vector { reg, dwords } = *op {
            out.extend((0..dwords).map(|k| reg.wrapping_add(k)));
        }
    };
    let name = inst.name();
    let stores = name.contains("store") || name.contains("atomic");
    match &inst.fields {
        Fields::Valu(v) => {
            v.src.iter().for_each(&mut add);
            // (not the halves of `v_fma_mix*_f16`: the first of a pair keeps a half the
            // second then writes)
            let in_place = ["fmac", "mac_", "writelane"]
                .iter()
                .any(|n| name.contains(n))
                || v.sdwa.is_some_and(|s| s.dst_unused == 2);
            if let Some(dst) = v.dst.as_ref().filter(|_| in_place) {
                add(dst);
            }
        }
        Fields::Vintrp { dst, src, .. } => {
            add(src);
            // The second half of an interpolation adds to what the first left.
            if name == "v_interp_p2_f32" {
                add(dst);
            }
        }
        Fields::Ds { addr, data, .. } => {
            addr.iter().for_each(&mut add);
            data.iter().for_each(&mut add);
        }
        Fields::Buffer { data, addr, .. } => {
            add(addr);
            if let Some(data) = data.as_ref().filter(|_| stores || name.contains("d16")) {
                add(data);
            }
        }
        Fields::Image {
            data, addr, d16, ..
        } => {
            addr.iter().for_each(&mut add);
            if stores || *d16 {
                add(data);
            }
        }
        Fields::Flat { addr, data, .. } => {
            addr.iter().for_each(&mut add);
            data.iter().for_each(&mut add);
        }
        Fields::Exp { src, .. } => src.iter().flatten().for_each(&mut add),
        Fields::Sop { .. } | Fields::Sopp { .. } | Fields::Smem { .. } => {}
    }
    out
}

/// `v_mov_b32 v<to>, v<from>`.
fn v_mov(to: u8, from: u8) -> u32 {
    0x7E00_0000 | u32::from(to) << 17 | 1 << 9 | 0x100 | u32::from(from)
}

/// `v_cvt_f32_f16 v<to>, v<from>`: the 16-bit float in the low half as a 32-bit one.
fn v_cvt_f32_f16(to: u8, from: u8) -> u32 {
    0x7E00_0000 | u32::from(to) << 17 | 0x0B << 9 | 0x100 | u32::from(from)
}

/// `v_lshrrev_b32 v<to>, 16, v<from>`.
fn v_high_half(to: u8, from: u8) -> u32 {
    0x16 << 25 | u32::from(to) << 17 | u32::from(from) << 9 | (128 + 16)
}

/// `code` with each instruction at an offset in `new` replaced by those words (none:
/// left out), the others as they are, and every branch aimed at where its target went.
/// What no instruction reaches (the padding, data) is left out.
fn rewrite(
    code: &[u8],
    list: &[Instruction],
    new: &HashMap<usize, Vec<u32>>,
) -> Result<Vec<u8>, Refused> {
    let mut place = HashMap::new();
    let mut out: Vec<u32> = Vec::new();
    let mut branches = Vec::new();
    for i in list {
        place.insert(i.offset, out.len());
        if let Some(words) = new.get(&i.offset) {
            out.extend(words);
            continue;
        }
        let name = i.name().unwrap_or("");
        if i.encoding == Encoding::Sopp && (name == "s_branch" || name.starts_with("s_cbranch_")) {
            let delta = 4 * i64::from(i.words[0] as u16 as i16);
            let target = usize::try_from(i.offset as i64 + 4 + delta)
                .ok()
                .filter(|&t| t < code.len());
            let Some(target) = target else {
                return refused("a branch out of the code", i.offset as u32);
            };
            branches.push((out.len(), target));
        }
        out.extend(&i.words);
    }
    for (at, target) in branches {
        let Some(&to) = place.get(&target) else {
            return refused("a branch into the middle of an instruction", target as u32);
        };
        let Ok(delta) = i16::try_from(to as i64 - at as i64 - 1) else {
            return refused("a branch too far for its field", target as u32);
        };
        out[at] = out[at] & 0xFFFF_0000 | u32::from(delta as u16);
    }
    Ok(out.iter().flat_map(|w| w.to_le_bytes()).collect())
}

/// An element of a signature part.
struct Sig {
    name: String,
    index: u32,
    /// `D3D_NAME`: 0 none, 1 position, 2 clip distance, 9 front face, 64 target, 65 depth.
    system: u32,
    /// 1 unsigned, 2 signed, 3 float, all of 32 bits.
    comp: u32,
    register: u32,
    mask: u8,
}

const UINT: u32 = 1;
const SINT: u32 = 2;
const FLOAT: u32 = 3;

impl Sig {
    fn new(name: &str, index: u32, system: u32, comp: u32, register: u32, mask: u8) -> Sig {
        Sig {
            name: name.to_owned(),
            index,
            system,
            comp,
            register,
            mask,
        }
    }
}

/// An `ISG1` or `OSG1` part: the count, where the elements start, the elements (32 B:
/// stream, name offset, index, system value, component type, register, mask, minimum
/// precision), the names.
fn signature(elements: &[Sig]) -> Vec<u8> {
    let mut names = Vec::new();
    let mut out = Vec::new();
    for v in [elements.len() as u32, 8] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let names_at = 8 + 32 * elements.len();
    for e in elements {
        let name_at = (names_at + names.len()) as u32;
        names.extend_from_slice(e.name.as_bytes());
        names.push(0);
        for v in [
            0,
            name_at,
            e.index,
            e.system,
            e.comp,
            e.register,
            u32::from(e.mask),
            0,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out.append(&mut names);
    out.resize(out.len().next_multiple_of(4), 0);
    out
}

/// A DXBC container of `parts`.
fn dxbc(parts: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut out = b"DXBC".to_vec();
    out.extend_from_slice(&[0; 16]);
    out.extend_from_slice(&[1, 0, 0, 0]);
    let header = 0x20 + 4 * parts.len();
    let total = header + parts.iter().map(|p| 8 + p.1.len()).sum::<usize>();
    for v in [total as u32, parts.len() as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let mut at = header;
    for (_, data) in parts {
        out.extend_from_slice(&(at as u32).to_le_bytes());
        at += 8 + data.len();
    }
    for (name, data) in parts {
        out.extend_from_slice(&name[..]);
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
    }
    out
}

// The layout `victory_shader::native` reads (its module notes): where the record of each
// stage is named, the record, the stage data after it.
const SLOT_VS: usize = 0x28;
const SLOT_PS: usize = 0x30;
const SLOT_LAST: usize = 0x60;
const ABSENT: u64 = 0xDEAD_BEEF_DEAD_BEEF;
const RECORD_SIZE: usize = 0x54;
const VS_STAGE_DATA: usize = 0x18c;
const PS_PATCHES: usize = 0x14c;
const PS_PATCH: usize = 4 + 10 * 10 * 4;

/// The data of a `DXIL` part holding `program` alone, as `victory_shader::native_programs`
/// reads it: the `XDAT` index with one `FSSM` blob stored as is. Vertex and pixel
/// programs; a pixel program is written without export patches (its code carries its
/// exports as plain values already).
fn part_of(program: &NativeProgram) -> Option<Vec<u8>> {
    let usage = |u: Usage| match u {
        Usage::Generic => 6,
        Usage::ClipDistance => 7,
        Usage::Other(n) => n,
    };
    let root = |r: RootType| match r {
        RootType::Constants => 0u32,
        RootType::Descriptor => 1,
        RootType::Table => 3,
        RootType::ImmediateSampler => 4,
        RootType::ResourceHeap => 5,
        RootType::SamplerHeap => 6,
        RootType::Other(n) => n,
    };
    let (slot, mut stage_data) = match &program.io {
        StageIo::Vs { inputs, outputs }
            if program.stage == HwStage::Vs && inputs.len().max(outputs.len()) <= 32 =>
        {
            let mut data = vec![0u8; VS_STAGE_DATA];
            for (n, i) in inputs.iter().enumerate() {
                let highest = 7 - (i.mask & 0xf | 0x10).leading_zeros() as u8;
                data[0x24 + 5 * n..][..5].copy_from_slice(&[
                    usage(i.usage),
                    i.row,
                    i.mask,
                    i.vgpr,
                    highest,
                ]);
            }
            data[0xc4..][..4].copy_from_slice(&(inputs.len() as u32).to_le_bytes());
            for (n, o) in outputs.iter().enumerate() {
                let flags = u8::from(o.fp16) | u8::from(o.pack2) << 1;
                data[0xc8 + 6 * n..][..6].copy_from_slice(&[
                    usage(o.usage),
                    o.row,
                    o.param,
                    o.row,
                    0,
                    flags,
                ]);
            }
            data[0x188..][..4].copy_from_slice(&(outputs.len() as u32).to_le_bytes());
            (SLOT_VS, data)
        }
        StageIo::Ps {
            inputs,
            input_addr,
            db_shader_control,
            patches,
        } if program.stage == HwStage::Ps && patches.is_empty() && inputs.len() <= 32 => {
            let mut data = vec![0u8; PS_PATCHES + 8 * PS_PATCH];
            for (n, i) in inputs.iter().enumerate() {
                let flags = u8::from(i.flat) | u8::from(i.fp16) << 3 | u8::from(i.pack2) << 4;
                data[0x24 + 8 * n..][..8].copy_from_slice(&[
                    usage(i.usage),
                    i.row,
                    i.mask,
                    i.attr,
                    0,
                    i.row2,
                    0,
                    flags,
                ]);
            }
            data[0x124..][..4].copy_from_slice(&(inputs.len() as u32).to_le_bytes());
            data[0x134..][..4].copy_from_slice(&input_addr.to_le_bytes());
            data[0x138..][..4].copy_from_slice(&db_shader_control.to_le_bytes());
            for mrt in 0..8 {
                data[PS_PATCHES + mrt * PS_PATCH..][..4].copy_from_slice(&u32::MAX.to_le_bytes());
            }
            (SLOT_PS, data)
        }
        _ => return None,
    };
    let record = SLOT_LAST + 8;
    let code_at = record + RECORD_SIZE + stage_data.len();
    let layout_at = code_at + program.code.len();
    let used_at = layout_at + 20 * program.layout.len();
    let mut payload = vec![0u8; record + RECORD_SIZE];
    payload[..8].copy_from_slice(&6u64.to_le_bytes());
    for at in (8..=SLOT_LAST).step_by(8) {
        payload[at..at + 8].copy_from_slice(&ABSENT.to_le_bytes());
    }
    payload[slot..slot + 8].copy_from_slice(&(record as u64).to_le_bytes());
    let mut put =
        |at: usize, bytes: &[u8]| payload[record + at..][..bytes.len()].copy_from_slice(bytes);
    put(0, &(code_at as u64).to_le_bytes());
    put(8, &(program.code.len() as u64).to_le_bytes());
    // (bit 5: 32 lanes)
    put(0x14, &(u32::from(!program.wave64) << 5).to_le_bytes());
    put(0x28, &(layout_at as u64).to_le_bytes());
    put(0x30, &(used_at as u64).to_le_bytes());
    put(0x38, &(program.layout.len() as u32).to_le_bytes());
    put(0x3c, &(program.used.len() as u32).to_le_bytes());
    put(0x50, &u32::from(program.vgprs & 0x3FF).to_le_bytes());
    payload.append(&mut stage_data);
    payload.extend_from_slice(&program.code);
    for p in &program.layout {
        for v in [
            root(p.root),
            p.table_offset_dwords,
            p.sgprs,
            p.base_register,
        ] {
            payload.extend_from_slice(&v.to_le_bytes());
        }
        payload.extend_from_slice(&[p.user_data, p.slot, 0, 0]);
    }
    for u in &program.used {
        let kind = match u.kind {
            ResourceType::Srv => 0,
            ResourceType::Sampler => 1,
            ResourceType::Cbv => 2,
            ResourceType::Uav => 3,
            ResourceType::Other(n) => n,
        };
        payload.extend_from_slice(&[kind, root(u.root) as u8, 0, 0]);
        for v in [u.table_offset_dwords, u.lower_bound, u.stride] {
            payload.extend_from_slice(&v.to_le_bytes());
        }
        payload.extend_from_slice(&[u.dwords, u.user_data, u.slot, 0]);
    }
    // The program header's place, the index of one entry (kind 0x0c: a blob stored as
    // it is), the blob.
    let mut part = vec![0u8; 0x18];
    part.extend_from_slice(b"XDAT");
    for v in [
        1,
        0x24,
        0x0c,
        part.len() as u32 + 20,
        (0x10 + payload.len()) as u32,
    ] {
        part.extend_from_slice(&v.to_le_bytes());
    }
    part.extend_from_slice(b"FSSM");
    part.extend_from_slice(&0x101u32.to_le_bytes());
    part.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    part.append(&mut payload);
    Some(part)
}

fn container(program: &NativeProgram, inputs: &[Sig], outputs: &[Sig]) -> Result<Vec<u8>, Refused> {
    let Some(part) = part_of(program) else {
        return refused(
            "a stage with more inputs or outputs than a program's stage data holds",
            0,
        );
    };
    Ok(dxbc(&[
        (b"ISG1", signature(inputs)),
        (b"OSG1", signature(outputs)),
        (b"DXIL", part),
    ]))
}

/// The PC format a typed vertex load of buffer format `format` reads, and the type the
/// values arrive as.
fn typed_format(format: u8) -> Option<(u32, u32)> {
    Some(match format {
        1 => (61, FLOAT),  // 8 unorm
        2 => (63, FLOAT),  // 8 snorm
        5 => (62, UINT),   // 8 uint
        6 => (64, SINT),   // 8 sint
        7 => (56, FLOAT),  // 16 unorm
        8 => (58, FLOAT),  // 16 snorm
        11 => (57, UINT),  // 16 uint
        12 => (59, SINT),  // 16 sint
        13 => (54, FLOAT), // 16 float
        14 => (49, FLOAT), // 8_8 unorm
        15 => (51, FLOAT), // 8_8 snorm
        18 => (50, UINT),  // 8_8 uint
        19 => (52, SINT),  // 8_8 sint
        20 => (42, UINT),  // 32 uint
        21 => (43, SINT),  // 32 sint
        22 => (41, FLOAT), // 32 float
        23 => (35, FLOAT), // 16_16 unorm
        24 => (37, FLOAT), // 16_16 snorm
        27 => (36, UINT),  // 16_16 uint
        28 => (38, SINT),  // 16_16 sint
        29 => (34, FLOAT), // 16_16 float
        50 => (24, FLOAT), // 2_10_10_10 unorm
        54 => (25, UINT),  // 2_10_10_10 uint
        56 => (28, FLOAT), // 8_8_8_8 unorm
        57 => (31, FLOAT), // 8_8_8_8 snorm
        60 => (30, UINT),  // 8_8_8_8 uint
        61 => (32, SINT),  // 8_8_8_8 sint
        62 => (17, UINT),  // 32_32 uint
        63 => (18, SINT),  // 32_32 sint
        64 => (16, FLOAT), // 32_32 float
        65 => (11, FLOAT), // 16_16_16_16 unorm
        66 => (13, FLOAT), // 16_16_16_16 snorm
        69 => (12, UINT),  // 16_16_16_16 uint
        70 => (14, SINT),  // 16_16_16_16 sint
        71 => (10, FLOAT), // 16_16_16_16 float
        72 => (7, UINT),   // 32_32_32 uint
        73 => (8, SINT),   // 32_32_32 sint
        74 => (6, FLOAT),  // 32_32_32 float
        75 => (3, UINT),   // 32_32_32_32 uint
        76 => (4, SINT),   // 32_32_32_32 sint
        77 => (2, FLOAT),  // 32_32_32_32 float
        _ => return None,
    })
}

/// One to four unsigned 32-bit values: what an element loaded as dwords is read as when
/// its own format is not of 32-bit components.
const RAW_FORMATS: [u32; 4] = [42, 17, 7, 3];

/// The second operand of `s_bfe_u32` that keeps the low eight bits (a width of 8 from
/// bit 0): what is left of the high half of a 40-bit address.
const LOW_EIGHT_BITS: u32 = 8 << 16;

struct VertexMade {
    container: Vec<u8>,
    fetched: Vec<(usize, u32)>,
    /// The channels of each parameter it exports.
    params: Vec<u8>,
}

/// One vertex fetch: the load at `at` of `n` channels into `reg` on, of the title's
/// element `element`, which the host reads as `format` and hands over as `comp`.
struct Fetch {
    at: usize,
    reg: u8,
    n: u8,
    element: usize,
    format: u32,
    comp: u32,
}

fn vertex_stage(
    stage: &Stage,
    elements: &[Element],
    link: &Link,
    flat: u32,
    first: &Learned,
) -> Result<VertexMade, Refused> {
    let d = decoded(stage, first)?;
    let p = program(&d, stage.vgprs)?;
    let entry = |reg: Reg| p.inputs.iter().find(|i| i.0 == reg).map(|i| i.1);
    let (s0, s1, s2, v0) = (
        entry(Reg::S(0)),
        entry(Reg::S(1)),
        entry(Reg::S(2)),
        entry(Reg::V(0)),
    );
    // What the fetch is made of, by value: the table's address (its high half before and
    // after the mask), the descriptor of each slot, the index of the vertex.
    let (mut table_low, mut table_high_whole, mut table_high) =
        (HashSet::new(), HashSet::new(), HashSet::new());
    let mut descriptors: HashMap<Value, (u32, u8)> = HashMap::new();
    let mut index = HashSet::new();
    let mut by_products = HashSet::new();
    let mut new: HashMap<usize, Vec<u32>> = HashMap::new();
    let mut fetches: Vec<Fetch> = Vec::new();
    let is = |set: &HashSet<Value>, v: Option<Value>| v.is_some_and(|v| set.contains(&v));
    // The fetch stands at the program's start, before any branch.
    for inst in &p.blocks[0].insts {
        let at = inst.machine.offset;
        let same = |reg: Reg, v: Option<Value>| v.is_some() && inst.read(reg) == v;
        match (inst.name(), &inst.fields) {
            (
                "s_mov_b64",
                Fields::Sop {
                    dst: Some(Operand::Scalar { code: to, .. }),
                    src,
                    ..
                },
            ) if matches!(src[..], [Operand::Scalar { code: 0, .. }])
                && same(Reg::S(0), s0)
                && same(Reg::S(1), s1) =>
            {
                table_low.extend(inst.write(Reg::S(*to)));
                table_high_whole.extend(inst.write(Reg::S(to + 1)));
                new.insert(at, Vec::new());
            }
            (
                "s_bfe_u32",
                Fields::Sop {
                    dst: Some(Operand::Scalar { code: to, .. }),
                    src,
                    ..
                },
            ) if matches!(src[..], [Operand::Scalar { code, .. }, Operand::Literal(LOW_EIGHT_BITS)]
                    if is(&table_high_whole, inst.read(Reg::S(code)))) =>
            {
                table_high.extend(inst.write(Reg::S(*to)));
                by_products.extend(inst.write(Reg::Scc));
                new.insert(at, Vec::new());
            }
            (
                "s_load_dwordx4",
                Fields::Smem {
                    data: Some(Operand::Scalar { code: to, .. }),
                    base: Operand::Scalar { code: base, .. },
                    offset,
                    soffset: Operand::Scalar { code: NULL, .. },
                    ..
                },
            ) if is(&table_low, inst.read(Reg::S(*base)))
                && is(&table_high, inst.read(Reg::S(base + 1))) =>
            {
                let Some(slot) = u32::try_from(*offset)
                    .ok()
                    .filter(|o| o.is_multiple_of(16))
                    .map(|o| o / 16)
                else {
                    return refused(
                        "a vertex buffer descriptor at an offset not understood",
                        at as u32,
                    );
                };
                for k in 0..4 {
                    descriptors.extend(inst.write(Reg::S(to + k)).map(|v| (v, (slot, k))));
                }
                new.insert(at, Vec::new());
            }
            ("v_add_nc_u32", Fields::Valu(v))
                if matches!(
                    v.src[..],
                    [
                        Operand::Scalar { code: 2, .. },
                        Operand::Vector { reg: 0, .. }
                    ] | [
                        Operand::Vector { reg: 0, .. },
                        Operand::Scalar { code: 2, .. }
                    ]
                ) && same(Reg::S(2), s2)
                    && same(Reg::V(0), v0) =>
            {
                let Some(Operand::Vector { reg, .. }) = v.dst else {
                    return refused("a vertex index not understood", at as u32);
                };
                index.extend(inst.write(Reg::V(reg)));
                new.insert(at, Vec::new());
            }
            (
                name,
                Fields::Buffer {
                    data,
                    addr,
                    rsrc: Operand::Scalar { code: rsrc, .. },
                    soffset,
                    offset,
                    offen,
                    idxen,
                    format,
                    lds,
                    tfe,
                    ..
                },
            ) if is_descriptor(&descriptors, inst, *rsrc).is_some() => {
                let slot = is_descriptor(&descriptors, inst, *rsrc).unwrap_or(0);
                let n = match name {
                    "buffer_load_dword" | "tbuffer_load_format_x" => 1,
                    "buffer_load_dwordx2" | "tbuffer_load_format_xy" => 2,
                    "buffer_load_dwordx3" | "tbuffer_load_format_xyz" => 3,
                    "buffer_load_dwordx4" | "tbuffer_load_format_xyzw" => 4,
                    _ => return refused("a vertex fetch of a form not seen", at as u32),
                };
                let (Some(Operand::Vector { reg, dwords }), Operand::Vector { reg: by, .. }) =
                    (data, addr)
                else {
                    return refused("a vertex fetch of a form not seen", at as u32);
                };
                // The element of the vertex the index names, from the slot's start.
                let plain = *idxen
                    && !*offen
                    && !*lds
                    && !*tfe
                    && *soffset == Operand::Const(128)
                    && *dwords == n;
                if !plain || !is(&index, inst.read(Reg::V(*by))) {
                    return refused("a vertex fetch of a form not seen", at as u32);
                }
                let Some(element) = elements
                    .iter()
                    .position(|e| e.slot == slot && e.offset == u32::from(*offset))
                else {
                    return refused(
                        "a vertex fetch no element of the input layout names",
                        u32::from(*offset),
                    );
                };
                let e = &elements[element];
                if e.per_instance {
                    return refused("a vertex fetch of a per-instance element", element as u32);
                }
                let (host, comp) = match format {
                    Some(f) => {
                        let Some((host, comp)) = typed_format(*f) else {
                            return refused(
                                "a vertex fetch of a format not translated",
                                u32::from(*f),
                            );
                        };
                        if host != e.format {
                            return refused(
                                "a vertex fetch of another format than its element",
                                e.format,
                            );
                        }
                        (host, comp)
                    }
                    // Dwords as they are. An element of 32-bit components is read as the
                    // format the title names (a float's bits arrive as the float, as
                    // they do through a fetch routine); any other as unsigned values.
                    None if e.bytes == 4 * u32::from(n) => match e.format {
                        2 | 6 | 16 | 41 => (e.format, FLOAT),
                        3 | 7 | 17 | 42 => (e.format, UINT),
                        4 | 8 | 18 | 43 => (e.format, SINT),
                        _ => (RAW_FORMATS[usize::from(n) - 1], UINT),
                    },
                    None => {
                        return refused(
                            "a vertex fetch of another size than its element",
                            e.format,
                        );
                    }
                };
                fetches.push(Fetch {
                    at,
                    reg: *reg,
                    n,
                    element,
                    format: host,
                    comp,
                });
            }
            _ => {}
        }
    }
    // Nothing else may see the fetch's values, nor the vertex index, nor what else the
    // hardware leaves in VGPRs (primitive and instance ids were not seen read).
    let fetch_sites: HashSet<usize> = new
        .keys()
        .copied()
        .chain(fetches.iter().map(|f| f.at))
        .collect();
    let mut kept: HashSet<Value> = [s0, s1, s2].into_iter().flatten().collect();
    kept.extend(
        table_low
            .iter()
            .chain(&table_high_whole)
            .chain(&table_high)
            .chain(&index)
            .chain(&by_products),
    );
    kept.extend(descriptors.keys());
    let entry_vectors: HashSet<Value> = p
        .inputs
        .iter()
        .filter(|i| matches!(i.0, Reg::V(_)))
        .map(|i| i.1)
        .collect();
    for block in &p.blocks {
        if block
            .phis
            .iter()
            .any(|phi| phi.args.iter().any(|a| kept.contains(a)))
        {
            return refused(
                "a vertex fetch value kept across a branch",
                block.offset as u32,
            );
        }
        for inst in block
            .insts
            .iter()
            .filter(|i| !fetch_sites.contains(&i.machine.offset))
        {
            let sources = vector_sources(inst);
            for &(reg, v) in &inst.reads {
                let vector = match reg {
                    Reg::V(n) if !sources.contains(&n) => continue,
                    Reg::V(_) => true,
                    _ => false,
                };
                if kept.contains(&v) {
                    return refused(
                        "a use of the vertex fetch's values that was not seen",
                        inst.machine.offset as u32,
                    );
                }
                if vector && entry_vectors.contains(&v) {
                    return refused(
                        "a vertex system value read (vertex, primitive or instance id)",
                        inst.machine.offset as u32,
                    );
                }
            }
        }
    }
    // Each fetch as moves from registers past the program's own, four a fetch.
    let base = stage.vgprs;
    if usize::from(base) + 4 * fetches.len() > 256 {
        return refused("no registers left for the vertex inputs", u32::from(base));
    }
    let mut rows: Vec<(usize, u32, u32, u8)> = Vec::new();
    let mut inputs = Vec::new();
    for (k, f) in fetches.iter().enumerate() {
        let from = (base + 4 * k as u16) as u8;
        new.insert(f.at, (0..f.n).map(|c| v_mov(f.reg + c, from + c)).collect());
        let mask = (1u8 << f.n) - 1;
        let row = match rows.iter().position(|r| r.0 == f.element) {
            Some(row) if (rows[row].1, rows[row].2) == (f.format, f.comp) => {
                rows[row].3 |= mask;
                row
            }
            Some(_) => return refused("one element fetched as two formats", f.element as u32),
            None => {
                rows.push((f.element, f.format, f.comp, mask));
                rows.len() - 1
            }
        };
        inputs.push(VsInput {
            usage: Usage::Generic,
            row: row as u8,
            mask,
            vgpr: from,
        });
    }
    // Its exports: the position whole, the parameters the registers count, the clip
    // distances the clipper reads.
    let mut params = vec![0u8; usize::from(link.params)];
    let (mut position, mut distances) = (false, 0u8);
    for i in &d.list {
        let Fields::Exp {
            target, src, compr, ..
        } = i.fields(true)
        else {
            continue;
        };
        let mask = (0..4)
            .filter(|&c| src[c].is_some())
            .fold(0u8, |m, c| m | 1 << c);
        match target {
            _ if compr => return refused("a compressed vertex export", i.offset as u32),
            12 if mask == 0xf => position = true,
            13 => distances |= mask,
            32..=63 if usize::from(target - 32) < params.len() => {
                params[usize::from(target - 32)] |= mask
            }
            _ => return refused("a vertex export that is not translated", u32::from(target)),
        }
    }
    if !position {
        return refused("a vertex program that does not export a position", 0);
    }
    if params.iter().any(|&m| !matches!(m, 1 | 3 | 7 | 15)) {
        return refused(
            "a parameter the registers count that is not exported whole",
            u32::from(link.params),
        );
    }
    let clip = (1u8 << link.clip_distances.min(4)) - 1;
    if link.clip_distances > 4 || distances != clip {
        return refused(
            "clip distances other than the registers say",
            u32::from(distances),
        );
    }
    let mut outputs = vec![Sig::new("SV_Position", 0, 1, FLOAT, 0, 0xf)];
    for (n, &mask) in params.iter().enumerate() {
        let comp = if flat >> n & 1 != 0 { UINT } else { FLOAT };
        outputs.push(Sig::new("PARAM", n as u32, 0, comp, 1 + n as u32, mask));
    }
    if clip != 0 {
        outputs.push(Sig::new(
            "SV_ClipDistance",
            0,
            2,
            FLOAT,
            1 + params.len() as u32,
            clip,
        ));
    }
    let signature: Vec<Sig> = rows
        .iter()
        .enumerate()
        .map(|(row, &(element, _, comp, mask))| {
            Sig::new(
                &elements[element].name,
                elements[element].index,
                0,
                comp,
                row as u32,
                mask,
            )
        })
        .collect();
    let native = NativeProgram {
        stage: HwStage::Vs,
        wave64: true,
        vgprs: base + 4 * fetches.len() as u16,
        layout: d.meta.layout.clone(),
        used: d.meta.used.clone(),
        io: StageIo::Vs {
            inputs,
            outputs: (0..params.len() as u8)
                .map(|n| VsOutput {
                    usage: Usage::Generic,
                    row: 1 + n,
                    param: n,
                    fp16: false,
                    pack2: false,
                })
                .collect(),
        },
        code: rewrite(d.code, &d.list, &new)?,
    };
    Ok(VertexMade {
        container: container(&native, &signature, &outputs)?,
        fetched: rows.iter().map(|r| (r.0, r.1)).collect(),
        params,
    })
}

/// The slot whose descriptor `inst` reads its four dwords of from `code` on.
fn is_descriptor(
    descriptors: &HashMap<Value, (u32, u8)>,
    inst: &ir::Inst,
    code: u8,
) -> Option<u32> {
    let dword = |k: u8| {
        inst.read(Reg::S(code + k))
            .and_then(|v| descriptors.get(&v))
            .copied()
    };
    let (slot, _) = dword(0)?;
    (0..4).all(|k| dword(k) == Some((slot, k))).then_some(slot)
}

/// The channels of each attribute a pixel program reads: interpolated, and of one vertex.
fn attribute_reads(d: &Decoded) -> Result<Vec<(u8, u8)>, Refused> {
    let mut reads: Vec<(u8, u8)> = Vec::new();
    for i in &d.list {
        let name = i.name().unwrap_or("");
        match i.fields(true) {
            Fields::Vintrp {
                attr: Operand::Attr { index, chan, .. },
                ..
            } => {
                let index = usize::from(index);
                if reads.len() <= index {
                    reads.resize(index + 1, (0, 0));
                }
                match name {
                    "v_interp_mov_f32" => reads[index].1 |= 1 << chan,
                    _ => reads[index].0 |= 1 << chan,
                }
            }
            _ if name.starts_with("v_interp_") => {
                return refused("an interpolation of a form not seen", i.offset as u32);
            }
            _ => {}
        }
    }
    Ok(reads)
}

/// How many VGPRs each bit of `SPI_PS_INPUT_ADDR` gives a pixel program, in order.
const PS_INPUT_VGPRS: [u8; 16] = [2, 2, 2, 3, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1];
/// Its bits the translation has a host value for: the barycentrics, the position, the
/// front face.
const PS_INPUTS_TAKEN: u32 = 0x1F7F;

fn pixel_stage(
    stage: &Stage,
    d: &Decoded,
    reads: &[(u8, u8)],
    params: &[u8],
    flat: u32,
    link: &Link,
) -> Result<Vec<u8>, Refused> {
    for (k, r) in reads.iter().enumerate() {
        if params.get(k).is_none_or(|&given| (r.0 | r.1) & !given != 0) {
            return refused(
                "an attribute read that the vertex program does not export",
                k as u32,
            );
        }
    }
    if link.input_addr & !PS_INPUTS_TAKEN != 0 {
        return refused(
            "a pixel system input that is not translated",
            link.input_addr,
        );
    }
    let given: u8 = (0..16)
        .filter(|bit| link.input_addr >> bit & 1 != 0)
        .map(|bit| PS_INPUT_VGPRS[bit])
        .sum();
    let p = program(d, stage.vgprs)?;
    let entry_vectors: HashSet<Value> = p
        .inputs
        .iter()
        .filter(|i| matches!(i.0, Reg::V(_)))
        .map(|i| i.1)
        .collect();
    for inst in p.blocks.iter().flat_map(|b| &b.insts) {
        let sources = vector_sources(inst);
        for &(reg, v) in &inst.reads {
            if let Reg::V(n) = reg
                && n >= given
                && sources.contains(&n)
                && entry_vectors.contains(&v)
            {
                return refused(
                    "a pixel input register the input address does not give",
                    n.into(),
                );
            }
        }
    }
    // The exports: a colour in its target's export format, and depth.
    let unpacked = stage.vgprs;
    let mut new: HashMap<usize, Vec<u32>> = HashMap::new();
    let mut targets = [0u8; 8];
    let mut depth = false;
    for i in &d.list {
        let Fields::Exp {
            target, src, compr, ..
        } = i.fields(true)
        else {
            continue;
        };
        let mask = (0..4)
            .filter(|&c| src[c].is_some())
            .fold(0u8, |m, c| m | 1 << c);
        let vector = |c: usize| match src[c] {
            Some(Operand::Vector { reg, .. }) => reg,
            _ => 0,
        };
        match target {
            0..=7 => {
                let n = usize::from(target);
                if link.integer_targets >> n & 1 != 0 {
                    return refused("a colour export to an integer render target", n as u32);
                }
                let format = link.col_format >> (4 * n) & 0xf;
                targets[n] |= match (format, compr, mask) {
                    // 32_R, 32_GR and 32_ABGR: the values as they are.
                    (1, false, 1) | (2, false, 3) | (9, false, 0xf) => mask,
                    // FP16_ABGR: two 16-bit floats a dword.
                    (4, true, 3 | 0xf) => {
                        if unpacked > 252 {
                            return refused(
                                "no registers left to unpack an export into",
                                u32::from(unpacked),
                            );
                        }
                        let to = unpacked as u8;
                        let mut words = Vec::new();
                        for pair in 0..(mask.count_ones() / 2) as usize {
                            let (low, high, from) = (
                                to + 2 * pair as u8,
                                to + 2 * pair as u8 + 1,
                                vector(2 * pair),
                            );
                            words.extend([
                                v_cvt_f32_f16(low, from),
                                v_high_half(high, from),
                                v_cvt_f32_f16(high, high),
                            ]);
                        }
                        let fields = |c: u8| {
                            if mask >> c & 1 != 0 {
                                u32::from(to + c) << (8 * c)
                            } else {
                                0
                            }
                        };
                        words.extend([i.words[0] & !(1 << 10), (0..4).map(fields).sum::<u32>()]);
                        new.insert(i.offset, words);
                        mask
                    }
                    _ => {
                        return refused(
                            "a colour export of a format or form that is not translated",
                            format << 8 | u32::from(mask),
                        );
                    }
                };
            }
            8 if mask == 1 && !compr => depth = true,
            9 => {}
            _ => return refused("a pixel export that is not translated", u32::from(target)),
        }
    }
    // Position, then every parameter with the vertex program's own mask, so that the
    // two signatures agree whatever the pixel program reads of them.
    let mut inputs = vec![Sig::new("SV_Position", 0, 1, FLOAT, 0, 0xf)];
    for (n, &mask) in params.iter().enumerate() {
        let comp = if flat >> n & 1 != 0 { UINT } else { FLOAT };
        inputs.push(Sig::new("PARAM", n as u32, 0, comp, 1 + n as u32, mask));
    }
    if link.input_addr >> 12 & 1 != 0 {
        inputs.push(Sig::new(
            "SV_IsFrontFace",
            0,
            9,
            UINT,
            1 + params.len() as u32,
            1,
        ));
    }
    let mut outputs: Vec<Sig> = (0..8)
        .filter(|&n| targets[n] != 0)
        .map(|n| Sig::new("SV_Target", n as u32, 64, FLOAT, n as u32, targets[n]))
        .collect();
    if depth {
        outputs.push(Sig::new("SV_Depth", 0, 65, FLOAT, u32::MAX, 1));
    }
    let native = NativeProgram {
        stage: HwStage::Ps,
        wave64: true,
        vgprs: if new.is_empty() {
            stage.vgprs
        } else {
            unpacked + 4
        },
        layout: d.meta.layout.clone(),
        used: d.meta.used.clone(),
        io: StageIo::Ps {
            inputs: (0..params.len() as u8)
                .map(|k| PsInput {
                    usage: Usage::Generic,
                    row: 1 + k,
                    mask: params[usize::from(k)],
                    attr: k,
                    flat: flat >> k & 1 != 0,
                    fp16: false,
                    pack2: false,
                    row2: 0,
                })
                .collect(),
            input_addr: link.input_addr,
            db_shader_control: 0,
            patches: Vec::new(),
        },
        code: rewrite(d.code, &d.list, &new)?,
    };
    container(&native, &inputs, &outputs)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Code of our own, put together from the encodings of the instruction set.
    pub(crate) mod asm {
        pub(crate) const S_ENDPGM: u32 = 0xBF81_0000;
        pub(crate) const S_NOP: u32 = 0xBF80_0000;

        /// A `v_nop` whose operand fields and literal hold eight bytes of a hash.
        pub(crate) fn hash(bytes: &[u8]) -> [u32; 3] {
            [
                0xD580_0000 | u32::from(bytes[0]) | u32::from(bytes[1]) << 8,
                0xFF << 18 | 0x100 << 9 | u32::from(bytes[3]) << 9 | 0x100 | u32::from(bytes[2]),
                u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            ]
        }
        pub(crate) fn s_mov_b64(to: u32, from: u32) -> u32 {
            0xBE80_0000 | to << 16 | 4 << 8 | from
        }
        pub(crate) fn s_mov_b32_zero(to: u32) -> u32 {
            0xBE80_0000 | to << 16 | 3 << 8 | 0x80
        }
        pub(crate) fn s_bfe_u32(to: u32, from: u32, literal: u32) -> [u32; 2] {
            [
                0x8000_0000 | 0x27 << 23 | to << 16 | 0xFF << 8 | from,
                literal,
            ]
        }
        pub(crate) fn s_load_dwordx4(to: u32, base: u32, offset: u32) -> [u32; 2] {
            [
                0xF400_0000 | 2 << 18 | to << 6 | base >> 1,
                0xFA00_0000 | offset,
            ]
        }
        pub(crate) fn s_buffer_load_dword(to: u32, base: u32, offset: u32) -> [u32; 2] {
            [
                0xF400_0000 | 8 << 18 | to << 6 | base >> 1,
                0xFA00_0000 | offset,
            ]
        }
        pub(crate) fn v_add_nc_u32(to: u32, scalar: u32, vector: u32) -> u32 {
            0x25 << 25 | to << 17 | vector << 9 | scalar
        }
        pub(crate) fn v_mul_f32(to: u32, a: u32, b: u32) -> u32 {
            8 << 25 | to << 17 | b << 9 | 0x100 | a
        }
        /// A scalar register times a vector one.
        pub(crate) fn v_mul_f32_s(to: u32, scalar: u32, b: u32) -> u32 {
            8 << 25 | to << 17 | b << 9 | scalar
        }
        pub(crate) fn v_mov_one(to: u32) -> u32 {
            0x7E00_0000 | to << 17 | 1 << 9 | 0xF2
        }
        /// `buffer_load_dword*` of `n` dwords, indexed.
        pub(crate) fn buffer_load(n: u32, to: u32, index: u32, rsrc: u32, offset: u32) -> [u32; 2] {
            let op = [12, 13, 15, 14][n as usize - 1];
            [
                0xE000_0000 | op << 18 | 1 << 13 | offset,
                0x80 << 24 | (rsrc / 4) << 16 | to << 8 | index,
            ]
        }
        /// `tbuffer_load_format_*` of `n` channels, indexed.
        pub(crate) fn tbuffer_load(
            n: u32,
            format: u32,
            to: u32,
            index: u32,
            rsrc: u32,
            offset: u32,
        ) -> [u32; 2] {
            [
                0xE800_0000 | format << 19 | (n - 1) << 16 | 1 << 13 | offset,
                0x80 << 24 | (rsrc / 4) << 16 | to << 8 | index,
            ]
        }
        /// `exp`: `en` the channels, `flags` of done (2), compressed (1) and valid mask (4).
        pub(crate) fn exp(target: u32, en: u32, flags: u32, src: [u32; 4]) -> [u32; 2] {
            [
                0xF800_0000 | flags << 10 | target << 4 | en,
                src[0] | src[1] << 8 | src[2] << 16 | src[3] << 24,
            ]
        }
        /// Half `half` (0 or 1) of the interpolation of a channel, or one vertex's value (2).
        pub(crate) fn v_interp(half: u32, to: u32, by: u32, attr: u32, chan: u32) -> u32 {
            0xC800_0000 | to << 18 | half << 16 | attr << 10 | chan << 8 | by
        }
        pub(crate) fn v_cvt_pkrtz(to: u32, a: u32, b: u32) -> u32 {
            0x2F << 25 | to << 17 | b << 9 | 0x100 | a
        }
        pub(crate) fn s_mov_m0(from: u32) -> u32 {
            0xBE80_0000 | 124 << 16 | 3 << 8 | from
        }
        pub(crate) fn s_cbranch_execz(delta: i16) -> u32 {
            0xBF80_0000 | 8 << 16 | u32::from(delta as u16)
        }
    }

    pub(crate) const HASH: [u8; 16] = *b"a hash of ours!\0";

    /// A code piece: the hash, `body`, the end, and padding to 64 bytes as the pieces
    /// have it. Returns it with its size in dwords without the padding.
    pub(crate) fn code(body: &[u32]) -> (Vec<u8>, u32) {
        let mut words: Vec<u32> = [asm::hash(&HASH[..8]), asm::hash(&HASH[8..])].concat();
        words.extend(body);
        words.push(asm::S_ENDPGM);
        let dwords = words.len() as u32;
        // (`s_code_end`)
        words.resize(words.len().next_multiple_of(16), 0xBF9F_0000);
        (words.iter().flat_map(|w| w.to_le_bytes()).collect(), dwords)
    }

    /// A used-resource record: resource type, root type, table offset, register, stride,
    /// descriptor dwords, user-data dword, root slot.
    pub(crate) type Used = (u8, u8, u32, u32, u32, u8, u8, u8);

    /// What our metadata holds where the layer does not understand a header: numbers of
    /// our own (a real program's are learned from the first of a run).
    const HEADER: [u32; 2] = [0x77, 0x123];

    /// Program metadata for code of `dwords` with those records (and after them a
    /// record each of the kind the layer does not read).
    pub(crate) fn meta(dwords: u32, used: &[Used]) -> Vec<u8> {
        let records = 2 * used.len() as u32 + 1;
        let mut out = Vec::new();
        for v in [
            HEADER[0],
            4 + 32 * records,
            dwords,
            HEADER[1] | records << 15,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for &(kind, root, table, register, stride, dwords, user_data, slot) in used {
            out.extend_from_slice(&RECORD_USED.to_le_bytes());
            out.extend_from_slice(&[kind, root, 0, 0]);
            for v in [table, register, stride] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&[dwords, user_data, slot, 0]);
            out.extend_from_slice(&[0xA5; 8]);
        }
        for _ in used {
            out.extend_from_slice(&RECORD_VIEW.to_le_bytes());
            out.extend_from_slice(&[0x5A; 28]);
        }
        out.extend_from_slice(&RECORD_HASH.to_le_bytes());
        out.extend_from_slice(&HASH);
        out.extend_from_slice(&[0; 12]);
        out
    }

    pub(crate) fn element(name: &str, format: u32, bytes: u32, offset: u32) -> Element {
        Element {
            name: name.into(),
            index: 0,
            format,
            bytes,
            slot: 0,
            offset,
            per_instance: false,
        }
    }

    /// A layout of our own: two floats at 4, four signed normalised bytes at 12, a
    /// colour at 16 that the programs below do not fetch.
    pub(crate) fn elements() -> Vec<Element> {
        vec![
            element("PLACE", 16, 8, 4),
            element("BEND", 31, 4, 12),
            element("TINT", 28, 4, 16),
        ]
    }

    /// A vertex program of the form seen: the table's address from `s[0:1]`, slot 0's
    /// descriptor, the index, two fetches, a constant from a table of the root
    /// signature, the position and one parameter of two channels.
    pub(crate) fn vertex_body() -> Vec<u32> {
        let mut body = vec![asm::s_mov_b32_zero(9), asm::s_mov_b64(12, 0)];
        body.extend(asm::s_bfe_u32(13, 13, LOW_EIGHT_BITS));
        body.extend(asm::s_load_dwordx4(16, 8, 0x30));
        body.extend(asm::s_load_dwordx4(12, 12, 0));
        body.push(asm::v_add_nc_u32(0, 2, 0));
        body.extend(asm::buffer_load(2, 1, 0, 12, 4));
        body.extend(asm::tbuffer_load(4, 57, 4, 0, 12, 12));
        body.extend(asm::s_buffer_load_dword(20, 16, 8));
        body.extend([
            asm::v_mul_f32_s(1, 20, 1),
            asm::v_mul_f32_s(2, 20, 2),
            asm::v_mov_one(3),
        ]);
        body.extend(asm::exp(12, 0xf, 2, [1, 2, 3, 3]));
        body.extend(asm::exp(32, 0x3, 0, [4, 5, 0, 0]));
        body
    }

    /// A pixel program of the form seen: the parameter interpolated, and exported as
    /// two 16-bit floats a dword.
    pub(crate) fn pixel_body() -> Vec<u32> {
        let mut body = vec![asm::s_mov_m0(9)];
        body.extend([asm::v_interp(0, 2, 0, 0, 0), asm::v_interp(0, 3, 0, 0, 1)]);
        body.extend([asm::v_interp(1, 2, 1, 0, 0), asm::v_interp(1, 3, 1, 0, 1)]);
        body.extend([asm::v_cvt_pkrtz(2, 2, 3), asm::v_cvt_pkrtz(3, 3, 2)]);
        body.extend(asm::exp(0, 0xf, 7, [2, 3, 0, 0]));
        body
    }

    /// The cbuffer of the vertex program above: table offset 12 dwords of root slot 0,
    /// whose address is user-data dword 8.
    pub(crate) const VERTEX_USED: [Used; 1] = [(2, 3, 12, 0, 0, 4, 8, 0)];

    pub(crate) fn link() -> Link {
        Link {
            col_format: 4,
            input_addr: 2,
            params: 1,
            clip_distances: 0,
            flat_shaded: 0,
            integer_targets: 0,
        }
    }

    fn text(code: &[u8]) -> Vec<String> {
        gfx10::decode(code)
            .unwrap()
            .iter()
            .map(|i| i.text(true))
            .collect()
    }

    fn vertex(body: &[u32], elements: &[Element], link: &Link) -> Result<VertexMade, Refused> {
        let (code, dwords) = code(body);
        vertex_stage(
            &Stage {
                code: &code,
                meta: &meta(dwords, &VERTEX_USED),
                vgprs: 8,
            },
            elements,
            link,
            0,
            &Learned::new(),
        )
    }

    fn what<T>(r: Result<T, Refused>) -> &'static str {
        r.err().map_or("taken", |e| e.what)
    }

    /// The instructions the rewriting writes are the ones meant.
    #[test]
    fn the_written_instructions_decode_as_meant() {
        let words = [
            v_mov(9, 200),
            v_cvt_f32_f16(250, 3),
            v_high_half(251, 3),
            asm::S_NOP,
            asm::S_ENDPGM,
        ];
        let code: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(
            text(&code),
            [
                "v_mov_b32 v9, v200",
                "v_cvt_f32_f16 v250, v3",
                "v_lshrrev_b32 v251, 16, v3",
                "s_nop 0x0000",
                "s_endpgm"
            ]
        );
    }

    #[test]
    fn metadata_gives_the_resources_and_where_their_addresses_arrive() {
        let used: [Used; 3] = [
            (1, 4, 0, 5, 0, 4, 0, 3),
            (0, 3, 24, 40, 16, 8, 8, 1),
            (2, 1, 0, 2, 0, 4, 10, 6),
        ];
        let m = metadata(&meta(70, &used), &Learned::new()).unwrap();
        assert_eq!((m.code_bytes, m.hash), (280, HASH));
        assert_eq!(m.used.len(), 3);
        assert_eq!(
            m.used[1],
            UsedResource {
                kind: ResourceType::Srv,
                root: RootType::Table,
                table_offset_dwords: 24,
                lower_bound: 40,
                stride: 16,
                dwords: 8,
                user_data: 8,
                slot: 1,
            }
        );
        // The table in one SGPR, the root view in two, the immediate sampler in none.
        let registers: Vec<_> = m
            .layout
            .iter()
            .map(|p| (p.root, p.user_data, p.sgprs, p.slot))
            .collect();
        assert_eq!(
            registers,
            [(RootType::Table, 8, 1, 1), (RootType::Descriptor, 10, 2, 6)]
        );

        let good = meta(70, &used);
        let with = |at: usize, byte: u8| {
            let mut bad = good.clone();
            bad[at] = byte;
            what(metadata(&bad, &Learned::new()))
        };
        assert_eq!(with(4, 0), "a program metadata header not understood");
        assert_eq!(with(13, 0x05), "a program metadata header not understood");
        assert_eq!(
            with(0x10, 0x44),
            "a program metadata record of an unknown kind"
        );
        assert_eq!(with(0x15, 0), "a resource of a root type not seen");
        assert_eq!(
            what(metadata(&good[..good.len() - 4], &Learned::new())),
            "program metadata of a size not seen"
        );
        // What is not understood of the header is held to the first program's: the
        // first word, and the low bits of the fourth.
        const DIFFERS: &str = "a program metadata header that differs from the first program's";
        let first = Learned::new();
        assert!(metadata(&good, &first).is_ok());
        let held = |at: usize, bit: u8, first: &Learned| {
            let mut other = good.clone();
            other[at] ^= bit;
            metadata(&other, first).err().map(|e| (e.what, e.detail))
        };
        assert_eq!(held(1, 0x10, &first), Some((DIFFERS, 0)));
        assert_eq!(held(12, 0x02, &first), Some((DIFFERS, 12)));
        assert!(metadata(&good, &first).is_ok());
        // A run that begins with the other program holds this one to that.
        let again = Learned::new();
        assert_eq!(held(1, 0x10, &again), None);
        assert_eq!(what(metadata(&good, &again)), DIFFERS);
    }

    /// A program written as a part reads back as it was.
    #[test]
    fn a_program_written_as_a_part_reads_back() {
        let m = metadata(
            &meta(1, &[(0, 3, 24, 40, 16, 8, 8, 1), (1, 4, 0, 5, 0, 4, 0, 3)]),
            &Learned::new(),
        )
        .unwrap();
        let vertex = NativeProgram {
            stage: HwStage::Vs,
            wave64: true,
            vgprs: 28,
            layout: m.layout.clone(),
            used: m.used.clone(),
            io: StageIo::Vs {
                inputs: vec![
                    VsInput {
                        usage: Usage::Generic,
                        row: 0,
                        mask: 7,
                        vgpr: 24,
                    },
                    VsInput {
                        usage: Usage::Generic,
                        row: 2,
                        mask: 15,
                        vgpr: 28,
                    },
                ],
                outputs: vec![VsOutput {
                    usage: Usage::Generic,
                    row: 1,
                    param: 0,
                    fp16: false,
                    pack2: false,
                }],
            },
            code: vec![1, 2, 3, 4, 5, 6, 7, 8],
        };
        let pixel = NativeProgram {
            stage: HwStage::Ps,
            wave64: true,
            vgprs: 9,
            layout: m.layout,
            used: m.used,
            io: StageIo::Ps {
                inputs: vec![PsInput {
                    usage: Usage::Generic,
                    row: 2,
                    mask: 3,
                    attr: 1,
                    flat: true,
                    fp16: false,
                    pack2: false,
                    row2: 0,
                }],
                input_addr: 0x302,
                db_shader_control: 0,
                patches: vec![],
            },
            code: vec![9, 10, 11, 12],
        };
        for program in [vertex, pixel] {
            let part = part_of(&program).expect("a vertex or pixel program");
            assert_eq!(victory_shader::native_programs(&part).unwrap(), [program]);
        }
    }

    /// The fetch becomes inputs: its loads are moves from registers past the program's
    /// own, nothing reads the vertex buffer table any more, and the rest is as it was.
    #[test]
    fn a_vertex_fetch_becomes_vertex_inputs() {
        let made = vertex(&vertex_body(), &elements(), &link()).unwrap();
        // Dwords of two floats as the two floats, the typed load in its own format.
        assert_eq!(made.fetched, [(0, 16), (1, 31)]);
        // Dwords of an element that is not of 32-bit components (four 16-bit floats):
        // unsigned values as they are.
        let mut halves = elements();
        halves[0].format = 10;
        assert_eq!(
            vertex(&vertex_body(), &halves, &link()).unwrap().fetched,
            [(0, 17), (1, 31)]
        );
        assert_eq!(made.params, [3]);
        let c = victory_shader::Container::parse(&made.container).unwrap();
        let part = c.part(victory_shader::FourCC::DXIL).unwrap();
        let p = &victory_shader::native_programs(part.data).unwrap()[0];
        assert_eq!((p.stage, p.wave64, p.vgprs), (HwStage::Vs, true, 16));
        let StageIo::Vs { inputs, outputs } = &p.io else {
            panic!("{:?}", p.io)
        };
        assert_eq!(
            inputs[..],
            [
                VsInput {
                    usage: Usage::Generic,
                    row: 0,
                    mask: 3,
                    vgpr: 8
                },
                VsInput {
                    usage: Usage::Generic,
                    row: 1,
                    mask: 15,
                    vgpr: 12
                }
            ]
        );
        assert_eq!(
            outputs[..],
            [VsOutput {
                usage: Usage::Generic,
                row: 1,
                param: 0,
                fp16: false,
                pack2: false
            }]
        );
        let text = text(&p.code);
        assert!(!text.iter().any(|t| t.contains("s[0:1]")
            || t.contains("buffer_load_dwordx")
            || t.contains("v_add_nc")));
        for moved in [
            "v_mov_b32 v1, v8",
            "v_mov_b32 v2, v9",
            "v_mov_b32 v4, v12",
            "v_mov_b32 v7, v15",
        ] {
            assert!(text.iter().any(|t| t == moved), "{moved} in {text:?}");
        }
        // What the root signature's table gives is still read through it.
        assert!(
            text.iter()
                .any(|t| t.starts_with("s_load_dwordx4 s[16:19], s[8:9]")),
            "{text:?}"
        );
        // The whole container translates, with the inputs the layout names.
        let host = victory_shader::emit::translate(&made.container).unwrap();
        assert_eq!(host.stage, HwStage::Vs);
        assert_eq!(
            host.user_data
                .iter()
                .map(|u| (u.index, u.slot, u.root))
                .collect::<Vec<_>>(),
            [(8, 0, RootType::Table)]
        );
        let dxil = String::from_utf8_lossy(&host.dxil).into_owned();
        assert!(dxil.contains("PLACE") && dxil.contains("BEND") && dxil.contains("PARAM"));
    }

    #[test]
    fn a_vertex_program_of_another_form_is_refused() {
        let with = |change: &dyn Fn(&mut Vec<u32>)| {
            let mut body = vertex_body();
            change(&mut body);
            what(vertex(&body, &elements(), &link()))
        };
        assert_eq!(with(&|_| {}), "taken");
        // The first vertex read once more, as data.
        assert_eq!(
            with(&|b| b.insert(b.len() - 4, asm::v_mul_f32_s(1, 2, 1))),
            "a use of the vertex fetch's values that was not seen"
        );
        // The instance id (v3 as the hardware leaves it).
        assert_eq!(
            with(&|b| b.insert(1, asm::v_mul_f32(3, 3, 3))),
            "a vertex system value read (vertex, primitive or instance id)"
        );
        // A fetch at an offset the layout has no element at, and one of another size.
        let at = |offset: u32| {
            let mut e = elements();
            e[0].offset = offset;
            what(vertex(&vertex_body(), &e, &link()))
        };
        assert_eq!(at(0), "a vertex fetch no element of the input layout names");
        let mut e = elements();
        (e[0].format, e[0].bytes) = (6, 12);
        assert_eq!(
            what(vertex(&vertex_body(), &e, &link())),
            "a vertex fetch of another size than its element"
        );
        // The typed load of a format the element does not have.
        let mut e = elements();
        e[1].format = 28;
        assert_eq!(
            what(vertex(&vertex_body(), &e, &link())),
            "a vertex fetch of another format than its element"
        );
        let mut e = elements();
        e[1].per_instance = true;
        assert_eq!(
            what(vertex(&vertex_body(), &e, &link())),
            "a vertex fetch of a per-instance element"
        );
        // Other parameters, or distances, than the registers say.
        assert_eq!(
            what(vertex(
                &vertex_body(),
                &elements(),
                &Link {
                    params: 0,
                    ..link()
                }
            )),
            "a vertex export that is not translated"
        );
        assert_eq!(
            what(vertex(
                &vertex_body(),
                &elements(),
                &Link {
                    params: 2,
                    ..link()
                }
            )),
            "a parameter the registers count that is not exported whole"
        );
        assert_eq!(
            what(vertex(
                &vertex_body(),
                &elements(),
                &Link {
                    clip_distances: 1,
                    ..link()
                }
            )),
            "clip distances other than the registers say"
        );
        // Code and metadata of two programs.
        let (code, dwords) = code(&vertex_body());
        let mut other = meta(dwords, &VERTEX_USED);
        let hash = other.len() - 28;
        other[hash] ^= 1;
        let stage = Stage {
            code: &code,
            meta: &other,
            vgprs: 8,
        };
        assert_eq!(
            what(vertex_stage(
                &stage,
                &elements(),
                &link(),
                0,
                &Learned::new()
            )),
            "code that does not begin with the hash its metadata names"
        );
        // Fewer registers than the code names.
        let stage = Stage {
            code: &code,
            meta: &meta(dwords, &VERTEX_USED),
            vgprs: 4,
        };
        assert_eq!(
            what(vertex_stage(
                &stage,
                &elements(),
                &link(),
                0,
                &Learned::new()
            )),
            "a vector register past those the registers count"
        );
    }

    /// Branches still reach their targets when what lies between changes its size.
    #[test]
    fn branches_follow_the_code_that_moves() {
        // Forward over an instruction that becomes three, and back onto it.
        let words = [
            asm::s_cbranch_execz(3),
            asm::S_NOP,
            asm::s_cbranch_execz(-2),
            asm::S_NOP,
            asm::S_ENDPGM,
        ];
        let code: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let list = gfx10::decode(&code).unwrap();
        assert_eq!(list.len(), 5);
        let new = HashMap::from([(4, vec![v_mov(1, 2), v_mov(3, 4), v_mov(5, 6)])]);
        let out = rewrite(&code, &list, &new).unwrap();
        let word = |n: usize| le32(&out, 4 * n);
        assert_eq!(out.len(), 4 * 7);
        assert_eq!(
            (word(0), word(4)),
            (asm::s_cbranch_execz(5), asm::s_cbranch_execz(-4))
        );
        assert_eq!(
            (word(1), word(3), word(5), word(6)),
            (v_mov(1, 2), v_mov(5, 6), asm::S_NOP, asm::S_ENDPGM)
        );
        // An instruction left out: a branch onto it lands on what follows.
        let out = rewrite(&code, &list, &HashMap::from([(4, Vec::new())])).unwrap();
        assert_eq!(
            (le32(&out, 0), le32(&out, 4)),
            (asm::s_cbranch_execz(2), asm::s_cbranch_execz(-1))
        );
    }

    /// The compressed export is unpacked into registers of its own and exported plain.
    #[test]
    fn a_compressed_export_is_exported_plain() {
        let (code, dwords) = code(&pixel_body());
        let stage = Stage {
            code: &code,
            meta: &meta(dwords, &[]),
            vgprs: 4,
        };
        let d = decoded(&stage, &Learned::new()).unwrap();
        let reads = attribute_reads(&d).unwrap();
        assert_eq!(reads, [(3, 0)]);
        let container = pixel_stage(&stage, &d, &reads, &[3], 0, &link()).unwrap();
        let c = victory_shader::Container::parse(&container).unwrap();
        let p =
            &victory_shader::native_programs(c.part(victory_shader::FourCC::DXIL).unwrap().data)
                .unwrap()[0];
        assert_eq!((p.stage, p.wave64, p.vgprs), (HwStage::Ps, true, 8));
        let text = text(&p.code);
        let tail: Vec<&str> = text[text.len() - 8..].iter().map(String::as_str).collect();
        assert_eq!(
            tail,
            [
                "v_cvt_f32_f16 v4, v2",
                "v_lshrrev_b32 v5, 16, v2",
                "v_cvt_f32_f16 v5, v5",
                "v_cvt_f32_f16 v6, v3",
                "v_lshrrev_b32 v7, 16, v3",
                "v_cvt_f32_f16 v7, v7",
                "exp mrt0, v4, v5, v6, v7 done vm",
                "s_endpgm"
            ]
        );
        let host = victory_shader::emit::translate(&container).unwrap();
        assert_eq!(host.stage, HwStage::Ps);
        let dxil = String::from_utf8_lossy(&host.dxil).into_owned();
        assert!(dxil.contains("SV_Target") && dxil.contains("PARAM"));

        let with =
            |params: &[u8], link: Link| what(pixel_stage(&stage, &d, &reads, params, 0, &link));
        assert_eq!(
            with(&[1], link()),
            "an attribute read that the vertex program does not export"
        );
        assert_eq!(
            with(&[], link()),
            "an attribute read that the vertex program does not export"
        );
        // The target's export format is not the one the code exports in.
        assert_eq!(
            with(
                &[3],
                Link {
                    col_format: 9,
                    ..link()
                }
            ),
            "a colour export of a format or form that is not translated"
        );
        assert_eq!(
            with(
                &[3],
                Link {
                    integer_targets: 1,
                    ..link()
                }
            ),
            "a colour export to an integer render target"
        );
        // The barycentrics are not where the code reads them.
        assert_eq!(
            with(
                &[3],
                Link {
                    input_addr: 0,
                    ..link()
                }
            ),
            "a pixel input register the input address does not give"
        );
        assert_eq!(
            with(
                &[3],
                Link {
                    input_addr: 0x2002,
                    ..link()
                }
            ),
            "a pixel system input that is not translated"
        );
    }

    /// Both stages of a pipeline: the signatures agree, and a parameter read of one
    /// vertex only is an integer on both sides.
    #[test]
    fn the_stages_of_a_pipeline_agree() {
        let (vs, vs_dwords) = code(&vertex_body());
        let mut body = vec![
            asm::s_mov_m0(9),
            asm::v_interp(2, 2, 2, 0, 0),
            asm::v_interp(2, 3, 2, 0, 1),
        ];
        body.extend([asm::v_mov_one(4), asm::v_mov_one(5)]);
        body.extend(asm::exp(0, 0xf, 6, [2, 3, 4, 5]));
        let (ps, ps_dwords) = code(&body);
        let vertex = Stage {
            code: &vs,
            meta: &meta(vs_dwords, &VERTEX_USED),
            vgprs: 8,
        };
        let pixel = Stage {
            code: &ps,
            meta: &meta(ps_dwords, &[]),
            vgprs: 8,
        };
        let link = Link {
            col_format: 9,
            ..link()
        };
        let first = [Learned::new(), Learned::new()];
        let made = containers(&vertex, Some(&pixel), &elements(), &link, &first).unwrap();
        let pixel_container = made.pixel.clone().expect("a pixel stage");
        let signature = |container: &[u8], part: &[u8; 4]| {
            let c = victory_shader::Container::parse(container).unwrap();
            c.part(victory_shader::FourCC(*part)).unwrap().data.to_vec()
        };
        // Position and the parameter: the same bytes out of one stage as into the other.
        assert_eq!(
            signature(&made.vertex, b"OSG1"),
            signature(&pixel_container, b"ISG1")
        );
        let comp = le32(&signature(&made.vertex, b"OSG1"), 8 + 32 + 16);
        assert_eq!(comp, UINT);
        assert!(victory_shader::emit::translate(&made.vertex).is_ok());
        assert!(victory_shader::emit::translate(&pixel_container).is_ok());
        // A vertex stage alone.
        let alone = containers(&vertex, None, &elements(), &link, &first).unwrap();
        assert!(alone.pixel.is_none() && alone.fetched == made.fetched);
        // A pixel program whose header is not the first one's refuses the pipeline.
        let mut other = meta(ps_dwords, &[]);
        other[0] ^= 1;
        let pixel = Stage {
            code: &ps,
            meta: &other,
            vgprs: 8,
        };
        assert_eq!(
            what(containers(
                &vertex,
                Some(&pixel),
                &elements(),
                &link,
                &first
            )),
            "a program metadata header that differs from the first program's"
        );
    }

    /// A flat shaded interpolant is taken where the pixel program reads one vertex's
    /// value of it, as it is without flat shading, and refused where it interpolates it.
    #[test]
    fn a_flat_shaded_interpolant_is_read_one_vertex_at_a_time() {
        let (vs, vs_dwords) = code(&vertex_body());
        let vertex_meta = meta(vs_dwords, &VERTEX_USED);
        let vertex = Stage {
            code: &vs,
            meta: &vertex_meta,
            vgprs: 8,
        };
        let pixel = |reads: &[u32]| {
            let mut body = vec![asm::s_mov_m0(9)];
            body.extend_from_slice(reads);
            body.extend([asm::v_mov_one(4), asm::v_mov_one(5)]);
            body.extend(asm::exp(0, 0xf, 6, [2, 3, 4, 5]));
            code(&body)
        };
        let made = |reads: &[u32], flat_shaded: u32| {
            let (ps, ps_dwords) = pixel(reads);
            let ps_meta = meta(ps_dwords, &[]);
            let pixel = Stage {
                code: &ps,
                meta: &ps_meta,
                vgprs: 8,
            };
            let link = Link {
                col_format: 9,
                flat_shaded,
                ..link()
            };
            let first = [Learned::new(), Learned::new()];
            containers(&vertex, Some(&pixel), &elements(), &link, &first)
        };
        let one_vertex = [asm::v_interp(2, 2, 2, 0, 0), asm::v_interp(2, 3, 2, 0, 1)];
        let flat = made(&one_vertex, 1).unwrap();
        // The same containers as without flat shading.
        assert_eq!(flat, made(&one_vertex, 0).unwrap());
        let interpolated = [
            asm::v_interp(0, 2, 0, 0, 0),
            asm::v_interp(1, 2, 1, 0, 0),
            asm::v_interp(0, 3, 0, 0, 1),
            asm::v_interp(1, 3, 1, 0, 1),
        ];
        assert!(made(&interpolated, 0).is_ok());
        assert_eq!(
            what(made(&interpolated, 1)),
            "a flat shaded interpolant the pixel program interpolates"
        );
        // (an interpolant it does not read may be flat shaded)
        assert!(made(&one_vertex, 0b10).is_ok());
    }
}
