# Runs the title with telemetry on, and puts the result in the metrics store.
#
#   scripts\metrics\run.ps1 -Exe <the copy's executable> -Label baseline -Scene prison
#   scripts\metrics\run.ps1 -Exe <...> -Minutes 5 -Repeat 3 -Every 60
#
# Each run writes its stderr to F:\Dev\victory-data\logs\<stamp>.log, ingests it
# (scripts\metrics\ingest.ps1) and prints the summary. -Notify also sends the
# summary to an agent over the relay, so the agent wakes with the numbers
# instead of waiting for a person to paste them.
#
# The launcher is a small script written beside the log, because play.ps1 takes
# its settings as a hashtable and a hashtable does not survive being pasted onto
# a command line.

param(
    [Parameter(Mandatory)][string]$Exe,
    [string]$Label = 'run',
    [string]$Scene = '',
    [string[]]$Switch = @(),
    [switch]$Safe,
    [switch]$RayTracing,
    [ValidateSet('series-x', 'series-s')][string]$Console = 'series-x',
    [string]$Build = 'diag',
    [int]$Minutes = 0,
    [int]$Repeat = 1,
    [int]$Every = 0,
    [string]$LogDir = 'F:\Dev\victory-data\logs',
    [string]$Store = 'F:\Dev\victory-data\metrics\runs.jsonl',
    [switch]$Notify,
    [string]$NotifyTo = 'victory-fable-worker',
    [double]$Regression = 5,
    # A file whose appearance stops the run early, as the deadline does: a
    # script that watches the run (scenario.ps1) ends it when a step fails.
    [string]$StopFile = '',
    # The least commit that must be free for a run to start (about 26 GB for the title
    # and the layer, and room for the driver's compiler); below it a run is refused
    # with exit code 5, unless -Force.
    [double]$MinFreeCommitGB = 40,
    # How long to keep checking for that commit before refusing (0: check once).
    [int]$WaitCommitMinutes = 60,
    [switch]$Force
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$play = Join-Path $root 'scripts\play.ps1'
if (-not (Test-Path $Exe)) { Write-Error "no executable at $Exe"; exit 1 }
if (-not (Test-Path $LogDir)) { New-Item -ItemType Directory -Force -Path $LogDir | Out-Null }

# A build or a test run beside a run takes commit and cores the title needs, and it
# has already cost one run: a Series X title asking 13.5 GB was refused 30 MB while
# `cargo test` held memory and its own D3D12 devices. So this refuses to start while
# one is going, and marks the time it runs so the other side can do the same.
$busy = 'F:\Dev\victory-data\busy.lock'
$building = @(Get-Process cargo, rustc -ErrorAction SilentlyContinue)
if ($building.Count -and -not $Force) {
    Write-Host ("a build or test is running ({0} process(es)); it takes the commit and cores the title needs." -f $building.Count) -ForegroundColor Yellow
    Write-Host 'Wait for it, or pass -Force if you know it is idle.'
    exit 4
}
# A claim on the next slot (busy.next, written by work that has priority) holds every
# other run back until its owner has taken the lock and removed it.
$next = 'F:\Dev\victory-data\busy.next'
$claim = if (Test-Path $next) { [string](Get-Content $next -ErrorAction SilentlyContinue | Select-Object -First 1) } else { '' }
# The claimant's own run goes: its claim names the run's label.
if ($claim -and -not $Force -and -not ($Label -and $claim.Contains($Label))) {
    Write-Host "the next slot is claimed: $(Get-Content $next -ErrorAction SilentlyContinue | Select-Object -First 1)" -ForegroundColor Yellow
    exit 4
}
if ((Test-Path $busy) -and -not $Force) {
    $who = Get-Content $busy -ErrorAction SilentlyContinue | Select-Object -First 1
    # A lock whose process is gone is a lock left by a run that ended badly (an
    # `exit` inside the try skips the finally). Take it over rather than block on it.
    $held = [regex]::Match([string]$who, 'pid (\d+)')
    $alive = $held.Success -and [bool](Get-Process -Id ([int]$held.Groups[1].Value) -ErrorAction SilentlyContinue)
    # A build's or a warm's lock is often written by a shell that has ended while the
    # work it guards goes on in another (a warm after a build), so its pid is no proof
    # that it is stale: such a lock is live for 30 minutes from its time. Only a run's
    # own lock is judged by its pid alone (00:35, 29 Nov: a run took over a live build).
    if (-not $alive -and [string]$who -notmatch '^\W*run ') {
        $since = [regex]::Match([string]$who, 'since (\S+)')
        if ($since.Success) {
            try {
                $age = [datetimeoffset]::Now - [datetimeoffset]::Parse($since.Groups[1].Value)
                $alive = $age.TotalMinutes -lt 30
            } catch {}
        }
    }
    if ($alive) {
        Write-Host "another run holds $busy ($who)" -ForegroundColor Yellow
        Write-Host 'Ask whoever holds it to stop; -Force starts anyway, beside it: two workloads on the cores, and the figures of both are not clean.' -ForegroundColor Yellow
        exit 4
    }
    Write-Host "taking over a stale lock: $who" -ForegroundColor Yellow
    $staleLock = [string]$who
}

# A run needs commit to stand up: the title and the layer held 26.1 GB of their own on
# a warm run (07:29, 28 Nov), beside what the driver's compiler holds while it makes
# pipelines. One run died on the start screens with 17 MB of the system's commit free
# (12:41, 28 Nov): the kernel of a PC eleven days up held 14 GB of pool it could only
# lose by a restart. So this refuses to start on a machine that cannot hold the run.
# (The counters are named in English; where they are not found the check is skipped.)
if (-not $Force) {
    # Memory use on this PC moves (ComfyUI loads and unloads models), so the check is
    # polled every 15 s for up to -WaitCommitMinutes before the run is refused.
    $waitUntil = (Get-Date).AddMinutes($WaitCommitMinutes)
    $said = $false
    while ($true) {
        $commit = Get-Counter '\Memory\Committed Bytes', '\Memory\Commit Limit' -ErrorAction SilentlyContinue
        $limit = ($commit.CounterSamples | Where-Object { $_.Path -match 'commit limit' }).CookedValue
        $used = ($commit.CounterSamples | Where-Object { $_.Path -match 'committed bytes' }).CookedValue
        $freeGB = if ($limit) { ($limit - $used) / 1GB } else { $null }
        if ($null -eq $freeGB -or $freeGB -ge $MinFreeCommitGB -or (Get-Date) -ge $waitUntil) { break }
        if (-not $said) {
            Write-Host ("{0:N1} GB of commit free, {1} needed: checking every 15 s for up to {2} min." -f $freeGB, $MinFreeCommitGB, $WaitCommitMinutes) -ForegroundColor Yellow
            $said = $true
        }
        Start-Sleep -Seconds 15
    }
    # Another program working the card (an image generator) slows every frame and spoils
    # the figures (335: the relay waited 18-20 ms a frame for the card). Wait, the same
    # way, for the card to be idle: two readings in a row under 15 % busy.
    $smi = Get-Command nvidia-smi -ErrorAction SilentlyContinue
    if ($smi) {
        $idle = 0; $saidGpu = $false
        while ((Get-Date) -lt $waitUntil) {
            $busyPct = [int]((& $smi.Source --query-gpu=utilization.gpu --format=csv,noheader,nounits | Select-Object -First 1) -as [int])
            if ($busyPct -lt 15) { $idle++ } else { $idle = 0 }
            if ($idle -ge 2) { break }
            if ($busyPct -ge 15 -and -not $saidGpu) {
                Write-Host "the card is $busyPct % busy with other work: waiting for it to be idle." -ForegroundColor Yellow
                $saidGpu = $true
            }
            Start-Sleep -Seconds 5
        }
    }
    if ($null -ne $freeGB -and $freeGB -lt $MinFreeCommitGB) {
        Write-Host ("only {0:N1} GB of commit is free, and a run needs about {1} GB." -f $freeGB, $MinFreeCommitGB) -ForegroundColor Yellow
        Write-Host 'It would die on the start screens, as one did with 17 MB free. Restart the PC if it has been up for days, or raise the page file, then try again. -Force starts anyway.' -ForegroundColor Yellow
        exit 5
    }
}
$lockLine = "run {0} pid {1} since {2}" -f $Label, $PID, (Get-Date).ToString('o')
if ($Force) {
    Set-Content -LiteralPath $busy -Value $lockLine -Encoding UTF8
} else {
    # Taken only if absent, in one step: a build that took the lock between the check above
    # and here keeps it (00:43, 29 Nov: a run wrote over a build's lock a second after it).
    # A stale lock found above is removed first.
    # Only the stale lock found above, and only if it is still that one: the wait for
    # commit can be long, and a live lock taken meanwhile is not ours to remove.
    if ($staleLock -and (Test-Path $busy) -and [string](Get-Content $busy -ErrorAction SilentlyContinue | Select-Object -First 1) -eq $staleLock) {
        Remove-Item -LiteralPath $busy -Force -ErrorAction SilentlyContinue
    }
    try {
        $lockFile = [System.IO.File]::Open($busy, [System.IO.FileMode]::CreateNew, [System.IO.FileAccess]::Write, [System.IO.FileShare]::Read)
        $lockBytes = [System.Text.Encoding]::UTF8.GetBytes($lockLine + "`r`n")
        $lockFile.Write($lockBytes, 0, $lockBytes.Length)
        $lockFile.Close()
    } catch [System.IO.IOException] {
        Write-Host "$busy was taken just now ($(Get-Content $busy -ErrorAction SilentlyContinue | Select-Object -First 1))" -ForegroundColor Yellow
        exit 4
    }
}
try {

# The switches every run carries, plus the caller's.
$more = [ordered]@{
    VICTORY_D3D12_ADAPTER = 'NVIDIA'
    VICTORY_LOG           = 'info'
}
foreach ($pair in $Switch) {
    # One setting per element, or several in one element separated by `,` or `;`:
    # a wrapper that joins them into one string is common, and splitting only on
    # `=` would fold every later setting into the first one's value. A separator
    # counts only before a `VICTORY_` name and its `=`, so a value with commas of
    # its own (`VICTORY_PROFILE=200,320,10,<file>`) stays whole.
    foreach ($item in ($pair -split '[,;](?=\s*VICTORY_[A-Z0-9_]+\s*=)')) {
        $kv = $item.Trim() -split '=', 2
        if ($kv.Count -eq 2 -and $kv[0]) { $more[$kv[0].Trim()] = $kv[1].Trim() }
    }
}
$pairs = @($more.Keys | ForEach-Object { "'$_' = '$($more[$_])'" })
$moreLiteral = '@{ ' + ($pairs -join '; ') + ' }'

for ($n = 1; $n -le $Repeat; $n++) {
    $stamp = (Get-Date).ToString('yyyyMMdd-HHmmss')
    $log = Join-Path $LogDir "$stamp-$Label.log"
    $launcher = Join-Path $LogDir "$stamp-$Label.launch.ps1"

    $body = @("& '$play' -Exe '$Exe' -Build '$Build' -Console '$Console'")
    if ($Safe) { $body[0] += ' -Safe' }
    if ($RayTracing) { $body[0] += ' -RayTracing' }
    $body[0] += " -More $moreLiteral"
    # Say what the run is, in the log itself: a record that stops at a round number
    # of minutes then has a line saying which switches were in force and for how long.
    $switchesText = (@($more.Keys | ForEach-Object { "$_=$($more[$_])" }) -join ' ') -replace "'", "''"
    $body += "Write-Host 'VIctory run $stamp label=$Label minutes=$Minutes switches=$switchesText'"
    $body | Set-Content -LiteralPath $launcher -Encoding UTF8

    "run $n of $Repeat -> $log"
    "  $($body[0])"
    $proc = Start-Process -FilePath 'powershell.exe' `
        -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $launcher) `
        -PassThru -RedirectStandardError $log -RedirectStandardOutput "$log.out" -WindowStyle Normal

    if ($Minutes -gt 0 -or $StopFile) {
        $deadline = if ($Minutes -gt 0) { (Get-Date).AddMinutes($Minutes) } else { [datetime]::MaxValue }
        $asked = $false
        while (-not $proc.HasExited -and (Get-Date) -lt $deadline) {
            if ($StopFile -and (Test-Path -LiteralPath $StopFile)) { $asked = $true; break }
            Start-Sleep -Seconds 2
        }
        if (-not $proc.HasExited) {
            # The whole tree: the launcher, the runtime and the title.
            & taskkill.exe /PID $proc.Id /T /F | Out-Null
            Start-Sleep -Seconds 2
            if ($asked) { "  stopped early: $StopFile appeared" } else { "  stopped after $Minutes minute(s)" }
        }
        if ($asked) { Remove-Item -LiteralPath $StopFile -Force -ErrorAction SilentlyContinue }
    } else {
        $proc.WaitForExit()
    }

    # The title's own stdout lines too, then ingest.
    if (Test-Path "$log.out") {
        Get-Content -LiteralPath "$log.out" | Add-Content -LiteralPath $log
        Remove-Item -LiteralPath "$log.out" -Force
    }

    $summary = & (Join-Path $PSScriptRoot 'ingest.ps1') -Log $log -Label $Label -Scene $Scene `
        -Switch $Switch -Store $Store -Note "run $n/$Repeat" | Out-String
    $summary

    if ($Notify) {
        & (Join-Path $PSScriptRoot 'notify.ps1') -To $NotifyTo -Summary $summary -Regression $Regression
    }

    if ($n -lt $Repeat -and $Every -gt 0) { Start-Sleep -Seconds $Every }
}
} finally {
    # Only the lock this run wrote. Started with -Force over another's live lock, the run
    # replaced that lock with its own line; if the other side has since written its own
    # again, the file is theirs to remove, not ours (a run once deleted a warm's lock).
    $held = Get-Content -LiteralPath $busy -ErrorAction SilentlyContinue | Select-Object -First 1
    if ([string]$held -eq $lockLine) {
        Remove-Item -LiteralPath $busy -Force -ErrorAction SilentlyContinue
    }
}
