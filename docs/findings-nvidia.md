# What was learned on the RTX 5070 Ti (from 2026-11-27)

One PC: i5-13600K, 64 GB, GeForce RTX 5070 Ti 16 GB (vendor 0x10de, device 0x2c05),
driver 32.0.16.1656, Windows 11. A second adapter is present (Intel UHD Graphics 770).
This machine cannot test AMD. `docs/findings.md` is the AMD study; nothing in it is
assumed here.

**No frame of the title has been measured on this card yet.** One run started and
crashed 8 s in, before its first frame (`[record-1127]`); what it showed is under
site 1 and "Faults found". Everything else below is either measured without the
title, or read from the code and marked so.

Every figure carries a tag: run, commit, switches, scene.

| Tag | Run | Commit | Switches | Scene |
|---|---|---|---|---|
| `[probe-1127]` | a stand-alone probe of the drivers (heap sizes, tiers, formats), 2026-11-27 16:04 NZST; source and output in `F:\Dev\victory-data\probes\heap-probe` | none (not built from this tree) | none | none (no title) |
| `[wave-1127]` | the `wave64_tests` of `victory-shader`, output shown, 2026-11-27 16:05 NZST | 4eb6cfd | `VICTORY_D3D12_ADAPTER=NVIDIA` | none (synthetic programs) |
| `[base-1127]` | the five commands CI runs, 2026-11-27 15:52 to 16:11 NZST | 4eb6cfd, tree dirty (untracked documents and scripts only) | none | none |
| `[flake-1127]` | the tests of `victory-gpu` run again and again from the test program `cargo test` built, 2026-11-27 16:22 to 16:45 NZST | 4eb6cfd, tree dirty as above | none (default features) | none |
| `[exe-1127]` | `victory inspect`, `victory census` and `victory run` without `--execute` (map and bind, nothing started) on the executable, diagnostics build, 2026-11-27 16:47 NZST; raw output in `F:\Dev\victory-data\probes\executable-20261127` | 4eb6cfd, tree dirty as above | none | none (nothing of the title ran) |
| `[standin-1127]` | the test `copies_between_a_stand_in_target_and_title_texels_are_skipped_and_counted` of `victory-gpu`, output shown, 2026-11-27 17:15 NZST | 4eb6cfd with that test and the counters it reads, uncommitted | `VICTORY_D3D12_ADAPTER=NVIDIA` | none (sixteen made-up texels) |
| `[cbv-1127]` | the tests `table_constant_buffers_read_as_raw_bytes_through_their_own_slot_without_twins` (`victory-shader`, software adapter), `constant_raw_slot_at_takes_what_a_raw_view_can_show` (`victory-gpu`, the NVIDIA card), `a_tables_constant_buffer_takes_the_path_its_host_has` and `a_constant_buffer_chosen_between_kinds_of_slot_is_refused_in_the_slot_route`, 2026-11-27 | 4eb6cfd with the change, uncommitted | set by the tests themselves; `VICTORY_D3D12_ADAPTER=NVIDIA` for the one on the card | none (a made-up program and bytes) |
| `[after-1127]` | the five commands CI runs, 2026-11-27 17:52 to 18:11 NZST | 4eb6cfd with the changes of the day, uncommitted (stand-in copy counts, renderer patch 5's paths and its slot route, the metrics scripts, the documents) | none | none |
| `[flake2-1127]` | the same test program, the `watch` tests beside one other module at a time (12 runs each), then the whole crate with and without the test-only changes, 2026-11-27 18:17 to 21:27 NZST. Another agent's shader scan used every core from 20:19 to 20:28 | 4eb6cfd with the day's changes, uncommitted | `VICTORY_D3D12_ADAPTER=NVIDIA` for the later runs; default features | none |
| `[flake3-1127]` | the same test program, the whole crate in parallel: 24 runs with the one-submitter mark on and off by turns, 21 with a printout in `Guards::left_alone`, 36 with the third change, 2026-11-27 22:15 to 22:38 NZST, the PC otherwise idle | 4eb6cfd with the day's changes, uncommitted | `VICTORY_D3D12_ADAPTER=NVIDIA`; default features | none |
| `[record-1127]` | the first run of the title, record `20261127-224436-4eb6cfd-c8acd3`, label `record`, launched by the user, 2026-11-27 22:42:45 NZST; crashed at 8 s, no frame line. Log `F:\Dev\victory-data\logs\20261127-224245-record.log` | 4eb6cfd with the day's changes, uncommitted, diagnostics build of 21:28 | Series X profile; `VICTORY_D3D12_ADAPTER=NVIDIA`; the rest as the run's log lists | start of the title, before a frame |
| `[world-1127]` | two runs of the title launched by the user, records `20261127-231545-4eb6cfd-051913` (label `world`, 23:12 to 23:15 NZST) and `20261127-232207-4eb6cfd-e385bd` (label `record`, 23:19 to 23:22); logs `F:\Dev\victory-data\logs\20261127-231236-world.log` and `...-231904-record.log`; read after the runs, nothing run by the writer | 4eb6cfd with the day's changes, uncommitted, diagnostics build of 22:57 | Series S profile; `VICTORY_D3D12_ADAPTER=NVIDIA`; no pipeline book or warm before them | the start screens, then the world |
| `[warm-1128]` | a run of the title after `victory warm`, launched for the lead, label `warm60`, log `F:\Dev\victory-data\logs\20261128-072237-warm60.log`, 07:22 to 07:29 NZST; read after the run | 4eb6cfd with the day's changes, uncommitted, diagnostics build of 2026-11-27 23:54 | Series S; `VICTORY_D3D12_ADAPTER=NVIDIA VICTORY_PIPELINE_WORKERS=4 VICTORY_PIPELINE_WAIT_MS=100 VICTORY_SCREEN_WAIT_MS=1000`; no renderer patches | start screens, then the world |
| `[patches-1128]` | the same with renderer patches 1, 2, 5, 6, 7 (`VICTORY_PORT_CONSTANTS`, `_DESCRIPTORS`, `_CBV`, `_GUARD`, `_JOURNAL`), label `patches`, log `...\20261128-073709-patches.log`, 07:37 to 07:40 NZST, closed by the user | as above | as above plus the five | the world, 1.5 minutes |
| `[profile-1128]` | the same as `[warm-1128]` with `VICTORY_PROFILE=150,270,10,...`, label `profile-base`, log `...\20261128-081233-profile-base.log`, profile `F:\Dev\victory-data\probes\profile-base.txt` (1,690 rounds of the 28 busiest threads), symbolised against `target\diag\victory.pdb` with llvm-symbolizer | as above | as `[warm-1128]` | the world, a heavier place (6,000 to 8,000 draws a frame) |
| `[unlocked-1128]` | the same plus `VICTORY_EXACT_UNLOCKED=1`, label `unlocked`, log `...\20261128-083124-unlocked.log`, profile `...\probes\profile-unlocked.txt` | 4eb6cfd with the day's changes and the `shadow::exact` change, uncommitted, diagnostics build of 08:25 (the first run of that build) | as `[profile-1128]` plus `VICTORY_EXACT_UNLOCKED=1` | the world, about 3,500 draws a frame |
| `[1c8-1128]` | no run of the title: the eight probed calls of `[probe-1128]` (`F:\Dev\victory-data\probes\1c8`) read by a scratch tool outside the repo through `pipeline::precompiled` and the translator, 2026-11-28 morning NZST, by a subagent in its own worktree; merged into this checkout at about 09:37 | 4eb6cfd with the day's changes and `pipeline/precompiled`, uncommitted | `VICTORY_PIPELINE_1C8=1` in the tool's process | none (no title ran) |
| `[shaders-1128]` | no run of the title: `victory translate --list --validate --pipelines`, `victory warm --these` and the tests, by a subagent in its own worktree with its own target folder, 2026-11-28 07:45 to 10:10 NZST; scan lists in `F:\Dev\victory-data\probes\shaders`; merged at about 10:15 | 4eb6cfd with the day's changes, uncommitted | `VICTORY_D3D12_ADAPTER=NVIDIA`, `VICTORY_WAVE_WHY=1`, `VICTORY_WAVE_WIDE` unset and `=2` | none (no title ran) |
| `[after2-1127]` | the five commands of the baseline and `cargo xtask policy`, 2026-11-27 21:28 to 21:50 NZST | 4eb6cfd with the day's changes, uncommitted | `VICTORY_D3D12_ADAPTER=NVIDIA` | none |
| `[code]` | not a run: a constant in the source, or arithmetic on constants | 4eb6cfd | defaults | none |
| `[elsewhere]` | measured on another machine, quoted from the source's comments or the README | as named | as named | as named |
| `[reuse-1128]` | `run.ps1` label `reuse`, log `...\20261128-121536-reuse.log`, profile `...\probes\profile-reuse.txt` (150 to 270 s) | 4eb6cfd with every change of the day, uncommitted, diagnostics build of 10:14 (the first run of that build), shaders retranslated and pipelines warmed | `VICTORY_PIPELINE_WORKERS=4`, `VICTORY_PIPELINE_WAIT_MS=100`, `VICTORY_SCREEN_WAIT_MS=1000`, `VICTORY_EXACT_UNLOCKED=1`, `VICTORY_EXACT_REUSE=1` | the world, a sunlit indoor room |

## Where a frame goes

Not measured. There is no run on this card in `F:\Dev\victory-data\metrics\runs.jsonl`.

The first warm run answers one question before any other: is the frame walled by the
thread that prepares submissions, as on AMD, or by the card? The store's
`breakdown.preparing_ms_p50` and `breakdown.card_ms_p50` are that pair
(`docs/metrics.md`).

Reference points, none from this machine:

- RX 7900 XTX, city street, Series S profile, renderer patches 1, 2, 5, 6 and 7:
  44.9 ms a frame `[elsewhere]` (run merge-5, README).
- RTX 3090, prison, Series S profile, `a-publier@cd8dfc0`: 545 and 532 ms a frame
  `[elsewhere]` (issue #333, reported, not reproduced).

## What this card takes (measured without the title)

| Question | RTX 5070 Ti | Intel UHD 770 | Tag |
|---|---|---|---|
| Largest shader-visible view heap | 1,000,000 views (1,000,001 refused, 0x80070057) | 1,000,000 | `[probe-1127]` |
| Heap of 2^21 views (the uncapped size) | refused | refused | `[probe-1127]` |
| Heap of 2^22 views (what raw twins need) | refused | refused | `[probe-1127]` |
| Time to make a heap of 1,000,000 views | 21.0 ms | 455.5 ms | `[probe-1127]` |
| View descriptor size | 32 bytes | 64 bytes | `[probe-1127]` |
| Resource binding tier | 3 | 3 | `[probe-1127]` |
| Wave lanes, least and most | 32 and 32 | 16 and 16 | `[probe-1127]` |
| B5G5R5A1 as render target / typed unordered access | yes / no | yes / no | `[probe-1127]` |
| B4G4R4A4 as render target / typed unordered access | no / no | yes / no | `[probe-1127]` |
| R9G9B9E5 as render target / typed unordered access | no / no | no / no | `[probe-1127]` |
| A program made for a 64-lane host (`WaveSize(64)`) | refused ("The parameter is incorrect"): the 3 tests that lower for 64 lanes on purpose, so not a fault of the translation | not tried | `[wave-1127]` |
| Console wave64 programs lowered for this card's 32 lanes | the console's results in every test that ran (21 tests pass, the 3 above not run) | not tried | `[wave-1127]` |
| `v_add_f16` 0x3c03 + 0x4000 by the host's `f32tof16` | 0x4201 (toward zero) | not tried | `[wave-1127]` |
| The same with `VICTORY_F16_NEAREST=1` | 0x4202 (nearest, the console's) | not tried | `[wave-1127]` |

What follows from the first three rows, by the code alone `[code]`:

- `probe_view_limit` (`crates/victory-gpu/src/descriptor/host.rs`) ends at
  `PORTABLE_VIEWS`: the heap holds 1,000,000 views and the null slot is 999,999.
- Raw twins are off, whatever `VICTORY_RAW_VIEWS` says: they need 2^22 views.
- The dynamic slots are 2^18 = 262,144 and `VICTORY_DYNAMIC_SLOTS` has no effect
  (`dynamic_slots` returns early under `PORTABLE_VIEWS`).
- A title heap larger than 737,855 slots keeps 737,855 of them (999,999 - 262,144).
- The translator's settings differ from an AMD host's (waves of 32, limit 999,999, no
  twins), and they are part of the shader cache's key: nothing translated on AMD is
  reused here.

## The seven known sites: mechanism known, measurement not

In the order of what a fault costs: a stall first, then a wrong picture, then time.

### 1. The view heap capped at 1,000,000 (stall; the brief's site 2)

`crates/victory-gpu/src/descriptor/host.rs` (`PORTABLE_VIEWS`, `probe_view_limit`,
`DYNAMIC`, `dynamic_slots`, `HostHeap::new`, `HostHeap::mirror`);
`crates/victory-shader/src/emit/shader.rs` (`VIEW_LIMIT`, `heap_handle_at`).

Mechanism `[code]`. The host heap is laid out as the title's slots, then the dynamic
slots, then null up to the null slot. Translated shaders clamp a view index to the
null slot with an unsigned minimum. On this card that gives three ranges of title
slot index:

| Title slot index | What a shader reads | What the host does |
|---|---|---|
| 0 to 737,854 | the title's view | mirrors it |
| 737,855 to 999,998 | **a dynamic slot: some draw's fresh table, not the title's view and not null** | `mirror` returns nothing and warns once per new highest index |
| 999,999 and up | the null slot | the same |

The middle range is the one to watch. The clamp protects only against indices past
the heap. An index a shader computes that lands in the middle range reads a view of
another kind, which D3D12 leaves undefined. The comment at `DYNAMIC` gives the
highest title slot seen as about 720,000 `[elsewhere]` (machine not named): that
leaves about 17,900 slots of margin `[EST]`.

A second way to fail in the same place. On AMD 2^18 dynamic slots ran out in the
title's bigger places: 27,000 to 35,000 tables a frame, up to 3,285 refused
`[elsewhere]` (session play-1125-0127, comment at `dynamic_slots`). AMD then got up
to four times as many. This card cannot: more dynamic slots come out of the title's
own. A refused table now drops its draw (`draw.rs`, "No room"), so the symptom is
missing geometry, not a stopped card.

**Measured: the title's heap does not fit** `[record-1127]`, at the start of the
title, before a frame. The log has
`host view heaps hold 1000000 views` and then
`host view heap capped at 1000000; views past it read a null slot count=1245184`.
The title's view heap is **1,245,184** views. The host keeps 737,855 of them;
**507,329 are not mirrored, 41% of the heap**. Of those, indices 737,855 to 999,998
(262,144) read a dynamic slot and 999,999 to 1,245,183 (245,185) read the null slot.
So site 1 is not a question of margin on this card: the title's heap is a quarter
larger than the host's whole heap. The note of about 720,000 as the highest slot
seen (`[elsewhere]`) is the highest *read*, not the heap's size, and says nothing of
this title on this card.

Not measured on this card: which of those slots shaders read, the highest title slot
index a run reaches, tables asked and refused a frame, whether any run stalls. The
run died before a draw. The capped line now also gives `kept=` (the title slots
mirrored), so a record has the figure without a draw; and the store's heap gate
fires on a title heap larger than the host's, which it did not before (the lead's
change to `scripts/metrics`, reported).

How to measure, from a run's log:

- `host view heaps hold 1000000 views` at start: confirms the cap was found.
- `host view heap capped at`: the title's heap did not fit.
- `title slot past the host heap`, with `index`: a title slot in the middle range or
  beyond. Any occurrence is a finding; the largest `index` is the figure.
- `no free dynamic descriptor slots: a table is not made`: the dynamic slots ran out.
- Diagnostics builds count tables asked and refused in the copy statistics line.
- `VICTORY_LATE_WAIT_LISTS` sets how many lists hold their dynamic slots before the
  flights settle (256). Lower is the first experiment if tables are refused.

### 2. Raw views that read as zeros (wrong data, read as empty; the brief's site 3)

`crates/victory-shader/src/emit/lower.rs` (the comment "a raw read through a
structured view gives zeros on NVIDIA"); `crates/victory-gpu/src/descriptor/host.rs`
(`raw_window`, `off_elements`, `view_home`, `buffer_view_ok`). The brief's pointer to
`crates/victory-gpu/src/host.rs` near line 3763 is this last file, same line.

Mechanism `[code]`. Translated shaders read untyped buffers as raw bytes at
`element * stride + offset`. On NVIDIA a raw read through a structured view gives
zeros `[elsewhere]` (upstream PR #193). So the host makes each structured view raw
when it can: the bytes must start on 16 and be whole dwords. Where they do not:

- On a host with raw twins (AMD), the twin is moved onto 16 bytes.
- Without twins (this card), a view of a stride that is a multiple of 4 and that is
  off 16 bytes gets a host copy of its own bytes, so that it starts at 0
  (`view_home`, on unless `VICTORY_VIEW_BYTES=0`).
- A view that still cannot be raw stays structured, and reads zeros here.
- A view the host would refuse is left null (`buffer_view_ok`), and counted in the
  frame line as "buffer views left null as the host would refuse them".

Two costs follow that AMD does not pay, both unmeasured: one more host copy for every
such view, each refreshed on its own; and renderer patch 5 (`VICTORY_PORT_CBV`) cannot
read a table's constant buffer through a raw twin, because there are none. The AMD
reference of 44.9 ms has patch 5 on (-4.7 ms there `[elsewhere]`, README). **The same
switches are not the same configuration on this card.** What the patch does here, and
what was changed about it, is in "Renderer patch 5 on a card without raw twins" below.

Not measured on this card: how many views stay structured, how many get a copy of
their own, how many are left null, and what patch 5 does without twins.

How to measure: the frame line's count of views left null; a pass whose buffer reads
as empty, by pass and read path (`docs/agent-brief.md`, "Wrong pixels"); one run with
`VICTORY_VIEW_BYTES=0` against one without tells what the copies are worth.

### 3. A group barrier some thread never reaches (stall; the brief's site 7)

`crates/victory-shader/src/emit/mod.rs` (`group_sync`); `lower.rs` (`wave_base`).

Mechanism `[code]`. A wait for the whole group that some thread never reaches is
undefined on the host. NVIDIA waits for every thread, so the group stands until
Windows resets the card. The default (`VICTORY_GROUP_SYNC` unset or 2) is that every
barrier waits. The wave64 programs split into two host waves add barriers of their
own, and a host wave need not get consecutive thread indices (the comment names
NVIDIA's 8 x 8 groups), so each wave takes its base from an LDS counter behind such
a barrier.

Measured on this card: the synthetic programs that take that path ran and gave the
console's results `[wave-1127]`. Not measured: any program of the title.

How to measure: if a run stops with the card reset, one run with
`VICTORY_GROUP_SYNC=0` tells whether a barrier is what stopped it (it computes wrong
values for split programs, so it is a test, not a setting); `=1` is the candidate fix.

### 4. Wave size (a pipeline refused, or card time; the brief's site 1)

`lower.rs` (the comment "A host whose waves are at most 32 lanes");
`crates/victory-gpu/src/host.rs` (`set_host_max_wave`); `wave64_tests.rs`.

Mechanism `[code]`. A console wave64 compute program takes one of three paths on a
32-lane host: (a) its cross-lane code stays inside 32-lane halves, and it runs as
waves of 32 unchanged; (b) it crosses halves or shares LDS without barriers, and it
runs as two host waves that exchange through two dwords, with a group barrier before
every LDS access; (c) neither can be done, it keeps `WaveSize(64)`, and the card
refuses the pipeline.

Measured on this card: the lane counts, the refusal of a program left at 64 lanes,
and right results on paths (a) and (b) for synthetic programs (table above). No
program lowered for 32 lanes fell to path (c) in the tests.

Not measured: how many of the title's programs take each path, and the card time of
path (b), which pays barriers AMD does not.

How to measure: `victory translate` over the shader archives with
`VICTORY_WAVE_WHY=1` lists why a program keeps 64 lanes; the store's
`dropped_without_pipeline` counts draws lost to a refused pipeline.

### 5. `f32tof16` rounds toward zero (wrong last bit; the brief's site 4)

`lower.rs` (`f16_nearest`, `f16_nearest_on`).

Measured on this card: toward zero, one step below the console's result, and exact
with `VICTORY_F16_NEAREST=1` `[wave-1127]`. Before this the code had it from an
RTX 4070 `[elsewhere]`.

Not measured: whether any picture of the title shows it, and what the extra
instructions cost. The switch is off by default and part of the shader cache's key.

### 6. Fast-math folds (wrong values around NaN; the brief's site 5)

`lower.rs` (`is_nan_f32`, `fract`).

Mechanism `[code]`. The driver does not fold `fcmp uno` away under fast-math, and it
folds `r > k ? k : r` into a minimum that swallows NaN. Both are written around: NaN
is tested in integers, and `fract` compares against a threshold that is not the
value it returns. Nothing to switch, nothing measured on this card.

### 7. Formats the card does not render to, and the stencil plane (the brief's site 6)

`crates/victory-gpu/src/resource.rs` (`target_format`, and the read-back test's
"512 bytes apart for the stencil plane on NVIDIA, not 256").

Measured on this card: none of the three formats is both a render target and typed
unordered access (table above), so all three stand-ins are in use: 8-bit RGBA for the
two 16-bit colour formats, 16-bit float RGBA for R9G9B9E5 `[probe-1127]` with `[code]`.

The copies the code skips ("convert them if a pass turns out to need one"), measured
on this card with made-up texels `[standin-1127]`: all three kinds between a B4G4R4A4
target (8-bit RGBA on the host) and texels in the title's format are skipped, in both
directions: the title's bytes from a buffer into the target, a texture of the
title's format into the target, and the target into such a texture. A resolve takes
the same way out (read, not driven by the test). After the copy from a buffer the
target read all zeros where the title had sent sixteen texels. So a target of one of
these formats that the title fills or copies, rather than draws, stays as it was:
empty, not wrong. The skip is not shown to be safe; whether the title ever does it is
the open question.

A run now answers that. Each kind is counted and warned of once
(`copy between a stand-in target and title-format texels skipped`, with `kind`), and
the frame-rate lines carry "copies skipped between a stand-in target and
title-format texels since the start" with the four counts when any is not zero.
Before, one warning stood for all of them. The store keeps the four counts as
`standin.*` (`docs/metrics.md`). The conversion itself is not written: it waits for a
run that shows a count. So this is a known fault of the picture with a counter on
it: a count above zero in a run is a rendering fault to fix, most of all for copies
from a buffer, which are the title's own texels.

Not measured: the memory and card time of the wider stand-ins, and whether the title
makes any such copy.

## Renderer patch 5 on a card without raw twins

`crates/victory-gpu/src/port_cbv.rs`, `draw.rs` (`State::tables`),
`descriptor/host.rs` (`constant_raw_at`, `constant_raw_slot_at`);
`crates/victory-shader/src/emit/lower.rs` (`Lower::constants_raw`,
`slots_made_afresh`), `shader.rs` (`constants_raw`, `constants_raw_in_slot`).

**What `VICTORY_PORT_CBV=1` did on this card before today** `[code]`, read at
4eb6cfd. It was half a patch, and it reported itself wrongly.

- A root constant buffer is read as raw bytes through a root SRV. That needs no
  twin and works here.
- A table's constant buffer is read through the raw twin of its slot, and this card
  has no twins. The translation falls back to a constant buffer view, and the host
  still copies every such buffer into upload memory at every submission
  (`constant_raw_at` gives up for want of a twin), which is the cost the patch
  exists to remove.
- The frame-rate line then counted each of those as "not on 16 bytes", which was not
  the reason. A line that would have been quoted here from the first run with the
  patch on.

**Changed, in two parts kept apart** (uncommitted; the lead asks for two commits).

A, always on, nothing but counting changes. `port_cbv::path` names the way a table's
constant buffer takes; the frame-rate line counts "because the host has no raw
twins" by itself; one line at start says which way this host takes; and the search
for the buffer's host copy, whose answer could not be used, is not made.

B, behind a new switch `VICTORY_PORT_CBV_SLOT=1`, off by default. It acts only with
`VICTORY_PORT_CBV=1` on a host without twins. A table's constant buffer is then read
as raw bytes through its slot itself, and the host makes that slot the raw view: of
the title's bytes where they are in place and on 16 bytes, else of the copy. It can
be done because the host makes a table afresh for every draw whenever the program
declares a constant buffer in it (`TablePlan`'s `has_cbv`), in dynamic slots it
fills itself. The shader cache's key carries the switch (`shader_cache.rs`).

**Not measured, and B stays off in every run until it is.** No run of the title has
used either part. The twin path, which AMD takes, could not be executed on this
machine: its branch in `State::tables` was reshaped to count through `path`, and the
only evidence that it does what it did is reading and the unit test of `path`.

What was run `[cbv-1127]`: the program of the existing twin test, translated five
ways and dispatched on the software adapter, read the same five dwords without
twins and without the switch (a constant buffer view), without twins and with it (a
raw view in the slot itself), and with twins (the twin); without the switch the
translation is byte for byte what it is without the patch, and with twins the
switch changes nothing of it. On the NVIDIA card `constant_raw_slot_at` made the
view on 16 bytes and refused 8 bytes off, past the buffer's end and no bytes.
`State::tables` itself is not driven by any test: its branches were compiled and
read.

**Who still reads such a slot as a constant buffer** (the lead's condition for B).
A constant buffer read of a raw view is undefined on the host: on the software
adapter it removed the device when tried. Each reader, and whether it can meet a
slot the host filled:

| Reader | Where | Can it meet a host-filled slot? | Now |
|---|---|---|---|
| A source chosen between a table made afresh and another slot (a slot picked from the heap, or a table without a constant buffer) | `lower.rs`, the constant buffer handles in `smem` (6914) and in the per-lane load (12445) | Yes, by construction | **Refused**: the program has no translation under the switch (`slots_made_afresh`, tested), with a reason `victory translate` lists. Not known whether the title has such a program |
| A table that declares a constant buffer and is not made afresh (five ways out of `State::tables`: no table at the root, no heap, a sampler heap or a table off 32 bytes, no host heap, a table longer than the dynamic slots) | `draw.rs`, from 3453 | It would have read the title's own slot, a constant buffer view, as raw bytes | **The draw is dropped** under the switch, as it is for want of dynamic slots, and counted by itself: "tables not made afresh whose draw was dropped for it since the start" in the patch's frame-rate line (a count, where the line's other figures are means per frame, which would print a few as 0), and one warning the first time. (The frame line's "dropped … without a host pipeline" counts it too, among the others.) Read, not driven by a test |
| The card-side fill that makes a constant buffer view in the slot again | `host/card_steps.rs` 844, `descriptor.rs` 887 (`constant_slot`), under `VICTORY_CARD_STEPS` | Yes | Avoided: the copy under the switch is a plain fill (`defer_fill`), so these fills do not take the card-side step |
| A slot picked from the heap by a computed index, read as a constant buffer when its stride is 0 | `lower.rs` 6834 | Only if the index lands in the dynamic slots: an index out of the title's range, which is site 1's fault | Unchanged. Not closed |
| A typed load through a constant buffer's entry | `lower.rs` 12438 (the branch not taken when `typed`) | Yes | Unchanged: it read a constant buffer view as a typed buffer before, and reads a raw view as one now. A fault of kind either way. Not closed |
| A table entry with no view of the title's, or with a view that is not a constant buffer | `draw.rs`, the other arms of the same match | Yes | Unchanged: the null view is a texture's (`make_null`); a raw read of it was a fault before the switch too. Where the switch itself has nothing to show it puts a null raw view (`null_raw_at`), which reads zeros |

So B is not ready to be believed: two readers are closed by refusing or dropping,
which is safe and may cost draws; three are as unsafe as they were; and none of it
has met the title. What decides it is, in this order: `victory translate` with the
switch over the shader archives (how many programs are refused), then a run with
its own label, the frame-rate line's counts, and the picture.

## The executable: how its imports resolve

Measured without starting anything `[exe-1127]`. The raw output names the title's
imports and stays outside this repository.

- Build identity: BLAKE3 `b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93`,
  CodeView key `2A6912BAEB4F427F4C4C44205044422E1`. 120,181,760 bytes, 10 sections,
  2 TLS callbacks, 1 export.
- The executable imports 587 functions from 68 DLLs.

| Image | Imports | Ours (`victory-hle`) | The host's | A title DLL's | Stub (missing) |
|---|---|---|---|---|---|
| the executable, by `victory census` | 587 | 94 | 421 | not mapped by census: counted as missing | 72 |
| the executable, bound | 587 | 94 | 421 | 72 | **0** |
| the four DLLs it ships beside it, bound | 337 | 47 | 290 | 0 | **0** |
| the executable, `census --strict` (host pass-through not counted) | 587 | 94 | 0 | | 493 |

**No import lands in a stub.** The 72 that `census` calls missing are all exports of
four DLLs the title ships beside its executable, and the loader binds every one
(`census` does not map title DLLs, as `docs/architecture.md` says, and its output
does not say so: its "missing" column is not the stub count). So
the layer has no backlog of unimplemented imports for this build; what is left is
whether the 94 + 47 of ours and the 711 passed to the host behave as the title
expects, which only a run shows.

## The frame-rate sites of this build (reported, not checked here)

Reported by the agent `victory-lead` on 2026-11-27, from its own comparison of the
executable on disk with what `victory-loader`'s `frame_rate::apply` expects before it
writes; not repeated by the writer of this file. `victory run` applies the patch only
with `--execute` (`apps/victory/src/run.rs`), so binding alone cannot show it.

- All three sites match byte for byte: the two load sites (56 and 58 bytes) and the
  simulation-rate site (25 bytes).
- So on this build the title's 30 a second can be lifted (`VICTORY_FRAME_INTERVAL_MS`,
  `VICTORY_TITLE_FPS`), and with the third site there the simulation does not run
  at twice its speed at 60.

Nothing was run: whether the title holds 60, or what an uncapped frame costs on this
card, is not known.

## The first frames in the world: waiting for the driver's compiler

`[world-1127]`. On the start screens both runs held the title's 30 a second. In the
world the frames took 300 to 4,500 ms (the second run: 22 frame lines over 100 ms,
390 ms on average).

**The cause, from the logs' own figures: the title's threads waited for pipelines.**
The recording line says how long the title's recording threads waited for host
pipelines in a frame. The budget for that is 500 ms a frame for all threads together
(`VICTORY_PIPELINE_WAIT_MS`, `pipeline/make.rs`). In the world it was used up:
465 to 527 ms in 20 of the second run's 32 lines, and 438 to 572 ms in the last
eight of the first's. Meanwhile 400 to 1,100 pipelines stood queued for the
13 workers (`(N being made)` in the frame line), and 500 to 2,300 draws a frame were
dropped for want of theirs. The card was about 21% busy; the submitting thread
worked about 105 ms a frame. So the frame time was the wait, not our preparing and
not the card.

Why so many: the card's driver compiles each pipeline from its DXIL the first time,
and nothing had been compiled on this card before. The layer knew 83,580 of the
title's pipelines from earlier runs and started 1,591 early, but the driver's cache
was empty. The workers cleared about 650 in two minutes while the title added more:
some 2 s of a worker's time each, beside the title's threads on the same cores.
Five were refused for want of memory in the first run, none in the second, and the
driver's compiler crashed on three in all (caught; those pipelines left out).

**What addresses it:** making the pipelines before a run, which `victory warm`
does. It ran after these runs (`warm-20261127.log`): 88,589 pipelines known, 0 made
before on this card, 1,973 to make on 4 processes, the first 1,000 in 168 s. Not
known yet: whether a run after it still waits. The figure to read is the recording
line's `ms waiting for pipelines`, near 0 on the start screens of these runs.

Also seen, not addressed: per list call the recording took about 40 us here
(the second run: 35,425 calls in 1,405 ms a frame, all recording threads, the
pipeline waits apart), about six times the AMD study's (36,000 calls in 230 ms).
An earlier version of this paragraph said 14 us; that was a misreading, and the
warm run after it gives the same 40 us (`[warm-1128]`). And the first of these
runs ended on our own heap refusing 6 MB while the driver's compiler held the
host's commit: Rust's abort, `memory allocation of ... failed` on stderr only,
nothing in `crashes.log`. Since then the global allocator writes such a refusal
to `crashes.log` (`refused.rs`, `xmem::allocation_refused`).

## The list threads waited on one lock: copies of views' own bytes

`[warm-1128]`, `[profile-1128]`, `[unlocked-1128]`.

**With the pipelines warm, the frame was 200 to 280 ms in the world** `[warm-1128]`:
0 ms waiting for pipelines, preparing 50 to 70 ms (copies about 22 ms for 100 MB,
copying back about 37 ms for 42 MB), the card 20 to 47 ms, the title's threads 130 to
185 ms a frame waiting at presents. The list calls cost about 40 us each (35,000 a
frame in 1.2 to 1.8 s on our threads), as in `[world-1127]`; the AMD study had
6.4 us.

**The renderer patches were not measured** `[patches-1128]`. Patch 5 changes the
translation, so none of its pipelines were in the driver's cache: 340 to 807 being
made in the frame lines (0 in `[warm-1128]`), the card about 5 ms busy, the process
3.8 s of processor time a frame against 0.85 s. That run's 450 to 550 ms is the
compiler's. `victory warm --used` with `VICTORY_PORT_CBV=1` made those 2,962 pipelines
afterwards (1,086 s; two runs of the lead's went beside it and are not counted).

**Where the 40 us go** `[profile-1128]`. The eight `victory-list` threads used about
16.5 s of processor time each in the 120 s sampled: 85% of their samples are waits.
78% of all their samples wait in `descriptor::host::view_home`, on the one lock of
`shadow::exact`: from `buffer_copy` under `draw::readable` (`is_texture_view`,
`State::tables`) and from `buffer_srv` under `make_listed`. `victory-submit` spends
78% waiting for translated lists. So the list calls are slow for waiting, not for
their work.

What waited there: on a card without raw twins, a buffer view off 16 bytes gets a copy
of its own bytes (`view_home`, site 3). The world asks for 1,600 to 3,700 such copies
a frame and makes 200 to 620 of them (about 4,000 kept). `exact` held its lock while
it made one (a committed resource, made resident, mapped) and, at each new one once
256 were kept, while it looked through every copy kept for idle ones (two calls into
the driver's object each). This is the price of the missing twins that site 3 left
unmeasured.

**Changed**, uncommitted, `shadow.rs`, off by default:
- `VICTORY_EXACT_UNLOCKED=1`: the new copy's buffer is made with the lock let go (a
  copy two threads made at once is counted and one is dropped); the look for idle ones
  runs once every eighth of the map's size in new copies; the copies it lets go are
  freed with the lock let go. What is made, kept and handed out is the same.
- `VICTORY_EXACT_REUSE=1`: a copy let go that nothing else holds (no list, and no slot
  shows its buffer: as before it was freed) leaves its buffer, mapped, to the next copy
  of the same size, up to 256 MB in all.
- Tests on the card: `threads_asking_at_once_share_one_copy_of_a_view`,
  `a_copy_let_go_leaves_its_buffer_to_the_next_of_its_size`. Shared with AMD, where
  few views take this path; not measured there.

**Measured, the first** `[unlocked-1128]` (before the freeing outside the lock and the
reuse): world frames 167 to 253 ms against 320 to 516 ms in `[profile-1128]`; a list
call 30 to 39 us against 57 to 85 us; the list threads' waits in `view_home` from
about 78% of their samples to 31%, and 57% of their samples now with nothing to do.
`victory-submit` still waits 67% for lists, the title's threads 100 to 145 ms at
presents. Two caveats: the places differ (about 3,500 draws a frame against 6,000 to
8,000), and it was the first run of a new build, which another fork reports to be
slow on NVIDIA throughout (item below); so the gain is a bound from below, not a
figure. Left in `view_home`: making the buffers (`resident`, `shared_buffer`), about
400 a frame, which the reuse is for.

**Measured, with the reuse** `[reuse-1128]` (run `20261128-121536-reuse`, the 10:14
build, the first run of it, the user in a sunlit indoor room): world frames 116 to
168 ms once settled (from about 150 s on), against 167 to 253 ms in `[unlocked-1128]`;
140 copies of views' own bytes a frame made, every one of them on a kept buffer, none
made by two threads at once. The list threads' samples are now 65% waiting for work
(32,000 list calls a frame in 197 ms on all threads, about 6 us each, against 30 to
39 us). The wall moved to `victory-submit`: it works 122 ms of a 125 ms frame, of
that about 27 ms in `send_late` waiting for the `victory-wide` threads' span
refreshes, 27.5 ms waiting for the card where title memory is read under shader writes
(two fills of upload memory, 19.2 and 8.3 ms), 8.7 ms asking the write watch, 10.7 ms
putting title bytes under flights' writes. Same caveats as above: one run, a different
place, the first run of the build.

## Blocks of sunlight in the sun's shadows

`[reuse-1128]`. The user's screenshot of that run: a room lit through windows, the
sunlight on walls and on a person in square blocks with stepped edges, lit where it
should be shadowed.

Not the programs that did not translate: the six wave64 programs dropped in that run
are particle visibility (`GpuParticleUpdate:CS_Visibility`), two decal programs
(`vfx_triangleClip`) and three water-light programs. Every shadow program the run used
translated and was bound (`shadowmask:CS_TraceShadowRays_Checkerboard`,
`CS_GenerateShadowMasks_Checkerboard_NoHair`, `CS_DenoiseShadowMaskLDSPacked`,
`sr_tracing:CS_RaytraceShadows_Mixed`, `tiled_lighting:CS_ShadowRevealTiles` and
others).

The likely cause (not yet shown on screen): the sun's shadows are ray traced in the
tiles the title picks for it (`docs/fork-ray-tracing.md`), and the rays walk
structures that only the title's builder programs unpack or build. The builder is off
by default (`VICTORY_BVH_BUILDER`); the log says "dropped 290 to 298 a frame without a
host pipeline: a stage of the ray-tracing structure builder, which is off", and "per
frame 16 dispatches that read, 0 that build". So every traced ray misses and each
traced tile is fully lit.

Checked offline on this card: all 52 builder programs of `xboxbvhbuilder.dll`
translate, validate and make host pipelines (`victory translate --validate
--pipelines`), so the builder's all-or-none rule will let it run. Not run with the
title on this card yet. On the RX 7900 XTX it cost about 40 ms of the card a frame,
and dynamic structures overlapped (`docs/fork-ray-tracing.md`, known gaps).

**Run with the builder** `[bvh-1128]` (run `20261128-122927-bvh`, the switches of
`[reuse-1128]` plus `VICTORY_BVH_BUILDER=1`): the title crashed 29 s after the first
shader that reads by address was made, at frame 2295 (2 min 15 s of game time), a
write to address 0 in the title's code at image `+0x23cf683`, an address seen in no
other run. The log has no line from the builder's all-or-none rule. Not proven to be
the builder, but it is what the fork's notes warn of: a builder that is partly right
writes bad sizes or bounds into title memory, and the title follows them. Next:
`VICTORY_BVH_QUARANTINE=1` beside it, which keeps the builder's stores out of title
memory (the title then reads no sizes back; a check, not a way to play).

**Run with the builder quarantined** `[bvhq-1128]` (run `20261128-123713-bvhq`): it
ended on loading into the world as well, at 12:41:13, before any builder dispatch.
This time the log says why: our heap refused 31,457,472 bytes, "System commit: 82294
MiB of 82311 MiB in use, 17 MiB free", and Rust aborted (0xc0000409 at
`std::alloc::rust_oom`). So the machine's commit, not the builder, ended this run, and
it may have ended `[bvh-1128]` too (a title allocation that came back null).

Why the commit is short: after 11 days up, the kernel holds 14.4 GB of paged pool and
3.1 GB of nonpaged (read 12:50, no title running; commit 59.5 GB of 75.6 GB in use,
processes' private memory 33.9 GB in all). The largest pool tag is `Toke`, 4.98 GB in
2,400,510 outstanding access tokens, with `SeAt` 879 MB and `SeTd` 322 MB beside it:
tokens referenced and never let go, by no process's handles (the most handles is
lsass's, 44,174). Not ours to find from here; a restart frees it. The page file is
system-managed (10 GB now, about 17 GB at the end of the run). The question for the
builder stays open.

**After the restart** (13:30): `[bvhq-1128b]` (the user's run 20261128-133843, quarantined)
held for its 6 minutes: world p50 104.7 ms over 37 frames (91 to 494), about 280 builder
dispatches a frame, the card's memory 11.5 GB of a 13.6 GB budget (10.0 GB in
`[reuse-1128]`) and once "no room for more" textures. The user: "graphics are worse, but
fps improved". The frame figure is after a restart and on another build (12:50), so
it does not compare with `[reuse-1128]`'s.

`[bvh2-1128]` (scene run 01-bvh2-20261128-135040, unattended, frozen saves
`saves-fixed\after-1338`, the build of 13:50, `VICTORY_BVH_BUILDER=1` without
quarantine): no crash, world reached in 54 s, about 255 builder dispatches a frame.
The view is the same at +60 and +240 s (Lucia at a cell window, sunlit).

**The builder ran out of pages to bring in.** Pages a shader touched with no copy are
brought in from the faults, 128 a frame and 2,048 in all (`memory.rs` `FAULTS_ALL`,
set after run light-4, where wrong structures sent rays everywhere and took every page
in seconds). In `[bvh2-1128]` the 2,048 were gone by frame 1534, about ten seconds into
the world; from then on 70 to 290 pages a frame read zeros or dropped their stores,
for the whole run, with 12,054 pages (753 MB) held of the 4,096 MB allowed. Changed,
uncommitted: `VICTORY_MEMORY_FAULT_PAGES=<n>` in place of the 2,048 (unset: as
before), and a warning once when the number is reached.

**The sunroom, unattended** (the research assistant's scene `sunroom`: skip the bar
cutscene, turn right, step back; pictures at +6, +36, +96 s; the same view each run):
- `[reuse3-1128]` (02-reuse3, no builder): the square blocks of sunlight on the wall,
  the partition, the toilet and the bunk, as in the user's screenshot. World p50 98.8 ms
  over 35 frames (77 to 156).
- `[bvhq2-1128]` (04-bvhq2, builder quarantined): fewer blocks; the toilet and sink
  lit whole, the cell window's bars drawn where reuse3 has a flat glow. Blocks left on
  the wall beside the door and at the right edge. Not worse than reuse3 in this view.
- `[bvh3-1128]` (05-bvh3, build of 14:18, builder with `VICTORY_MEMORY_FAULT_PAGES=16384`):
  the picture is about bvhq2's, the blocks left in the same places. The pages held
  doubled (23,400, 1.46 GB, against 12,054), and per frame about 290 pages still had
  no copy, of them about 235 "turned down": addresses that are not title memory the
  layer knows (`possible`), the walk of a structure that is not right. Only 2 to 9 a
  frame were brought in. World p50 176 ms over 33 frames (130 to 294).

So the blocks that remain with the builder are not for want of pages: rays and builder
stages follow addresses that lead nowhere, which is the known gap of
`docs/fork-ray-tracing.md` (dynamic structures overlap; the title reads their
compacted sizes back from a buffer and gets old ones). `VICTORY_MEMORY_FAULT_PAGES`
stays unset (it costs 700 MB and frames and mends nothing seen); the switch is kept
for the next look at that gap.

## The compute programs the card refused

`[shaders-1128]`, the twelve of `[warm-1128]` and `[unlocked-1128]`. Uncommitted;
all on a host of 32-lane waves only (`host_max_wave() == 32`), except the warm list.
`TRANSLATOR_VERSION` goes from 2 to 3 and `VICTORY_WAVE_GUARDS`, `VICTORY_THREAD_TICKET`
join the cache key, so every host translates and warms once again (with
`VICTORY_HOST_WAVE=64` all 2,763 compute programs come out hash for hash as before).

- **Three did not translate** (17af85f170e66f30, 477b52e73ddeb6f2, 8b437ab61d8008fe,
  "a lane mask exchanged where not every lane runs"): stages of the upscaler library,
  each waiting at 0x218 for the stage before in a loop over a lane mask, in a region
  only some lanes run. Now, when no other form translates a program at all, it takes
  the wave-wide form, the whole console wave going round the loop together (on by
  default; `VICTORY_WAVE_WIDE=0` off; `emit/mod.rs` `WideForm`). The other fork does the
  same for this shape (`driver_loop`, 3bcc96f, codec_d). Translated, validated and made
  (`warm --these`); not dispatched with the title. Its loops end at 4,096 rounds,
  where the console waits up to 65,536.
- **Seven were refused with E_INVALIDARG**: all seven went to the driver at
  `WaveSize(64)` (`VICTORY_WAVE_WHY=1`), which a 32-lane card refuses; 28 of the title's
  2,763 compute containers were so. Now such a program is refused at translation
  ("a wave of 64 lanes on a host of 32-lane waves", after 3bcc96f), and descriptors
  loaded inside a skip are traced for the lanes that use them (`resource::with_guards`,
  `VICTORY_WAVE_GUARDS=0` as before), which gives 2da4beb386509b77 an exact form of
  32-lane waves: made by default. `VICTORY_WAVE_WIDE=2` gives the wave-wide form to the
  programs that would keep 64 lanes: 369c, 5dc3, 6f22, 926c made too; 02384a (groups of
  128) and 6b82 (1,024) still not. Off by default: the other fork reports that form of
  5dc3 and 6f22 about 15 ms of card time a frame and dark tiles of open water, and
  leaves them out (`make.rs` `water_light_left_out`, 672442b, f149e26). Across all
  2,763: 2,736 emitted at the defaults, 2,757 with `=2`.
- **Two crashed the driver's compiler** (shaders 1c02f8131c508c75, fc0dcb1f5312423f):
  null-pointer faults in `[world-1127]`, among five compute pipelines refused with
  E_OUTOFMEMORY in the same six seconds. The compiler ran out of memory in the title's
  process; made alone, both compile (16 s each) and validate. `victory warm` now retries
  an entry that only a run put in `warm-bad.txt`, in a child process, and marks it
  made (`pipeline/known.rs`, `apps/victory/src/warm.rs`).
- **Thread ids in groups of more than one dimension** (after 854f57f, 2dc3df1,
  regiumlepidi): measured here, the old rounding gives 32 of 64 threads in a 32 x 2
  group and 64 of 128 in 64 x 2 and 32 x 4; right in 8 x 8, 16 x 4, 16 x 16 and the
  1-D groups tried. Such groups now take their threads from an LDS counter
  (`VICTORY_THREAD_TICKET=0` as before). Three of the title's programs change, all
  8 x 8, where the rounding was right: robustness, not the cracking.

Not done: the other fork's pair meetings (4f49709, 89cfae2), about 600 lines in code that
has diverged, for 02384a alone.

## Device method 0x1c8: pipelines the title goes without

`[probe-1128]`: run `20261128-001252-probe1c8` launched by the lead, with
`VICTORY_PIPELINE_PROBE` (the first 8 calls of 0x1c8 and of 0x218 written to
`F:\Dev\victory-data\probes\1c8`, outside the repo). In `warm60` the title called
0x1c8 16,384 times or more in the first 2 s of loading and every call failed (E_NOTIMPL,
`device.rs`); the title then goes without that pipeline, silently. Its draws never
reach the layer, so they are not in any "dropped" count. On AMD it fails the same way.
It is the likeliest cause of the missing people and still faces the user reported; not
shown yet.

What the call is, from the title's code and the probe:
- Called from a job callback (title `0x1424774c0`) queued by `0x1424772f0`, as
  `(device, description, iid, out)`. The job walks every node of a hash multimap with
  one key and makes a pipeline from each node's description at node+0x40: a table filled
  earlier, most likely from a pipeline cache loaded at start.
- The description: our `RootSignature` (its words in the log are our vtable, refs, a
  0x70-byte blob), then six (pointer, size) pairs, then zeros (0x68 bytes):
  packed register state (piece 0, 0x17c-0x18c B); vertex input signature (piece 1, holds
  `POSITION`); GFX10 code in GPU memory and a resource table for each of two stages
  (pieces 2+3, 4+5; 32-byte entries of type 0x41/0x42). Pairs 3-4 are zero in 3 of 8
  calls: an absent stage, not fewer pairs.
- **The code is not in the title's shader containers.** Of 26,794 native programs in the
  26,599 containers of content files under 2 GiB, none starts with a probed piece's first
  32 bytes; 16-byte windows of distinct dwords from 13 code pieces (1,365 windows) found
  one partial hit (9 of 36 windows of one piece, in `PS_BlitColour`). So 0x1c8 cannot be
  answered with the pipeline 0x50 would make for a known container.
- Nor are the bytes stored as they are: piece 1's first 48 bytes are in no archive, the
  executable or the title's storage (all 125 GB read). They come through DirectStorage,
  which the title opened every archive with half a second before the first call:
  compressed in a request.

So writing 0x1c8 means decoding the register block (blend, depth, raster, target
formats), the input signature and the resource tables, and translating raw GFX10 code
from them instead of from a container's records. Not started; days of work, each part
checked only by a run.

### 0x1c8 written, behind `VICTORY_PIPELINE_1C8=1` (not run with the title yet)

`[1c8-1128]`: no run of the title. The eight probed calls of `[probe-1128]` read by a
scratch tool (outside the repo) through the layer's decoder
(`crates/victory-gpu/src/pipeline/precompiled`) and `victory_shader::emit::translate`,
2026-11-28 08:40 NZST; commit 4eb6cfd with the day's changes and this work, uncommitted;
no switches. The stream state compared against is the pipeline book of the earlier runs
(`known-pipelines.bin`).

What the description is (the layouts are in the module notes of
`pipeline/precompiled/state.rs` and `stage.rs`):
- Piece 0 is the state as values of the console GPU's registers, 0x17c bytes, and 8 more
  with a pixel stage. 26 words are read as registers, matched by their values across the
  eight calls (shader resources, the pixel inputs, the export formats, clip, cull, depth
  and stencil, target masks, blend, binning), and three more with a pixel stage, for
  its interpolants. Piece 1 names what the PC description names by number: target and
  depth formats, the topology type, the sample mask, the input layout. Pieces 2 and 3
  are the pixel stage, 4 and 5 the vertex stage: code, and the resources it reads (the
  records are a container program's used-resource entries, field for field), ending in
  the shader's 16-byte hash.
- **Correction to the above: the shader of every probed stage is in the containers; its
  code is not.** Each of the 13 probed code pieces has exactly one program in the title's
  shader archive that begins with the same 24 bytes (the hash, in two `v_nop`s). The
  code after it differs because it is compiled again for the pipeline: the vertex
  program fetches its vertices itself (a table of buffer descriptors in `s[0:1]`, the
  first vertex in `s2`) where the container's calls a fetch routine, and the pixel
  program exports in the target's export format (two 16-bit floats a dword) where the
  container's has a patch for each format. The earlier search looked for 32 bytes and
  for windows of code, and so missed it.
- For 5 of the 8 calls (2, 3, 4, 6, 7) the book has a stream pipeline of exactly the same
  shaders whose state is the decoded one in every field that changes what is drawn:
  blend and write masks, cull mode and winding, depth clip, depth and stencil, topology,
  target and depth formats, the input layout with its offsets worked out, and no depth
  bias, alpha to coverage or multisampling. Call 5's nearest (of 11) differs in having
  no depth buffer and nothing else; call 8's one is another pipeline (triangles, nothing
  culled); call 1 has none.

What the layer does with it: each stage becomes a container of our own (the program
with its fetch rewritten into vertex inputs and its packed exports unpacked, in the
form `victory_shader::native` reads, with signatures), and the state a `GraphicsState`;
both go the way a stream's do. Nothing in `victory-shader` changed, so the translator's
fingerprint and the shader cache are as they were.

Offline, all 8 probed calls come out as containers that translate, and each of the 13
stages binds what its container twin binds (the same user-data dwords, static samplers
and root views). That is all that is shown: **no pixel of such a pipeline has been drawn**.
Every probed call is a screen blit or an immediate-mode draw; none is a pipeline of the
world. What a world pipeline holds that these do not (more than three interpolants, a
pixel program that discards or writes depth, skinned or instanced vertex fetches, integer
targets, depth bias, alpha to coverage) is refused, counted by kind, and with
`VICTORY_PIPELINE_PROBE` the first call of each kind is written out (`1c8-1001-desc.bin`
and its pieces, then 1002 and so on; a kind is a reason and where it was met):
the first run's log says which kinds matter, in the lines "a precompiled pipeline that is
not understood" and "precompiled pipelines so far".

What is not understood is held to the first description of the run. Every other word of
pieces 0 and 1, every bit of a decoded word that no field read covers, and the two
header fields of a program's metadata whose meaning is not known must hold what the
first description that got that far held there: the ones with a pixel stage and the ones
without each have their own first, and so do vertex and pixel programs. One that differs
is refused by the offset of the word. No value read out of a description is in the
source (an earlier draft had the probed words as a table; the asset policy forbids
that), and the tests make their own first description. The price: the first description
is taken on trust. If it sets something the layer does not decode, those that set it too
are made without it and all others refused. The line "what is not understood of a
description is held to the first one's" gives a short hash of what was learned, by which
two runs can be told to have learned the same.

What the host state leaves at its default is what the title's streams never set: of the
85,826 stream pipelines with a state in the book, none has a strip cut value, alpha to
coverage, multisampling, a logic operation or a fill mode other than solid. 4,498 have a
depth bias, 116 conservative rasterization and 224 the depth bounds test; the first two
are not decoded (a block that differs from the run's first in any word not understood
is refused), the third is read from its bit of the depth register as AMD documents it,
which no probed call had set.

Not known: whether the block has room for a fourth interpolant (one size was seen);
which word holds depth bias, alpha to coverage or the sample count; what the words at
+0x170 are without a pixel stage; where the vertex stage's lane count is (64 is taken:
every twin is a 64-lane program).

An alternative that needs no translation of these programs: answer 0x1c8 with the
container that has the same hash (the twin), and take only the state from the
description. Not built: it needs every container indexed by its hash before the first
call, and the twin's stage data instead of the registers'.

AMD: the method fails there the same way and this path is shared; this PC cannot test it.

### 0x1c8 run with the title `[1c8-1128b]`

Scene run 03-1c8-20261128-140332 (unattended, frozen saves, the 13:50 build, the reuse
switches plus `VICTORY_PIPELINE_1C8=1`, probes to `probes\1c8-run1`): no crash; 32
pipelines made and 24,900 refused, of them 11,557 "no vertex stage" (likely mesh
pipelines), 5,972 "a register block of a size not seen (0x18c)", 3,834 "a pipeline
metadata word that differs from the first description's (0xc)", 1,206 at register word
0xf4, 1,104 "a resource of a root type not seen". People are drawn in the bar cutscene
with and without the switch (pictures of 03-1c8 and of the drive run of 13:56), so the
missing people the user saw are not in this cutscene. Next: a subagent extends the decoder
for the three largest kinds, offline from the probes, in its own worktree.

## The shader scan (reported, not checked here)

Reported by the agent `victory-lead` on 2026-11-27 from two runs of `victory shaders`,
the NVIDIA card named: over the first content folder, 555 s, and over the finished
download, 235 s with the cache made (see the content folder's fault below). Both
gave the same counts; the second read 94 files where the first read 90. Not
repeated by the writer of this file.

- 25,787 programs in the cache and 198 without a translation: 25,985, the total of
  the AMD study (`docs/findings.md`).
- Of the 198, 195 are geometry shaders, the AMD study's "unused geometry shaders",
  and 3 belong to an upscaler's library shipped beside the title, not to the title.
  Those 3 are refused for a lane mask exchanged where not every lane runs.
- So no program of the title's own is refused for its wave size on this card, as
  far as that scan saw (site 4). How many take each wave path is still not counted.
- The scan left out 16 files of more than 2 GiB each, by its own limit. The AMD
  study's scan had the same limit and the totals agree, so nothing is known to hide
  in them; a later build whose total falls short would be the reason to look.

## Faults found, and what they were

None of the title's yet: no run.

- **Both test commands failed as the tree was handed over** `[base-1127]`: the build
  and both clippy passes passed; the default features gave 1,063 passed, 1 failed,
  45 ignored, and all features 1,122 passed, 1 failed, 46 ignored. The one was in
  `xtask`:
  `switches::documented_switches_are_read` reported a switch the documents name and
  no Rust source reads, named in `CLAUDE.md` and `docs/agent-brief.md`. Both wrote
  the family of renderer port switches as their common prefix and a star, which the
  check reads as a switch of that shorter name. It was the wording, not the code.
  Both files now name one real switch of the family, and the test passes. Run again
  after that, all features one test at a time: 1,123 passed, none failed, 46
  ignored. The default features run again met the next fault instead.
  With every change of 2026-11-27 in the tree `[after-1127]`: the build and both
  clippy passes passed; default features 1,069 passed, 0 failed, 45 ignored; all
  features 1,128 passed, 0 failed, 46 ignored. (The default run is the one the next
  fault strikes now and then; this time it did not.)
- **The write-watch tests of `victory-gpu` fail now and then on this PC when the
  whole crate's tests run in parallel** `[flake-1127]`. Of 14 such runs (2 by
  `cargo test --workspace`, 12 of the test program by itself) 5 failed, each time in
  `watch`: once `port7_tests::no_write_is_lost_with_port_7` ("round 215, page 1:
  145192 is not after 145195"), and in the others one or two of
  `tests::a_block_just_written_rests`, `a_write_is_reported_at_every_checked_view`,
  `a_write_opens_the_view_it_goes_through`,
  `what_is_put_in_beside_the_guards_is_told_at_every_view` and
  `what_the_kernel_writes_through_is_not_guarded_for_another_view` (a page told as
  written before the test wrote, or a view not opened). The same tests passed 20 of
  20 times with only the 48 `watch` tests running in parallel, the four port 7 tests
  40 of 40 times by themselves, and the whole crate 2 of 2 times one test at a time
  (all features). So it takes the other tests in the same process.

  **What it was** `[flake2-1127]`: the tests, not a write the title would lose. The
  journal's standing asking (`watch::ask_once`), the guards and the heaps' sync are
  one each for the process and are written for one submitting thread, which is what
  the title has. The tests are many submitters in one process: every test that
  submits lists stands an asking of its own and ends whichever stands.

  - Which tests: the port 7 test run beside one other module at a time, 12 runs
    each, failed 7 times beside `host`, 2 beside `resource` (which submits through
    `host`), and never beside `descriptor`, `shadow` or `pipeline` with `indirect`.
  - How a write is lost, read in `watch.rs` and not seen happen: a thread whose
    `ask_once` finds another thread's asking standing skips its first part, and its
    second part (`ask_rest`) takes the ranges that stand, adds its own and lets all
    of them stand under a new number. Ranges another thread ended meanwhile stand
    again, as if asked now. Whoever reads such a range is answered from the journal
    without the kernel being asked, and a write made since is not seen. It takes two
    threads inside `ask_once` at once.
  - **The title cannot have two** `[code]`, read at 4eb6cfd with the day's changes.
    There is one `Host` for the process (`static HOST`, `host.rs`). Outside tests,
    `ask_once` and `ask_once_end` are called only in `Host::submit` and in what only
    it calls (`settle_stale`, `HostList::run_deferred`), and `ask_ahead` and
    `ask_ahead_done` only from the refresh batch that `submit` makes and flushes.
    `submit` holds the host's submission lock from before the first of them to after
    the last. Nothing outside `victory-gpu` calls them (`pub(crate)`). In the tests
    the others are: helpers of `host`'s refresh tests and the `watch` tests, which
    call them directly, under locks of their own or none. So the lost write is the
    tests', and no run of the title needs it answered. It would become the title's
    the day a second thread submits or asks ahead outside that lock.
  - **So that the day is seen** (in every build, not in tests alone): `Host::submit`
    marks its thread while it holds the lock (`watch::in_submission`), and each of
    the four functions counts a call from a thread without the mark and warns of it
    at the first, second, fourth... ("the standing asking used outside a
    submission"). Nothing else changes; the call goes on. In a run of the title the
    warning is not expected at all: one would mean the reading above is wrong, or
    no longer true. Checked in the tests with a printout since removed: the lists
    the `resource`, `pipeline`, `indirect` and `texture` tests submit through the
    host stood and ended their askings inside the mark, and the only callers
    outside it were the tests named above, which call the functions themselves.
    An assertion was asked for and not made: the build that runs the title
    (`diag`) has no debug assertions, and in the tests' build it would fail the
    tests that call directly.
  - Changed, in tests only (`#[cfg(test)]`, nothing of it is compiled otherwise):
    the port 7 test holds the standing asking alone, and whoever else stands or ends
    one waits for it (`watch::standing_in_test`); and the `watch` tests' helper that
    maps two views tells the guards of the fresh addresses first, as the runtime
    does and as the helpers of `host`, `land` and `shadow` already did; and that
    helper maps its views holding off every change of mapping
    (`title_memory_reading`), for the third cause below.
  - **The third cause, shown** `[flake3-1127]`: a test's fresh memory given an
    address another test had just let go of inside a change of mapping
    (`title_memory_remapping`). The guards leave a block alone while a change of
    mapping that took it is under way (`Guards::changing`, `left_alone`), so the
    fresh view there was never guarded and every asking told its page as written:
    "nothing written yet" failed, or a view was not opened. A printout in
    `left_alone`, since removed, caught 3 failing runs in 21, of three different
    view tests, and in each the failing test's own block was under another
    thread's change of mapping, and in none under a kernel write. Mapping the two
    views while holding off changes of mapping keeps such an address from being
    given to the helper before the change that freed it is done.
  - Measured, the whole crate's tests in parallel, default features. With and
    without the first change, turn about, 16 runs each: 2 failed with it, 7 without;
    the port 7 test failed in 4 of the 7 and in none with it. With the first two
    changes: the view tests failed in 7 of 67 runs, and
    `unchanged_ranges_are_known` in 1. With all three: **36 of 36 passed**
    (22:28 to 22:38, the printout still compiled in, as `eprintln!` only). Beside
    `host` alone with the first change: 14 of 14 (5 of 12 before).

  **Not closed, and not seen since the third change.** Each was seen once or twice
  before it; 36 runs are too few to call any of them gone:
  - `host::refresh_tests::unchanged_ranges_are_known` (1 of the last 20 runs: a
    write "at its end" not seen). This is the lost write above: the test stands
    askings of its own, outside the submission lock, beside other tests'
    submissions, which the title cannot do. It asks again where it expects "nothing
    new" and cannot where it expects a write. A fault of the test's, not a flake of
    the code under it; the change only keeps such tests off the port 7 test.
  - `descriptor::tests::records_copied_as_bytes_are_made_at_the_next_sync` (2 of 12
    runs with the first change; in none of the 36 other runs with it, nor of the 30
    without). `sync_heaps` goes over
    every heap of the process, so another test's submission can take this test's
    write first. Read, not shown.
  - `watch::tests::what_the_title_puts_in_beside_a_guard_is_told` does not end:
    seen twice (once before any change, once with the first), the test turning for
    ever in its own loop, which takes "cannot" for another test's change of mapping
    and tries again. `cargo test` then hangs. Its loop waits on the same changes
    of mapping as the third cause; whether it was that is not shown. (An earlier
    printout for the third cause, over 10 runs that all passed, found nothing; it
    was the failing runs that showed it.)
  - Under another program's load the port 7 test of the journal's parts
    (`a_fresh_number_sees_every_lower_note_and_nobody_deadlocks`) ran into its own
    60 s limit in 5 runs of 5 while the shader scan of another agent used every
    core, and once before that scan, for a reason not known. With the PC to itself
    the same runs took 17 to 21 s and passed 10 of 10. A limit of time, not a
    deadlock found.

  So the default command can be trusted again on this PC as far as 36 runs go;
  `-- --test-threads=1` stays the way to run the crate's tests where the answer
  must be the same every time. What would close the rest for certain is one
  submitter at a time among the tests, a larger change to how the tests share the
  process, not made. `docs/findings.md` has a rare lost write of the same kind on AMD
  (6 of 200 runs) as found and closed; whether that was this is not known.

  After these changes `[after2-1127]`: the build and both clippy passes passed;
  default features 1,069 passed, 0 failed, 45 ignored; all features 1,128 passed, 0
  failed, 46 ignored; the asset policy passed.

- **The first run crashed: the host's commit was short of what the console
  promises** `[record-1127]`. 8 s in, before a frame, `XMemAllocDefault` asked the
  host heap for 30 MB and got null; the title wrote at null + 0x10 and the process
  ended on that access violation. The Series X profile promises the title 13,824 MiB
  (10 GiB + 3.5 GiB, `console.rs`). The machine had a commit limit of about 77 GB
  and about 10 GB free, read by the lead after the crash, not during it.
  - **My test run was beside it.** `cargo test --workspace` ran from 22:39:41 to
    22:47:40, with the title started at 22:42:45. Those tests run in parallel, make
    D3D12 devices and sections and hold commit; how much at that moment is not
    known. The run's figures would not have been clean in any case. Since then
    `run.ps1` refuses to start while `cargo` or `rustc` runs and holds
    `F:\Dev\victory-data\busy.lock` for the length of a run (the lead's change,
    reported); builds and tests here check for that file first.
  - **The cause was one file away from where the user looks.** `crashes.log` had the
    access violation only; the out-of-memory line was in the log. Now a null from the
    host heap writes to `crashes.log` the request, the system's commit and whether the
    commit limit is the reason (less free than the request and 256 MiB), with what to
    do (`xmem.rs`, `heap_refused_message`), as the `VirtualAlloc` path already did.
    And a run with `--execute` says at start when free commit is less than the
    console's title memory (`budget_warning`, `run.rs`): a warning, not a refusal,
    which does not count the layer's own memory. Tested on made-up figures, this
    crash's among them; no run has been through either.
  - Series S promises 7,776 MiB and is the profile of the AMD reference's table.

- **The content folder was incomplete while it looked whole** (reported by the
  agent `victory-lead` on 2026-11-27, which made the folder; not checked by the
  writer of this file). The folder first used was a set of hard links made while the
  download still ran. A hard link stays with the file it was made to: where the
  downloader replaced a file instead of writing into it, the link kept the old,
  shorter one. Against the finished download, 4 files were missing and 9 were cut
  short, every archive still beginning with its magic. Nothing in the layer would
  have said so: a first run would have been of an incomplete package. `game_dir` now
  names the finished download itself. The shader archive and the executable are the
  same bytes in both (SHA-256 compared by the lead), so the executable's figures
  above and the shader cache stand. **The rule: a set of links made over files
  that are still being written keeps the old files and looks healthy. Do not make
  one; and what tells a whole copy from a stale one is a hash against the source.**
  The first check read the archives' first bytes and the folder's size, and passed.

- **A test that asks what the title cannot do**:
  `host::refresh_tests::unchanged_ranges_are_known` (`[flake2-1127]`, above). It
  stands askings of its own outside the submission lock, so it can meet another
  test's submission, and it expects a write to be seen that such a meeting loses. It
  failed once in 20 runs for that. The fault is the test's: `watch` is right for one
  submitter, which is all the title has. Do not change `watch` to satisfy it; give
  the test the submission lock, or the mark and a lock of the tests' own.

- **The metrics scripts would have misread the first run.** Found with made-up logs
  on 2026-11-27, before any run, and fixed in `scripts/metrics`. The log is coloured
  even in a file (13 of 13 lines of the log of `[exe-1127]`), and with the colour
  codes in place the adapter line and every warning went unmatched (0 of 4 warnings
  classed, 4 of 4 with the codes stripped). And the mail called every run that could
  be compared "worse": the check for a failed gate also matched the line every
  comparison prints, while the failed gate's own line was not captured.

## `VICTORY_PLACED_ORDER=1`: the card waits go, the frame does not follow

A/B on the long sunroom path, the 14:18 build (world frames of 500+ draws, about 35 each):

| run | switch | p50 ms | min | p95 | preparing | submitting thread waiting for the card |
|---|---|---|---|---|---|---|
| reuse3 (13:50 build) | - | 98.8 | 76.6 | 126.2 | 71 | 13.0 |
| reuse4 | - | 103.6 | 80.9 | 126.8 | 74 | 16.5 |
| reuse5 | - | 104.5 | 82.0 | 151.0 | 80 | 46.7 |
| placed | on | 111.4 | 81.7 | 140.9 | 88 | 1.7 |
| placed2 | on | 96.5 | 60.2 | 114.3 | 72 | 3.2 |

The switch does what it says (the waits for flights where a copy at its place in a list
writes what it reads, 13 to 47 ms, go to 2 or 3 ms), but the frame is the same within the
spread of two runs alike (about 15 ms). So that wait was not what the frame stood on. Left off;
a profile of the fast path (13-fastprof) is next.

## The builder with the title held to its frame (`[bvhsync-1128]`)

Neon-helper-xhigh's diagnostic: `VICTORY_BVH_BUILDER=1 VICTORY_BVH_SIZES_WAIT=1 VICTORY_SUBMIT_FRAMES=0
VICTORY_BVH_TRACE=1`, fast sunroom path. At `06-blocks30` against `15-fastA` (no builder) the black
speckled partition, the blocky dark sink and toilet and the dark pole are clean; the orange rectangles
of sun on the back wall are in both (perhaps real light through the window). Memory: 109.9 pages a
frame with no copy, 2.4 turned down (bvh3: 287.9 and 234.9), the 2,048 fault pages all used. World
frames p50 128.5 ms (min 114.9, p95 163.2) against 101-107 without the builder: the builder and the
wait cost about 20-25 ms. Neon is reading the trace (3,806 copies with no size known, 155 with one) to
pick the fix that keeps the picture without holding the whole frame.

## What a frame waits for: the first timeline (`[fastprof2-1128]`)

5 frames at 228 s, fast sunroom path, 102.8 ms a frame (`probes	imeline-fastprof2.txt`). The
critical path, per frame: the title's own threads 23312 and 23764 running outside our spans 25.7 and
13.6 ms; the card running submissions 17.2 (96.9 ms in one frame, 33 in another); woken and not yet
running 5.8; Sleep 4.5; bytes under flights' writes 3.4; a copy's refresh 2.9; a job for another
thread 2.8; copies in the card's memory 4.7 in three parts; the lists' steps 1.7; landing 1.7. One
frame had 50 ms of a landing thread outside our spans.

So the submitting thread is not the one jam the frame lines suggested: it is about 18 ms of the path.
The title's threads are the largest part. In the stack profile (100-220 s) thread 23312 is 29 % in the
title's own code and the rest in `WaitForSingleObjectEx` (on title events set by other title threads)
and `SleepEx`. Five frames are few: a 20-frame timeline (19-tl20) and a run where none of our
threads asks for the fast cores (20-cores0, `VICTORY_FAST_CORES=0`) are queued.

### 20 frames (`[tl20-1128]`): the card is the wall

20 frames at 200 s, 109.6 ms a frame. The critical path per frame: the card running submissions
60.4 ms, the card between submissions 2.8; the title's threads 7.4 + 4.0 (the 5-frame figure of ~40
was not typical); woken and not running 4.3; ours a dozen items of 1-3 ms. The card's submissions
cover 88 % of the time (2,205 of 2,503 ms); 57 of 376 run over 15 ms, 1,402 ms together, about three
a frame, 70 ms a frame. On the RX 7900 XTX the card was about 41 ms busy in a 55 ms frame
(findings.md). What runs in those three is the next question (sol-helper, question E).

### `VICTORY_FAST_CORES=0` (`[cores0-1128]`): nothing

World p50 110.4 ms (min 83.0, p95 153.1) against tl20's 115.0 (101.5, 186.6), within the spread of
two runs alike. Its 20-frame timeline: 106.5 ms a frame, the card 68.2 ms of the path, the title's
threads 8.0 + 3.2. Where our threads run does not matter while the card is the wall. Left at 2.

### What the card runs (`[gputime-1128]`, `VICTORY_GPU_TIMING=1`)

sol-helper's scout. Timing waits on every list (late mode off), so the frame is 242 ms and the parts
do not overlap; read the shares, not the sum. Per frame, from sending to the signal: 100.8 ms in 315
lists. The title's lists 90.6 ms in 230: their own commands 68.3, the rest 22.3 (barriers, what of ours
is recorded among them, the sending; at least 36 us a list, 11.3 ms a frame, is the timing's own
floor). Ours: preludes (refreshes of copies) 8.3 ms in 72, compares of copies on the card 1.9 ms in 12,
steps on the card 0. By command, 65.0 ms over 1,412 kinds: dispatch 24.6 ms in 3,431, indirect 20.8
in 5,579, mesh 15.0 in 1,067, indexed 2.9, draw 0.7. No one culprit: the largest kind is 7.8 ms (220
mesh draws of one pipeline), then single dispatches of 3.1, 2.7, 2.6 (one indexed draw), 2.4, 1.5,
1.2 ms, and a long tail under 1 ms.

So the card's time is mostly the title's own translated shaders, a little slow everywhere, not our
passes (about 10 ms). On the RX 7900 XTX the card was about 41 ms busy at the Series X profile; here
the title's commands alone take about 65 ms at Series S. The translator's output on NVIDIA is the lead
(wave64 on 32-lane waves, address arithmetic of buffers by address, bindless loads). 22-scale60
(render scale 0.6) tells whether it is pixel work.

### Render scale 0.6 (`[scale60-1128]`): no change

`VICTORY_RENDER_SCALE=0.6` (patched: "the title's own upscaler's render scale" 0.6, about 36 % of the
pixels): world p50 112.0 ms (min 100.3, p95 148.1) against 107-115. The card's time does not follow
the pixels. What does not shrink with them: the number of commands (about 10,000 a frame) and the
waits between them: 810 a frame for the title's barrier groups, each lowered to one wait for every
earlier shader write (`list.rs:2193`, the groups themselves not read), and 428 around 214 bounded
indirect commands. 23-nobarrier (`VICTORY_BARRIER_TEST=both`, timing only) measures what they cost.

### Without the waits (`[nobarrier-1128]`): little change

`VICTORY_BARRIER_TEST=both` (timing only: the 808 waits a frame for the title's barrier groups and those
around bounded indirect commands left out): world p50 106.4 ms (min 85.4, p95 115.7) against 107-115.
The waits are not what the card stands on.

### Next: windows on the card (`VICTORY_CARD_WINDOWS_MB`)

From the OSS study (VIctory-NVIDIA, GPL-3.0-or-later, `shadow.rs:496-518`, a default of 9 % of the
budget, at most 1,024 MB): on an RTX 4070 SUPER the six heaviest passes took 20-42 ms each while 5.7 GB
were read over the bus, and 0.2-0.4 ms with windows on the card (3 fps to 21-25). Ours defaults to 0
(`shadow.rs:470-475`); our logs show 4.4 GB of windows outside buffers. Queued: 24-win1024, 25-win1024b.

### Windows on the card (`[win1024-1128]`): the card lighter, a little faster

`VICTORY_CARD_WINDOWS_MB=1024`: host copies in the card's memory 294 (1,722 MB) against 47 (694 MB).
World p50 100.1 and 95.2 ms (min 82.9 and 79.3) in two runs, against 101-115 without. The card's idle
time a frame rose from 4-17 ms to 15-30 (busy 67-81 % against 84-96 %): about 15-20 ms came off the card,
but the submitting thread is then the wall, so the frame gained 5-15. droid-fable-expert's reading (two
walls of the same height) holds. Next: more windows (28-win4096) and the renderer ports (27-ports), which
take work off the submitting thread. BAR1 on this PC is 256 MiB: resizable BAR is off.

### The renderer ports on NVIDIA (`[ports-1128]`): the CPU lighter, the frame twice as long

`VICTORY_PORT_CONSTANTS=1 VICTORY_PORT_DESCRIPTORS=1 VICTORY_PORT_GUARD=1 VICTORY_PORT_JOURNAL=1` (droid-fable-expert's
rank 1a; measured only on AMD before). Port 1 placed the title's 185 MB heap in place. World p50 194.4 ms
(min 115.1, p95 207.7) against 107-115; preparing 44 ms against about 75; the card 91-95 % busy. As
droid-fable-expert warned: the heap in place is PC memory the card reads over the bus. Next: ports 2, 6
and 7 without port 1 (29-ports267).

### More windows, and ports 2, 6, 7 alone (`[win4096-1128]`, `[ports267-1128]`)

- 28-win4096 (`VICTORY_CARD_WINDOWS_MB=4096 VICTORY_CARD_BUFFERS_MIN_KB=64`): closed by the user on reaching the room;
  the window view reads 13.9 fps (world frames 69-76 ms) against 11.1-11.8 for runs with no speed switch
  (the research assistant's reading). One run; 31-win4096b repeats it.
- 29-ports267 (`VICTORY_PORT_DESCRIPTORS=1 VICTORY_PORT_GUARD=1 VICTORY_PORT_JOURNAL=1`, no port 1): room 11.08 fps
  (90.8 ms; world p50 91.6, preparing 68.7 against about 75); the card back at 87-93 % busy.
- 32-combo puts the two together.

### 0x1c8 with the extended decoder (`[1c8b-1128]`)

The subagent's readings merged (interpolant words, flat shading, metadata word 0xc, 16 stage pairs; tests
26 passed). Made 33, refused 24,576 at the end: 11,560 "a stage in the description's pairs past the sixth (a
mesh stage, likely)" (pair at +0xc0: the old 'no vertex stage' kind, now named), 4,770 "a resource of a
root type not seen", 3,982 and 2,826 register block words 0xf4 and 0x0. 342 probes in
`probesc8-run2` with all 16 pairs, so the mesh stages' bytes are there to decode. Room 11.3 fps. Note:
the OSS study found VIctory-NVIDIA refuses 0x1c8 altogether and still draws people at 26-30 fps, so the
missing people may not come from 0x1c8; that is to be checked before more decoding.

### win4096 three times, and the two together (`[win4096c-1128]`, `[combo-1128]`)

Room readings (enough.ps1, from 'blocks', first left out). Without a speed switch: 8.98-10.53 fps
(fastA, nobarrier, skip2, win1024, win1024b). `VICTORY_CARD_WINDOWS_MB=4096 VICTORY_CARD_BUFFERS_MIN_KB=64`:
13.74 fps (31-win4096c, 11 readings, 11-17, +-9.7 %), 11.28 (31-win4096b, 4 readings, +-27.5 %), the window
view of 28-win4096 13.9. Faster on average and less steady. 32-combo (the same plus ports 2, 6, 7): 14.12 fps,
71 ms, 13.3-14.9, +-8.4 %, picture as without (the known sun blocks). A/B/A/B against a same-hour
baseline queued (33 to 36).

### Cold, not the defaults; and what VIctory-NVIDIA turns on that we don't (`[defaults-1128]`, reading only)

37-defaults (the NVIDIA defaults, no switches) read 4 fps with a black picture: the 16:15 and 16:32 builds were
not warmed (`victory warm --used`), 1,325-1,402 pipelines were being made through the room, and draws without
a pipeline are dropped (the research assistant's reading). Not a measurement of the defaults; to be run again
warm. 38-reswatch crashed at start: the first `VICTORY_RESOURCE_WATCH` swapped our own memory in for the
title's block, and the title freed it through `XMemFree` (`XMemFreeDefault` read the missing header at
base-0x10, victory.exe+0x15c39c). Reworked: the watched block is now handed out and freed inside
`XMemAllocDefault`/`XMemFreeDefault` with its own header. Not built yet.

VIctory-NVIDIA (trustno1-coder, F:\Dev\gh-victory-nvidia at 8fc2254; README: RTX 5070 12 GB, Ryzen 7 9800X3D,
Series X, 2560x1440, DLSS Quality, release build: 26-30 fps in the opening rooms). Its launcher
(`scripts\play-foxhound.ps1`) turns on, beside what ours does:
- switches our code has but our launcher leaves off: `VICTORY_TEXTURE_POOL=1`, `VICTORY_RIPE_BLOCKS=0`,
  `VICTORY_TEXTURE_CATCHUP=0`, `VICTORY_TEXTURE_STAGE_MS=16`, `VICTORY_LEVELS_ON_DEMAND=0`,
  `VICTORY_SHOW_NEW_LATER=1`, `VICTORY_POOL_SMALL=0`, `VICTORY_SYNC_IN_PLACE=1`, `VICTORY_SPANS_QUICK=1`,
  `VICTORY_SYNC_FINE=1`, `VICTORY_PIPELINE_BOOK=1`, `VICTORY_CARD_BUFFERS_MIN_KB=64` (now our NVIDIA default),
  `VICTORY_WC_NO_BACK=1` with `_MIN_KB=1024` (ported here, not yet measured);
- switches only it has (named here without our prefix, since this tree does not read them): `HEAP_SYNC_FIRST=1`
  and `HEAP_SYNC_AT_SUBMIT=1` (the heaps' round begins earlier / at the title's submit; 2.7-5.8 ms a frame of
  waiting in their run), `SOFT_VIEWS=copies`, `EARLY_DEPTH=1`, `LEAVE_OUT=02384a60fda6f2d0,731a39171b568298`
  (by foxhound's own notes, the decal heap's defragmentation and the heat-haze and in-scattering pass; corrected
  29 Nov, this line first called them water light programs), `PRELUDE_UPLOADS=1`,
  `TABLED_REREAD=1`,
  `QUEUE_HOST_TEXTURES=0`.
It runs the release build; all our measurements are of `target\diag` (diagnostics counters on). Next, when the
PC is ours: a warm release run of ours against a warm diag run; then one run with the eleven switches we
already have; then, measured one at a time, ports of the heap-sync pair, early depth and the leave-out.

### Stuck status-line scripts, not the defaults (`[defaults3-1128]`, `[split-1128]`)

42-defaults (warm) read 3.8 fps, near black. From 16:24 to 18:03, thirteen PowerShell processes running the
Factory Droid status line (`~\.factory\statusline.ps1`) each held a core (about 5,000 CPU-seconds each); they
were stopped at 18:03 and the research assistant now stops any older than 90 s. The same build afterwards:
46-handset (defaults off, the five by hand) 13.62, 47-off (no defaults) 9.87, 48-defaults3 14.53, all with
right pictures. So 37 and 42 measured the machine, not the defaults. A second, unexplained slowdown of about
15 % for every setting from about 18:35 on (memory was not it: 22 GB of RAM free in fast and slow runs alike,
0 pages a second): read figures only against same-time references.

### `VICTORY_WC_NO_BACK` (`[wcnoback-1128]`, A/B 44/48, 50-53): +9 %, now an NVIDIA default

After VIctory-NVIDIA (trustno1-coder 50c15a1/2f81d0c), ported to `shadow.rs` (`gpu_writes`): shader writes into
card copies of 1 MiB and more of the title's write-combined memory (allocated with protection 0x400 through
`XMemAlloc`, recorded in `xmem.rs`) are not compared, fetched or merged back. Pairs, with against without:
16.33/14.53, 12.68/12.33, 15.14/13.20: the same way every time, means 13.91 against 12.77 for 50-53 (+9 %).
Copies in the card's memory about 3 ms less a frame, copying back 47 to 21 MB a frame. Pictures right. Added to
`NVIDIA_DEFAULTS` (`switch.rs`); `VICTORY_WC_NO_BACK=0` turns it off. Untested on AMD, where it stays off.

### The eleven switches of VIctory-NVIDIA's launcher (`[eleven-1128]`): nothing

45-eleven (the defaults + the eleven listed above) 14.47 against 48-defaults3 14.53. Dropped.

### Mesh launch (`[meshlaunch-1128]`, 49, 54 against 55): neutral on speed

fxceless's `VICTORY_MESH_LAUNCH`, ported by a subagent (`launch.rs`, `launch.hlsl` compiled by `build.rs` with
the Windows SDK's dxc to `as_6_6`): our amplification stage reads each indirect mesh record on the card and
bounds it there. 49 read 10.77 cold: its mesh pipelines (with our stage) were being made (38 to 5) through the
room; a warm before does not make them, the run does, and they are kept. Warm: 54 15.12 against 55-def 15.08 of
the same build. The card is not the wall now (about 45-54 % busy), so taking work off our thread onto the card
gains nothing yet. Pictures right. Left off; to be tried again when the submitting thread is faster.

### The structure builder and Fix 1b (`[bvh-1128]`, 56, 57): the fence did not act

Neon-helper-xhigh's Fix 1b (`VICTORY_BVH_SIZES_FENCE=1`: land the structure sizes on the size query's own fence
before the next submission). 57 (builder + fence + trace) logged once "size-query submission stood at an unmet
CPU wait; skipped wait to avoid deadlock" and never "landed structure sizes on flight fence"; pages with no
copy 202-276 a frame, as without. The sun blocks stay. 56 (builder, no fence) is not comparable: at 6.6 fps the
scripted turn and walk did not land and it measured the window, not the room. With the builder on, the card
timing reads 0.0 on the GPU in 57 (85-111 ms in 56): to be checked. Sent back to Neon.

### `VICTORY_RESOURCE_WATCH` (`[rw-1128]`, A/B 58-61): +9 %, now an NVIDIA default

droid-fable-expert's rank 2a, and opus-researcher's rank 1 independently (its `WATCH_OWN`, which aimed at the
same buffer): the title's blocks of 1 MiB and more from `XMemAllocDefault` get write-watched reservations
(`xmem.rs`, handed out and freed there with their own header). The buffer `+0x1412200` (21 MB, memory 0x20000)
was copied whole twice a frame (42 MB, 6.2 ms) and sent up whole (21 MB a frame); with the switch the whole
copy is gone and 0 MB goes up (it is still fetched, 21.5 MB). Pairs: 16.03/14.36, 15.40/14.53; means 15.72
against 14.45 (+9 %). Flights' writes about 3 ms less in both pairs. Pictures right. Added to `NVIDIA_DEFAULTS`
(read in victory-hle through `victory_gpu::setting_or_nvidia`); `VICTORY_RESOURCE_WATCH=0` turns it off.
Untested on AMD.

### Where the submitting thread's 55 ms go (opus-researcher, reading only)

Its reply is kept outside the repo. The thread works about 55 ms a
frame in about 16 preparings (29 submissions, 13 joined): refreshes 18.4 (42 flushes of 11,568 ranges, 10,008
known to copy nothing; their re-checks about 3-5 ms, each check wakes the wide threads under port 6), copies in
the card's memory 13.3, the lists' copies and fills 5.9 and the rest 5.4, asking the write watch 4.1, title bytes
under flights' writes 3.4, planning 2.6, sending 1.6. "Copying back" is the relay thread's, not this one's. Every
small fix together reaches about 43-46 ms; under 25 needs the preparing split into an unordered stage (other
threads, one submission ahead) and the ordered commit. Asked: a patch for remembered clean answers
(`VICTORY_CLEAN_MEMO`) and a design for the split in measurable slices. Free runs queued: `VICTORY_WIDE_SPIN`
50 and 200, `VICTORY_JOIN_PARTS=16`.

### The title's own threads: one does about 23 ms of its code a frame (`[fastprof2-1128]`, reading only)

The stack profile of 17-fastprof2 (`probes\profile-fastprof2.txt`, 1,848 rounds of phase 3, frames of about
103 ms), read again on 2026-11-28 at 20:00 NZST, samples by the module of their leaf:
- The thread that presents (23312) is in the title's code 28.7 % of its samples, and 25.9 % of them sit in
  one loop (`+0x4fb0be0` to `+0x4fb0c30`, under the frame loop at `+0x1209a0`): a spin-wait. Its work is
  2.8 % of a frame, about 3 ms; the rest is waiting.
- All the title's threads together: 0.82 threads' worth of title code, about 84 ms a frame over some
  ten threads.
- One thread (31828) does 22.5 % of a frame in title code, about 23 ms, with no single hot place, and
  waits in `ZwWaitForSingleObject` for most of the rest (1,214 of 1,848 samples).

For 120 real frames that thread's share must come down to 8 ms, beside ours and the card's. The console's
slower processor fits the same work in a 33 ms frame, so the title's code is likely slowed here. Three
suspects, none measured: the thread on an efficiency core (6 + 8 cores on the i5-13600K); our changes of
protection (374 blocks made read-only a frame, 14.7 ms, run 65-def) and the TLB flushes they cause on every
core of the process; 4 KiB pages where the console gives 64 KiB and 2 MiB.

Corrected by the next section: the loop is the title's frame throttle, a wait for the card, not work.

### What the frame waits for: the title's throttle, our submitting thread, then the card (`[bc-prof-1128]`, `[nsight-1128]`)

Run 84-bc-prof: develop-ee's 20:14 build (f01659b and the shared tree's changes), the NVIDIA defaults,
sunroom-fast, a stack profile from 92 to 117 s and a timeline of 20 frames at 100 s. 14.98 fps (68.9 ms, 12
readings, +-9.2 %); the timeline's frames 60.3 ms.

- **The chain.** Back through the frames, per frame: 19.8 ms on title thread 26012 (17.1 outside our spans),
  12.5 ms on the submitting thread, 4.95 ms woken and not yet running, 2.0 ms on the card.
- **What 26012 does.** Of its 354 samples: about 90 in the loop of the section above, 134 in `Sleep(0)`
  called from that loop, 87 in `ZwWaitForSingleObject`, about 20 elsewhere. The loop is the title's frame
  throttle: it keeps two frames in flight, and with two out it waits for the older one's 64-bit counter
  to reach its value (`monitorx`/`mwaitx`, our `pause`, then `Sleep(0)`, again). The counter is the card's
  fence for that frame, which we write when the frame's work has landed. So the chain's "title code" is a
  wait for the submitting thread and the card. The timeline cannot see who ends a wait on memory.
- **Core waits.** The 4.95 ms of "woken, not running" are mostly title threads: 34788 (mask `0x1f00`,
  waits of 20.5, 7.1 and 4.2 ms) and 20384 (`0xff`, 19.5 and 3.7 ms). `0x1f00` holds 11 title threads on
  logical processors 8 to 12, beside our own threads on the fast cores; processors 14 to 19 run nothing.
  Yet the masks A/B gave no measurable difference: 79-bc-affon (applied as asked, the default) 15.62 fps
  (64.3 ms, 6 readings, +-8.1 %), 80-bc-affoff (`VICTORY_TITLE_AFFINITY=0`) 14.98 fps (67.1 ms, 5
  readings, +-9.9 %).

Nsight Graphics 2026.4 GPU Trace, run nsight-20261128-204523: the same build, play.ps1's and run.ps1's
switches with `VICTORY_D3D12_ADAPTER=NVIDIA`, the save of sunroom-fast, 3 frames from 170 s (78.4, 81.5 and
75.4 ms under the trace), Top-Level Triage and the shader profiler. Per frame:

| the card | ms |
|---|---|
| drawing queue: submissions running | 34.2 |
| drawing queue: any action running | 30.0 |
| drawing queue: idle between submissions | 42.2, of it one gap of 22 to 39 ms |
| our copies on the drawing queue (`CopyBufferRegion` 93 lists of 698 copies, `CopyTextureRegion` 161) | 3.4 + 1.5 |
| copy queues | 2.6 |

The title's own actions, about 3,700 a frame (2,061 `Dispatch`, 1,020 `ExecuteIndirect` draws, 397
`ExecuteIndirect` dispatches, 157 `DispatchMesh`, 74 `DrawInstanced`), by length:

| length | a frame | ms |
|---|---|---|
| under 2 us | 2,499 | 0.96 |
| 2 to 10 us | 882 | 4.18 |
| 10 to 50 us | 270 | 5.66 |
| 50 to 200 us | 61 | 5.96 |
| 0.2 to 1 ms | 15 | 5.64 |
| over 1 ms | 1 | 2.40 |
| gaps under 1 ms between them | 776 | 6.56 |

Over the whole frame the SMs are nearly idle: warps active 2.6 % of peak, the FMA pipe about 1 %. The
asynchronous compute queue is active 94 % of the frame: that is `VICTORY_CARD_AWAKE`'s one group of 64
threads, as designed.

What it means for 120 frames: the card does about 25 ms of the title's work a frame and 5 of ours. Once the
submitting thread stops being the wall, that caps the frame near 30 ms [EST], so the card's work must
shrink about 3.5 times as well. Half of it is in some 77 passes of over 50 us. Next: what limits those
passes (the shader profiler in the same trace), and our copies off the drawing queue.

Tooling, for the next trace: ngfx must not get `--platform` (Qt takes it as its own option and waits in an
error box that no one sees); `--allocated-event-buffer-memory-kb` is at most 500,000. ngfx-mcp.exe reads a
trace over stdio with nothing configured: protocol 2026-07-28, each request's `_meta` carrying the protocol
version, client capabilities and client info.

### Windows the CPU fills in the card's memory, with resizable BAR on (`[bar-1128]`, A/B 90/91): about +6 %

Resizable BAR is on since the reboot of 22:00: nvidia-smi shows BAR1 at 16,384 MiB (it was 256), and the log
says `card memory the CPU maps supported=true` (D3D12 GPU upload heaps). `VICTORY_WINDOWS_BAR_MB=4096`
(existing code, never run on this PC) puts each window outside buffers in one buffer in the card's memory that
the CPU fills through the bus: no CPU side, nothing to take or send up. Build of 22:10 (f01659b and the
uncommitted tree), sunroom-fast, Series S, the NVIDIA defaults on.

- Frame: 19.33 fps (51.7 ms, readings 19.2 to 19.6) against 17.68 (56.7 ms, 16.5 to 18.3) in run 90. The same
  build's other default runs, 89b and 89d, gave 18.58 and 18.17 (readings 17.8 to 18.8). Every reading with
  the switch is above every default reading; against the three defaults' mean (55.2 ms) the frame is 3.5 ms
  (6 %) shorter. One pair, not repeated.
- The submitting thread, mean of eight per-frame lines: copies in the card's memory 10.1 ms against 11.9,
  flights' writes 2.2 against 2.7; the lists' steps the same (24.6 and 24.8).
- Sent up a frame: 24.0 MB in 10,534 ranges against 34.2 MB in 18,588. Copies with a card side 3,701 against
  4,326: about 625 windows are mapped instead.
- The PC's memory: 26.6 GB private against 30.3; 25.4 GB left to commit against 21.7.
- The card's idle time behind us is unchanged (22.4 against 22.8 ms a frame): the submitting thread is still
  the wall.
- The same kinds and counts of warnings, none about mapped windows. The picture matches run 89b's (run 90's
  own was hazier, with a square on the hair; that run had the switch off).

Without resizable BAR, `mapped_card_buffer` gives none and the window falls back to the card window
(`VICTORY_CARD_WINDOWS_MB`). Untested on AMD.

Added to `NVIDIA_DEFAULTS` (read in `shadow.rs` `window_mapped_most` through `switch::or_nvidia`);
`VICTORY_WINDOWS_BAR_MB=0` turns it off. 98 is the new default's first run.

### The card's barriers, measured on the card (`[bar-card-1128]`, runs 105, 106): not its wall

In the Nsight trace (`[nsight-1128]`, queue 0) there are 2,075 barriers a frame (3.1 ms of the card's
time), and 1,033 of the gaps between actions hold one (4.9 ms a frame). The title's barrier groups are each
lowered to one wait for every earlier shader write. `[nobarrier-1128]` had judged those waits by the
frame's p50 when the submitting thread was the wall. Here they are judged by the card's own time a frame:
the frame less the time nothing of ours was queued, means over the measuring window (build of 23:00,
sunroom-fast).

- Without the waits (`VICTORY_BARRIER_TEST=both`, timing only, run 105): 30.4 ms (62.9 - 32.5).
- Barrier calls joined (`VICTORY_JOIN_BARRIERS=1`, run 106): 27.7 ms (56.2 - 28.5).
- Defaults: 27.6, 29.8 and 29.6 ms (runs 98, 101, 103).

The card is no lighter without them, so a precise translation of the groups is not worth it now.

### What fills the card's frame (`[nsight2-1128]`, opus-innovator's, reading only)

One frame traced with GPU Trace at 23:18 on the build of 23:11 (defaults, BAR windows on, sunroom save,
170 s in). Nsight locks the card's clocks to base, so every time here is longer than in a run. Nothing was
demoted (12,235 of 14,482 MiB). The first trace, at 20:48, kept its counters and warp samples only for its
first 43 ms ("sampling data was dropped due to excessive bandwidth usage"). So this one traces one frame,
with a 5,000 kB hardware-event buffer (`tools-bc\nsight-trace2.ps1`). Its 193 counter samples (369 µs each)
and 5.3 million warp samples cover the whole frame.

- The frame spans 70.6 ms. Some action runs for 31.6 ms; for 39.1 ms nothing runs: the card waits for us,
  as the runs say.
- By pipeline name, the title's passes take about 26 ms (compute 15.2, mesh 7.9, vertex 1.8, other 1.2).
  Ours take about 5.4 ms: copies 3.6 (buffers 1.97 ms in 281 regions, textures 1.58), the card compare
  0.89, the argument clamp 0.84.
- Over the frame: SM throughput 5.8 %, compute warps 5.7 % of the slots, VRAM bandwidth 2.3 %.
- The largest pass, 3.66 ms, is a title compute pass of int8 dot products over raw buffers whose groups
  wait for each other. It holds 19.8 % of the frame's warp samples, 87 % of them stalled on long
  scoreboard, at one load: the console code's GLC load in a loop, globally coherent on the host
  (`lower.rs` `coherent`). It reads 6.8 MB and writes 11.9 MB over PCIe, where nearly every other pass
  moves almost nothing. So what it waits on very likely lies in the PC's memory, and each hand-off between
  its groups crosses the bus. Nsight does not name the resource.
- The next, 2.16 ms, is a title compute pass run indirectly. Warps fill 1.2 % of the slots, with no bus
  traffic: a few groups in short dependent chains (stalls on wait, short scoreboard and barrier).
- Our buffer copies run at 10 to 11 GB/s on a Gen5 x16 link, about 7 µs a region, so the cost is per
  copy, not the bus.

Windows outside buffers go to the card's memory (BAR or card windows) only while, with them, a fifth of the
budget stays free (`shadow.rs` `window_mapped_for`, `window_room_for`), and no room is kept for them.
Textures fill to nine tenths (`resource::room`), and title-buffer copies to 97 hundredths with room kept.
Once textures pass 80 %, every new window stays in the PC's memory. Run 107: windows 4,548 MB, 3,176 MB
of them BAR-mapped (cap 4,096); the card at 12,505 of 14,463 MB (86 %). A 24 GB card never reaches its
80 % line (about 19 GB) in this title.

### Port 1 with resizable BAR (`[barport1-1128]`, 89b/89c/89d): still the card's wall

opus-researcher predicted no change, since the card still reads the view heap from the PC's memory and
resizable BAR is about the CPU reaching the card's memory, not the reverse. It held. `VICTORY_PORT_CONSTANTS=1`
gave 7.07 fps (141 ms) against 18.53 and 18.17 for the default on the same build. The card is 88-92 % busy
(53-55 % for the default) and idle 10-12 ms behind the submitting thread (23.5). The submitting thread is
lighter with it: refreshes 10.6 ms against 14.4, copies in the card's memory 5.7 against 11.6. The repeat (89e)
was not run. The title's own heap cannot be a GPU upload heap: it must lie below 4 GiB, is shown at several
addresses, and the CPU reads it (list-node walks, port 2's heap sync). Our card copy of it could be.

The default with resizable BAR and nothing else changed: 18.53 and 18.17 fps (±3-7 %), against 16.3-18.8 in the
evening before the reboot. If BAR changed anything here, it was little.

### Sending beside the submitting thread (`[beside-1128]`, 75-78, 83a/83b, 83d-83g): banked

opus-researcher's `VICTORY_SEND_BESIDE=1`: a thread of its own records our lists and the list for copies in the
card's memory and sends them. It took 6.6-6.9 ms a frame off the submitting thread, with 0.8 ms of waits for it
and no hang or flicker. But the frame did not move: 17.77/16.65, 17.67/18.80, means 17.72 against 17.73. The
card's idle behind the submitter barely moved either. Its reading: the submitting thread's other work (refreshes,
planning, asking) grew by what was taken off it, 14 of our threads asking for the 12 fast logical CPUs.
`VICTORY_SEND_BESIDE_FAST=0` (the sending thread off the fast cores) gave 18.37 against 16.42 with the sending
thread on them (83b/83a), then 14.85 and 17.67 against 15.11 and 16.35 for the default (83d-83g): means 16.3
against 15.7, about +4 %, inside the evening's ±9 % a reading. Off, and kept for later; slice 3 of the split
(more parallel work on the same cores) is held for the same reason.

### Remembered clean answers (`[memo-1128]`, 83, 86-89): correct, and no faster

`VICTORY_CLEAN_MEMO=2` (the check mode) after opus-researcher's race fix: in all 112 frame lines, 0.0 remembered
that the full check did not give, and no WARN; 9,200-10,700 of 10,000-11,500 checks a frame were remembered.
`=1` answered 8,155 a frame from the memo, but refreshes stayed at 14.0-21.9 ms (13.0-16.8 for the default), and
the frame did not move: 15.7 and 17.0 against 17.3 and 16.68. The checks it removes ran on the wide threads
beside the ranges that copy; the flush's wall time is the write-watch asking ahead of it (one per flush, under
`Asking::hold_all`), the ranges that do copy (the 174 MB buffer's), and the waits for the wide threads. Off.
`VICTORY_ASK_EARLY` (tried in run cpu-2) and `VICTORY_ASK_ONCE` (on by default) already cover "fewer askings".

### Keeping lists' views (`[viewskeep-1128]`, 83c, `VICTORY_AB=30`): no gain

opus-researcher's `VICTORY_LIST_VIEWS_KEEP=1`: a recording thread keeps the buffer views of title buffers from
one list to the next while no buffer came or went. It works (lists begun with them kept 60-62 a frame, let go 4-8),
but only about 500 of 12,700 views a frame are taken from an earlier list: 10,100-10,400 are new each time,
likely views of memory the title hands out fresh for each use. Room phases, off against on: 62.0/62.0,
62.6/65.3, 52.7/54.3, 53.8/53.1 ms. Off, and dropped.

### Who sets off the guards (`[faultbook-1128]`, 89a, reading only)

The fault book (`VICTORY_FAULT_BOOK`, 3 books of 40 frames in the room), read by opus-researcher's script. Per
frame about 359 guard faults on the title's threads: 145 in the 174 MB buffer's view heap (13.9 ms of waiting
and holding), 66 elsewhere in the buffer (0.8 ms), 148 in guarded memory outside the log's regions (7.2 ms). In
the view heap 99.5 % of the faults are the allocation paths' writers (the allocators' list nodes, the runtime's
copy, port 2's stores, the inline copy); only 0.8 a frame are other code. The gate for an allocation journal over
the whole buffer (70 % of faults there, 10 % or less from other code) narrowly fails (59 %, 17 %). A journal
scoped to the view heap, hooking the three bump-allocator entry stubs, would cover its 13.9 ms:
`VICTORY_ALLOC_JOURNAL=2` (a check mode first) is being written.

### Touched copies only (`[touched-1128]`, opus-innovator's, 94/95): the thread lighter, the frame not yet

`VICTORY_CARD_TOUCHED=1`: `card_dirty` takes the copies touched since its last call from a list, instead of
walking all 4,300 about 15 times a frame. Averaged over each run's measuring window (28 and 43 lines): copies in
the card's memory 10.6 ms against 13.5, the one part the switch cuts. Every other part rose: the lists' steps
29.3 against 25.9, the write watch 4.8 against 4.4, planning 4.7 against 3.75, the thread 54.3 against 52.3. The
card idle behind the submitter was 28.5 against 26.8 ms, and the frame 16.6 fps (±9.8 %) against 18.0. The parts
the switch does not touch rose too, so it reads as a heavier stretch of the scene (sends swing from 9,000 to
30,000 ranges a frame in every run). The repeat on the build with BAR windows by default (98/99): 18.05 fps
with the switch against 18.97 (98 is the new default: 2,644 MB of windows in card memory the CPU maps). Two pairs
against it: off. opus-innovator's next is a cheaper variant (a plain load before the swap, lists per thread).

### Touched copies, second form (`[touched2-1128]`, 101/102): off

opus-innovator's cheaper variant (an atomic bitset of touched copies instead of a list) on the build with BAR
windows: 18.28 fps with it against 18.75 without. A third pair against: `VICTORY_CARD_TOUCHED=1` (now the bitset form)
stays off.

### The frame allocator journal (`[allocj-1128]`, opus-researcher's, 100, 104, 108): the check passes where it would act

`VICTORY_ALLOC_JOURNAL=2` (a check, off by default) patches the title's three bump-allocator entry stubs
(title+0x4d9d990, +0x555df00, +0x4e3cbf0) and, from 104, the chunk-node stores at +0x4e9b4e2. Each stub is
byte-checked before it is patched. The hooks note the pieces handed out in the 174 MB buffer's view heap, about
22,000 a frame (5.6 MB). The check compares what the journal says was written with what the guards and a full
64-byte comparison find:
- 100 (three stubs): the guards' first writes about 20 % late or missed; the allocator's chunk handoff was the
  writer.
- 104 (with the chunk nodes): 1.8-3.2 % late or missed; the writers left were ours (`descriptor::record` and
  `descriptor::copy_simple`, the title's view creation and copies into the heap), a free-list push of a fixed
  pool (title+0x4fb05b8, never in an allocator's piece) and per-thread lists (title+0x325b…, +0x399ca0).
- 108 (ours noted directly, about 10,500 writes a frame; the check split by the allocator's blocks): 432 of the
  heap's 608 blocks are the allocator's. In them, missed 0.00 in all three last lines, for the guards' first
  writes (about 147 a frame) and for the 64-byte pieces (about 61,000); late 0.3-0.9 % and 0.17-0.35 %.
No crash in any of the three; fps 17.4, 16.7 (not judged in a check). 109 (`-5b`) counts what `=1` would not
tell with each `VICTORY_ALLOC_JOURNAL_KEEP`: in the allocator's blocks 217-322 changed pieces a frame with 1,
39-53 with 2, 0.00 with 4 (the per-thread lists, written a few askings after their piece was handed out).

The pair (110 `=1` with KEEP=4, 111 the default, same build): 16.15 fps against 17.0. The guards' first writes in
the allocator's blocks fell from about 147 a frame to 0, and guard faults from about 355 to 205; but the
journal's 46.8 askings a frame tell 5,931 4 KiB parts written (23 MB), the watch's time rose from about 10.5 to
18-24 ms, and the submitting thread's total from 51.7 to 59.6 ms (lists 34.0 against 27.5, flights 6.0
against 2.9). The shots match the defaults. The cost moved from the title's threads to ours: off. Next: note the
lists' pieces exactly so KEEP can be 1, or keep a set of written blocks at note time instead of scanning.

### Where the CPU goes (`[defcpu-1128]`, opus-innovator's, 103, reading only)

In the room window, all 20 logical processors average 67.5 % busy; the performance cores 68-86 % at about
4,915 MHz (full turbo), the efficient cores 53-66 %. So not saturated, but both halves of a performance core
are busy about three quarters of the time and often share it, which fits the same work running about 10 %
slower when more of it overlaps. victory.exe uses about 10.6 processors: the title's 40 threads 4.2, our list
workers 3.6, the submitting thread 0.72 (busy 72 % of the frame). About a third of the title threads' running
time is its frame throttle spinning while it waits for us (Sleep(0) and a pause loop; a Ryzen waits in mwaitx
instead). Page faults are not ours: 4,300 a second of the system's 120,000 (run 107).

### The sun in square blocks (`[sunblocks-1128]`, reading and one offline translation)

Read from the shots: the edges fall on an 8-pixel grid of the 1280x720 picture, the size of the sun shadows'
tiles; there are lit tiles inside shadow and dark ones inside sun, with the structure builder and without, and
with every size fix above. Two programs are dropped every frame on this card in all runs, builder on or off:
`02384a60fda6f2d0` (the decal heap's defragmentation, by foxhound's naming; not a water light program) and `369cbe906ea72764`, both refused as "a wave of 64 lanes on a
host of 32-lane waves"; four more now and then. Translating the 64-lane shadow programs offline as for a
32-lane host (`VICTORY_HOST_WAVE=32`, `VICTORY_WAVE_WHY=1`): Denoise, ShadowRevealTiles and its first form,
MinMaxDilate5x5, ShadowTileClassify and ShadowTileBalanceRTCost translate in their first form, not the
approximate one, so a half-tile result from that is ruled out. The lead left: cross-lane reads right after a
per-lane loop (in the mask generator, the ray trace and the two tile-cost programs). On NVIDIA, lanes that
leave a loop early can run on as their own wave, so a ballot or first-lane read behind the loop sees part of the
wave. VIctory-NVIDIA found that in its water tiles ("dark rectangles") and fixed it with its `LOOPS_WAVE`
and `LDS_FIRST_INIT` switches (its commit 64d4931), which this tree does not have. They are being ported behind
switches, off by default and acting only on 32-lane hosts, with the 64-lane refusals beside them.

Later reading (`[sunblocks-1129]`, a subagent of opus-worker's; no game run). The loop lead is closed by `[w64port-1129]`,
and the 8-pixel grid is now placed:
- **Each block is one tile and one decision [code].**
  - The two checkerboard programs, the mask generator `5cf00dc39042edaf` and the ray trace `559d9f0184e15fe3`, are
    32-lane programs working on 8x8-pixel tiles.
  - One thread per tile makes the tile's decision for each light. It compares the tile's variance with a threshold
    read from a small counter buffer, and checks whether the trace list (sized by a constant) is full.
  - The tile is then either filled with its average or put on the trace list. The decision goes through group memory
    to every thread of the tile.
  - So one wrong decision, or one wrong traced result, makes one wrong 8x8 block [guess].
- **Lanes reading the decision too early is ruled out [measured].** Seven probe programs ran on the 5070 Ti, with
  the store before the read exactly as the translation emits it: a writer after an atomic, wave ops in the branch,
  a slow writer in lane 31, and a ballot before the read. There were 0 stale reads in 32 lanes over thousands of
  rounds.
- **The translation is 1:1 [code].**
  - These two programs translate as wave 32, one host wave per group, so none of the 64-lane machinery touches them.
  - The 64-lane tile programs (`f11c3ddeaeb7d602`, `0ea6fac38d096770`) have barriers around their group memory.
  - `VICTORY_LOOPS_WAVE=2` does change both checkerboard programs' translations offline, so 126 ran altered ones and
    the blocks stayed.
- **Untested inputs [guess].** The per-frame clear program `e22a5d3d6857a2f5` sets the threshold from last frame's use
  of the trace list. It reads and writes the counters through a float-typed view, while the mask generator updates
  them with integer atomics. That holds only if the card passes the bits through unchanged, as lower.rs assumes.
- **[bvhsync-1128] already narrowed it:** right structure sizes cleaned the sink, the toilet and the pole, and left the
  far-wall rectangles.
- **154 skipped `559d9f0184e15fe3` [measured].** The log shows it dropped once a frame. The blocks shot matches 125's:
  the far-wall rectangles, the sink, the window light and the blocks on the inmate are all the same. So the traced
  results are not what makes the blocks. Taking the tracer away changes nothing visible, which fits a trace list that
  is never used, with every tile filled with its average [guess]. That points back at the threshold and list-size
  inputs, the counters above among them.
- **The counters read in the room (159, 162; `VICTORY_PEEK_UAV`) [measured].** Each frame runs the clear, the arguments
  program, the mask generator, the arguments program again, then the ray trace (indirect).
  - The mask generator does put tiles on the trace list: entry 4 reaches 0x72 to 0x1170 a frame.
  - The arguments program then writes that count into one arguments buffer (u50).
  - The ray trace's indirect dispatch reads its arguments from another, the slot after the counters (u51). It is 0 in
    every frame sampled, before and after the host's clamp.
  - So the trace never runs a group, and every tile keeps its fill: the blocks, and why skipping it (154) changed
    nothing. The threshold of 0 is legal (the clear only raises it when the list runs near full).
  - It is the title's design [code]. The ray trace reads list 2 (u49 records, counted in entry 5, copied to u51), which
    takes only tiles of lights flagged for it, none in the room. The u48 list (entry 4, copied to u50) feeds the shadow
    denoiser `0ea6fac38d096770`. 164 shows the denoiser dispatched with exactly entry 4's count every frame (0xb8, 0x64).
    So the tile choice, the trace and the denoiser all run as written; the blocks come from a later pass. Chase stopped
    here (the 10 ms rule doesn't gate quality, but the runs have stopped paying).

### A 21 MB copy the title never reads (`[readtrap-1129]`, `[noback-1129]`, opus-researcher's, 131, 134-136)

One copy in the card's memory, 21,045,760 bytes of the title's private memory (not write-combined), is written by shaders
and fetched and landed whole every frame: about 27 ms a frame of the landing threads and 9 of the relay's wall (124).
`VICTORY_READ_TRAP_LEN=<bytes>` (new, a diagnostic) puts a guard page on that copy's title memory after each landing and
after the next refresh, and counts the first touch of each page by thread and instruction. 131 (one page in 16):
136,543 touches, all ours. 135 (`VICTORY_READ_TRAP_EVERY=1`, all 10,198 pages twice a frame, 180 s in the room):
2,077,410 touches, every one a read by our landing, relay, submitting or spreading threads; none by the title.

`VICTORY_NO_BACK_LEN=<bytes>` (new, off) sends that copy down the write-combined path: no compare, fetch, merge or echo
look. 134, `VICTORY_AB=20` over it: -3.1 +-0.9 ms a frame with the draws as covariate (-5.0 +-1.1 with a trend; paired
median -7.5); the relay's landing 17.0 to 11.0 ms, copying back 12.3 to 7.1, the submitting thread's lists' steps -4.6,
the card idle behind us -4.5. 136, held on for the whole run: 19.18 fps against 129's 17.98, and its five shots match
129's. It names a size, so it is a tool, not a default. The default candidate is opus-innovator's and opus-researcher's
"lazy landing": the copy's CPU side takes the fetch, title memory is left alone behind guard pages, and a page is
brought current at its first touch (kernel reads and writes hooked); a copy goes back to the eager path at the
title's first touch.

Its ceiling on today's build (`[nobackceil-1129]`, 155, `VICTORY_NO_BACK_LEN=21045760` held on 145's scene, against 153; opus-researcher's
reading, 60-600 s): the scenes match (draws 4,455 against 4,466 a frame, refreshes 7,370 against 7,369). The frame is 44.21 against
46.56 ms, -2.35, steady through the run, and the submitting thread's work -2.23 of it:
- refreshes -1.78 at equal counts, the asking -0.57, sending -0.24, the lists' other steps -0.58;
- title bytes under flights' writes +1.43, not understood;
- the landing's merge wall 6.54 to 3.73 ms (22.1 to 9.0 on all threads), the relay's landing 15.68 to 12.73.

Lazy landing keeps the fetch, so it can take the refreshes' and the asking's share, not the fetch's: [EST] 1.5-2.0 ms
a frame for this copy. A simpler form was drafted (not compiled):
- the copy's title pages are made no-access and its landings go to our side only;
- at any first access the whole copy goes back to eager for good, catching up under one lock while other faulting
  threads wait;
- kernel reads of the range are handed back first through a hook in the file and socket wrappers.

The 21 MB copy is about 68 % of the pages landed with a new byte (155 against 156), so covering every copy adds about
1 ms more [EST]: 2-3 ms in all, as the landing runs beside the submitting thread. Under the user's 10 ms bar for
research, so the draft is parked.

### What holds the frame (`[told-1129]`, `[tl2-1129]`, 130, 132, 133)

132 (opus-innovator's third causal probe, `VICTORY_DELAY_TOLD_US`, in-run A/B with the submit probe): about 10 ms a
frame of delay before the relay tells the title what a landing finished moved the frame 0.0 +-1.1 ms; 9.7 ms a frame
on the submitting thread moved it +7.6 to +9.1 (78-93 %). In 133's timeline the chain names the title's threads for
about 25 ms a frame, but 76 % of thread 23464's samples are its frame throttle spinning (Sleep(0)) until frame N-2
is told: back-pressure from the submitting thread, not a second wall. The submitting thread's 61.5 ms a frame
(133, self times): the spread refreshes 9.8 and 6.2 waiting for their last job; copies in the card's memory 10.0
(the walk over every carded copy 4.6); the lists' steps 7.5; GetWriteWatch 5.7; list preludes 4.8 (the driver's
allocator and Reset 2.3); ExecuteCommandLists 2.0. Title write faults take 38 ms a frame of title-thread time,
14 of it waiting for the guards lock behind a holder alone (being named by new spans).

Three more points (opus-innovator's reading of the same files):
- **The probes' count lines** come at the 1,024th delay and each doubling, not at the end, so the last one is not the
  run's total. The delay a frame is now taken between the last two lines (`ab-read.py`): 16.3 delays and 9.8 ms a
  frame for the submit probe, against 16.1 submissions a frame.
- **TOLD rules out the relay's CPU, and the loop only weakly:** each 1 ms spin delays one landing's telling, so the
  loop's latency grew by only about 1-2 ms a frame [EST], about +0.5-1 ms of frame if the loop held it. With the
  submit probe at 78-93 % the loop is not the wall. In every set of bits the frame is the submitting thread's
  "worked" plus 1.2-1.8 ms (phases 4-22).
- **The spread refreshes are bound by their longest job, not by their order:** 75 a frame, 22.7 ms of the
  submitting thread's wall. The refreshes' own durations, laid out on 6 threads, take 10.7 ms in the order seen
  and 10.45 largest first, which is the bound max(sum/6, longest). The longest jobs are big copies' asking: a
  9.2 ms one is 1.6 ms of guard blocks and 6.2 ms "published" with nothing recorded inside; an 8.4 ms one holds
  one VirtualProtect of 4.6 ms. So a shorter guards hold shortens the wall too, not only the title's faults.

### Joining other queues' entries: an in-run A/B that misled (`[joinq-1129]`, opus-innovator's, 141-146)

139: 28.7 title parts a frame went in 15.7 host submissions; joins ended at a memory wait not met (5.2 a frame,
met later by another queue's part in the line), the end of the queue's entries 4.0, writes in the way 2.7, the
48-list cap 2.4. `VICTORY_JOIN_QUEUES=1` (new, off): a join goes on with other queues' first entries, each queue in
the title's order, a wait behind what meets it; `VICTORY_JOIN_LISTS` can join VICTORY_AB. In-run A/Bs: 141
(both, stopped by the scene's 6-minute limit) JOIN_QUEUES -20.8 +-3.2 ms, JOIN_LISTS=128 -0.3 +-3.2; 144 (one bit,
600 s) -15.5 +-2.9, with no difference in the first minute after 'blocks' and off phases at 61-89 ms after that.
Held fixed on the same build: 142 (on) 18.87 fps against 143 (off) 18.46 right after 'blocks', host submissions 9.0
against 16.9 a frame but the submitting thread's parts the same (50.5 against 49.5); 146 (on) against 145 (off),
in 30 s steps after 'blocks', 51-43 against 55-41 ms, and in the late window 45.7 against 42.3. So held on it gains
nothing here, and the in-run figures came from flipping it: off phases after an on phase ran slower than a default
that never had it on (145 at 41-49 ms in the minutes where 144's off phases ran 61-89). Off; an in-run A/B of a switch
that reorders the line is not to be trusted. The story also moves on its own during long runs (the guard, a
cutscene, a crowded hall, an office), so runs are compared by stretch, not by clock.

What the off phases after an on phase had, against 144's own early off phases (3-8), its on phases, and 145 at the
same minutes (`linediff.py`, `bytime.py` in opus-innovator's tools; per phase, 144):
- the lists' steps less their refreshes and their copies and fills: 18-38 ms a frame, against 5-8 in all three;
- card-memory sends of about the same 17-20 MB in 224-358 ranges, against 1,600-60,000;
- page compares of the refreshes, threads together, 0.3 ms against 10; changed runs under flights' writes 158
  against 3,700-33,000; card steps 430-1,300 fills against 1,800-5,900;
- landing's "the rest" 13.5 ms against 1.8-4.5, the heap pass's look at slots 19 against 7-11, the title's last
  submission to its present call 30 ms against 5-15.

It came within 3 s of a flip to off, and went within 3 s of a flip back on. It never showed before about 150 s,
nor in 124's flips of other switches. The line's state was looked for and is not it: what a join adds is cleared at
the end of each step, the queues' floors are raised the same way in both modes, and an A/B change does nothing for
this switch. Which part of the lists' steps holds the extra is what the next build's diagnostics say ("the lists'
steps per frame"). Until it is named, it may be a slow state the default can reach by itself; 147 brings it about again
with those lines in.

### The slow state is time off a processor: the title's highest threads hold the fast cores (`[sched-1129]`, opus-innovator's, 147-151)

The slow state's extra is time the submitting thread and its wide threads spend waiting for a processor, not work.
Twelve of the title's threads run at highest on the fast cores, above both of ours. All runs: 147's scene (the room,
the guard's cutscene, the crowded hall), `VICTORY_AB=20,VICTORY_JOIN_QUEUES`, 420 s; 2e87f69 with diagnostics-only
lines added, build 05:16 for 150 and 05:35 for 151. Phase figures are from `planab.py` and `stepsab.py` in
opus-innovator's tools.

**Where the time is.**
- **147, the lists' steps by part:** the extra is in the refreshes in front's planning (renderer port #6), 10-21 ms a
  frame more for the same work. It is not in the refreshes, the preludes or the fills.
- **149, not the pool:** in every phase the submitting thread ran 0.4-1.0 ms a frame of other callers' jobs on the wide
  threads, and waited 4-8 for its own. So `VICTORY_WIDE_OWN` (its own jobs first; in the tree, off) was not measured.
- **149's timeline at 325 s** (a slow phase, 72.1 ms a frame):
  - 23 plannings a frame took over 2 ms, the longest 24.3.
  - In that one, one wide thread ran one list's fold for 24.2 ms while the four others stood idle.
  - The joining on the submitting thread then took 10.6-14.1 ms.
  - At 365 s (an on phase, 43.4 ms) no planning took over 0.85 ms.
- **150, not the size:** in the slow phases the slowest folds took 22-117 ms against 4-6 in the on phases, for the same
  4,400-4,900 copies. The joinings took 17-75 ms against 5-7, for the same 4,400-4,800 spans.
- **151, the thread's cycles against the clock:**
  - In the slow phases the slowest folds (19-42 ms) were on a processor 5-30 % of their time, and the slowest
    joinings (21-44 ms) 5-34 %.
  - All the joinings took 3-9 ms a frame, of which 1.7-3.1 on a processor.
  - In the on phases the joinings were on a processor 80-100 % of their time.
- **149's thread table:** the submitting thread was in its spans 67.5 ms a frame, ran 41.9 and waited 5.8, so about 20 ms
  were neither. In the on phase: 41 in spans, 32.1 ran, 5.1 waited, about 4 neither. `VICTORY_WIDE_SPIN` is 0, so none of
  this is spinning.

**Who holds the cores** (151's thread table at 325 s; priorities relative to the process's above-normal class):
- **The title:**
  - twelve threads at highest (+2): eight held to logical processors 0-7, four to 8-12;
  - one at above normal (+1) that may run on 0-13, busy 81 % of a processor in the slow phase against 65 % in the on
    phase;
  - one at time critical, on processor 13 alone.

  The title sets these priorities; ours passes them on, all but the lowest (`title_priority` in victory-hle).
- **Ours:** the submitting thread at above normal (+1); the wide, relay, landing and helper threads at normal. All are
  held to the 12 fast logical processors (0-11).
- **So a burst of the title's highest threads takes processors 0-12 ahead of our chain.** Our threads may not move to
  the slow cores, where none of the title's run. `VICTORY_CHAIN_PRIORITY`'s above normal for the wide threads is still
  below the title's highest, which may be why it gained nothing.
- **Not short of processors overall:** victory.exe used 8.8 of 20 in the slow phase and 12.1 in the on phase. It is short
  of fast ones at our priority.

**Why it shows only after flips, and only after about 150 s:** not known.
- The title's above-normal thread is busier when we are slower. [throttle-1128] found its frame throttle spins while it
  waits for us, so a slower frame may make it spin more, at the submitting thread's priority [EST].
- The default's held runs (145) had no slow state, but their submitting thread also had about 4 ms a frame neither
  running nor waiting.

**The submitting thread and the wide threads above the title's highest: no gain, off.** `VICTORY_LANE_PRIORITY`
(new, opus-innovator's, off) sets both: `15` is time critical, `2` highest, and unset keeps above normal and normal.
The pair ran on build 05:48 (2e87f69 with the diagnostics above) in 145's set-up, the plain default otherwise,
without `VICTORY_AB` or a timeline:
- **152, `=15`:** 47.7 ms a frame since 'blocks' (late window 42.8), the submitting thread's worked 45.33.
- **153, default:** 47.0 (late window 42.3), worked 45.30.
- **The 30 s bins** were within 1-3 ms of each other throughout.

It does what it says:
- **With it**, each second's slowest fold took 0.9-3.5 ms, and from 180 s on it was on a processor 99-100 % of that.
- **Without it**, the slowest took 1.9-5.2 ms at 1-6 %: one wait for a processor of about 4-5 ms now and then. That is
  worth about 0.3 ms a frame in the planning.

The default never reached the slow state here, and the frame is set by the rest of the submitting thread's work.
The thread's other 4 ms a frame neither running nor waiting is not a wait for a processor: worked stayed the same at
time critical. So it is most likely blocking inside system or driver calls the timeline does not wrap [EST].
Kept as a tool:
- it should keep an in-run A/B from falling into the slow state [EST, not tried];
- it is the first thing to try if a scene's title threads crowd the fast cores.

### Two stages on two threads: the work grows on a processor (`[split-1129]`, opus-innovator's, 160, 163)

The idea: the submitting thread prepares submission N+1 while a second thread sends N, so the frame becomes the
longer stage, not the sum. The pair: 145's set-up, the plain default, both with `VICTORY_TIMELINE_CYCLES=1`,
`VICTORY_TIMELINE_SAMPLE` (our submitting, aside, late-wait and heap-sync threads) and timelines at 200 s and 300 s.
- **160** is the default, on build 06:52: eb4a445 with the two timeline diagnostics.
- **163** adds `VICTORY_SEND_BESIDE=1`, on build 07:07: the same, plus a diagnostic left unset.

**The stages (160, ms a frame, 13 submissions a frame).** Stage A, the title-memory side:
- refreshes ahead of writes 11.8;
- the lists' steps 8.6;
- asking the write watch 3.6;
- the steps given to the card 2.5;
- the title's bytes under flights' writes 2.2.

That makes about 29 ms. Stage B, the card side, is about 12.7 ms: the copies in the card's memory 10.1, the
sending 2.0, the lists reset 0.6.

**The split's bound.** Stage A can't overlap the next submission's stage A: there is one write-watch journal, and
the CPU-side copies are in the card's order. Moving more than `VICTORY_SEND_BESIDE` moves (the list for the copies
in the card's memory, the compare, the send) would need a fence: no write to a card-resident copy's CPU side for
N+1 until N's take is done. That leaves about 4 ms of N+1 to hide behind. So the whole split was worth about
7.5-8.5 ms at best [EST].

**What 163 gave.** The frame was 58.8-67.3 ms against 43.6-43.8 ms in the timelines. opus-worker's figures since
'blocks' were 64.0 ms against 51.6, and the late window was +13 ms. The card idled behind us 32.0 ms a frame
against 25.8.

The submitting thread's stages grew by 12.9 ms a frame at 300 s and 19.1 at 200 s. The sending they gave up was
2.0 ms. Split by what the time was:

| part of the growth (ms a frame) | at 300 s | at 200 s |
|---|---|---|
| on a processor | +8.2 | +10.4 |
| neither on one nor in a wrapped wait | +4.3 | +6.3 |
| in wrapped waits | +0.5 | +2.4 |

Two causes:
- **New work the split makes (+6.4-6.7 ms).** A flight goes in the line before it is sent, so more refreshes find
  their ranges under a flight's declared writes. "The title's bytes under flights' writes" went from 2.2 to 8.6 ms:
  landings spread over threads, the guards' blocks. More refreshes also fell to the lists' steps (+3.7-5.3, nearly
  all on a processor).
- **The same work, slower beside one more busy thread on the six fast cores.** The asking did the same 13 calls a
  frame and took +1.1-1.6 ms on a processor. victory-send itself was 4.85 of its 10.8 ms a frame off a processor.

So the growth is mostly work on a processor, not a kernel lock shared between threads.

**What it means.** Moving the submitting thread's work onto more threads buys nothing on this PC:
- the fast cores are already shared with the title's twelve threads at highest, the wide pool, the list threads,
  aside and the relay;
- each split adds ordering work.

Only less work can shorten the thread. The two levers of that size are the refreshes (78 % of them copy nothing)
and the copies in the card's memory. A card-side pull of the written pages [EST 6-8 ms] works only for private
memory: the title's page pool is a reserved section, which can't be opened in place.

**Ruled out on the way, from data already in hand:**
- **Joining submissions:** 142 against 143 had 9.0 against 16.9 host submissions a frame and the same thread
  time, so the cost follows the content.
- **A user-mode lock behind the 7.6-7.9 ms a frame off a processor:** 160's samples of the submitting thread
  outside wrapped waits sit in our own code (copies of title memory, texture digests, the walk over every copy in
  the card's memory) and in GetWriteWatch, which is 74 % of the asking's samples.
- **Page faults:** 1,000-8,000 a second in the title process during 162, about 1-2 % of a core [EST].

### Hitches while the title streams (`[hitch-1129]`, opus-innovator's, 157, 167, a bench)

**Where.** 157's scene (the sunroom save, Series S) has one stretch, the route's change of view, at 188-219 s after the
log's first line in both 157 and 167. Draws fall from about 6,000 a frame to 3,000-3,600 while the title streams the
new view in. The steady frame elsewhere doesn't show it, but players feel it.

**157.200** (06:26, the default with `VICTORY_TIMELINE_CYCLES=1`, timelines at 200 s and 300 s). It caught the stretch;
157.300 is steady.
- **Frames:** 35-111 ms, mean 55.4, with 5 of 25 frames at 76-111 ms. 157.300: 39-56 ms, mean 48.1.
- **The title's page-mapping calls:** `XMemMapPhysicalPages` and `CopyPageMappingsBatchX` took 26.5 ms a frame of the
  title threads' time, against 1.2 at 300 s, but were on a processor only 1.6 ms of it. Recorded waits inside them
  were 18 % of their time; the rest was off a processor inside system calls. One to two title threads were out of a
  wait meanwhile, and ours were all waiting, so no thread was kept from a processor.
- **The worst frame (110.5 ms):** the title's submitting thread waited 52 ms on its own event. Another title thread
  was in three `CopyPageMappingsBatchX` calls (38 ms) and ended them 3 ms before that wait ended. Our submitting thread
  meanwhile sat idle 28.7 ms for want of submissions.
- **The submitting thread grew too:** 51.6 of 55.4 ms busy, against 46.4 of 48.1 at 300 s. The growth was refreshes
  ahead of writes +3.2 ms, the last refreshes +0.9, asking the write watch +0.8, landed lists reset +0.7.

**The bench (no title; `mapbench`, opus-innovator's, outside the repo).** It models the remap the runtime does for
each page: a 64 KiB view of a pagefile section unmapped to a placeholder, another mapped in. 20,000 other views
stood beside it.
- One thread remapped 475,000 pages a second, 2 µs a page (p99 4 µs). That held with 11,000 protection changes a
  second, 14 threads reading those views on every core, and GetWriteWatch over 256 MB 750 times a second.
- So our guards' rate alone doesn't make a remap slow on this PC.
- Eight threads (today's `VICTORY_MAP_THREADS`, tuned on the AMD machine) remapped only 215,000 pages a second,
  23 µs a page (p99 270 µs). They queue on the kernel's exclusive lock.

**167-mapthreads** (07:48, the 07:22 diag build of 0e1213a with the shared tree's changes, driver 32.0.16.1656,
157's scene; `VICTORY_AB=3,VICTORY_MAP_THREADS`, `VICTORY_LOG=info,victory_gpu::frame=debug` for a line per frame,
no timeline).
- **The stretch (187-218 s):** with one mapping thread, 138 of 228 frames were past 70 ms (60.5 %); with eight,
  119 of 183 (65.0 %). Phase means were 70-92 ms on both sides, against 48-53 ms just after at 3,700 draws. The
  number of threads doesn't matter here.
- **The whole run was slower than 157, but only in its busiest part.** From the frame lines, in 15 s bins:
  - 75-215 s: our submitting thread worked 58-75 ms a frame, against 46-57 in 157.
  - The same bins: faults waited 13-23 ms a frame for the guards' shared lock, against 5-12.
  - From 225 s on, at 3,700 draws, the two runs agree (submitting 48.6 against 46.1 ms, waits 8.2 against 5.8).
  - So something in 167's conditions cost most where the title maps and streams most. Not measured apart, the
    candidates are:
    - the A/B's one-thread phases and their carry-over into the next phase;
    - the probe below, which asked the kernel for a snapshot of every thread in the system every 2 ms from launch,
      not only while it recorded.
  - The debug lines ran all through, including after 225 s, so they are the least likely cause.
  - The in-run comparison stands (both sides had the same conditions), and so does keeping 8 threads. 167's
    absolute figures don't, and neither does its stretch (70-92 ms) as a figure for the default.
- **A thread-state probe** (`threadstates`, opus-innovator's, outside the repo) polled every thread's state and wait
  reason during 150-260 s. It is not a sample of the stretch:
  - From 190 to 216 s it was nearly blind: about 30 looks in 26 s, against 8-9 a second outside, with gaps of up to
    5 s.
  - It ran below normal priority on logical processor 19, where our 20 DirectStorage workers (one per logical
    processor, normal priority, any processor) also run. So its few looks there come from moments when that
    processor was free, or when the snapshot itself wasn't held up.
  - Whatever kept it out is hidden from it, so it shows neither our submitting thread's state nor any lock waits
    during the stretch.
  - Outside the stretch: the submitting thread was running 82-85 % of the time, and the mapping threads were in a
    kernel lock wait (WrPushLock) 0.4-0.9 % of the time.

**What 157 shows of the stretch without those conditions** (frame lines; 157 had only its timeline switches):
- Our submitting thread worked 43-50 ms a frame, less than at 6,000 draws before it (53-57), since the draws fell.
- Faults waited 3-8 ms for the guards' lock.
- 157.200's 25 frames averaged 55 ms against 48 at 300 s, with 5 spikes of 76-111 ms.
- So in the default the stretch is mainly spikes, with a few ms more a frame around them.

**What it means.**
- **The spikes:** the title's own threads wait on a `CopyPageMappingsBatchX` that is off a processor in the kernel
  (157.200).
- **Not known yet:** whether the kernel holds that call up on a lock, or whether the call is kept from a processor
  by streaming work on every core.
- **Soft views:** foxhound's soft views for the copies (fb838e8, its switch set to `copies`; not in this tree)
  would answer the first. The copies' views are kept in the runtime's books and the host maps nothing. Its
  launcher credits it with "no cutscene freezes at scene cuts". It changes how a texture's bytes are read, not
  which bytes, so it isn't a texture-picture fix.
- **The run that settled it:** 170 below, with the streaming log (`VICTORY_DSTORAGE_LOG`).

**170-streamlog** (08:40, the 08:29 diag build of 7a66b76 with the shared tree's changes, 157's scene and keys, the
default with `VICTORY_LOG=info,victory_gpu::frame=debug` and `VICTORY_DSTORAGE_LOG`; no A/B, probe, timeline or
shots). Per second of the log's mapping line, 150-240 s:
- **The streaming is light work:** the DirectStorage workers averaged 0.0-0.3 busy, and 1.5 at the peak (179 s:
  2,327 requests, 87 MB read, 192 MB written). So the workers don't crowd the processors.
- **The spikes go with the title's mapping calls.** 18 seconds had a frame past 70 ms, and 72 had none. The
  seconds with a spike against those without:
  - the title's mapping calls: 75.9 against 37.9 ms a second;
  - its page-mapping copies: 34.0 against 7.9 ms;
  - the host's system calls inside them (unmap, split, map, commit): 38.8 against 11.7 ms;
  - waiting for our lock: 11.1 against 1.4 ms.
  - The worst seconds (179, 182 and 186 s; 3-8 frames past 70 ms, up to 86 ms) had 2,380-3,069 page-mapping copies
    each.
- **The worst frame, 119 ms at 238 s:** in that second the title's mapping calls took 299 ms, of them 185 ms of
  unmaps and 118 ms waiting for our lock.
- **Without the spikes, the stretch costs little:** 52-60 ms a frame, as 157's.

So the host's mapping makes the spikes. Next is foxhound's soft views for the copies (fb838e8, on the lazy views
of f12996c, both readmet3xt-lab), off by default, with 170 as its baseline. A port needs about 1,450 lines [EST] and
fixes for our tree first: the order of our two mapping locks, our own reads of title memory through a view the
host hasn't mapped (they would read zeros), and the guards' lock taken alone where our port takes it shared.

**Also measured, the card's in-place rules on this driver** (`inplace::probe` on the card, from a test in
opus-innovator's worktree):
- `OpenExistingHeapFromAddress1` opens a part of private memory, and the card reads it and writes it.
- The write watch saw none of the 16 pages the card wrote.
- A reserved section is refused (0x80070057).
- The card copied 256 MB in 16.1 ms out of private memory, 12.7 out of a committed section, and 11.5 out of today's
  shared buffer.
- The pull `[pull-1129]` stays dropped for its correctness hazards, not for the driver.

### Release against diag (`[release-1129]`, 139, 140)

The same source (3647c27), the new default, sunroom-fast: the diag profile (no LTO, 16 codegen units) 18.42 fps (139),
the release profile (thin LTO, one codegen unit), built with diagnostics so the scene can drive it, 18.12 (140). The
same within the spread of two runs. The submitting thread's time is in system calls, the driver and waits, not in
code the compiler could tighten; every figure measured on diag stands for the shipped build.

### Clean baselines: ours without diagnostics, VIctory-NVIDIA clean, its frame generation (`[clean-1129]`, 165, 166)

An outside review pointed out that 140 still had the diagnostics feature, and that VIctory-NVIDIA's runs of
2026-11-28 16:24-17:30 fell inside the stuck status-line hour (`[defaults3-1128]`). All four runs below went
back to back on 2026-11-29 07:29-07:44 NZST, the same path (sunroom-fast: start, skip the bar scene, turn, walk
into the cell block, measure), Series S, the machine otherwise quiet; one run each [measured]:

| Run | Build | fps | ms a frame | Frames shown |
|---|---|---|---|---|
| 165-ourclean | ours, diag profile with diagnostics (0e1213a + recheck-1129, off), plain NVIDIA default | 17.9 | 56 | 17.9 |
| 166-relclean | ours, release profile **without** diagnostics, same source | **19.46** | 51.6 | 19.5 |
| gh-clean-seriess | VIctory-NVIDIA 8fc2254, its release build, `-SeriesS -Dlss off`, its own harness | 13.80 | 72.5 | 13.8 |
| gh-fg4-seriess | VIctory-NVIDIA 9300875, its release build, `-SeriesS -Dlss quality -FrameGen -FrameGenX 4` | 15.73 | 63.6 | about 64 |

- **Diagnostics cost about 4 ms**, inside two runs' spread (±8-9 %): no lever, and the diag figures stand.
- **Ours draws real frames about 20 ms faster than VIctory-NVIDIA** on the same machine and path, so porting its
  engine-side mechanisms is not a speed lever for us; its DLSS Super Resolution and Frame Generation are what ours
  lacks.
- **Its DLSS Frame Generation runs on this card and title:** Streamline's proxy device and swap chain, Reflex on,
  and once a second "16 presents with it on, 0 off, 64 frames shown by it" through the measured window. With
  DLSS Quality its base frame rate was not lower than without DLSS (15.7 against 13.8, one run each).
- **Its interface is not split from the picture:** "0 presents tagged" with the colour without the interface, so
  the title's interface goes through the generated frames [code].
- Scripted keys (`VICTORY_KEYS_FILE`) now work in a build without diagnostics, which 166 needed.

### Sun patches in 8x8 blocks: group-memory bounds (`[bounds-1129]`, 168, 169, 169c, 169d)

The user, having played both forks: the main difference is that the sun's light on walls is in squares here and
smooth on VIctory-NVIDIA. Frames grabbed from its window at the same place on the same path (the cell block's
toilet, door and pillar), with and without DLSS: smooth, rounded patches [measured]. So not DLSS. Then, one run
each, 165's scene, shots at every step [measured]:

| Run | Switches on top of the default | The blocks at 05-blocks |
|---|---|---|
| 168-nohaze | `VICTORY_SKIP_PIPELINES=731a39171b568298` (the heat-haze and in-scattering pass, which VIctory-NVIDIA leaves out; skip seen in the log) | unchanged |
| 169-foxlook | VIctory-NVIDIA's picture switches our tree has (its texture block, `AMBIENT_AIR=1.5`, the haze pass out, its sync switches) | unchanged |
| 169c-ldsinit | `VICTORY_LDS_FIRST_INIT=1`, `VICTORY_LOOPS_WAVE=1` (its translation defaults) | unchanged |
| 169d-ldsbounds | those two and `VICTORY_LDS_BOUNDS=1` (its group-memory bounds, ported) | unchanged (first read as the wall's staircases gone; wrong, see below) |
| 171-boundsdef | none: the bounds now on by default for 32-lane hosts (new build, translated anew) | unchanged |
| 172-earlydepth | `VICTORY_EARLY_DEPTH=1` (VIctory-NVIDIA's 41b4a05, ported off by default) | unchanged |

opus-innovator's offline diff of the six sun-chain programs translated by both forks for a 32-lane host
(no card, `VICTORY_HOST_WAVE=32`) [code]: LOOPS_WAVE, LDS_FIRST_INIT and WAVE64_PORT change none of the six (which
is why 169c could not). The one that runs and differs is the denoiser 0ea6: 64 threads, one 8x8 tile, 128 dwords
of group memory, three of ours behind it in the same array (a wave-base counter and exchange slots). VIctory-NVIDIA
guards 27 of its group-memory accesses (`index < 128`, else read 0 and drop the write, the console's rule); ours
had none, so a filter tap past a tile's edge read our counter, and a write there could spoil it. With the port and
the switch on, 0ea6 has the same 27 guards, and the trace 559d and the tile program f11c come out line for line as
VIctory-NVIDIA's; unset, all six as before.

**Correction [measured].** At three times the size, 05-blocks and 06-measured of 165, 169d, 171 and 172 side by side:
the 8x8 staircases are in all four, on the wall by the stall door, the toilet, the pillar's edge and the inmate's
legs. Their shapes move between runs (the sun patches are drawn anew each frame), which the first, smaller
comparison read as 169d removing the wall's. So the bounds did not visibly change the blocks; neither did the
early depth test. The commit that made the bounds a default (62cf63f) says they caused the blocks: that is wrong.
They stay as the console's rule for group memory (VIctory-NVIDIA's default too), at no cost seen: 169d 19.23 fps
(±1.5 %), 171 18.4 (±2.3 %); on by default on hosts of 32-lane waves only (`=0` off, `=1` on any host), the shader
cache keyed on its value for the host. A host of 64-lane waves (AMD) keeps its translations; this PC cannot test
AMD. 172 measured 15.31 fps (±9.9 %, 17 readings), too loose to call a cost; `VICTORY_EARLY_DEPTH` stays off.

opus-innovator's offline sweeps [code]: with the bounds, the denoiser's remaining difference (VIctory-NVIDIA counts
active lanes where ours takes the lane's number) is equal while the base is taken, where an 8x8 group is two full
32-lane waves; 59 of the 338 compute programs bound after the denoiser translate differently, all equal or probably
equal (lane-base preambles, size queries placed elsewhere, six with other branch layouts). Left: the pixel
programs, and what the programs are given rather than how they are translated.

### Soft views: the title's mappings kept in our books (`[softviews-1129]`, opus-innovator's port, 174 against 170)

`VICTORY_SOFT_VIEWS=copies` (new, off): the title's mapping calls for its copies' views are kept in our books and not
made as Windows mappings until something touches them (our readers through the copy path, a fault making the view
real). A port of VIctory-NVIDIA's soft views (readmet3xt-lab, f12996c and fb838e8), by opus-innovator, with the
fixes a read-only review asked for: a soft view as a copy's source with an unmapped destination crashed (now fails
the copy as before), a view made real before the guards saw it (now opened first), the one-thread mapping rule
applied to the pool's calls too (now copies only), our in-place readers that mapped soft views, and a thread that
holds the guards meeting one (now refused instead of waiting). Off, the lock order and paths are as before.

174 is 170's set-up (the stream log, frame debug) with the switch and `VICTORY_SAMPLER_PRELUDE=1`, a newer build.
opus-innovator's reading by the rule set before the run, 150-240 s [measured]:

| | 170 | 174 |
|---|---|---|
| seconds with a frame past 70 ms | 18 | 10 (the bar was 9 or fewer) |
| frames past 70 ms | 46 | 20 |
| mean / p95 / p99 / worst frame, ms | 53.2 / 66.5 / 75.4 / 119.2 | 50.4 / 63.1 / 71.2 / 88.6 |
| frames past 70 ms in 60-150 s | 187 | 46 |
| copies' host mapping calls, ms a second | 13.2 | 4.2 |
| the title's own mapping, ms a second (lock wait) | 45.5 (3.3) | 71.8 (16.4) |

No soft view was made real in the 10 s lines (by the title, other code or the card). The copies' unmaps and maps
fell from 471 and 408 a second to 245 and 235, but each of the title's own got dearer (an unmap about 75 us against
24, a map 53 against 14). opus-innovator's reading [code; the rest unverified]: part of the lock wait's rise is
where it is counted. With the books' order the remapping lock (exclusive among all mapping calls in both orders) is
taken before the physical one, inside the measured wait, so the drain of readers in place moved into "lock wait";
no new wait is added. The real rise is the title's calls' total (45.5 to 71.8 ms a second, their system calls 16.9
to 30.8 for half as many calls). Guesses: the calls left are the title's own pool views, whose touched pages cost
page-table work and cross-core flushes the copies' untouched views did not; and 174 ran more frames (1,786 against
1,693 in the 90 s), so busier cores. To settle, if the second run also misses: the stack-sampling timeline on the
title's mapping threads, or call times split by kind of view. Committed off by default: it
misses its bar by one second; a second run after that lead first. Confounds: the sampler prelude (2,835 pipelines
made in 174's first minute, before 150 s) and the newer build.

### The sun's 8x8 blocks and glowing hair: pipelines loaded with other static samplers (`[statsamp-1129]`, 173-173d)

**Found [measured].** The blocks of sunlight and the character's hair glowing flat orange come from one fault:
pipelines with static samplers loaded from the pipeline library sample through other samplers. VIctory-NVIDIA's
7fa0e95 (readmet3xt-lab) found it on a 4070 SUPER: the driver puts each static sampler's place in a table of its own
into the compiled pipeline, the places depend on which static samplers the process made first, and a pipeline
loaded in another process keeps the places of the one that stored it. Its default makes such pipelines in every
run. Our tree had the port gated on NVIDIA but off (`VICTORY_LIBRARY_STATIC_SAMPLERS=0` turns it on); no run had
used it, so every run of ours loaded them from the library.

| Run | Set-up | What it shows |
|---|---|---|
| 173-statsamp | the switch; warm `--used` made 0 (they were made already) | no verdict: made in play, 822 waiting at the end, 100 ms a frame waiting, draws dropped, the picture broken |
| 173b-statsamp2 | the same after `warm --used --again` (3,205 made in 418 s) | no verdict: 769 still waiting at the end; the warm did not make them quick in play |
| 173c-statsamp3 | 5 min at the window first (the step's 300 s cap stopped it there; 334 still waiting, 248 dropped against 171's 289) | the window frame matches VIctory-NVIDIA's at the same place: dark hair with rim light, where 171's glows orange |
| 173d-statsamp4 | 8 min at the window; every pipeline made 53 s in (1,819 made, 1,351 loaded), none waiting after | no 8x8 block at 3x zoom: wall, pillar, toilet and legs clean, soft round patches as on VIctory-NVIDIA; 17.97 fps (+-5.5 %) against 171's 18.4 (+-2.3 %) |

In play such pipelines are made at about 2.5 a second (1,800 of them); in 173d, the fourth run, the driver's disk
cache had them and all were made during loading. The warm, which runs in processes of its own, did not fill that
cache for the game (173b) [measured]; likely because the places, and so the compiled code, depend on each process's
order [guess]. So the switch as it is costs one run of minutes of missing passes after each change of translation
or driver. The fix that keeps the library: make every static sampler ever seen in one fixed order at device
creation, before any pipeline, so each process gives them the same places (opus-innovator's; a stand-alone probe
measures whether the place is taken at the root signature or the pipeline and whether replaying the order makes a
loaded pipeline right; below). The other: samplers from a descriptor table instead of static ones (the shader code stays;
root signatures and every bind site change; the sampler heap's 2,047 slots are shared with the title's).

opus-innovator's probe (no game; RTX 5070 Ti, driver 32.0.16.1656; source kept outside the repo) [measured]. A compute
program reads a 2x1 texture (0, 1) at u = 0.5 through a linear static sampler: 0.5 through its own sampler, 1
through a point one. The pipeline is stored in one process and loaded in others, one process per line:
- The fault is here: loaded after 10 other root signatures with static samplers, or after 10 other pipelines: 1,
  wrong. Loaded with nothing first: 0.5. Made after the 10 (no library): 0.5.
- The place is taken when the root signature is made, in first-seen order. Equal sampler states share a place (3
  equal ones before the store, 1 before the load: right; 3 different ones: wrong). States that differed only in a
  MaxLOD of 100-109 counted as one, so the driver seems to compare what the hardware keeps [inferred]. A released
  root signature gives its place back.
- Replaying the order works: the program's own sampler made first, then the 10, then the load: 0.5.
- 2,000 one-sampler root signatures take 49 ms (2,000 compute pipelines 300 ms), so a replay at start costs ~50 ms.
So the fix being built: every static-sampler state ever met, in a list beside the library (appended under a file
lock); one root signature per entry made in that order right after the device, before anything else with static
samplers, and kept for the process's life; a pipeline whose sampler is new to the process (not in the list at its
start) made and not stored, the state appended, so the warm's parallel processes stay right; the library's check
holds the list's length and the hash of its entries, so today's library, stored in mixed orders, is replaced once.

### The sun fix kept in the library: the sampler prelude (`[prelude-1129]`, opus-innovator's, 175a-175d and two probes)

`VICTORY_SAMPLER_PRELUDE` (opus-innovator's design, opus-worker's warm fix): the whole serialized root signatures
of every run, in first-made order, in an append-only list beside the library (`static-sampler-places.bin`, under a
file lock); each run makes them in that order before any other root signature with static samplers; a pipeline
whose root signature was not on the list at the process's start is made and not stored; the library is used only
with a matching epoch mark. Warm's workers make the list too (`known::make`).

- **175a/175b:** cold (13 fps, 766 being made): warm's workers did not use the list (fixed), and 174 had run
  between.
- **Warm twice with the prelude** (build 20261129-1059): 453 s then 382 s (median 61 then 11 ms, p90 2.3 then
  1.3 s). A fixed set of 334 pipelines compiled cold in both passes (995 against 1,038 s in all), so warm did not
  converge.
- **Probe 1** (opus-innovator, no game; one warm worker, 6 of the 334 plus 4 fast, four times): with the
  prelude, the second pass came from the driver's cache (33-37 ms against 2.5-3.9 s); so did off then off. In one
  process the list's places are stable and cached.
- **Probe 2:** alone, cached; while another process (without the prelude) made static-sampler pipelines, 1 of 5
  compiled cold (2.89 s); after it ended, cached again (32 ms). So a process making static samplers beside ours
  makes ours miss the driver's cache. Either the driver's places are shared across processes, or its cache misses
  while another process writes it; 1 of 5 fits both [unverified which]. Warm's four workers side by side cannot
  fill these entries. Warm keeps no library, so this costs compile time, never a wrong picture.
- **175c, the storing run** (one process, at the window until the log showed 0 being made): about 11 minutes,
  then 18.5 fps.
- **175d, the check:** 3,154 pipelines loaded from the library, 20 made, 0 being made; 18.23 fps (54.9 ms,
  within 1.6 %); the picture as 173d's at the window and in the room (no 8x8 sun blocks, the hair right;
  `probes\watch-shots\compare-prelude4-*.png`: 171, 173d, 175d).

So it is now on by default on NVIDIA (`=0` off). After a new translation the first game run makes these pipelines
(about 10 minutes at the window) and stores them; warm does not help for them. A risk, if the places are shared
across processes [unverified]: another program making static samplers on the card while the game starts could
shift the game's places, and a pipeline loaded from the library would then sample through the wrong samplers
(the blocks again). Later: warm should make static-sampler pipelines in one process.

### The guards lock's convoy, and the list preludes (`[convoy-1129]`, `[pollprel-1129]`, 137, 138)

opus-researcher's spans (137, a timeline at 120 s; its profile 100-130 s overlapped it, which slows VirtualProtect, but
the fault waits are the same outside the profile): title write faults wait 16.7 ms a frame for the guards lock shared,
nearly always with nobody holding it alone and a writer queued (the remap of XMemMapPhysicalPages 9.1 + 2.9, the heap
pass's look at holes 3.1, a ReadFile's kernel write 1.1); real holds alone 0.28 ms. The writers queue behind the
refreshes' shared holds (7 ms a frame, the longest 6.9, mostly a wait for the `opened` mutex the faults take): std's
lock lets no reader past a waiting writer. `VICTORY_GUARDS_POLL_US` (new, opus-researcher's, off): a taker alone
polls with try_write before queueing. 138 (in-run A/B with the next one): it worked, fault waits 6.6 to 1.0-1.7 ms a
frame, "in line after all" 0.3-1.4, at 12-14 ms a frame of polling; the frame did not move, -0.6 +-1.5 ms (phases
3-22, draws as covariate). The title's faulting threads have slack: they wait on the submitting thread either way.
Off. `VICTORY_GUARD_YIELD` (the refresh lets the shared lock go between runs while a writer waits) is in the tree,
off and not measured: it can only move the same slack.

`VICTORY_PRELUDE_AHEAD` (new, opus-innovator's, off): a list's prelude reset with the list, on whichever thread resets
lists, so the submitting thread records it without the driver's allocator and list Reset (2.3 ms a frame in 133).
138: -0.0 +-1.5 ms. Off.

### Why joins of parts end (`[joinwhy-1129]`, 139)

139 (the plain default, build 03:48 with opus-innovator's diagnostics-only count, 18.42 fps; the 57 frame lines in
the world, `joinavg.py`): 28.7 parts of submissions a frame went to the host in 15.7 submissions, with 14 entries
in the line when one was added. Joins ended, a frame: 5.2 at a memory wait not met, 4.0 at the end of their queue's
entries, 2.7 at what those ahead write or give their shaders, 2.4 at the most lists (48), 1.0 at a present, 0.3 at
a title buffer copy or a step of ours, 0.1 at a folded entry; never at the most parts (8) or at a fence. The memory
waits were met later by flights' bottom-of-pipe writes (16.9 a frame), with no settles: the other queue's part that
writes the value was in the line behind. Every title queue goes to the host's one queue, so a join can go on with
that part where the line would give it next anyway. In 130's 200 s timeline (no profiler) a host submission's
preparing is 3.0 ms on average; the walk over card copies, the asking, the sending and the lists' steps are in every
one of them (medians 0.28, 0.14, 0.09 and 0.15 ms).

`VICTORY_JOIN_QUEUES` (opus-innovator's, off; build 04:05): a join its own queue cannot take further goes on with
the oldest first entry of another queue that can go, and back; never past a present, nor a signal alone. 141
(`VICTORY_AB=20,VICTORY_JOIN_QUEUES,VICTORY_JOIN_LISTS`, `VICTORY_JOIN_LISTS=128`, phases 3-16, the room, the guard's
cutscene and the crowded hall, 3,662-6,251 draws a frame; stopped by the scene's 6 minutes, no crash): the frame
-20.8 +-3.2 ms with draws as the covariate (median -21.3 +-3.3), each cycle -12.9, -20.2, -30.1; host submissions
16.0 to 8.0 a frame, the line thread's work 68.1 to 47.7 ms, joins going on with another queue's entries 11.7
times a frame. In the hall the phases with it run at 47-52 ms, those without at 73-88. The lists cap at 128:
-0.3 +-3.2, nothing. Pictures of each set of bits (`shots-ab.py`): the same scenes, no flicker or stale frames
seen.

Held on against off, and why the in-run figures misled: `[joinq-1129]`.

### The 64-lane port in the game (`[w64port-1129]`, 125, 126)

The port (`VICTORY_WAVE64_PORT=1`; VIctory-NVIDIA's 4f49709, 89cfae2, 64d4931, 8fc2254 and 4e533e7, ported by a
subagent): offline, 25 of the 27 compute programs refused on a 32-lane host now translate, and with the switches
unset all 2,763 translations are unchanged. In the room (125, NVIDIA default, warmed with it): `02384a60fda6f2d0`,
`369cbe906ea72764`, `5dc3b25986622949` and `6f225b641c5b0708` are bound and run; only `6b82bc7d22016cb5` (more
group memory than the card has) is still refused. 17.9 fps, within the default's range (16.6-19); no crash. The
room's shots look as before: these are particle, decal and water programs, which the room hardly has. Kept off
until a scene with water and particles shows it.

`VICTORY_LOOPS_WAVE=2` on top (126; it changes about 1,000 compute programs, the shadow mask and ray-trace ones among
them): the player and the bunks in front of her drawn as a smeared, glowing ghost in every shot from the turn on,
12.67 fps, and the sun's 8-pixel blocks on the far wall as before. So the loop fix is not the blocks' cure, and in
its widest form it breaks other programs. `=1` (only the console's 64-lane programs) is what the port uses by itself
and is enough; `=2` stays off. The blocks' lead now: the four tile programs' inputs, not how their loops run.

### People drawn black, and copies stale after a refresh (`[blackppl-1129]`, `[refcheck-1129]`, opus-researcher's, 127, 128)

In 116 one shot showed the player and an inmate near-black (the same moment lit in 115, 98 and 99), within a second
of a batch of new texture slots found changed 12 frames after their upload. 127 took 16 shots half a second apart
over the turn (and logged every such change, `VICTORY_RECHECK_SAY_ALL=1`): the people are lit in all of them, and
that run's batch came at the window step, not in the burst. 116's black shot was taken at or before its batch's
upload, not inside the 12 frames after it, so "stale after upload" does not fit the timing; "drawn before the new
textures are on the card" may [guess]. Parked; the warning now names its frame, to match frame shots in a later run.

`VICTORY_REFRESH_CHECK=1` (after each refresh trusted to the watch or the guards, the first 256 bytes of every
64 KiB block compared with title memory), 150 s in the room at 7.8 fps under the check: no copy stale three times
in a row. So writes the watch misses are not behind the missing people and still faces, as far as the sample sees;
the 0x1c8 pipelines stay the lead.

### Textures the title paints through another address (`[recheck-1129]`, opus-researcher's, 164)

**From the code.** Some textures picked by index have pages the title also shows at another address. The write watch
never sees a repaint made through that other address. Only the looks after the upload find one (`RECHECK_FRAMES` in
`draw.rs`, at 4, 12, 40, 120 and 400 frames). The looks have two gaps:
- A look hashes three 16 KiB windows of a texture over 48 KiB (`texture::fingerprint`), so a change between the
  windows is never seen.
- After the last look the slot leaves the queue, so a later repaint stays off the card for the rest of the run.

**156** (`20261129-061441-touched.log`, read after the run): the warning "changed after its upload with nothing to
tell of it" reached its cap of 200 by frame 1757. The same textures came back again and again (one address 13 times),
0.5 to 8 MB each, with 9 to 127 blocks shown elsewhere. A face texture frozen this way would explain the still faces
[guess].

**`VICTORY_RECHECK_ELSEWHERE=1`** (new, off by default). It covers only slots with a page shown elsewhere:
- the look reads every byte (`texture::fingerprint_whole`);
- past the old last look, the slot is looked at again every 120 frames;
- its log line counts the changes the old rule would have missed.

**Run 164** (`20261129-072417-roomcheck.log`). Set-up:
- build 07:23 of 0e1213a, with this change uncommitted;
- the room scene, the NVIDIA defaults and the run script's switches;
- a UAV peek (`VICTORY_PEEK_UAV`) in the same run.

Over its 1 min 51 s of lines:
- 40,291 slots covered and 383,816 looks; 19,730 slots looked at past the old last look.
- 4 changes the three windows did not see, in three slots (0.2, 2.2 and 3.7 MB, the last twice), all at the first look
  after an upload.
- 6 changes found past the old last look, all in frame 1984: three slots that go together (2.2 MB and twice
  0.5 MB, 34 and 9 blocks shown elsewhere), each counted twice in that frame. These are the sizes of 156's most
  repeated textures. The windows did see these changes; the old rule had stopped looking.
- No picture was compared: the room has no face close up.

So both gaps occur in the room.

**Cost: not measured.**
- 164 drew about 6,000 draws a frame against 156's 2,700 to 3,000, and the peek ran too. Its 57 to 74 ms a frame
  says nothing of the switch.
- The heap pass's texture part took 8 to 14 ms a frame against 2 to 4 in 156, on the thread beside the recording.
- Waiting for that pass at the lists' close took 2 to 8 ms a frame against 7 to 9.
- The likely cost is covering 40,000 slots, not only the few the title repaints [EST]. A cheaper form would cover only
  slots already found changed once.

**What follows:** kept off. Next is the user's face scene, on against off, for both the picture and the cost. The path
is shared with AMD, which this PC cannot test.

### More windows in mapped card memory, and a core of its own (`[winroom-1128]`, `[lanecore-1128]`, 112, 113 against 111)

Both opus-innovator's. `VICTORY_WINDOWS_ROOM_PERCENT=90` (new, default 80: the line under which windows go to
card memory, now a switch) put 4,096 MB of windows in BAR memory (the cap) against 2,892, with fewer host
textures alive (4,421 MB against 5,461) and no visible loss in the shots; refreshes stayed at 21.6 against 22.1 GB
a frame, and fps 16.57 against 17.0: the windows it adds are not the ones refreshed. Off.
`VICTORY_LANE_CORE=1` (the submitting thread alone on the last performance core, every other thread off it):
16.33 fps against 17.0; the thread's total 53.8 against 51.7 ms, its lists 29.9 against 27.5. It is no faster
alone, so the other half of its core is not what slows it. Off.

### The title's throttle asleep (`[throttle-1128]`, opus-innovator's, 114/115): off

`VICTORY_THROTTLE_WAIT=1`: the title's frame throttle (one monitorx and one mwaitx place, trapped on this Intel
CPU) waits on an address our landing writes wake, with a 2 ms cap, instead of spinning on a performance core.
340-344 waits a second, 28 % ended by a change (about 570 us), the rest at the cap; about 548 ms a second asleep,
so the title really waits on our pipeline every frame. 17.79 fps against 18.4 on the same build, the submitting
thread 51.6 against 50.5 ms: the spinner took nothing the frame needed. Off; the title-threads lane is closed.

### The allocator journal, cheaper (`[allocj2-1129]`, opus-researcher's, 116-119, 121, 123): off

Patch -6 stopped the guards asking Windows whether an open allocator block is a view (the watch's time 18-24 ms
under `=1` in 110 against 8.2 in 116). With it, `=1` and `VICTORY_ALLOC_JOURNAL_KEEP=1` (116, a ceiling: KEEP=1
can leave a few late writes untold) took the submitting thread to 47.4 ms against 50.5 (115, default), and KEEP=4
(117) back to 51.6: the 4x repeat tells 23 MB a frame against 5.7. Patches -7/-8 make the late writers (the title's
per-thread list leaf, port 2's stubs, a table copy) mark the 4 KiB parts they write, and -9 counts the check's own
timing apart. In 121, with KEEP=1: first writes untold 0.00-0.06, but changed 64-byte pieces still 35-69 a frame
untold (0.4-12.6 of them only the check's timing); KEEP=2 3.25 or less, KEEP=4 0. Not yet a candidate.

Run 123-trust settles it: log 20261129-011936-trust, the 01:08 build (c423b63 with -10), the NVIDIA defaults and
the run script's switches as in 122. `=1` with `VICTORY_AB=30,VICTORY_ALLOC_TRUST,VICTORY_ALLOC_KEEP_ONE` (new
in -10, both `VICTORY_AB`'s only), 18 phases of 30 s:
- **The switches:** the journal is trusted only in TRUST's phases, and the guards keep the allocator's blocks in the
  others. KEEP is 1 in KEEP_ONE's phases, else 2.
- **What stays on:** the hooks and marks run in every phase, so the run measures the trust alone, not `=1`
  against the default.
- **How much was told:** 7.3 MB a frame with KEEP=2 and 4.5 with KEEP=1, in the trusted phases.

Fitted over phases 2-15, with draws a frame as the covariate and a trend. Phase 16 was disturbed, at the same
8-minute spot as in 120 and 122:

| | TRUST | KEEP=1 over KEEP=2 |
|---|---|---|
| frame, median (opus-worker's `ab-read.py`) | -0.4 to -1.7 ms, ±1.2-1.3 | -0.5 to +1.4, ±1.2-1.3 |
| frame, median (opus-researcher's fit) | -1.05, ±1.6 | +0.0, ±1.7 |
| the submitting thread's work | -0.3, ±2.1 | -0.2, ±2.2 |

The thread's work runs about 3.7 ms under the mean frame in every phase. The run predates the phase-order fix of
122: TRUST was the first switch (it alternates every phase), and KEEP_ONE the last, so the KEEP_ONE figure can be
1-2 ms off [EST].

- **The verdict:** 116's -3.1 ms of the thread came across runs and does not hold within one. The trust is worth 0
  to -1.7 ms of frame, inside ±2, and KEEP=1 adds nothing over KEEP=2.
- **What stops:** `=1` is off. The traps patch (-11, a check-only trap switch, to name the writers KEEP=1 misses)
  was not applied.
- **What stays in the tree, off:** the check (`=2`), the marks and the two `VICTORY_AB` switches.
- **What it taught:** the trust takes the guards' faults off the title's threads (about 150 a frame in the heap,
  110), but the frame waits on the submitting thread (`[causal-1129]`). Telling it fewer bytes (4.5 MB against the
  guards' 9.4 [EST]) did not shorten it measurably either.

### Port 1 on the card (`[nsight-port1-1129]`, opus-innovator's, reading only)

One GPU Trace frame with `VICTORY_PORT_CONSTANTS=1` (`probes\nsight-20261129-000553-port1`, the 23:56 build of 760c996
with the throttle patch, off; the trace script's switches and the NVIDIA defaults; the sunroom save at 170 s),
against the default frame of `[nsight2-1128]` (23:15). The run's own lines: 7.3-7.7 fps, the card 97-100 % busy,
port 1's one region (185 MB) in place.

| one frame | default | port 1 |
|---|---|---|
| the title's draws | 10.4 ms (1,391 actions) | 69.4 ms (1,490) |
| the title's dispatches | 15.7 ms | 53.8 ms |
| our copies and passes | 5.5 ms | 4.0 ms |
| PCIe read / write | 54 / 85 MB | 104 / 201 MB |

- The cost is spread over the title's passes, not a few: the longest takes 4.3 ms; the long ones run at 0.3-8 % SM
  throughput, and each moves only 0.4-5.7 MB over the bus. Every pass waits on reads of the heap in the PC's
  memory: its constants, and the skinned vertices that the skinning passes write there (port 1's own notes) and
  the draws read back. Draws are 6.7 times slower, dispatches 3.4.
- So shaders cannot read this heap in place, with resizable BAR or without. Port 1's CPU saving could only be kept
  with a copy in the card's memory that the shaders read, filled from the in-place heap by copy-engine pulls of the
  pages the title wrote (no compare on the CPU, nothing taken or sent). Not tried; a large change.
- In the same run, copies in the card's memory still took 9.7-10.6 ms a frame with the 174 MB buffer in place.
  Most of that part is not this buffer.
- Seen in both frames: shaders rewrite the title's 21 MB committed buffer (the one `VICTORY_RESOURCE_WATCH`
  watches) every frame, and all of it is fetched back (321 pieces, 21 MB a frame). The write watch then finds its
  321 pages written, and a refresh compares 21 MB (1.6 ms a frame) to find nothing changed. Whether anything on the
  CPU reads this buffer is the next question: if nothing does, the fetch, its merge on the landing threads and the
  echo can go.

### The submitting thread is the wall: causal probes (`[causal-1129]`, opus-innovator's, 120)

Tonight's cuts to the submitting thread never moved fps, so the question was whether the frame waits on that
thread at all. Two new probes slow one stage on purpose and measure how much of the delay reaches the frame, as
the causal profiler Coz does. Both are diagnostics only and off unless set:
- `VICTORY_DELAY_SUBMIT_US` spins at the start of each submission, under the submission lock (600 µs in the
  alternation);
- `VICTORY_DELAY_PRESENT_US` spins in the title's present, before anything else (10 ms).

Run 120-causal: the 00:42 build of 760c996 and the shared tree's changes (all off), the NVIDIA defaults and the
run script's switches, the sunroom save (after-1338), Series S profile. `VICTORY_AB=30,VICTORY_DELAY_SUBMIT_US,
VICTORY_DELAY_PRESENT_US` gave 18 phases of 30 s, all four combinations about four times each, in one run.

- Phases 0 and 1 were still loading (4 and 107 draws a frame), and are left out.
- Three phases have a p90 above 100 ms (hitches: 6, 16, 17), and are left out too.
- The scene was not still: draws fell from about 6,300 a frame to 2,000 over the run. So the effects are fitted
  over the phases with a trend term (by phase number, or by draws), not read off one pair.

| probe | put in a frame | the frame grew (13 phases) | share that reached the frame |
|---|---|---|---|
| submit, 600 µs a submission | 9.2-9.6 ms (15.4-16.1 submissions a frame, from its count lines) | +7.8 to +9.0 ms, ±1.6-2.0 | 83-95 % |
| present, 10 ms | 10 ms | +0.6 to +2.8 ms, ±1.6-2.1 | 6-28 % |

- **What it means:** the submitting thread is the frame's wall, and the title's own thread waits on us: it has
  slack, which fits its present waiting about 21 ms a frame for the previous frame's send (tl-1128b). About 0.9 ms
  of every ms taken off the submitting thread should reach the frame, until the title's slack runs out: over
  7 ms, by the present probe.
- **Why the earlier cuts showed nothing:** the cuts that left the thread's own total smaller, such as
  `[touched-1128]`'s -2.9 ms, should have given about -2.5 ms a frame [EST]. That is below what two separate runs
  can resolve (±7-9 % each). The ones whose saving the thread's other parts took back, such as
  `VICTORY_SEND_BESIDE` and the core of its own, saved nothing to transmit.
- **What this changes:**
  - Small cuts that leave the thread's total smaller are real gains, opus-researcher's KEEP=1 journal (about
    -3 ms of the thread) among them.
  - Measure them inside one run with `VICTORY_AB`, read paired or fitted (`ab-read.py`), not across runs. Here 13
    phases resolved effects of about ±2 ms.
  - Judge every cut by the thread's total, not by one of its parts.
- **Caveat:** the spin holds the submission lock. A cut to work done outside the lock may transmit less.
- **Caveat on the phase order** (found in run 122, `[touchprio-1129]`): `VICTORY_AB` counted the combinations
  upward in every round, so the last switch was on only in the second half of each round. The submit probe was
  the first switch, which alternates every phase, so its +7.8 to +9.0 stands. The present probe was the last
  switch, and a scene that lightens through a round would make it read 1-2 ms too small [EST]; "mostly slack"
  stands. Rounds now alternate up and down (`ab.rs`, `combination`).
- **Caveat on a build beside the run** (reported by opus-worker's wave64 helper): a shader build and translation of
  about 5 minutes began one second before run 120. It ran beside the loading and room phases 2-9 [EST from its
  length]; the lock that should have kept them apart was taken twice, and `run.ps1` now takes it atomically.
  Fitted over phases 10-15 alone, after it (six phases, so the ± is rough): submit +8.2 to +8.3 ±0.9 ms of
  9.2-9.6, about 85-90 %; present +2.9 to +3.0 ±0.9 of 10, about 30 %. The submitting thread is the wall either
  way. The title's thread has some 7 ms of slack, not all 10.
- **Not tried:** making the thread a wall no more by splitting its chain over more threads, rather than cutting
  its parts.

### Three cuts to the wall in one run (`[touchprio-1129]`, opus-innovator's, 122)

Run 122-touchprio: the 01:08 build of the shared tree, with opus-researcher's -10, the NVIDIA defaults and the run
script's switches, the sunroom save, Series S profile. `VICTORY_AB=30` alternated three switches over 18 phases of
30 s, two full rounds of the eight combinations:
- `VICTORY_CARD_TOUCHED=1`, which can now join the alternation: while it is named, its bits are kept in every
  phase, so a phase that takes the list after one that walked misses nothing;
- `VICTORY_CHAIN_PRIORITY=1` (new): the wide threads above normal, the eight list threads below normal;
- `VICTORY_JOIN_PARTS` (8 parts when on).

All three acted:
- the ranking logged `on=` at each change, covering 13 threads;
- in JOIN's phases 13-18 of about 29 submissions a frame were prepared with the one before, and none in the other
  phases.

**The first fit misled.** Over all phases with a trend term it gave JOIN -7.2 ±2.7 ms and CHAIN -4.1. Two faults:
- the alternation counted the combinations upward in every round, so JOIN, the last switch, was on only in each
  round's second half, while the scene lightened through each round (round 1: 4,774 draws a frame down to 2,063;
  about 3 ms a frame per 1,000 draws);
- phases 16 and 17, both with JOIN off, were disturbed: the submitting thread worked 67 ms a frame in them,
  against 40-54 everywhere else. Run 120's phases 16-17 were too, at the same point, about 8 minutes into the
  room. What grows there is the refreshes: the lists' steps 33-39 ms against 20-23, the title's bytes under
  flights' writes up to 8.4 ms against 2.2-3.9. The title writes more of its memory then, likely a scene event.
  A/B runs in this room should end their measured window before about 7.5 minutes.

Phases 2-15, with draws a frame as the scene's covariate:

| switch | frame, median | the submitting thread's work |
|---|---|---|
| `VICTORY_JOIN_PARTS` | -1.6 to -1.9 ms, ±1.0 | -1.8 to -2.0 ms, ±1.2 |
| `VICTORY_CARD_TOUCHED` | -0.9 to -1.3, ±0.9 | -1.5 to -1.9, ±1.1 |
| `VICTORY_CHAIN_PRIORITY` | +0.3 to +0.9, ±1.0 | +0.1 to +0.7, ±1.2 |

- **CHAIN_PRIORITY:** no gain. Off.
- **JOIN_PARTS and CARD_TOUCHED:** about 1.5-2 ms each, about 1.5σ each. They are measured again in 124 on their
  own, with the fixed order, before either goes on by default. The picture with JOIN needs a look too: a joined
  part's refresh runs in front of the first part.
- **Method, now fixed:**
  - `ab.rs` alternates rounds up and down, so a steady drift falls out over two rounds;
  - `tools-bc\ab-read.py` takes a last phase to use, fits with draws a frame as the covariate, and prints each
    fit's largest residuals to spot a disturbed phase.

### The three again, and what a pull by the card could take (`[joincl-1129]`, `[pull-1129]`, opus-innovator's reading of 124)

Run 124-joincl: opus-worker's 01:50 build (the shared tree with ab-fold, closed-lists, pullcount and the wave64
port, all its switches off), the NVIDIA defaults and the run script's switches, the sunroom save, Series S
profile. `VICTORY_AB=20` alternated `VICTORY_JOIN_PARTS`, `VICTORY_CARD_TOUCHED` and `VICTORY_CLOSED_LISTS`
over 25 phases, in the folded order.

- **Phases left out:**
  - 1-2 were loading (8 and 561 draws a frame); phase 1's 33.4 ms is what made JOIN look like -12 ms pooled;
  - 23-24 were the heavy minutes again (p90 72 and 70 ms, mean 2-3 ms over the median), both with all three
    on, with residuals of +6.2 and +5.6 ms. They pulled every switch toward 0 in the fit over all phases.
- **Phases 3-22, draws a frame as the covariate** (resid sd 2.0 ms; the trend fit agrees within 0.4):

  | switch | frame, mean | frame, median |
  |---|---|---|
  | `VICTORY_JOIN_PARTS` (8) | -2.3 ±0.9 ms | -2.3 ±0.9 |
  | `VICTORY_CLOSED_LISTS` | -2.7 ±0.9 | -3.0 ±0.9 |
  | `VICTORY_CARD_TOUCHED` | +0.2 ±0.9 | +0.5 ±0.9 |

- **What follows:**
  - JOIN is already on in every run through `play.ps1` (8 parts), and 124 confirms that's right;
  - CLOSED_LISTS (opus-researcher's) became an NVIDIA default (opus-worker);
  - CARD_TOUCHED is off for good: 122's -1 did not come back.
  - The fit with pair interactions rests on only two phases with all three off (15 and 16), and is not
    trusted.
- **Where each gain comes from.** The same fit of the submitting thread's work a frame (the
  `VICTORY_ASYNC_SUBMIT` line's "that thread worked", resid sd 1.7, about ±0.8):
  - JOIN: -2.4 ms of work for -2.3 of frame, so its gain is that thread's work, as the causal probes predict;
  - CLOSED_LISTS: -0.3 of work for -2.7 of frame, so its gain is in what the chain waits for, not in that
    thread's work;
  - CARD_TOUCHED: -0.1 of work. It does cut its own stage (opus-researcher's reading of the same phases, raw
    means): "for copies in the card's memory" 8.1 ms a frame on against 10.8 off, in all 20 phases. But four
    later stages grow by about as much: the lists' steps +1.2, the title's bytes under flights' writes +0.4,
    asking the write watch +0.3, planning steps done on the card +0.3. The refresh counts were about 15 %
    higher in its phases with like draws, so either those phases had more to refresh, or the cost moved and
    was not removed (a guess: the full walk warmed each copy's lines for the later stages). Not followed up.

  So "that thread worked" is not the whole wall: its waits are on the chain too.

**The 174 MB heap's refreshes, counted** (pullcount, diagnostics only). Per frame, in a block from the middle of
124, for copies of 64 MiB and more (the heap, 0x62c0000+0xae00000, is nearly all of it):
- 21.3 refreshes found 96.7 runs of written 64 KiB pages, 12.1 MB; the longest run was 17 pages;
- 2.9 of the runs held 4 KiB pages that shaders' results had been put back into (0.31 MB);
- the same 12.1 MB went up today as 562 pieces, and the heap's refreshes took 4.95 ms a frame ("copied from").

So a pull by the card (copy engine commands reading the written runs straight from title memory opened in
place, as port 1 opens it, into the card's copy) would make about 98 copies a frame against 562, with no read of
title memory by the CPU and no second copy in `send::take`. It would go where today's copies go, in
`card_before`'s list on the drawing queue, so it adds no fence.

**Two hazards, found in the code before any of it was written:**
1. **Our own copies.** The title's buffer copies are done by us on the CPU when a submission is prepared
   (`run_deferred`, `Step::Copy`; placed copies), into title memory. With the relay, later submissions are
   prepared, and their copies done, before an earlier one runs on the card. A pull reads title memory when the
   card runs, so an earlier submission's draws would read a later copy's value. That is what
   `VICTORY_SEND_OWN` exists to stop (`host/send.rs`). The title's own CPU writes are safe, as on the console:
   the relay writes the title's fences only after landing.
2. **The compare under shader writes.** `merge_under_writes` finds the title's bytes under declared shader
   writes by comparing title memory with the copy's CPU side. A pull leaves the CPU side as it was, so a pulled
   page later declared written would be compared with old bytes, and stale title bytes would go over shader
   output. `resend` (`memory.rs`) sends the CPU side as it is, and needs the same care.

A pull is therefore safe only on pages that our copies never wrote and shaders were never declared to write,
and that hold nothing landed.

**Measured: nothing to take (pullcount2, run 129-newdef, build 6bc39bb, the new NVIDIA defaults, the sunroom
save).** Per frame, in a mid-run block:
- 72.0 refreshes of the heap found 124.4 runs, 16.4 MB;
- 0 MB of them were in pages our copies ever wrote: hazard 1 is empty for this heap;
- all 16.4 MB were in pages shaders were ever declared to write, and those pages are 182 MB, the whole heap;
- 0.3 runs (0.0 MB) were clear of all three.

The title's skinning passes declare views of the whole heap, so every page of it has a declared shader write
at some point, and the CPU side is needed for every page. No pull switch was written.

**The other form, thought through and dropped:** keep the reference on the card instead of the CPU, and have
the card compare the pulled title bytes with it and put in only the dwords that changed, in queue order, which
needs no merge under writes. It fails on timing. The relay lands a flight's shader output into title memory
on its own thread, at no fixed point in the card's queue. A copy the card makes when it runs a submission
then reads either the title's old bytes or the landed ones, and cannot tell a landed byte from one the title
wrote. A landed byte read as the title's would go over a later flight's output. Today's path reads title memory
when the submission is prepared, under the same locks the landing takes, which is why it has no such race.

**Learned on the way:** every refresh of the heap in 129 had its range taken whole before (72.0 of 72.0). So
opus-researcher's walk of only the pages noted since then (reply 17) would apply to every one of them.

### Also tried today, no gain

`VICTORY_WIDE_SPIN=50` (16.07 against 16.67), `VICTORY_JOIN_PARTS=16` (14.15 against 14.47). The structure
builder's late sizes: Neon's Fix 1b v2 (`VICTORY_BVH_SIZES_FENCE=1`, sizes landed in `send_late`) took pages
with no copy from about 300 to about 100 a frame at 12.02 fps (builder alone 13.63); Fix 1a
(`VICTORY_BVH_SIZES_TRAP=1`, the size pages trapped) took them to 2.6-10.6 at 13.52, with 200 faults of about
24 ms. The sun blocks stay with all three: the late sizes are not their cause. Both off.

## The heap's memory machinery, rewritten (`[rhiport-1129]`, opus-memory's, runs 301-306): off

`VICTORY_RHI_PORT` (option 3 of the memory direction), off by default, NVIDIA only. Brief, plan and log are in
`F:\Dev\victory-data\briefs\memory-direction\` (`PROGRESS.md`). Run 306 was the direction's last run; it stops
here under the 10 ms rule. Every figure is from this PC (RTX 5070 Ti), on the worktree `memory-direction`, on
top of e10c0cb, with the base switches and `cache-memory-direction`.

**Where the frame went, the starting point.** The 185 MB heap is section views of physical pages, and the
kernel's write watch refuses those, so guards were the only way to find the title's writes. The timeline
(timeline-163, all threads, per frame) puts the guard machinery at about 42 ms: faults 23.8, guard asks 6.8,
`VirtualProtect` 4.9, guard-lock waits 6.6. The heap splits into five regions by the title's own protections
(0x1004, 0x1404, 0x8404, 0x2404, 0x2004): the 174 MB buffer is region 3 (27 MB, the ring, no GPU bit),
region 4 (47 MB, 0x2404) and region 5 (100 MB, 0x2004).

**What was built, all off by default:**
- `VICTORY_RHI_PORT=1|2`: xmem tells victory-gpu every allocation with the protection asked for.
  - `=1` cuts the shaders' declared writes out of memory without the GPU-write bit 0x2000.
  - `=2` only counts.
- **The heap born write-watched (R1):** the split parts with GPU bits get private `MEM_WRITE_WATCH` memory in
  place of views, with the pages' bytes (`victory-hle` `modules/xmem/watched.rs`). The kernel then finds the
  title's writes with no guards.
  - An alias or a 5th remap gives a part back to a view.
  - DirectStorage writes are mirrored into the part.
- `VICTORY_RHI_GUARDS`: the guards over the parts anyway, so one run compares the two finders.
- `VICTORY_RHI_CENSUS=<s>`: 1,200 frames of guard faults by region and site.
- `VICTORY_ALLOC_ALIGN=16`: the ring's pieces on 16 bytes.
- **The full form,** `VICTORY_RHI_PULL`: blocks only the title's CPU writes go to the card's copies by
  copy-queue pulls from the part opened in place, not through the CPU sides.
  - Blocks we or the shaders write are never pulled.
  - A part is let go before it is freed.

**What is proven safe:**
- 301 (`=2`): no missed write in any protection without the GPU bit, and 0 bytes of title copies into such
  memory. No 64 KiB block anywhere is written by the GPU alone.
- 305: no write-watch miss in the heap (the sampled refresh check's 3 stale warnings were 4 MB windows outside
  it); no part given back.
- 306: the picture was right into the corridor with the guard, in every phase (opus-worker's reading of the
  shots, reported).
- Tests on this PC:
  - a split part is watched and keeps its pages' bytes; an unmap keeps them; an alias hands the part back to a
    view with its bytes;
  - a range across write-watched parts is the kernel's (`watch.rs`; it failed before the fix of 304);
  - in place on WARP, write-watched memory opens as a heap, the card reads bytes written afterwards, and the
    watch still sees writes.

**Faults found, and what they were:**
- **304 (about 1,000 ms a frame, 4 GB of copies a frame).** `GetWriteWatch` refuses a range across
  reservations (error 87), and the 174 MB buffer spans three parts; the guards took only `MEM_MAPPED` memory.
  So every refresh copied the buffer whole. Fixed: one ask per part (`rhi_port::private_parts`), and the guards
  take the parts.
- **305 (136 ms a frame).** I had tied the sampled refresh check (`VICTORY_REFRESH_CHECK`) to `=2`; it halves
  the frame rate. Untied.
- **While the card holds a part open as a heap, `VirtualProtect` inside it fails** (WARP probe: "read-only
  inside the part false"). So pulls and guards can't share memory: pulls stay off while `VICTORY_RHI_GUARDS` is
  on, and a guards phase first lets the parts go (`rhi_port::guards_close`).
- **306: no pull ever ran.** The log shows "0 runs pulled … parts opened 0" in every phase. Two causes, both in
  the log:
  1. `OpenExistingHeapFromAddress` on a part (start 0x1d960000, 28 MB) gave E_INVALIDARG (0x80070057) on the
     card. On WARP, memory reserved straight with `MEM_WRITE_WATCH` opens fine. These parts replace a
     placeholder, and whether that or the driver makes the difference is not known.
  2. `shader_writes` marks blocks never-pull before the cut, not after. The 9.8 GB a frame of declared writes
     put 2,784 blocks of 64 KiB (174 MB, nearly the whole heap) out of reach in the first frames.

  So 306's PULL phases measured the kernel path, and **the full form is unmeasured**.

**What was measured:**
- 302 (`VICTORY_AB=30`, cutscenes; the path missed the room):
  - the cut: -0.7 ±1.7 ms;
  - `VICTORY_ALLOC_TRUST`: -4.4 ±1.8 ms.
- 306 (`VICTORY_RHI_PORT=1`, `VICTORY_AB=15,VICTORY_RHI_GUARDS,VICTORY_RHI_PULL`, 120 s of play, build
  20261129-1622-mem, log `20261129-164211-306-rhipull.log`). Loaded phases, mean ms (draws a frame):

  | Phases | First | Second |
  |---|---|---|
  | guards (today's path) | 62.9 (3,944) | 66.4 (5,286) |
  | kernel | 55.2 (4,202) | 86.6 (5,196; a hitch, p90 134.6) |
  | "pull" (in fact the kernel path, see above) | 63.0 (4,298) | 56.5 (4,314) |
  | guards and pull (pull refuses: guards) | 48.8 (3,494) | 50.8 (3,258) |

  - Per 1,000 draws all four sit at about 13-16 ms, at most about 5 ms apart (opus-worker's fit, reported).
  - **The write-watched heap does not beat the guards by 10 ms** in this scene.
  - 303 is no baseline: its play loop never ran (opus-worker).
- Census (305, guarded phases): 257 guard faults a frame at 365 sites.

**The full form, fixed and measured (307, reopened on the user's order "fix all the bugs that stop the fully
written version from running end to end"):**
- **The cause of 306's refusal, measured on the RTX 5070 Ti** (`inplace` test
  `card_parts_made_each_way_open_as_heaps`, `VICTORY_TEST_ADAPTER=NVIDIA`):
  - every way of making a part opens as a heap, and the card reads it: plain `VirtualAlloc`; xmem's split
    placeholder replaced, watched or not; the placeholder released, then `VirtualAlloc` at its address;
  - but **one read-only or `PAGE_GUARD` page anywhere in the allocation makes `OpenExistingHeapFromAddress`
    fail with E_INVALIDARG**, and made read-write again it opens. 306 opened the ring just after a GUARDS
    phase had left guards on it, and the refusal was cached for good.
- **Fixes:**
  - `pull_source` lifts the part's guards first (`watch::writing`; the blocks are then not known clean, so
    nothing is lost);
  - a refusal is retried each second and counted;
  - never-pull is marked after the cut;
  - the let-go no longer depends on the mode.
- **Out of the game** (`rhi_port` tests `card_pulls_run_end_to_end` and `warp_pulls_run_end_to_end`, on the
  card and on WARP, 3 passes in a row):
  - a guarded part is opened;
  - a copy-queue pull, the fence, the drawing queue's copy into the card's side and back to common, read
    back;
  - a CPU write, then a pull again with no call between;
  - let go, then protectable; reopened and pulled.
- **307** (build 20261129-1708-mem, log `20261129-171024-307-rhipull2.log`, `VICTORY_RHI_PORT=1`,
  `VICTORY_AB=15,VICTORY_RHI_GUARDS,VICTORY_RHI_PULL`, 120 s of play):
  - **The pulls ran:** 15-18 MB a frame in 720-911 runs as the pull line gave them, which read about five times too high (see `[image-1129]`): about 3-4 MB and 150-180 runs a frame [EST], 0 opens refused. The ring was opened once per pull
    stretch (3 opens; 2 let go at GUARDS phases). The 2,352 never-pull blocks are regions 4-5, which the
    shaders write.
  - **The picture was right** in the corridor and the cell (my look at the shots).
  - Loaded phases, mean ms (draws a frame):

    | Phases | First | Second | ms per 1,000 draws |
    |---|---|---|---|
    | guards (today's path) | 55.4 (4,426) | 58.0 (5,295) | 12.5, 11.0 |
    | kernel | 57.8 (5,286) | 57.3 (5,026) | 10.9, 11.4 |
    | pull | 56.7 (4,365) | 55.9 (4,585) | 13.0, 12.2 |

  - **Flat:** the means are within about 2 ms; per draw, pull is no better.
  - **What it teaches:** taking 15-18 MB a frame of the ring off the CPU copy path does not move the frame. On
    this scene, the copies' volume is not the wall.

**Not worth it, as measured:** the declared-write cut; the heap born write-watched in place of guards; the full
form (copy-engine pulls). All stay in the code, off by default, correct end to end.

## The card image (`[image-1129]`, opus-memory's, runs 308-316): runs end to end, twice as slow

`crates/victory-gpu/src/image.rs`, behind `VICTORY_CARD_IMAGE=1`. It is off by default, NVIDIA and the relay only, and untested on AMD. Every title buffer and window becomes a view of one 64 GiB reserved buffer on the card. Its 64 KiB tiles are mapped as the title uses memory. Each submission sends the CPU's changed dwords up through one scatter pass, and compares and lands the declared shader writes in one pass. opus-researcher's reply 8 sized it as the one lever of 10 ms or more [EST 12-15 ms off the frame]. The idea is xcl's (GPL-3.0, read only; no code taken).

**Faults found, each fixed:**
- **The write watch's page.** The watch answers in 64 KiB pages, and the plan read them as 4 KiB pages, so writes after the first send were never sent. The out-of-game test on the RTX 5070 Ti found it.
- **Typed views past 2^27 elements (309, 311, 312: the device removed, "the application made a call that is invalid", about 48-70 s in).**
  - A typed buffer view counts its first element from the start of its buffer, and the host takes at most 2^27 elements there.
  - Views of the image itself past its first 512 MiB broke this. These were R32 views of 64-257 elements at image slots 2 and up.
  - The fix: views are now made of a reserved buffer over their run of slots, its tiles mapped as the image's (`CopyTileMappings`, 58-61 such buffers).
  - Bisected with `VICTORY_CARD_IMAGE_KINDS=buffers` (diagnostics): buffers alone failed too. The D3D12 debug layer was not installed on this PC then (0x887A002D), so it could not name the call. It has been installed since, with the user's approval (29 Nov, evening), so `VICTORY_D3D12_DEBUG=1` works now.
- **Width and sizes.**
  - A view's width was the image's 64 GiB, so the check that refuses a view past its buffer's end no longer refused anything. It is now the copy's own end.
  - Two constant buffer sizes were cast to u32 from that width. They are now clamped.
- **Write-combined memory (313: 1.22 fps).** Shader writes into write-combined memory were compared and landed, though copies leave them on the card (`VICTORY_WC_NO_BACK`). 313 declared 2.3-2.8 GB a frame and landed 440-550 MB. They now stay in the image.

**Measured** (all with `VICTORY_AB=15,VICTORY_FSR_OWN_ON_CARD`, 120 s of play from the cell save):

| Run | Build | Image | fps (ms a frame) | Draws a frame | Lists' steps, ms | Refreshes, ms | Copies in the card's memory, ms |
|---|---|---|---|---|---|---|---|
| 308 | 1734-mem | off | 19.36 (52) | 1,982 | 22.2 | 14.0 | ~11 (307: 11.3-12.0) |
| 314 | 1810-mem | on | 9.59 (105) | 3,753 | 14.1 | 5.3 | 57.7 |
| 315 | 1815-mem | on, 4 KiB parts | 10.42 (97) | 5,969 | 15.9 | 6.1 | 67.0 |
| 316 | 1821-mem | on, reads in runs | 9.13 (111) | 5,531 | 12.9 | 4.1 | 74.8 |

- **Not a like-for-like pair.** Each run's 120 s ended at a different place in the scene, so draws differ, and the frame grows about 6 ms per 1,000 draws (reply 8). The pair cannot alternate in-run, because a buffer becomes a view or a copy once.
- **The buckets do say where the time went:**
  - the per-copy bookkeeping fell as predicted: the lists' steps from 22-30 ms to 13-16, and refreshes from 14-18 ms to 4-6;
  - the image's plan, counted under "copies in the card's memory", rose from about 11 ms to 58-75 ms on the submitting thread.
- **A correction (19:30):** the image's line, and `crate::rhi_port`'s pull line, were written every 5 s but divided by the frames of the last second only. Their per-frame figures read about five times too high: in 321 the line gave the plan 530 ms a frame, and the submitting thread's own count gave 105-110 ms. Divide this section's line figures (plans, pages, MB, landing time), and the pull line's in `[rhiport-1129]`, by about 5. The submitting thread's buckets in the table were right. Fixed from build 1933-mem.
- **What the plan does:** 83 plans a frame. They look at 67,000-81,000 pages of 4 KiB, which is 270-330 MB compared on the CPU against the reference. They send 48-62 MB, and land 12,000-20,000 pages (30-60 MB changed) in 190-280 ms on the landing thread.
- **The picture is right** (316's shots).

**The plan cut (321-326, builds 1832-1946-mem).** One change at a time, the newer ones switched in-run:
- **Landings noted at 4 KiB** (`VICTORY_CARD_IMAGE_LAND_BESIDE`): through our view of the title's pages, about 7,800 pages a frame marked sent. Flat (319, 320, 321).
- **The outside read's items:**
  - the title's pages read into the ring and compared there, on the 6 under-threads;
  - no 290 MB buffer, and no list per page;
  - the watch asked outside the tiles' lock.
  - The plan's compare fell to about 6 ms and its read to about 8, but asking stayed at 70-77 ms a frame (321, 322).
- **`VICTORY_RHI_PORT=1` under the image** (319): no change to the asking.
- **Asking the watch ahead for all of a plan's ranges** (`VICTORY_CARD_IMAGE_ASK_AHEAD`, 322 in-run): flat, -1.7 ms.
- **The walk** (`VICTORY_CARD_IMAGE_SPARSE`, 323-324 in-run):
  - Each plan walked every 4 KiB page of its ranges, 1.5 million a frame, for 12,000 looked at. The watch's answer names every page written since tracking began, not since the last send.
  - Now each 64 KiB watch page keeps the asking as of which a plan checked all 16 of its pages, and is left out until written again. `freed` forgets it and marks the memory to be walked whole.
  - 324: 69.1-71.2 ms on against 108.7-115.2 off, at like draws: **-42 ms**. 21,000 pages walked a frame. The plan is 34 ms: asking 17, reading 8, comparing 6.

**The like-scene pair** (325 off, 326 on, build 1946-mem, back to back, the same save and keys, `VICTORY_FSR_OWN_ON_CARD=1`, no in-run switching):

| | 325, image off | 326, image on |
|---|---|---|
| Frame | 20.61 fps, 49.1 ms | 12.64 fps, 79.5 ms |
| Draws a frame | 2,200-5,100 | 3,000-7,000 |
| Asking the write watch | 3.5-4.0 ms | 0.6-0.8 |
| Under flights' writes | 2.3-4.3 | 0.5-0.6 |
| Lists' steps (refreshes) | 18.0-22.5 (9.9-14.0) | 10.7-18.0 (3.8-7.5) |
| Copies in the card's memory (the image's plan inside) | 10.0-11.6 | 29.6-52.3 (plan 37-38) |
| On the GPU | 0.0-0.2 | 2.6-24.3 |

- **The image's prize outside its plan is about 20 ms a frame on the submitting thread:** asking -3, under flights' writes -3, the lists' steps -7, and the old card copies' ~10 ms.
- **The plan costs 37 ms,** the landing 37-39 ms on its own thread, and the card 3-24 ms of its scatter and compare.
- **The image is 30 ms a frame slower, as of 326.**
- **To be a gain, the plan must fall to about 5 ms** and the card's part must stay small. The plan's asking (17-20 ms) still reads every watch note of each range, and its read (8 ms) runs on one thread.

**After the pair (327-330, builds 2000-2017-mem):**
- **The read on the compare threads** (327 in-run; from build 20261129-2110-mem always so, each page read under its lock): the plan's read and compare fell from 9.7-12.8 ms to 6.3-7.3. The frame was flat, so the plan no longer bounds it.
- **The asking, split (327):** the kernel asked ahead about 2 ms, the watch's answers 4.5-5.5, the 4 KiB parts 0.05, and the walk itself 7-8.
- **The landing is real, not a units mismatch.** 326 landed 11.6-12.1 MB a frame of changed dwords. 325 (image off) put back about 3 MB: `VICTORY_EXACT_BACK` 2.3-3.0 MB plus 0.4-0.5 MB landed.
  - 328's census by 1 MiB of title memory: about 117 MiB, none above 0.9 MB, the same regions every frame.
  - 329 (`VICTORY_CARD_IMAGE_KINDS=buffers`): 62.3 ms a frame and 7.4-7.6 MB landed, so the windows carried about 4.5 MB.
  - Ruled out:
    - the picked writes (`VICTORY_PICKED_WRITES` is off);
    - title memory in place (`VICTORY_INPLACE` is off);
    - the title's copies at their place being landed twice (330, in-run: flat, taken back out).
  - The cause is open.
- **The card's wait:** the compare writes about 4 KB of results per changed page into the PC's memory, where `[importprobe-1129]` measured the card's stores at about 0.2 GB/s. It scales with the landing above. Writing them in video memory needs a copy of a size known only after the pass, so it is not built.

**Three in one run (331, build 20261129-2031-mem, in-run AB, 15 s phases):** the player was in another room than in 330, so only phases within 331 compare (p90 200-350 ms in every phase).
- **Results on the card** (`VICTORY_CARD_IMAGE_RESULTS_ON_CARD`): the compare writes a buffer in video memory, a small pass sets one predicate per piece, and predicated copies bring back only the pieces that hold entries. Medians were 94-98 ms with it and 99-109 without, about -8 ms (noisy). It stays on with the image. Its cost: about 1 GB more of video memory kept for results, because results are sized for every declared page.
- **Asking since the range's last plan** (`VICTORY_CARD_IMAGE_SINCE`): no gain. The answers took 5.7-8.2 ms (327: 4.5-5.5), because the journal still reads every note and only the answer is cut. It is now opt-in (`=1`).
- **The landing, by view:**
  - buffers 11.3-11.7 MB a frame, windows none, outside any view 0.05;
  - by size: under 64 KiB 0.6 MB, 64 KiB to 4 MiB 8.5-8.9 MB, 4 MiB and up 1.9-2.6 MB;
  - the buffers that land most, 0.4-0.9 MiB each with one declared range, land nearly their whole size every frame;
  - the image also sends 8.2-11.6 MB a frame up, so the CPU and the shaders rewrite about as much as each other.

  The old path's put-back compares the shader's bytes with title memory as it is now, and put back about 3 MB in 325. Why it puts back so much less for these buffers is still open.

**Landing and asking (332-333, builds 20261129-2041 and -2101-mem):**
- **332** (in-run AB over `VICTORY_CARD_IMAGE_LAND_SAME` and `VICTORY_CARD_IMAGE_LAND_SPREAD`):
  - 72.9 ms a frame;
  - the card's wait is gone (0-0.4 ms) with the results on the card;
  - the landing took 12-17 ms for 1.2-4.1 MB, and skipping dwords title memory already held left out about 2 MB;
  - both switches were within noise.
  - **The picture was wrong** at the play shot: purple blocks and speckled tiles in the shower room.
- **333** (in-run AB over `VICTORY_CARD_IMAGE_QUEUE`, a log of pages newly noted by the write watch's journal): flat.
  - The plan walked only about 1,100 watch pages a frame, but its asking stayed at 17-34 ms. Asking the watch range by range costs 5-11 ms even with no list returned, and the walk over about 19,000 4 KiB pages costs the rest.
  - Every declared range was already covered by a refresh (0.0 MB outside), so asking for the declared ranges adds nothing.
- **Stale pages** (`VICTORY_CARD_IMAGE_CHECK=1`, 333): each plan compared a sample of the pages it took as unchanged since their send with title memory.
  - Of about 190 pages sampled a frame, 0.03-0.16 differed, with the queue on and off alike.
  - Many differed in every dword.
  - The image holds stale pages. This fault is the likely cause of the wrong pictures, and it must be fixed before any timing counts.

**The stale pages fixed, and a fair pair (334-336, builds 20261129-2110 and -2121-mem):**
- **The fault:** the plan read each title page before taking the page's lock. A landing between the read and the compare left the reference holding the card's bytes while the read held the title's old ones, and those went up as the title's own change. Found in Neon's review and confirmed in the code.
- **The fix:** each page is now read under its lock.
- **The check after the fix:**
  - 334: 0.01-0.05 of about 190 sampled pages a frame still differed;
  - 336 asked the watch again for each such page, and every one had been written by the CPU after the plan's asking. That is not a fault: the next plan sends it;
  - 336 found no stale page in any of its 38 readings.
- **The pictures** were right in 334, 335 and 336, including the shower room that was wrong in 332.
- **Other fixes in the same builds:**
  - barriers before the scatter and after the compare;
  - landings give back without the plan's lock;
  - the relay leaves the image's views alone;
  - results sized at four times the peak (2,609 entries) instead of every declared page;
  - buffers only by default.
- **A corrected figure:** the `VICTORY_EXACT_BACK` line divides by one second's frames on a 5-second line, like the image's lines did, so 325 put back about 0.46-0.6 MB a frame, not 2.3-3.0.
- **The pair, same build and scene:**

  | Run | Image | Frame | Readings | Submitting thread prepares | Copies | The image's plan | Relay waited for the card |
  |---|---|---|---|---|---|---|---|
  | 335 | off | 68.0 ms | +-6.7 % | 33-40 ms | 13-17 ms, 41-52 MB | | 18 ms |
  | 336 | on | 79.5 ms | +-9.9 % | 37-44 ms | 7-10 ms, 19-25 MB | 23-24 ms (asking 13-14) | 20 ms |

  The image is correct now but not a win: its plan costs more on the submitting thread than the copies it saves. Asking the write watch, range by range, is the larger part of the plan.

**Why it is slow.**
- The write watch's 64 KiB grain makes every page of a written watch page a compare. The journal does not know the 4 KiB parts here: `parts_written` answered whole pages, and 315 compared as many pages as 314.
- Reading the pages in runs (316, one kernel call per run in place of one per page) did not move it. The cost is the compare and its bytes, not the calls.
- **Verdict so far:** as built, the image is not a gain, and it stays off by default. That is not a verdict on the design: outside the plan, the submitting thread's work fell to about 17-19 ms at 5,500-6,000 draws, and the plan itself was written serially (one thread, a lock and a list made per page, 316 added a 290 MB zeroed buffer a frame). The plan is being cut first (below).

**What is next, if it is pursued:**
- the CPU's writes at 4 KiB grain (the kernel's own grain) into the image's plan;
- or one plan per frame in place of one per submission;
- or the compare on the card.

Each is a design change of hours [EST], and none is measured.

**Cut further, then parked (337-351, builds 20261129-2133 to -2255-mem, the jail scene of 325):**

The plan was cut one cost a run. Each run was read by its own timers, because the frame
figures of these runs swing with time the title spends waiting (see "Baseline" below).

| Run | Build | What changed | What it did |
|---|---|---|---|
| 337 / 338 | 2133 | stop-loss pair; queue of new notes, askings joined | 59.7 off / 81.6 on; plan 28-32 ms |
| 339 | 1946 (kept) | 337's scene on 325's exe | 62.2 ms: the off floor moved with the run, not the build |
| 340 | 2149 | title frees told to the image; kept views' ranges as flying; queue opt-in | plan 23-27 ms; the asking split by timers |
| 341 | 2155 | landed pages not marked sent; askings joined (AB) | joined: 395 askings a frame against 550, answers 4-5 ms either way: flat, opt-in |
| 342 | 2217 | the compare reads through our view (AB) | about half the pages had one; comparing 8-10 against 6.5-10 ms: flat, opt-in |
| 343 | 2223 | timers on every stretch | compare 32-44 ms on its threads (about 4 us a page), 7-11 wall |
| 344 | 2229 | runs of pages read in one call under one lock (`READ_RUNS`, AB) | about 9 pages a call; at most 1 ms; kept on |
| 345 | 2229 | asked since each range's last plan (`SINCE`, AB) | the walk 0.9-1.4 against 2.3-2.8 ms; the asking 10.5-13.3 against 13-14.2; now on |
| 346 | 2239 | a stack profile | the plan 37 % of the submitting thread; a fifth of it in `pages_joined`'s sort |
| 347 | 2245 | the run-finding sort | the asking 9.3-11.7 ms |
| 348 | 2245 | queue against `SINCE` (AB) | answers 2.7-3.5 against 3.2-4.5 ms, the asking alike: `SINCE` stays |
| 349 | 2255 | written pages under no flight sent whole (`SEND_WHOLE=1`, AB) | compare wall 5.2-7.2 against 8.1 ms; 22-27 MB a frame sent against 5 |
| 350 / 351 | 2255 | fair pair, off then on (`SEND_WHOLE=1`, `CHECK=1`) | see below |

**The pair (350 off, 351 on; medians over the play, 35-36 readings each).** The picture was
right, and the check found no page stale in 35 readings.

| | 350 off | 351 on |
|---|---|---|
| Frame | 53.5 ms | 59.2 ms |
| Preparing | 35.6 ms | 41.7 ms |
| Our submitting thread worked | 42.1 ms | 50.9 ms |
| Copies | 13.8 ms, 47.6 MB | 8.0 ms, 20.2 MB |
| The image's plan | - | 20.1 ms (asking 9.9, compare 5.6, lists 2.5, before the asking 1.4) |
| The relay waited for the card | 17.7 ms | 18.1 ms |
| The image's landing, on the relay | - | 12.7 ms |

**Why it is parked: the cost is structural.**
- **What the image saves outside its plan.** About 11 ms a frame on the submitting thread
  (read by opus-worker from 350/351):
  - the copies: 13.8 down to 8.0 ms (the buffers' 27.4 MB a frame);
  - the asking for them: 4.1 down to 1.9 ms;
  - the reads under shader writes: 2-3 down to 0.6 ms;
  - the lists' steps: 23-27.5 down to 14-18 ms.

  With a 20 ms plan, the net is +8.8 ms.
- **What it gives back on the card.** Nothing measurable. The relay waits for the card as
  long with the image as without (18.1 against 17.7 ms). What shaders write and the CPU then
  reads was already small: about 0.5 MB a frame copied back.
- **Its floor.** The compare that moves the written bytes into the ring (5.6 ms), recording
  its lists (2.5) and its setup (1.4) come to about 9.5 ms. An asking that cannot reach 0
  comes on top; it is 9.9 ms now, over about 15 plans a frame. That floor is about the size
  of what the image saves.
- So the most it could reach is break-even, or a gain of a few ms [EST], and it buys no card
  time. It stays off by default (`VICTORY_CARD_IMAGE`).

**A write-watch gap found on the way (not the image's).** The check's one stale page across
338-348 was always 0xad23b0000. That physical page is mapped at seven other addresses, and it
differed only in its first two dwords (title 16913 and 26, the reference 17936 and 5). The
image never landed on it. The CPU wrote through another address, and no note reached this
one, although `VICTORY_VIEW_GUARD` guards a page's views together. The copies' path uses the
same watch, so it is likely exposed too. That is not checked yet.

**Baseline (`baseline-drift.md`, opus-worker's).** The image-off frame went from 48.6 ms
(325) to 60+ ms (339), on the same exe. Our submitting thread worked about 45 ms a frame in
both. The difference is the card idle because the title had not submitted yet: 0.4 ms against
15.1 ms a frame. It tracks title memory being remapped (texture refreshes read through the
kernel, 6 against 53 a frame), and it comes and goes from run to run. Judge image on against
off by the submitting thread's own work, not by the frame.

## Copies through the bus and refresh rounds left open (`[bar-rounds-1130]`, opus-memory's, 358-359)

From `next-lever-1129` (L1, L3). Builds 20261130-0031-mem and -0042-mem, image off, the jail scene of 350, AB in 15 s phases. Both are flat and stay off.

**L1, `VICTORY_CARD_BAR=<MiB>` (358): the premise does not hold.**
- **What it does.** Copies in the card's memory up to that size get their card side in card memory the CPU maps. While shaders were never declared to write a copy, a refresh writes what changed straight through the bus, once the card has run the last submission that sent the copy the old way. `VICTORY_CARD_BAR_WRITE` (AB) chooses the way; `VICTORY_CARD_BAR_CEILING` (diagnostics) drops them unsent.
- **The split it counts.** Copies shaders never write change 15-100 ranges and 0-4 MB a frame. Copies they write change 1,000-21,000 ranges and 17-22 MB. Through the bus went about 2 MB a frame in 0.4 ms on all threads.
- **Our submitting thread worked** 43.4 ms with neither bit and 43.9 with the bus alone (all seconds; 3-4 seconds a combination passed the gate).
- So the card bucket's 10 ms is the copies shaders write, which the bus cannot take.

**L3, `VICTORY_REFRESH_PAST_COPIES=1` (358, 359): flat.**
- **What it does.** A title copy, or a placed copy, whose destination no pending refresh covers, and is not shown at another address, leaves the round of refreshes open.
- **What ends the rounds** (`VICTORY_ROUND_COUNTS`), of about 40 a frame: a title copy 1-2.5, a placed copy 15-19, in front of the steps 16-18, else 4.
- **With the switch** 3-7 title copies and about 5 placed copies a frame left the round open, and the rounds stayed at about 40: the other placed copies write what a pending refresh covers.
- **359:** our submitting thread worked 41.8 ms off and 44.8 on (all seconds; no second passed the gate).

**Where a round's wall goes** (359, per frame, of 11.3-15.1 ms in all):
- the asking alone 0.3-0.5 ms (the brief's 2.7 ms is not there now);
- the jobs 29-50 ms on all threads;
- the submitting thread's own jobs 6.3-10.5 ms, then 1.8-4.8 ms waiting for the last;
- each round's longest job, summed, 7.1-9.6 ms. Of that:
  - kernel askings: 0 (they were asked ahead);
  - changing protections: 1.0-1.8 ms;
  - waiting for the guards: 0.0-0.3 ms;
  - textures: 3-6 rounds' longest;
  - copied: 13-20 MB, of 0.95-1.7 GB of ranges looked at.
- So the long jobs are not kernel calls. They are big ranges walked and copied. The submitting thread does about a fifth of the jobs, more than its eighth share: in small rounds the helpers start late.

## The textures finished at the end of each list (`[tex-finish-1130]`, opus-memory's, 381)

Build 20261130-0626-mem on 1db70db, image off, the jail scene of 350, no AB, `VICTORY_ROUND_WRITTEN_ONLY` on by the NVIDIA default. A calm run: 27 % and 24 % of seconds stalled (median 0.4 ms). Gated (45 seconds): frame 43.2 ms, our submitting thread worked 42.3.

**No cut: under 1 ms.** Medians a frame, first and later half:
- **The textures finished.** 0.75-0.78 ms in 214-223 calls (one per list).
- **The uploads claimed** (`finish_refresh`). 0.05 ms, for 376-398 textures looked at and 22-30 uploads.
- **The rest is the refresh.** It is that of the 52-65 textures still due at the end, already on several threads when two or more: about 12 us each, mostly the write watch asked whether a texture was written.
- **Placed copies.** With the default, the 24-25 placed copies now take 0.51-0.54 ms with what they bring on (1.77 in 377). The lists' own steps have no kind over 0.9 ms.

## Copies refresh first only what they write in (`[written-only-1130]`, opus-memory's, 379)

Build 20261130-0604-mem on 1db70db, image off, the jail scene of 350. AB in 15 s phases over `VICTORY_ROUND_WRITTEN_ONLY=1`, from 4,000 draws to the end. The title stalled in 93 % of the first half's seconds (median 10.0 ms) and 69 % of the later's (4.9), so few seconds passed the gate.

**What it does.** A title copy or a placed copy done on the CPU refreshes first only the pending refreshes whose range it writes in, and the others stay pending. What was refreshed in front and is written now loses that mark. A destination shown at another address still ends the round. The copies read their sources from title memory on the CPU (`host/place.rs` `Placed::prepare`, the title copy's `copy_mapped`), so a pending refresh of a source does not change them.

**Per frame, medians by phase:**

| | Off | On |
|---|---|---|
| Rounds | 40.3 | 20.7 |
| Ended by placed copies | 17.5 | 0 |
| Copies left open | 0 | 23.2 placed, 3.3 title |
| Refreshes they did first | 0 | 0.0 |
| Rounds refreshing the heap: in front, placed, other | 7.9, 1.6, 1.7 | 7.8, 0, 0 |
| Their wall | 8.2 ms | 7.7 |
| All rounds' wall | 12.1 ms | 11.0 |
| The lists' steps (in front, own, last flush) | 24.1 (11.6, 8.2, 0.7) | 23.0 (12.7, 6.3, 0.1) |
| Worked, gated (seconds) | 46.6 (7) | 44.5 (2) |

- **It cuts what was asked.** Half the rounds are gone. The heap is refreshed only in front of each submission now (6.9 ms apart against 4.7). The lists' steps went down 1.1 ms a frame.
- **The heap's refresh is not halved.** The rounds in front take up what the placed copies' rounds did (6.7 to 7.7 ms of wall): the title writes the same bytes, and they are refreshed later instead.
- **The picture.** The shots with it on (wait002, wait004, wait006, wait008) are as the others.
- **The counter's ends.** With it on, the rounds "after a title copy" went from 1.1 to 4.0 a frame, and "otherwise" from 5.0 to 0. This is the batch's first `ending`, never replaced now that no copy ends a round; they are the last flushes.
**380, the same AB without the round counters (same build): confirmed.** The title stalled in 29-30 % of seconds (median 0.4 ms), so many seconds passed the gate:

| | Off | On |
|---|---|---|
| Frame, gated | 46.6 ms | 44.9 |
| Worked, gated (seconds) | 45.2 (21) | 43.5 (17) |
| The lists' steps, all seconds | 24.2 | 22.4 |
| Rounds | 39.8 | 20.1 |

- **The gain:** about 1.7 ms a frame on the submitting thread, and as much on the frame.
- **The picture:** the shots with it on (wait002, 004, 006, 008) are as the others.
- **Now an NVIDIA default** (`crate::switch::NVIDIA_DEFAULTS`), off elsewhere; `VICTORY_ROUND_WRITTEN_ONLY=0` turns it off. It is shared logic, and this PC cannot test AMD.

## Why the heap is refreshed so often (`[why-heap-1130]`, opus-memory's, 378)

Build 20261130-0549-mem on 1db70db, image off, the jail scene of 350, no AB, counters only. The title stalled less than in the runs before: 33 % of the first half's seconds (median 0.5 ms), 22 % of the later's (0.3).

**What ends the rounds that refresh a big copy** (64 MB or more: the view heap), a frame, three lines at 2/5, 3/5 and 4/5 of the run:

| Ended by | Rounds | Their wall |
|---|---|---|
| In front of a submission's steps | 8.5-9.7 | 5.6-7.2 ms |
| A placed copy | 2.2-3.4 | 1.1-2.1 |
| Otherwise (the last flush and such) | 1.8-2.0 | 0.3 |
| A title copy | 0-0.5 | 0.0 |

- **How often.** About 13 such rounds a frame, 3.4-3.5 ms apart on average. Their refreshes copied 12-14 MB a frame of the heap.
- **The rounds in front** come once per submission (16-18 a frame) and refresh what its steps read. They are most of it.

**What the copies that end a round write** (title and placed copies done on the CPU, `Batch::title_copied`):
- **Placed copies.** 23-25 a frame ended a round, with 33-196 refreshes pending each. Only 0.02-0.05 of those pending refreshes a copy were in what it writes. None wrote in the heap's pending refresh, though 17-18 a frame had it pending. None was shown at another address.
- **Title copies.** 1.6-4.5 a frame, with nothing pending.
- **So a round is ended for one refresh in some twenty copies.** 358-359's `VICTORY_REFRESH_PAST_COPIES` left a round open only when no pending refresh at all was written in. Left open, the pending refreshes pile up, and a later copy writes in one of them, so it left only about 5 a frame open.

**The cut:** a copy refreshes first only the pending refreshes it writes in, and leaves the rest pending, the heap's among them (`VICTORY_ROUND_WRITTEN_ONLY`, 379, `[written-only-1130]`).

## The lists' own steps by kind (`[step-kinds-1130]`, opus-memory's, 377)

Build 20261130-0533-mem on 1db70db, image off, the jail scene of 350, no AB, counters only. Each step of `HostList::run_deferred` was timed with the refreshes it brought on. The title stalled in 29 % of the first half's seconds (median 0.5 ms) and 81 % of the later's (8.7).

**No kind is large.** The steps took 7.7-7.8 ms a frame, and their kinds add up to 5.8-6.2. The rest is the loop itself, and the timer's own two clock reads at some 30,000 steps a frame [EST about 1.5 ms]. Later half, a frame:

| Kind | ms | Steps |
|---|---|---|
| Placed copies (with the rounds they end) | 1.77 | 25 |
| Textures finished at the end | 1.02 | 226 |
| Shader writes (that copy's refresh, the snapshot) | 0.97 | 452 |
| Our steps on the host | 0.89 | 125 |
| Refreshes noted | 0.72 | 18,855 |
| Fills | 0.43 | 10,635 |
| Title copies | 0.29 | 3 |
| Textures noted | 0.10 | 396 |

- **None reaches 2 ms**, opus-worker's bar for what to study. That bar does not close cheap cuts: the placed copies (1.77 ms, mostly the refresh rounds they end) and the textures finished at the end (1.0-1.5) are still to be looked at for one.
- **The submitting thread is now spread thin.** Past the refresh rounds (about 11 ms a frame, the heap's guards and bytes at each round), no part of it is over 6 ms, and none of those parts has a part over 2.

## Planning the steps done on the card, by part (`[steps-parts-1130]`, opus-memory's, 376b)

Build 20261130-0514-mem on 1db70db, image off, the jail scene of 350, no AB, counters only. The title stalled in 70 % of the first half's seconds (median 7.4 ms) and 62 % of the later's (3.0). (376 before it ran the build before, as this one did not compile; it is void.)

**No large part.** The planning took 2.4 ms a frame on the submitting thread (1.2 to 3.4 between the quarters of its lines). 368's 4.4 was a heavier stretch. No part is over 0.6 ms, a frame in the later half:

| Part | ms |
|---|---|
| The steps and their plan (`does_of`, `plan`) | 0.58 |
| The list recorded | 0.51 |
| The slots (`constant_slot`, on 8 threads from 256 steps) | 0.43 |
| What holds their bytes (`holder`, `mapped`) | 0.33 |
| The refreshes (12 a frame, 76 MB looked at) | 0.18 |
| Whether in the way | 0.10 |
| What was written, taken from the line | 0.02 |

- **Calls.** 16 calls a frame; 6-7 of them took steps, 2,550-2,800 steps in all (fills of the heap's constants into slots, nearly all).
- **No lever seen.** No part is over 0.6 ms, under even 1.5 ms. The steps do what waiting for flights would otherwise cost.

## A refresh's pieces side by side (`[inflight-1130]`, opus-memory's, 374)

Build 20261130-0438-mem on 1db70db, image off, the jail scene of 350. AB in 15 s phases, from 4,000 draws to the end, over two switches:
- `VICTORY_REFRESH_SPLIT=4` (bit 1): a round's refreshes cut into 4 MB pieces, as in 369.
- `VICTORY_REFRESH_INFLIGHT=1` (bit 2): `copy_stale` lets go of the copy's `copied` lock once its pages are noted, notes their range in flight, and takes the bytes. Every other look at `copied` waits while any range of that copy is in flight, as long as it waited for the lock before; a refresh waits only for an overlapping range.

No crash, no device removed. The title stalled in 68 % of the first half's seconds (median 5.2 ms) and 31 % of the later's (0.5). The shots with both on (wait001, wait005, wait009) are as the others.

| Per frame | Neither | Split | In flight | Both |
|---|---|---|---|---|
| Rounds' wall | 10.93 ms | 14.79 | 11.45 | 12.82 |
| Their jobs on all threads | 26.4 | 43.4 | 29.4 | 35.1 |
| Each round's longest job, summed | 7.50 | 7.95 | 7.96 | 6.16 |
| Of it, the walk (waiting for `copied`) | 0.11 | 2.58 | 0.12 | 0.20 |
| The last job (us) | 276 | 166 | 259 | 112 |
| Worked, gated (seconds) | 42.0 (10) | 45.4 (8) | 43.5 (6) | 42.4 (10) |
| Refreshes cut into pieces | 0 | 161 | 0 | 149 |

- **The lock was 369's loss.** With the split alone, the pieces waited for `copied` (the walk, 2.58 ms). In flight, that wait is gone (0.20), and the long pole shrank (the last job 276 us to 112).
- **The pieces cost more than they free.** Cut at 4 MB, some 150 refreshes a frame are cut, not only the heap's. Each piece asks the write watch and puts guards back by itself. The jobs grew 8.7 ms a frame on all threads, and the wall still went up 1.9 ms.
- **In flight alone** is about neutral (+0.5 ms of wall), within the phases' spread.

**Pieces of 32 MB (375, same build, `VICTORY_REFRESH_INFLIGHT=1` throughout, AB over `VICTORY_REFRESH_SPLIT=32`): worse as well.**
- **Fewer cut.** About 39 refreshes a frame were cut, against 149.
- **Wall and jobs.** The rounds' wall went from 11.3 ms to 12.4. Their jobs went from 31.0 ms to 35.7 on all threads.
- **The pole.** The last job went from 248 us to 175.
- **Gated seconds.** The title stalled in 99 % of the first half's seconds and 72 % of the later's. No second with the split passed the gate; worked was 47.3 ms without it (5 seconds).

**Closed.** Cutting a refresh costs more than the long job it shortens, with or without the lock. `VICTORY_REFRESH_SPLIT` and `VICTORY_REFRESH_INFLIGHT` stay off. The heap's job is the guards put back on what the title wrote, and the bytes it wrote, at each round. The levers left are fewer refreshes of it a frame, or less of it written.

## Asking only since the last whole taking (`[refresh-since-1130]`, opus-memory's, 373)

Build 20261130-0426-mem on 1db70db, image off, the jail scene of 350. AB in 15 s phases over `VICTORY_REFRESH_SINCE=1`, from 4,000 draws to the end. The title stalled in 99 % of the first half's seconds (median 16.2 ms) and 56 % of the later's (2.2), so 6 and 3 seconds passed the gate.

**Flat, off.** The list was not the cost.
- **The list.** Off, 1,240 askings a frame listed 28 pages each. On, 925 of 1,280 asked since a whole taking and listed 2 each.
- **The asking.** Of the rounds' longest jobs it took 2.44 ms a frame off and 2.28 on. Their wall was 11.2 ms off and 11.6 on.
- **Where the asking goes.** The rounds line says it: of the longest jobs' 9.2 ms a frame, 1.7 ms changed protections (the write guards put back on the blocks the title wrote), no time went to kernel askings, and 0.06 ms to waiting for the guards. The guards must be back before the bytes are read, or a write during the copy goes unseen. This is the cost of the title's writes, not of the asking.

**What is left of the heap's job:** the guards put back (about 1.7 ms) and the take (about 3 ms), in one job per round. Both are split by bytes. 369 split the job, and the pieces queued on the copy's one `copied` lock, which `copy_stale` holds through the take. The next step is a record of the ranges being taken, which only an overlapping refresh waits for. Then a split heap's pieces run side by side.

## One asking for a refresh's gaps (`[ask-once-1130]`, opus-memory's, 372)

Build 20261130-0413-mem on 1db70db, image off, the jail scene of 350. AB in 15 s phases over `VICTORY_REFRESH_ASK_ONCE=1`, from the first frame of 4,000 draws to the end. The title stalled less than in 369-371: 65 % of seconds in the first half (median 3.7 ms), 36 % in the later (0.4).

**Flat, off.**
- **How rare the gaps are.** About 270 refreshes a frame touch ranges flights may write, but they leave only about 32 gaps in all: most lie wholly inside such ranges. Only 6-8 a frame have two gaps or more, so only they were asked once.
- **The asking stayed.** The rounds' longest jobs asked the write watch 2.8 ms a frame off and 2.9 on. The rounds' wall was 11.6 ms off and 11.9 on.
- **Worked, gated:** 45.5 ms off (18 seconds), 44.3 on (12 seconds).

**What 371's "else" was.** The textures' refreshes are timed outside `Shadow::update_free`, and their 2.0-2.4 ms a frame as longest jobs match it. The view heap's refresh as each round's longest job is then:
- its asking of the write watch, about 2.8 ms a frame;
- its take, about 2.7 ms;
- about 11 refreshes a frame, some 250 us each in both parts;
- the take is on several threads already, but its helpers are busy with the same round's other jobs.

**The picture.** The player's eyes glow white in the jail's day room in a shot with the switch on (wait008). They glow the same in 368's and 370's shots at that place, from builds without it, so the switch did not cause it. It is a standing fault, not yet looked into.

**What was tried next:** `VICTORY_REFRESH_SINCE` (373) asked only for the pages written after the range was last taken whole. It was flat: the list was not the cost (`[refresh-since-1130]`).

## The long job named: the view heap's refresh (`[long-pole-1130]`, opus-memory's, 371)

Build 20261130-0404-mem on 1db70db, image off, the jail scene of 350, no AB, `VICTORY_ROUND_COUNTS=1`. Each round's longest job was named by its copy and timed by part (`REFRESH_NS`, per thread, in `Shadow::update_free` and `copy_stale`). The title stalled in most of the first half (96 % of seconds, median 13.3 ms), in 36 % of the later (0.5).

**Each round's longest job, summed a frame** (three lines at 2/5, 3/5 and 4/5 of the run):

| | 2/5 | 3/5 | 4/5 |
|---|---|---|---|
| In all | 6.11 ms | 8.79 | 8.63 |
| Asking the write watch | 2.08 | 3.07 | 2.39 |
| The walk of pages (`copied` held) | 0.10 | 0.17 | 0.13 |
| The take | 2.14 | 3.08 | 3.89 |
| The aliased look and the check | 0.00 | 0.00 | 0.00 |
| Else (outside `update_free`) | 1.79 | 2.47 | 2.21 |
| The copy at 0x25a90000 (178 MB range) | 3.93 in 7.6 rounds | 6.11 in 10.8 | 6.10 in 12.9 |
| Textures | 1.55 in 4.5 rounds | 2.35 in 5.0 | 2.03 in 4.3 |
| Any other copy | 0.20 or less | 0.08 or less | 0.17 or less |

- **One copy sets the rounds.** The copy at 0x25a90000, refreshed in a 178 MB range (the title's view heap, by its size), is the longest job of 8-13 rounds a frame: 4-6 ms of the rounds' 11 ms wall.
- **Where its time goes.** Its walk of pages is nothing. Its take is already on several threads. Its asking of the write watch (2-3 ms a frame) and "else" (2 ms) are where it spends.
- **Why it asks so often.** `Shadow::update` cuts a refresh around the ranges flights in the air may write (about 1,100 at a time in 368). Each gap is an `update_free` of its own, with its own asking.
- **The next lever tried:** one asking for the span, each gap's pages taken from it (`VICTORY_REFRESH_ASK_ONCE`, 372): flat, as the gaps are few (`[ask-once-1130]`).

## Refresh rounds by thread: helpers wake fast; one long job sets each round (`[round-wake-1130]`, opus-memory's, 370)

Build 20261130-0355-mem on 1db70db, image off, the jail scene of 350, `VICTORY_CARD_TOUCHED` on by the NVIDIA default. AB in 15 s phases over `VICTORY_WIDE_SPIN=50` (bit 1) and `VICTORY_ROUND_LONGEST_FIRST=1` (bit 2), from the first frame of 4,000 draws to the end. The title stalled in most seconds (95 % in the first half, median 9.9 ms; 66 % in the later, 3.0), so few seconds passed the gate. Medians a frame by phase follow.

**Where a round's time goes** (both off):
- **Rounds.** 16.9 rounds a frame ran on the submitting thread alone (0.18 ms in all); 22.6 were put out on the kept threads.
- **Wall against work.** Those 22.6 rounds took 11.4 ms of wall for 29.9 ms of jobs: 1,500 jobs, about 66 a round.
- **The submitting thread** did 294 of the jobs, 6.2 ms of them (a fifth of the time).
- **The helpers.** A round has five kept threads; 3.3 of them took a job. The first helper began 23 us after the round was put out, each 46 us on average. In 1.9 rounds a frame no helper took any.
- **The last job.** Each round's last job to end ran 286 us on average, of a wall of about 500 us. It ended 117 us after the submitting thread's last job, and 18 us before the round ended.
- **So** about 6.5 ms of the 11.4 ms wall is one long job per round. The helpers are not late, and the submitting thread does not wait for them long; it waits for that job.

**Both switches flat, off:**

| | Neither | `WIDE_SPIN` | `LONGEST_FIRST` | Both |
|---|---|---|---|---|
| Rounds' wall | 11.36 ms | 11.50 | 11.75 | 10.88 |
| Their jobs | 29.9 | 30.6 | 31.6 | 28.9 |
| First helper after the putting out | 23 us | 20 | 27 | 25 |
| The last job | 286 us | 260 | 267 | 251 |

- Spinning between jobs takes 3 us off a wake of 23.
- Longest first goes by the range's bytes, and a job's time does not follow them: each round's longest looked at about 26 MB and copied 0.34 MB.

**What is next:** naming the copies whose refreshes are the long jobs, and where their time goes (the walk of pages under `copied`, the protections, the take). If it is one copy's refresh, then `copy_stale` holding `copied` through the take is what keeps its pieces from running side by side (`[split-again-1130]`). A lock per range of pages would then cut the pole, where more pieces did not.

## Refreshes cut into pieces again, after the deadlock's fix (`[split-again-1130]`, opus-memory's, 369)

Build 20261130-0342-mem on 1db70db, image off, the jail scene of 350, `VICTORY_CARD_TOUCHED` on by the NVIDIA default. AB in 15 s phases over `VICTORY_REFRESH_SPLIT=4`, from the first frame of 4,000 draws to the end.
- **No crash.** The deadlock that crashed 360 and 361 is gone with 1db70db.
- **Stalls.** The title stalled in most seconds: 94 % in the first half (median 9.9 ms), 68 % in the later (3.2). No second with the split on passed the gate.

**Medians a frame, by phase:**

| | Split off | Split on (159 refreshes cut) |
|---|---|---|
| The lists' steps on the submitting thread | 20.6 ms | 24.4 |
| Their refreshes | 12.1 | 15.3 |
| The rounds' jobs on all threads | 29.5 | 45.9 |
| Each round's longest job, summed | 7.95 | 7.42 |
| The submitting thread's own share | 6.25 | 8.33 |
| Its wait for the last helper | 2.98 | 2.33 |
| The rounds' wall | 11.4 | 14.7 |
| Worked, all seconds | 40.5 | 43.9 |

**Worse, off for good.**
- The pieces made each round's longest job only 0.5 ms shorter, and added 16 ms of work on all threads.
- A copy's refresh holds its `copied` lock from the walk of its pages through the take (`Shadow::copy_stale`), so pieces of one copy wait for each other inside their jobs. The take is already on several threads for runs of 1 MB and more (`Shadow::take_all`).
- Nor does the longest job hold the round up: 7.4-8.0 ms summed over 40 rounds against a wall of 11.4. The wall is the submitting thread's own share (6.3 ms, a fifth of the jobs, where an even share would be an eighth) and its 3 ms wait for the last helper.
- So a lock per range of pages, which would let one copy's pieces run side by side, has no long pole to cut here.

## Sends straight from the CPU sides, sized (`[in-air-1130]`, opus-memory's, 368)

Build 20261130-0330-mem on 1db70db, image off, the jail scene of 350, no AB, `VICTORY_CARD_TOUCHED` on by the NVIDIA default. Figures are medians a frame over the later half. The title stalled in most of the first half (93 % of seconds over 1 ms, median 9.4), in 50 % of the later (1.0).

**The question.** The take copies about 20 MB a frame out of the copies' CPU sides into the sends' own memory (2.8 ms on the submitting thread, 2.4 of it the copying). The copy exists because later submissions' refreshes write the same CPU sides before the card copies (`crate::host::send`). How much is so written?

**What was counted.** At every noting of changed ranges, the bytes inside ranges that a send the card has not run yet took. The relay's record of each send's ranges was read against the host fence.

**What it found.** 23.2 MB a frame were noted changed, and 1.25 MB of them (5 %) were in sends in the air.

**Not taken further.**
- A copy straight from the CPU sides would have to keep those 1.25 MB right. The notings come after the CPU side is written, so it would need a hook before every writer of a CPU side, or a wait for the card.
- The most it could save is the take's 2.4 ms of copying [EST], less what keeping those bytes costs. That is about opus-worker's 2 ms bar, and a writer missed would break the picture.
- The counter is now behind `VICTORY_IN_AIR_COUNT=1`: it cost the title bytes under flights' writes about 0.5 ms a frame (their noting 1.36 ms against 0.81-0.89 in 366-367).

**The submitting thread in 368's later half**, the largest parts:

| Part | ms a frame |
|---|---|
| Refreshes in front | 14.0 (rounds: own share 7.7, waiting for the last helper 3.9) |
| Copies in the card's memory | 6.3 |
| The lists' own steps | 6.2 |
| Title bytes under flights' writes | 4.4 |
| Planning steps done on the card | 4.4 |
| Asking the write watch | 3.4 |
| The lists' preludes | 3.2 |
| Waiting for the heaps' records | 2.8 |

## Only touched copies walked again, and only changed dwords with it (`[touched-changed-1130]`, opus-memory's, 367)

Build 20261130-0241-mem on 1db70db, image off, the jail scene of 350.
- **The AB.** It ran in 15 s phases over `VICTORY_CARD_TOUCHED=1` (bit 1) and `VICTORY_SEND_CHANGED=1` (bit 2), for 16 phases from the first frame of 4,000 draws.
- **The look.** Then every switch was off, and `VICTORY_UPCOPY_CHECK=rest` made the look at rest.
- **Stalls.** The title stalled a third of the seconds in the first half (median 0.5 ms), 48 % in the second (0.9).

**Medians a frame, on the submitting thread:**

| | Neither | `CARD_TOUCHED` | `SEND_CHANGED` | Both |
|---|---|---|---|---|
| The bucket | 11.57 ms | 7.84 | 11.80 | 10.26 |
| The walk | 3.70 | 0.66 | 6.55 | 4.47 |
| The take | 3.21 | 3.21 | 1.54 | 1.78 |
| Ranges in copies shaders write | 17,000 | 15,300 | 122,300 | 143,200 |
| MB in them | 19.4 | 20.0 | 3.8 | 4.3 |
| Worked, gated (seconds) | 47.9 (6) | 49.1 (6) | 52.5 (6) | 52.2 (8) |

**`VICTORY_CARD_TOUCHED=1`: holds, now on by default on NVIDIA.**
- Twice now the bucket is 2.5-3.7 ms shorter (366, 367), the same ranges taken, and the picture right.
- The frame's own figure did not settle, with 6-13 calm seconds per combination. Run 124 had found the frame flat, with fewer copies.

**`VICTORY_SEND_CHANGED=1`: the picture breaks, off.**
- **The time.** It takes 4 MB a frame instead of 20, and the take shortens by 1.5 ms. But its 120,000-140,000 ranges cost the walk more than that: 3.3 ms in the take's sort alone, and 0.7 in the relay's notes. The bucket was no shorter.
- **The picture.** The main character's face and neck were blotched in a phase with both on. Her face and arms were pale and patchy 30 s after every switch was off, while the look at rest ran.
- **Ruled out.** Shots of the same stretch after 365's phases (nothing but sorted lists before, the same look at rest) and after 366's (the touched walk) were right. Neither the look nor the touched walk did it.
- **The look at rest** found the same as in 365: the card unlike the CPU's side only in write-combined copies whose shader writes stay on the card, and in the upscaler's own buffer. Title memory held the CPU side's value.
- **Why** [inferred, not shown word by word]: there the CPU's side never learns what shaders wrote. When the title writes a word again with the value the CPU's side already holds (a clear, say), only changed dwords go up, so the shader's word stays on the card. Sent whole, the page puts the title's value back. This is the case the switch's own comment names for undeclared writes; `VICTORY_WC_NO_BACK` makes it one for declared writes too.
- It is likely what broke tile1-0 as well. Not to be used with `VICTORY_WC_NO_BACK`.

## Only touched copies walked, and the take shared out (`[touched-take-1130]`, opus-memory's, 366)

Build 20261130-0241-mem, on 1db70db, image off, the jail scene of 350. AB in 15 s phases over `VICTORY_CARD_TOUCHED=1` (bit 1) and `VICTORY_TAKE_WIDE_KB=512` (bit 2), from the first frame of 4,000 draws to the end. The title stalled a third of the seconds (median 0.5 ms in the first half, 0.4 in the second).

**The card bucket on the submitting thread** (medians a frame):

| | Neither | `CARD_TOUCHED` | `TAKE_WIDE_KB` | Both |
|---|---|---|---|---|
| Frames read (lines) | 72 | 74 | 87 | 89 |
| The bucket | 10.04 ms | 7.53 | 10.17 | 7.33 |
| The walk | 3.33 | 0.58 | 3.45 | 0.64 |
| The take | 3.04 | 3.20 | 3.09 | 2.97 |
| The take's copies | 2.67 | 2.79 | 2.68 | 2.59 |
| Takes shared out (of 10) | 2.1 | 2.1 | 3.8 | 4.1 |
| Worked, gated (seconds) | 45.9 (6) | 47.2 (10) | 44.9 (11) | 39.1 (13) |
| Worked, all seconds | 38.4 | 46.4 | 44.9 | 39.9 |

**`VICTORY_CARD_TOUCHED=1`: the walk 2.7-2.8 ms shorter, the bucket 2.5-2.8 ms.**
- The ranges taken were as many (about 13,000-21,000 a frame), so nothing was missed.
- The frame's worked time does not show it clearly: the gated seconds are few, and the combinations differ more among themselves than the switch does.

**`VICTORY_TAKE_WIDE_KB=512`: flat, off.**
- Twice the takes were shared out among threads, and their copies took as long: 2.6-2.8 ms.
- The take is bound by the bytes written into the sends' memory (about 20 MB a frame, about 7.5 GB/s), not by one thread.
- The plan, the memory and the pairs are 0.4 ms together.

## The walk inside, dirty lists kept in order, and what differs at rest (`[sorted-rest-1130]`, opus-memory's, 365)

Build 20261130-0211-mem, image off, the jail scene of 350, `VICTORY_SEND_CHANGED` off throughout.
- **The AB.** It ran in 15 s phases over `VICTORY_CARD_DIRTY_SORTED`, from the first frame of 4,000 draws, for 16 phases (`VICTORY_AB_PHASES=16`). Then every switch was off.
- **The look.** `VICTORY_UPCOPY_CHECK=rest` made only the look at rest, after the phases.
- **Stalls.** The title stalled in the first half: 64 % of seconds over 1 ms, median 2.4 ms. The second half: 33 %, 0.4 ms.

**The walk inside** (medians a frame, the switch off; 16 walks):

| Part | Time | Count |
|---|---|---|
| The take's sort and join | 0.25 ms | 147 copies taken, 13,000 ranges |
| Noting what went (the relay) | 0.11 ms | |
| Cutting (`card_split`) | 0.09 ms | |
| Ranges noted, on every thread | 0.43 ms | 504 notings |

- The walk took 3.7 ms in all. So about 3.3 ms of it is the walk over every copy in the card's memory, about 3,600 of them, 16 times a frame. The ranges are not what costs.
- `VICTORY_CARD_TOUCHED=1` walks only the copies touched; it was flat when last measured, before the copies were this many.

**`VICTORY_CARD_DIRTY_SORTED`: not a gain, off.**
- The take's sort went from 0.25 ms to 0.04.
- Noting on every thread went from 0.43 ms to 1.22: 158 out-of-order notings a frame were put in place, and 8 merged.
- The bucket was 10.4 ms off and 11.0 on.
- Worked, gated: 42.8 ms off (11 seconds) and 49.3 on (9 seconds); 40.5 and 50.9 over all seconds.

**Correctness: settled.** Nothing writes the card's copies undeclared, and no CPU side is stale. What differs at rest is shader writes left on the card on purpose. The figures:

**What differs at rest, with nothing on before** (two looks, 15.7 s each, 3,605 copies, 806 MB):

| Kind of copy | Copies | Pieces | Words that differ |
|---|---|---|---|
| Write-combined, shader writes left on the card (`VICTORY_WC_NO_BACK`) | 43 | 1,637 | 23.3 million |
| Declared as written | 1 | 322 | 5.2 million |
| Never declared as written | 0 | 0 | 0 |

- **The words.** In the 64 pieces looked at in title memory, every word but 21 holds the CPU side's value: the card holds what shaders wrote, and the title has not seen it. None has the CPU's side older than both.
- **The one declared copy** is 0x261188a0000 (20 MB), a buffer the title's upscaler made in its own calls. `VICTORY_DLSS_FSR_TOO` / `VICTORY_FSR_OWN_ON_CARD` leave its shader writes on the card.
- **So every difference is a write left on the card by design.** No undeclared writer and no stale CPU side was found.
- **The earlier look.** In 364, "no shader was declared to write the buffer" (e.g. 0x9775e0000) came from the check's own record, which knew only the ranges seen since it began. The same buffers are write-combined copies left on the card.
- **The risk stays the one `VICTORY_WC_NO_BACK` names.** Should the title's CPU read those results, it reads older bytes. A page the CPU writes there goes up whole over the shaders' bytes. The pictures were right.

## The card bucket by part, and only changed dwords sent up (`[send-changed-1130]`, opus-memory's, 364)

Build 20261130-0155-mem, image off, the jail scene of 350. AB in 15 s phases over `VICTORY_SEND_CHANGED`, from the first frame of 4,000 draws. `VICTORY_UPCOPY_CHECK=1` was the picture gate.

**The check spoiled the timing.**
- Its look at rest took 16.8-17.0 s every 4 s, so play frames ran 0.4-5.5 s.
- Every figure below is from that run. The parts' proportions are a guide; their sizes are not the clean scene's.
- The check is not for timed runs, as its own header says.

**The bucket's parts** (medians a frame on the submitting thread, without the check's own record; about 16 calls a frame):

| Part | `SEND_CHANGED` off | on |
|---|---|---|
| What changed (the walk: taking each copy's list, sorted and joined) | 3.44 ms | 6.51 ms |
| The take (into the submission's memory) | 2.45 | 1.66 |
| The rest (the plan of what comes back) | 0.92 | 1.18 |
| Closed and sent | 0.70 | 0.46 |
| The copies recorded | 0.62 | 0.53 |
| Pulls and what goes up | 0.31 | 0.73 |
| The list's reset | 0.27 | 0.17 |
| The hash passes recorded | 0.25 | 0.33 |
| Counts and barriers | 0.21 | 0.41 |
| **In all, the check's record not counted** | **9.2** | **12.0** |

- So the walk and the take lead. The hashes and the copies recorded are small.

**`VICTORY_SEND_CHANGED`: not a gain.**
- The bytes of copies shaders write went from 15.0 MB a frame to 3.7.
- Their ranges went from 60,000 to 123,000, and the walk that sorts them doubled.
- It stays off. It is now AB-able.

**The picture.**
- Shots from phases with it on and off are right: lit, the geometry whole. tile1-0's break did not come back.
- The check at rest found 3,719 copies (806 MB) with 22.9-26.8 million words in 1,687-1,885 pieces not as the CPU's side holds them. The first look in the world came after the switch had been on, so no look has it off alone.
- The buffers it names include write-combined ones that are not copied back by design (`VICTORY_WC_NO_BACK`, e.g. 0xaf4e70000 and 0xaf05f0000). It also names buffers no shader was declared to write, where the card holds values the title never wrote (0x9775e0000: card 0xffff0000, CPU and title 0). Neither is the switch's doing.
- What the card holds there, a page sent up whole overwrites. With the switch, it stays.

## Why the card copies' ranges are small, and gaps joined (`[card-join-1130]`, opus-memory's, 363)

Build 20261130-0133-mem, image off, the jail scene of 350. AB in 15 s phases from the first frame of 4,000 draws, 360 s of play. The title stalled little: median title-side idle 0.8 ms, then 0.4 ms in the later half.

**Where the ranges come from** (medians a frame with the switch off):

| What noted them | Ranges | MB |
|---|---|---|
| The title's bytes under flights' writes (`Shadow::merge_under_writes`) | 18,000 | 0.57 |
| Pages whole (a refresh's written pages) | 365 | 20.6 |
| A landing's echo | 74 | 0.3 |
| Dword runs | 28 | 0 |
| Pulls, sent again, a landing's merge | 0 | 0 |

- So the fragmentation is the dword runs the title changed inside ranges flights in the air may write: about 32 bytes a range.
- The bytes are the written pages sent whole: about 56 KiB a range.

**`VICTORY_CARD_JOIN_GAP=<bytes>` (4096): flat, off.**
- **What it does.** At the take, gaps of at most that many bytes between a copy's changed ranges go up with them. Never across a range a flight not copied back yet may write, and not in a copy shaders store in undeclared.
- **What it did.** It joined 6,170 gaps a frame for 0.1 MB more, and the ranges of copies shaders write went from 15,500 to 7,200 a frame.
- **The bucket.** Copies in the card's memory took 10.9 ms off and 10.4 on. Our submitting thread worked 47.1 ms off and 47.4 on (gated, 19 and 16 seconds); 43.1 and 44.2 over all seconds.
- So a range costs about 60 ns. The bucket's 10-11 ms is the 20 MB of whole pages and the walk, not the count of ranges.

## Refreshes cut into pieces, and the caller waiting for a helper (`[split-wait-1130]`, opus-memory's, 360-362)

Builds 20261130-0053-mem and -0101-mem, image off, the jail scene of 350. Both stay off.

**`VICTORY_REFRESH_SPLIT=<MiB>`: dropped. With it the title crashed while loading.**
- **What it does.** A refresh longer than that is cut, on 64 KiB lines, into pieces done side by side, and a round goes to the threads longest first. Textures are not cut.
- **The crashes.** 360 and 361 crashed while loading, in the title's own code: a null write at the same address as 352-355. 361 crashed at once as the AB turned the split on.
- **The pattern.** That makes 6 crashes in 6 runs where one copy's refresh was asked again (the aliased check, 352-355) or done in pieces on several threads (360-361). It had crashed there once in all the runs before. How our change leads to the title's write is not found.
- **`VICTORY_AB_DRAWS=<n>`.** It starts the phases at the first frame of n draws, so switches stay off through loading. A single loading frame reached 3,000 draws in 361; 4,000 held in 362.

**`VICTORY_WIDE_CALLER_WAITS=<us>` (362): flat.**
- **What it does.** The caller of wide work spins, up to that long, until a helper has taken one of its jobs.
- **362, 50 us:** frame-by-frame medians by bit.

  | | Off | On |
  |---|---|---|
  | Rounds a frame | 39.8 | 39.8 |
  | The submitting thread's own share | 6.6 ms | 6.3 ms |
  | Its wait for the last | 3.0 ms | 3.4 ms |
  | A round's wall, a frame | 11.5 ms | 11.4 ms |
  | Waited for a helper | 0 | 0.7 ms |
  | Worked, gated (16 and 13 seconds passed) | 45.1 ms | 44.8 ms |
  | Worked, all seconds | 41.5 ms | 43.3 ms |

- So what the caller does not do at the start, it waits for at the end.

**The title's stalls come by the run.** By `scratchpad\stalls.py`, the share of play seconds with the title-side idle over 1 ms, and its median:
- **Clean:** 325, 341, 342 and 356 had a median of 0.3-1.5 ms.
- **Stalled:** 350 and 357-359 had 7-21 ms.
- **Mixed:** 358's second half recovered (1.0 ms). 362 went from 6.0 ms in its first half to 0.4 in its second.
- A later start helps only some runs. A longer play with the later half read does better.

## The alias gap on the copies, and the title's idle threads (`[alias-pager-1129]`, opus-memory's, 352-357)

All runs on build 20261129-2320-mem, image off, the jail scene of 350.

**Copies stale where the title shows memory at a second address: not settled.**
- **The check.** `VICTORY_REFRESH_CHECK=aliased` reads whole, after each refresh, every 64 KiB block the title also shows at another address. A block that differs from the copy is asked of the watch again.
- **It crashed the title while loading.** All four runs with it on (352-355) crashed about 90 s in: a null write in the title's own code, at the same address each time. Only one other run had ever crashed there (20261128-122927-bvh). Two runs without it (356, 357) did not crash, one of them with the threads raised and one flipping them every 15 s. The suspect is re-asking the watch inside a refresh; that is not shown.
- **What it saw before the crashes:** 3,059-4,474 such blocks a run, all during loading, and none stale with no write noted.
- **The fix, ready, not measured:** `VICTORY_ALIASED_COPY=1` (off by default) copies such blocks at every refresh, whatever the watch says.

**The title's idle threads raised (`VICTORY_TITLE_PRIORITIES`, now AB-able): flat.**
- `scripts/play.ps1` keeps six of the title's threads at idle (`=0`), the streaming pager among them. Through `VICTORY_AB`, 13 threads are set again at each phase.
- **356 (raised all run):** frame 45.8 ms, the card idle for the title 1.2 ms, the first submission 0.2 ms after a present. 350 kept play.ps1's setting: 53.5, 15.5 and 6.8 ms.
- **357 (AB, 15 s phases):** raised 46.3 ms, the title idle 9.5, first submission 4.1; at idle 49.0, 8.2 and 3.5. The phases in play were 51.2, 56.0, 53.7 and 50.2 ms raised, against 54.9, 55.2, 49.6 and 49.5 at idle.
- So 356's clean figures were that run's, not the setting's: the title's stall (`baseline-drift.md`) comes and goes with or without it. play.ps1 is unchanged.

## Thread pools for 16+ cores (THIN 12, UNDER 8, LAND 6): no

Fast sunroom path, 14:18 build, world frames of 500+ draws:

| run | pools | p50 ms | min | p95 | preparing |
|---|---|---|---|---|---|
| fastprof (with a stack profile) | - | 101.1 | 90.0 | 121.6 | 80 |
| fastA | - | 107.4 | 91.9 | 136.9 | 85 |
| pools | on | device removed at the world (page fault in freed memory, `unnamed (type 34)`, 0x5e2d40000) | | | |
| pools2 | on | 113.1 | 91.2 | 138.5 | 91 |

No gain, and one of two runs lost the device (none of the baselines did; one is not proof the
pools caused it). Left at the defaults (8, 6, 4 on this 20-thread CPU).

## Placed unordered texture views "not mirrored": perhaps nothing lost

From sol-helper's reading (14:45, not checked by me yet): in the `reuse3` and `bvh3` logs every
such warning has address 0, view word 2 = 5768 (the default component mapping of a shader
resource view, out of range as a mip for a 2D unordered view) and resource flags 0x00300000
without the unordered-access bit: likely null or placeholder descriptors, or a misread of the
console's layout, not proven writes. Formats BC1, BC1 sRGB, BC5, BC7, BC7 sRGB. If a live writer is
ever shown: the RTX 5070 Ti reports `RelaxedFormatCastingSupported=1`, and
`CreateCommittedResource3` (validation only) accepts BC1/BC4 castable to R32G32_UINT and BC5/BC7 to
R32G32B32A32_UINT with unordered access; that is the way to mirror it. Parked until a writer is shown.

## DLSS and frame generation, ported (`[fgport-1129]`, opus-researcher's; runs 176, 176r)

From trustno1-coder/VIctory-NVIDIA as of 9300875 (readmet3xt-lab's Streamline work:
fc8b9ca, d11233a, 4fcaebd, 1d0fa87, b8aadfa, 8a93538; trustno1-coder's 22c6be2,
29d8dbf, df2daaf, 64d4931, c1cbdc9; Noelmo Melo's de4c8af; Togicx's 9b712a6).
Off by default: nothing loads without `VICTORY_DLSS=1` or `VICTORY_FRAMEGEN=1`, nor
on a card that is not NVIDIA's. AMD is untouched in behaviour, but this PC cannot
test AMD.

- **What it is for.** A smoother picture to watch and demo, not a frame-time result.
  Frame generation shows 2 to 6 frames for each rendered one; the game still answers
  at the rendered rate, about one rendered frame later [EST]. Frame generation is
  made for a far higher base than ours, about 19.5 rendered frames a second
  (166-relclean) [guess]: expect the base frame's stutter to show through and the
  input to feel heavy.
- **Render size.** On Series S the stock title already renders 1280x720 and
  upscales to 1920x1080 with its own FSR (175c/175d load its upscaler too), so
  DLSS Quality there is like for like in render size; only the upscaler differs.
  On Series X it is not: the stock title uses its own temporal pass at another size.
- **Series S has the interface as a plane of its own** [measured, foxhound's run
  `victory-nvidia-20261129-074155.log`: `interface_plane=true`]: frame generation
  is given it as the interface's colour and alpha, so the interface is not smeared.
  The copy of the frame without the interface (`VICTORY_FRAMEGEN_HUDLESS`) is for
  Series X only, and is not looked for on Series S here (theirs looked at each draw
  there too).
- **What differs from theirs.**
  - The card is ours (`VICTORY_D3D12_ADAPTER`, else the high-performance one), not
    Windows' first adapter, which on this PC can be the Intel UHD 770 and would make
    Streamline say DLSS is unsupported.
  - The upscaling is recorded through `crate::external::record`, which has the
    title's thread wait until the list's earlier calls are translated. Theirs queues
    it into the list's stream with no wait. Once a frame; its cost is unmeasured.
  - The image patch for the FidelityFX path (`apps/victory/src/upscaler_path.rs`)
    checks BLAKE3 hashes of the stock bytes, as theirs does; their 1440p output is
    left out.
  - Left out: AMD FSR 3 frame generation, the F1 menu, the on-picture notice, the
    Windows 10 runtime check, the MFG Unlocker loader and `victory upscaler-check`.
  - `VICTORY_FRAMEGEN=1` turns DLSS upscaling on too (at DLAA unless
    `VICTORY_DLSS_MODE` says otherwise), with a line in the log saying so, and
    `VICTORY_DLSS=0` refuses frame generation. Theirs left them apart, but gives
    frame generation up with DLSS, and their launcher always sets both. The title
    also stopped on a check at the start there when its own FidelityFX ran beside
    frame generation (their issues #272, #308, #331).
- **Cautions for a run.** `-Safe` drops `VICTORY_THIN`, which turns frame generation
  off; `VICTORY_AB` can flip `VICTORY_ASYNC_SUBMIT` mid-run, so no frame generation
  run with it. Shown frames above the display's refresh are wasted with our
  `Present(0, 0)` [code].
- **An older item found on the way.** `apps/victory/src/fsr_4k.rs` (FSR 4K, in the
  tree before this port) checks the image against the title's stock bytes written
  out in full (`STOCK_SDR_MODE` and the instruction arrays it compares). The port's
  `upscaler_path.rs` keeps them as BLAKE3 hashes, as `docs/asset-policy.md` asks;
  `fsr_4k.rs` is worth the same conversion.
- **Run 176, cold** (the port's diag build, `-FrameGen 2` switches, Series S, `VICTORY_LIBRARY_STATIC_SAMPLERS=0`, no
  warm). Streamline's proxy swap chain, depth and motion tagged (render 1280x720, output 1920x1080, interface plane),
  DLSS one upscaling a frame, frame generation on at every present, 2 shown per rendered, status 0. But the second
  place of the scene was still compiling (126 to 38 being made, 360-460 draws and 53-153 indirect dropped a frame),
  and its shots and 12.2 fps were from there: the ponytail gone, the hair smeared, dark arms and faces, a black blob,
  all draws and dispatches not run (opus-researcher's reading; opus-worker first took it as warm, wrongly).
- **Run 176r, warm** (the same build and switches; the shots only once the log showed 0 being made and 0 indirect at
  each place): 20.73 fps rendered (48.2 ms, 3 readings within 5.7 %; 6,030-6,300 draws, 295-303 dropped as usual),
  frame generation showing twice that; the ponytail and hair right. Against 175c/175d on the main build (18.2-18.5
  fps at about 5,960 draws), different builds and a different moment of the scene, so not a clean pair. Copying back
  fell from about 21.5 MB a frame to 1.1 MB: DLSS takes the title's FSR dispatch and writes its output on the host,
  so the 21 MB buffer no CPU code reads (`[readtrap-1129]`) is very likely FSR's output or history [guess]. The
  title's bytes under flights' writes rose to about 4 ms a frame from 1.3-2.1 (opus-memory's reading of 176), not
  yet explained.
- **Run 177 darker, 178 right** (e10c0cb, warm; 177 with DLSS and frame generation, 178 without either, loading the
  library 177 stored). 177's bunk room was dark overall, the player's hair black, the other inmate's arms and face
  black and her skin lit red by the lamps alone; 176r's room was darker than 175d's too, its hair right. 178 was bright
  and right but for two small dark marks. Ruled out on paper (opus-researcher):
  - *Static-sampler places*: 178 loaded 177's whole library without the old wrong-sampler faults, and within 177 every
    root signature was on the list and made first (`new_static_sampler_roots=0`). Streamline is given the device 50 ms
    before the prelude runs; making the prelude first is hardening, not this fix.
  - *DLSS's exposure*: it is given the title's own FidelityFX flags (0x29: HDR, inverted depth, auto exposure) and
    pre-exposure 1.0, and its exposure conditions its history only; a wrong one shows as ghosting, not a darker room.
  - *DLSS's output in title memory*: the title's FidelityFX leaves its output in the host's texture as DLSS does (only
    the kinds in `VICTORY_TEXTURE_BACK` are put back into title memory), so 178 does not differ there.

  What does differ: the 20 MB a frame of buffers FidelityFX's own passes write, which do not run under DLSS. A room lit
  mostly by indirect light going dark fits the title reading something FidelityFX makes beside the picture [guess].
  `VICTORY_DLSS_FSR_TOO` (on with DLSS alone) runs the title's FidelityFX too and has DLSS write the picture over its
  output: bright and right with it, dark without, says the title reads it. Diagnostics builds name where copied-back
  bytes lie ("put back into title memory per frame: ... in its output, ... elsewhere, the most in the MiB at ..."),
  against the upscaler's resources logged at each change; the relay's own merge was not named before (178's "0
  ranges"). The placed-view check (`placed_in_host_written`) now also looks at views made before the host's first
  write, and the output's own place and alias are logged once.
- **Run 179d** (e10c0cb with the above, DLSS alone, `VICTORY_DLSS_FSR_TOO` unset, so on): the bunk room bright, hair and
  skin right, so the title reads something its FidelityFX makes beside the picture. But 12-13 fps (81-83 ms at about
  4,700 draws, against 52-54 for 178 and 43-49 for 179c, DLSS alone, all just after loading). The diagnostics: nothing
  copied back lay in the upscaler's resources (colour, depth, motion vectors and output, all in the title's 0x9...
  memory, the output not a placed view); all 21.4 MB lay in one buffer at 0x29272920000 of 21,045,760 bytes, the copy
  `[readtrap-1129]` found no CPU code reads. Against 178, which lands the same buffer, the title threads' write faults
  waited 34.9 ms a frame for the guards lock (8-10) and the relay's landing took 29.1 ms (15-19). Now buffers the
  title's FidelityFX makes in its own calls (context creation, configure, query, upscaling; resources are made on
  the calling thread) keep their shaders' writes on the card, as `VICTORY_NO_BACK_LEN` did for this one by its size
  (134-136 and 155: shots matched, 2.4-3.1 ms a frame less). `VICTORY_DLSS_FSR_TOO=2` lands them as 179d did.
  179e noted eight such buffers: 21,045,760, 819,200, two of 131,072, and four of 4 or 8 bytes. Only 1 MiB and over
  stay on the card since (`VICTORY_WC_NO_BACK_MIN_KB`, as for write-combined copies): results of a few bytes are what
  the upscaler's own CPU code could read back, and only the 21 MB one is known unread.
- **Run 179e** (the above, DLSS alone, FSR's own buffers on the card): the bunk room bright, hair and skin right
  (shots at the window, the walk, the room and two faces). Copied back 0.5-1.0 MB a frame (21.5 in 179d). 14.3-20.6
  fps, mean 17.6 over 9 readings just after loading (179d: 12-13). Not a clean figure: another agent's build ran
  beside it, so the fps is a floor.
- **Next.** A clean pair on one build (DLSS on and off, frame generation off), if the 2-3 fps is wanted as a figure.

## Measured and not worth it

- `VICTORY_MEMORY_FAULT_PAGES=16384` with the builder `[bvh3-1128]`: 700 MB more held, slower frames, the same blocks; most faults are addresses that lead nowhere.
- A pull of the 174 MB heap's written pages by the card `[pull-1129]`: never written. Shaders are declared to write every page of the heap, so the CPU side's bytes are needed everywhere; the form with the reference on the card races the relay's landings.
- `VICTORY_CARD_TOUCHED=1` `[joincl-1129]`: its own stage -2.7 ms, later stages +2.2, the frame +0.2 ±0.9.
- `VICTORY_CARD_TOUCHED=1` held (156, 145's scene, build 05:48, against 153; opus-researcher's reading): the frame +1.0 ms
  (47.57 against 46.56; draws and refreshes within 0.3 %), the submitting thread +0.7. Card copies -2.2, but the
  refreshes +1.0 at equal counts (each 7 % dearer) and the asking +0.4: the fourth run where the walk's cut comes back in
  the refreshes and the asking. The landing, which the switch does not touch, was 5-7 % slower too, so part of it is
  run noise. Off for good (122, 124, 156).
- `VICTORY_PRELUDE_AHEAD=1` (opus-innovator's, 138, `VICTORY_AB=20` with `VICTORY_GUARDS_POLL_US`, phases 3-22, draws
  fit): a list's prelude is reset when the list is, not on the submitting thread. That thread's work -0.76 ±1.35 ms,
  the frame account's "lists reset" +0.64 ±0.31 (the resets did move), the frame -0.04 ±1.47. It was sized at 2.3 ms
  from 14 of 370 samples of 133's profile, inside the profiler's window, which inflates driver and kernel time:
  size cuts from a timeline outside that window.
- `VICTORY_LANE_PRIORITY=15` `[sched-1129]` (152 against 153): the submitting thread and the wide threads at time
  critical, above the title's twelve threads at highest. The planning's waits for a processor are gone, and the frame
  stays the same (47.7 against 47.0 ms, worked 45.33 against 45.30). Kept, off, for scenes where the title crowds the
  fast cores.
- `VICTORY_SEND_BESIDE=1` on today's defaults `[split-1129]` (163 against 160, 145's set-up): the frame +13 ms, the
  card idle +6. The submitting thread's other stages grew +8-10 ms on a processor, more than the 2 ms of sending it
  gave up. A wider two-stage split of that thread is sized at 7.5-8.5 ms at best and was not built.
- `VICTORY_MAP_THREADS=1` in the streaming stretch `[hitch-1129]` (167, in-run against 8): 60.5 % of the stretch's
  frames past 70 ms against 65.0 %, with the same phase means. The default 8 stays, though one thread is faster in a
  bench on this PC.

- The card image, `VICTORY_CARD_IMAGE=1` `[image-1129]`: parked (350/351). The plan was cut from 58-75 ms to 20 ms a frame. The image saves about 11 ms a frame outside its plan, but its floor (about 9.5 ms plus an asking that cannot reach 0) is about the same size, so the most it can reach is break-even or a few ms. The card waits as long either way. The submitting thread worked 50.9 ms a frame with it against 42.1 without.
- The heap born write-watched, `VICTORY_RHI_PORT=1` `[rhiport-1129]` (306, in-run against `VICTORY_RHI_GUARDS`):
  about 13-16 ms per 1,000 draws either way, under the 10 ms rule. The declared-write cut (302): -0.7 ±1.7 ms.
  The full form (`VICTORY_RHI_PULL`, 307, pulls running 15-18 MB a frame): flat, within about 2 ms.

## What is next

As of 2026-11-28 12:33 NZST. Every run below needs the user's screen.

1. `VICTORY_BVH_BUILDER=1` with the reuse switches, in the room of `[reuse-1128]`: do
   the blocks of sunlight go, what does it cost, does the card hold.
1a. The submitting thread (`[reuse-1128]`): the span refreshes `send_late` waits for,
   and the waits for the card where title memory is read under shader writes.
1b. The reuse run once more, as the second run of the build, before its figure is
   quoted.
2. `VICTORY_PIPELINE_1C8=1` with `VICTORY_PIPELINE_PROBE` set to a new folder: how many
   of the world's 0x1c8 calls are made and why the others are refused (the log's
   "precompiled pipelines so far"). Expect the first such run to compile while it
   plays. Then whether the missing people and still faces come back.
3. The renderer patches, warm now (`warm-cbv-20261128.log`), against item 1's figure.
4. `VICTORY_LIBRARY_STATIC_SAMPLERS=0` (static-sampler pipelines not loaded from the
   library on NVIDIA; after readmet3xt-lab's 7fa0e95): one run to see what it costs,
   then whether colours change.
5. The faults still seen in the world (`[unlocked-1128]`): seven compute pipelines
   refused (E_INVALIDARG), two that crash the compiler, three that do not translate
   (a subagent works on them in its own worktree); eleven placed unordered texture
   views not mirrored, whose writes are lost (`descriptor/host.rs`, a shortcut on any
   card); 108 textures by index changed after their upload unseen.
6. Site 1: no draw has read a title slot past the 737,855 kept so far (the store's
   `highest_title_slot`, none in every run); the title's heap is 1,245,184 views.
7. The write-watch tests (above): it was the tests sharing one process. Left: one
   submitter at a time among the tests, which would close the three failures that
   remain.
