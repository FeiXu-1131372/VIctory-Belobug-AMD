# Builds the package root the runtime expects, from a downloaded package folder,
# using hardlinks: same volume, no bytes copied, the source left exactly as it is.
#
#   scripts\assemble-content.ps1 -Source F:\Downloads\<package> [-Extra <folder>] [-Destination F:\Dev\Game-content]
#
# The runtime mounts the executable's own folder as the console's `G:` drive and
# reads `MicrosoftGame.config` from it (apps/victory/src/run.rs), so every file of
# the package belongs in one root. A hardlink shares the file itself: while a
# download is still writing, the link sees the same bytes, and nothing is
# duplicated on disk.
#
# No file names are written down here on purpose (docs/asset-policy.md: no
# listings of the dump's files). The layout is walked, not enumerated.

param(
    [Parameter(Mandatory)][string]$Source,
    [string[]]$Extra = @(),
    [string]$Destination = 'F:\Dev\Game-content',
    [switch]$Verify
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Source)) { Write-Error "no package at $Source"; exit 1 }
$Source = (Resolve-Path $Source).Path

$srcRoot = [IO.Path]::GetPathRoot($Source)
$dstRoot = [IO.Path]::GetPathRoot((Join-Path $Destination 'x'))
if ($srcRoot -ne $dstRoot) {
    Write-Error "hardlinks need one volume; $Source is on $srcRoot and $Destination on $dstRoot"
    exit 1
}

New-Item -ItemType Directory -Force $Destination | Out-Null
$Destination = (Resolve-Path $Destination).Path

$made = 0; $skipped = 0; $failed = 0

function Link-Tree([string]$from, [string]$to) {
    foreach ($item in Get-ChildItem -LiteralPath $from -Force) {
        $target = Join-Path $to $item.Name
        if ($item.PSIsContainer) {
            New-Item -ItemType Directory -Force $target | Out-Null
            Link-Tree $item.FullName $target
            continue
        }
        if (Test-Path -LiteralPath $target) { $script:skipped++; continue }
        try {
            New-Item -ItemType HardLink -Path $target -Target $item.FullName -ErrorAction Stop | Out-Null
            $script:made++
        } catch {
            $script:failed++
            Write-Host "  link failed: $($item.Name): $($_.Exception.Message)"
        }
    }
}

Link-Tree $Source $Destination
foreach ($folder in $Extra) {
    if (-not (Test-Path $folder)) { Write-Host "  no extra folder at $folder"; continue }
    Link-Tree (Resolve-Path $folder).Path $Destination
}

"linked $made, already present $skipped, failed $failed -> $Destination"

if ($Verify) {
    # Every archive must start with the packfile magic, or it is still being written.
    $bad = 0
    foreach ($f in Get-ChildItem -LiteralPath $Destination -File -Filter *.rpf) {
        $fs = [IO.File]::Open($f.FullName, 'Open', 'Read', 'ReadWrite')
        $h = New-Object byte[] 4
        $fs.Read($h, 0, 4) | Out-Null
        $fs.Close()
        $ok = $h[0] -eq 0x39 -and $h[1] -eq 0x46 -and $h[2] -eq 0x50 -and $h[3] -eq 0x52
        if (-not $ok) { $bad++; "  not ready: {0} (header {1})" -f $f.Name, (($h | ForEach-Object { $_.ToString('X2') }) -join '') }
    }
    if ($bad) { "archives not ready: $bad (still downloading)"; exit 2 }
    'all archives carry the packfile magic'
}
