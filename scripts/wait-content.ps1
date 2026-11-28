# Waits until the package root holds every archive and none is still being written.
#
#   scripts\wait-content.ps1 [-Folder F:\Dev\Game-content] [-StableSeconds 90] [-TimeoutMinutes 240]
#
# Ready means: every *.rpf starts with the packfile magic, and no file under the
# folder has changed size or timestamp for -StableSeconds. Exit 0 ready,
# 2 timed out. Prints one line per check so a log shows the progress.

param(
    [string]$Folder = 'F:\Dev\Game-content',
    [int]$StableSeconds = 90,
    [int]$TimeoutMinutes = 240,
    [int]$PollSeconds = 30
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Folder)) { Write-Error "no package root at $Folder"; exit 1 }

$deadline = (Get-Date).AddMinutes($TimeoutMinutes)
$lastSignature = ''
$lastChange = Get-Date

while ($true) {
    $now = Get-Date
    $files = Get-ChildItem -LiteralPath $Folder -Recurse -File
    $signature = ($files | Sort-Object FullName |
        ForEach-Object { "$($_.Name):$($_.Length):$($_.LastWriteTimeUtc.Ticks)" }) -join '|'

    $bad = @()
    foreach ($f in $files | Where-Object { $_.Extension -eq '.rpf' }) {
        $fs = [IO.File]::Open($f.FullName, 'Open', 'Read', 'ReadWrite')
        $h = New-Object byte[] 4
        $fs.Read($h, 0, 4) | Out-Null
        $fs.Close()
        if (-not ($h[0] -eq 0x39 -and $h[1] -eq 0x46 -and $h[2] -eq 0x50 -and $h[3] -eq 0x52)) {
            $bad += $f.Name
        }
    }

    if ($signature -ne $lastSignature) { $lastChange = $now; $lastSignature = $signature }
    $still = [math]::Round(($now - $lastChange).TotalSeconds)

    $state = if ($bad.Count) { "waiting on $($bad.Count) archive(s)" }
             elseif ($still -lt $StableSeconds) { "quiet for $still s of $StableSeconds" }
             else { 'ready' }
    "{0}  {1,5} files  {2}" -f $now.ToString('HH:mm:ss'), $files.Count, $state

    if (-not $bad.Count -and $still -ge $StableSeconds) { exit 0 }
    if ($now -ge $deadline) { "timed out after $TimeoutMinutes minute(s)"; exit 2 }
    Start-Sleep -Seconds $PollSeconds
}
