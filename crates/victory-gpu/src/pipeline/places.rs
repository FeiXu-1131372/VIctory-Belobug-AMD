//! The driver's places for static samplers, kept the same in every run
//! (`VICTORY_SAMPLER_PRELUDE=1`, NVIDIA only).
//!
//! An NVIDIA driver keeps static samplers in a table of its own and puts
//! their places in that table into a compiled pipeline (readmet3xt-lab's
//! finding, 7fa0e95: `library::skipping_library`). A pipeline loaded from
//! the library keeps the places of the process that stored it. Our default
//! loaded them anyway, and drew the sun's shadow patches in blocks of 8x8
//! and the window scene's hair flat orange (runs 171 against 173c and 173d;
//! `docs/findings-nvidia.md`, `[statsamp-1129]`).
//!
//! Measured on an RTX 5070 Ti (driver 32.0.16.1656, 29 Nov 2026), with a
//! standalone test kept outside the repository. A compute pipeline samples
//! between two texels through a linear static sampler, is stored in a
//! library in one process, and is loaded in others:
//! - a root signature takes the places of its static samplers when it is
//!   made (root signatures alone shift them as much as pipelines);
//! - places go in the order samplers are first seen, and samplers the
//!   driver finds the same share one;
//! - a released root signature gives its places back;
//! - a load after other static samplers were made first read through
//!   another sampler, and a load after the same root signatures were made
//!   in the same order read right.
//!
//! So every root signature with static samplers a run makes is listed, by
//! its serialised bytes, in [`FILE`] beside the library, in the order they
//! were first made. Each process makes those first, in that order, before
//! any other root signature with static samplers, and keeps them until it
//! ends. Their places are then the same in every process that starts with
//! the same list.
//!
//! A pipeline whose root signature was not on the list when its process
//! started is made and not kept in the library: its places depend on what
//! else that process made first, and warm's workers make them side by side.
//! Its root signature goes onto the list, and the processes after keep it.
//! The library is used only with the list it was made with ([`EPOCH_FILE`]):
//! when the list is made anew, so is the library.
//!
//! The list holds whole root signatures, compared byte for byte, and not
//! samplers compared field by field. How the driver tells samplers apart is
//! its own: it merged samplers that differ only in a MaxLOD past the range
//! it keeps. Making the same root signatures in the same order gives the
//! same merges, whatever its rule. Do not "fix" this into comparing
//! samplers after clamping.
//!
//! The cost: the list's root signatures are made at the start, about
//! 24 µs each on this card (2,000 in 49 ms; 281 in 3 ms, 175a).
//!
//! The driver's own cache on disk seems to keep a pipeline under the places
//! it was made with too [inferred]:
//! - 174 placed samplers as play made them and made 2,835 pipelines in under
//!   a minute, from that cache;
//! - 175a placed them as the list does and made 999 in 80 s, then 175b 113
//!   in 100 s (each over 1 s; the slow record's median is 2 s);
//! - warm's second pass, whose workers placed them each their own way,
//!   still took 160 s.
//!
//! So the first runs with a new list compile every static-sampler pipeline
//! once, about 1,100 of them over a second each. Warm's workers place them
//! as the list does (`known::make`), so a warm with the switch does that
//! ahead of the runs. After it, the library holds them.

use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::{ID3D12Device, ID3D12RootSignature};

/// The list, in the pipeline cache's folder beside the library: [`MAGIC`],
/// the list's epoch (8 bytes, little-endian), then records of a 4-byte
/// little-endian length and a root signature's serialised bytes.
pub(super) const FILE: &str = "static-sampler-places.bin";
/// The epoch of the list the library beside it was saved with (8 bytes).
pub(super) const EPOCH_FILE: &str = "host-pipelines.places";
const MAGIC: &[u8; 8] = b"VSPLACE1";

/// Root signatures put on the list by this process.
static ADDED: AtomicU64 = AtomicU64::new(0);

/// This process's list: what it held when the process started, made first.
pub(super) struct Places {
    epoch: u64,
    path: PathBuf,
    known: HashSet<Vec<u8>>,
    /// Put on the list by this process (each once).
    added: Mutex<HashSet<Vec<u8>>>,
    /// The list's root signatures, kept for the whole process: a released
    /// one would give its places back.
    _roots: Vec<ID3D12RootSignature>,
}

static PLACES: OnceLock<Option<Places>> = OnceLock::new();

/// The list's folder where the library has none: warm's workers, which keep
/// no library but fill the driver's cache (`known::make`).
static LIST_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Warm's workers: the list is in `dir` (the pipeline cache's folder),
/// though no library is kept there by this process.
pub(super) fn use_list_folder(dir: PathBuf) {
    let _ = LIST_DIR.set(dir);
}

/// Whether the list is asked for: `VICTORY_SAMPLER_PRELUDE`, on unless `0`
/// (and only on an NVIDIA card, [`prelude`]). Measured (175c, 175d): one
/// storing run, then the picture as 173d's (no sun blocks, the hair right)
/// with 3,154 pipelines loaded from the library and 20 made, 18.2 fps. With
/// `=0`, `VICTORY_LIBRARY_STATIC_SAMPLERS` decides as before.
fn asked() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("VICTORY_SAMPLER_PRELUDE").map_or(true, |v| v.trim() != "0"))
}

/// The list, once [`prelude`] has made it.
pub(super) fn places() -> Option<&'static Places> {
    PLACES.get().and_then(Option::as_ref)
}

/// Makes the list's root signatures, in its order, the first time it is
/// called in the process; then the list. It must run before any other root
/// signature with static samplers is made: `host::root_signature` and the
/// library's opening call it first. `None` without the switch, on another
/// vendor's card, without a cache folder, or if the list can't be read or
/// one of its root signatures is refused (then the library decides as
/// without the switch).
pub(super) fn prelude(device: &ID3D12Device, dir: Option<&Path>) -> Option<&'static Places> {
    PLACES
        .get_or_init(|| {
            if !asked() || !nvidia(device) {
                return None;
            }
            let Some(dir) = dir.or(LIST_DIR.get().map(PathBuf::as_path)) else {
                tracing::info!("VICTORY_SAMPLER_PRELUDE: no pipeline cache folder, so no list of static samplers");
                return None;
            };
            let path = dir.join(FILE);
            let began = std::time::Instant::now();
            let (epoch, records) = match start(&path) {
                Ok(list) => list,
                Err(e) => {
                    tracing::warn!(error = %e, "static-sampler list not read: the library keeps static samplers as without VICTORY_SAMPLER_PRELUDE");
                    return None;
                }
            };
            let mut roots = Vec::with_capacity(records.len());
            for record in &records {
                // SAFETY: bytes a root signature was serialised to by this
                // fork (`host::root_signature`), read whole.
                match unsafe { device.CreateRootSignature::<ID3D12RootSignature>(0, record) } {
                    Ok(root) => roots.push(root),
                    Err(e) => {
                        tracing::warn!(error = %e, made = roots.len(), "a root signature on the static-sampler list was refused: the list is not used this run");
                        return None;
                    }
                }
            }
            tracing::info!(
                made = roots.len(),
                ms = began.elapsed().as_millis() as u64,
                epoch = %format!("{epoch:016x}"),
                "static samplers placed as in the runs before (VICTORY_SAMPLER_PRELUDE): the list's root signatures made first"
            );
            Some(Places { epoch, path, known: records.into_iter().collect(), added: Mutex::new(HashSet::new()), _roots: roots })
        })
        .as_ref()
}

impl Places {
    /// Whether a pipeline with the root signature `root` (serialised, with
    /// static samplers) may be loaded from and kept in the library: its root
    /// signature was on the list when this process started. If it was not,
    /// it goes onto the list (once a process) for the processes after.
    ///
    /// The order this process appends in need not be the order its threads
    /// made those root signatures in (pipeline workers append side by side,
    /// and other processes append between them). That's harmless only
    /// because a root signature new to this process never has its pipelines
    /// kept here, and every later process makes the list in file order,
    /// whatever that order is. So never keep pipelines of root signatures
    /// "appended in this run": their places in this process aren't those a
    /// later process gives them.
    pub(super) fn keeps(&self, root: &[u8]) -> bool {
        if self.known.contains(root) {
            return true;
        }
        let mut added = self.added.lock().unwrap_or_else(|e| e.into_inner());
        if added.insert(root.to_vec()) {
            ADDED.fetch_add(1, Ordering::Relaxed);
            match append(&self.path, self.epoch, root) {
                Ok(true) => {}
                Ok(false) => {
                    static SAID: std::sync::Once = std::sync::Once::new();
                    SAID.call_once(|| tracing::warn!("the static-sampler list was made anew by another process: this run adds nothing to it"));
                }
                Err(e) => {
                    tracing::warn!(error = %e, "a root signature not added to the static-sampler list")
                }
            }
        }
        false
    }

    /// Whether the library in `dir` was saved with this list.
    pub(super) fn made_with(&self, dir: &Path) -> bool {
        std::fs::read(dir.join(EPOCH_FILE)).is_ok_and(|b| b == self.epoch.to_le_bytes())
    }

    /// What a library saved now is marked with ([`EPOCH_FILE`]).
    pub(super) fn epoch_bytes(&self) -> [u8; 8] {
        self.epoch.to_le_bytes()
    }
}

/// Root signatures this process put on the list, for the library's line.
pub(super) fn added() -> u64 {
    ADDED.load(Ordering::Relaxed)
}

/// Whether `device` is on an NVIDIA card (vendor 0x10de).
fn nvidia(device: &ID3D12Device) -> bool {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter1, IDXGIFactory4,
    };
    // SAFETY: plain queries.
    unsafe {
        CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0))
            .and_then(|f| f.EnumAdapterByLuid::<IDXGIAdapter1>(device.GetAdapterLuid()))
            .and_then(|a| a.GetDesc1())
            .is_ok_and(|d| d.VendorId == 0x10de)
    }
}

/// The list at `path`, read under the file's lock: its epoch and its root
/// signatures in order. A file that isn't a list (missing, empty, damaged)
/// is started anew with a new epoch. A record a process left half written
/// is cut off.
fn start(path: &Path) -> std::io::Result<(u64, Vec<Vec<u8>>)> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    lock(&file)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let list = match parse(&bytes) {
        (Some(epoch), records, whole) => {
            if whole < bytes.len() {
                file.set_len(whole as u64)?;
            }
            (epoch, records)
        }
        (None, ..) => {
            let epoch = new_epoch();
            file.set_len(0)?;
            file.seek(SeekFrom::Start(0))?;
            file.write_all(MAGIC)?;
            file.write_all(&epoch.to_le_bytes())?;
            (epoch, Vec::new())
        }
    };
    unlock(&file);
    Ok(list)
}

/// The list in `bytes`: its epoch (`None`: not a list), its root signatures
/// in order (the first of each, should two processes have added the same
/// one), and how many of the bytes are whole records.
fn parse(bytes: &[u8]) -> (Option<u64>, Vec<Vec<u8>>, usize) {
    if bytes.len() < 16 || &bytes[..8] != MAGIC {
        return (None, Vec::new(), 0);
    }
    let epoch = u64::from_le_bytes(bytes[8..16].try_into().unwrap_or_default());
    let mut at = 16;
    let mut seen = HashSet::new();
    let mut records = Vec::new();
    while let Some(len) = bytes
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap_or_default()) as usize)
    {
        let Some(record) = bytes.get(at + 4..at + 4 + len).filter(|_| len > 0) else {
            break;
        };
        if seen.insert(record) {
            records.push(record.to_vec());
        }
        at += 4 + len;
    }
    (Some(epoch), records, at)
}

/// Adds `record` to the end of the list at `path` under the file's lock,
/// if the list is still the one of `epoch` (`false` if it was made anew).
fn append(path: &Path, epoch: u64, record: &[u8]) -> std::io::Result<bool> {
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?;
    lock(&file)?;
    let mut head = [0u8; 16];
    let same = file.read_exact(&mut head).is_ok()
        && &head[..8] == MAGIC
        && head[8..] == epoch.to_le_bytes();
    if same {
        let mut out = Vec::with_capacity(4 + record.len());
        out.extend_from_slice(&(record.len() as u32).to_le_bytes());
        out.extend_from_slice(record);
        file.seek(SeekFrom::End(0))?;
        file.write_all(&out)?;
    }
    unlock(&file);
    Ok(same)
}

/// Takes the whole file's lock, waiting for another process's (`File::lock`
/// is newer than the workspace's oldest Rust). An early return between this
/// and [`unlock`] leaves it to the handle's closing.
fn lock(file: &std::fs::File) -> std::io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{LOCKFILE_EXCLUSIVE_LOCK, LockFileEx};
    // SAFETY: an open file's handle; the OVERLAPPED is ours for the call.
    let done = unsafe {
        let mut at: windows_sys::Win32::System::IO::OVERLAPPED = std::mem::zeroed();
        LockFileEx(
            file.as_raw_handle(),
            LOCKFILE_EXCLUSIVE_LOCK,
            0,
            u32::MAX,
            u32::MAX,
            &mut at,
        )
    };
    if done == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Lets the whole file's lock go ([`lock`]).
fn unlock(file: &std::fs::File) {
    use std::os::windows::io::AsRawHandle;
    // SAFETY: as in `lock`.
    unsafe {
        let mut at: windows_sys::Win32::System::IO::OVERLAPPED = std::mem::zeroed();
        windows_sys::Win32::Storage::FileSystem::UnlockFileEx(
            file.as_raw_handle(),
            0,
            u32::MAX,
            u32::MAX,
            &mut at,
        );
    }
}

/// A new list's epoch: the time and the process, never 0.
fn new_epoch() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    (now ^ (u64::from(std::process::id()) << 32)) | 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("victory-places-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn places_at(path: &Path) -> Places {
        let (epoch, records) = start(path).unwrap();
        Places {
            epoch,
            path: path.to_owned(),
            known: records.into_iter().collect(),
            added: Mutex::new(HashSet::new()),
            _roots: Vec::new(),
        }
    }

    #[test]
    fn root_signatures_new_to_a_process_are_listed_for_the_next_and_not_kept() {
        let dir = folder("list");
        let path = dir.join(FILE);
        let first = places_at(&path);
        assert!(
            !first.keeps(b"root a"),
            "not on the list when the process started"
        );
        assert!(!first.keeps(b"root b"));
        assert!(!first.keeps(b"root a"), "still not, the second time");
        let next = places_at(&path);
        assert_eq!(next.epoch, first.epoch, "the same list");
        let (_, records, _) = parse(&std::fs::read(&path).unwrap());
        assert_eq!(
            records,
            vec![b"root a".to_vec(), b"root b".to_vec()],
            "each once, in the order first made"
        );
        assert!(next.keeps(b"root a") && next.keeps(b"root b"));
        assert!(!next.keeps(b"root c"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_list_starts_anew_and_a_half_record_is_cut_off() {
        let dir = folder("damage");
        let path = dir.join(FILE);
        std::fs::write(&path, b"not a list").unwrap();
        let (epoch, records) = start(&path).unwrap();
        assert!(records.is_empty() && epoch != 0);
        assert!(append(&path, epoch, b"root a").unwrap());
        let mut bytes = std::fs::read(&path).unwrap();
        let whole = bytes.len();
        bytes.extend_from_slice(&100u32.to_le_bytes());
        bytes.extend_from_slice(b"half");
        std::fs::write(&path, &bytes).unwrap();
        let (again, records) = start(&path).unwrap();
        assert_eq!((again, records), (epoch, vec![b"root a".to_vec()]));
        assert_eq!(
            std::fs::metadata(&path).unwrap().len() as usize,
            whole,
            "the half record cut off"
        );
        assert!(
            !append(&path, epoch ^ 2, b"root b").unwrap(),
            "a list made anew takes no record of the old one's"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_library_is_used_only_with_the_list_it_was_saved_with() {
        let dir = folder("epoch");
        let places = places_at(&dir.join(FILE));
        assert!(
            !places.made_with(&dir),
            "no mark: a library of a run without the list"
        );
        std::fs::write(dir.join(EPOCH_FILE), places.epoch_bytes()).unwrap();
        assert!(places.made_with(&dir));
        std::fs::write(dir.join(EPOCH_FILE), (places.epoch ^ 2).to_le_bytes()).unwrap();
        assert!(!places.made_with(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
