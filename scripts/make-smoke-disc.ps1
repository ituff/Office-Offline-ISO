# Builds the Phase-2 smoke disc: ODT + x64 Office data + manifest +
# both installer builds + autorun + license, then wraps it into ISO.
# Usage: powershell -ExecutionPolicy Bypass -File make-smoke-disc.ps1
$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
$src = Join-Path $repo "src"
$dist = Join-Path $repo "dist"
$root = "D:\VMachines\OfficeIso-Test"
$staging = Join-Path $root "staging-smoke"
$cache = "C:\Users\hsiao\AppData\Local\OfficeIsoBuilder\cache\PerpetualVL2024\16.0.17932.21140\x64"
$build = "16.0.17932.21140"

if (Test-Path $staging) { Remove-Item -Recurse -Force $staging }
New-Item -ItemType Directory -Force -Path (Join-Path $staging "Office\Data") | Out-Null

Copy-Item "C:\Users\hsiao\AppData\Local\Temp\officeiso-spike\setup.exe" (Join-Path $staging "setup.exe")
Copy-Item (Join-Path $cache "Office\Data\*.cab") (Join-Path $staging "Office\Data")
robocopy (Join-Path $cache "Office\Data\$build") (Join-Path $staging "Office\Data\$build") /E /NFL /NDL /NJH /NJS | Out-Null
if ($LASTEXITCODE -ge 8) { throw "robocopy failed: $LASTEXITCODE" }

Copy-Item (Join-Path $dist "installer\OfficeInstaller.exe") $staging
Copy-Item (Join-Path $dist "installer\OfficeInstaller64.exe") $staging
Copy-Item (Join-Path $repo "LICENSE") (Join-Path $staging "LICENSE.txt")
Copy-Item (Join-Path $src "assets\Office.ico") $staging
@"
[autorun]
open=OfficeInstaller.exe
icon=Office.ico
label=OLTSC2024
"@ | Out-File -FilePath (Join-Path $staging "autorun.inf") -Encoding ascii

# Manifest through the builder example (dogfooding the generator).
Push-Location $src
cargo run -p officeiso-builder --release --offline --example gen-manifest -- $staging 2024 $build x64 zh-cn,en-us
if ($LASTEXITCODE -ne 0) { throw "manifest generation failed" }

$iso = Join-Path $root "iso\smoke-installer.iso"
if (Test-Path $iso) { Remove-Item -Force $iso }
cargo run -p officeiso-iso --release --offline --example make-iso -- $staging $iso OLTSC2024
if ($LASTEXITCODE -ne 0) { throw "ISO build failed" }
Pop-Location
Get-Item $iso | ForEach-Object { "smoke disc ready: {0} ({1:N0} bytes)" -f $_.FullName, $_.Length }
