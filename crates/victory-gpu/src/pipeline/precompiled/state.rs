//! The state of a precompiled pipeline: its pipeline metadata, which names what the PC
//! description names by number (formats, the input layout), and its register block, which
//! holds everything else as the values of the console GPU's registers.
//!
//! Both were read off eight probed calls and checked against the pipelines the title
//! makes of the same shaders through the stream method (the book of an earlier run has
//! their state). Five of the eight have a pipeline there with exactly the state decoded
//! here, in every field that changes what is drawn (blend and masks, cull and winding,
//! depth clip, depth and stencil, topology, formats, the input layout). Of the other
//! three one has no pipeline there, and two only pipelines of another state (the
//! nearest differ in the depth format alone, and in cull mode and topology).
//!
//! **Pipeline metadata** (offsets in bytes):
//!
//! ```text
//! +0x00 u32 a number that differs from one pipeline to the next (not read)
//! +0x0c u32 1 with an input layout, 0 without (read as such: of the 42 probed calls the
//!       3 with no element have 0 there, the 39 with elements 1; every element of those
//!       is in slot 0, so whether it counts the slots is not known, and another value is
//!       refused)
//! +0x10 u8 x 8 render target formats
//! +0x1c u32 sample mask
//! +0x24 u8 depth format, u8 render target count, u8 primitive topology type (the
//!       stream's numbers: 3 triangles, 19 the console's rectangles)
//! +0x38 u32 size of the input layout, u32 where it starts, counted from +0x40
//! +0x4c the input layout: u32 count, then for each element a u32 length of its name
//!       (with the NUL), the name, and six u32 unaligned: semantic index, format, slot,
//!       byte offset, slot class, instance step rate. Padded to 4 bytes.
//! ```
//!
//! **Register block**, 0x17c bytes and 8 more for every two interpolants of the pixel
//! stage, or one (0x17c to 0x194 seen). Decoded (the register each word was matched to
//! by its value across the probed calls, its fields as AMD documents them):
//!
//! ```text
//! +0x0c a word whose low half grows by one with each word of the interpolants' (below)
//! +0x28 a word whose high half grows by four, a byte count: it is the block's size less
//!       0x138 in all 41 probed blocks of this layout, as the low half of +0x0c is the
//!       same less the interpolants' words (with 0, 2, 4 and 6 of them). Neither word is
//!       understood but for that: each is held to the first description's less what the
//!       interpolants' words add
//! +0x38 SPI_SHADER_PGM_RSRC1_VS, +0x3c RSRC2_VS; +0x4c RSRC1_PS, +0x50 RSRC2_PS
//! +0x58 SPI_PS_INPUT_ADDR; +0x5c SPI_PS_IN_CONTROL; +0x70 SPI_SHADER_COL_FORMAT
//! +0x84 SPI_VS_OUT_CONFIG; +0x90 SPI_SHADER_POS_FORMAT
//! +0x98 PA_CL_VS_OUT_CNTL; +0x9c PA_CL_CLIP_CNTL
//! +0xa0 PA_SU_SC_MODE_CNTL; +0xb8 DB_DEPTH_CONTROL; +0xbc DB_STENCIL_CONTROL
//! +0xc0 DB_STENCILREFMASK, +0xc4 DB_STENCILREFMASK_BF; +0xcc CB_TARGET_MASK
//! +0xd0 CB_BLEND0_CONTROL to CB_BLEND7_CONTROL
//! +0xfc SX_BLEND_OPT_CONTROL, +0x100 SX_MRT0_BLEND_OPT to SX_MRT7_BLEND_OPT (they
//!       follow from the blend state; not read)
//! +0x128 PA_SC_BINNER_CNTL_0 (its bin sizes differ with the targets and change nothing
//!       that is drawn: not read)
//! +0x170 SPI_PS_INPUT_CNTL_0 to _n-1, a word for each of the pixel stage's n
//!       interpolants (SPI_PS_IN_CONTROL), then a zero word if n is odd; none without a
//!       pixel stage. (Seen with 0 to 5 interpolants, the block 8 bytes longer for each
//!       two; the words read as interpolant k from parameter k, flat shaded or not.)
//! then three words, the tail (below)
//! ```
//!
//! **The tail**: the three words after the interpolants' are not understood. With a pixel
//! stage they were the same in every probed call with the same render targets (35 calls
//! in 9 sets of targets; the second of them counts the targets in its top four bits), so
//! they are held to what the first description with the same targets had there
//! (`super::baseline::Baseline::tails`), not to the run's first. Without a pixel stage
//! they are not read: nothing in such a call's state ties to them.
//!
//! **Everything else is not understood**: the other words of both pieces, and in the
//! decoded words the bits no field read here covers ([`understood`]). A state of the PC
//! description that the layer does not decode (a depth bias, alpha to coverage,
//! multisampling, a fill mode, conservative rasterization) is somewhere in it. So it is
//! held to what the first description of the run had there, the ones with a pixel stage
//! and the ones without each to their own first (`super::baseline`): a description that
//! differs is refused by the offset of the word that does, instead of drawn without
//! what it asks for. None of those values is in this source.
//!
//! The host gets no strip cut value: no stream pipeline in the book asks for one, and
//! where the block would say so is not known.
//!
//! Not decoded with confidence, and refused:
//! * an interpolant flat shaded (SPI_PS_INPUT_CNTL_k.FLAT_SHADE) that the pixel program
//!   interpolates: the host's flat input is taken only where the program reads one
//!   vertex's value (`super::stage`), which flat shading leaves as it is; and any other
//!   field of those words (a default value, a point sprite's coordinate, 16-bit
//!   interpolation);
//! * blend factors past the eleven that follow the PC's order, and raster operations;
//! * what the PC description cannot say: one stencil mask a face, both faces culled.
//!
//! Enumerations: compare functions, stencil operations, blend factors and functions
//! are the registers' own, from their public definition. Confirmed by the stream state
//! of the probed calls: the compare functions less or equal, not equal, greater or
//! equal and always; the stencil operations keep and invert; the blend factors source
//! alpha and its inverse; the blend function add.

use super::baseline::Learned;
use super::stage::{Refused, refused};

fn le32(bytes: &[u8], at: usize) -> u32 {
    bytes
        .get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// An element of the title's input layout as its description has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LayoutElement {
    pub(crate) name: String,
    pub(crate) index: u32,
    pub(crate) format: u32,
    pub(crate) slot: u32,
    /// `u32::MAX`: after the element before it.
    pub(crate) offset: u32,
    pub(crate) class: u32,
    pub(crate) step: u32,
}

/// What the pipeline metadata names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Meta {
    pub(crate) targets: [u8; 8],
    pub(crate) target_count: u8,
    pub(crate) depth_format: u8,
    pub(crate) topology: u8,
    pub(crate) sample_mask: u32,
    pub(crate) elements: Vec<LayoutElement>,
}

/// Where the pipeline metadata's fields are.
const META_HAS_LAYOUT: usize = 0x0c;
const META_TARGETS: usize = 0x10;
const META_SAMPLE_MASK: usize = 0x1c;
const META_DEPTH: usize = 0x24;
const META_LAYOUT_SIZE: usize = 0x38;
const META_LAYOUT_AT: usize = 0x3c;
/// What the layout's place is counted from, and where it is read from.
const META_LAYOUT_BASE: usize = 0x40;
const LAYOUT: usize = 0x4c;

/// The bits of the pipeline metadata's word at `at`, before the input layout, that are
/// understood: read here, or known to change nothing.
fn meta_understood(at: usize) -> u32 {
    match at {
        // (the number that differs from one pipeline to the next)
        0 => !0,
        META_HAS_LAYOUT | META_TARGETS | 0x14 | META_SAMPLE_MASK | META_LAYOUT_SIZE
        | META_LAYOUT_AT => !0,
        // Depth format, target count, topology type; the fourth byte is not known.
        META_DEPTH => 0x00FF_FFFF,
        _ => 0,
    }
}

/// The pipeline metadata `piece`. What is not understood of it is held to `first`.
pub(crate) fn pipeline_meta(piece: &[u8], first: &Learned) -> Result<Meta, Refused> {
    if piece.len() < LAYOUT + 4 || !piece.len().is_multiple_of(4) {
        return refused("pipeline metadata of a size not seen", piece.len() as u32);
    }
    let size = le32(piece, META_LAYOUT_SIZE) as usize;
    if le32(piece, META_LAYOUT_AT) as usize != LAYOUT - META_LAYOUT_BASE
        || size.saturating_add(LAYOUT).checked_next_multiple_of(4) != Some(piece.len())
    {
        return refused(
            "an input layout that is not where it is read from",
            le32(piece, META_LAYOUT_AT),
        );
    }
    let targets: [u8; 8] = piece[META_TARGETS..META_TARGETS + 8]
        .try_into()
        .expect("8 bytes");
    let [depth_format, target_count, topology, _] = le32(piece, META_DEPTH).to_le_bytes();
    // The formats past the count are none, as the PC description has them.
    if target_count > 8
        || targets[usize::from(target_count).min(8)..]
            .iter()
            .any(|&f| f != 0)
    {
        return refused(
            "render targets that are not understood",
            u32::from(target_count),
        );
    }
    // The stream's own numbers for points, lines and triangles, and the console's for
    // rectangles.
    if !matches!(topology, 1..=3 | 19) {
        return refused(
            "a primitive topology type that is not translated",
            u32::from(topology),
        );
    }
    let layout = &piece[LAYOUT..LAYOUT + size];
    let mut at = 4;
    let mut elements = Vec::new();
    let truncated = Refused {
        what: "an input layout that ends early",
        detail: size as u32,
    };
    for _ in 0..le32(layout, 0).min(33) {
        let length = le32(layout, at) as usize;
        let name = layout.get(at + 4..at + 4 + length).ok_or(truncated)?;
        let numbers = layout
            .get(at + 4 + length..at + 4 + length + 24)
            .ok_or(truncated)?;
        let Some((0, name)) = name
            .split_last()
            .filter(|n| !n.1.is_empty() && n.1.iter().all(|b| b.is_ascii_graphic()))
        else {
            return refused("an input element name that is not understood", at as u32);
        };
        let number = |k: usize| le32(numbers, 4 * k);
        elements.push(LayoutElement {
            name: String::from_utf8_lossy(name).into_owned(),
            index: number(0),
            format: number(1),
            slot: number(2),
            offset: number(3),
            class: number(4),
            step: number(5),
        });
        at += 4 + length + 24;
    }
    if at != size || elements.len() > 32 {
        return refused(
            "an input layout of another size than its elements",
            size as u32,
        );
    }
    // 1 with elements, 0 without (another value may count something else: the slots).
    let has_layout = le32(piece, META_HAS_LAYOUT);
    if has_layout != u32::from(!elements.is_empty()) {
        return refused(
            "a pipeline metadata word that does not agree with the input layout",
            has_layout,
        );
    }
    // Last, so that the first description is one that was understood this far.
    let rest: Vec<u32> = (0..LAYOUT)
        .step_by(4)
        .map(|at| le32(piece, at) & !meta_understood(at))
        .collect();
    if let Some(n) = first.differs(&rest) {
        return refused(
            "a pipeline metadata word that differs from the first description's",
            4 * n as u32,
        );
    }
    Ok(Meta {
        targets,
        target_count,
        depth_format,
        topology,
        sample_mask: le32(piece, META_SAMPLE_MASK),
        elements,
    })
}

/// One face's stencil state, in the PC's numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Face {
    pub(crate) fail: u8,
    pub(crate) depth_fail: u8,
    pub(crate) pass: u8,
    pub(crate) func: u8,
}

/// One render target's blending, in the PC's numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Blend {
    pub(crate) enable: bool,
    pub(crate) src: u8,
    pub(crate) dst: u8,
    pub(crate) op: u8,
    pub(crate) src_alpha: u8,
    pub(crate) dst_alpha: u8,
    pub(crate) op_alpha: u8,
    pub(crate) write_mask: u8,
}

/// What the register block says, the PC's state in the PC's numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Registers {
    pub(crate) vertex_vgprs: u16,
    pub(crate) pixel_vgprs: u16,
    pub(crate) input_addr: u32,
    pub(crate) col_format: u32,
    /// Parameters the vertex stage exports for the pixel stage.
    pub(crate) params: u8,
    pub(crate) clip_distances: u8,
    pub(crate) depth_clip: bool,
    /// 1 none, 2 front, 3 back.
    pub(crate) cull: u8,
    pub(crate) front_counter_clockwise: bool,
    pub(crate) depth_enable: bool,
    pub(crate) depth_write: bool,
    pub(crate) depth_func: u8,
    pub(crate) depth_bounds: bool,
    pub(crate) stencil_enable: bool,
    pub(crate) stencil_read_mask: u8,
    pub(crate) stencil_write_mask: u8,
    pub(crate) front: Face,
    pub(crate) back: Face,
    pub(crate) blend: [Blend; 8],
    /// The interpolants flat shaded (bit k: interpolant k).
    pub(crate) flat_shaded: u32,
    /// The three words after the interpolants' (with a pixel stage; zeros without), not
    /// understood: the caller holds them to those of the first description with the
    /// same render targets.
    pub(crate) tail: [u32; TAIL_WORDS],
}

/// The words before the interpolants'.
const FIXED: usize = 0x170;
/// The word that counts the interpolants' words in its low half, and the one whose high
/// half counts their bytes (each with a number of its own).
const COUNTS_INTERPOLANTS: usize = 0x0c;
const SIZES_INTERPOLANTS: usize = 0x28;
/// The words after them.
pub(crate) const TAIL_WORDS: usize = 3;

/// Where the registers are in the block.
const VS_RSRC1: usize = 0x38;
const VS_RSRC2: usize = 0x3c;
const PS_RSRC1: usize = 0x4c;
const PS_RSRC2: usize = 0x50;
const PS_INPUT_ADDR: usize = 0x58;
const PS_IN_CONTROL: usize = 0x5c;
const COL_FORMAT: usize = 0x70;
const VS_OUT_CONFIG: usize = 0x84;
const POS_FORMAT: usize = 0x90;
const VS_OUT_CNTL: usize = 0x98;
const CLIP_CNTL: usize = 0x9c;
const SC_MODE: usize = 0xa0;
const DEPTH_CONTROL: usize = 0xb8;
const STENCIL_CONTROL: usize = 0xbc;
const STENCIL_REFMASK: usize = 0xc0;
const STENCIL_REFMASK_BF: usize = 0xc4;
const TARGET_MASK: usize = 0xcc;
const BLEND_CONTROL: usize = 0xd0;
const BLEND_OPT: usize = 0xfc;
const BINNER: usize = 0x128;
const PS_INPUT_CNTL: usize = FIXED;

// SPI_SHADER_PGM_RSRC1: the VGPRs, in granules; and in its float mode the rounding of
// 16- and 64-bit results, which the translation does not take from here (it rounds
// halves its own way, as it does for the programs of containers).
const RSRC1_VGPRS: u32 = 0x3F;
const RSRC1_ROUNDING_OF_HALVES: u32 = 3 << 14;
// SPI_SHADER_PGM_RSRC2: the count of user SGPRs (the program metadata says which are
// read).
const RSRC2_USER_SGPRS: u32 = 0x1F << 1;
// SPI_PS_IN_CONTROL.
const IN_CONTROL_INTERPOLANTS: u32 = 0x3F;
const IN_CONTROL_32_LANES: u32 = 1 << 15;
// SPI_VS_OUT_CONFIG: the parameters exported less one, or none exported.
const OUT_CONFIG_COUNT: u32 = 0x1F << 1;
const OUT_CONFIG_NONE: u32 = 1 << 7;
// SPI_PS_INPUT_CNTL_n: flat shading. The parameter read is bits 0 to 5; the other
// fields (a default value, point sprites, 16-bit interpolation, a second attribute) are
// refused.
const INPUT_CNTL_FLAT: u32 = 1 << 10;
// SPI_SHADER_POS_FORMAT: four bits a position vector; this one says four components.
const POS_FOUR_COMPONENTS: u32 = 4;
// PA_CL_VS_OUT_CNTL: clip and cull distances (a bit each, eight and eight); what else
// may ride with the position (point size, edge flag, target and viewport index, kill
// flag, the vector of those); the two vectors of distances; how the vectors travel.
const OUT_CNTL_UNDERSTOOD: u32 = 0x01FF_FFFF;
const OUT_CNTL_OTHER: u32 = 0x3F << 16;
const OUT_CNTL_DISTANCES_0: u32 = 1 << 22;
const OUT_CNTL_DISTANCES_1: u32 = 1 << 23;
const OUT_CNTL_SIDE_BUS: u32 = 1 << 24;
// PA_CL_CLIP_CNTL.
const CLIP_PC_SPACE: u32 = 1 << 19;
const CLIP_NO_NEAR: u32 = 1 << 26;
const CLIP_NO_FAR: u32 = 1 << 27;
// PA_SU_SC_MODE_CNTL.
const SC_CULL_FRONT: u32 = 1;
const SC_CULL_BACK: u32 = 2;
const SC_FRONT_CLOCKWISE: u32 = 4;
const SC_PROVOKING_LAST: u32 = 1 << 19;
// DB_DEPTH_CONTROL: stencil, depth test, depth write, depth bounds (bits 0 to 3), the
// depth function (4 to 6), the back face's own stencil state (7), the stencil function
// (8 to 10) and the back face's (20 to 22).
const DEPTH_UNDERSTOOD: u32 = 0x0070_07FF;
const DEPTH_BACK_FACE: u32 = 1 << 7;
// DB_STENCIL_CONTROL: six operations of four bits.
const STENCIL_OPERATIONS: u32 = 0x00FF_FFFF;
// CB_BLENDn_CONTROL: colour source factor, function, destination factor (bits 0 to 4,
// 5 to 7, 8 to 12), the same of alpha (16 to 20, 21 to 23, 24 to 28), alpha on its
// own, blending on, no raster operation.
const BLEND_UNDERSTOOD: u32 = 0xFFFF_1FFF;
const BLEND_SEPARATE_ALPHA: u32 = 1 << 29;
const BLEND_ENABLE: u32 = 1 << 30;
const BLEND_NO_RASTER_OP: u32 = 1 << 31;
// PA_SC_BINNER_CNTL_0: the sizes of the bins.
const BINNER_BIN_SIZES: u32 = 0x3FC;

/// The bits of the register block's word at `at` that are understood: read here, or
/// known to change nothing that is drawn. Without a pixel stage the pixel stage's
/// registers are not.
fn understood(at: usize, pixel: bool) -> u32 {
    match at {
        VS_RSRC1 => RSRC1_VGPRS | RSRC1_ROUNDING_OF_HALVES,
        VS_RSRC2 => RSRC2_USER_SGPRS,
        PS_RSRC1 if pixel => RSRC1_VGPRS | RSRC1_ROUNDING_OF_HALVES,
        PS_RSRC2 if pixel => RSRC2_USER_SGPRS,
        PS_INPUT_ADDR | COL_FORMAT if pixel => !0,
        PS_IN_CONTROL if pixel => IN_CONTROL_INTERPOLANTS | IN_CONTROL_32_LANES,
        VS_OUT_CONFIG => OUT_CONFIG_COUNT | OUT_CONFIG_NONE,
        POS_FORMAT => !0,
        VS_OUT_CNTL => OUT_CNTL_UNDERSTOOD,
        CLIP_CNTL => CLIP_PC_SPACE | CLIP_NO_NEAR | CLIP_NO_FAR,
        SC_MODE => SC_CULL_FRONT | SC_CULL_BACK | SC_FRONT_CLOCKWISE,
        DEPTH_CONTROL => DEPTH_UNDERSTOOD,
        STENCIL_CONTROL => STENCIL_OPERATIONS,
        // (the reference is the list's to set)
        STENCIL_REFMASK | STENCIL_REFMASK_BF | TARGET_MASK => !0,
        BINNER => BINNER_BIN_SIZES,
        _ if (BLEND_CONTROL..BLEND_CONTROL + 4 * 8).contains(&at) => BLEND_UNDERSTOOD,
        _ if (BLEND_OPT..BLEND_OPT + 4 * 9).contains(&at) => !0,
        _ => 0,
    }
}

/// A compare function of the registers as the PC's (never, less, equal, less or equal,
/// greater, not equal, greater or equal, always: the PC's order, from 1).
fn compare(f: u32) -> u8 {
    (f & 7) as u8 + 1
}

/// A stencil operation of the registers as the PC's: keep, zero, (ones), replace with
/// the reference, (replace with the operand), add and subtract clamped, invert, add and
/// subtract wrapping.
fn stencil_op(op: u32) -> Option<u8> {
    [
        Some(1),
        Some(2),
        None,
        Some(3),
        None,
        Some(4),
        Some(5),
        Some(6),
        Some(7),
        Some(8),
    ]
    .get(op as usize)
    .copied()
    .flatten()
}

/// Whether a stencil operation of the registers adds or subtracts its operand.
fn counts(op: u32) -> bool {
    matches!(op, 5 | 6 | 8 | 9)
}

/// A blend factor of the registers as the PC's: the first eleven are in the PC's order.
fn blend_factor(f: u32) -> Option<u8> {
    (f <= 10).then_some(f as u8 + 1)
}

/// A blend function of the registers as the PC's: add, subtract, minimum, maximum,
/// subtract the other way round.
fn blend_op(f: u32) -> Option<u8> {
    [1, 2, 4, 5, 3].get(f as usize).copied()
}

/// The size of a register block with `interpolants` words for them: they are padded to
/// 8 bytes.
fn block_size(interpolants: u32) -> usize {
    FIXED + 4 * (interpolants as usize).next_multiple_of(2) + 4 * TAIL_WORDS
}

/// The register block `block` of a description with or without a pixel stage. What is
/// not understood of it is held to `first`, but for its tail ([`Registers::tail`]).
pub(crate) fn registers(block: &[u8], pixel: bool, first: &Learned) -> Result<Registers, Refused> {
    let word = |at: usize| le32(block, at);
    let in_control = if pixel { word(PS_IN_CONTROL) } else { 0 };
    let interpolants = in_control & IN_CONTROL_INTERPOLANTS;
    if block.len() != block_size(interpolants) {
        return refused("a register block of a size not seen", block.len() as u32);
    }
    let field = |at: usize| Refused {
        what: "a register field that is not understood",
        detail: at as u32,
    };

    // The VGPRs in granules of four (64 lanes).
    let vgprs = |at: usize| ((word(at) & RSRC1_VGPRS) as u16 + 1) * 4;
    if in_control & IN_CONTROL_32_LANES != 0 {
        return refused("a pixel program of 32 lanes", in_control);
    }
    let out = word(VS_OUT_CONFIG);
    let none = out & OUT_CONFIG_NONE != 0;
    let count = (out & OUT_CONFIG_COUNT) >> 1;
    // None exported without a pixel stage and only then; and then no count of them.
    if none == pixel || (none && count != 0) {
        return Err(field(VS_OUT_CONFIG));
    }
    let params = if none { 0 } else { count + 1 };
    let mut flat_shaded = 0;
    if pixel {
        if interpolants != params {
            return refused(
                "interpolants that are not the vertex stage's parameters",
                interpolants << 8 | params,
            );
        }
        // SPI_PS_INPUT_CNTL_k: interpolant k reads parameter k, flat shaded or not, and
        // nothing more is asked of it (a default value, a point sprite's coordinate);
        // the word that pads them is zero.
        for k in 0..interpolants {
            let at = PS_INPUT_CNTL + 4 * k as usize;
            if word(at) & !INPUT_CNTL_FLAT != k {
                return Err(field(at));
            }
            if word(at) & INPUT_CNTL_FLAT != 0 {
                flat_shaded |= 1 << k;
            }
        }
        let pad = PS_INPUT_CNTL + 4 * interpolants as usize;
        if !interpolants.is_multiple_of(2) && word(pad) != 0 {
            return Err(field(pad));
        }
    }
    // PA_CL_VS_OUT_CNTL: clip distances from the first on, each a cull distance too or
    // not, all in the first vector after the position, and nothing else with it.
    let out_cntl = word(VS_OUT_CNTL);
    let (clip, cull) = (out_cntl & 0xFF, out_cntl >> 8 & 0xFF);
    let distances = clip != 0;
    if out_cntl & (OUT_CNTL_OTHER | OUT_CNTL_DISTANCES_1) != 0
        || !matches!(clip, 0 | 1 | 3 | 7 | 15)
        || cull & !clip != 0
        || (out_cntl & OUT_CNTL_DISTANCES_0 != 0) != distances
        || (out_cntl & OUT_CNTL_SIDE_BUS != 0) != distances
    {
        return Err(field(VS_OUT_CNTL));
    }
    let clip_distances = clip.count_ones() as u8;
    // SPI_SHADER_POS_FORMAT: the position, and after it the vector of the distances if
    // there are any, each of four components; no third vector.
    let vectors = match distances {
        true => POS_FOUR_COMPONENTS | POS_FOUR_COMPONENTS << 4,
        false => POS_FOUR_COMPONENTS,
    };
    if word(POS_FORMAT) != vectors {
        return Err(field(POS_FORMAT));
    }
    // PA_CL_CLIP_CNTL: the PC's clip space; near and far clipping both on or both off.
    let clip_cntl = word(CLIP_CNTL);
    let depth_clip = match (clip_cntl & CLIP_NO_NEAR != 0, clip_cntl & CLIP_NO_FAR != 0) {
        _ if clip_cntl & CLIP_PC_SPACE == 0 => return Err(field(CLIP_CNTL)),
        (false, false) => true,
        (true, true) => false,
        _ => return Err(field(CLIP_CNTL)),
    };
    // PA_SU_SC_MODE_CNTL: which faces are culled and which way round the front is.
    let mode = word(SC_MODE);
    let cull = match (mode & SC_CULL_FRONT != 0, mode & SC_CULL_BACK != 0) {
        (false, false) => 1,
        (true, false) => 2,
        (false, true) => 3,
        (true, true) => return Err(field(SC_MODE)),
    };
    // Flat shading from the last vertex: the host's is from the first. (The bit is held
    // to the first description's as well, as the rest of the word.)
    if flat_shaded != 0 && mode & SC_PROVOKING_LAST != 0 {
        return Err(field(SC_MODE));
    }
    // DB_DEPTH_CONTROL, DB_STENCIL_CONTROL, DB_STENCILREFMASK. The PC description has
    // both faces, one pair of masks for the two, and operations that count by one.
    let depth = word(DEPTH_CONTROL);
    let ops = word(STENCIL_CONTROL) & STENCIL_OPERATIONS;
    let (masks, back_masks) = (word(STENCIL_REFMASK), word(STENCIL_REFMASK_BF));
    let stencil_enable = depth & 1 != 0;
    if stencil_enable && depth & DEPTH_BACK_FACE == 0 {
        return Err(field(DEPTH_CONTROL));
    }
    if stencil_enable && (masks ^ back_masks) & 0x00FF_FF00 != 0 {
        return Err(field(STENCIL_REFMASK_BF));
    }
    if (0..6).any(|k| counts(ops >> (4 * k) & 0xF)) && (masks >> 24 != 1 || back_masks >> 24 != 1) {
        return Err(field(STENCIL_REFMASK));
    }
    let face = |shift: u32, func: u32| {
        let op = |at: u32| stencil_op(ops >> (shift + at) & 0xF).ok_or(field(STENCIL_CONTROL));
        Ok::<_, Refused>(Face {
            fail: op(0)?,
            pass: op(4)?,
            depth_fail: op(8)?,
            func: compare(func),
        })
    };
    let (front, back) = (face(0, depth >> 8)?, face(12, depth >> 20)?);
    // CB_TARGET_MASK and CB_BLENDn_CONTROL.
    let mut blend = [Blend {
        enable: false,
        src: 2,
        dst: 1,
        op: 1,
        src_alpha: 2,
        dst_alpha: 1,
        op_alpha: 1,
        write_mask: 0,
    }; 8];
    for (n, b) in blend.iter_mut().enumerate() {
        let at = BLEND_CONTROL + 4 * n;
        let c = word(at);
        b.write_mask = (word(TARGET_MASK) >> (4 * n) & 0xF) as u8;
        // A raster operation (the PC's logic operation) is not translated.
        if c & BLEND_NO_RASTER_OP == 0 {
            return Err(field(at));
        }
        if c & BLEND_ENABLE == 0 {
            continue;
        }
        let factor = |shift: u32| blend_factor(c >> shift & 0x1F).ok_or(field(at));
        let op = |shift: u32| blend_op(c >> shift & 7).ok_or(field(at));
        (b.enable, b.src, b.op, b.dst) = (true, factor(0)?, op(5)?, factor(8)?);
        (b.src_alpha, b.op_alpha, b.dst_alpha) = match c & BLEND_SEPARATE_ALPHA {
            0 => (b.src, b.op, b.dst),
            _ => (factor(16)?, op(21)?, factor(24)?),
        };
    }
    // Last, so that the first description is one whose fields were all understood. (The
    // words before the interpolants'; the tail is the caller's to hold.)
    let list = interpolants.next_multiple_of(2);
    let rest: Vec<u32> = (0..FIXED)
        .step_by(4)
        .map(|at| match at {
            COUNTS_INTERPOLANTS => word(at).wrapping_sub(list),
            SIZES_INTERPOLANTS => word(at).wrapping_sub((4 * list) << 16),
            _ => word(at) & !understood(at, pixel),
        })
        .collect();
    if let Some(n) = first.differs(&rest) {
        return refused(
            "a register block word that differs from the first description's",
            4 * n as u32,
        );
    }
    Ok(Registers {
        vertex_vgprs: vgprs(VS_RSRC1),
        pixel_vgprs: if pixel { vgprs(PS_RSRC1) } else { 0 },
        input_addr: if pixel { word(PS_INPUT_ADDR) } else { 0 },
        col_format: if pixel { word(COL_FORMAT) } else { 0 },
        params: params as u8,
        clip_distances,
        depth_clip,
        cull,
        front_counter_clockwise: mode & SC_FRONT_CLOCKWISE == 0,
        depth_enable: depth & 2 != 0,
        depth_write: depth & 4 != 0,
        depth_func: compare(depth >> 4),
        depth_bounds: depth & 8 != 0,
        stencil_enable,
        stencil_read_mask: (masks >> 8) as u8,
        stencil_write_mask: (masks >> 16) as u8,
        front,
        back,
        blend,
        flat_shaded,
        tail: match pixel {
            true => std::array::from_fn(|n| word(block.len() - 4 * (TAIL_WORDS - n))),
            false => [0; TAIL_WORDS],
        },
    })
}

/// Whether a render target of format `format` (the PC's number) holds integers.
pub(crate) fn integer_format(format: u32) -> bool {
    matches!(
        format,
        3 | 4
            | 7
            | 8
            | 12
            | 14
            | 17
            | 18
            | 25
            | 30
            | 32
            | 36
            | 38
            | 42
            | 43
            | 50
            | 52
            | 57
            | 59
            | 62
            | 64
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A word of our own making for a place the layer does not understand. Nothing in
    /// these tests is a value of any title's: what such places hold is learned from
    /// the first description, and here the tests make that one too.
    fn filler(at: usize) -> u32 {
        0x0101_0101u32.wrapping_mul(at as u32 / 4 + 3)
    }

    /// Sets the bits `mask` of the word at `at` to those of `value`.
    pub(crate) fn put(bytes: &mut [u8], at: usize, mask: u32, value: u32) {
        let word = le32(bytes, at) & !mask | value & mask;
        bytes[at..at + 4].copy_from_slice(&word.to_le_bytes());
    }

    /// Pipeline metadata of our own: `targets`, a depth format, a topology, and a layout
    /// of (name, format, byte offset) in slot 0.
    pub(crate) fn meta_piece(
        targets: &[u8],
        depth: u8,
        topology: u8,
        layout: &[(&str, u32, u32)],
    ) -> Vec<u8> {
        let mut out = vec![0u8; LAYOUT];
        for at in (0..LAYOUT).step_by(4) {
            put(&mut out, at, !meta_understood(at), filler(at));
        }
        put(&mut out, 0, !0, 0x1234_5678);
        put(&mut out, META_SAMPLE_MASK, !0, !0);
        put(
            &mut out,
            META_LAYOUT_AT,
            !0,
            (LAYOUT - META_LAYOUT_BASE) as u32,
        );
        out[META_TARGETS..META_TARGETS + targets.len()].copy_from_slice(targets);
        out[META_DEPTH..META_DEPTH + 3].copy_from_slice(&[depth, targets.len() as u8, topology]);
        out.extend_from_slice(&(layout.len() as u32).to_le_bytes());
        for &(name, format, offset) in layout {
            out.extend_from_slice(&(name.len() as u32 + 1).to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.push(0);
            for v in [0, format, 0, offset, 0, 0] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        let size = (out.len() - LAYOUT) as u32;
        put(&mut out, META_LAYOUT_SIZE, !0, size);
        put(&mut out, META_HAS_LAYOUT, !0, u32::from(!layout.is_empty()));
        out.resize(out.len().next_multiple_of(4), 0);
        out
    }

    /// A register block of our own: no depth test, no stencil, no blending, nothing
    /// culled, `params` parameters into a pixel stage (or none without one).
    pub(crate) fn block(pixel: bool, params: u32) -> Vec<u8> {
        let mut out = vec![0u8; block_size(if pixel { params } else { 0 })];
        for at in (0..FIXED).step_by(4) {
            put(&mut out, at, !understood(at, pixel), filler(at));
        }
        let tail = out.len() - 4 * TAIL_WORDS;
        for at in (tail..out.len()).step_by(4) {
            put(&mut out, at, !0, filler(at));
        }
        let mut field = |at: usize, mask: u32, value: u32| put(&mut out, at, mask, value);
        field(VS_RSRC1, RSRC1_VGPRS, 1);
        field(VS_RSRC2, RSRC2_USER_SGPRS, 9 << 1);
        // The provoking vertex is the first; the interpolants' words are counted.
        field(SC_MODE, SC_PROVOKING_LAST, 0);
        let list = params.next_multiple_of(2) * u32::from(pixel);
        field(COUNTS_INTERPOLANTS, !0, filler(COUNTS_INTERPOLANTS) + list);
        field(
            SIZES_INTERPOLANTS,
            !0,
            filler(SIZES_INTERPOLANTS) + ((4 * list) << 16),
        );
        let exported = if pixel {
            (params - 1) << 1
        } else {
            OUT_CONFIG_NONE
        };
        field(VS_OUT_CONFIG, OUT_CONFIG_COUNT | OUT_CONFIG_NONE, exported);
        field(POS_FORMAT, !0, POS_FOUR_COMPONENTS);
        field(CLIP_CNTL, CLIP_PC_SPACE, !0);
        // Every function "always", both faces.
        field(
            DEPTH_CONTROL,
            DEPTH_UNDERSTOOD,
            DEPTH_BACK_FACE | 7 << 4 | 7 << 8 | 7 << 20,
        );
        for at in [STENCIL_REFMASK, STENCIL_REFMASK_BF] {
            field(at, !0, 1 << 24 | 0xFF << 16 | 0xFF << 8);
        }
        field(TARGET_MASK, !0, !0);
        for n in 0..8 {
            field(BLEND_CONTROL + 4 * n, BLEND_NO_RASTER_OP, !0);
        }
        if pixel {
            field(PS_RSRC2, RSRC2_USER_SGPRS, 9 << 1);
            // The barycentrics of the pixel's centre; two 16-bit floats a dword out.
            field(PS_INPUT_ADDR, !0, 2);
            field(PS_IN_CONTROL, IN_CONTROL_INTERPOLANTS, params);
            field(COL_FORMAT, !0, 4);
            for k in 0..params {
                field(PS_INPUT_CNTL + 4 * k as usize, !0, k);
            }
        }
        out
    }

    /// Where the registers are that the tests of the whole description set.
    pub(crate) const AT_DEPTH_CONTROL: usize = DEPTH_CONTROL;
    pub(crate) const AT_SC_MODE: usize = SC_MODE;
    pub(crate) const AT_TARGET_MASK: usize = TARGET_MASK;
    pub(crate) const AT_BLEND_CONTROL: usize = BLEND_CONTROL;

    /// A blend control word: blending on with those factors and that function (the
    /// registers' numbers), alpha by its own three if given.
    pub(crate) fn blend_word(colour: (u32, u32, u32), alpha: Option<(u32, u32, u32)>) -> u32 {
        let (src, function, dst) = colour;
        let own = alpha.map_or(0, |(src, function, dst)| {
            BLEND_SEPARATE_ALPHA | src << 16 | function << 21 | dst << 24
        });
        BLEND_NO_RASTER_OP | BLEND_ENABLE | src | function << 5 | dst << 8 | own
    }

    fn what<T>(r: Result<T, Refused>) -> (&'static str, u32) {
        r.err().map_or(("taken", 0), |e| (e.what, e.detail))
    }

    const FIELD: &str = "a register field that is not understood";
    const DIFFERS: &str = "a register block word that differs from the first description's";

    #[test]
    fn pipeline_metadata_names_targets_and_the_input_layout() {
        let piece = meta_piece(
            &[2, 10, 41],
            40,
            3,
            &[("PLACE", 2, 0), ("TINT", 28, u32::MAX)],
        );
        let m = pipeline_meta(&piece, &Learned::new()).unwrap();
        assert_eq!((m.targets, m.target_count), ([2, 10, 41, 0, 0, 0, 0, 0], 3));
        assert_eq!(
            (m.depth_format, m.topology, m.sample_mask),
            (40, 3, u32::MAX)
        );
        let element = |name: &str, format, offset| LayoutElement {
            name: name.into(),
            index: 0,
            format,
            slot: 0,
            offset,
            class: 0,
            step: 0,
        };
        assert_eq!(
            m.elements,
            [element("PLACE", 2, 0), element("TINT", 28, u32::MAX)]
        );
        // No layout at all, and the rectangles.
        let m = pipeline_meta(&meta_piece(&[], 45, 19, &[]), &Learned::new()).unwrap();
        assert_eq!(
            (m.target_count, m.depth_format, m.topology, m.elements.len()),
            (0, 45, 19, 0)
        );

        let with = |at: usize, byte: u8| {
            let mut bad = piece.clone();
            bad[at] = byte;
            what(pipeline_meta(&bad, &Learned::new()))
        };
        assert_eq!(with(0x25, 2).0, "render targets that are not understood");
        assert_eq!(with(0x25, 9).0, "render targets that are not understood");
        assert_eq!(
            with(0x26, 4).0,
            "a primitive topology type that is not translated"
        );
        assert_eq!(
            with(META_LAYOUT_AT, 8).0,
            "an input layout that is not where it is read from"
        );
        assert_eq!(
            with(META_LAYOUT_SIZE, 0x20).0,
            "an input layout that is not where it is read from"
        );
        assert_eq!(with(LAYOUT, 3).0, "an input layout that ends early");
        assert_eq!(
            with(LAYOUT, 1).0,
            "an input layout of another size than its elements"
        );
        assert_eq!(
            with(LAYOUT + 4 + 4 + 5, b'x').0,
            "an input element name that is not understood"
        );
        // The word that says whether there is a layout agrees with the layout.
        const DISAGREES: &str =
            "a pipeline metadata word that does not agree with the input layout";
        assert_eq!(with(META_HAS_LAYOUT, 0), (DISAGREES, 0));
        assert_eq!(with(META_HAS_LAYOUT, 2), (DISAGREES, 2));
        let mut none = meta_piece(&[10], 45, 3, &[]);
        assert_eq!(le32(&none, META_HAS_LAYOUT), 0);
        put(&mut none, META_HAS_LAYOUT, !0, 1);
        assert_eq!(what(pipeline_meta(&none, &Learned::new())), (DISAGREES, 1));
        // It is understood: one without a layout is held to a first with one.
        let first = Learned::new();
        assert!(pipeline_meta(&piece, &first).is_ok());
        assert!(pipeline_meta(&meta_piece(&[2, 10, 41], 40, 3, &[]), &first).is_ok());
    }

    #[test]
    fn pipeline_metadata_is_held_to_the_first_descriptions() {
        const DIFFERS: &str = "a pipeline metadata word that differs from the first description's";
        let layout = [("PLACE", 2, 0)];
        let first = Learned::new();
        assert!(pipeline_meta(&meta_piece(&[10], 40, 3, &layout), &first).is_ok());
        // What is understood may be anything: other targets, another number of its own.
        let mut other = meta_piece(&[28, 28], 0, 19, &[]);
        put(&mut other, 0, !0, 0x0BAD_CAFE);
        assert!(pipeline_meta(&other, &first).is_ok());
        // What is not, in a word of its own or beside a field, is refused by its place.
        let with = |at: usize, mask: u32, first: &Learned| {
            let mut bad = meta_piece(&[10], 40, 3, &layout);
            let flipped = !le32(&bad, at);
            put(&mut bad, at, mask, flipped);
            what(pipeline_meta(&bad, first))
        };
        assert_eq!(with(0x04, 1, &first), (DIFFERS, 0x04));
        assert_eq!(with(0x28, 1 << 9, &first), (DIFFERS, 0x28));
        assert_eq!(
            with(META_DEPTH, 1 << 24, &first),
            (DIFFERS, META_DEPTH as u32)
        );
        assert_eq!(with(0x48, !0, &first), (DIFFERS, 0x48));
        // A run that begins with that description holds the others to it instead.
        let again = Learned::new();
        assert_eq!(with(0x04, 1, &again), ("taken", 0));
        assert_eq!(
            what(pipeline_meta(&meta_piece(&[10], 40, 3, &layout), &again)),
            (DIFFERS, 0x04)
        );
    }

    #[test]
    fn the_register_block_gives_the_state() {
        let r = registers(&block(true, 2), true, &Learned::new()).unwrap();
        assert_eq!(
            (
                r.vertex_vgprs,
                r.pixel_vgprs,
                r.input_addr,
                r.col_format,
                r.params
            ),
            (8, 4, 2, 4, 2)
        );
        assert_eq!(
            (
                r.cull,
                r.front_counter_clockwise,
                r.depth_clip,
                r.clip_distances
            ),
            (1, true, true, 0)
        );
        assert_eq!(
            (r.depth_enable, r.depth_write, r.depth_func, r.depth_bounds),
            (false, false, 8, false)
        );
        assert_eq!(
            (r.stencil_enable, r.stencil_read_mask, r.stencil_write_mask),
            (false, 0xff, 0xff)
        );
        let keep = Face {
            fail: 1,
            depth_fail: 1,
            pass: 1,
            func: 8,
        };
        assert_eq!((r.front, r.back), (keep, keep));
        assert!(r.blend.iter().all(|b| !b.enable && b.write_mask == 0xf));
        // Without a pixel stage its registers say nothing, whatever is in their place.
        let none = registers(&block(false, 0), false, &Learned::new()).unwrap();
        assert_eq!(
            (
                none.pixel_vgprs,
                none.params,
                none.col_format,
                none.input_addr
            ),
            (0, 0, 0, 0)
        );

        // Depth tested "less", written, within bounds. A stencil of two faces: the
        // front passes on "equal", zeroes where the test fails, counts up clamped
        // where the depth passes and inverts where it fails; the back passes on
        // "greater", takes the reference where the test fails and counts down
        // wrapping where the depth passes. Read through 0x3c, written through 0x81.
        let mut b = block(false, 0);
        let stencil_and_depth = 1 | 2 | 4 | 8 | 1 << 4 | DEPTH_BACK_FACE | 2 << 8 | 4 << 20;
        put(&mut b, DEPTH_CONTROL, DEPTH_UNDERSTOOD, stencil_and_depth);
        let operations = 1 | 5 << 4 | 7 << 8 | 3 << 12 | 9 << 16;
        put(&mut b, STENCIL_CONTROL, STENCIL_OPERATIONS, operations);
        put(
            &mut b,
            STENCIL_REFMASK,
            !0,
            1 << 24 | 0x81 << 16 | 0x3c << 8 | 0x55,
        );
        put(
            &mut b,
            STENCIL_REFMASK_BF,
            !0,
            1 << 24 | 0x81 << 16 | 0x3c << 8,
        );
        // No depth clipping, front faces culled, a clockwise front, two clip distances
        // of which the first is a cull distance too.
        put(&mut b, CLIP_CNTL, CLIP_NO_NEAR | CLIP_NO_FAR, !0);
        put(&mut b, SC_MODE, 7, SC_CULL_FRONT | SC_FRONT_CLOCKWISE);
        let distances = 3 | 1 << 8 | OUT_CNTL_DISTANCES_0 | OUT_CNTL_SIDE_BUS;
        put(&mut b, VS_OUT_CNTL, OUT_CNTL_UNDERSTOOD, distances);
        put(
            &mut b,
            POS_FORMAT,
            !0,
            POS_FOUR_COMPONENTS | POS_FOUR_COMPONENTS << 4,
        );
        // Target 1 written in red and alpha only.
        put(&mut b, TARGET_MASK, 0xF0, 0x90);
        let r = registers(&b, false, &Learned::new()).unwrap();
        assert_eq!(
            (r.depth_enable, r.depth_write, r.depth_func, r.depth_bounds),
            (true, true, 2, true)
        );
        assert_eq!(
            (r.stencil_enable, r.stencil_read_mask, r.stencil_write_mask),
            (true, 0x3c, 0x81)
        );
        assert_eq!(
            r.front,
            Face {
                fail: 2,
                depth_fail: 6,
                pass: 4,
                func: 3
            }
        );
        assert_eq!(
            r.back,
            Face {
                fail: 3,
                depth_fail: 1,
                pass: 8,
                func: 5
            }
        );
        assert_eq!(
            (
                r.depth_clip,
                r.cull,
                r.front_counter_clockwise,
                r.clip_distances
            ),
            (false, 2, false, 2)
        );
        assert_eq!((r.blend[0].write_mask, r.blend[1].write_mask), (0xf, 9));

        // Target 0 adds the source to what is there less the source's alpha of it.
        // Target 2 has alpha on its own: for colour the source times the destination's
        // colour, subtracting; for alpha the greater of the two.
        let mut b = block(true, 1);
        put(&mut b, BLEND_CONTROL, !0, blend_word((1, 0, 5), None));
        let own = blend_word((8, 1, 0), Some((10, 3, 1)));
        put(&mut b, BLEND_CONTROL + 8, !0, own);
        let r = registers(&b, true, &Learned::new()).unwrap();
        let over = Blend {
            enable: true,
            src: 2,
            dst: 6,
            op: 1,
            src_alpha: 2,
            dst_alpha: 6,
            op_alpha: 1,
            write_mask: 0xf,
        };
        assert_eq!(r.blend[0], over);
        assert_eq!(
            r.blend[2],
            Blend {
                src: 9,
                dst: 1,
                op: 2,
                src_alpha: 11,
                dst_alpha: 2,
                op_alpha: 5,
                ..over
            }
        );
        assert!(!r.blend[1].enable);
    }

    #[test]
    fn the_block_has_a_word_for_each_interpolant() {
        // 8 bytes more for every two, or one: the words of an odd count padded.
        let sizes: Vec<usize> = (0..6).map(|n| block(true, n.max(1)).len()).collect();
        assert_eq!(sizes, [0x184, 0x184, 0x184, 0x18c, 0x18c, 0x194]);
        assert_eq!(block(false, 0).len(), 0x17c);
        for n in 1..=8 {
            let r = registers(&block(true, n), true, &Learned::new()).unwrap();
            assert_eq!((u32::from(r.params), r.flat_shaded), (n, 0));
        }
        // Flat shaded interpolants are told, and the tail is the last three words
        // whatever their count.
        let mut b = block(true, 5);
        for k in [1, 4] {
            put(&mut b, PS_INPUT_CNTL + 4 * k, INPUT_CNTL_FLAT, !0);
        }
        let r = registers(&b, true, &Learned::new()).unwrap();
        assert_eq!(r.flat_shaded, 0b1_0010);
        // From the first vertex only.
        put(&mut b, SC_MODE, SC_PROVOKING_LAST, !0);
        assert_eq!(
            what(registers(&b, true, &Learned::new())),
            (FIELD, SC_MODE as u32)
        );
        let tail = 0x170 + 4 * 6;
        assert_eq!(r.tail, [filler(tail), filler(tail + 4), filler(tail + 8)]);
        // Blocks of other counts are held to one first: the words before the
        // interpolants' are the same places in each.
        let first = Learned::new();
        for n in [1, 3, 4, 2, 6] {
            assert_eq!(what(registers(&block(true, n), true, &first)), ("taken", 0));
        }
        let mut b = block(true, 4);
        let flipped = !le32(&b, 0x10);
        put(&mut b, 0x10, !0, flipped);
        assert_eq!(what(registers(&b, true, &first)), (DIFFERS, 0x10));
        // The words that count them must count them.
        for (at, two) in [(COUNTS_INTERPOLANTS, 2), (SIZES_INTERPOLANTS, 8 << 16)] {
            let mut b = block(true, 4);
            let fewer = le32(&b, at) - two;
            put(&mut b, at, !0, fewer);
            assert_eq!(what(registers(&b, true, &first)), (DIFFERS, at as u32));
        }
    }

    #[test]
    fn what_is_not_understood_is_held_to_the_first_description() {
        let good = block(true, 1);
        let first = Learned::new();
        assert!(registers(&good, true, &first).is_ok());
        // `mask` of the word at `at` turned over, against the same first description.
        let with = |at: usize, mask: u32| {
            let mut b = good.clone();
            let flipped = !le32(&b, at);
            put(&mut b, at, mask, flipped);
            what(registers(&b, true, &first))
        };
        // A word nothing is known of, whole or by one bit: a depth bias would be one.
        assert_eq!(with(0xac, !0), (DIFFERS, 0xac));
        assert_eq!(with(0x10, 1 << 5), (DIFFERS, 0x10));
        assert_eq!(with(FIXED - 4, 1), (DIFFERS, FIXED as u32 - 4));
        // The bits beside a field that is read: a fill mode is in the word of the cull
        // mode, a float mode in the word of the VGPRs.
        assert_eq!(with(SC_MODE, 1 << 3), (DIFFERS, SC_MODE as u32));
        assert_eq!(with(VS_RSRC1, 1 << 21), (DIFFERS, VS_RSRC1 as u32));
        assert_eq!(with(PS_IN_CONTROL, 1 << 6), (DIFFERS, PS_IN_CONTROL as u32));
        assert_eq!(with(BINNER, 1), (DIFFERS, BINNER as u32));
        assert_eq!(
            with(BLEND_CONTROL + 12, 1 << 13),
            (DIFFERS, BLEND_CONTROL as u32 + 12)
        );
        // What is understood may be anything it can be: the state, and what changes
        // nothing that is drawn.
        assert_eq!(with(SC_MODE, SC_CULL_BACK), ("taken", 0));
        assert_eq!(with(VS_RSRC1, RSRC1_VGPRS), ("taken", 0));
        assert_eq!(with(PS_RSRC1, RSRC1_ROUNDING_OF_HALVES), ("taken", 0));
        assert_eq!(with(VS_RSRC2, RSRC2_USER_SGPRS), ("taken", 0));
        assert_eq!(with(BINNER, BINNER_BIN_SIZES), ("taken", 0));
        assert_eq!(with(BLEND_OPT + 8, !0), ("taken", 0));
        assert_eq!(with(STENCIL_REFMASK, 0xFF), ("taken", 0));
        // (and the tail, which the caller holds: it is handed back as it is)
        let tail = good.len() - 4 * TAIL_WORDS;
        assert_eq!(with(tail + 4, !0), ("taken", 0));
        let mut other = good.clone();
        put(&mut other, tail + 4, !0, 0x0BAD_CAFE);
        let r = registers(&other, true, &first).unwrap();
        assert_eq!(r.tail, [filler(tail), 0x0BAD_CAFE, filler(tail + 8)]);

        // The descriptions without a pixel stage have a first of their own: the pixel
        // stage's registers are not understood there, and held like the rest.
        let bare = Learned::new();
        let plain = block(false, 0);
        assert!(registers(&plain, false, &bare).is_ok());
        let mut other = plain.clone();
        put(&mut other, PS_RSRC1, !0, 0x0BAD_CAFE);
        assert_eq!(
            what(registers(&other, false, &bare)),
            (DIFFERS, PS_RSRC1 as u32)
        );
        // (but not its tail, which is not read without one)
        let mut other = plain.clone();
        put(&mut other, PS_INPUT_CNTL, !0, 0x1234);
        let r = registers(&other, false, &bare).unwrap();
        assert_eq!(r.tail, [0; TAIL_WORDS]);

        // A run that begins with another description holds the rest to that one.
        let again = Learned::new();
        let mut biased = good.clone();
        put(&mut biased, 0xac, !0, 0x3F80_0000);
        assert!(registers(&biased, true, &again).is_ok());
        assert_eq!(what(registers(&good, true, &again)), (DIFFERS, 0xac));
    }

    #[test]
    fn fields_that_are_not_translated_are_refused() {
        // `mask` of the word at `at` set to `value`, as the first description of a run.
        let with = |pixel: bool, at: usize, mask: u32, value: u32| {
            let mut b = block(pixel, 1);
            put(&mut b, at, mask, value);
            what(registers(&b, pixel, &Learned::new()))
        };
        let field = |at: usize| (FIELD, at as u32);
        // A pixel program of 32 lanes.
        assert_eq!(
            with(true, PS_IN_CONTROL, IN_CONTROL_32_LANES, !0).0,
            "a pixel program of 32 lanes"
        );
        // The interpolants: not as many as the parameters, not parameter for
        // parameter, flat, or more than the block has words for.
        assert_eq!(
            with(true, PS_IN_CONTROL, IN_CONTROL_INTERPOLANTS, 2).0,
            "interpolants that are not the vertex stage's parameters"
        );
        assert_eq!(with(true, PS_INPUT_CNTL, !0, 1), field(PS_INPUT_CNTL));
        assert_eq!(with(true, PS_INPUT_CNTL, !0, 1 << 8), field(PS_INPUT_CNTL));
        assert_eq!(with(true, PS_INPUT_CNTL, !0, 1 << 19), field(PS_INPUT_CNTL));
        // The word that pads an odd count of them is zero.
        let pad = PS_INPUT_CNTL + 4;
        assert_eq!(with(true, pad, !0, 1), field(pad));
        let mut b = block(true, 3);
        put(&mut b, PS_INPUT_CNTL + 12, !0, 3);
        assert_eq!(
            what(registers(&b, true, &Learned::new())),
            field(PS_INPUT_CNTL + 12)
        );
        // Parameters exported for no pixel stage, none for one, none and a count.
        assert_eq!(
            with(true, VS_OUT_CONFIG, OUT_CONFIG_NONE, !0),
            field(VS_OUT_CONFIG)
        );
        assert_eq!(
            with(false, VS_OUT_CONFIG, OUT_CONFIG_NONE, 0),
            field(VS_OUT_CONFIG)
        );
        assert_eq!(
            with(false, VS_OUT_CONFIG, OUT_CONFIG_COUNT, 1 << 1),
            field(VS_OUT_CONFIG)
        );
        // Both faces culled; another clip space; one of the two depth planes.
        assert_eq!(with(true, SC_MODE, 3, 3), field(SC_MODE));
        assert_eq!(with(true, CLIP_CNTL, CLIP_PC_SPACE, 0), field(CLIP_CNTL));
        assert_eq!(with(true, CLIP_CNTL, CLIP_NO_NEAR, !0), field(CLIP_CNTL));
        // Distances: a cull distance that is no clip distance, a gap in them, none in
        // the vector that is said to hold them, a second vector, a point size.
        let out = |value: u32| with(true, VS_OUT_CNTL, OUT_CNTL_UNDERSTOOD, value);
        let vector = OUT_CNTL_DISTANCES_0 | OUT_CNTL_SIDE_BUS;
        assert_eq!(out(1 | 2 << 8 | vector), field(VS_OUT_CNTL));
        assert_eq!(out(5 | vector), field(VS_OUT_CNTL));
        assert_eq!(out(vector), field(VS_OUT_CNTL));
        assert_eq!(out(1 | OUT_CNTL_DISTANCES_0), field(VS_OUT_CNTL));
        assert_eq!(out(1 | vector | OUT_CNTL_DISTANCES_1), field(VS_OUT_CNTL));
        assert_eq!(out(1 << 16), field(VS_OUT_CNTL));
        // The distances' vector and the position formats do not agree.
        assert_eq!(out(1 | vector), field(POS_FORMAT));
        let both = POS_FOUR_COMPONENTS | POS_FOUR_COMPONENTS << 4;
        assert_eq!(with(true, POS_FORMAT, !0, both), field(POS_FORMAT));
        // A stencil of one face, of a mask a face, of an operation the PC has none
        // for, counting by another number than one.
        let stencil = |at: usize, mask: u32, value: u32| {
            let mut b = block(true, 1);
            put(&mut b, DEPTH_CONTROL, 1, 1);
            put(&mut b, at, mask, value);
            what(registers(&b, true, &Learned::new()))
        };
        assert_eq!(
            stencil(DEPTH_CONTROL, DEPTH_BACK_FACE, 0),
            field(DEPTH_CONTROL)
        );
        assert_eq!(
            stencil(STENCIL_REFMASK_BF, 0xFF << 8, 0),
            field(STENCIL_REFMASK_BF)
        );
        assert_eq!(stencil(STENCIL_CONTROL, 0xF, 2), field(STENCIL_CONTROL));
        assert_eq!(
            stencil(STENCIL_CONTROL, 0xF << 20, 4 << 20),
            field(STENCIL_CONTROL)
        );
        let mut b = block(true, 1);
        put(&mut b, STENCIL_CONTROL, 0xF << 4, 8 << 4);
        assert_eq!(what(registers(&b, true, &Learned::new())), ("taken", 0));
        put(&mut b, STENCIL_REFMASK_BF, 0xFF << 24, 2 << 24);
        assert_eq!(
            what(registers(&b, true, &Learned::new())),
            field(STENCIL_REFMASK)
        );
        // A raster operation; a factor and a function without a PC equivalent.
        let blend = BLEND_CONTROL + 4;
        assert_eq!(with(true, blend, BLEND_NO_RASTER_OP, 0), field(blend));
        assert_eq!(
            with(true, blend, !0, blend_word((13, 0, 1), None)),
            field(blend)
        );
        assert_eq!(
            with(true, blend, !0, blend_word((1, 5, 1), None)),
            field(blend)
        );
        assert_eq!(
            with(true, blend, !0, blend_word((1, 0, 1), Some((1, 0, 11)))),
            field(blend)
        );
        // A size of its own: of a pixel stage without one, of more interpolants than
        // the block has words for, of fewer.
        let size = |b: &[u8], pixel: bool| what(registers(b, pixel, &Learned::new()));
        let wrong = "a register block of a size not seen";
        assert_eq!(size(&block(true, 1), false), (wrong, 0x184));
        let mut b = block(true, 2);
        put(&mut b, PS_IN_CONTROL, IN_CONTROL_INTERPOLANTS, 3);
        assert_eq!(size(&b, true), (wrong, 0x184));
        let mut b = block(true, 3);
        put(&mut b, PS_IN_CONTROL, IN_CONTROL_INTERPOLANTS, 2);
        assert_eq!(size(&b, true), (wrong, 0x18c));
    }

    #[test]
    fn integer_formats_are_told_apart() {
        assert!(
            integer_format(62) && integer_format(30) && !integer_format(28) && !integer_format(10)
        );
    }
}
