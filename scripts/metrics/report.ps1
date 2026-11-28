# Reads the metrics store and answers the only question that matters:
# did the last change make a frame shorter, and by how much.
#
#   scripts\metrics\report.ps1 -Latest
#   scripts\metrics\report.ps1 -Trend -Label baseline
#   scripts\metrics\report.ps1 -Compare <id-a> <id-b>
#   scripts\metrics\report.ps1 -Regression 5          # exit 2 if the newest is worse
#
# -Regression also gates on the descriptor heap, before the frame time and
# whether or not the run has frame lines (a run that stalled has none): exit 2
# when the newest run's highest title slot is past -HeapLimit. 737854 is the
# last title slot a host capped at 1,000,000 views keeps (999,999 less 2^18
# dynamic slots, crates/victory-gpu/src/descriptor/host.rs); a title slot past
# it reads a dynamic slot, not the title's view (docs/findings-nvidia.md, site 1).
#
# Exit codes: 0 fine, 2 regression or an unusable store, 3 no record found.

param(
    [switch]$Latest,
    [switch]$Trend,
    [string[]]$Compare = @(),
    [double]$Regression = 0,
    [string]$Label = '',
    [string]$Store = 'F:\Dev\victory-data\metrics\runs.jsonl',
    [int]$Top = 20,
    [long]$HeapLimit = 737854
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Store)) { Write-Host "no store at $Store (ingest a log first)"; exit 3 }

$runs = @(Get-Content -LiteralPath $Store | Where-Object { $_.Trim() } | ForEach-Object { $_ | ConvertFrom-Json })
if ($Label) { $runs = @($runs | Where-Object { $_.label -eq $Label }) }
if ($runs.Count -eq 0) { Write-Host 'no record matches'; exit 3 }

function Show-Row($r) {
    [pscustomobject]@{
        id        = $r.id
        label     = $r.label
        scene     = $r.scene
        commit    = if ($r.dirty) { "$($r.commit)*" } else { $r.commit }
        frames    = $r.frames.frames
        p50_ms    = $r.frames.p50
        p95_ms    = $r.frames.p95
        # Gameplay only (frames of more than 500 draws); empty in a record written
        # before they were kept, or in a run that never reached the world.
        world_n   = $r.world.frames
        world_p50 = $r.world.p50
        prep_ms   = $r.breakdown.preparing_ms_p50
        card_ms   = $r.breakdown.card_ms_p50
        faults    = $r.fault_lines
        heap_top  = $r.heap.highest_title_slot
        adapter   = $r.adapter.name
    }
}

# The heap's figures of a record, or nothing for one written before they were kept.
function Show-Heap($r) {
    if ($null -eq $r.heap) { return 'heap: not in this record (ingested before the heap fields)' }
    $show = { param($v) if ($null -eq $v) { 'none' } else { $v } }
    'heap: {0} views, capped at {1}, title slots {2}, kept {3}, highest title slot past them {4} ({5} line(s))' -f `
        (& $show $r.heap.views), (& $show $r.heap.capped_at), (& $show $r.heap.title_slots), `
        (& $show $r.heap.kept_title_slots), (& $show $r.heap.highest_title_slot), $r.heap.past_lines
}

# The figure a run is judged by: the p50 of its gameplay frames where it has some
# (`world`, frames of more than 500 draws), else of every frame line. The start
# screens hold the title's 33 ms in any build, so a run that ends outside the world
# is half menu, and two runs' all-frame p50s compare how long each sat in menus.
function Gate-P50($r) {
    if ($null -ne $r.world -and $r.world.frames -gt 0 -and $null -ne $r.world.p50) { return [double]$r.world.p50 }
    return $r.frames.p50
}

if ($Compare.Count -eq 2) {
    $a = $runs | Where-Object { $_.id -eq $Compare[0] } | Select-Object -First 1
    $b = $runs | Where-Object { $_.id -eq $Compare[1] } | Select-Object -First 1
    if (-not $a -or -not $b) { Write-Host "one of $($Compare -join ', ') is not in the store"; exit 3 }
    # (-Property *: a table shows ten columns by itself, and a row has eleven.)
    @(Show-Row $a; Show-Row $b) | Format-Table -Property * -AutoSize | Out-String -Width 200
    $dp50 = [math]::Round($b.frames.p50 - $a.frames.p50, 2)
    $pct = if ($a.frames.p50) { [math]::Round(100 * $dp50 / $a.frames.p50, 1) } else { $null }
    "p50: {0} ms -> {1} ms  ({2:+0.0;-0.0} ms, {3}%)" -f $a.frames.p50, $b.frames.p50, $dp50, $pct
    "p95: {0} ms -> {1} ms" -f $a.frames.p95, $b.frames.p95
    if ($a.world.frames -and $b.world.frames) {
        $wpct = if ($a.world.p50) { [math]::Round(100 * ($b.world.p50 - $a.world.p50) / $a.world.p50, 1) } else { $null }
        "gameplay p50 (over 500 draws): {0} ms ({1} frames) -> {2} ms ({3} frames)  ({4:+0.0;-0.0;0.0}%), p95 {5} -> {6}   <- this is the comparison" -f `
            $a.world.p50, $a.world.frames, $b.world.p50, $b.world.frames, $wpct, $a.world.p95, $b.world.p95
    } else {
        Write-Host 'WARNING: one of the two never reached the world (no frame over 500 draws): the figures above compare menus' -ForegroundColor Yellow
    }
    "preparing: {0} ms -> {1} ms   card: {2} ms -> {3} ms" -f `
        $a.breakdown.preparing_ms_p50, $b.breakdown.preparing_ms_p50, `
        $a.breakdown.card_ms_p50, $b.breakdown.card_ms_p50
    $ap = if ($a.adapter.vendor) { $a.adapter.vendor } else { '?' }
    $bp = if ($b.adapter.vendor) { $b.adapter.vendor } else { '?' }
    if ($ap -ne $bp) { Write-Host "WARNING: different vendors ($ap vs $bp), the comparison means nothing" }
    if ($a.commit -ne $b.commit) { Write-Host "note: different commits ($($a.commit) vs $($b.commit))" }
    exit 0
}

if ($Trend -or -not $Latest) {
    $recent = @($runs | Select-Object -Last $Top)
    $recent | ForEach-Object { Show-Row $_ } | Format-Table -Property * -AutoSize | Out-String -Width 200
}

$last = $runs | Select-Object -Last 1
if ($Latest) {
    Show-Row $last | Format-List | Out-String -Width 200
    Show-Heap $last
    if ($last.faults.Count) {
        'fault classes:'
        $last.faults | ForEach-Object { '  {0,4}  {1}' -f $_.count, $_.class }
    }
    if ($last.lines.sanitized) {
        "($($last.lines.sanitized) line(s) were dropped as carrying content; the store holds none)"
    }
    if ($null -ne $last.standin) {
        $s = $last.standin
        $any = @($s.from_texture, $s.from_buffer, $s.out_of, $s.resolves) |
            Where-Object { $null -ne $_ -and $_ -gt 0 }
        if ($any.Count) {
            'stand-in copies skipped (a target the title copies into, not draws, stays empty):'
            '  into a stand-in from a texture {0}, from a buffer {1}, out of a stand-in {2}, resolves {3}' -f `
                $s.from_texture, $s.from_buffer, $s.out_of, $s.resolves
        }
    }
}

if ($Regression -gt 0) {
    # The heap first: it needs no earlier run and no frame line.
    # (Not `$top`: that is the -Top parameter, an int, and would turn nothing into 0.)
    $slot = if ($null -ne $last.heap) { $last.heap.highest_title_slot } else { $null }
    if ($null -ne $slot -and [long]$slot -gt $HeapLimit) {
        "heap gate: highest title slot $slot, limit $HeapLimit ($($last.id))"
        Write-Host "HEAP: a title slot past $HeapLimit is not the title's view on a capped host (a dynamic slot, or null from the heap's end on)" -ForegroundColor Red
        exit 2
    }
    # A title heap larger than the host's whole view heap is site 1 live, whatever a
    # draw reached: the host cannot mirror a slot it has no room for. Needs no draw,
    # so a run that dies before its first frame still answers it.
    $slots = if ($null -ne $last.heap) { $last.heap.title_slots } else { $null }
    $cap = if ($null -ne $last.heap) { $last.heap.capped_at } else { $null }
    if ($null -ne $slots -and $null -ne $cap -and [long]$slots -gt [long]$cap) {
        "heap gate: the title's heap is $slots views and the host's is $cap ($($last.id))"
        Write-Host "HEAP: the title's view heap is larger than the host's, so every title slot past the host's $cap reads a dynamic slot or the null slot: site 1 is live" -ForegroundColor Red
        exit 2
    }
    if ($null -ne $last.heap) { "heap gate: highest title slot past the host's: $(if ($null -eq $slot) { 'none' } else { $slot }), title heap $(if ($null -eq $slots) { '?' } else { $slots }) against a host of $(if ($null -eq $cap) { '?' } else { $cap }), limit $HeapLimit -> fine" }
    if ($null -eq $last.frames.p50) {
        Write-Host 'the newest run has no frame lines: nothing to gate on (was the log matched?)'
        exit 3
    }
    # The best earlier run of the same label and scene is the bar, by gameplay frames
    # where both have them (Gate-P50).
    $same = @($runs | Where-Object {
            $_.label -eq $last.label -and $_.scene -eq $last.scene -and $null -ne (Gate-P50 $_)
        })
    if ($same.Count -lt 2) { Write-Host 'one run only: nothing to compare, no gate'; exit 0 }
    $prev = $same[0..($same.Count - 2)] |
        Sort-Object -Property { Gate-P50 $_ } | Select-Object -First 1
    $base = Gate-P50 $prev
    $now = Gate-P50 $last
    $change = [math]::Round(100 * ($now - $base) / $base, 1)
    "regression gate: best earlier p50 $base ms ($($prev.id)), newest $now ms -> $change%"
    if ($last.world.frames -eq 0) { Write-Host 'NOTE: the newest run never reached the world (no frame over 500 draws); it was judged on its menu frames' -ForegroundColor Yellow }
    if ($change -gt $Regression) {
        Write-Host "REGRESSION: $change% worse than $Regression% allowed" -ForegroundColor Red
        exit 2
    }
    'within tolerance'
    exit 0
}
