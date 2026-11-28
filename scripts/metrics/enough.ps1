# Says whether a scene run measured the frame rate long enough, so a person can
# close the game once the numbers are in instead of waiting out the scene.
#
#   scripts\metrics\enough.ps1                     # the newest scene run
#   scripts\metrics\enough.ps1 -Run <scene run folder>
#   scripts\metrics\enough.ps1 -Watch              # while a run goes: says when it has enough
#
# Readings are the frame lines (one every 5 s) with at least 500 draws, from
# the step named "blocks" on (the scene's measured place), or from the "world"
# step when there is none. The first one there is left out: it is often low
# while the place settles (docs/metrics.md, "How long to measure").
#
# Enough means: at least 3 readings and a 95 % interval of the mean within
# +-10 % of it (-Within), so a change of 20 % between two runs stands out of
# the noise. The readings swing about +-0.8 fps around 10 within a run (the
# sunlit cell block, 2026-11-28), so 20 s gives about +-10 %; +-5 % takes about
# a minute. Two runs with the same settings differ by up to 10 % anyway, so a
# smaller change needs A/B/A/B rather than one longer run.

param(
    [string]$Run = '',
    [string]$Runs = 'F:\Dev\victory-data\scenarios',
    [double]$Within = 10,
    [switch]$Watch,
    [switch]$Json
)

$ErrorActionPreference = 'Stop'

if (-not $Run) {
    $Run = (Get-ChildItem -LiteralPath $Runs -Directory | Where-Object { Test-Path (Join-Path $_.FullName 'live.json') } |
        Sort-Object CreationTime -Descending | Select-Object -First 1).FullName
    if (-not $Run) { Write-Host "no scene run under $Runs"; exit 3 }
}
$live = Get-Content -LiteralPath (Join-Path $Run 'live.json') -Raw | ConvertFrom-Json
$colour = [regex]::new("\x1b\[[0-9;]*[A-Za-z]")
$frameRe = [regex]::new('^(?<t>\S+)Z .*? (?<fps>[\d.]+) fps, (?<ms>[\d.]+) ms/frame.*?\), (?<draws>\d+) draws/frame')
# Student's t for a 95 % interval, by readings - 1.
$tTable = @{ 1 = 12.71; 2 = 4.30; 3 = 3.18; 4 = 2.78; 5 = 2.57; 6 = 2.45; 7 = 2.36; 8 = 2.31; 9 = 2.26; 10 = 2.23 }

function Measure-Run {
    $from = $null; $place = $null
    $steps = @()
    $stepsFile = Join-Path $Run 'steps.jsonl'
    if (Test-Path -LiteralPath $stepsFile) {
        $steps = @(Get-Content -LiteralPath $stepsFile | Where-Object { $_ } | ForEach-Object { $_ | ConvertFrom-Json })
    }
    # A scene with a "blocks" step is measured from there only: before it is
    # reached, there is nothing to count yet (not the world's readings).
    $places = @('blocks', 'world')
    $sceneFile = Join-Path $Run 'scene.json'
    if (Test-Path -LiteralPath $sceneFile) {
        $named = @((Get-Content -LiteralPath $sceneFile -Raw | ConvertFrom-Json).steps | ForEach-Object { $_.name })
        if ($named -contains 'blocks') { $places = @('blocks') }
    }
    foreach ($want in $places) {
        $s = $steps | Where-Object { $_.name -eq $want } | Select-Object -First 1
        if ($s) { $from = ([datetimeoffset]$s.at).UtcDateTime; $place = $want; break }
    }
    $readings = @()
    if ($from -and (Test-Path -LiteralPath $live.log)) {
        $fs = [IO.File]::Open($live.log, 'Open', 'Read', 'ReadWrite')
        try { $text = (New-Object IO.StreamReader($fs)).ReadToEnd() } finally { $fs.Dispose() }
        foreach ($line in ($text -split "`r?`n")) {
            if ($line -notmatch ' fps, ') { continue }
            $m = $frameRe.Match($colour.Replace($line, ''))
            if (-not $m.Success -or [int]$m.Groups['draws'].Value -lt 500) { continue }
            $t = [datetime]::Parse($m.Groups['t'].Value, [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::AdjustToUniversal)
            $made = [regex]::Match($line, '\((\d+) being made\)')
            if ($t -ge $from) { $readings += [pscustomobject]@{ fps = [double]$m.Groups['fps'].Value; ms = [double]$m.Groups['ms'].Value; made = $(if ($made.Success) { [int]$made.Groups[1].Value } else { 0 }) } }
        }
    }
    $used = @($readings | Select-Object -Skip 1)
    $r = [ordered]@{ run = $Run; place = $place; readings = $readings.Count; used = $used.Count; enough = $false }
    if ($used.Count -ge 2) {
        $fps = @($used | ForEach-Object fps)
        $mean = ($fps | Measure-Object -Average).Average
        $sd = [Math]::Sqrt((($fps | ForEach-Object { ($_ - $mean) * ($_ - $mean) }) | Measure-Object -Sum).Sum / ($fps.Count - 1))
        $t = if ($tTable.ContainsKey($fps.Count - 1)) { $tTable[$fps.Count - 1] } else { 2.1 }
        $half = 100 * $t * $sd / [Math]::Sqrt($fps.Count) / $mean
        $r.fps = [Math]::Round($mean, 2)
        # Pipelines still being made while it measured: a cold run (a new build or
        # driver not warmed), slower than a warm one and not comparable with it.
        $r.being_made = [int](($used | ForEach-Object made) | Measure-Object -Average).Average
        $r.ms = [Math]::Round((($used | ForEach-Object ms) | Measure-Object -Average).Average, 1)
        $r.low = [Math]::Round(($fps | Measure-Object -Minimum).Minimum, 1)
        $r.high = [Math]::Round(($fps | Measure-Object -Maximum).Maximum, 1)
        $r.within_pct = [Math]::Round($half, 1)
        $r.enough = ($used.Count -ge 3 -and $half -le $Within)
        # Readings a +-5 % mean would take at this spread (t taken as 2.2) [estimate].
        $r.for_5pct = [int][Math]::Ceiling([Math]::Pow(2.2 * $sd / (0.05 * $mean), 2))
    }
    [pscustomobject]$r
}

function Say($r) {
    if (-not $r.place) { return 'not at the measured place (blocks, or world) yet: no readings' }
    if ($r.used -lt 2) { return "$($r.readings) reading(s) since '$($r.place)' (the first is left out): not enough yet, about $(5 * (3 - $r.used)) s more" }
    $cold = if ($r.being_made -ge 100) { "COLD, $($r.being_made) pipelines still being made (warm the build first; not comparable with warm runs): " } else { '' }
    $head = "$cold$($r.fps) fps ($($r.ms) ms a frame) from $($r.used) readings since '$($r.place)', $($r.low) to $($r.high), mean within +-$($r.within_pct) %"
    $finer = "for +-5 % (a 10 % change) about $([Math]::Max(3, $r.for_5pct)) readings, $(5 * [Math]::Max(3, $r.for_5pct) + 5) s in the place [EST]"
    if ($r.enough) { "$head`: enough for a 20 % change; $finer" }
    else { "$head`: not enough yet (3 readings and +-$Within % wanted); $finer" }
}

if ($Watch) {
    while ($true) {
        $r = Measure-Run
        if ($r.enough) { Say $r; exit 0 }
        if (Test-Path (Join-Path $Run 'result.json')) { Say $r; exit 2 }
        Start-Sleep -Seconds 5
    }
}
$r = Measure-Run
if ($Json) { $r | ConvertTo-Json -Compress } else { Say $r }
if ($r.enough) { exit 0 } else { exit 2 }
