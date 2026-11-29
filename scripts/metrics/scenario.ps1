# Runs the title through a scene with nobody at the PC: it presses keys when
# what each step waits for has happened, saves pictures when asked, stops the
# run, and puts the numbers in the metrics store (by run.ps1).
#
#   scripts\metrics\scenario.ps1 -Scene F:\Dev\victory-data\scenes\save-stand.json
#   scripts\metrics\scenario.ps1 -Scene <...> -Notify              # wake the lead with the result
#   scripts\metrics\scenario.ps1 -Scene <...> -Check               # read the scene, run nothing
#
# A scene is a JSON file outside the repository (docs/metrics.md, "Scenes"):
#
#   { "exe": "D:\\...\\game_scarlett_master.exe", "console": "series-s", "minutes": 6,
#     "switches": { "VICTORY_X": "1" }, "capture": true,
#     "steps": [
#       { "name": "world",  "draws": 500, "timeout": 400 },
#       { "name": "menu",   "after": 5, "keys": "0:Esc", "shot": true },
#       { "name": "stand",  "after": 120, "shot": true, "stop": true } ] }
#
# A step waits for one thing (none: it goes at once), then acts:
#   "after": s      that many seconds after the step before it
#   "draws": n      a frame line (one about every 5 s) with n draws a frame or more
#   "log": "re"     a log line that matches the regular expression
#   "timeout": s    how long it may wait (300); past it the step fails and the run is stopped
#   "keys": "..."   written to the keys file (VICTORY_KEYS_FILE): VICTORY_KEYS's form,
#                   times from when the layer sees the file change; "" lets go of all keys.
#                   A step without keys leaves the file as it is.
#   "press": "Enter", "every": 3, "for": 600
#                   one key again and again, in place of "keys": the films and
#                   start screens want A (Enter) pressed until the world is up
#   "during": "..." keys in "keys"' form written when the step STARTS, pressed while it
#                   waits (walk until a log line shows; "keys" go when it is met)
#   "shot": true    a picture now (the `shot` file in the capture folder), saved as <n>-<name>.png
#   "shots_every": s   pictures while the step waits, <n>-<name>-waitNNN.png
#   "stop": true    the run ends after this step
#
# "draws" is met by two frame lines in a row at n or more: one line alone came
# from a loading screen (302 walked during loading, then stood for 8 minutes).
#
# The player is never left standing: a scene may give "play", a loop of keys
#   "play": { "keys": "0-2:L,2-3:A,3-4:D,4-6:J", "period": 10 }
# (times within one period). From the first step met with a "draws" or "log"
# wait (the world is up) the loop runs without a break: after a step's own
# "keys" end it resumes, and a step's "during" keys stand in for it while that
# step waits. A loop that comes back where it began keeps each A/B phase alike.
#
# Everything a run makes goes to F:\Dev\victory-data\scenarios\<scene>-<stamp>\:
# keys.txt, shots\, steps.jsonl (one line per step) and result.json.
# The keys file and the asked-for pictures need a diagnostics build (the default).
#
# Exit codes: 0 every step passed, 2 a step failed or the run gave no log,
# 3 the scene does not read, 4 another run or a build holds the PC (run.ps1's lock),
# 5 too little commit free (run.ps1; restart the PC, do not retry), 6 paused:
# F:\Dev\victory-data\runs-allowed is not there (the user's switch for all agents).
#
# The title gets a copy of the saves (F:\Dev\victory-data\data) in the run's
# folder, never the saves themselves.

param(
    [Parameter(Mandatory)][string]$Scene,
    [string]$Exe = '',
    [string]$Build = 'diag',
    [string[]]$Switch = @(),
    [int]$Minutes = 0,
    [string]$Label = '',
    [string]$OutDir = 'F:\Dev\victory-data\scenarios',
    [string]$LogDir = 'F:\Dev\victory-data\logs',
    [switch]$Notify,
    [string]$NotifyTo = 'victory-lead',
    # The saves a run starts from. They are copied into the run's folder and the
    # title is given the copy (VICTORY_DATA_DIR): keys pressed blindly through
    # menus could start a new game over the user's save, and then only a copy is hit.
    # The scene's "saves" when it has one: a frozen copy, so that a manual run
    # that saves does not change where every later scene starts.
    [string]$Saves = '',
    [string]$Allowed = 'F:\Dev\victory-data\runs-allowed',
    # The free commit run.ps1 asks before it starts (its own default is 40 GB).
    # Scene runs on 28 Nov peaked at 30.3 GB private and left at least 8.2 GB
    # to commit when started with about 40 GB free (comboB2, baseA2, 1c8b), so
    # 35 leaves about 3 GB at the worst peak seen. Back to 40 if a run dies of
    # commit.
    [double]$MinFreeCommitGB = 35,
    [switch]$Check
)

$ErrorActionPreference = 'Stop'

# --- the scene ---------------------------------------------------------------
if (-not (Test-Path -LiteralPath $Scene)) { Write-Host "no scene at $Scene"; exit 3 }
try { $spec = Get-Content -LiteralPath $Scene -Raw | ConvertFrom-Json }
catch { Write-Host "the scene does not read as JSON: $($_.Exception.Message)"; exit 3 }

$name = [IO.Path]::GetFileNameWithoutExtension($Scene)
# A request from the queue (scenario-queue.ps1) carries its own label, question
# and who to tell; the command line still wins.
if (-not $Label) { $Label = if ($spec.label) { [string]$spec.label } else { "scene-$name" } }
if ($Label -notmatch '^[A-Za-z0-9._-]+$') { Write-Host "the label `"$Label`" must be letters, digits, '.', '_' or '-' (it names files)"; exit 3 }
if (-not $Saves) { $Saves = if ($spec.saves) { [string]$spec.saves } else { 'F:\Dev\victory-data\data' } }
if ($spec.notify -and -not $PSBoundParameters.ContainsKey('NotifyTo')) { $NotifyTo = [string]$spec.notify }
$question = [string]$spec.question
if (-not $Exe) { $Exe = [string]$spec.exe }
if (-not $Exe -or -not (Test-Path -LiteralPath $Exe)) { Write-Host "no executable: give -Exe or the scene's `"exe`" ($Exe)"; exit 3 }
$console = if ($spec.console) { [string]$spec.console } else { 'series-x' }
if ($Minutes -le 0) { $Minutes = if ($spec.minutes) { [int]$spec.minutes } else { 5 } }
$capture = -not ($spec.PSObject.Properties.Name -contains 'capture' -and -not $spec.capture)

$steps = @($spec.steps)
$problems = @()
for ($i = 0; $i -lt $steps.Count; $i++) {
    $s = $steps[$i]
    $waits = @('after', 'draws', 'log', 'enough' | Where-Object { $s.PSObject.Properties.Name -contains $_ })
    if ($waits.Count -gt 1) { $problems += "step $($i + 1): waits for more than one thing ($($waits -join ', '))" }
    if ($s.log) { try { [void][regex]::new([string]$s.log) } catch { $problems += "step $($i + 1): the log pattern does not read" } }
    if (($s.shot -or $s.shots_every) -and -not $capture) { $problems += "step $($i + 1): asks for pictures, but the scene has `"capture`": false" }
    $known = 'name', 'after', 'draws', 'log', 'enough', 'timeout', 'keys', 'during', 'press', 'every', 'for', 'hold', 'shot', 'shots_every', 'stop'
    if ($s.hold -and -not ([double]$s.hold -gt 0 -and [double]$s.hold -lt [double]$s.every)) { $problems += "step $($i + 1): `"hold`" must be above 0 and under `"every`", so the key is let go between presses" }
    foreach ($p in $s.PSObject.Properties.Name) { if ($known -notcontains $p) { $problems += "step $($i + 1): unknown field `"$p`"" } }
    if ($s.press -and $s.PSObject.Properties.Name -contains 'keys') { $problems += "step $($i + 1): gives both `"keys`" and `"press`"" }
    if ($s.press -and -not ($s.every -gt 0 -and $s.for -gt 0)) { $problems += "step $($i + 1): `"press`" needs `"every`" and `"for`" (seconds)" }
}
# The keys each step writes: its "keys" as given ("" lets go of everything),
# or "press" repeated: "press": "Enter", "every": 3, "for": 600 is
# 0:Enter,3:Enter,...: what skips the title's films and start screens.
$stepKeys = @{}
for ($i = 0; $i -lt $steps.Count; $i++) {
    $s = $steps[$i]
    if ($s.press -and $s.every -gt 0 -and $s.for -gt 0) {
        # "hold": seconds each press is held (0.2 when not given). A film that
        # is skipped by holding A wants a long one; keep it under "every", so the
        # key is let go between presses and a menu sees each one.
        $inv = [Globalization.CultureInfo]::InvariantCulture
        $list = for ($t = 0.0; $t -lt [double]$s.for; $t += [double]$s.every) {
            if ($s.hold) { '{0}-{1}:{2}' -f $t.ToString($inv), ($t + [double]$s.hold).ToString($inv), $s.press }
            else { '{0}:{1}' -f $t.ToString($inv), $s.press }
        }
        $stepKeys[$i] = $list -join ','
    } elseif ($s.PSObject.Properties.Name -contains 'keys') {
        $stepKeys[$i] = [string]$s.keys
    }
}
# "play": the loop of keys that keeps the player busy between steps (above).
$playKeys = if ($spec.play -and $spec.play.keys) { [string]$spec.play.keys } else { '' }
$playPeriod = if ($spec.play -and $spec.play.period) { [double]$spec.play.period } else { 0 }
if ($playKeys -and $playPeriod -le 0) { $problems += '"play" needs a "period" (seconds) above 0' }
# The loop written out from $from s for the rest of the run, after $lead keys.
function Get-PlayKeys([double]$from, [string]$lead = '') {
    if (-not $playKeys) { return $lead }
    $inv = [Globalization.CultureInfo]::InvariantCulture
    $out = @()
    if ($lead) { $out += $lead }
    for ($n = 0; $from + $n * $playPeriod -lt $Minutes * 60; $n++) {
        foreach ($e in $playKeys.Split(',')) {
            $at, $key = $e.Split(':', 2)
            $a, $b = $at.Split('-', 2)
            if (-not $b) { $b = [string]([double]$a + 0.2) }
            $out += '{0}-{1}:{2}' -f ($from + $n * $playPeriod + [double]$a).ToString($inv), ($from + $n * $playPeriod + [double]$b).ToString($inv), $key.Trim()
        }
    }
    return $out -join ','
}
# When the last of a keys list lets go: the loop resumes from there.
function Get-KeysEnd([string]$list) {
    $end = 0.0
    foreach ($e in ($list -split ',')) {
        $at = ($e.Split(':', 2))[0]
        if (-not $at) { continue }
        $parts = $at.Split('-', 2)
        $t = if ($parts.Count -gt 1) { [double]$parts[1] } else { [double]$parts[0] + 0.2 }
        if ($t -gt $end) { $end = $t }
    }
    return $end
}
$playing = $false
# "drive": true keeps the run open after its steps, until its minutes are up or
# drive.ps1 stops it: an agent then looks at pictures and presses keys itself.
$drive = [bool]$spec.drive
if ($steps.Count -eq 0 -and -not $drive) { $problems += 'no steps, and not "drive": true' }
if ($problems.Count) { $problems | ForEach-Object { Write-Host $_ }; exit 3 }
if ($Check) {
    "scene $name reads: $($steps.Count) step(s), $Minutes minute(s) at most, console $console, capture $capture"
    exit 0
}

# the user's pause switch: runs with nobody at the PC go only while this file is
# there. He deletes it to stop every agent's scenes at once.
if (-not (Test-Path -LiteralPath $Allowed)) {
    Write-Host "paused: $Allowed is not there, so no scene runs (the user deletes it to pause, an agent makes it on their word)."
    exit 6
}

# --- the run's folder ----------------------------------------------------------
$stamp = (Get-Date).ToString('yyyyMMdd-HHmmss')
$dir = Join-Path $OutDir "$name-$stamp"
$shots = Join-Path $dir 'shots'
New-Item -ItemType Directory -Force -Path $shots | Out-Null
$keysFile = Join-Path $dir 'keys.txt'
$stopFile = Join-Path $dir 'stop'
$stepLog = Join-Path $dir 'steps.jsonl'
Copy-Item -LiteralPath $Scene -Destination (Join-Path $dir 'scene.json')

# The keys file is replaced whole, never written in place: the layer reads it
# when its time or length changes, and must not see half of it.
function Write-Keys([string]$text) {
    $tmp = "$keysFile.tmp"
    Set-Content -LiteralPath $tmp -Value $text -Encoding ASCII
    # (No backup: [NullString], because PowerShell passes $null to a string
    # parameter as "", which Replace refuses as a path.)
    if (Test-Path -LiteralPath $keysFile) { [IO.File]::Replace($tmp, $keysFile, [NullString]::Value) }
    else { [IO.File]::Move($tmp, $keysFile) }
}

$data = Join-Path $dir 'data'
if (Test-Path -LiteralPath $Saves) { Copy-Item -LiteralPath $Saves -Destination $data -Recurse }
else { New-Item -ItemType Directory -Force -Path $data | Out-Null }

$switches = @("VICTORY_KEYS_FILE=$keysFile", "VICTORY_DATA_DIR=$data", "VICTORY_RUN_LABEL=$name")
if ($capture) { $switches += "VICTORY_CAPTURE=$shots" }
if ($spec.switches) { foreach ($p in $spec.switches.PSObject.Properties) { $switches += "$($p.Name)=$($p.Value)" } }
$switches += $Switch

# --- start the run (run.ps1 holds the lock, ingests and stores) -------------------
$runPs1 = Join-Path $PSScriptRoot 'run.ps1'
$runOut = Join-Path $dir 'run.out.txt'
$runErr = Join-Path $dir 'run.err.txt'
# One argument per switch: Start-Process joins them, so each is quoted.
$runArgs = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$runPs1`"",
    '-Exe', "`"$Exe`"", '-Label', $Label, '-Scene', $name, '-Console', $console, '-Build', $Build,
    '-Minutes', $Minutes, '-LogDir', "`"$LogDir`"", '-StopFile', "`"$stopFile`"",
    '-MinFreeCommitGB', $MinFreeCommitGB, '-Switch')
$runArgs += ($switches | ForEach-Object { "`"$_`"" }) -join ','
# run.ps1 mails the run's numbers (ingest's record, which notify.ps1 reads);
# the steps and pictures follow in a note of this script's own, at the end.
if ($Notify) { $runArgs += @('-Notify', '-NotifyTo', $NotifyTo) }
$began = Get-Date
"scene $name -> $dir"
$run = Start-Process -FilePath 'powershell.exe' -ArgumentList $runArgs -PassThru -WindowStyle Hidden `
    -RedirectStandardOutput $runOut -RedirectStandardError $runErr
# Without its handle opened while it runs, a process started this way reports
# no exit code once it ends (10-reuse5: run.ps1's exit 5 came back empty).
$null = $run.Handle

# The log run.ps1 writes: the newest <stamp>-<label>.log made since this began.
$log = $null
while (-not $log -and -not $run.HasExited) {
    Start-Sleep -Seconds 1
    $log = Get-ChildItem -LiteralPath $LogDir -Filter "*-$Label.log" -ErrorAction SilentlyContinue |
        Where-Object { $_.CreationTime -ge $began.AddSeconds(-2) } | Sort-Object CreationTime | Select-Object -Last 1
}
if (-not $log) {
    $run.WaitForExit()
    $said = (Get-Content -LiteralPath $runOut -ErrorAction SilentlyContinue) -join "`n"
    Write-Host "run.ps1 ended without a log (exit $($run.ExitCode)):`n$said"
    # 4: another run or a build holds the PC. 5: too little commit free for the
    # title to stand up; that needs a restart, and trying again does not help.
    if ($run.ExitCode -eq 4 -or $run.ExitCode -eq 5) { exit $run.ExitCode }
    exit 2
}
$log = $log.FullName
"log $log"
# What drive.ps1 needs to find this run while it goes.
[ordered]@{ dir = $dir; log = $log; keys = $keysFile; shots = $shots; stop = $stopFile; began = $began.ToString('o'); drive = $drive; minutes = $Minutes } |
    ConvertTo-Json | Set-Content -LiteralPath (Join-Path $dir 'live.json') -Encoding UTF8

# --- follow the log, step by step ------------------------------------------------
$offset = 0L
$colour = [regex]::new("\x1b\[[0-9;]*[A-Za-z]")
$frameRe = [regex]::new('\d+(?:\.\d+)?\s+fps,\s+\d+(?:\.\d+)?\s+ms/frame.*?\),\s+(?<draws>\d+)\s+draws/frame')
$shotRe = [regex]::new('a picture asked for: frame-(?<n>\d+)\.png')

# The lines added to the log since the last look (the log is open for writing).
function Read-New {
    $lines = @()
    try {
        $fs = [IO.File]::Open($log, 'Open', 'Read', 'ReadWrite')
        try {
            if ($fs.Length -gt $script:offset) {
                [void]$fs.Seek($script:offset, 'Begin')
                $reader = New-Object IO.StreamReader($fs)
                $text = $reader.ReadToEnd()
                # Keep a line that is not finished yet for the next look.
                $cut = $text.LastIndexOf("`n")
                if ($cut -ge 0) {
                    $whole = $text.Substring(0, $cut + 1)
                    $script:offset += [Text.Encoding]::UTF8.GetByteCount($whole)
                    $lines = $whole -split "`r?`n" | Where-Object { $_ } | ForEach-Object { $colour.Replace($_, '') }
                }
            }
        } finally { $fs.Dispose() }
    } catch { }
    return $lines
}

# Pictures asked for, by name, in the order asked: the present that takes one
# logs its frame, and the next name waiting is given to it. The picture itself
# is written once the card's copy is back, so it is renamed after the run.
$asked = New-Object 'System.Collections.Generic.Queue[string]'
$shotNames = @{}
# Every line read so far: a "log" step also matches a line that came while an
# earlier step waited (a builder that starts before the world is up, say).
$seen = New-Object 'System.Collections.Generic.List[string]'
function Request-Shot([string]$as) {
    New-Item -ItemType File -Force -Path (Join-Path $shots 'shot') | Out-Null
    $asked.Enqueue($as)
}
function Read-Lines {
    $got = @(Read-New)
    foreach ($line in $got) {
        $seen.Add($line)
        $m = $shotRe.Match($line)
        if ($m.Success -and $asked.Count) { $shotNames["frame-$($m.Groups['n'].Value).png"] = $asked.Dequeue() + '.png' }
    }
    return $got
}
function Wait-Shot([string]$as, [double]$seconds) {
    $until = (Get-Date).AddSeconds($seconds)
    while (-not ($shotNames.Values -contains "$as.png") -and -not $run.HasExited -and (Get-Date) -lt $until) {
        [void](Read-Lines)
        Start-Sleep -Milliseconds 250
    }
    return ($shotNames.Keys | Where-Object { $shotNames[$_] -eq "$as.png" } | Select-Object -First 1)
}

$results = @()
$failed = $false
$stopped = $false
$last = Get-Date
for ($i = 0; $i -lt $steps.Count -and -not $run.HasExited; $i++) {
    $s = $steps[$i]
    $stepName = if ($s.name) { [string]$s.name } else { "step$($i + 1)" }
    $tag = '{0:D2}-{1}' -f ($i + 1), $stepName
    $timeout = if ($s.timeout) { [double]$s.timeout } else { 300 }
    $limit = $last.AddSeconds($timeout)
    $every = if ($s.shots_every) { [double]$s.shots_every } else { 0 }
    $nextShot = $last.AddSeconds($every)
    $waitShots = 0
    $nextEnough = Get-Date
    $met = $false
    $why = ''
    $runOfDraws = 0
    if ($s.PSObject.Properties.Name -contains 'during') { Write-Keys ([string]$s.during) }
    if ($s.log) {
        $earlier = $seen | Where-Object { [regex]::IsMatch($_, [string]$s.log) } | Select-Object -First 1
        if ($earlier) { $met = $true; $why = 'log, seen earlier: ' + $earlier.Substring(0, [Math]::Min(160, $earlier.Length)) }
    }
    while (-not $met -and -not $run.HasExited) {
        if ($s.PSObject.Properties.Name -contains 'after') {
            if ((Get-Date) -ge $last.AddSeconds([double]$s.after)) { $met = $true; $why = "after $($s.after) s" }
        }
        foreach ($line in (Read-Lines)) {
            if ($met) { continue }
            if ($s.draws) {
                $f = $frameRe.Match($line)
                if ($f.Success) {
                    $runOfDraws = if ([int]$f.Groups['draws'].Value -ge [int]$s.draws) { $runOfDraws + 1 } else { 0 }
                    if ($runOfDraws -ge 2) { $met = $true; $why = "$($f.Groups['draws'].Value) draws a frame, twice in a row" }
                }
            } elseif ($s.log -and [regex]::IsMatch($line, [string]$s.log)) {
                $met = $true; $why = 'log: ' + $line.Substring(0, [Math]::Min(160, $line.Length))
            }
        }
        # "enough": until enough.ps1 says the frame rate was measured long
        # enough, looked at every 5 s; at the timeout the step goes on anyway
        # (the run measured as long as it was let), saying how far it got.
        if ($s.enough -and -not $met -and (Get-Date) -ge $nextEnough) {
            $nextEnough = (Get-Date).AddSeconds(5)
            $v = (& (Join-Path $PSScriptRoot 'enough.ps1') -Run $dir -Json 2>$null | Out-String).Trim()
            try { $v = $v | ConvertFrom-Json } catch { $v = $null }
            if ($v -and $v.enough) { $met = $true; $why = "enough: $($v.fps) fps, $($v.ms) ms a frame, $($v.used) readings, within +-$($v.within_pct) %" }
            elseif ((Get-Date) -ge $limit) {
                $met = $true
                $why = if ($v -and $v.fps) { "not enough within $timeout s: $($v.fps) fps, $($v.used) readings, within +-$($v.within_pct) %" } else { "not enough within $timeout s: no readings" }
            }
        }
        if (-not ($s.after -or $s.draws -or $s.log -or $s.enough)) { $met = $true; $why = 'at once' }
        if (-not $met) {
            if ((Get-Date) -ge $limit -and -not $s.enough) { break }
            # Pictures while it waits, to see what the title shows meanwhile.
            if ($every -gt 0 -and (Get-Date) -ge $nextShot) {
                $waitShots++
                Request-Shot ('{0}-wait{1:D3}' -f $tag, $waitShots)
                $nextShot = (Get-Date).AddSeconds($every)
            }
            Start-Sleep -Milliseconds 500
        }
    }
    $at = Get-Date
    $shotFile = $null
    if ($met) {
        # The world is up once a "draws" or "log" wait is met: the loop starts.
        if ($playKeys -and -not $playing -and ($s.draws -or $s.log)) { $playing = $true; $startPlay = $true } else { $startPlay = $false }
        if ($stepKeys.ContainsKey($i)) {
            $own = $stepKeys[$i]
            Write-Keys $(if ($playing) { Get-PlayKeys (Get-KeysEnd $own) $own } else { $own })
        } elseif ($playing -and ($startPlay -or $s.PSObject.Properties.Name -contains 'during')) {
            Write-Keys (Get-PlayKeys 0)
        }
        if ($s.shot) {
            Request-Shot $tag
            $shotFile = Wait-Shot $tag 20
        }
    } elseif ($run.HasExited) {
        # Not a failed step: the game ended while it waited (closed by hand,
        # or it fell over; the checks after the loop tell which).
        $why = 'the game ended first'
    } else {
        $failed = $true
        # A picture of where it stood, to see why.
        if ($capture) { Request-Shot "$tag-failed"; [void](Wait-Shot "$tag-failed" 10) }
    }
    $record = [ordered]@{
        step = $i + 1; name = $stepName; passed = $met; why = $why
        waited_s = [Math]::Round(($at - $last).TotalSeconds, 1); at = $at.ToString('o')
        keys = $(if ($s.press) { "$($s.press) every $($s.every) s for $($s.for) s, held $(if ($s.hold) { $s.hold } else { 0.2 }) s" } else { [string]$s.keys }); shot = $shotFile
        pictures_waiting = $waitShots
    }
    ($record | ConvertTo-Json -Compress) | Add-Content -LiteralPath $stepLog -Encoding UTF8
    $results += [pscustomobject]$record
    $state = if ($met) { 'ok' } elseif ($run.HasExited -and -not $failed) { 'not reached' } else { "FAILED after $timeout s" }
    "  step $($i + 1) $stepName`: $state ($why)"
    $last = $at
    if (-not $met) { break }
    if ($s.stop) { $stopped = $true; break }
}
$skipped = $steps.Count - @($results | Where-Object { $_.passed }).Count
$closed = $false
if ($skipped -gt 0 -and -not $failed -and -not $stopped) {
    # The layer logs this when its window is closed; a crash or run.ps1's
    # deadline does not.
    $closedLine = Select-String -LiteralPath $log -Pattern 'window closed: suspending the title' -SimpleMatch -Quiet -ErrorAction SilentlyContinue
    if ($closedLine) {
        # A person closed the game once they had seen enough. Not a failed
        # step: enough.ps1 says whether the readings it left are enough.
        $closed = $true
        "  $skipped step(s) not reached: the game window was closed"
    } else {
        $failed = $true
        "  $skipped step(s) not reached: the game ended first (no window close in the log: a crash, or the run's minutes)"
    }
}
if ($drive -and -not $failed -and -not $stopped -and -not $run.HasExited) {
    "  driving: the run stays open for drive.ps1 until its $Minutes minute(s) are up or it is stopped"
}
elseif (-not $run.HasExited) { New-Item -ItemType File -Force -Path $stopFile | Out-Null }
$run.WaitForExit()

# --- what came of it ---------------------------------------------------------------
foreach ($k in $shotNames.Keys) {
    $from = Join-Path $shots $k
    if (Test-Path -LiteralPath $from) { Move-Item -LiteralPath $from -Destination (Join-Path $shots $shotNames[$k]) -Force }
}
$summary = (Get-Content -LiteralPath $runOut -ErrorAction SilentlyContinue) -join "`n"
$named = @(Get-ChildItem -LiteralPath $shots -Filter '??-*.png' -ErrorAction SilentlyContinue | ForEach-Object FullName)
$result = [ordered]@{
    scene = $name; label = $Label; question = $question; saves = $Saves; dir = $dir; log = $log; passed = -not $failed
    began = $began.ToString('o'); minutes = $Minutes; steps = $results; pictures = $named
    run_exit = $run.ExitCode
}
$result | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $dir 'result.json') -Encoding UTF8
$summary
if ($named.Count) { 'pictures:'; $named | ForEach-Object { "  $_" } }
$verdict = if ($failed) { 'FAILED' } elseif ($closed) { 'closed early' } else { 'passed' }
"scene $name $verdict; result in $(Join-Path $dir 'result.json')"
# Whether the frame rate was measured long enough (enough.ps1).
$enough = (& (Join-Path $PSScriptRoot 'enough.ps1') -Run $dir 2>&1 | Out-String).Trim()
"frame rate: $enough"

if ($Notify) {
    $relay = @("$env:USERPROFILE\.config\opencode\skills\agent-relay\scripts\relay.py",
        "$env:USERPROFILE\.claude\skills\agent-relay\scripts\relay.py") | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($relay) {
        $asking = if ($question) { "question: $question`n" } else { '' }
        $text = "[VIctory scene] ${NotifyTo}: scene $name (label $Label) $verdict, $($results.Count) of $($steps.Count) steps.`n" + $asking +
            (($results | ForEach-Object { "step $($_.step) $($_.name): $(if ($_.passed) { 'ok' } else { 'FAILED' }), $($_.why), waited $($_.waited_s) s" }) -join "`n") +
            "`nframe rate: $enough" +
            "`npictures: $(if ($named.Count) { $named -join ', ' } else { 'none' })`nresult: $(Join-Path $dir 'result.json')`n" +
            'The numbers come in the [VIctory metrics] note. Reply not needed.'
        $out = & python -I $relay tell $NotifyTo $text 2>&1 | Out-String
        "relay: $($out.Trim())"
    } else { 'no relay.py found; the result stays local' }
}
if ($failed) { exit 2 }
exit 0
