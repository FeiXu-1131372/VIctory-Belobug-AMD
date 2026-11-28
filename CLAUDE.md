# VIctory on NVIDIA: working rules for Claude

This checkout is where the user's NVIDIA study starts. VIctory is a compatibility layer that runs an Xbox Series title natively on Windows from files the user supplies (see `README.md` and `docs/architecture.md`). This fork was tuned on an AMD RX 7900 XTX. The study asks why NVIDIA cards run it so much slower, and makes it run well on this PC's card.

## The end goal

Help the user study how the layer works, demo it, and run the game on this PC with a native experience. That means:
- a steady frame rate, without hitches or stutter;
- a correct picture;
- normal controls;
- starting it as easily as a PC game.

Everything below serves that end. Judge each piece of work by whether it brings the native experience closer, and explain what you learn as you go, because the study is part of the point.

## The first steps

1. **Measure first.** Get a baseline on this PC before changing anything: the same scenes and switches as the README's RX 7900 XTX table, warm runs, ms per frame and p95, VRAM, the commit and the driver version.
2. **Explain the gap.** The README's reference points:
   - the RX 7900 XTX ran the city street at about 45 ms a frame (Series S profile, patches on);
   - an RTX 3090 report (README, issue #333) gave 532 to 545 ms a frame in Series S runs.

   Find where an NVIDIA frame goes (the submit thread, card time, waits) before guessing at causes.
3. **Close it.** One change at a time, each measured against the baseline. AMD must not get slower.

Progress is measured frame time on this PC. A change that only "should" help is not progress until a run shows it.

## This machine

- **GPU:** NVIDIA GeForce RTX 5070 Ti, driver 32.0.16.1656.
- **A second adapter is present:** Intel UHD Graphics 770. Always select the NVIDIA card explicitly: `VICTORY_D3D12_ADAPTER=NVIDIA`, or `scripts\play.ps1 ... -More @{VICTORY_D3D12_ADAPTER='NVIDIA'}`. Check the adapter line in the log on every run.
- **CPU and memory:** Intel i5-13600K, 64 GB RAM.
- **Not set up yet:** there is no `victory.toml`. Copy `victory.example.toml` and point every path outside this folder.
- **Game content:** the user will provide their own copy of the game at `F:\Dev\Game-content`, beside this checkout and outside it, as the asset policy requires. Point `game_dir` there. Put the cache and save data outside the repo too, for example `F:\Dev\victory-data\cache` and `F:\Dev\victory-data\data`. Until the folder exists, nothing that needs the game can run. Do code reading, builds, tests and preparation meanwhile.
- **Leave the game content alone:** read it, but never change, move or delete anything in `F:\Dev\Game-content`. Never copy any of it into the repo.

Re-check these facts before quoting them. They were read on 27 Nov 2026.

## Rule 1: no game data in this repository

Read `docs/asset-policy.md`. In short, nothing from the game goes in the repo, in any form: assets, executable bytes, strings or tables, shader dumps, decompiled code, screenshots, or listings of the dump's files. That covers files, string literals, fixtures, snapshots and docs.

- Game data, the cache and logs that contain game data live outside the repo, as set in `victory.toml`. The tools refuse to write below `.victory-root`.
- `cargo xtask policy --staged` runs on every commit through `.githooks/pre-commit` (`core.hooksPath` is set). Never bypass it with `--no-verify`.
- Tests that need real files read their paths from environment variables and skip when those are unset. They assert properties, never snapshots.
- If something slips into a commit, a follow-up commit is not enough. Tell the user at once; the policy requires a history rewrite.

## Build and checks

- **Toolchain:** pinned in `rust-toolchain.toml` (1.98.1, MSVC target). Always build with `--locked`.
- **Development build:** `cargo build --locked --profile diag -p victory --features diagnostics`, which writes to `target\diag\`.
- **Before calling work done, run what CI runs:**
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`
  - `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`
  - `cargo test --workspace --locked` (this includes the asset-policy test)
  - `cargo test --workspace --all-features --locked -- --test-threads=1`
- **Switches:** every `VICTORY_*` switch named in the docs must be read in the code through its full quoted name. `xtask/src/switches.rs` checks this.
  - Describe a new switch in a comment where it is read.
  - Keep it off by default until it is measured.
  - Add it to the README's tables when it is user-facing.

## Running the title

- **Translate and warm first:** `target\diag\victory.exe shaders <archives>`, then `victory warm --used`. A new build or driver makes pipelines again, and the first run stutters without a warm-up.
- **Launch:** `scripts\play.ps1 -Exe <path> -More @{VICTORY_D3D12_ADAPTER='NVIDIA'}`. Try `-Safe` first when something is wrong. Ray tracing stays off for performance runs.
- **Diagnostics:**
  - `victory replay` with `--timing detailed` gives per-pass times on a recorded frame (`docs/replay.md`).
  - Debugging switches are in `docs/README-fxceless.md`.
  - `-Build diag` requests DRED for device removals.
- **Running the game is the user's call.** It needs their dump and their screen. Prepare the exact command and the switches, and say what to watch for.

## NVIDIA facts already in the code

Earlier contributors left these where they handled them. Read them before adding a new workaround:

- **Wave size:** NVIDIA runs 32-lane waves and refuses `WaveSize(64)`, so console wave64 programs must not keep it. See `crates/victory-shader/src/emit/lower.rs` near line 1844, and `wave64_tests.rs`.
- **Descriptor heap cap:** NVIDIA caps the heap at 1,000,000 views, and it hung on a view index past the heap. See `crates/victory-shader/src/emit/shader.rs` near line 155, and `crates/victory-gpu/src/descriptor/host.rs` near lines 1552, 1600 and 3261.
- **Raw views:** structured reads through raw views give zeros on NVIDIA (`lower.rs` near line 12363; upstream PR #193).
- **`f32tof16`:** it rounds toward zero on NVIDIA (`lower.rs` near line 4335, measured on an RTX 4070).
- **Fast-math:** the driver does not fold `fcmp uno` away under fast-math (`lower.rs` near lines 4407 and 4458).
- **Texture and stencil rules:** a whole texture was refused, and the stencil plane alignment differs (`crates/victory-gpu/src/resource.rs` near lines 264 and 4135).
- **Thread indices:** a host wave need not get consecutive thread indices (`lower.rs` near line 4642).

Line numbers drift, so search for the comment if one has moved.

## How to work

- **Keep AMD safe.** Gate an NVIDIA-specific path on the adapter's vendor, or put it behind a switch. This PC cannot test AMD, so say so in every change that touches a shared path.
- **Record what you learn** in `docs/findings-nvidia.md`, in the shape of `docs/findings.md`:
  - where a frame goes;
  - faults found, and what they were;
  - what was measured and not worth it;
  - what is next.

  Name each figure's run, commit, switches and scene.
- **Read before writing.** `docs/findings.md` explains why the AMD changes exist. Many of them (the thin lists, async submit, write guards, the renderer port patches such as `VICTORY_PORT_CBV`) may behave differently on NVIDIA. Measure them there too; don't assume.
- **Keep history and credits.** Code taken from another fork names the commit and its author, as the existing history does.

## Git

- **Remotes:** `origin` is the user's fork (`FeiXu-1131372/VIctory-Belobug-AMD`), and `upstream` is Belobug's. The working branch is `a-publier`.
- **Commit or push only when the user asks.** Never push to `upstream`, and never open a pull request on someone else's repository without their word.
- **Commit messages:** one plain sentence of what changed and why, like the existing log.

## Working with the user

- **Write plainly:** short, plain sentences, and the result first.
- **Numbers:** only measured numbers count as facts. Mark an estimate [EST]. Take times from `date`, never from memory.
- **Decide, don't ask:** when one option is clearly better, take it and report the decision, its options and the reason. Ask only for what is their:
  - running the game;
  - a push or a pull request;
  - an install outside the pinned toolchain;
  - anything that can't be undone.
- **Report results faithfully:** if a check fails, say so with its output. A result relayed from another agent is either verified, or marked as reported.
