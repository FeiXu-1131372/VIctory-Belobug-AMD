//! Mesh draws launched by the card (`VICTORY_MESH_LAUNCH=1`; off by default:
//! each indirect mesh record is clamped by `crate::indirect`, as before): an
//! amplification shader of ours (`launch.hlsl`, compiled by `build.rs`) in
//! front of every translated mesh shader.
//!
//! After fxceless/VIctory-fork b1d777a (`launch.rs`, from fork PR #1381;
//! made the default there in 0e006f0 after run 362: waiting for the card 21
//! to 2 ms, the usual frame 10 to 15 ms shorter) and kelvaroq's patch 0041,
//! both GPL-3. Ported onto this tree's clamp, its batches and windows.
//!
//! The title draws its meshes one indirect record a call, each from the
//! next slot of an argument buffer its own compute passes wrote: 1,600
//! records a frame in the first rooms and 3,000 to 5,000 in the prologue's
//! heavy frames. Each is bounded by a compute pass of ours between two
//! waits for every earlier shader write (`crate::indirect::bound`, or a
//! batch of them), so the card goes from drawing to compute and back,
//! emptying itself, between the draws.
//!
//! Here the record is read by the draw itself: the pipeline's amplification
//! stage loads its three words where the title's passes wrote them, bounds
//! them as the clamp does (a record of more than 65,535 groups runs empty,
//! one-dimensional), charges the list's budget as the clamp does (a record
//! that does not fit runs empty; `VICTORY_INDIRECT_REST` as there), and
//! launches the mesh groups. The title's own barriers and syncs (host waits
//! for every shader write, `crate::list`) order its passes before the draw,
//! as on the console; nothing of ours runs between draws. A mesh dispatch
//! the CPU knows (`DispatchMesh`) gives its count as a root constant and is
//! launched the same way, unbounded by the budget as before.
//!
//! The draws' amplification groups may run in another order than the
//! list's (the card overlaps draws; nothing orders them now), so when the
//! list's budget runs out, which of its records run empty is the card's
//! order and no longer the list's: the bound on the list's total work, the
//! guard against a list that runs for seconds, is the same.
//!
//! An indirect call with a count buffer or more than one record keeps the
//! clamp and runs on the same pipeline made without the amplification stage
//! (`pipeline::host::Launch::plain`, made the first time one needs it): the
//! translated mesh shader declares the payload either way
//! (`victory_shader::emit::mesh_payload_bytes`), which the driver takes
//! with or without an amplification shader.
//!
//! With the switch off nothing here is used: mesh pipelines, their root
//! signatures, the translated mesh shaders and the draws are as before.

use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::Graphics::Direct3D12::*;

use crate::host::HostList;

/// The amplification stage's code (`build.rs`; empty in a build without
/// `dxc.exe`, and the switch then stays off).
const CODE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/launch.dxil"));

/// The `direct` word for a record the card reads, when a record that does
/// not fit takes the rest of the budget (`launch.hlsl`).
const RECORD_REST: u32 = u32::MAX;
/// As [`RECORD_REST`], when it takes nothing (`VICTORY_INDIRECT_REST=0`).
const RECORD_KEEP: u32 = u32::MAX - 1;

/// Where the amplification shader binds: `b0`, `t0`, `u0` in this space.
const SPACE: u32 = victory_shader::emit::LAUNCH_SPACE;

/// Whether mesh pipelines get the amplification stage, and their indirect
/// mesh records are launched by it. The translated mesh shaders declare the
/// payload the stage needs under the same switch
/// (`victory_shader::emit::mesh_payload_bytes`).
pub(crate) fn on() -> bool {
    mode() != 0
}

/// `VICTORY_MESH_LAUNCH`: 0 off (unset or `0`), 1 on, 2 in turn (`alt`, [`now`]).
fn mode() -> u8 {
    static MODE: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        if !crate::switch::on("VICTORY_MESH_LAUNCH") {
            return 0;
        }
        if CODE.is_empty() {
            tracing::warn!(
                "VICTORY_MESH_LAUNCH is set, but this build has no mesh launch stage (built without dxc.exe): mesh records are clamped as before"
            );
            return 0;
        }
        let alt = std::env::var_os("VICTORY_MESH_LAUNCH").is_some_and(|v| v == "alt");
        tracing::info!(
            alt,
            "mesh launch on (VICTORY_MESH_LAUNCH): mesh pipelines get our amplification stage, which reads each indirect record itself"
        );
        if alt { 2 } else { 1 }
    })
}

/// Whether a mesh draw is launched by the stage now: with `=1` always; with
/// `alt` twenty seconds with, twenty without, in turn, each change said in
/// the log, so that one run measures the card both ways at equal draws (in
/// the phases without, the same pipelines run without their stage
/// (`Launch::plain`) behind the clamp, as with the switch off, but for the
/// payload the mesh shaders declare).
pub(crate) fn now() -> bool {
    match mode() {
        0 => false,
        1 => true,
        _ => {
            static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
            let on = (EPOCH.get_or_init(std::time::Instant::now).elapsed().as_secs() / 20) % 2 == 1;
            static LAST: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(2);
            if LAST.swap(u8::from(on), Ordering::Relaxed) != u8::from(on) {
                tracing::info!(
                    "mesh draws from now (VICTORY_MESH_LAUNCH=alt): {}",
                    if on { "ON, launched by the amplification stage" } else { "off, the clamp before each record" }
                );
            }
            on
        }
    }
}

/// The amplification stage's code.
pub(crate) fn code() -> D3D12_SHADER_BYTECODE {
    D3D12_SHADER_BYTECODE { pShaderBytecode: CODE.as_ptr().cast(), BytecodeLength: CODE.len() }
}

/// The bytes of [`code`], for the pipeline library's names.
pub(crate) fn bytes() -> &'static [u8] {
    CODE
}

/// The three root parameters the stage reads, in order: the direct group
/// count (one constant), the record (a root SRV), the list's budget (a
/// root UAV). Five root words.
pub(crate) fn params() -> [D3D12_ROOT_PARAMETER1; 3] {
    let descriptor = |kind| D3D12_ROOT_PARAMETER1 {
        ParameterType: kind,
        Anonymous: D3D12_ROOT_PARAMETER1_0 {
            Descriptor: D3D12_ROOT_DESCRIPTOR1 {
                ShaderRegister: 0,
                RegisterSpace: SPACE,
                Flags: D3D12_ROOT_DESCRIPTOR_FLAG_DATA_VOLATILE,
            },
        },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_AMPLIFICATION,
    };
    [
        D3D12_ROOT_PARAMETER1 {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER1_0 {
                Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: SPACE, Num32BitValues: 1 },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_AMPLIFICATION,
        },
        descriptor(D3D12_ROOT_PARAMETER_TYPE_SRV),
        descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV),
    ]
}

/// Mesh draws since the last line: records read by the card, dispatches
/// whose count the CPU gave, and indirect mesh calls of pipelines with the
/// stage that were clamped all the same (a count buffer, several records,
/// or a phase without under `alt`).
static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Records the launch of one mesh draw into `list` (`l6` the same list),
/// the mesh pipeline with its stage bound and the stage's parameters at
/// `roots`. False, with nothing recorded, if the list has no budget for a
/// record (as the clamp then runs nothing).
pub(crate) fn record(list: &HostList, l6: &ID3D12GraphicsCommandList6, roots: [u32; 3], what: Launch) -> bool {
    let budget = list.budget();
    let (direct, record, budget) = match what {
        Launch::Record(address) => {
            let Some(budget) = budget else {
                return false;
            };
            static DIRECT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
            let direct = *DIRECT.get_or_init(|| if crate::indirect::rest() == 1 { RECORD_REST } else { RECORD_KEEP });
            (direct, address, budget)
        }
        // The stage reads neither the record nor the budget; live
        // addresses all the same where the list has them.
        Launch::Direct(x) => (x.min(65_535), budget.unwrap_or(0), budget.unwrap_or(0)),
    };
    // SAFETY: an open list with the mesh pipeline and its root signature
    // set; the record and the budget are live buffers the list keeps.
    unsafe {
        list.list.SetGraphicsRoot32BitConstant(roots[0], direct, 0);
        list.list.SetGraphicsRootShaderResourceView(roots[1], record);
        list.list.SetGraphicsRootUnorderedAccessView(roots[2], budget);
        l6.DispatchMesh(1, 1, 1);
    }
    COUNTS[usize::from(matches!(what, Launch::Direct(_)))].fetch_add(1, Ordering::Relaxed);
    each_second();
    true
}

/// Counts an indirect mesh call of a pipeline with the stage that went to
/// the clamp all the same.
pub(crate) fn clamped() {
    COUNTS[2].fetch_add(1, Ordering::Relaxed);
    each_second();
}

/// What one launch reads.
#[derive(Clone, Copy)]
pub(crate) enum Launch {
    /// The record at this address on the card.
    Record(u64),
    /// A group count known on the CPU.
    Direct(u32),
}

/// Says [`line`] once a second, from the launches themselves (no other
/// line of the log is touched), per frame begun meanwhile.
fn each_second() {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    static SECOND: AtomicU64 = AtomicU64::new(0);
    static FRAME: AtomicU64 = AtomicU64::new(0);
    let now = START.get_or_init(std::time::Instant::now).elapsed().as_secs();
    let last = SECOND.load(Ordering::Relaxed);
    if now > last && SECOND.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
        let frame = crate::frame::current();
        let frames = frame.saturating_sub(FRAME.swap(frame, Ordering::Relaxed)).max(1);
        line(frames as f64);
    }
}

/// The counts since the last line, per frame.
fn line(frames: f64) {
    let [records, direct, clamped] = [0, 1, 2].map(|i| COUNTS[i].swap(0, Ordering::Relaxed));
    if records + direct + clamped > 0 {
        tracing::info!(
            "mesh draws launched by the card per frame: {:.0} records read where the title wrote them, {:.0} counts \
             known on the CPU, {:.0} indirect mesh calls clamped as before (a count buffer, several records, or \
             VICTORY_MESH_LAUNCH=alt's phase without)",
            records as f64 / frames,
            direct as f64 / frames,
            clamped as f64 / frames
        );
    }
}
