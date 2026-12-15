# Builds Windows x86_64 CLAP and self-contained VST3 (clap-wrapper + Steinberg MIT VST3 SDK)
# bundles for IF-20, runs smoke_clap.exe, and optionally installs them into
# %LOCALAPPDATA%\Programs\Common\{CLAP,VST3}.
param(
    [switch]$NoInstall
)

$ErrorActionPreference = "Stop"
$Vst3SdkTag = "v3.8.1_build_84"

$CrateRoot = Split-Path -Parent $PSScriptRoot
$RepoRoot = Split-Path -Parent (Split-Path -Parent $CrateRoot)
$env:CARGO_NET_GIT_FETCH_WITH_CLI = "true"

$VersionLine = Select-String -Path (Join-Path $RepoRoot "Cargo.toml") -Pattern '^version = "(.+)"' | Select-Object -First 1
if (-not $VersionLine) { throw "No version found in Cargo.toml" }
$Version = $VersionLine.Matches[0].Groups[1].Value

Write-Host "=== 1. Building release DLL + smoke_clap.exe ==="
Push-Location $RepoRoot
try {
    python scripts/prepare-deps.py
    if ($LASTEXITCODE -ne 0) { throw "Dependency preparation failed" }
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

Write-Host "=== 2. Packaging IF-20.clap ==="
New-Item -ItemType Directory -Force -Path $BundlesDir | Out-Null

$ClapOut = Join-Path $BundlesDir "IF-20.clap"
Copy-Item -Force $DllPath $ClapOut
Write-Host "Created $ClapOut"

Write-Host "=== 3. Running smoke_clap.exe ==="
& $SmokeExe $ClapOut
if ($LASTEXITCODE -ne 0) { throw "smoke_clap failed with exit code $LASTEXITCODE" }

Write-Host "=== 4. Wrapping IF-20.vst3 via clap-wrapper + Steinberg VST3 SDK ($Vst3SdkTag, MIT) ==="
$ClapWrapperRoot = if ($env:CLAP_WRAPPER_DIR) { $env:CLAP_WRAPPER_DIR } elseif ($env:CLAP_WRAPPER_ROOT) { $env:CLAP_WRAPPER_ROOT } else { Join-Path $RepoRoot "third_party\kit\clap-wrapper" }
$ClapSdkRoot = if ($env:CLAP_SDK_DIR) { $env:CLAP_SDK_DIR } elseif ($env:CLAP_SDK_ROOT) { $env:CLAP_SDK_ROOT } else { Join-Path $RepoRoot "third_party\kit\clap" }
$Vst3SdkRoot = if ($env:VST3_SDK_DIR) { $env:VST3_SDK_DIR } elseif ($env:VST3_SDK_ROOT) { $env:VST3_SDK_ROOT } else { "" }
if (-not $Vst3SdkRoot) {
    $Vst3SdkRoot = Join-Path $TargetDir "vst3sdk-$Vst3SdkTag"
    if (-not (Test-Path (Join-Path $Vst3SdkRoot "public.sdk\source\main\pluginfactory.cpp"))) {
        if (Test-Path $Vst3SdkRoot) { Remove-Item -Recurse -Force $Vst3SdkRoot }
        git clone -q --depth 1 --branch $Vst3SdkTag https://github.com/steinbergmedia/vst3sdk.git $Vst3SdkRoot
        if ($LASTEXITCODE -ne 0) { throw "git clone vst3sdk failed" }
        git -C $Vst3SdkRoot submodule update -q --init --depth 1 base cmake pluginterfaces public.sdk
        if ($LASTEXITCODE -ne 0) { throw "git submodule update vst3sdk failed" }
    }
}

$Vst3Build = Join-Path $TargetDir "vst3"
if (Test-Path $Vst3Build) { Remove-Item -Recurse -Force $Vst3Build }
New-Item -ItemType Directory -Force -Path $Vst3Build | Out-Null

cmake -S (Join-Path $CrateRoot "scripts\vst3") -B $Vst3Build `
    "-DCMAKE_BUILD_TYPE=Release" `
    "-DIF20_VERSION=$Version" `
    "-DIF20_CLAP=$ClapOut" `
    "-DCLAP_WRAPPER_ROOT=$ClapWrapperRoot" `
    "-DCLAP_SDK_ROOT=$ClapSdkRoot" `
    "-DVST3_SDK_ROOT=$Vst3SdkRoot"
if ($LASTEXITCODE -ne 0) { throw "cmake configure failed with exit code $LASTEXITCODE" }

cmake --build $Vst3Build --config Release --parallel
if ($LASTEXITCODE -ne 0) { throw "cmake build failed with exit code $LASTEXITCODE" }

$Vst3BundleOut = Join-Path $BundlesDir "IF-20.vst3"
if (Test-Path $Vst3BundleOut) { Remove-Item -Recurse -Force $Vst3BundleOut }
$BuiltVst3 = Join-Path $Vst3Build "Release\IF-20.vst3"
if (-not (Test-Path $BuiltVst3)) { $BuiltVst3 = Join-Path $Vst3Build "IF-20.vst3" }
if (-not (Test-Path $BuiltVst3)) { throw "CMake did not emit IF-20.vst3 under $Vst3Build" }
Copy-Item -Recurse -Force $BuiltVst3 $Vst3BundleOut
Write-Host "Created $Vst3BundleOut"

if (-not $NoInstall) {
    Write-Host "=== 5. Installing into %LOCALAPPDATA%\Programs\Common ==="
    $CommonDir = Join-Path $env:LOCALAPPDATA "Programs\Common"
    $ClapInstall = Join-Path $CommonDir "CLAP"
    $Vst3Install = Join-Path $CommonDir "VST3"
    New-Item -ItemType Directory -Force -Path $ClapInstall, $Vst3Install | Out-Null

    Copy-Item -Force $ClapOut (Join-Path $ClapInstall "IF-20.clap")
    $Vst3Dest = Join-Path $Vst3Install "IF-20.vst3"
    if (Test-Path $Vst3Dest) { Remove-Item -Recurse -Force $Vst3Dest }
    Copy-Item -Recurse -Force $Vst3BundleOut $Vst3Dest
    Write-Host "Installed IF-20.clap -> $ClapInstall"
    Write-Host "Installed IF-20.vst3 -> $Vst3Dest"
}
