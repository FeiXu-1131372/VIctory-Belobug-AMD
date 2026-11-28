# Runs the scene requests that agents drop into a folder, one at a time, so a
# run does not wait for a person or for the agent that owns the PC.
#
#   scripts\metrics\scenario-queue.ps1                 # until the queue has been empty for -IdleMinutes
#   scripts\metrics\scenario-queue.ps1 -Hours 8        # keep watching that long
#
# A request is a scene file (docs/metrics.md, "Scenes") with three more fields:
#   "label":    the run's label in the store (letters, digits, . _ -)
#   "question": what the run is to answer; it comes back in the note
#   "notify":   who gets the notes (an agent-relay name)
# Write it as <name>.json.tmp and rename it to <name>.json, so the runner
# never reads half a file. Requests go in name order, so prefix them to fix
# the order (01-bvh2.json, 02-reuse3.json, ...).
#
#   F:\Dev\victory-data\scenes\queue\*.json        waiting
#   F:\Dev\victory-data\scenes\queue\running\      the one being run
#   F:\Dev\victory-data\scenes\queue\done\         run, with <name>.result.txt beside it
#
# What a scenario.ps1 exit code does here:
#   0, 2   done (passed, or a step failed: the requester reads which)
#   3      done, refused: the request does not read (the requester is told)
#   4      back in the queue: another run or a build holds the PC; tried again in a minute
#   5      too little commit free: tried again every 15 s; after 2 min the runner stops,
#          the PC needs a restart (the lead is told)
#   6      back in the queue: paused (no runs-allowed file); looked at again every minute

param(
    [string]$Queue = 'F:\Dev\victory-data\scenes\queue',
    [double]$Hours = 12,
    [int]$IdleMinutes = 60,
    [string]$Lead = 'victory-lead'
)

$ErrorActionPreference = 'Stop'
$running = Join-Path $Queue 'running'
$done = Join-Path $Queue 'done'
New-Item -ItemType Directory -Force -Path $Queue, $running, $done | Out-Null
$scenario = Join-Path $PSScriptRoot 'scenario.ps1'
$relay = @("$env:USERPROFILE\.config\opencode\skills\agent-relay\scripts\relay.py",
    "$env:USERPROFILE\.claude\skills\agent-relay\scripts\relay.py") | Where-Object { Test-Path $_ } | Select-Object -First 1

function Tell([string]$to, [string]$text) {
    if ($relay -and $to) { & python -I $relay tell $to $text 2>&1 | Out-Null }
    "  told ${to}: $($text.Split("`n")[0])"
}

# A request left in running\ by a runner that was stopped goes back first.
Get-ChildItem -LiteralPath $running -Filter '*.json' | ForEach-Object { Move-Item -LiteralPath $_.FullName -Destination $Queue -Force }

$lowCommit = @{}   # request name -> times refused for commit
$until = (Get-Date).AddHours($Hours)
$idleSince = Get-Date
"queue runner on $Queue, until $($until.ToString('HH:mm')) or $IdleMinutes min with nothing to do"
while ((Get-Date) -lt $until) {
    $next = Get-ChildItem -LiteralPath $Queue -Filter '*.json' -File | Sort-Object Name | Select-Object -First 1
    if (-not $next) {
        if (((Get-Date) - $idleSince).TotalMinutes -ge $IdleMinutes) { "nothing queued for $IdleMinutes min; stopping"; break }
        Start-Sleep -Seconds 20
        continue
    }
    $idleSince = Get-Date
    $notify = $null
    try { $notify = [string](Get-Content -LiteralPath $next.FullName -Raw | ConvertFrom-Json).notify } catch { }
    if (-not $notify) { $notify = $Lead }

    $here = Join-Path $running $next.Name
    Move-Item -LiteralPath $next.FullName -Destination $here -Force
    "$((Get-Date).ToString('HH:mm:ss')) running $($next.Name) for $notify"
    try {
        $out = & $scenario -Scene $here -Notify -NotifyTo $notify *>&1 | Out-String -Width 300
        $code = $LASTEXITCODE
    } catch {
        # The scene's script failed outright; a run it started is stopped by
        # run.ps1's deadline. Reported as a code the switch below does not know.
        $out = "scenario.ps1 failed: $($_.Exception.Message)"
        $code = 99
    }
    $out

    switch ($code) {
        { $_ -in 0, 2 } {
            Move-Item -LiteralPath $here -Destination (Join-Path $done $next.Name) -Force
            Set-Content -LiteralPath (Join-Path $done ($next.BaseName + '.result.txt')) -Value "exit $code`n$out" -Encoding UTF8
        }
        3 {
            Move-Item -LiteralPath $here -Destination (Join-Path $done $next.Name) -Force
            Set-Content -LiteralPath (Join-Path $done ($next.BaseName + '.result.txt')) -Value "exit 3 (refused)`n$out" -Encoding UTF8
            Tell $notify "[VIctory queue] ${notify}: request $($next.Name) was refused, it does not read:`n$($out.Trim())"
        }
        { $_ -in 4, 6 } {
            Move-Item -LiteralPath $here -Destination $Queue -Force
            $why = if ($code -eq 4) { 'the PC is taken' } else { 'paused' }
            "  $why; back in the queue, again in a minute"
            Start-Sleep -Seconds 60
        }
        5 {
            Move-Item -LiteralPath $here -Destination $Queue -Force
            # Windows takes some seconds to get the commit of the run before
            # back (10-reuse5 started 2 s after one ended: 34.9 GB free, 46 GB
            # five minutes later). Try again every 15 s for 2 min first.
            $lowCommit[$next.Name] = 1 + [int]$lowCommit[$next.Name]
            if ($lowCommit[$next.Name] -le 8) {
                "  too little commit free; again in 15 s (try $($lowCommit[$next.Name]) of 8)"
                Start-Sleep -Seconds 15
            } else {
                Tell $Lead "[VIctory queue] ${Lead}: the queue runner stopped: too little commit free for a run for 2 min (run.ps1 exit 5). The PC needs a restart. $($next.Name) waits in the queue."
                exit 5
            }
        }
        default {
            Move-Item -LiteralPath $here -Destination (Join-Path $done $next.Name) -Force
            Set-Content -LiteralPath (Join-Path $done ($next.BaseName + '.result.txt')) -Value "exit $code (unexpected)`n$out" -Encoding UTF8
            Tell $notify "[VIctory queue] ${notify}: request $($next.Name) ended with exit $code, which the runner does not know. Output in $done."
        }
    }
}
"queue runner stopped at $((Get-Date).ToString('HH:mm:ss'))"
