# One-shot build for the Office Offline ISO tools (DEVELOPMENT.md section 2).
#
# Steps:
#   1. clippy + rustfmt checks
#   2. all unit and integration tests
#   3. installer, 64-bit -> dist\installer\OfficeInstaller64.exe
#   4. installer, 32-bit -> dist\installer\OfficeInstaller.exe
#   5. builder (release, embeds the installers) -> dist\OfficeIsoBuilder.exe
#   6. builder selfcheck (verifies the embedded payload and core modules)
#
# Usage: powershell -ExecutionPolicy Bypass -File build.ps1 [-Fast]
#   -Fast skips clippy/fmt/tests and only rebuilds the binaries.

param(
    [switch]$Fast
)

$ErrorActionPreference = "Stop"
$workspaceRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$distRoot = Join-Path (Split-Path -Parent $workspaceRoot) "dist"
$installerDir = Join-Path $distRoot "installer"
New-Item -ItemType Directory -Force -Path $installerDir | Out-Null

Push-Location $workspaceRoot
try {
    if (-not $Fast) {
        Write-Host "== cargo fmt --check ==" -ForegroundColor Cyan
        cargo fmt --all -- --check
        if ($LASTEXITCODE -ne 0) { throw "rustfmt reported differences" }

        Write-Host "== cargo clippy ==" -ForegroundColor Cyan
        cargo clippy --workspace --all-targets -- -D warnings
        if ($LASTEXITCODE -ne 0) { throw "clippy reported warnings" }

        Write-Host "== cargo test ==" -ForegroundColor Cyan
        cargo test --workspace
        if ($LASTEXITCODE -ne 0) { throw "tests failed" }
    }

    Write-Host "== installer 64-bit ==" -ForegroundColor Cyan
    cargo build --release -p officeiso-installer --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw "64-bit installer build failed" }
    # The binary is named OfficeInstaller (one source, two targets); the
    # architecture lands in the per-target output path, so the copy renames.
    Copy-Item -Force (Join-Path $workspaceRoot "target\x86_64-pc-windows-msvc\release\OfficeInstaller.exe") `
        (Join-Path $installerDir "OfficeInstaller64.exe")

    Write-Host "== installer 32-bit ==" -ForegroundColor Cyan
    cargo build --release -p officeiso-installer --target i686-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw "32-bit installer build failed" }
    Copy-Item -Force (Join-Path $workspaceRoot "target\i686-pc-windows-msvc\release\OfficeInstaller.exe") `
        (Join-Path $installerDir "OfficeInstaller.exe")

    Write-Host "== builder ==" -ForegroundColor Cyan
    $env:OFFICEISO_INSTALLER_DIR = $installerDir
    cargo build --release -p officeiso-builder --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw "builder build failed" }
    Remove-Item Env:OFFICEISO_INSTALLER_DIR
    Copy-Item -Force (Join-Path $workspaceRoot "target\x86_64-pc-windows-msvc\release\OfficeIsoBuilder.exe") `
        (Join-Path $distRoot "OfficeIsoBuilder.exe")

    Write-Host "== selfcheck ==" -ForegroundColor Cyan
    & (Join-Path $distRoot "OfficeIsoBuilder.exe") --selfcheck
    if ($LASTEXITCODE -ne 0) { throw "builder selfcheck failed" }

    Write-Host ""
    Write-Host "Build finished:" -ForegroundColor Green
    Get-ChildItem $distRoot -Recurse -File | ForEach-Object {
        Write-Host ("  {0,10:N0} B  {1}" -f $_.Length, $_.FullName.Substring($distRoot.Length + 1))
    }
} finally {
    Pop-Location
}
