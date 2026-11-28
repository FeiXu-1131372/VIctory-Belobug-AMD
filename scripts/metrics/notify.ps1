# Sends a run's numbers to an agent over agent-relay, so a change can be judged
# without a person in the loop.
#
#   scripts\metrics\notify.ps1 -To victory-fable-worker -Summary '<json from ingest>'
#   scripts\metrics\notify.ps1 -To victory-fable-worker -Check      # regression gate only
#
# Mail, not a turn: the receiving agent reads it with `inbox` when it looks, or a
# `watch` wakes it. Nothing here is a command to that agent; it is a measurement.

param(
    [string]$To = 'victory-fable-worker',
    [string]$Summary = '',
    [switch]$Check,
    [double]$Regression = 5,
    [string]$Store = 'F:\Dev\victory-data\metrics\runs.jsonl',
    [string]$Relay = ''
)

$ErrorActionPreference = 'Stop'

if (-not $Relay) {
    $candidates = @(
        "$env:USERPROFILE\.config\opencode\skills\agent-relay\scripts\relay.py",
        "$env:USERPROFILE\.claude\skills\agent-relay\scripts\relay.py"
    )
    $Relay = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $Relay -or -not (Test-Path $Relay)) { Write-Host 'no relay.py found; the numbers stay local'; exit 0 }

$verdict = 'unknown'
$gate = ''
if ($Check -or $Summary) {
    # (Every stream: the gate's verdict lines are written to the host, which `2>&1` leaves out,
    # so a regression was mailed as "not comparable".)
    $gate = & (Join-Path $PSScriptRoot 'report.ps1') -Regression $Regression -Store $Store *>&1 | Out-String
    # (Case matters: every comparison prints "regression gate:", only a failed one "REGRESSION:".)
    $verdict = if ($gate -cmatch 'HEAP:') { 'a title slot past the host heap' } elseif ($gate -cmatch 'REGRESSION:') { 'worse' } elseif ($gate -match 'within tolerance') { 'no change worth naming' } else { 'not comparable' }
}

$body = @()
$body += "[VIctory metrics] ${To}: a run finished."
if ($Summary) {
    $s = $null
    try { $s = $Summary | ConvertFrom-Json } catch { }
    if ($s) {
        $body += "adapter $($s.adapter), driver $($s.driver), commit $($s.commit)"
        $body += "frames $($s.frames), p50 $($s.p50_ms) ms, p95 $($s.p95_ms) ms  (every frame line, the start screens' 33 ms among them)"
        if ($s.world_frames) {
            $body += "gameplay, draws over $($s.world_draws_over): $($s.world_frames) frames, p50 $($s.world_p50_ms) ms, p95 $($s.world_p95_ms) ms  <- the figure to judge the run by"
        } else {
            $body += 'gameplay: no frame drew more than a screen menu does; this run never reached the world'
        }
        $body += "preparing $($s.preparing_ms) ms, card $($s.card_ms) ms, fault lines $($s.faults)"
        $body += "heap $($s.heap_views) views, highest title slot past the host's: $(if ($null -eq $s.highest_title_slot) { 'none' } else { $s.highest_title_slot })"
        $body += "store $($s.store)  (read it with scripts\metrics\report.ps1 -Latest)"
    } else {
        $body += ($Summary -split "`n" | Select-Object -First 12)
    }
}
if ($gate) { $body += "gate: $verdict"; $body += (($gate -split "`n" | Where-Object { $_ -cmatch 'gate:|REGRESSION:|HEAP:|tolerance' }) -join ' ') }
$body += 'Reply not needed. Act on the store, not on this message.'

$text = ($body -join "`n")
$out = & python -I $Relay tell $To $text 2>&1 | Out-String
"relay: $($out.Trim())"

$logDir = Split-Path -Parent $Store
Add-Content -LiteralPath (Join-Path $logDir 'notify.log') `
    -Value ("{0}  to={1}  verdict={2}" -f (Get-Date).ToString('o'), $To, $verdict)
