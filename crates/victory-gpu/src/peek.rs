//! Diagnostics: the first words of buffers that a compute program reads and writes through
//! the views of its tables, as the card has them just before and just after its dispatch,
//! logged once a second (counters a program keeps for another, a list's fill, the
//! arguments of an indirect dispatch, constants).
//!
//! `VICTORY_PEEK_UAV=<shader hash>:<register>[:<dwords>][,...]`, off by default and only
//! in builds with the `diagnostics` feature: for the dispatches (direct and indirect) of a
//! compute pipeline of that shader (16 hex digits, as the pipeline diagnostics print it), in
//! one frame a second, the `dwords` (16 if not given, at most 64) from the start of the
//! buffer view the program reads through a table at console register `register`: `u31` (or
//! `31`) an unordered access view, `t72` a shader resource view, `b5` a constant buffer.
//! Every dispatch of the program in that frame is peeked. An indirect dispatch also has its
//! argument record peeked, as the title wrote it (`arguments`) and as the host clamped it
//! for the card (`clamped arguments`). Each is logged once the list has run, in the order
//! the card ran them, as "peek: words of a view around a dispatch": in hex, with the frame
//! the dispatch was recorded in, its number among the peeked dispatches in the order they
//! were recorded (`seq`), and `before` or `after` it. A view not found is said once.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use victory_shader::ResourceType;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

/// The most dwords a peek reads.
pub(crate) const MOST: u32 = 64;
/// The dwords a peek reads when none are given.
const DEFAULT: u32 = 16;

/// A view asked for: the shader's hash, the view's kind and console register, the dwords.
#[derive(Debug, PartialEq)]
struct Asked {
    hash: String,
    kind: ResourceType,
    register: u32,
    dwords: u32,
}

/// `u31`, `t72`, `b5`.
pub(crate) fn view_name(kind: ResourceType, register: u32) -> String {
    let letter = match kind {
        ResourceType::Srv => 't',
        ResourceType::Cbv => 'b',
        _ => 'u',
    };
    format!("{letter}{register}")
}

/// `<hash>:<register>[:<dwords>]`, comma separated.
fn parse(text: &str) -> Vec<Asked> {
    text.split(',')
        .filter(|part| !part.trim().is_empty())
        .filter_map(|part| {
            let mut fields = part.trim().split(':');
            let hash = fields.next()?.trim().to_ascii_lowercase();
            let register = fields.next().map(str::trim).unwrap_or_default();
            let (kind, number) = match register.as_bytes().first() {
                Some(b'u' | b'U') => (ResourceType::Uav, &register[1..]),
                Some(b't' | b'T') => (ResourceType::Srv, &register[1..]),
                Some(b'b' | b'B') => (ResourceType::Cbv, &register[1..]),
                _ => (ResourceType::Uav, register),
            };
            let register = number.parse().ok();
            let dwords = fields
                .next()
                .map_or(Some(DEFAULT), |d| d.trim().parse().ok());
            let (Some(register), Some(dwords)) = (register, dwords) else {
                tracing::warn!(
                    part,
                    "VICTORY_PEEK_UAV expects <shader hash>:<register>[:<dwords>]"
                );
                return None;
            };
            if hash.len() != 16 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                tracing::warn!(part, "VICTORY_PEEK_UAV expects 16-digit shader hashes");
                return None;
            }
            Some(Asked {
                hash,
                kind,
                register,
                dwords: dwords.clamp(1, MOST),
            })
        })
        .collect()
}

fn asked() -> &'static [Asked] {
    static ASKED: OnceLock<Vec<Asked>> = OnceLock::new();
    // `VICTORY_PEEK_UAV` (diagnostics, off): see the module's comment.
    ASKED.get_or_init(|| {
        std::env::var("VICTORY_PEEK_UAV")
            .map(|v| parse(&v))
            .unwrap_or_default()
    })
}

/// The views (kind, register, dwords) to peek at around this dispatch, recorded in
/// `frame`, of a program of shader `hash`: those asked for, in one frame a second each
/// (every dispatch of that frame).
pub(crate) fn due(hash: &str, frame: u64) -> Vec<(ResourceType, u32, u32)> {
    let asked = asked();
    if asked.is_empty() {
        return Vec::new();
    }
    // By hash and view: when it was last peeked, and in which frame.
    type Last = HashMap<(String, String), (u64, u64)>;
    static LAST: Mutex<Option<Last>> = Mutex::new(None);
    let now = crate::host::now_ms();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let last = last.get_or_insert_with(HashMap::new);
    asked
        .iter()
        .filter(|a| a.hash == hash)
        .filter(|a| {
            let key = (a.hash.clone(), view_name(a.kind, a.register));
            match last.get_mut(&key) {
                Some((_, seen)) if *seen == frame => true,
                Some((at, seen)) if now >= at.saturating_add(1000) => {
                    (*at, *seen) = (now, frame);
                    true
                }
                Some(_) => false,
                None => {
                    last.insert(key, (now, frame));
                    true
                }
            }
        })
        .map(|a| (a.kind, a.register, a.dwords))
        .collect()
}

/// The number of the next peeked dispatch, in the order they are recorded.
pub(crate) fn next() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Relaxed)
}

/// What a peek copied: of which program and view, when.
#[derive(Clone, Debug)]
pub(crate) struct Peek {
    pub(crate) hash: String,
    /// `u31`, `b5`, `arguments`, `clamped arguments`.
    pub(crate) view: String,
    /// After the dispatch (else before it).
    pub(crate) after: bool,
    /// The frame the dispatch was recorded in.
    pub(crate) frame: u64,
    /// The dispatch's number among the peeked ones ([`next`]).
    pub(crate) seq: u64,
    /// An indirect dispatch.
    pub(crate) indirect: bool,
    /// The view's title address (0: none).
    pub(crate) address: u64,
    pub(crate) dwords: u32,
}

/// A read-back buffer of at least `bytes`, in the copy-destination state.
pub(crate) fn readback(device: &ID3D12Device, bytes: u64) -> Option<ID3D12Resource> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: bytes.next_multiple_of(256),
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_READBACK,
        ..Default::default()
    };
    let mut buffer: Option<ID3D12Resource> = None;
    // SAFETY: plain creation.
    unsafe {
        device
            .CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_NONE,
                &desc,
                D3D12_RESOURCE_STATE_COPY_DEST,
                None,
                &mut buffer,
            )
            .ok()?;
    }
    buffer
}

/// After the list that copied `peek` into `buffer` ran: the words, logged.
pub(crate) fn landed(buffer: &ID3D12Resource, peek: &Peek) {
    let mut data = std::ptr::null_mut();
    // SAFETY: a read-back buffer of ours of at least `peek.dwords` dwords, written by the
    // list that has run.
    let words = unsafe {
        if buffer.Map(0, None, Some(&mut data)).is_err() || data.is_null() {
            return;
        }
        let words = std::slice::from_raw_parts(data.cast::<u32>(), peek.dwords as usize).to_vec();
        buffer.Unmap(0, None);
        words
    };
    let mut text = String::with_capacity(words.len() * 9);
    for (i, w) in words.iter().enumerate() {
        let _ = write!(text, "{}{w:08x}", if i == 0 { "" } else { " " });
    }
    tracing::info!(
        frame = peek.frame,
        seq = peek.seq,
        shader = %peek.hash,
        indirect = peek.indirect,
        view = %peek.view,
        when = if peek.after { "after" } else { "before" },
        address = format_args!("{:#x}", peek.address),
        words = %text,
        "peek: words of a view around a dispatch"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_asked_for_are_read_from_the_switch() {
        let asked = parse(
            "0123456789ABCDEF:31, 0123456789abcdef:u50:8,bad:1,0123456789abcdef:x,\
             0123456789abcdef:b5:999,0123456789abcdef:t72:4",
        );
        let at = |kind, register, dwords| Asked {
            hash: "0123456789abcdef".into(),
            kind,
            register,
            dwords,
        };
        assert_eq!(
            asked,
            [
                at(ResourceType::Uav, 31, DEFAULT),
                at(ResourceType::Uav, 50, 8),
                at(ResourceType::Cbv, 5, MOST),
                at(ResourceType::Srv, 72, 4),
            ]
        );
        assert_eq!(view_name(ResourceType::Cbv, 5), "b5");
    }
}
