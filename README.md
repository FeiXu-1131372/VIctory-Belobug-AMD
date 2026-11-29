# VIctory on an RX 7900 XTX

A fork of [VIctory](https://github.com/Marvisak/VIctory), a compatibility layer
that runs an Xbox Series title natively on Windows from files the user supplies.

## The goal

**A stable 30 fps or more without ray tracing, then as high a frame rate and as
low frame times as the PC allows**, on an AMD RX 7900 XTX first and on PCs with
32 GB (later 16 GB) of RAM.

The way there is **porting, not emulating**: patching the title's renderer so it
behaves the way a PC renderer does, rather than having the layer watch and copy
the console's shared memory every frame. Shaders are translated ahead of time
into a versioned store that is kept between builds. Ray tracing stays optional
and off by default. The picture comes after the frame rate: texture pop-in and
lighting that is too bright or too dark when walking indoors are next in line.

**This repository contains no game files, code or assets.** You need your own
copy of the game. It is not affiliated with or endorsed by the game's developer
or publisher.

## Where it stands (2026-11-26)

The measurements below come from one Windows 11 PC with an Intel i9-12900K,
64 GB of system RAM and a Radeon RX 7900 XTX (24 GB of dedicated video memory).
Ray tracing was off for these runs.

| | |
|---|---|
| City street, Series S profile, renderer patches 1, 2, 5, 6 and 7 on | about 45 ms a frame (about 22 fps, 44.9 ms in run merge-5) |
| Same, patches 1, 2, 5 and 6 | 45.6 ms, p95 47 ms |
| Same, patches 1, 2 and 5 | 47.3 ms (about 21 fps), p95 49 ms |
| Series X profile, patches 1+2 | about 53 ms (about 19 fps) |
| Same scene before the patches | 57-75 ms (13-17 fps) |
| Shaders the title uses that translate | all of them (25,790 of 25,985; the rest are unused geometry shaders) |
| Memory | about 30 GB of private memory, 10.5 GB of VRAM: **64 GB of RAM recommended** for now |

It started at 280 ms a frame in the same scenes three days earlier. What sets
the frame now is the one thread that submits the title's work to the card
(about 40 ms); the card itself needs about 36 ms and now waits about 7 ms a frame with nothing queued.

### Reports from other GPUs

| GPU and build | What the contributor observed |
|---|---|
| Radeon RX 9060 XT (16 GB), `cd8dfc0` with local changes | In the same Series X interior at 1080p, the game averaged 19.8 fps with ray tracing off and 15.6 fps with it on. Indirect lighting showed white patches and dark smears. [Run settings and results](https://github.com/Belobug/VIctory-Belobug-AMD/issues/313) |
| GeForce RTX 3090 (24 GB), `a-publier@cd8dfc0` | The prison rendered. Two warm Series S runs averaged 545 and 532 ms per frame. The contributor reported 10.0 and 10.2 GB of VRAM in those runs. [Run settings and results](https://github.com/Belobug/VIctory-Belobug-AMD/issues/333) |
| Intel Arc B580 (12 GB), revision unreported | Startup and initial menu navigation worked. Further menu interaction slowed to about 0.7 fps before D3D12 device removal. [Crash report](https://github.com/Belobug/VIctory-Belobug-AMD/issues/98) |

The 10.5 GB of VRAM in the RX 7900 XTX table is the usage reported for that run.
Memory use and frame time depend on the scene and settings. The [ray-tracing notes](docs/fork-ray-tracing.md)
describe which lighting paths run and the remaining rendering issues.

### Renderer patches (off by default while they are tested; 2, 6 and 7 on by default on NVIDIA, `VICTORY_NVIDIA_DEFAULTS`)

| Switch | What it does |
|---|---|
| `VICTORY_PORT_CONSTANTS=1` | The title's 174 MB constants heap is read by the card where the title writes it: no uploads, no fills |
| `VICTORY_PORT_DESCRIPTORS=1` | The title's descriptor-table stores are patched (byte-checked) to report the slots they write, instead of a scan of ~600,000 slots a frame |
| `VICTORY_PORT_CBV=1` | Translated shaders read constant buffers in place as raw bytes (~22,000 fills a frame to none; -4.7 ms) |
| `VICTORY_PORT_GUARD=1` | The write guards' lock is shared by faults and refreshes, with a claim per 64 KiB block; the submission's planning runs beside it (title threads' waits 29 ms to ~2 ms a frame; -2 ms) |
| `VICTORY_PORT_JOURNAL=1` | The heaps' records are asked for at the title's submit, and the journal's notes are split into 64 parts with locks of their own (the submit thread's waits ~5 ms + 1 ms to ~0.3 ms; -1 to -3 ms) |

### Other switches

| Switch | What it does |
|---|---|
| `VICTORY_RESOURCE_WATCH=1` | The title's blocks of 1 MiB and more from its default allocator (its committed resources among them) get write-watched reservations instead of the host heap, so a refresh copies the pages written instead of the whole buffer. On by default on NVIDIA (`VICTORY_NVIDIA_DEFAULTS`); about +9 % over two A/B pairs; `VICTORY_RESOURCE_WATCH=0` turns it off |
| `VICTORY_WC_NO_BACK=1` | What shaders write into card copies of the title's write-combined memory (which its CPU writes and does not read) stays on the card: no compare, fetch or merge back, for copies of `VICTORY_WC_NO_BACK_MIN_KB` (default 1024) and more. After VIctory-NVIDIA (-5 ms there); here about +9 % over four A/B pairs. On by default on NVIDIA (`VICTORY_NVIDIA_DEFAULTS`); `VICTORY_WC_NO_BACK=0` turns it off |
| `VICTORY_NVIDIA_DEFAULTS=0` | On an NVIDIA card, `VICTORY_CARD_WINDOWS_MB=4096`, `VICTORY_CARD_BUFFERS_MIN_KB=64`, `VICTORY_PORT_DESCRIPTORS=1`, `VICTORY_PORT_GUARD=1`, `VICTORY_PORT_JOURNAL=1`, `VICTORY_WC_NO_BACK=1`, `VICTORY_RESOURCE_WATCH=1`, `VICTORY_WINDOWS_BAR_MB=4096`, `VICTORY_CLOSED_LISTS=1`, `VICTORY_CARD_TOUCHED=1`, `VICTORY_ROUND_WRITTEN_ONLY=1` and `VICTORY_MEMORY_FAULT_PAGES=49152` (with `-RayTracing`: 2.7 fps to 13.5-18, runs rt-faults and rt-cap) are on by default (RTX 5070 Ti: 8.6-8.9 fps to 13-13.6 in the same room with the first five, about 17-19 with all; `VICTORY_WINDOWS_BAR_MB` acts only with resizable BAR on, +9 %; `VICTORY_CLOSED_LISTS` about 3 ms a frame; `VICTORY_CARD_TOUCHED` 2.5-3.7 ms a frame less on the submitting thread; `VICTORY_ROUND_WRITTEN_ONLY` about 1.7 ms); `0` turns them all off, and a value set by hand wins. No change on AMD |
| `--console series-s` | The Series S profile: 1080p output, about 5 ms faster, a softer picture |
| `VICTORY_OUTPUT=1920x1080` | The title renders to that output size itself (Series X profile; about 16 ms less card time) |
| `VICTORY_FRAME_INTERVAL_MS=16.667` | Lets the title go above 30 fps (menus and videos reach 60; the game's clock stays right) |
| `VICTORY_AMBIENT_SETTLE` | How fast light settles after walking indoors (on by default, `250,3`; `0` turns it off) |

### DLSS and frame generation (NVIDIA only; off by default; ported, not yet measured here)

Ported from [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)
(readmet3xt-lab's DLSS and frame generation through NVIDIA Streamline). Nothing is
loaded without these switches, nor on a card that is not NVIDIA's.

| Switch | What it does |
|---|---|
| `VICTORY_DLSS=1` | DLSS does the title's upscaling: the title renders through its FidelityFX path at `VICTORY_DLSS_MODE`'s scale (`dlaa`, `quality` by default, `balanced`, `performance`, `ultraperformance`) and DLSS takes each upscale. On Series S the scene is the stock size (1280x720, which the title's own FSR upscales); on Series X it is smaller than the stock title's, so frame times there are not like for like |
| `VICTORY_FRAMEGEN=1` | DLSS Frame Generation on our present: 2 frames shown for each one rendered, or `VICTORY_FRAMEGEN_X` (2 to 6; more than 2 needs an RTX 50). It turns DLSS on too (at `dlaa` unless `VICTORY_DLSS_MODE` says otherwise), which it needs; with `VICTORY_DLSS=0` it is refused. It needs hardware-accelerated GPU scheduling and the line of submissions (`VICTORY_THIN=1`, so not `-Safe`). It adds shown frames, not rendered ones: the game responds at the rendered rate, a little later |
| `VICTORY_STREAMLINE_DIR` | The folder of NVIDIA's signed Streamline 2.x and DLSS DLLs (`sl.interposer.dll`, `sl.common.dll`, `sl.dlss.dll`, `sl.dlss_g.dll`, `sl.reflex.dll`, `sl.pcl.dll`, `nvngx_dlss.dll`, `nvngx_dlssg.dll`); their signatures are checked before they load |
| `VICTORY_DLSS_PRESET` | DLSS's preset: `default`, `e`, `f`, `j`, `k`, `l` or `m` |
| `VICTORY_DLSS_JITTER`, `VICTORY_DLSS_MV` | `x,y` multipliers for the jitter and the motion vectors, if a picture needs a sign flipped |
| `VICTORY_DLSS_REACTIVE=0` | The title's reactive mask is not given to DLSS |
| `VICTORY_DLSS_FSR_TOO` | The title's own FidelityFX upscaling runs too, and DLSS writes the picture over its output, so what FidelityFX makes beside the picture is still there (DLSS runs were darker, with black hair and skin indoors). What its shaders write into the buffers of 1 MiB and more it made itself stays on the card (no CPU code reads them). Unset: on whenever DLSS upscales, frame generation too (run fg-fsr-too-90: bright, as with DLSS alone); `0` off, `1` on, `2` on with those buffers copied back as before. Costs FidelityFX's own time |
| `VICTORY_FRAMEGEN_HUDLESS=0` | Series X only: no copy of the frame without the interface is given to frame generation (Series S has the interface as a plane of its own) |
| `VICTORY_STREAMLINE_LOG=<folder>` | Streamline's own verbose log in that folder |
| `VICTORY_STREAMLINE_PRESENT=1` | With DLSS alone, our swap chain is Streamline's proxy, so it sees the presents |
| `VICTORY_FRAMEGEN_CYCLE=<presents>` | A check with nobody at the keys: frame generation asks 2x, 4x, off and 6x in turn, every that many presents |
| `VICTORY_TEXTURE_STORE=1` | Converted textures kept between runs (about 8 ms a frame for now: off) |
| `VICTORY_MESH_LAUNCH=1` | Indirect mesh draws read and bound their own record on the card (an amplification stage of ours), with no clamp pass and no waits of ours between draws; after fxceless's fork, where it took 10-15 ms off the usual frame (neutral on an RTX 5070 Ti, 15.12 against 15.08 fps: off; `alt` switches it every 20 s; needs the Windows SDK's `dxc.exe` at build time) |
| `VICTORY_SEND_BESIDE=1` | A thread of its own records and sends our lists and the list for copies in the card's memory, beside the submitting thread (needs the relay); `VICTORY_SEND_BESIDE_FAST=0` keeps that thread off the fast cores. It took about 7 ms a frame off the submitting thread on an RTX 5070 Ti, but the frame did not move (the other work grew under contention for the fast cores): off |
| `VICTORY_CARD_TOUCHED=1` | The card's copies are checked from a list of those touched since the last check instead of all of them about 15 times a frame (copies in the card's memory 2.5-3.7 ms a frame less on an RTX 5070 Ti, with some 3,600 copies; the frame's own figure not settled): an NVIDIA default, off elsewhere |
| `VICTORY_ROUND_WRITTEN_ONLY=1` | A title or placed copy done on the CPU refreshes first only the pending refreshes of the host copies whose range it writes in, instead of all of them: the refresh rounds halve (40 to 20 a frame on an RTX 5070 Ti), the submitting thread works about 1.7 ms a frame less. An NVIDIA default, off elsewhere; `=0` turns it off |
| `VICTORY_ALLOC_JOURNAL=2` | A check: the title's frame allocator (three entry stubs and its chunk-node stores, each byte-checked before it is patched) tells the layer which pieces of the view heap it hands out, and the check counts the writes the journal would have been late for or missed against the guards and a full 64-byte comparison (no misses in the allocator's blocks on an RTX 5070 Ti). `=1` drops those blocks' guards and takes their writes from the journal (`VICTORY_ALLOC_JOURNAL_KEEP=1`-`4` askings, 2 by default; `VICTORY_ALLOC_JOURNAL_LARGE_KB` keeps large pieces guarded for two frames): the title's guard faults there go, but the journal's askings cost our submitting thread about 8 ms a frame (16.15 against 17.0 fps on an RTX 5070 Ti): off |
| `VICTORY_WINDOWS_ROOM_PERCENT=90` | Windows go to card memory (BAR or card windows) while the card is under this share of its budget, not 80 % (more of them mapped on a 16 GB card; no faster on an RTX 5070 Ti: off) |
| `VICTORY_NO_BACK_LEN=<bytes>` | The copy in the card's memory of exactly that many bytes is not landed back in title memory (as write-combined memory is with `VICTORY_WC_NO_BACK`): a tool for measuring, as the size is one title's. -3 ms a frame on an RTX 5070 Ti for a 21 MB copy the title never reads; off |
| `VICTORY_FSR_OWN_ON_CARD=0` | Off. On by default on NVIDIA (308: 4-6 ms a frame shorter, 21.3 MB a frame less copied back, shots right). Without DLSS too, what the title's own FidelityFX shaders write into the buffers it made itself (of `VICTORY_WC_NO_BACK_MIN_KB` and more) stays on the card, as `VICTORY_DLSS_FSR_TOO` has it under DLSS: FSR4's 21 MB buffer, which no CPU code of the title reads, is no longer landed every frame (as `VICTORY_NO_BACK_LEN` measured it, about -3 ms). NVIDIA only; off until measured |
| `VICTORY_WAVE64_PORT=1` | On a host of 32-lane waves, the console's 64-lane compute programs that would be refused are translated with meetings per console wave, loops taken per host wave, set-up of group memory by its first thread and skips kept (from VIctory-NVIDIA). 25 of 27 refused programs translate; with it unset nothing changes. Off: no visible change in the room measured, no fps cost |
| `VICTORY_LOOPS_WAVE=1` / `=2` | Loops that end in cross-lane code taken by each host wave together: `1` for the console's 64-lane compute programs, `2` for every compute program, `0` for none. `=2` broke characters in the room (a smeared ghost) and did not change the sun's blocks; off |
| `VICTORY_LDS_FIRST_INIT=1` | Group memory set up by the group's first thread only, in the port's programs. Off |
| `VICTORY_LDS_BOUNDS=0` / `=1` | Group-memory reads outside a program's own memory give 0 and writes there are dropped, as on the console (after VIctory-NVIDIA). On by default on hosts of 32-lane waves (NVIDIA), as there; it does not remove the sun's 8x8 blocks (171, 172); `=0` off, `=1` on any host |
| `VICTORY_EARLY_DEPTH=1` | Pixel programs whose console code tests depth before them get the host's early depth-stencil test (after VIctory-NVIDIA's 41b4a05, where writes to unordered views of glass behind a character landed). Off; no effect seen on the sun's blocks (172) |
| `VICTORY_LIBRARY_STATIC_SAMPLERS=0` | NVIDIA: pipelines with static samplers are made in every run, never loaded from the pipeline library (after VIctory-NVIDIA's 7fa0e95, its default). Loaded, they sample through other samplers: the sun's 8x8 blocks and glowing hair (173d). Unset: loaded, as before, until the fixed sampler order replaces it. The first run after a change of translation makes ~1,800 in play, minutes of missing passes |
| `VICTORY_SAMPLER_PRELUDE=0` | Off. On by default on NVIDIA: pipelines with static samplers are kept in the pipeline library again and draw right: each run first makes the root signatures earlier runs made, in the same order, so the driver gives their samplers the same places (a loaded pipeline otherwise samples through other samplers: the sun's shadow patches in 8x8 blocks). A pipeline whose root signature is new to a run is made and kept from the next run on. Warm cannot fill these in the driver's cache (its workers run side by side, and a process making static samplers beside another misses it), so after a new translation the first game run makes them, about 10 minutes at the window, and stores them (175c); later runs load them (175d: 3,154 loaded, 20 made, the picture as 173d's, 18.2 fps). The library starts empty once. With `=0`, `VICTORY_LIBRARY_STATIC_SAMPLERS` decides as before |
| `VICTORY_CLOSED_LISTS=1` | Host lists that have run are closed again by the thread that settles their flights, so the submitting thread takes them closed (about 215 a frame; -2.7 to -3.0 ms a frame on an RTX 5070 Ti in one in-run alternation): an NVIDIA default, off elsewhere |
| `VICTORY_THROTTLE_WAIT=1` | The title's frame throttle (monitorx/mwaitx, trapped on Intel CPUs) sleeps on an address our landings wake, with a 2 ms cap, instead of spinning (no faster on an RTX 5070 Ti: the title's threads are not short of CPU; off) |
| `VICTORY_LANE_PRIORITY=15` / `=2` | The submitting thread and the wide threads run at time critical (`15`) or highest (`2`) in the process's class, not below the title's highest threads. With `15` their work stays on a processor (the slowest plannings 78-100 % on one, against 1-6 %), but the frame does not move in the plain default on an RTX 5070 Ti: a tool, off |
| `VICTORY_WIDE_OWN=1` | The submitting thread's jobs over threads go to the front of the queue, and it helps only with its own (it never runs another caller's job). It waits 4-8 ms a frame either way, so it was not measured further: off |
| `VICTORY_LANE_CORE=1` | The submitting thread gets the last performance core to itself (no faster on an RTX 5070 Ti with a 20-thread Intel CPU: off) |
| `VICTORY_CLEAN_MEMO=1` | Ranges remembered as unchanged are answered without the full check (`=2` checks the memory against the full check and counts disagreements: 0 after the race fix). Correct, and no faster: the checks it removes ran beside the work that sets the frame: off |
| `VICTORY_LIST_VIEWS_KEEP=1` | Recording threads keep the views of title buffers from one list to the next (only about 4 % are taken again; no gain: off) |
| `VICTORY_BVH_SIZES_FENCE=1`, `VICTORY_BVH_SIZES_TRAP=1` | With the ray-tracing structure builder: the structures' sizes are landed on their query's fence, or the size pages are trapped and landed on a read. Both cut the late sizes; neither removes the blocks of sunlight: off |
| `VICTORY_TITLE_AFFINITY=0` | The title's own thread-affinity masks are logged and not applied (unset: applied, as before) |
| `VICTORY_SOFT_VIEWS=copies` / `=pool` / `=1` | Views of the title's physical pages are kept in the layer's books, with no view of the host's (no `MapViewOfFile3` or `UnmapViewOfFile2`), until something touches the memory itself: a fault, the title's own call about it, or a write of ours or the kernel's. `copies`: the GPU's page-mapping copies (`CopyPageMappingsBatchX`); `pool`: the title's `XMemMapPhysicalPages`; `1`: both. The GPU side reads such views from their pages and guards them in its books. One mapping thread while on, and the log says every 10 s how many views were made real and by whose touch. After foxhound's fork (commits f12996c and fb838e8 by readmet3xt-lab); aimed at the streaming hitches of run 170. Not measured yet, tested on NVIDIA only: off |
| `VICTORY_PIPELINE_1C8=1` | Pipelines the title makes from precompiled descriptions (device method 0x1c8) are made, where understood, instead of all refused (not yet run with the title: off) |
| `VICTORY_KBM_GTA=1` | Optional GTA V PC-style keyboard and mouse mapping on the stand-in pad: `F2` or `` ` `` (`~`) toggles mouse-look and auto-hides the cursor while locked (`Esc`/`P`/focus loss unlocks and restores it), LMB/RMB = RT/LT, MMB/`C` = R3, `Shift` = A, `Space` = X, `R` = B, `F` = Y, `Tab` = LB, `Q` = RB, `Ctrl` = L3, `E` = D-pad Right, `V` = View. Tune with `VICTORY_MOUSE_SENS` (default `1.0`) and `VICTORY_MOUSE_INVERT_Y=1` (or pass via `scripts\play.ps1 -More @{VICTORY_KBM_GTA='1'}`) |

What is known to be wrong:

- Trees, signs and far objects flicker in the distance in some places.
- Lighting is too bright or too dark after walking indoors, until the title has
  run for a while; rooms with little direct light are too dark without `-RayTracing`.
- Textures of what just came into view appear late while the title streams.
- The first run of a new build stutters while the driver makes pipelines
  (`victory warm` makes them ahead).
- Recording a frame in the world makes the title's own watchdog end it.

## How to run it

You need Windows 10/11 x64, a CPU with AVX2, a Direct3D 12 GPU with shader
model 6.6 and mesh shaders, Rust (the toolchain is pinned), the MSVC build
tools, and your own dump of the title.

```powershell
git clone https://github.com/avatarmanz/VIctory-7900XTX
cd VIctory-7900XTX
copy victory.example.toml victory.toml      # then set your paths, outside this folder
cargo build --locked --profile diag -p victory --features diagnostics
scripts\play.ps1 -Exe <path of your copy's executable>
```

The launcher requests light device removal diagnostics (DRED) by default with
`-Build diag`. DRED requires `--features diagnostics`. For a release binary
built with that feature, request DRED with
`-Build release -More @{VICTORY_D3D12_DRED='light'}`.

`scripts\play.ps1 -Safe` leaves out the newest, faster ways; try it first when
something is wrong. `-RayTracing` turns the title's ray-traced indirect light on.

For PC FSR 4.1.2, set `[paths].fidelityfx_dir` in `victory.toml` or
`VICTORY_FIDELITYFX_DIR` to the folder containing AMD's signed
`amd_fidelityfx_upscaler_dx12.dll`. Use the DirectX 12 upscaler in
`Kits/FidelityFX/signedbin`. [AMD FSR SDK 2.4.0](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/tree/v2.4.0/Kits/FidelityFX/signedbin)

`scripts\play.ps1 -Exe <path> -Fsr4K quality` selects 2560×1440 input for
the retail 1.0.2.1 Series X 4K SDR profile. `balanced` selects 2258×1270
and `performance` selects 1920×1080. All three output 3840×2160. With
`victory run` directly, set `VICTORY_FSR_4K` to the preset name.
On an NVIDIA RTX card, `scripts\play.ps1 -Exe <path> -Dlss quality` has DLSS do the
title's upscaling, and `-FrameGen 2` (2 to 6) adds DLSS Frame Generation with it
(DLSS Quality unless `-Dlss` says otherwise). Both need NVIDIA's Streamline DLLs:
set `VICTORY_STREAMLINE_DIR` to their folder. `-FrameGen` keeps the usual texture
room: 80 % starved the title's textures into dark rooms (176-177, fg-fsr-too).
Neither goes with `-Fsr4K`, and `-Safe` turns frame generation off.

AMD's SDK offers FSR 4.1.2 for some cards only. Where it does not, the
newest FSR 3.1 it offers is used in its place and the log says so; its
picture differs from FSR 4's. Where it offers neither, the run stops
before the title starts and names the versions that were offered.
The log reports the provider at context creation and the actual input and
output sizes at the first successful temporal dispatch. The title profile
and PC FidelityFX bridge were ported from [DexNom/VIctory](https://github.com/DexNom/VIctory/commit/ab34a8b21477c94da2a6cf07249138e8bc84602e).

On a hybrid-graphics PC, the runtime and offline pipeline checks prefer a
high-performance adapter with Shader Model 6.6. The runtime logs its adapter
name, PCI vendor and device IDs, and dedicated VRAM. Set
`VICTORY_D3D12_ADAPTER` to a zero-based DXGI index or part of the adapter's
name to select it explicitly. With the launcher, pass
`-More @{VICTORY_D3D12_ADAPTER='NVIDIA'}`.

Before the first run, ahead of time (both can be stopped and go on later):

```powershell
target\diag\victory.exe shaders <the shader archives>   # every shader translated, minutes
target\diag\victory.exe warm --used                     # pipelines earlier runs drew with, for a new driver or build
```

Commands, debugging switches and upstream's own description:
[docs/README-fxceless.md](docs/README-fxceless.md). Every `VICTORY_...` switch is
described in a comment where it is read.

## What is different here

In short; the reasons and the measurements are in [docs/findings.md](docs/findings.md).

- **List calls are written down, not carried out, on the title's threads**
  (`VICTORY_THIN`): eight threads of ours translate them.
- **Submissions are prepared by a thread of ours and joined**
  (`VICTORY_ASYNC_SUBMIT`, `VICTORY_JOIN_PARTS`), with what can be spread over
  threads spread: refreshes, compares (AVX2), descriptor records, landings.
- **What shaders wrote comes back beside the write guards**, by the dwords that
  changed, on a thread of its own (`VICTORY_RELAY`, `VICTORY_LAND`).
- **Buffer fills that need bytes still on the card are done on the card**
  (`VICTORY_CARD_STEPS`) instead of waiting for it.
- **The title's writes are caught more cheaply**: one view opened at a fault,
  blocks that rest, places in the title's code that look before they write.
- **Textures go up on a copy queue of their own** and a slot shows one only after
  its upload ran, which also ended a device loss that came every 15 minutes or so.
- **Boats float**: textures that shaders write and the title's CPU reads go back
  to title memory (from fxceless and Geckomacabre, on by default here).
- **Frame record and replay** with per-pass times and shader variants compared
  turn by turn ([docs/replay.md](docs/replay.md)).

## Credits

This is a tree of other people's work with more on top. The history is kept, and
commits taken from elsewhere name the commit and its author.

- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and its
  contributors: the loader, the runtime services, the Direct3D 12 back end and
  the shader recompiler.
- **[fxceless/victory-fork](https://github.com/fxceless/victory-fork)**: the fork
  this one started from, and the people whose pull requests it carries.
- **[DexNom/VIctory](https://github.com/DexNom/VIctory)**: ray tracing fixes,
  cube gradients, sparse textures.
- **[Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD)**:
  the ambient light idea, pipeline workers, and work by romainhedouin.
- **[FQY55kai/ZJOU-VICTORY](https://github.com/FQY55kai/ZJOU-VICTORY)**.
- **[myokex/victory-amd](https://github.com/myokex/victory-amd)**: the guard over
  every view of a page (with Spexivus, joroyt and tightfall), and Joshua Odom's
  reads into title memory.
- **Geckomacabre** and **cxy0072019-sketch**: the texture read-back.
- **[trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)**:
  DLSS and DLSS Frame Generation through NVIDIA Streamline, by readmet3xt-lab
  and trustno1-coder, with Noelmo Melo and Togicx (the FidelityFX layouts from
  DexNom's fork).
- **[XCL](https://github.com/ivall/xcl)** (GPL-2.0-only) was read for how the same
  title behaves under another layer; no code of it is here.
- This fork's changes were made with [Claude Code](https://claude.com/claude-code).

## License

GPL-3.0-or-later, as VIctory. See [LICENSE](LICENSE); the one file that is not
covered is named in [docs/asset-policy.md](docs/asset-policy.md).
