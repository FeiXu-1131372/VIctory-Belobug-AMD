//! Host work that a host library records into a title's command list in
//! place of a console one (the host's FidelityFX upscaler, say): the host
//! device, a title texture's host copy in the state the library is told,
//! and the host list itself.

use windows::Win32::Graphics::Direct3D12::{
    ID3D12Device, ID3D12GraphicsCommandList, ID3D12Resource,
};

use crate::object::This;

/// The host D3D12 device, created on first use; `None` without a host GPU.
pub fn host_device() -> Option<ID3D12Device> {
    crate::host::host().map(|h| h.device.clone())
}

/// The active host list for one synchronous external recording call.
pub struct Recording<'a>(&'a crate::host::HostList);

impl Recording<'_> {
    /// Move a title texture to the state the provider will see. The list
    /// holds the backing resource through submission.
    pub fn texture(&self, resource: This, state: u32) -> Option<(ID3D12Resource, u32)> {
        let texture = crate::resource::host_resource(resource)?.clone();
        crate::list::ensure_state(self.0, resource, state);
        let state = crate::host::legal_state(&texture, state);
        Some((texture, state))
    }

    /// Prepare aliases, mip uploads and depth twins like a compute SRV.
    pub fn prepare_input(&self, resource: This) -> Option<()> {
        let texture = crate::resource::host_resource(resource)?;
        let aliased = crate::resource::alias_of(resource)
            .is_some_and(|source| crate::texture::alias(self.0, resource, source));
        if !aliased && crate::texture::title_written(texture) {
            crate::texture::upload_from(self.0, resource, 0);
        }
        self.0.twin_use(resource, false, false);
        Some(())
    }

    /// Access flushes any pending host barriers before the provider runs.
    pub fn commands(&self) -> &ID3D12GraphicsCommandList {
        &self.0.list
    }

    /// The host list recorded into (`crate::streamline` notes its upscaling
    /// on it for the present after the list's submission).
    pub(crate) fn host(&self) -> &crate::host::HostList {
        self.0
    }
}

/// The producer recorded its output on the host's command list.
pub fn output_written(resource: This) {
    crate::texture::host_written(resource);
    // Run 177 (DLSS darker than the title's FidelityFX): whether the output
    // is a view the title placed over another texture the host writes, in
    // which case what the title reads through that one never gets DLSS's
    // picture.
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| {
        tracing::info!(
            resource = ?resource,
            memory = ?crate::resource::texture_memory(resource).map(|(at, _)| at),
            placed = crate::resource::is_placed(resource),
            alias_of = ?crate::resource::alias_of(resource),
            "the host's upscaling wrote the title's output: its place, and whether it is a view of another texture"
        );
    });
}

std::thread_local! {
    /// Inside [`upscaler_calls`] on this thread.
    static IN_UPSCALER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The title memory of buffers the title's upscaler made in its own calls
/// ([`upscaler_calls`]): start and length.
static UPSCALER_OWN: std::sync::Mutex<Vec<(u64, u64)>> = std::sync::Mutex::new(Vec::new());

/// Runs `f`, a call into the title's own upscaler (its FidelityFX DLL's
/// context creation or upscaling): the buffers made meanwhile on this
/// thread are its own ([`upscaler_own`]). Resources are made on the
/// calling thread, as the title's calls are.
pub fn upscaler_calls<R>(f: impl FnOnce() -> R) -> R {
    let was = IN_UPSCALER.with(|c| c.replace(true));
    let out = f();
    IN_UPSCALER.with(|c| c.set(was));
    out
}

/// A buffer of `len` bytes at title address `start` was made
/// (`crate::resource`): noted if the upscaler made it.
pub(crate) fn buffer_made(start: u64, len: u64) {
    if len == 0 || !IN_UPSCALER.with(std::cell::Cell::get) {
        return;
    }
    let mut own = UPSCALER_OWN.lock().unwrap_or_else(|e| e.into_inner());
    if !own.contains(&(start, len)) {
        own.push((start, len));
        tracing::info!(
            start = format_args!("{start:#x}"),
            len,
            "a buffer the title's upscaler made in its own calls: from 1 MiB up, what its shaders write there stays on the card (VICTORY_DLSS_FSR_TOO)"
        );
    }
}

/// The buffer at `start` was released: its memory may be another's now.
pub(crate) fn buffer_gone(start: u64) {
    let mut own = UPSCALER_OWN.lock().unwrap_or_else(|e| e.into_inner());
    if !own.is_empty() {
        own.retain(|&(s, _)| s != start);
    }
}

/// Whether the `len` bytes at `start` lie in a buffer the title's upscaler
/// made (`crate::shadow` asks only for copies of 1 MiB and more,
/// `VICTORY_WC_NO_BACK_MIN_KB`), while its writes are to stay on the card
/// (`crate::streamline::fsr_own_on_card`). Run 179d (DLSS with the title's
/// FidelityFX too, `VICTORY_DLSS_FSR_TOO`): one such buffer, 21,045,760
/// bytes, was landed in title memory every frame (21.5 MB a frame copied
/// back; the guards lock waited 34.9 ms a frame against 8-10, the relay's
/// landing 29.1 ms against 15-19) at 12-13 fps. No CPU code of the title
/// reads it (`[readtrap-1129]`, runs 131 and 135), and with it left on the
/// card by its size (`VICTORY_NO_BACK_LEN`, 134-136, 155) the shots matched
/// and the frame was 2.4-3.1 ms shorter.
pub(crate) fn upscaler_own(start: u64, len: u64) -> bool {
    let own = UPSCALER_OWN.lock().unwrap_or_else(|e| e.into_inner());
    !own.is_empty()
        && crate::streamline::fsr_own_on_card()
        && own.iter().any(|&(s, l)| start >= s && start + len <= s + l)
}

/// Settle submitted title work before releasing a provider's private GPU resources.
pub fn finish_submitted() {
    crate::queue::before_sync();
    crate::host::settle_for_fence();
}

/// Runs `f` with the host list behind the title list `list` (open for
/// recording); `None` without one. What `f` binds (descriptor heaps, root
/// signatures, pipeline) is replaced before the list's next draw or
/// dispatch.
pub fn record<R>(list: This, f: impl FnOnce(&Recording<'_>) -> R) -> Option<R> {
    let list = crate::list::thin::for_external(list)?;
    let mut out = None;
    crate::list::with_state(list, |host, state| {
        out = Some(f(&Recording(host)));
        state.external_compute();
    });
    out
}
