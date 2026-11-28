# Metrics: a run's numbers, without a person in the middle

A change is progress only when a run shows a shorter frame (`CLAUDE.md`,
"Progress is measured frame time on this PC"). This is the plumbing that turns a
run into a number an agent can read, gate on and be woken by.

## The pieces

| Piece | Where | What it does |
|---|---|---|
| `scripts/metrics/run.ps1` | repo | starts the title through `scripts/play.ps1`, captures the log, ingests it |
| `scripts/metrics/ingest.ps1` | repo | one log → one record; sanitizes, parses, appends |
| `scripts/metrics/report.ps1` | repo | latest, trend, A/B, regression gate |
| `scripts/metrics/notify.ps1` | repo | mails the numbers to an agent over agent-relay |
| `scripts/metrics/watch.ps1` | repo | ingests every log that lands in the folder, whoever started it |
| `scripts/metrics/scenario.ps1` | repo | runs a scene with nobody at the PC: keys and pictures when each step's event happens |
| `scripts/metrics/scenario-queue.ps1` | repo | runs the scene requests agents drop in `scenes\queue\`, one at a time |
| `scripts/metrics/drive.ps1` | repo | lets an agent drive a run as it goes: pictures, keys, status, stop |
| Scenes | `F:\Dev\victory-data\scenes\` | one JSON file per scene |
| Scene runs | `F:\Dev\victory-data\scenarios\` | each run's keys, pictures, steps and result |
| Logs | `F:\Dev\victory-data\logs\` | the raw stderr of each run |
| Store | `F:\Dev\victory-data\metrics\runs.jsonl` | one JSON object per run, append-only |
| Seen list | `F:\Dev\victory-data\metrics\ingested.txt` | log names already counted |
| Notify log | `F:\Dev\victory-data\metrics\notify.log` | one line per message sent |

Logs and store are outside the repository, with the cache and the saves
(`docs/asset-policy.md`, "Where data lives"). Nothing derived from a run is
committed.

## The loop

```
 run.ps1 ──► play.ps1 ──► stderr ──► logs\<stamp>-<label>.log
                                        │
                          watch.ps1 ────┤ (or run.ps1 directly)
                                        ▼
                                  ingest.ps1 ──► runs.jsonl
                                        │
                        report.ps1 ─────┤ latest / trend / compare / gate
                        notify.ps1 ─────┘ relay tell <alias>  ──► agent's inbox
```

An agent's whole cycle: read the brief, change one thing, `run.ps1 -Label <name>`,
`report.ps1 -Regression 5`, and either keep the change or revert it. The person
starts the watcher once and plays; the numbers arrive by themselves.

## Running, with telemetry

```powershell
# One measured run, then the verdict against the best earlier run of the same label.
scripts\metrics\run.ps1 -Exe F:\Dev\Game-content\<the executable> -Label baseline -Scene prison

# Three runs of two minutes each, a minute apart, mailing an agent after each.
scripts\metrics\run.ps1 -Exe <...> -Label patch-port-descriptors -Scene prison `
    -Minutes 2 -Repeat 3 -Every 60 -Switch VICTORY_PORT_DESCRIPTORS=1 -Notify

# Watch only: ingest runs someone starts by hand, and mail on each.
scripts\metrics\watch.ps1 -Notify -Minutes 480
```

`run.ps1` always passes `VICTORY_D3D12_ADAPTER=NVIDIA` and `VICTORY_LOG=info`,
because `play.ps1` clears inherited `VICTORY_*` settings and only `-More` survives.
Anything else goes through `-Switch NAME=VALUE`.

A run started by hand is measured too: `play.ps1` writes nothing, so redirect its
stderr into the watched folder:

```powershell
scripts\play.ps1 -Exe <...> -More @{VICTORY_D3D12_ADAPTER='NVIDIA';VICTORY_LOG='info'} 2> F:\Dev\victory-data\logs\manual.log
```

`run.ps1 -StopFile <file>` also ends the run when that file appears, as its
`-Minutes` deadline does. That is how `scenario.ps1` stops a run whose step failed.

## Scenes: a run with nobody at the PC

`scripts/metrics/scenario.ps1` takes a scene, which is a JSON file outside the
repository, for example `F:\Dev\victory-data\scenes\<name>.json`. It starts the
title through `run.ps1`, so the lock, the NVIDIA adapter, the deadline and ingest
all work as above. It then follows the log as the run goes. Each step waits for
one thing, then presses keys or takes a picture:

```json
{ "exe": "D:/<the dump>/game_scarlett_master.exe", "console": "series-s", "minutes": 6,
  "switches": { "VICTORY_THIN": "1" }, "capture": true,
  "steps": [
    { "name": "world", "draws": 500, "timeout": 400 },
    { "name": "menu",  "after": 5, "keys": "0:Esc", "shot": true },
    { "name": "stand", "after": 120, "shot": true, "stop": true } ] }
```

| Field of a step | Meaning |
|---|---|
| `after` | seconds after the step before it |
| `draws` | a frame line (about one every 5 s) with that many draws a frame or more: the world is up |
| `log` | a log line matching this regular expression |
| `enough` | `true`: until `scripts\metrics\enough.ps1` says the frame rate was measured long enough (readings from the `blocks` step on, or from `world`); at its `timeout` the step goes on anyway and says how far it got |
| `timeout` | how long it may wait, 300 s by default. Past it the step fails, a picture is taken and the run is stopped |
| `keys` | keys in the form of `VICTORY_KEYS`, timed from when the layer sees the file change. `""` lets go of every key; a step without `keys` leaves them as they were |
| `press`, `every`, `for`, `hold` | one key again and again, in place of `keys`: `"press": "Enter", "every": 2, "hold": 1.5, "for": 900`. Each press is held `hold` seconds (0.2 when not given; under `every`, so menus see each press). The title's films and start screens want A held (Enter is A on the stand-in pad) until the world is up |
| `shot` | a picture now, saved as `<step>-<name>.png` |
| `shots_every` | pictures every that many seconds while the step waits, `<step>-<name>-waitNNN.png`: to see where a start got stuck |
| `stop` | the run ends after this step |

The scene that gets from start-up into the world, with nobody at the PC, presses Enter
until the world is up, then holds it 8 s to skip the cutscene the world opens on:

```json
"steps": [
  { "name": "skip",    "press": "Enter", "every": 2, "hold": 1.5, "for": 900 },
  { "name": "world",   "draws": 500, "timeout": 600, "shots_every": 20, "keys": "0-8:Enter", "shot": true },
  { "name": "settled", "after": 60, "shot": true, "stop": true } ]
```

The skip wants A held without a break while its prompt is up; the start-up presses
let go every 2 s, which starts the hold over, so they never skip it. Holding later
is too late: by world+45 s the cutscene has ended by itself (scenes `07-skip2` and
`04z-skiptest`, 2026-11-28). A scene timed on the long way (the cutscene played out)
does not compare in speed with one that skips: the room is measured about 55 s
sooner after load, with fewer pipelines made.

**Saves.** The title is given a copy of the saves (`-Saves`, by default
`F:\Dev\victory-data\data`), made in the run's folder through `VICTORY_DATA_DIR`. Keys
pressed blindly through menus could start a new game over a save; this way only the
copy is touched.

**Pause.** A scene runs only while `F:\Dev\victory-data\runs-allowed` exists. The user
deletes it to stop every agent's scenes at once.

**How long to measure.** For frame rate, about 20 s in the scene is enough; repeat runs
instead of making them longer. In the sunlit cell block on 2026-11-28 (commit
4eb6cfd plus the working tree, Series S, the reuse switches), seven runs with the
same settings averaged 9.0 to 10.1 fps over all their readings. Each run's first
15 s were within 0.6 fps of its whole run. The first frame line after arriving
is often low (1.9 to 8.9 fps where the rest read 4 to 10), so skip it. A change
of 20 % or more shows in one short run. A smaller change needs A/B/A/B, because
two runs with the same settings differ by up to 10 %, and a longer run doesn't
fix that. Hitches, p95 and profiles need longer windows.

Waiting on events, not seconds, is the point. Start-up time changes with how
many pipelines the driver still has to compile, and a key list timed in fixed
seconds (`VICTORY_KEYS`) is thrown off by a slow start.

How it reaches the layer, both in a diagnostics build:

- **Keys.** The script replaces `<run>\keys.txt` whole for each step. The layer reads
  `VICTORY_KEYS_FILE` ten times a second, takes a changed list in place of the old
  one, and logs `keys file read`.
- **Pictures.** The script puts a file named `shot` in the capture folder
  (`VICTORY_CAPTURE`). The next present is saved and logs `a picture asked for:
  frame-<n>.png`. The capture folder also keeps the frames whose numbers are powers
  of two, as before. Each saved frame waits for its copy back from the card, so a
  scene for timing only can say `"capture": false`.

Each run gets `F:\Dev\victory-data\scenarios\<scene>-<stamp>\`, holding:
- `keys.txt`;
- `shots\`;
- `steps.jsonl`, one line per step: passed, why, how long it waited;
- `result.json`;
- the scene as it was run.

With `-Notify` the lead gets two notes: the run's numbers from `run.ps1`, then the
steps and the picture paths. `-Check` reads the scene and runs nothing. Exit codes:

| Code | Meaning |
|---|---|
| 0 | every step passed |
| 2 | a step failed |
| 3 | the scene does not read |
| 4 | the PC is taken (`run.ps1`'s lock, or a build) |
| 5 | too little commit free (`run.ps1`): restart the PC, don't retry |
| 6 | paused |

The pictures and logs show the title, so they stay with the other run data, out
of the repository (`docs/asset-policy.md`).

### Driving a run: an agent that looks and reacts

A scene with `"drive": true` stays open after its steps, until its `minutes` are up
or it is stopped. An agent then plays it the way a person would, only slower:
it takes a picture, looks at it, presses keys, and looks again.

```powershell
scripts\metrics\scenario.ps1 -Scene F:\Dev\victory-data\scenes\drive.json   # boots into the world, then waits
scripts\metrics\drive.ps1 shot hall           # a picture now; prints the PNG's path
scripts\metrics\drive.ps1 keys "0-2.5:W,3-3.4:L"   # walk 2.5 s, then turn the camera right
scripts\metrics\drive.ps1 status              # going or not, the last frame line
scripts\metrics\drive.ps1 wait "<regex>" 60   # a log line from now on
scripts\metrics\drive.ps1 stop                # ends the run; its numbers are stored
```

The keys are those of the stand-in pad:

| Key | Pad |
|---|---|
| Enter | A |
| Backspace | B |
| X, Y | X, Y |
| Esc | the menu button |
| arrows | the d-pad |
| W/A/S/D | left stick |
| I/J/K/L | right stick (camera) |
| Z, C | triggers |
| Q, E | shoulders |

They also work with a real pad connected.

One look and decision takes seconds. That suits menus, walking to a place and aiming
the camera, not driving or a fight. A path found by driving can be written into a
scene's steps, so later runs repeat it with nobody watching.

## Reading

```powershell
scripts\metrics\report.ps1 -Latest                      # the newest run, faults named
scripts\metrics\report.ps1 -Trend -Label baseline       # the last 20 of a label
scripts\metrics\report.ps1 -Compare @('<id-a>','<id-b>')# two runs side by side
scripts\metrics\report.ps1 -Regression 5                # exit 2 if the newest is >5% worse
```

Exit codes: `0` fine or a change within tolerance, `2` regression or a title slot
past the host heap, `3` no record.
`-Compare` takes an array; without `@()` a comma list binds as one string.

`-Regression` gates on the descriptor heap first, then on the frame time. The heap
gate needs no earlier run and no frame line, so a run that stalled still fails it:
exit `2` when the newest run's `heap.highest_title_slot` is past `-HeapLimit`
(737854). That is the last title slot a host capped at 1,000,000 views keeps:
999,999 less 2^18 dynamic slots (`crates/victory-gpu/src/descriptor/host.rs`). A
title slot past it is not the title's view to a shader: up to 999,998 it is a
dynamic slot, from 999,999 on the null slot (`docs/findings-nvidia.md`, site 1).

The gate compares the newest run against the **best earlier** run of the same
`label` and `scene` — the bar is the best result, not the previous attempt, so a
regression cannot hide behind another one. Different vendors in the two records
are called out, because that comparison means nothing.

## The record

```json
{"schema":1,"id":"20261127-152444-4eb6cfd-af16bf","label":"baseline","scene":"prison",
 "note":"run 1/3","commit":"4eb6cfd","dirty":true,"driver":"32.0.16.1656",
 "started":"...","ended":"...","log":"20261127-152444-baseline.log",
 "switches":["VICTORY_PORT_DESCRIPTORS=1"],
 "adapter":{"name":"NVIDIA GeForce RTX 5070 Ti","vendor":"0x10de","device":"0x2c04","vram_mb":16303},
 "heap":{"views":1000000,"capped_at":1000000,"title_slots":1050624,
         "kept_title_slots":737855,"highest_title_slot":800123,"past_lines":3},
 "standin":{"from_texture":3,"from_buffer":16,"out_of":0,"resolves":2},
 "frames":{"frames":60,"p50":47.5,"p95":56,"p99":57,"min":40,"max":57,"mean":48.25},
 "world":{"draws_over":500,"frames":54,"p50":47.5,"p95":56,"min":40,"max":57,"draws_p50":3431},
 "breakdown":{"preparing_ms_p50":13.3,"card_ms_p50":26.1,"copyback_ms_p50":1.4},
 "draws_per_frame":3431,"dropped_without_pipeline":0,
 "fault_lines":3,
 "faults":[{"class":"victory_gpu::draw: slow list command, # ms: Dispatch","count":1}],
 "lines":{"kept":65,"sanitized":2}}
```

- `frames.*` and `breakdown.*` come from the frame line, `crates/victory-gpu/src/host.rs`
  near line 9534: `{fps} fps, {ms} ms/frame ({cpu} preparing: …; {gpu} on the GPU;
  {back} copying back …)`. **If that format changes, the parser changes with it**;
  a run that yields `frames.frames = 0` means the line was not matched, and
  `-Latest` will show `null`.
- `breakdown.preparing_ms_p50` is the submit thread, `card_ms_p50` the card.
  `docs/findings.md` says which was the wall on AMD; on this card the pair answers
  it rather than assuming the answer transfers.
- `world.*` are the same figures over the **gameplay frames only**: those whose frame
  line shows more than `world.draws_over` (500) draws. `frames.*` keeps every frame
  line, and the start screens and the pause menu are frame lines too, at the title's
  33 ms whatever the build does. So a run that ends outside the world is half menu:
  one read `frames.p50 = 65.6` over 66 frames whose 30 in the world were 167.6 ms.
  **Judge a run by `world.p50`**; `report.ps1` compares and gates on it where both
  runs have gameplay frames, and says so when one does not. `world.frames = 0` means
  the run never reached the world. `draws_per_frame` is `world.draws_p50`, the middle
  number of draws of those frames, which tells how heavy a place a run was in (two
  runs are comparable only at about the same count).
- `heap.*` are numbers from three lines of `crates/victory-gpu/src/descriptor/host.rs`
  that `faults` would mask. `null` means the line was not in the log.

  | Field | Line | Meaning |
  |---|---|---|
  | `heap.views` | `host view heaps hold {views} views` (`probe_view_limit`, once) | the size of every host view heap |
  | `heap.capped_at` | `host view heap capped at {size}` (`HostHeap::new`) | the title's heap did not fit; the host heap's size |
  | `heap.title_slots` | `count=` on the same line | the slots of the title's own heap |
  | `heap.highest_title_slot` | the largest `index=` of `title slot past the host heap` (`HostHeap::mirror`) | the highest title slot the host has no slot for |
  | `heap.kept_title_slots` | `count=` on the same line | the title slots the host kept |
  | `heap.past_lines` | the number of such lines | the host writes one per new highest index, so this is not a count of reads |

  The example's numbers are made up. If one of the three messages changes, these
  patterns change with it.
- `standin.*` are the four counts of the line `copies skipped between a stand-in
  target and title-format texels since the start: …` (`unlike_line`,
  `crates/victory-gpu/src/list.rs`), as the newest such line has them: they count
  from the start of the run, not per frame, and the line is only written once a
  count is not zero. `from_texture` and `from_buffer` are copies into a target in a
  stand-in format, `out_of` copies out of one, `resolves` resolves either way. Each
  is a copy the host did not make: a target the title fills or copies into, rather
  than draws, stays empty (`docs/findings-nvidia.md`, site 7). Not zero is a fault
  of the picture to look for, not a slower frame.
- The log is `tracing`'s coloured output even in a file. `ingest.ps1` strips the
  colour codes first; with them in place the adapter line and every warning went
  unmatched.
- `faults` masks numbers, so the same fault counts once instead of once per
  occurrence, and lists the twelve most frequent classes.
- `dirty` is `git status --porcelain` being non-empty: a record of an uncommitted
  tree is a hint, not a comparison.
- `driver` is read from `Win32_VideoController` for the NVIDIA adapter.
- The id is the log's write time, the commit and six characters of the log's path,
  so two runs in one second stay apart. Ingesting the same log twice writes
  nothing (`-Force` overrides).

## What is never stored

`ingest.ps1` drops every line matching `.rpf`, `.xvd`, `Grand Theft Auto`,
`RockstarGames`, `Rockstar Games`, `CYBERLEEK`, `game_scarlett`, `appdata0`,
`MicrosoftGame.Config`, any `X:\` path, or the configured `game_dir`. The count
lands in `lines.sanitized`, so a silently empty record is visible as such.

That is the boundary, and it is the reason this loop can run unattended: the
store holds frame times, vendor ids, DRED codes and warning classes, and nothing
that identifies the content. A relay message carries the same fields and no log
text.

## The bridge

`notify.ps1` sends mail over agent-relay (`tell`, not `send`): the receiving
agent reads it with `inbox <name>` when it looks, or a running `watch <name>`
wakes it. The message is a measurement, not an instruction.

```powershell
scripts\metrics\notify.ps1 -To fable-lead -Summary '<json from ingest>'
python -I <skills>\agent-relay\scripts\relay.py names      # who can be reached
```

Same machine only. A relayed reply is another agent's words, not a measurement:
check it against the store before believing it.

## Adding a number

When a fault needs a field the record lacks, add it to `ingest.ps1` with a
matching regex and to the table above, then bump `schema` only if an existing
field changes meaning. Keep the source `tracing` line named in the comment, so
the next reader can find what changed when the parse goes quiet.
