$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$env:CARGO_HOME = "E:\cargo-home"
$env:CARGO_TARGET_DIR = Join-Path $root "target"
$env:PATH = "C:\Users\saumy\scoop\apps\mingw-winlibs-ucrt\current\bin;" + $env:PATH

Get-Process azure-coach -ErrorAction SilentlyContinue | Stop-Process -Force

cargo build --release
if ($LASTEXITCODE -ne 0) {
    throw "cargo build --release failed"
}

$exe = Join-Path $root "target\release\azure-coach.exe"
$content = Join-Path $root "target\release\content\course.toml"
if (-not (Test-Path $exe)) {
    throw "Missing $exe"
}
if (-not (Test-Path $content)) {
    throw "Release build did not copy lesson content next to the exe"
}

$isccCandidates = @(
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
)
$iscc = $isccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
    throw "Inno Setup compiler ISCC.exe was not found. Install Inno Setup 6, then rerun this script."
}

$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force -Path $dist | Out-Null

& $iscc (Join-Path $PSScriptRoot "azure-coach.iss")
if ($LASTEXITCODE -ne 0) {
    throw "Inno Setup compile failed"
}

$setup = Join-Path $dist "AzureCoach-Setup-0.4.0.exe"
if (-not (Test-Path $setup)) {
    throw "Installer was not created: $setup"
}

Write-Host "Installer ready: $setup"
