//! Sending beside (`VICTORY_SEND_BESIDE=1`; off by default until measured).
//! A submission sent ahead ([`super::late`], with [`super::relay`]) is
//! prepared on the submitting thread as before. It goes to the queue from a
//! thread of its own (`victory-send`), one at a time, while the submitting
//! thread prepares the next one.
//!
//! What moves here, of `Host::submit` (times per frame in the timeline
//! tl-1128b, 57.0 ms a frame, the room, NVIDIA's defaults; the submitting
//! thread ran 44.1 ms of each):
//! - the recording of the list that brings copies in the card's memory up to
//!   date (`Host::card_before`; "the list", 2.96 ms), and its sending;
//! - the recording of the compare that follows the submission's lists;
//! - the sending of the lists and the signal behind them ("sending", 1.89 ms).
//!
//! What stays there: all that reads or writes title memory or a copy's CPU
//! side (the sends are taken out of the CPU sides there, `send::take`), the
//! numbering, the asking, the declarations, the heaps' records and the slots
//! that waited for a texture, the fence value (reserved there), and the
//! flight's place in the line (put there before the hand-off).
//!
//! What keeps it right (the letters are those of the design note):
//! - **Q**, the queue's order. One thread sends, in the order handed, and it
//!   is handed one submission at a time (depth 1). Whoever else puts work on
//!   the drawing queue first waits until it is done ([`drain`]): a submission
//!   that is waited for ([`before_inline`]), a present, a change of tile
//!   mappings.
//! - **O**, the relay's fetches. `QUEUE_ORDER` says how many sends of title
//!   bytes are on the queue, as before. The submitting thread numbers them
//!   apart ([`number`]), and this thread raises it once a send is there
//!   ([`UpList::send`]). A fetch on the drawing queue runs behind the flights
//!   this thread has sent ([`queued`]), not behind every flight in the line:
//!   one there may still wait here.
//! - **F**, the flight's plan. It is whole before the hand-off: its lists
//!   are taken from the pools there and are only recorded here, and the
//!   relay looks at the plan once the card has run them, after this thread
//!   signalled.
//! - **W**: this thread waits for nothing of the submitting thread's (not
//!   the submission lock, not the line, not `CARD_WORK`). It takes
//!   `QUEUE_ORDER` only around a send, as the relay does around a fetch.

use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Condvar};
use std::time::{Duration, Instant};

use super::*;
use crate::shadow::{CardSpan, Shadow};

/// Whether submissions sent ahead go to the queue from the thread beside
/// (`VICTORY_SEND_BESIDE=1`; off by default until measured). Only with the
/// relay ([`super::relay`]: flights land by their fence, on a thread of
/// their own), with the sends' own memory (`VICTORY_SEND_OWN`, on by
/// default: what goes up is taken out of the CPU sides before the
/// hand-off), and without `VICTORY_UPCOPY_CHECK`. `VICTORY_UP_QUEUE` then
/// serves only submissions that are waited for.
pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var_os("VICTORY_SEND_BESIDE").is_some_and(|v| v == "1");
        let on = asked && super::relay() && send::own() && !upcheck::on();
        if asked && !on {
            tracing::warn!(
                "VICTORY_SEND_BESIDE=1 is not used: it needs the relay (VICTORY_RELAY), VICTORY_SEND_OWN and no \
                 VICTORY_UPCOPY_CHECK"
            );
        }
        on
    })
}

/// One thing at a time from the submitting thread to the thread beside:
/// what is handed and not taken yet, how many were handed, how many done.
pub(super) struct Pipe<P> {
    state: Mutex<(Option<P>, u64, u64)>,
    moved: Condvar,
}

impl<P> Pipe<P> {
    pub(super) const fn new() -> Self {
        Self {
            state: Mutex::new((None, 0, 0)),
            moved: Condvar::new(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, (Option<P>, u64, u64)> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Hands `p` once everything handed before is done (depth 1); the time
    /// that took.
    pub(super) fn hand(&self, p: P) -> Duration {
        let began = Instant::now();
        let mut s = self.lock();
        while s.1 != s.2 {
            s = self.moved.wait(s).unwrap_or_else(|e| e.into_inner());
        }
        let waited = began.elapsed();
        s.0 = Some(p);
        s.1 += 1;
        drop(s);
        self.moved.notify_all();
        waited
    }

    /// The thing handed, once there is one (the thread beside).
    pub(super) fn next(&self) -> P {
        let mut s = self.lock();
        loop {
            if let Some(p) = s.0.take() {
                return p;
            }
            s = self.moved.wait(s).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// The thread beside is done with what it took.
    pub(super) fn done(&self) {
        self.lock().2 += 1;
        self.moved.notify_all();
    }

    /// Whether something handed is not done yet.
    pub(super) fn busy(&self) -> bool {
        let s = self.lock();
        s.1 != s.2
    }

    /// Waits until everything handed before the call is done; the time that
    /// took, `None` if nothing was left to do.
    pub(super) fn drain(&self) -> Option<Duration> {
        let began = Instant::now();
        let mut s = self.lock();
        let handed = s.1;
        if s.2 >= handed {
            return None;
        }
        while s.2 < handed {
            s = self.moved.wait(s).unwrap_or_else(|e| e.into_inner());
        }
        Some(began.elapsed())
    }
}

static PIPE: Pipe<Packet> = Pipe::new();

/// The last number given to a send of title bytes to copies in the card's
/// memory (`CardPlan::sent_as`). `QUEUE_ORDER` lags it while this thread
/// has not sent that one yet.
static NUMBERED: AtomicU64 = AtomicU64::new(0);

/// The number of the next send of title bytes (the submitting thread, under
/// the submission lock), in place of `Host::card_before`'s raising of
/// `QUEUE_ORDER`, which now says what is on the queue.
pub(super) fn number() -> u64 {
    number_in(&QUEUE_ORDER, &NUMBERED)
}

/// After every send numbered and every one on the queue: those that a
/// submission that is waited for numbered itself are on it.
fn number_in(order: &Mutex<u64>, numbered: &AtomicU64) -> u64 {
    let on_queue = *order.lock().unwrap_or_else(|e| e.into_inner());
    let n = numbered.load(Ordering::Relaxed).max(on_queue) + 1;
    numbered.store(n, Ordering::Relaxed);
    n
}

/// The send numbered `ticket` is on the queue, or had nothing to send; so
/// are those before it, as they are handed in order. Called with
/// `QUEUE_ORDER` held since the send went to the queue.
fn queued_in(order: &mut u64, ticket: u64) {
    *order = (*order).max(ticket);
}

/// The fence value of the last flight whose lists this thread gave to the
/// queue: a fetch on the drawing queue runs behind those flights
/// (`Host::relay_card_back`'s `ahead`). Without this thread, a flight went
/// into the line once its lists were on the queue, and the line's target
/// said the same.
static QUEUED: AtomicU64 = AtomicU64::new(0);

/// [`QUEUED`], read before the fetch goes to the queue.
pub(super) fn queued() -> u64 {
    QUEUED.load(Ordering::Acquire)
}

/// Since the last frame-rate line ([`frame_line`]): submissions sent; the
/// thread's time with them, the part recording our lists and sending the
/// list for copies in the card's memory, and the part sending the lists;
/// the submitting thread's waits for it, at hand-offs and in drains; from
/// the hand-offs to the lists on the queue; and the drains that waited, by
/// why ([`drain`]'s `why`).
static STATS: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];
const SENT: usize = 0;
const BUSY_US: usize = 1;
const RECORD_US: usize = 2;
const SEND_US: usize = 3;
const HAND_US: usize = 4;
const DRAIN_US: usize = 5;
const LATE_US: usize = 6;
/// A present: the copy into the back buffer is on the queue before the
/// swap chain presents it.
pub(super) const AT_PRESENT: usize = 7;
/// A change of tile mappings (`crate::tiles`), which goes to the queue.
pub(super) const AT_TILES: usize = 8;
/// A submission that is waited for ([`before_inline`]).
pub(super) const AT_INLINE: usize = 9;
/// Sends with no memory of their own ([`UpList::reads_cpu_sides`]).
pub(super) const AT_CPU_SIDES: usize = 10;

/// The frame-rate line's words for it.
pub(super) fn frame_line(frames: f64) {
    if !on() {
        return;
    }
    let s: Vec<f64> = STATS.iter().map(|s| s.swap(0, Ordering::Relaxed) as f64 / frames).collect();
    let waited = s[HAND_US] + s[DRAIN_US];
    tracing::info!(
        "sending beside per frame (VICTORY_SEND_BESIDE=1): {:.1} submissions sent by the thread beside, {:.2} ms of its \
         time (recording our lists and the list for copies in the card's memory sent {:.2}, the lists sent and signalled \
         {:.2}); the submitting thread waited for it {:.2} ms at hand-offs and {:.2} ms in drains (before {:.1} presents, \
         {:.1} tile mappings, {:.1} submissions waited for, {:.1} sends from CPU sides): {:.2} ms gained beside the \
         submitting thread (its time less those waits); the lists reached the queue {:.2} ms after their hand-off, on \
         average",
        s[SENT],
        s[BUSY_US] / 1000.0,
        s[RECORD_US] / 1000.0,
        s[SEND_US] / 1000.0,
        s[HAND_US] / 1000.0,
        s[DRAIN_US] / 1000.0,
        s[AT_PRESENT],
        s[AT_TILES],
        s[AT_INLINE],
        s[AT_CPU_SIDES],
        (s[BUSY_US] - waited) / 1000.0,
        if s[SENT] > 0.0 { s[LATE_US] / s[SENT] / 1000.0 } else { 0.0 },
    );
}

/// Waits until the thread beside has sent everything handed to it, for a
/// caller that is about to put work on the drawing queue itself (`why`: one
/// of the `AT_` places). Counted only if it waited.
pub(super) fn drain(why: usize) {
    if !PIPE.busy() {
        return;
    }
    let _waiting = crate::timeline::span("waiting for the thread beside to send");
    if let Some(waited) = PIPE.drain() {
        STATS[why].fetch_add(1, Ordering::Relaxed);
        STATS[DRAIN_US].fetch_add(waited.as_micros() as u64, Ordering::Relaxed);
    }
}

/// Before a submission that is waited for (`Host::submit` not sent ahead),
/// the caller holding the submission lock: what the thread beside holds goes
/// to the queue first, and then every send numbered is on it (none is
/// numbered meanwhile, and every one numbered was handed with its flight).
pub(super) fn before_inline() {
    drain(AT_INLINE);
    let numbered = NUMBERED.load(Ordering::Relaxed);
    queued_in(&mut QUEUE_ORDER.lock().unwrap_or_else(|e| e.into_inner()), numbered);
}

/// A copy's card sides as the submitting thread saw them when the sends
/// were taken: its CPU side, and its hashes from before if made by then.
/// (A copy given hashes by a later submission is hashed whole by that one,
/// not here.)
struct Sides {
    staging: ID3D12Resource,
    before: Option<ID3D12Resource>,
}

/// The list that brings copies in the card's memory up to date, as
/// `Host::card_before` records it (without `upq`, which serves only
/// submissions that are waited for, and `upcheck`, which is off with this), to be recorded and sent by the thread beside.
pub(super) struct UpList {
    list: Prelude,
    dirty: Vec<(Arc<Shadow>, Vec<(usize, usize)>)>,
    sides: Vec<Option<Sides>>,
    /// The sends taken for `dirty` ([`send::Own::lend`]).
    own: Option<send::Own>,
    /// Copies whose hashes were made for this submission: hashed whole.
    whole: Vec<Arc<Shadow>>,
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    differs: ID3D12Resource,
}

impl UpList {
    /// On the submitting thread: `list` is the plan's; the ranges of `dirty`
    /// move here (its copies stay, for the plan).
    pub(super) fn new(
        list: &Prelude,
        dirty: &mut [(Arc<Shadow>, Vec<(usize, usize)>)],
        own: Option<send::Own>,
        whole: &[Arc<Shadow>],
        work: &CardWork,
    ) -> UpList {
        let sides = dirty
            .iter()
            .map(|(shadow, _)| shadow.card_sides().map(|(staging, before, _)| Sides { staging: staging.clone(), before }))
            .collect();
        let dirty = dirty.iter_mut().map(|(shadow, ranges)| (shadow.clone(), std::mem::take(ranges))).collect();
        UpList {
            list: list.clone(),
            dirty,
            sides,
            own,
            whole: whole.to_vec(),
            root: work.root.clone(),
            pso: work.pso.clone(),
            differs: work.differs.0.clone(),
        }
    }

    /// Whether the card would copy from the CPU sides when it runs the list
    /// (no memory of their own was had for the sends): later submissions
    /// write those, so the submitting thread sends it at once instead
    /// ([`AT_CPU_SIDES`]).
    pub(super) fn reads_cpu_sides(&self) -> bool {
        self.own.is_none() && self.dirty.iter().any(|(_, ranges)| !ranges.is_empty())
    }

    /// Records the list and sends it behind what went to the queue before;
    /// then the sends up to `ticket` are on the queue (`QUEUE_ORDER`).
    pub(super) fn send(self, host: &Host, ticket: u64) {
        let recording = crate::timeline::span("sending beside: the list for copies in the card's memory");
        let (allocator, list) = &self.list;
        // SAFETY: as in `Host::card_before`: the list's last run finished
        // (its plan came back once its submission had run); live buffers
        // (their copies are held here and by the plan), the ranges in them.
        let recorded = unsafe {
            (|| -> windows::core::Result<ID3D12CommandList> {
                allocator.Reset()?;
                list.Reset(allocator, None)?;
                // Every copy first, then one barrier call, then every pass.
                let mut sent = Vec::new();
                let mut transitioned = Vec::new();
                if let Some(own) = &self.own {
                    own.record(host, list, &self.dirty, |_| false, None);
                }
                for ((shadow, ranges), sides) in self.dirty.iter().zip(&self.sides) {
                    let Some(sides) = sides else {
                        continue;
                    };
                    if self.own.is_none() {
                        for &(a, b) in ranges {
                            list.CopyBufferRegion(&shadow.buffer, a as u64, &sides.staging, a as u64, (b - a) as u64);
                        }
                    }
                    let bytes: u64 = ranges.iter().map(|&(a, b)| (b - a) as u64).sum();
                    crate::shadow::CARD_STATS[0].fetch_add(bytes, Ordering::Relaxed);
                    crate::shadow::CARD_STATS[1].fetch_add(ranges.len() as u64, Ordering::Relaxed);
                    #[cfg(feature = "diagnostics")]
                    traffic::moved(traffic::UP, shadow.span(), ranges.iter().copied());
                    crate::rhi_port::moved(crate::rhi_port::UP, shadow.span(), ranges.iter().copied());
                    if self.own.is_none() && sides.before.is_some() && !ranges.is_empty() {
                        let raw = shadow.buffer.as_raw();
                        if !transitioned.contains(&raw) {
                            transitioned.push(raw);
                            sent.push(transition(
                                &shadow.buffer,
                                D3D12_RESOURCE_STATE_COPY_DEST,
                                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
                            ));
                        }
                    }
                }
                if !sent.is_empty() {
                    list.ResourceBarrier(&sent);
                }
                list.SetComputeRootSignature(&self.root);
                list.SetPipelineState(&self.pso);
                list.SetComputeRootUnorderedAccessView(3, self.differs.GetGPUVirtualAddress());
                for ((shadow, ranges), sides) in self.dirty.iter().zip(&self.sides) {
                    let Some(Sides { before: Some(before), .. }) = sides else {
                        continue;
                    };
                    let size = shadow.card_hash_size();
                    list.SetComputeRootShaderResourceView(1, shadow.buffer.GetGPUVirtualAddress());
                    list.SetComputeRootUnorderedAccessView(2, before.GetGPUVirtualAddress());
                    let joins = rehash_runs() || self.own.is_some();
                    let runs: Vec<CardSpan> = if self.whole.iter().any(|s| Arc::ptr_eq(s, shadow)) {
                        vec![shadow.card_run(0, usize::MAX)]
                    } else {
                        let mut runs: Vec<CardSpan> = Vec::new();
                        for run in ranges.iter().map(|&(a, b)| shadow.card_run(a, b)) {
                            match runs.last_mut() {
                                Some(last) if joins && (last.first, last.pieces) == (run.first, run.pieces) => {
                                    last.to = last.to.max(run.to)
                                }
                                _ => runs.push(run),
                            }
                        }
                        runs
                    };
                    let runs = if joins { crate::shadow::joined_piece_runs(runs) } else { runs };
                    CARD_PASSES[0].fetch_add(runs.len() as u64, Ordering::Relaxed);
                    CARD_PASSES[1].fetch_add(runs.iter().map(|r| u64::from(r.pieces)).sum::<u64>(), Ordering::Relaxed);
                    for run in runs {
                        card_pass(list, &run, size as u32, 0, 0);
                    }
                }
                list.Close()?;
                list.cast()
            })()
        };
        recording.end();
        let list = match recorded {
            Ok(list) => list,
            Err(e) => fail(format_args!(
                "host copies in the card's memory could not be brought up to date ({e}, VICTORY_SEND_BESIDE=1)"
            )),
        };
        // Behind every send numbered before it; a fetch that counts it is
        // behind it (invariant O).
        let mut order = QUEUE_ORDER.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: a closed list of ours, on the host's queue.
        unsafe { host.queue.ExecuteCommandLists(&[Some(list)]) };
        queued_in(&mut order, ticket);
    }
}

/// The compare after a submission's lists (`Host::card_before`), recorded
/// by the thread beside.
pub(super) struct CompareList {
    list: Prelude,
    /// For each range compared: its copy, the copy's hashes from before, its
    /// pieces, where its results go, and how (`card_pass`'s mode).
    ranges: Vec<(Arc<Shadow>, ID3D12Resource, CardSpan, u32, u32)>,
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    differs: ID3D12Resource,
}

impl CompareList {
    /// On the submitting thread: `list` is the plan's (`CardPlan::check` is
    /// it, recorded here before it goes to the queue).
    pub(super) fn new(list: &Prelude, ranges: &[CardRange], flown: bool, work: &CardWork) -> CompareList {
        let ranges = ranges
            .iter()
            .filter(|r| r.compared)
            .filter_map(|r| {
                let (_, before, _) = r.shadow.card_sides()?;
                Some((r.shadow.clone(), before?, r.span, r.at, if flown && !r.picked { 2 } else { 1 }))
            })
            .collect();
        CompareList {
            list: list.clone(),
            ranges,
            root: work.root.clone(),
            pso: work.pso.clone(),
            differs: work.differs.0.clone(),
        }
    }

    fn record(&self) {
        let (allocator, list) = &self.list;
        // SAFETY: as in `Host::card_before`: the list's last run finished
        // (its plan came back once its submission had run); live buffers;
        // the compare's own root signature.
        let recorded = unsafe {
            (|| -> windows::core::Result<()> {
                allocator.Reset()?;
                list.Reset(allocator, None)?;
                // What the submission's shaders wrote, first.
                list.ResourceBarrier(&[D3D12_RESOURCE_BARRIER {
                    Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
                    Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
                    Anonymous: D3D12_RESOURCE_BARRIER_0 {
                        UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                            pResource: std::mem::ManuallyDrop::new(None),
                        }),
                    },
                }]);
                list.SetComputeRootSignature(&self.root);
                list.SetPipelineState(&self.pso);
                list.SetComputeRootUnorderedAccessView(3, self.differs.GetGPUVirtualAddress());
                for (shadow, before, span, at, mode) in &self.ranges {
                    list.SetComputeRootShaderResourceView(1, shadow.buffer.GetGPUVirtualAddress());
                    list.SetComputeRootUnorderedAccessView(2, before.GetGPUVirtualAddress());
                    card_pass(list, span, shadow.card_hash_size() as u32, *at, *mode);
                    CARD_PASSES[2].fetch_add(1, Ordering::Relaxed);
                }
                list.Close()
            })()
        };
        if let Err(e) = recorded {
            fail(format_args!(
                "the compare of host copies in the card's memory could not be recorded ({e}, VICTORY_SEND_BESIDE=1)"
            ));
        }
    }
}

/// What the thread beside records for a submission's plan
/// (`CardPlan::beside`).
pub(super) struct Record {
    up: Option<UpList>,
    compare: Option<CompareList>,
    /// The number of its send of title bytes (`CardPlan::sent_as`).
    ticket: u64,
}

impl Record {
    pub(super) fn new(up: Option<UpList>, compare: Option<CompareList>, ticket: u64) -> Record {
        Record { up, compare, ticket }
    }
}

/// A plan, and what the thread beside records for it, taken off it.
pub(super) fn record_of(card: Option<CardPlan>) -> (Option<CardPlan>, Option<Record>) {
    match card {
        Some(mut plan) => {
            let record = plan.beside.take();
            (Some(plan), record)
        }
        None => (None, None),
    }
}

/// A submission for the thread beside to send.
pub(super) struct Packet {
    lists: Vec<Option<ID3D12CommandList>>,
    /// Where another call of the queue's begins ([`super::joins`]).
    cuts: Vec<usize>,
    /// The value signalled behind them, reserved by the submitting thread.
    fence: u64,
    record: Option<Record>,
    #[cfg(feature = "diagnostics")]
    stamp: Option<usize>,
    /// When it was handed.
    handed: Instant,
}

// SAFETY: D3D12 objects (free-threaded) and copies held by `Arc`; one owner
// at a time, the submitting thread and then the thread beside.
unsafe impl Send for Packet {}

impl Packet {
    pub(super) fn new(lists: Vec<Option<ID3D12CommandList>>, cuts: Vec<usize>, fence: u64, record: Option<Record>) -> Packet {
        Packet {
            lists,
            cuts,
            fence,
            record,
            #[cfg(feature = "diagnostics")]
            stamp: None,
            handed: Instant::now(),
        }
    }

    /// The timeline's stamps of the submission (`stamps::take`).
    #[cfg(feature = "diagnostics")]
    pub(super) fn stamp(&mut self, stamp: Option<usize>) {
        self.stamp = stamp;
    }
}

/// Hands a submission to the thread beside (started at the first), once
/// that is done with the one before: the submitting thread, under the
/// submission lock, the submission's flight in the line already (a sweep
/// then finds it in the air).
pub(super) fn hand(mut packet: Packet) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        if let Err(e) = std::thread::Builder::new().name("victory-send".into()).spawn(sender) {
            fail(format_args!("no thread to send submissions beside the submitting thread (VICTORY_SEND_BESIDE=1): {e}"));
        }
        tracing::info!(
            "submissions sent ahead go to the queue from a thread of their own, beside the submitting thread \
             (VICTORY_SEND_BESIDE=1); VICTORY_UP_QUEUE serves only those that are waited for"
        );
    });
    let _waiting = PIPE.busy().then(|| crate::timeline::span("waiting for the thread beside: a hand-off"));
    packet.handed = Instant::now();
    let waited = PIPE.hand(packet);
    STATS[HAND_US].fetch_add(waited.as_micros() as u64, Ordering::Relaxed);
}

/// The thread beside: sends what it is handed, in order.
fn sender() {
    // `VICTORY_SEND_BESIDE_FAST=0`: this thread does not ask for the fast
    // cores, for a measurement of whether its being there slows the threads
    // a frame waits for (runs 75-78: the submitting thread's other work grew
    // by about what this took off it). Off by default: it asks, as before.
    if std::env::var_os("VICTORY_SEND_BESIDE_FAST").is_none_or(|v| v != "0") {
        crate::cores::keep_on_fast_cores("victory-send");
    }
    let Some(host) = host() else {
        fail(format_args!("no host device for the thread that sends beside (VICTORY_SEND_BESIDE=1)"));
    };
    loop {
        let packet = PIPE.next();
        send_one(host, packet);
        PIPE.done();
    }
}

/// One submission: our lists recorded (the one for copies in the card's
/// memory sent first, in the queue's order), then its lists sent in their
/// calls and the reserved value signalled behind them, as `Host::submit`
/// sends them without this.
fn send_one(host: &Host, p: Packet) {
    let began = Instant::now();
    let mut stage = crate::timeline::span("sending beside: our lists");
    if let Some(record) = p.record {
        match record.up {
            Some(up) => up.send(host, record.ticket),
            None => queued_in(&mut QUEUE_ORDER.lock().unwrap_or_else(|e| e.into_inner()), record.ticket),
        }
        if let Some(compare) = &record.compare {
            compare.record();
        }
    }
    STATS[RECORD_US].fetch_add(began.elapsed().as_micros() as u64, Ordering::Relaxed);
    stage.next("sending beside: the lists");
    #[cfg(feature = "diagnostics")]
    let sending = crate::timeline::ticks();
    let sent = Instant::now();
    // SAFETY: closed lists (the title's, closed when it submitted them; ours,
    // recorded above); the host's fence, with the value the submitting thread
    // reserved for these lists.
    let signalled = unsafe {
        let mut from = 0;
        for to in p.cuts.into_iter().chain([p.lists.len()]) {
            host.queue.ExecuteCommandLists(&p.lists[from..to]);
            from = to;
        }
        // On the queue: a fetch from here on runs behind them (invariant O).
        QUEUED.store(p.fence, Ordering::Release);
        host.queue.Signal(&host.fence, p.fence)
    };
    STATS[LATE_US].fetch_add(p.handed.elapsed().as_micros() as u64, Ordering::Relaxed);
    awake::sent(&host.device);
    #[cfg(feature = "diagnostics")]
    crate::timeline::sent(sending, p.fence, p.stamp);
    host.card_sent();
    stage.end();
    if let Err(e) = signalled {
        fail(format_args!("a submission sent ahead could not be followed by a signal ({e}, VICTORY_SEND_BESIDE=1)"));
    }
    STATS[SEND_US].fetch_add(sent.elapsed().as_micros() as u64, Ordering::Relaxed);
    STATS[BUSY_US].fetch_add(began.elapsed().as_micros() as u64, Ordering::Relaxed);
    STATS[SENT].fetch_add(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    /// What a test's queue was given, in order.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Q {
        /// The list for copies in the card's memory of send `n`.
        Send(u64),
        /// A flight's lists, the value signalled behind them.
        Lists(u64),
        /// A fetch of the relay's: the sends it counts ahead of it
        /// (`QUEUE_ORDER`), and the flights ([`queued`]).
        Fetch(u64, u64),
    }

    /// The submitting thread numbers sends and hands them; the thread beside
    /// puts each on the queue with `QUEUE_ORDER` held and raises it, then a
    /// flight's lists, then says they are queued; the relay puts fetches on
    /// the queue meanwhile, as `Host::relay_card_back` does. A fetch must
    /// count exactly the sends ahead of it on the queue, and no flight that
    /// is not ahead of it (invariant O); sends and flights go to the queue
    /// in their order (Q).
    #[test]
    fn a_fetch_counts_what_is_on_the_queue_not_what_is_numbered() {
        static PIPE: Pipe<(u64, u64)> = Pipe::new();
        let order = Arc::new(Mutex::new(0u64));
        let numbered = AtomicU64::new(0);
        let queue: Arc<Mutex<Vec<Q>>> = Arc::default();
        let flights = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let beside = {
            let (order, queue, flights) = (order.clone(), queue.clone(), flights.clone());
            std::thread::spawn(move || {
                loop {
                    let (ticket, fence) = PIPE.next();
                    if ticket == 0 {
                        PIPE.done();
                        break;
                    }
                    std::thread::yield_now();
                    {
                        let mut order = order.lock().unwrap();
                        queue.lock().unwrap().push(Q::Send(ticket));
                        queued_in(&mut order, ticket);
                    }
                    std::thread::yield_now();
                    queue.lock().unwrap().push(Q::Lists(fence));
                    flights.store(fence, Ordering::Release);
                    PIPE.done();
                }
            })
        };
        let relay = {
            let (order, queue, flights, stop) = (order.clone(), queue.clone(), flights.clone(), stop.clone());
            std::thread::spawn(move || {
                // (At least one fetch, however the threads are run.)
                loop {
                    let ahead = flights.load(Ordering::Acquire);
                    let order = order.lock().unwrap();
                    queue.lock().unwrap().push(Q::Fetch(*order, ahead));
                    drop(order);
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    std::thread::yield_now();
                }
            })
        };
        for fence in 1..=500 {
            let ticket = number_in(&order, &numbered);
            // (Its own work meanwhile, while the one before is sent.)
            std::thread::yield_now();
            PIPE.hand((ticket, fence));
        }
        PIPE.hand((0, 0));
        beside.join().unwrap();
        stop.store(true, Ordering::Relaxed);
        relay.join().unwrap();
        let queue = queue.lock().unwrap();
        let (mut sends, mut lists, mut fetches) = (0, 0, 0);
        for &q in queue.iter() {
            match q {
                Q::Send(n) => {
                    assert_eq!(n, sends + 1, "sends go to the queue in their order");
                    sends = n;
                }
                Q::Lists(f) => {
                    assert_eq!(f, lists + 1, "flights go to the queue in their order");
                    lists = f;
                }
                Q::Fetch(after, ahead) => {
                    assert_eq!(after, sends, "a fetch counts exactly the sends ahead of it");
                    assert!(ahead <= lists, "a fetch counts flight {ahead} ahead of it, but only {lists} are");
                    fetches += 1;
                }
            }
        }
        assert_eq!((sends, lists), (500, 500));
        assert!(fetches > 0);
    }

    /// A hand-off waits until the one before is done (depth 1), and a drain
    /// returns only once everything handed before it is done.
    #[test]
    fn one_at_a_time_and_a_drain_waits_for_everything_handed() {
        static PIPE: Pipe<u32> = Pipe::new();
        let log: Arc<Mutex<Vec<String>>> = Arc::default();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let beside = {
            let (log, gate) = (log.clone(), gate.clone());
            std::thread::spawn(move || {
                loop {
                    let n = PIPE.next();
                    if n == 0 {
                        PIPE.done();
                        break;
                    }
                    if n == 1 {
                        // The first takes long: until the gate opens.
                        let (open, moved) = &*gate;
                        let mut open = open.lock().unwrap();
                        while !*open {
                            open = moved.wait(open).unwrap();
                        }
                    }
                    log.lock().unwrap().push(format!("sent {n}"));
                    PIPE.done();
                }
            })
        };
        assert!(PIPE.drain().is_none(), "nothing handed: nothing to wait for");
        PIPE.hand(1);
        let second = {
            let log = log.clone();
            std::thread::spawn(move || {
                PIPE.hand(2);
                log.lock().unwrap().push("handed 2".into());
            })
        };
        let drained = {
            let log = log.clone();
            std::thread::spawn(move || {
                PIPE.drain();
                log.lock().unwrap().push("drained".into());
            })
        };
        std::thread::sleep(Duration::from_millis(50));
        let seen = log.lock().unwrap().clone();
        assert!(seen.is_empty(), "nothing gets past the first while it is sent: {seen:?}");
        {
            let (open, moved) = &*gate;
            *open.lock().unwrap() = true;
            moved.notify_all();
        }
        second.join().unwrap();
        drained.join().unwrap();
        PIPE.drain();
        PIPE.hand(0);
        beside.join().unwrap();
        let log = log.lock().unwrap();
        let at = |what: &str| log.iter().position(|l| l == what).unwrap();
        assert!(at("sent 1") < at("handed 2"), "{log:?}");
        assert!(at("sent 1") < at("drained"), "{log:?}");
        assert!(at("sent 1") < at("sent 2"), "{log:?}");
    }

    /// Numbers stay above the sends a submission that is waited for numbered
    /// itself, and a send on the queue never lowers the count.
    #[test]
    fn numbers_stay_above_every_send_on_the_queue() {
        let order = Mutex::new(0u64);
        let numbered = AtomicU64::new(0);
        assert_eq!(number_in(&order, &numbered), 1);
        assert_eq!(number_in(&order, &numbered), 2);
        // Both sent; then one waited for, numbered as `Host::card_before`
        // does without the thread beside, after `before_inline`.
        queued_in(&mut order.lock().unwrap(), 2);
        *order.lock().unwrap() += 1;
        assert_eq!(number_in(&order, &numbered), 4);
        queued_in(&mut order.lock().unwrap(), 1);
        assert_eq!(*order.lock().unwrap(), 3);
    }
}
