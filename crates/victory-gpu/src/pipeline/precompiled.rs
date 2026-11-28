//! Device method 0x1c8: a pipeline from a precompiled description.
//!
//! The title makes most of the world's pipelines this way (16,000 and more calls while
//! the world loads): not from shader containers and a state description, but from the
//! console GPU's own form of both. The description is a root signature (ours) and six
//! (pointer, size) pieces:
//!
//! ```text
//! 0 the register block      the state, as values of the GPU's registers ([`state`])
//! 1 the pipeline metadata   formats, the topology type, the input layout ([`state`])
//! 2 pixel code, 3 its program metadata    (both empty without a pixel stage)
//! 4 vertex code, 5 its program metadata   ([`stage`])
//! ```
//!
//! Room for ten more pairs follows, to +0x108: zeros in every probed call but one, which
//! had no vertex stage and a pair 6 and 7 like a stage's (code beside the pixel code, and
//! program metadata beside the register block), an empty input layout and a register
//! block of another layout (0x1e8 bytes): most likely a mesh stage. None of that is
//! decoded (the probes have no bytes of such a stage: the probe writer read six pairs
//! then), so a description with anything there is refused as such, apart from those
//! with no vertex stage at all.
//!
//! A description becomes what a stream's does: shader containers (of our own making,
//! around the programs: [`stage`]) and a [`GraphicsState`], handed on to everything that
//! exists for those (the translation and its cache, the host pipelines, the book).
//!
//! Whatever in a description is not one of the forms understood refuses it: the call
//! fails as it did before the method was written and the title goes without that
//! pipeline, where a guess would draw something wrong. Refusals are counted by their
//! kind and logged once a kind.
//!
//! A description also has words nothing is known of. They are held to what the first
//! description of the run had in them ([`baseline`]): one that differs there is
//! refused by the place. No value read out of a title's description is in this source.
//!
//! shortcut: only with `VICTORY_PIPELINE_1C8=1`, until a run has measured it. The
//! layouts were read off eight probed calls, all of them screen blits and one immediate
//! mode draw; what the world's own pipelines hold is not known before a run.

mod baseline;
mod stage;
mod state;

use std::collections::HashMap;
use std::ffi::CString;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::PCSTR;

use self::baseline::Baseline;
use self::stage::{Element, Link, Refused, Stage, refused};
use super::Shader;
use super::host::GraphicsState;
use crate::object::{HRESULT, Iid, This};

/// Whether the method is on (see the module notes): `VICTORY_PIPELINE_1C8=1`.
fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // Off by default: precompiled pipelines are made only with `VICTORY_PIPELINE_1C8=1`.
    *ON.get_or_init(|| crate::switch::on("VICTORY_PIPELINE_1C8"))
}

/// The pieces of a description, in its order.
const REGISTERS: usize = 0;
const PIPELINE: usize = 1;
const PIXEL_CODE: usize = 2;
const PIXEL_META: usize = 3;
const VERTEX_CODE: usize = 4;
const VERTEX_META: usize = 5;

/// The most a piece is read to: the state pieces are a few hundred bytes, a program
/// some thousands.
const MOST: [usize; 6] = [0x1000, 0x4000, 1 << 20, 0x1_0000, 1 << 20, 0x1_0000];

/// The (pointer, size) pairs of a description, after its root signature.
pub(crate) const PAIRS: usize = 16;

/// Which of the pairs past the six read hold something (bit n: pair n), from the
/// description's words.
fn stages_past(words: &[u64]) -> u32 {
    (6..PAIRS)
        .filter(|&n| words.get(1 + 2 * n..3 + 2 * n).is_some_and(|p| p != [0, 0]))
        .fold(0, |m, n| m | 1 << n)
}

/// A description's six pieces out of title memory.
fn pieces(desc: *const u8) -> Result<[Vec<u8>; 6], Refused> {
    // The root signature, then (pointer, size) six times; the other ten pairs are read
    // where they can be (a description that ends early has nothing there).
    let mut head = [0u8; 8 * (1 + 2 * PAIRS)];
    if desc.is_null() || !crate::host::read_into(desc, &mut head[..8 * 13]) {
        return refused("a description that cannot be read", 0);
    }
    crate::host::read_there(desc.wrapping_add(8 * 13), &mut head[8 * 13..]);
    let words: Vec<u64> = head
        .chunks_exact(8)
        .map(|w| u64::from_le_bytes(w.try_into().expect("8 bytes")))
        .collect();
    let past = stages_past(&words);
    if past != 0 {
        return refused(
            "a stage in the description's pairs past the sixth (a mesh stage, likely)",
            past,
        );
    }
    let word = |n: usize| words[n];
    let mut pieces: [Vec<u8>; 6] = Default::default();
    for (n, piece) in pieces.iter_mut().enumerate() {
        let (at, size) = (word(1 + 2 * n), word(2 + 2 * n));
        if at == 0 && size == 0 {
            continue;
        }
        if at == 0 || size == 0 || size > MOST[n] as u64 {
            return refused("a piece of a size that is not understood", n as u32);
        }
        piece.resize(size as usize, 0);
        if crate::host::read_there(at as *const u8, piece) != piece.len() {
            return refused("a piece that cannot be read", n as u32);
        }
    }
    Ok(pieces)
}

/// The title's input layout with every byte offset worked out, as D3D12 places an
/// appended element (`GraphicsState::elements`): at the next multiple of the smaller of
/// 4 and its size.
fn elements(layout: &[state::LayoutElement]) -> Result<Vec<Element>, Refused> {
    let mut next = [0u32; 32];
    let mut out = Vec::new();
    for (n, e) in layout.iter().enumerate() {
        let format = crate::resource::pc_format(e.format);
        let Some((bytes, 1)) = crate::resource::element(format) else {
            return refused("an input element of a format without a size", e.format);
        };
        let bytes = bytes as u32;
        if e.slot >= 32 || e.class > 1 || (e.class == 0 && e.step != 0) {
            return refused(
                "an input element of a slot or class that is not understood",
                n as u32,
            );
        }
        let offset = match e.offset {
            u32::MAX => next[e.slot as usize]
                .checked_next_multiple_of(bytes.clamp(1, 4))
                .unwrap_or(u32::MAX),
            offset => offset,
        };
        next[e.slot as usize] = offset.saturating_add(bytes);
        out.push(Element {
            name: e.name.clone(),
            index: e.index,
            format,
            bytes,
            slot: e.slot,
            offset,
            per_instance: e.class == 1,
        });
    }
    Ok(out)
}

/// The stages of a description as the layer keeps shaders (the containers made of
/// them are kept there alone), and the elements the vertex program fetches: their place
/// in the title's layout, each with the format the host's layout must give it.
struct Stages {
    shaders: Vec<Arc<Shader>>,
    fetched: Vec<(usize, u32)>,
}

/// A description understood: its stages, and its state.
struct Understood {
    stages: Arc<Stages>,
    meta: state::Meta,
    registers: state::Registers,
    elements: Vec<Element>,
    steps: Vec<u32>,
}

/// The stages of descriptions seen before, and those refused.
type Seen = HashMap<[u8; 32], Result<Arc<Stages>, Refused>>;

/// What a run keeps from one description to the next.
struct Run {
    /// What its first descriptions held where they are not understood.
    first: Baseline,
    /// The stages seen before, by everything their containers are made from: the
    /// conversion is the costly part of a call, and the title makes the same stages
    /// into many pipelines. (What is kept here was held to `first`.)
    stages: Mutex<Option<Seen>>,
}

impl Run {
    const fn new() -> Run {
        Run {
            first: Baseline::new(),
            stages: Mutex::new(None),
        }
    }
}

static RUN: Run = Run::new();

/// Says what the baseline has learned, each time it has learned more: a short hash of
/// it, by which two runs can be told to have been held to the same.
fn note_baseline() {
    static NOTED: AtomicUsize = AtomicUsize::new(0);
    let parts = RUN.first.learned();
    if NOTED.fetch_max(parts, Ordering::Relaxed) < parts {
        let words = RUN.first.words();
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        tracing::info!(
            parts,
            words = words.len(),
            mark = &blake3::hash(&bytes).to_hex()[..16],
            "precompiled pipelines: what is not understood of a description is held to the first one's"
        );
    }
}

/// What a description says. It is held to the first descriptions of `run` where it is
/// not understood, and is one of them if none came before it.
fn understand(pieces: &[Vec<u8>; 6], run: &Run) -> Result<Understood, Refused> {
    let first = &run.first;
    let pixel = match (pieces[PIXEL_CODE].is_empty(), pieces[PIXEL_META].is_empty()) {
        (false, false) => true,
        (true, true) => false,
        _ => return refused("half a pixel stage", 0),
    };
    if pieces[VERTEX_CODE].is_empty() || pieces[VERTEX_META].is_empty() {
        return refused("no vertex stage", 0);
    }
    // Those with a pixel stage and those without, each to their own first.
    let class = usize::from(pixel);
    let meta = state::pipeline_meta(&pieces[PIPELINE], &first.pipeline[class])?;
    let registers = state::registers(&pieces[REGISTERS], pixel, &first.registers[class])?;
    // The tail of the block is held to the first description's with the same targets.
    if pixel {
        let key: Vec<u8> = [meta.target_count]
            .iter()
            .chain(&meta.targets)
            .copied()
            .collect();
        if let Some(n) = first.tails.differs(&key, &registers.tail) {
            return refused(
                "a register block tail that differs from the first one's with the same targets",
                (pieces[REGISTERS].len() - 4 * (state::TAIL_WORDS - n)) as u32,
            );
        }
    }
    let elements = elements(&meta.elements)?;
    let targets = &meta.targets[..usize::from(meta.target_count)];
    let integer = |f: &u8| state::integer_format(crate::resource::pc_format(u32::from(*f)));
    let link = Link {
        col_format: registers.col_format,
        input_addr: registers.input_addr,
        params: registers.params,
        clip_distances: registers.clip_distances,
        flat_shaded: registers.flat_shaded,
        integer_targets: targets
            .iter()
            .enumerate()
            .filter(|t| integer(t.1))
            .fold(0, |m, t| m | 1 << t.0),
    };
    let key = {
        let mut h = blake3::Hasher::new();
        for piece in &pieces[PIXEL_CODE..=VERTEX_META] {
            h.update(&(piece.len() as u64).to_le_bytes());
            h.update(piece);
        }
        h.update(
            format!(
                "{elements:?} {link:?} {} {}",
                registers.vertex_vgprs, registers.pixel_vgprs
            )
            .as_bytes(),
        );
        *h.finalize().as_bytes()
    };
    let known = run
        .stages
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|s| s.get(&key).cloned());
    let stages = match known {
        Some(stages) => stages,
        None => {
            let vertex = Stage {
                code: &pieces[VERTEX_CODE],
                meta: &pieces[VERTEX_META],
                vgprs: registers.vertex_vgprs,
            };
            let pixel = pixel.then(|| Stage {
                code: &pieces[PIXEL_CODE],
                meta: &pieces[PIXEL_META],
                vgprs: registers.pixel_vgprs,
            });
            let made =
                stage::containers(&vertex, pixel.as_ref(), &elements, &link, &first.programs).map(
                    |made| {
                        let mut shaders = vec![super::shader("vertex", &made.vertex)];
                        shaders.extend(made.pixel.as_ref().map(|c| super::shader("pixel", c)));
                        Arc::new(Stages {
                            shaders,
                            fetched: made.fetched,
                        })
                    },
                );
            let mut seen = run.stages.lock().unwrap_or_else(|e| e.into_inner());
            seen.get_or_insert_with(HashMap::new)
                .entry(key)
                .or_insert(made)
                .clone()
        }
    }?;
    let steps = meta.elements.iter().map(|e| e.step).collect();
    Ok(Understood {
        stages,
        meta,
        registers,
        elements,
        steps,
    })
}

/// The state of a description as a stream's would be.
fn graphics(u: &Understood) -> Box<GraphicsState> {
    let r = &u.registers;
    let count = usize::from(u.meta.target_count);
    let target = |b: &state::Blend| D3D12_RENDER_TARGET_BLEND_DESC {
        BlendEnable: b.enable.into(),
        LogicOpEnable: false.into(),
        SrcBlend: D3D12_BLEND(b.src.into()),
        DestBlend: D3D12_BLEND(b.dst.into()),
        BlendOp: D3D12_BLEND_OP(b.op.into()),
        SrcBlendAlpha: D3D12_BLEND(b.src_alpha.into()),
        DestBlendAlpha: D3D12_BLEND(b.dst_alpha.into()),
        BlendOpAlpha: D3D12_BLEND_OP(b.op_alpha.into()),
        LogicOp: D3D12_LOGIC_OP_NOOP,
        RenderTargetWriteMask: b.write_mask,
    };
    // One description for every target where the targets' agree, as the title's
    // streams have it.
    let alike = r.blend[..count.max(1)].iter().all(|b| *b == r.blend[0]);
    let face = |f: &state::Face| D3D12_DEPTH_STENCILOP_DESC {
        StencilFailOp: D3D12_STENCIL_OP(f.fail.into()),
        StencilDepthFailOp: D3D12_STENCIL_OP(f.depth_fail.into()),
        StencilPassOp: D3D12_STENCIL_OP(f.pass.into()),
        StencilFunc: D3D12_COMPARISON_FUNC(f.func.into()),
    };
    let names: Vec<CString> = u
        .elements
        .iter()
        .map(|e| CString::new(e.name.as_str()).expect("a name without a NUL"))
        .collect();
    // The title's layout whole, each element at the offset worked out; one the vertex
    // program fetches in the format it fetches it as.
    let inputs = u
        .elements
        .iter()
        .zip(&names)
        .zip(&u.steps)
        .enumerate()
        .map(|(n, ((e, name), &step))| {
            let fetched = u
                .stages
                .fetched
                .iter()
                .find(|f| f.0 == n)
                .map_or(e.format, |f| f.1);
            D3D12_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(name.as_ptr().cast()),
                SemanticIndex: e.index,
                Format: DXGI_FORMAT(fetched as i32),
                InputSlot: e.slot,
                AlignedByteOffset: e.offset,
                InputSlotClass: D3D12_INPUT_CLASSIFICATION(i32::from(e.per_instance)),
                InstanceDataStepRate: step,
            }
        })
        .collect();
    let mut formats = [DXGI_FORMAT_UNKNOWN; 8];
    for (to, &from) in formats.iter_mut().zip(&u.meta.targets[..count]) {
        *to = DXGI_FORMAT(
            crate::resource::target_format(crate::resource::pc_format(from.into())) as i32,
        );
    }
    Box::new(GraphicsState {
        blend: D3D12_BLEND_DESC {
            AlphaToCoverageEnable: false.into(),
            IndependentBlendEnable: (!alike).into(),
            RenderTarget: std::array::from_fn(|n| target(&r.blend[if alike { 0 } else { n }])),
        },
        sample_mask: u.meta.sample_mask,
        rasterizer: D3D12_RASTERIZER_DESC {
            FillMode: D3D12_FILL_MODE_SOLID,
            CullMode: D3D12_CULL_MODE(r.cull.into()),
            FrontCounterClockwise: r.front_counter_clockwise.into(),
            DepthClipEnable: r.depth_clip.into(),
            ..Default::default()
        },
        depth: D3D12_DEPTH_STENCIL_DESC {
            DepthEnable: r.depth_enable.into(),
            DepthWriteMask: if r.depth_write {
                D3D12_DEPTH_WRITE_MASK_ALL
            } else {
                D3D12_DEPTH_WRITE_MASK_ZERO
            },
            DepthFunc: D3D12_COMPARISON_FUNC(r.depth_func.into()),
            StencilEnable: r.stencil_enable.into(),
            StencilReadMask: r.stencil_read_mask,
            StencilWriteMask: r.stencil_write_mask,
            FrontFace: face(&r.front),
            BackFace: face(&r.back),
        },
        depth_bounds: r.depth_bounds,
        inputs,
        names,
        strip_cut: D3D12_INDEX_BUFFER_STRIP_CUT_VALUE_DISABLED,
        topology: D3D12_PRIMITIVE_TOPOLOGY_TYPE(u.meta.topology.into()),
        targets: D3D12_RT_FORMAT_ARRAY {
            RTFormats: formats,
            NumRenderTargets: count as u32,
        },
        depth_format: DXGI_FORMAT(crate::resource::pc_format(u.meta.depth_format.into()) as i32),
        samples: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
    })
}

static MADE: AtomicU32 = AtomicU32::new(0);

/// The most kinds of refusal told apart by their detail too (it may be an offset into
/// code: there is no end to those).
const KINDS: usize = 64;

/// The refusals so far, by kind: what was not understood, and where.
struct Refusals {
    kinds: Vec<(Refused, u32)>,
    total: u32,
}

static REFUSALS: Mutex<Refusals> = Mutex::new(Refusals {
    kinds: Vec::new(),
    total: 0,
});

impl Refusals {
    /// Counts `why`. The number of its kind if it is the first of one, which is then
    /// logged and written out.
    fn count(&mut self, why: Refused) -> Option<u32> {
        self.total += 1;
        // Past the most kinds: by the reason alone.
        let known =
            |kinds: &[(Refused, u32)], k: Refused| kinds.iter().position(|kind| kind.0 == k);
        let rest = Refused {
            detail: u32::MAX,
            ..why
        };
        let full = self.kinds.len() >= KINDS;
        let at =
            known(&self.kinds, why).or_else(|| if full { known(&self.kinds, rest) } else { None });
        match at {
            Some(at) => {
                self.kinds[at].1 += 1;
                None
            }
            None if full => {
                self.kinds.push((rest, 1));
                None
            }
            None => {
                self.kinds.push((why, 1));
                Some(self.kinds.len() as u32)
            }
        }
    }

    /// The kinds with the most refusals, most first.
    fn most(&self) -> Vec<String> {
        let mut kinds = self.kinds.clone();
        kinds.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then(a.0.what.cmp(b.0.what))
                .then(a.0.detail.cmp(&b.0.detail))
        });
        kinds
            .iter()
            .take(16)
            .map(|(why, count)| format!("{count} x {why}"))
            .collect()
    }
}

/// Whether the `n`th of something is one to log the count at.
fn milestone(n: u32) -> bool {
    n.is_power_of_two() || n.is_multiple_of(2048)
}

/// Counts a refusal by its kind; the first of a kind is logged, and written out for
/// whoever extends the method (`crate::device::probe`, with `VICTORY_PIPELINE_PROBE`).
fn refuse(why: Refused, desc: *const u8) {
    let mut refusals = REFUSALS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(kind) = refusals.count(why) {
        // (past the numbers the method's own first calls are written under)
        let probe = 1000 + kind;
        tracing::warn!(
            why = %why,
            probe,
            "a precompiled pipeline that is not understood: the title goes without it (logged once a kind)"
        );
        crate::device::probe(0x1c8, probe, desc);
    }
    if refusals.total >= 16 && milestone(refusals.total) {
        tracing::warn!(
            made = MADE.load(Ordering::Relaxed),
            refused = refusals.total,
            kinds = refusals.kinds.len(),
            most = ?refusals.most(),
            "precompiled pipelines so far"
        );
    }
}

/// Device method 0x1c8 `(this, description, interface id, out)`. `None`: not made (off,
/// or refused and counted), and the call fails as an unknown method's does.
pub(crate) fn create(desc: *const u8, iid: *const Iid, out: *mut This) -> Option<HRESULT> {
    if !on() {
        return None;
    }
    let understood = pieces(desc).and_then(|pieces| understand(&pieces, &RUN));
    note_baseline();
    let u = match understood {
        Ok(u) => u,
        Err(why) => {
            refuse(why, desc);
            return None;
        }
    };
    let shaders = u.stages.shaders.clone();
    let made = MADE.fetch_add(1, Ordering::Relaxed) + 1;
    if milestone(made) {
        let refused = REFUSALS.lock().unwrap_or_else(|e| e.into_inner()).total;
        tracing::info!(
            made,
            refused,
            ?shaders,
            "precompiled pipelines made (method 0x1c8)"
        );
    }
    Some(super::hand_out(shaders, Some(graphics(&u)), iid, out))
}

#[cfg(test)]
mod tests {
    use super::stage::tests as programs;
    use super::state::tests as states;
    use super::*;

    /// A description of our own: the vertex and pixel programs of the stage tests, a
    /// layout that names what they fetch, one float target.
    fn description(pixel: bool) -> [Vec<u8>; 6] {
        let (vertex, vertex_dwords) = programs::code(&programs::vertex_body());
        let (pixel_code, pixel_dwords) = programs::code(&programs::pixel_body());
        let layout = [("PLACE", 16, 4), ("BEND", 31, 12), ("TINT", 28, u32::MAX)];
        let mut pieces = [
            states::block(pixel, 1),
            states::meta_piece(if pixel { &[10] } else { &[] }, 40, 3, &layout),
            pixel_code,
            programs::meta(pixel_dwords, &[]),
            vertex,
            programs::meta(vertex_dwords, &programs::VERTEX_USED),
        ];
        if !pixel {
            pieces[PIXEL_CODE].clear();
            pieces[PIXEL_META].clear();
            // (the vertex program still exports its parameter)
        }
        pieces
    }

    fn what<T>(r: Result<T, Refused>) -> &'static str {
        r.err().map_or("taken", |e| e.what)
    }

    #[test]
    fn refusals_are_counted_by_kind() {
        let mut r = Refusals {
            kinds: Vec::new(),
            total: 0,
        };
        let why = |what, detail| Refused { what, detail };
        assert_eq!(r.count(why("a word", 0x10)), Some(1));
        assert_eq!(r.count(why("a word", 0x10)), None);
        assert_eq!(r.count(why("a word", 0x14)), Some(2));
        assert_eq!(r.count(why("a word", 0x10)), None);
        assert_eq!(r.most(), ["3 x a word (0x10)", "1 x a word (0x14)"]);
        // Past the most kinds a reason is one kind, whatever its detail.
        for detail in 0..KINDS as u32 - 2 {
            r.count(why("a fetch", detail));
        }
        assert_eq!((r.kinds.len(), r.total), (KINDS, 2 + KINDS as u32));
        assert_eq!(r.count(why("a fetch", 1000)), None);
        assert_eq!(r.count(why("a fetch", 1001)), None);
        assert_eq!(r.count(why("a word", 0x14)), None);
        assert_eq!((r.kinds.len(), r.total), (KINDS + 1, 5 + KINDS as u32));
        assert_eq!(r.kinds[KINDS], (why("a fetch", u32::MAX), 2));
        assert!(
            milestone(1) && milestone(64) && milestone(4096) && milestone(6144) && !milestone(6145)
        );
    }

    #[test]
    fn a_description_becomes_containers_and_a_state() {
        let run = Run::new();
        let u = understand(&description(true), &run).unwrap();
        let stages: Vec<&str> = u.stages.shaders.iter().map(|s| s.stage).collect();
        assert_eq!(stages, ["vertex", "pixel"]);
        assert_eq!(u.stages.fetched, [(0, 16), (1, 31)]);
        // The appended element lies after the one before it.
        assert_eq!(
            u.elements.iter().map(|e| e.offset).collect::<Vec<_>>(),
            [4, 12, 16]
        );
        let g = graphics(&u);
        assert_eq!(g.inputs.len(), 3);
        let input = |n: usize| {
            (
                g.inputs[n].Format.0,
                g.inputs[n].AlignedByteOffset,
                g.inputs[n].InputSlot,
            )
        };
        assert_eq!(
            (input(0), input(1), input(2)),
            ((16, 4, 0), (31, 12, 0), (28, 16, 0))
        );
        assert_eq!(g.names[2].to_str(), Ok("TINT"));
        assert_eq!(
            (
                g.targets.NumRenderTargets,
                g.targets.RTFormats[0],
                g.depth_format
            ),
            (1, DXGI_FORMAT(10), DXGI_FORMAT(40))
        );
        assert_eq!(g.topology, D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE);
        assert_eq!(
            (g.rasterizer.CullMode, g.rasterizer.FillMode),
            (D3D12_CULL_MODE_NONE, D3D12_FILL_MODE_SOLID)
        );
        assert!(
            g.rasterizer.FrontCounterClockwise.as_bool() && g.rasterizer.DepthClipEnable.as_bool()
        );
        assert!(!g.depth.DepthEnable.as_bool() && !g.depth.StencilEnable.as_bool());
        assert_eq!(
            (g.depth.StencilReadMask, g.depth.StencilWriteMask),
            (0xff, 0xff)
        );
        assert_eq!(g.depth.FrontFace.StencilPassOp, D3D12_STENCIL_OP_KEEP);
        assert!(
            !g.blend.IndependentBlendEnable.as_bool()
                && !g.blend.RenderTarget[0].BlendEnable.as_bool()
        );
        assert_eq!(g.blend.RenderTarget[0].RenderTargetWriteMask, 0xf);
        // The same stages again are the same shaders.
        let again = understand(&description(true), &run).unwrap();
        assert!(Arc::ptr_eq(&u.stages, &again.stages));
    }

    #[test]
    fn the_registers_state_reaches_the_host_description() {
        let mut d = description(true);
        // Depth tested "less or equal" and written, back faces culled, the one target
        // multiplied by the source and written without its alpha (the registers'
        // numbers: depth test and write on with function 3; cull bit 1; the factors
        // destination colour 8 and zero 0 with function add 0).
        let block = &mut d[REGISTERS];
        states::put(block, states::AT_DEPTH_CONTROL, 0x7F, 2 | 4 | 3 << 4);
        states::put(block, states::AT_SC_MODE, 3, 2);
        let multiply = states::blend_word((8, 0, 0), None);
        states::put(block, states::AT_BLEND_CONTROL, !0, multiply);
        states::put(block, states::AT_TARGET_MASK, 0xF, 7);
        let g = graphics(&understand(&d, &Run::new()).unwrap());
        assert!(g.depth.DepthEnable.as_bool());
        assert_eq!(
            (g.depth.DepthWriteMask, g.depth.DepthFunc),
            (D3D12_DEPTH_WRITE_MASK_ALL, D3D12_COMPARISON_FUNC_LESS_EQUAL)
        );
        assert_eq!(g.rasterizer.CullMode, D3D12_CULL_MODE_BACK);
        let t = &g.blend.RenderTarget[0];
        assert!(t.BlendEnable.as_bool());
        assert_eq!(
            (t.SrcBlend, t.DestBlend, t.BlendOp),
            (D3D12_BLEND_DEST_COLOR, D3D12_BLEND_ZERO, D3D12_BLEND_OP_ADD)
        );
        assert_eq!(t.RenderTargetWriteMask, 7);
    }

    #[test]
    fn a_description_not_understood_is_refused() {
        let with = |change: &dyn Fn(&mut [Vec<u8>; 6])| {
            let mut d = description(true);
            change(&mut d);
            what(understand(&d, &Run::new()))
        };
        assert_eq!(with(&|_| {}), "taken");
        assert_eq!(with(&|d| d[PIXEL_META].clear()), "half a pixel stage");
        assert_eq!(with(&|d| d[VERTEX_CODE].clear()), "no vertex stage");
        // A pixel stage the registers do not count on.
        assert_eq!(
            with(&|d| d[REGISTERS] = states::block(false, 0)),
            "a register block of a size not seen"
        );
        // An integer target the pixel program exports a colour to.
        assert_eq!(
            with(&|d| d[PIPELINE] =
                states::meta_piece(&[30], 0, 3, &[("PLACE", 16, 4), ("BEND", 31, 12)])),
            "a colour export to an integer render target"
        );
        // A layout without what the vertex program fetches, and one of a format
        // without a size.
        assert_eq!(
            with(&|d| d[PIPELINE] = states::meta_piece(&[10], 0, 3, &[("PLACE", 16, 4)])),
            "a vertex fetch no element of the input layout names"
        );
        assert_eq!(
            with(&|d| d[PIPELINE] = states::meta_piece(&[10], 0, 3, &[("PLACE", 200, 4)])),
            "an input element of a format without a size"
        );
        // Without a pixel stage the vertex program may export no parameter.
        assert_eq!(
            what(understand(&description(false), &Run::new())),
            "a vertex export that is not translated"
        );
    }

    #[test]
    fn a_stage_past_the_sixth_pair_is_told() {
        let mut words = vec![0u64; 1 + 2 * PAIRS];
        (words[1], words[2]) = (0x1000, 0x180);
        assert_eq!(stages_past(&words), 0);
        (words[1 + 2 * 6], words[2 + 2 * 6]) = (0x2000, 0xa00);
        (words[1 + 2 * 7], words[2 + 2 * 7]) = (0x3000, 0x2d0);
        assert_eq!(stages_past(&words), 0b1100_0000);
        // Half a pair is something too; a description that ends early has nothing.
        words[2 + 2 * 15] = 4;
        assert_eq!(stages_past(&words), 1 << 15 | 0b1100_0000);
        assert_eq!(stages_past(&words[..13]), 0);
    }

    #[test]
    fn a_register_block_tail_is_held_to_the_first_with_the_same_targets() {
        const DIFFERS: &str =
            "a register block tail that differs from the first one's with the same targets";
        let run = Run::new();
        assert!(understand(&description(true), &run).is_ok());
        let flip = |d: &mut [Vec<u8>; 6]| {
            let at = d[REGISTERS].len() - 8;
            d[REGISTERS][at] ^= 1;
            at as u32
        };
        let mut d = description(true);
        let at = flip(&mut d);
        assert_eq!(what(understand(&d, &run)), DIFFERS);
        assert_eq!(understand(&d, &run).err().map(|e| e.detail), Some(at));
        // With other targets it is the first of its own, and the rest are held to it.
        let layout = [("PLACE", 16, 4), ("BEND", 31, 12), ("TINT", 28, u32::MAX)];
        d[PIPELINE] = states::meta_piece(&[2], 40, 3, &layout);
        assert!(understand(&d, &run).is_ok());
        flip(&mut d);
        assert_eq!(what(understand(&d, &run)), DIFFERS);
    }

    #[test]
    fn a_description_is_held_to_the_first_of_the_run() {
        let first = Run::new();
        assert!(understand(&description(true), &first).is_ok());
        assert!(understand(&description(true), &first).is_ok());
        let with = |change: &dyn Fn(&mut [Vec<u8>; 6])| {
            let mut d = description(true);
            change(&mut d);
            what(understand(&d, &first))
        };
        // A bit turned over in a word nothing is known of: of the register block, of
        // the pipeline metadata, of the header of a program's metadata.
        assert_eq!(
            with(&|d| d[REGISTERS][0x10] ^= 1),
            "a register block word that differs from the first description's"
        );
        assert_eq!(
            with(&|d| d[PIPELINE][0x04] ^= 1),
            "a pipeline metadata word that differs from the first description's"
        );
        assert_eq!(
            with(&|d| d[VERTEX_META][0] ^= 1),
            "a program metadata header that differs from the first program's"
        );
        // One without a pixel stage is not held to those with one (it gets as far as
        // its vertex program, which exports what no pixel stage reads).
        assert_eq!(
            what(understand(&description(false), &first)),
            "a vertex export that is not translated"
        );
        // A run that begins with the other description is held to that one.
        let again = Run::new();
        let mut other = description(true);
        other[REGISTERS][0x10] ^= 1;
        assert!(understand(&other, &again).is_ok());
        assert_eq!(
            what(understand(&description(true), &again)),
            "a register block word that differs from the first description's"
        );
    }
}
