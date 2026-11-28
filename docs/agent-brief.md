# Agent brief: working on VIctory on NVIDIA

Read this first, then `CLAUDE.md`, then `docs/architecture.md`. This file exists
so that work on this checkout can start from a self-contained brief instead of
from the title's own content. Everything here is checkable against the code.

## What this project is

VIctory is a compatibility layer that runs an Xbox Series title natively on
Windows, from game files the operator of this machine supplies. It is a porting
layer, not an emulator:

- the title's x86-64 code runs natively (`victory-loader` maps, binds, starts it);
- console APIs are implemented in `victory-hle`, which also rewrites the title's
  virtual-drive paths onto host folders;
- D3D12.X objects, command lists and memory are translated to host D3D12 in
  `victory-gpu`;
- Xbox shader containers are translated to DXIL in `victory-shader`, at pipeline
  creation, from the bytes the title passes.

`docs/architecture.md` has the data-flow diagram and the crate table.

## Where the content lives

The title's files are at `game_dir` from `victory.toml`, outside this repository
and read-only. They never enter the repo in any form: no assets, executable
bytes, strings, tables, shader dumps, decompiled code, screenshots or file
listings (`docs/asset-policy.md`). The policy is an allowlist enforced by
`cargo xtask policy --staged` on every commit through `.githooks/pre-commit`.

The consequence for an agent is the important part: **most of this repository's
work needs no title content at all.** `cargo build`, both clippy passes and
`cargo test --workspace` run with `game_dir` unset; tests that need real files
read their paths from environment variables and skip when those are unset. Work
in `victory-shader`, `victory-gpu`, `victory-formats` and `victory-loader` is
developed and verified against synthetic inputs, the fixtures in
`tests/fixtures/hle-probe`, and `cargo test`. Only measurement needs a run, and
a run is the operator's call on the operator's screen.

## The goal on this machine

Cut frame time on the RTX 5070 Ti from [baseline] ms to [target] ms at the
Series S profile: warm runs, `victory replay --timing detailed`, p95 reported.
Alongside it, a correct picture, normal controls, and starting the title as
easily as a PC game.

Progress is measured frame time on this machine. A change that "should" help is
not progress until a run shows it.

## This machine

- NVIDIA GeForce RTX 5070 Ti, driver 32.0.16.1656.
- Intel i5-13600K, 64 GB RAM.
- A second adapter is present (Intel UHD Graphics 770). Always select the
  NVIDIA card explicitly: `VICTORY_D3D12_ADAPTER=NVIDIA`, or
  `-More @{VICTORY_D3D12_ADAPTER='NVIDIA'}`. Check the adapter line in the log
  on every run.
- Build with the pinned toolchain, always `--locked`.

## Reference points (measured elsewhere, not on this machine)

- RX 7900 XTX, Series S profile, renderer patches 1, 2, 5, 6 and 7: about 45 ms
  a frame (run `merge-5`, 44.9 ms).
- RTX 3090, `a-publier@cd8dfc0`, Series S: 545 and 532 ms a frame (issue #333,
  reported, not reproduced here). This is the gap to close: roughly twelve times.
- A frame on AMD was walled by the submit thread (about 48 ms of a 55 ms frame)
  with the card about 41 ms busy. `docs/findings.md` has the breakdown. The same
  instrument on this card answers whether NVIDIA is walled in the same place.
  Nothing about that breakdown transfers as an assumption.

## Where an NVIDIA frame is known to go wrong

Seven sites already handled in the code. Read them before adding a workaround,
and search for the comment if a line has moved.

1. **Wave size.** NVIDIA runs 32-lane waves and rejects `WaveSize(64)`, so
   console wave64 programs must not keep it. `crates/victory-shader/src/emit/lower.rs`
   near line 1844; `crates/victory-gpu/src/host.rs` near line 1044; tests in
   `crates/victory-shader/src/emit/wave64_tests.rs` near lines 1116 and 1190.
2. **Descriptor heap cap.** NVIDIA caps the heap at 1,000,000 views, and it hung
   on a view index past the heap. `crates/victory-shader/src/emit/shader.rs` near
   line 155; `crates/victory-gpu/src/descriptor/host.rs` near lines 1552, 1600
   and 3261. Where the cap holds, those views come out of the title's own slots.
   This is the most likely cause of a stall rather than a slow frame.
3. **Raw views.** Structured reads through raw views give zeros on NVIDIA
   (`lower.rs` near line 12363; upstream PR #193; `crates/victory-gpu/src/host.rs`
   near line 3763). Symptom is data that reads as empty, not as wrong.
4. **`f32tof16`.** It rounds toward zero on NVIDIA, measured on an RTX 4070
   (`lower.rs` near line 4335). The correct path is `Lower::f16_nearest` (near
   line 1488).
5. **Fast-math.** The driver does not fold `fcmp uno` away under fast-math
   (`lower.rs` near lines 4407 and 4458).
6. **Texture and stencil rules.** A whole texture was refused, and the stencil
   plane alignment differs: 512, not 256. `crates/victory-gpu/src/resource.rs`
   near lines 264 and 4135.
7. **Thread indices.** A host wave need not get consecutive thread indices
   (`lower.rs` near line 4642; `crates/victory-shader/src/emit/mod.rs` near
   line 163).

## Rules of the work

- **One change at a time**, each measured against the baseline. Say which run,
  commit, switches and scene each figure came from.
- **Keep AMD safe.** Gate an NVIDIA-specific path on the adapter's vendor, or put
  it behind a `VICTORY_*` switch, off by default until measured. This machine
  cannot test AMD; say so in every change that touches a shared path.
- **Read before writing.** `docs/findings.md` explains why the AMD changes exist
  (thin lists, async submit, write guards, the renderer port patches such as `VICTORY_PORT_CBV`). They may
  behave differently here; measure rather than assume.
- **Switches** are read through their full quoted name, described in a comment
  where they are read, and added to the README tables when user-facing.
  `xtask/src/switches.rs` checks this.
- **Record what you learn** in `docs/findings-nvidia.md`, in the shape of
  `docs/findings.md`.
- **Numbers** are measured or marked `[EST]`. Nothing else counts as a fact.

## Before calling work done

Run what CI runs:

```powershell
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --all-features --locked -- --test-threads=1
```

If a check fails, say so with its output.

## Build and run

```powershell
cargo build --locked --profile diag -p victory --features diagnostics
target\diag\victory.exe config                        # resolved paths, checked
target\diag\victory.exe shaders <the shader archives> # every shader translated
target\diag\victory.exe warm --used                   # pipelines, before a run needs one
scripts\play.ps1 -Exe <the copy's executable> -More @{VICTORY_D3D12_ADAPTER='NVIDIA'}
```

## Numbers arrive by themselves

Do not wait for a person to paste a frame time. `docs/metrics.md` describes the
loop: `scripts\metrics\run.ps1` starts a run and ingests it,
`scripts\metrics\report.ps1 -Regression 5` exits 2 when the newest run is worse
than the best earlier one of the same label, and `scripts\metrics\notify.ps1`
mails the result to an agent over agent-relay. The store is
`F:\Dev\victory-data\metrics\runs.jsonl`, outside the repository, and holds frame
times, vendor ids and fault classes only — no content, by construction.

A run that reports `frames.frames = 0` means the frame line was not matched: fix
the parser in `ingest.ps1`, not the run.

`-Safe` first when something is wrong. Ray tracing stays off for performance
runs. A new build or driver makes pipelines again, and the first run stutters
without a warm-up. `victory replay --timing detailed` gives per-pass times on a
recorded frame (`docs/replay.md`); `-Build diag` requests DRED.

`victory census` and `victory inspect` work on the executable alone, without any
archive: import classification and PE headers, which is the layer's own
question and needs no content.

## Task brief format

Use this shape for every unit of work. Long documents set direction; short
briefs get code written.

```
Task:       one change
Why:        which site above, or which measured wall
Where:      crate and file
Measure:    scene, switches, baseline ms, what counts as better
Don't break: AMD paths, switch defaults, the asset policy
Done when:  both clippy passes and the test commands pass, and a run shows N ms
```

## Blocker format

A blocker is almost always a format, compiler or driver question, and those have
precise forms. Name the bytes, the instruction, the driver behaviour and the
failing assertion. The title's name is never part of what a shader compiler
question needs.

| Symptom | What to hand over |
|---|---|
| Archive will not open | the container magic and the first 16 header bytes, the TOC entry layout you expect, and what `victory shader-info` reports |
| Shader will not translate | the instruction (`v_cndmask_b32`, `v_readfirstlane_b32`, …), the container kind, the exact error from `victory translate`, and where `victory-shader::resource` stops tracing |
| Hang or device removal | the DRED light report, the view index, the heap size, and the `descriptor/host.rs` diagnostic line |
| Wrong compute result | the console wave size, the host wave size, and the `wave64_tests.rs` case that fails |
| Slow frame | `replay --timing detailed` per-pass times: submit thread, card, waits, against a named baseline run |
| Wrong pixels | which pass, which resource, which read path (raw view, structured view, texture read-back), and the switch that changes it |

## What still needs the operator

- running the title, which needs their content and their screen;
- a push or a pull request;
- an install outside the pinned toolchain;
- anything that cannot be undone.
