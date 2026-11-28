# Turns one run's stderr log into one record in the metrics store.
#
# The store lives outside the repository, beside the cache and the saves
# (docs/asset-policy.md: derived data stays out of the repo). Every record is
# sanitized before it is written: lines that name the content folder, an
# archive, a Windows path, or the title are counted and dropped, never stored.
#
#   scripts\metrics\ingest.ps1 -Log <log> -Label baseline -Scene prison `
#       -Switch VICTORY_THIN=1,VICTORY_RELAY=2
#
# Schema: docs/metrics.md.

param(
    [Parameter(Mandatory)][string]$Log,
    [string]$Label = 'run',
    [string]$Scene = '',
    [string[]]$Switch = @(),
    [string]$Store = 'F:\Dev\victory-data\metrics\runs.jsonl',
    [string]$Note = '',
    # A frame that drew more than this many things is in the world; the start
    # screens and the pause menu draw 1 to 11. Frames past it are the "world" figures.
    [int]$WorldDraws = 500,
    [switch]$Force
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Log)) { Write-Error "no log at $Log"; exit 1 }

$root = Join-Path $PSScriptRoot '..\..'
$root = (Resolve-Path $root).Path

# The content folder, read from the config, so it can be scrubbed.
$gameDir = ''
$config = Join-Path $root 'victory.toml'
if (Test-Path $config) {
    $m = Select-String -Path $config -Pattern "^\s*game_dir\s*=\s*'([^']+)'" | Select-Object -First 1
    if ($m) { $gameDir = $m.Matches[0].Groups[1].Value }
}
if (-not $gameDir -and $env:VICTORY_GAME_DIR) { $gameDir = $env:VICTORY_GAME_DIR }

$lines = Get-Content -LiteralPath $Log -ErrorAction Stop

# --- colour codes ---------------------------------------------------------
# The log is tracing's coloured output even when it goes to a file: the level,
# the target and every field name are wrapped in escape sequences
# ("ESC[3mindex ESC[0m ESC[2m= ESC[0m 800000"), which no pattern below expects.
# Without this the adapter line and every warning went unmatched.
$colour = [regex]::new("\x1b\[[0-9;]*[A-Za-z]")
$lines = @($lines | ForEach-Object { $colour.Replace($_, '') })

# --- sanitize -------------------------------------------------------------
# Anything that would carry the artifact into the store is dropped here.
$dropPatterns = @(
    '\.rpf\b', '\.xvd\b', 'Grand Theft Auto', 'RockstarGames', 'Rockstar Games',
    'CYBERLEEK', 'game_scarlett', 'appdata0', 'MicrosoftGame\.Config',
    '[A-Za-z]:\\'
)
if ($gameDir) { $dropPatterns += [regex]::Escape($gameDir) }
$drop = [regex]::new(($dropPatterns -join '|'), 'IgnoreCase')

$kept = New-Object System.Collections.Generic.List[string]
$dropped = 0
foreach ($line in $lines) {
    if ($drop.IsMatch($line)) { $dropped++; continue }
    $kept.Add($line)
}

# --- frame lines ----------------------------------------------------------
# "46.9 fps, 46.9 ms/frame (12.3 preparing: ...; 25.0 on the GPU; 1.2 copying back ...)"
$frameRe = [regex]::new(
    '(?<fps>\d+(?:\.\d+)?)\s+fps,\s+(?<ms>\d+(?:\.\d+)?)\s+ms/frame\s+\((?<cpu>\d+(?:\.\d+)?)\s+preparing:.*?;\s+(?<gpu>\d+(?:\.\d+)?)\s+on the GPU;\s+(?<back>\d+(?:\.\d+)?)\s+copying back.*?dropped\s+(?<dropped>\d+)')
$ms = New-Object System.Collections.Generic.List[double]
$cpu = New-Object System.Collections.Generic.List[double]
$gpu = New-Object System.Collections.Generic.List[double]
$backMs = New-Object System.Collections.Generic.List[double]
$firstDropped = -1
# "...; 1.2 copying back ...), 3431 draws/frame, dropped 293 without a host pipeline ..."
$drawsRe = [regex]::new('(?<draws>\d+)\s+draws/frame')
# (Not `$worldDraws`: that is the parameter `$WorldDraws`, PowerShell's names do not
# mind their case, and it is an int.)
$worldMs = New-Object System.Collections.Generic.List[double]
$worldCounts = New-Object System.Collections.Generic.List[double]
foreach ($line in $kept) {
    $m = $frameRe.Match($line)
    if (-not $m.Success) { continue }
    $ms.Add([double]$m.Groups['ms'].Value)
    $cpu.Add([double]$m.Groups['cpu'].Value)
    $gpu.Add([double]$m.Groups['gpu'].Value)
    $backMs.Add([double]$m.Groups['back'].Value)
    if ($firstDropped -lt 0) { $firstDropped = [int]$m.Groups['dropped'].Value }
    # Gameplay only. The start screens hold the title's 33 ms in any build, so a run
    # that ends outside the world is half menu, and its all-frame p50 says nothing of
    # the build (one read 65.6 ms over 66 frames whose 30 in the world were 167.6).
    $d = $drawsRe.Match($line)
    if ($d.Success -and [int]$d.Groups['draws'].Value -gt $WorldDraws) {
        $worldMs.Add([double]$m.Groups['ms'].Value)
        $worldCounts.Add([double]$d.Groups['draws'].Value)
    }
}

function Percentile([double[]]$sorted, [double]$p) {
    if ($sorted.Count -eq 0) { return $null }
    $rank = [math]::Ceiling($p * $sorted.Count) - 1
    if ($rank -lt 0) { $rank = 0 }
    if ($rank -ge $sorted.Count) { $rank = $sorted.Count - 1 }
    return $sorted[$rank]
}

$stats = @{ frames = 0; p50 = $null; p95 = $null; p99 = $null; min = $null; max = $null; mean = $null }
if ($ms.Count -gt 0) {
    $sorted = ($ms | Sort-Object)
    $stats.frames = $ms.Count
    $stats.p50 = [math]::Round((Percentile $sorted 0.50), 2)
    $stats.p95 = [math]::Round((Percentile $sorted 0.95), 2)
    $stats.p99 = [math]::Round((Percentile $sorted 0.99), 2)
    $stats.min = [math]::Round($sorted[0], 2)
    $stats.max = [math]::Round($sorted[-1], 2)
    $stats.mean = [math]::Round((($ms | Measure-Object -Average).Average), 2)
}

$breakdown = @{
    preparing_ms_p50 = if ($cpu.Count) { [math]::Round((Percentile ($cpu | Sort-Object) 0.50), 2) } else { $null }
    card_ms_p50      = if ($gpu.Count) { [math]::Round((Percentile ($gpu | Sort-Object) 0.50), 2) } else { $null }
    copyback_ms_p50  = if ($backMs.Count) { [math]::Round((Percentile ($backMs | Sort-Object) 0.50), 2) } else { $null }
}

# --- gameplay only ---------------------------------------------------------
$world = [ordered]@{ draws_over = $WorldDraws; frames = 0; p50 = $null; p95 = $null; min = $null; max = $null; draws_p50 = $null }
if ($worldMs.Count -gt 0) {
    $wsorted = ($worldMs | Sort-Object)
    $world.frames = $worldMs.Count
    $world.p50 = [math]::Round((Percentile $wsorted 0.50), 2)
    $world.p95 = [math]::Round((Percentile $wsorted 0.95), 2)
    $world.min = [math]::Round($wsorted[0], 2)
    $world.max = [math]::Round($wsorted[-1], 2)
    $world.draws_p50 = (Percentile ($worldCounts | Sort-Object) 0.50)
}

# --- adapter --------------------------------------------------------------
$adapter = @{ name = $null; vendor = $null; device = $null; vram_mb = $null }
$adapterRe = [regex]::new('adapter="?(?<name>[^"|]+?)"?\s+vendor=(?<vendor>0x[0-9a-fA-F]+)\s+device=(?<device>0x[0-9a-fA-F]+)\s+vram_mb=(?<vram>\d+)')
foreach ($line in $kept) {
    $m = $adapterRe.Match($line)
    if ($m.Success) {
        $adapter.name = $m.Groups['name'].Value.Trim()
        $adapter.vendor = $m.Groups['vendor'].Value
        $adapter.device = $m.Groups['device'].Value
        $adapter.vram_mb = [int]$m.Groups['vram'].Value
        break
    }
}

# --- descriptor heap ------------------------------------------------------
# Three lines of crates/victory-gpu/src/descriptor/host.rs, kept as numbers
# because the fault classes below mask them:
#   probe_view_limit, once:  "host view heaps hold {views} views; ..."
#   HostHeap::new, when the title's heap does not fit:
#                            "host view heap capped at {size}; ... count={count}"
#   HostHeap::mirror, once per new highest index:
#                            "title slot past the host heap index={index} count={count} ..."
# A host that caps its view heap (NVIDIA at 1,000,000) keeps fewer title slots
# than the title has. A title slot past them is not null to a shader: it is a
# dynamic slot (docs/findings-nvidia.md, site 1). `count` on the last line is
# how many title slots the host kept, so `highest_title_slot >= kept_title_slots`
# whenever the line appears at all.
$heap = [ordered]@{
    views = $null; capped_at = $null; title_slots = $null
    kept_title_slots = $null; highest_title_slot = $null; past_lines = 0
}
$viewsRe = [regex]::new('host view heaps hold (?<n>\d+) views')
$cappedRe = [regex]::new('host view heap capped at (?<size>\d+)(?:.*?\bcount=(?<count>\d+))?')
$pastRe = [regex]::new('title slot past the host heap(?<rest>.*)$')
foreach ($line in $kept) {
    $m = $viewsRe.Match($line)
    if ($m.Success) { $heap.views = [long]$m.Groups['n'].Value; continue }
    $m = $cappedRe.Match($line)
    if ($m.Success) {
        $heap.capped_at = [long]$m.Groups['size'].Value
        if ($m.Groups['count'].Success) {
            $count = [long]$m.Groups['count'].Value
            if ($null -eq $heap.title_slots -or $count -gt $heap.title_slots) { $heap.title_slots = $count }
        }
        continue
    }
    $m = $pastRe.Match($line)
    if ($m.Success) {
        $heap.past_lines++
        $rest = $m.Groups['rest'].Value
        $i = [regex]::Match($rest, '\bindex=(?<v>\d+)')
        if ($i.Success) {
            $index = [long]$i.Groups['v'].Value
            if ($null -eq $heap.highest_title_slot -or $index -gt $heap.highest_title_slot) {
                $heap.highest_title_slot = $index
            }
        }
        $c = [regex]::Match($rest, '\bcount=(?<v>\d+)')
        if ($c.Success) { $heap.kept_title_slots = [long]$c.Groups['v'].Value }
    }
}

# --- copies between a stand-in target and title-format texels --------------
# One line, printed with the frame-rate lines when any count is not zero
# (crates/victory-gpu/src/resource.rs, [standin-1127]):
#   "copies skipped between a stand-in target and title-format texels since the
#    start: N into a stand-in from a texture, N into a stand-in from a buffer,
#    N out of a stand-in, N resolves"
# A target the title copies into, rather than draws, stays empty where the
# skip applies. Any non-zero count here is a picture fault waiting to be seen.
$standin = [ordered]@{
    from_texture = $null; from_buffer = $null; out_of = $null; resolves = $null
}
$standinRe = [regex]::new(
    'copies skipped between a stand-in target and title-format texels since the start:\s*' +
    '(?<texture>\d+) into a stand-in from a texture,\s*' +
    '(?<buffer>\d+) into a stand-in from a buffer,\s*' +
    '(?<out>\d+) out of a stand-in,\s*(?<resolves>\d+) resolves')
foreach ($line in $kept) {
    $m = $standinRe.Match($line)
    if (-not $m.Success) { continue }
    $standin.from_texture = [long]$m.Groups['texture'].Value
    $standin.from_buffer = [long]$m.Groups['buffer'].Value
    $standin.out_of = [long]$m.Groups['out'].Value
    $standin.resolves = [long]$m.Groups['resolves'].Value
    break
}

# --- fault classes --------------------------------------------------------
# Warnings and errors, with numbers masked, so the same fault counts once.
$classes = @{}
$errorLines = 0
$classRe = [regex]::new('(?:WARN|ERROR)\s+(?<target>[a-z_:]+):\s*(?<msg>.*)$')
foreach ($line in $kept) {
    if ($line -match '(?:WARN|ERROR)\s') { $errorLines++ }
    $m = $classRe.Match($line)
    if (-not $m.Success) { continue }
    $msg = $m.Groups['msg'].Value -replace '\d+(\.\d+)?', '#'
    if ($msg.Length -gt 90) { $msg = $msg.Substring(0, 90) }
    $key = "$($m.Groups['target'].Value): $msg"
    if ($classes.ContainsKey($key)) { $classes[$key]++ } else { $classes[$key] = 1 }
}
$faults = @($classes.GetEnumerator() | Sort-Object -Property Value -Descending |
    Select-Object -First 12 | ForEach-Object { @{ class = $_.Key; count = $_.Value } })

# --- identity -------------------------------------------------------------
$commit = (& git -C $root rev-parse --short HEAD 2>$null)
$dirty = [bool](& git -C $root status --porcelain 2>$null)
$driver = $null
try {
    $gpu = Get-CimInstance Win32_VideoController -ErrorAction Stop |
        Where-Object { $_.AdapterCompatibility -match 'NVIDIA' } | Select-Object -First 1
    if ($gpu) { $driver = $gpu.DriverVersion }
} catch { }

$file = Get-Item -LiteralPath $Log
# Six characters of the log's name, so two runs in one second stay apart.
$sha = [System.Security.Cryptography.SHA1]::Create()
$tail = ([System.BitConverter]::ToString(
        $sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($file.FullName))) -replace '-', '').Substring(0, 6).ToLower()
$record = [ordered]@{
    schema   = 1
    id       = '{0}-{1}-{2}' -f $file.LastWriteTime.ToString('yyyyMMdd-HHmmss'), $commit, $tail
    label    = $Label
    scene    = $Scene
    note     = $Note
    commit   = $commit
    dirty    = $dirty
    driver   = $driver
    started  = $file.CreationTime.ToString('o')
    ended    = $file.LastWriteTime.ToString('o')
    log      = $file.Name
    switches = $Switch
    adapter  = $adapter
    heap     = $heap
    standin  = $standin
    frames   = $stats
    world    = $world
    breakdown = $breakdown
    draws_per_frame = $world.draws_p50
    dropped_without_pipeline = if ($firstDropped -ge 0) { $firstDropped } else { $null }
    fault_lines = $errorLines
    faults   = $faults
    lines    = @{ kept = $kept.Count; sanitized = $dropped }
}

# --- what the caller sees -------------------------------------------------
$summary = [ordered]@{
    id = $record.id
    adapter = $adapter.name
    driver = $driver
    commit = if ($dirty) { "$commit (dirty)" } else { $commit }
    frames = $stats.frames
    p50_ms = $stats.p50
    p95_ms = $stats.p95
    world_draws_over = $world.draws_over
    world_frames = $world.frames
    world_p50_ms = $world.p50
    world_p95_ms = $world.p95
    preparing_ms = $breakdown.preparing_ms_p50
    card_ms = $breakdown.card_ms_p50
    faults = $errorLines
    heap_views = $heap.views
    highest_title_slot = $heap.highest_title_slot
    sanitized_lines = $dropped
    store = $Store
}

$dir = Split-Path -Parent $Store
if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Object }

# The same log ingested twice is one run, not two. It still answers with the summary:
# notify.ps1 reads that, and a watcher's second look at a run's log must mail the same
# figures as the first (it once mailed the record, which has other names).
if ((Test-Path $Store) -and -not $Force) {
    $seen = Select-String -LiteralPath $Store -SimpleMatch -Pattern "`"id`":`"$($record.id)`"" -Quiet
    if ($seen) {
        Write-Host "already in the store as $($record.id); nothing written"
        $summary | ConvertTo-Json -Depth 4
        exit 0
    }
}

$json = ($record | ConvertTo-Json -Depth 6 -Compress)
Add-Content -LiteralPath $Store -Value $json -Encoding UTF8

$summary | ConvertTo-Json -Depth 4
