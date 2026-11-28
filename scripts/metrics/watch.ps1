# Watches the log folder and ingests every run that lands in it, whoever started
# it. Start it once in the background; then play the title however you like, and
# the numbers arrive in the store without anyone pasting anything.
#
#   scripts\metrics\watch.ps1                      # until stopped
#   scripts\metrics\watch.ps1 -Notify -Minutes 480 # and mail an agent each run
#
# State: F:\Dev\victory-data\metrics\ingested.txt (one log name per line), so a
# restart does not count a run twice.

param(
    [string]$LogDir = 'F:\Dev\victory-data\logs',
    [string]$Store = 'F:\Dev\victory-data\metrics\runs.jsonl',
    [string]$Label = 'manual',
    [string]$Scene = '',
    [int]$Minutes = 0,
    [int]$PollSeconds = 30,
    [switch]$Notify,
    [string]$NotifyTo = 'victory-fable-worker',
    [double]$Regression = 5
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path $LogDir)) { New-Item -ItemType Directory -Force -Path $LogDir | Out-Null }
$stateDir = Split-Path -Parent $Store
if (-not (Test-Path $stateDir)) { New-Item -ItemType Directory -Force -Path $stateDir | Out-Null }
$seenFile = Join-Path $stateDir 'ingested.txt'
$seen = @{}
if (Test-Path $seenFile) {
    Get-Content -LiteralPath $seenFile | Where-Object { $_ } | ForEach-Object { $seen[$_] = $true }
}

$deadline = if ($Minutes -gt 0) { (Get-Date).AddMinutes($Minutes) } else { $null }
"watching $LogDir every $PollSeconds s (store $Store)"

while ($true) {
    foreach ($file in Get-ChildItem -LiteralPath $LogDir -Filter *.log -File) {
        if ($seen.ContainsKey($file.Name)) { continue }
        # A run still writing: the size moves between two looks.
        $before = $file.Length
        Start-Sleep -Milliseconds 500
        $file.Refresh()
        if ($file.Length -ne $before) { continue }
        if ($file.Length -eq 0) { continue }

        # Only a run has frame lines. A shader scan, a translate or a warm also
        # logs the adapter line, and ingesting one of those puts an empty record in
        # the store and mails a "not comparable" verdict for nothing.
        $head = Get-Content -LiteralPath $file.FullName -TotalCount 4000 -ErrorAction SilentlyContinue
        if (-not ($head | Where-Object { $_ -match 'fps, .*ms/frame' } | Select-Object -First 1)) {
            "skipping $($file.Name): no frame line, so not a run"
            Add-Content -LiteralPath $seenFile -Value $file.Name -Encoding UTF8
            $seen[$file.Name] = $true
            continue
        }

        "ingesting $($file.Name) ($($file.Length) bytes)"
        $summary = & (Join-Path $PSScriptRoot 'ingest.ps1') -Log $file.FullName `
            -Label $Label -Scene $Scene -Store $Store -Note 'watched' | Out-String
        $summary
        Add-Content -LiteralPath $seenFile -Value $file.Name -Encoding UTF8
        $seen[$file.Name] = $true

        if ($Notify) {
            & (Join-Path $PSScriptRoot 'notify.ps1') -To $NotifyTo -Summary $summary -Regression $Regression
        }
    }
    if ($deadline -and (Get-Date) -ge $deadline) { 'watch window over'; break }
    Start-Sleep -Seconds $PollSeconds
}
