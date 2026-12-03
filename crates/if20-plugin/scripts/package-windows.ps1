# Builds Windows x86_64 CLAP and VST3 bundles for IF-20, runs smoke_clap.exe,
# and optionally installs them into %LOCALAPPDATA%\Programs\Common\{CLAP,VST3}.
param(
    [switch]$NoInstall
)

$ErrorActionPreference = "Stop"

$CrateRoot = Split-Path -Parent $PSScriptRoot
$RepoRoot = Split-Path -Parent (Split-Path -Parent $CrateRoot)
$env:CARGO_NET_GIT_FETCH_WITH_CLI = "true"

Write-Host "=== 1. Building release DLL + smoke_clap.exe ==="
Push-Location $RepoRoot
try {
    cargo build --release -p if20-plugin --lib --bin smoke_clap
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
    $MetaJson = cargo metadata --format-version 1 --no-deps | Out-String
    $TargetDir = ($MetaJson | ConvertFrom-Json).target_directory
} finally {
    Pop-Location
}

$BundlesDir = Join-Path $TargetDir "bundled"
$DllPath = Join-Path $TargetDir "release\if20_plugin.dll"
$SmokeExe = Join-Path $TargetDir "release\smoke_clap.exe"
if (-not (Test-Path $DllPath)) { throw "Missing $DllPath" }
if (-not (Test-Path $SmokeExe)) { throw "Missing $SmokeExe" }

Write-Host "=== 2. Packaging IF-20.clap & IF-20.vst3 ==="
New-Item -ItemType Directory -Force -Path $BundlesDir | Out-Null

$ClapOut = Join-Path $BundlesDir "IF-20.clap"
Copy-Item -Force $DllPath $ClapOut
Write-Host "Created $ClapOut"

$Vst3Dir = Join-Path $BundlesDir "IF-20.vst3\Contents\x86_64-win"
if (Test-Path (Join-Path $BundlesDir "IF-20.vst3")) {
    Remove-Item -Recurse -Force (Join-Path $BundlesDir "IF-20.vst3")
}
New-Item -ItemType Directory -Force -Path $Vst3Dir | Out-Null
$Vst3Out = Join-Path $Vst3Dir "IF-20.vst3"
Copy-Item -Force $DllPath $Vst3Out
Write-Host "Created $(Join-Path $BundlesDir 'IF-20.vst3')"

Write-Host "=== 3. Running smoke_clap.exe ==="
& $SmokeExe $ClapOut
if ($LASTEXITCODE -ne 0) { throw "smoke_clap failed with exit code $LASTEXITCODE" }

if (-not $NoInstall) {
    Write-Host "=== 4. Installing into %LOCALAPPDATA%\Programs\Common ==="
    $CommonDir = Join-Path $env:LOCALAPPDATA "Programs\Common"
    $ClapInstall = Join-Path $CommonDir "CLAP"
    $Vst3Install = Join-Path $CommonDir "VST3"
    New-Item -ItemType Directory -Force -Path $ClapInstall, $Vst3Install | Out-Null

    Copy-Item -Force $ClapOut (Join-Path $ClapInstall "IF-20.clap")
    $Vst3Dest = Join-Path $Vst3Install "IF-20.vst3"
    if (Test-Path $Vst3Dest) { Remove-Item -Recurse -Force $Vst3Dest }
    Copy-Item -Recurse -Force (Join-Path $BundlesDir "IF-20.vst3") $Vst3Dest

    # Stage 2 editor theme packs (loaded at runtime; the default look stays embedded).
    $ThemeSrc = Join-Path $CrateRoot "vst-pack-themes"
    $ThemeDst = Join-Path $env:APPDATA "Idle Foundry\IF-20\Themes"
    if (Test-Path $ThemeSrc) {
        New-Item -ItemType Directory -Force -Path $ThemeDst | Out-Null
        Get-ChildItem -Directory $ThemeSrc | ForEach-Object {
            $Dst = Join-Path $ThemeDst $_.Name
            if (Test-Path $Dst) { Remove-Item -Recurse -Force $Dst }
            Copy-Item -Recurse -Force $_.FullName $Dst
            Write-Host "Installed theme pack $($_.Name) -> $Dst"
        }
    }
    Write-Host "Installed IF-20.clap -> $ClapInstall"
    Write-Host "Installed IF-20.vst3 -> $Vst3Dest"
}
