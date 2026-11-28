//! Typed buffer loads and stores of 32-bit channels (`buffer_load_format_*`,
//! `buffer_store_format_*`) and buffer atomics on a typed view, on the host: whether the
//! bits a buffer holds as data come back as they are. The console's format conversion of a
//! 32-bit channel is the identity, and titles keep counters and packed words in such
//! buffers (one view of 4-byte elements read by `buffer_load_format_x`, written by
//! `buffer_store_format_xyzw` and counted in by `buffer_atomic_add`).

use super::host::{Dispatch, Host, Root, View};
use super::{HostShader, lower, validator};
use crate::native::{
    ComputeIo, HwStage, NativeProgram, ResourceType, RootParam, RootType, StageIo, UsedResource,
};
use crate::{io, resource, structure};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32_SINT, DXGI_FORMAT_R32_UINT,
};

const S_ENDPGM: u32 = 0xBF81_0000;

/// Bit patterns kept as data in buffers of 32-bit channels that a float conversion would
/// change: small integers (denormals as floats), a negative denormal, quiet and signalling
/// NaNs with payloads, all ones; and two that it would not (a normal float, 0.125).
const BITS: [u32; 8] = [
    5,
    0x8000_0003,
    0x7FC0_0001,
    0x7F80_0001,
    0xFFFF_FFFF,
    1,
    0x0080_0000,
    0x3E00_0000,
];

/// The buffer: [`BITS`] at 0, the copies at 8, the stored 5s at 16, counters from 100 at
/// 24 (by index), a counter from 0 at 32 (by offset).
fn data() -> Vec<u32> {
    let mut d = BITS.to_vec();
    d.resize(24, 0);
    d.extend(100..108);
    d.resize(40, 0);
    d
}

/// A 32-lane console wave whose threads t below 8 read element t of a typed buffer of
/// 4-byte elements (`buffer_load_format_x`) and write it back at element t + 8, write 5 at
/// element t + 16 (`buffer_store_format_xyzw`, the other channels 0), add 1 to element
/// t + 24 by index and 16 to element 32 by offset (`buffer_atomic_add`).
fn program() -> NativeProgram {
    let body = [
        0x7DA8_0088, // v_cmpx_gt_u32 exec_lo, 8, v0
        0xE000_2000,
        0x8002_0100, // buffer_load_format_x v1, v0, s[8:11], 0 idxen
        0x7E04_0280, // v_mov_b32 v2, 0
        0x7E06_0280, // v_mov_b32 v3, 0
        0x7E08_0280, // v_mov_b32 v4, 0
        0x4A0A_0088, // v_add_nc_u32 v5, 8, v0
        0xBF8C_3F70, // s_waitcnt vmcnt(0)
        0xE01C_2000,
        0x8002_0105, // buffer_store_format_xyzw v[1:4], v5, s[8:11], 0 idxen
        0x7E0E_0285, // v_mov_b32 v7, 5
        0x7E10_0280, // v_mov_b32 v8, 0
        0x7E12_0280, // v_mov_b32 v9, 0
        0x7E14_0280, // v_mov_b32 v10, 0
        0x4A0C_0090, // v_add_nc_u32 v6, 16, v0
        0xE01C_2000,
        0x8002_0706, // buffer_store_format_xyzw v[7:10], v6, s[8:11], 0 idxen
        0x4A16_0098, // v_add_nc_u32 v11, 24, v0
        0x7E18_0281, // v_mov_b32 v12, 1
        0xE0C8_2000,
        0x8002_0C0B, // buffer_atomic_add v12, v11, s[8:11], 0 idxen
        0x7E1A_0290, // v_mov_b32 v13, 16
        0xE0C8_0080,
        0x8002_0D00, // buffer_atomic_add v13, v0, s[8:11], 0 offset:128
    ];
    let mut words = vec![
        0xBE85_0380, // s_mov_b32 s5, 0
        0x3D << 26 | 0x02 << 18 | 8 << 6 | 2,
        125 << 25, // s_load_dwordx4 s[8:11], s[4:5], 0
    ];
    words.extend_from_slice(&body);
    words.push(S_ENDPGM);
    NativeProgram {
        stage: HwStage::Cs,
        wave64: false,
        vgprs: 16,
        layout: vec![
            RootParam {
                root: RootType::Constants,
                table_offset_dwords: 0,
                sgprs: 4,
                base_register: 0,
                user_data: 0,
                slot: 0,
            },
            RootParam {
                root: RootType::Table,
                table_offset_dwords: 0,
                sgprs: 1,
                base_register: 0,
                user_data: 4,
                slot: 1,
            },
        ],
        // A view of 4-byte elements, as the title's counter buffer.
        used: vec![UsedResource {
            kind: ResourceType::Uav,
            root: RootType::Table,
            table_offset_dwords: 0,
            lower_bound: 0,
            stride: 4,
            dwords: 4,
            user_data: 4,
            slot: 1,
        }],
        io: StageIo::Cs(ComputeIo {
            rsrc2: 5 << 1, // 5 user SGPRs: s0..s4
            threads: [32, 1, 1],
        }),
        code: words.iter().flat_map(|w| w.to_le_bytes()).collect(),
    }
}

/// [`program`] translated for a host of 32-lane waves.
fn emitted() -> HostShader {
    let native = program();
    let bytes = crate::dxbc::build(&[]);
    let c = super::Container::parse(&bytes).expect("container");
    let p = crate::spill::build(&native).expect("build");
    let st = structure::structure(&p).expect("structure");
    let res =
        resource::track(&p, &native.layout, native.stage, Some(&st)).expect("resource::track");
    let io = io::raise(&p, &native).expect("io::raise");
    let was = lower::TEST_HOST_WAVE.replace(Some(32));
    let out = super::emit_waved(&c, &native, &p, &st, &io, &res);
    lower::TEST_HOST_WAVE.set(was);
    out.unwrap_or_else(|e| panic!("emit: {e}")).0
}

/// The buffer after `shader` ran on the hardware device over a typed UAV of `format`
/// holding [`data`]; None (and a line) without a device that takes it.
fn on_the_card(shader: &HostShader, format: DXGI_FORMAT) -> Option<Vec<u32>> {
    let Ok(host) = Host::new(false) else {
        eprintln!("no SM 6.6 hardware device; not run");
        return None;
    };
    let Ok((root, pso)) = host.compute_pipeline(shader) else {
        eprintln!("the hardware device does not take this program; not run");
        return None;
    };
    let data = data();
    let ud = vec![0u32; shader.user_data_dwords().max(1) as usize];
    let out = host
        .dispatch(
            &root,
            &pso,
            &Dispatch {
                roots: vec![(0, Root::Constants(ud))],
                views: &[View::FormatUav {
                    data: &data,
                    format,
                    bytes: 4,
                }],
                samplers: &[],
                groups: [1, 1, 1],
            },
        )
        .unwrap_or_else(|e| panic!("dispatch failed: {e}"));
    Some(out[0].clone())
}

#[test]
fn typed_buffers_of_32_bit_channels_keep_their_bits() {
    let shader = emitted();
    if let Ok(mut v) = validator::Validator::load(validator::Validator::default_path().as_deref()) {
        let mut copy = shader.dxil.clone();
        v.validate(&mut copy).expect("DXIL validation failed");
    }
    let host = Host::new(false).ok();
    let name = host
        .as_ref()
        .and_then(Host::adapter_name)
        .unwrap_or_default();
    drop(host);
    for (label, format) in [
        ("R32_FLOAT", DXGI_FORMAT_R32_FLOAT),
        ("R32_UINT", DXGI_FORMAT_R32_UINT),
        ("R32_SINT", DXGI_FORMAT_R32_SINT),
    ] {
        let Some(out) = on_the_card(&shader, format) else {
            return;
        };
        eprintln!("{name} {label}: loaded and stored {:08x?}", &out[8..16]);
        eprintln!("{name} {label}: stored 5 {:08x?}", &out[16..24]);
        eprintln!(
            "{name} {label}: counted by index {:?}, by offset {}",
            &out[24..32],
            out[32]
        );
        assert_eq!(out[8..16], BITS, "{label}: the bits read and written back");
        assert_eq!(out[16..24], [5; 8], "{label}: a small integer stored");
        assert_eq!(
            out[24..32],
            [101, 102, 103, 104, 105, 106, 107, 108],
            "{label}: counted by index"
        );
        assert_eq!(out[32], 8 * 16, "{label}: counted by offset");
    }
}
