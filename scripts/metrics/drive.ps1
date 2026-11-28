# Drives a scene run while it goes: an agent takes a picture, looks at it,
# presses keys, and looks again, as a player would (slowly: a look and a
# decision take seconds, enough for menus, walking and aiming a camera).
#
#   scripts\metrics\drive.ps1 shot [name]          # a picture now; prints its path when it is written
#   scripts\metrics\drive.ps1 keys "0-2.5:W,3-3.4:L"   # replaces the keys; times count from now
#   scripts\metrics\drive.ps1 keys ""              # lets go of everything
#   scripts\metrics\drive.ps1 status               # alive or not, seconds since start, the last frame line
#   scripts\metrics\drive.ps1 wait "<regex>" [s]   # waits for a log line from now on (60 s)
#   scripts\metrics\drive.ps1 stop                 # ends the run (run.ps1 stops it and stores the numbers)
#
# The run is a scene with "drive": true (scenario.ps1), which keeps it open
# after its steps. -Run names its folder; by default the newest one that is
# still going. Keys: Enter is A, Backspace B, X, Y, Esc the menu button, the
# arrows the d-pad, W/A/S/D the left stick, I/J/K/L the right stick (camera),
# Z/C the triggers, Q/E the shoulders (docs/README-fxceless.md, the stand-in pad).

param(
    [Parameter(Mandatory, Position = 0)][ValidateSet('shot', 'keys', 'status', 'wait', 'stop')][string]$Command,
    [Parameter(Position = 1)][string]$Arg = '',
    [Parameter(Position = 2)][double]$Seconds = 60,
    [string]$Run = '',
    [string]$Runs = 'F:\Dev\victory-data\scenarios'
)

$ErrorActionPreference = 'Stop'

if (-not $Run) {
    $going = Get-ChildItem -LiteralPath $Runs -Directory | Sort-Object CreationTime -Descending |
        Where-Object { (Test-Path (Join-Path $_.FullName 'live.json')) -and -not (Test-Path (Join-Path $_.FullName 'result.json')) } |
        Select-Object -First 1
    if (-not $going) { Write-Host "no scene run is going under $Runs"; exit 3 }
    $Run = $going.FullName
}
if (-not (Test-Path (Join-Path $Run 'live.json'))) { Write-Host "$Run has no live.json (not started by a scenario.ps1 that writes it)"; exit 3 }
$live = Get-Content -LiteralPath (Join-Path $Run 'live.json') -Raw | ConvertFrom-Json
$ended = Test-Path (Join-Path $Run 'result.json')
$colour = [regex]::new("\x1b\[[0-9;]*[A-Za-z]")

# The log's lines from byte $from on (the log is open for writing).
function Read-From([long]$from) {
    $fs = [IO.File]::Open($live.log, 'Open', 'Read', 'ReadWrite')
    try {
        if ($fs.Length -le $from) { return @() }
        [void]$fs.Seek($from, 'Begin')
        $text = (New-Object IO.StreamReader($fs)).ReadToEnd()
        return $text -split "`r?`n" | Where-Object { $_ } | ForEach-Object { $colour.Replace($_, '') }
    } finally { $fs.Dispose() }
}
function Log-Length { (Get-Item -LiteralPath $live.log).Length }

switch ($Command) {
    'keys' {
        if ($ended) { Write-Host 'the run has ended'; exit 2 }
        # Replaced whole, never written in place (the layer must not see half).
        $tmp = "$($live.keys).tmp"
        Set-Content -LiteralPath $tmp -Value $Arg -Encoding ASCII
        if (Test-Path -LiteralPath $live.keys) { [IO.File]::Replace($tmp, $live.keys, [NullString]::Value) }
        else { [IO.File]::Move($tmp, $live.keys) }
        "keys: $(if ($Arg) { $Arg } else { 'none held' })"
    }
    'shot' {
        if ($ended) { Write-Host 'the run has ended'; exit 2 }
        $from = Log-Length
        New-Item -ItemType File -Force -Path (Join-Path $live.shots 'shot') | Out-Null
        # The present that takes it logs its frame; the file follows once the
        # card's copy is back.
        $until = (Get-Date).AddSeconds(20)
        $frame = $null
        while (-not $frame -and (Get-Date) -lt $until) {
            Start-Sleep -Milliseconds 250
            foreach ($line in (Read-From $from)) {
                $m = [regex]::Match($line, 'a picture asked for: frame-(?<n>\d+)\.png')
                if ($m.Success) { $frame = $m.Groups['n'].Value; break }
            }
        }
        if (-not $frame) { Write-Host 'no picture within 20 s (is the run still drawing?)'; exit 2 }
        $png = Join-Path $live.shots "frame-$frame.png"
        $size = -1
        while ((Get-Date) -lt $until) {
            if (Test-Path -LiteralPath $png) {
                $now = (Get-Item -LiteralPath $png).Length
                if ($now -gt 0 -and $now -eq $size) { break }
                $size = $now
            }
            Start-Sleep -Milliseconds 200
        }
        if (-not (Test-Path -LiteralPath $png)) { Write-Host "frame $frame was asked for but $png was not written"; exit 2 }
        $name = if ($Arg) { $Arg -replace '[^A-Za-z0-9._-]', '_' } else { 'drive' }
        $named = Join-Path $live.shots ('{0}-{1}-f{2}.png' -f (Get-Date).ToString('HHmmss'), $name, $frame)
        Copy-Item -LiteralPath $png -Destination $named
        $named
    }
    'status' {
        $since = [Math]::Round(((Get-Date) - [datetime]$live.began).TotalSeconds)
        $len = Log-Length
        $tail = Read-From ([Math]::Max(0, $len - 262144))
        $frame = $tail | Where-Object { $_ -match ' fps, ' } | Select-Object -Last 1
        $short = if ($frame) {
            $m = [regex]::Match($frame, '(?<fps>[\d.]+) fps, (?<ms>[\d.]+) ms/frame.*?\), (?<draws>\d+) draws/frame')
            if ($m.Success) { "$($m.Groups['fps'].Value) fps, $($m.Groups['ms'].Value) ms a frame, $($m.Groups['draws'].Value) draws a frame" } else { $frame }
        } else { 'no frame line yet' }
        "run $Run"
        "$(if ($ended) { 'ended' } else { 'going' }), $since s since start, $($live.minutes) min at most"
        "last frame line: $short"
    }
    'wait' {
        if (-not $Arg) { Write-Host 'wait needs a regular expression'; exit 3 }
        $from = Log-Length
        $until = (Get-Date).AddSeconds($Seconds)
        while ((Get-Date) -lt $until -and -not (Test-Path (Join-Path $Run 'result.json'))) {
            Start-Sleep -Milliseconds 500
            $hit = Read-From $from | Where-Object { [regex]::IsMatch($_, $Arg) } | Select-Object -First 1
            if ($hit) { $hit; exit 0 }
        }
        Write-Host "no line matching '$Arg' within $Seconds s"
        exit 2
    }
    'stop' {
        New-Item -ItemType File -Force -Path $live.stop | Out-Null
        'stop asked; run.ps1 ends the run within a few seconds and stores its numbers'
    }
}
