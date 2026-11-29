# Starts the title with the settings this fork is played with (README.md, "How to run it").
#   scripts\play.ps1 -Exe <path of your own copy's executable>
# -Safe         without the newer, faster ways (the first thing to try when something is wrong)
# -RayTracing   the title's own ray-traced indirect light: lit interiors, about a third slower
# -Console      series-x (the default, 13.5 GB of title memory) or series-s (7.6 GB, 1080p,
#               about 5 ms faster and the profile the README's table is measured on)
# -Fsr4K        PC FidelityFX at 3840x2160 (quality, balanced or performance): FSR 4.1.2 where AMD's SDK offers it for the card, FSR 3.1 otherwise
# -Dlss         NVIDIA RTX: DLSS does the title's upscaling (dlaa, quality, balanced, performance, ultraperformance);
#               NVIDIA's Streamline DLLs in VICTORY_STREAMLINE_DIR
# -FrameGen     NVIDIA RTX 40/50: DLSS Frame Generation, frames shown per frame rendered (2; 3 to 6 on an RTX 50), with DLSS
# -Build        target\diag (the default, the build all measurements are of) or target\release
#               Light DRED is requested by default for diag and requires --features diagnostics.
# -More         other settings: -More @{VICTORY_PANEL='1'}
# Run it from a normal window, not as administrator: the driver then keeps its shader cache elsewhere.
param(
    [Parameter(Mandatory)][string]$Exe,
    [switch]$Safe,
    [switch]$RayTracing,
    [ValidateSet('series-x', 'series-s')][string]$Console = 'series-x',
    [ValidateSet('quality', 'balanced', 'performance')][string]$Fsr4K,
    [ValidateSet('dlaa', 'quality', 'balanced', 'performance', 'ultraperformance')][string]$Dlss,
    [ValidateRange(2, 6)][int]$FrameGen,
    [ValidateSet('diag', 'release')][string]$Build = 'diag',
    [hashtable]$More = @{}
)
$settings = @{
    VICTORY_TEXTURE_NO_WAIT = '1'; VICTORY_RELAY = '2'; VICTORY_WIDE_BACK = '1'; VICTORY_CARD_REHASH_RUNS = '1'
    VICTORY_JOIN_COPIES = '1'; VICTORY_INDIRECT_WINDOW = '1'; VICTORY_RELAY_COPY = '1'; VICTORY_CARD_STEPS = '2'
    VICTORY_INDIRECT_BATCH = '2'; VICTORY_MAP_THREADS = '1'; VICTORY_TITLE_PRIORITIES = '0'; VICTORY_CARD_AWAKE = '1'
    VICTORY_SHOW_AFTER = '1'; VICTORY_AMBIENT = '0.8'
}
if ($Build -eq 'diag') { $settings.VICTORY_D3D12_DRED = 'light' }
if ($Safe) {
    $settings.VICTORY_UNDER_WIDE = '0'; $settings.VICTORY_LAND_ECHO = '0'
} else {
    $settings.VICTORY_THIN = '1'; $settings.VICTORY_JOIN_PARTS = '8'; $settings.VICTORY_UPLOAD_AHEAD = '1'
}
if ($RayTracing) { $settings.VICTORY_BVH_BUILDER = '1' }
if ($Fsr4K) { $settings.VICTORY_FSR_4K = $Fsr4K.ToLowerInvariant() }
if (($Dlss -or $FrameGen) -and $Fsr4K) { Write-Host "-Dlss and -FrameGen do not go with -Fsr4K."; exit 1 }
if ($Dlss -or $FrameGen) {
    $settings.VICTORY_DLSS = '1'
    $settings.VICTORY_DLSS_MODE = if ($Dlss) { $Dlss } else { 'quality' }
    if (-not $env:VICTORY_STREAMLINE_DIR -and -not $More.ContainsKey('VICTORY_STREAMLINE_DIR')) {
        Write-Host "Set VICTORY_STREAMLINE_DIR to the folder of NVIDIA's Streamline DLLs (README.md, DLSS and frame generation)."
    }
}
if ($FrameGen) {
    $settings.VICTORY_FRAMEGEN = '1'; $settings.VICTORY_FRAMEGEN_X = [string]$FrameGen
    # (No smaller texture room here: 80 % starved the title's textures, from 7 s after the first
    # upscale, into the dark rooms of 176-177 and fg-fsr-too; the default ran bright in fg-fsr-too-90.)
    if ($Safe) { Write-Host "-Safe leaves out the line of submissions (VICTORY_THIN), which frame generation needs: it stays off." }
}
foreach ($k in $More.Keys) { $settings[$k] = $More[$k] }

$victory = Join-Path $PSScriptRoot "..\target\$Build\victory.exe"
if (-not (Test-Path $victory)) { Write-Host "No $victory. Build it first (README.md)."; exit 1 }
if (-not (Test-Path $Exe)) { Write-Host "No $Exe."; exit 1 }
# (Other settings left over in this window go; where your files are stays.)
$paths = 'VICTORY_CONFIG', 'VICTORY_GAME_DIR', 'VICTORY_CACHE_DIR', 'VICTORY_DATA_DIR', 'VICTORY_FIDELITYFX_DIR', 'VICTORY_STREAMLINE_DIR'
$inherited = @(Get-ChildItem Env:VICTORY_* | Where-Object { $_.Name -notin $paths })
foreach ($entry in $inherited) { Remove-Item "Env:$($entry.Name)" }
foreach ($k in $settings.Keys) { Set-Item "Env:$k" $settings[$k] }
$discarded = $inherited | Where-Object {
    $_.Name -notin $More.Keys -and -not $_.Value.Equals([Environment]::GetEnvironmentVariable($_.Name))
} | Sort-Object Name
if ($discarded) {
    Write-Host "Discarded inherited values for $($discarded.Name -join ', '). Use -More to pass them explicitly."
}
$Exe = (Resolve-Path $Exe).Path
Push-Location (Join-Path $PSScriptRoot '..')   # victory.toml is looked for here
try { & $victory run $Exe --execute --console $Console } finally { Pop-Location }
