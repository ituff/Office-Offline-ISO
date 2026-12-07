# Builds the Phase-0 spike disc: ODT setup.exe + merged x64/x86 Office\Data
# + the three spike install configs, then wraps it into a UDF ISO.
$ErrorActionPreference = "Stop"
$root = "D:\VMachines\OfficeIso-Test"
$cache = "C:\Users\hsiao\AppData\Local\OfficeIsoBuilder\cache\PerpetualVL2024\16.0.17932.21140"
$staging = Join-Path $root "staging-01"

if (Test-Path $staging) { Remove-Item -Recurse -Force $staging }
New-Item -ItemType Directory -Force -Path (Join-Path $staging "Office\Data") | Out-Null

# ODT itself
Copy-Item "C:\Users\hsiao\AppData\Local\Temp\officeiso-spike\setup.exe" (Join-Path $staging "setup.exe")

# Merge both architecture caches into one version directory (task 0.1 layout)
$x64 = Join-Path $cache "x64\Office\Data\16.0.17932.21140"
$x86 = Join-Path $cache "x86\Office\Data\16.0.17932.21140"
if (-not (Test-Path $x64)) { throw "x64 cache missing" }
if (-not (Test-Path $x86)) { throw "x86 cache missing (download still running?)" }
$target = Join-Path $staging "Office\Data\16.0.17932.21140"
New-Item -ItemType Directory -Force -Path $target | Out-Null
# Version descriptor cabs live in Office\Data root (v64/v32), content in the
# version subdirectory (DESIGN 5 layout).
Copy-Item (Join-Path $cache "x64\Office\Data\*.cab") (Join-Path $staging "Office\Data")
Copy-Item (Join-Path $cache "x86\Office\Data\*.cab") (Join-Path $staging "Office\Data")
robocopy $x64 $target /E /NFL /NDL /NJH /NJS | Out-Null
robocopy $x86 $target /E /NFL /NDL /NJH /NJS | Out-Null
if ($LASTEXITCODE -ge 8) { throw "robocopy failed: $LASTEXITCODE" }

# Spike configs
Copy-Item (Join-Path $root "spike-configs\*.xml") $staging

# ISO
$iso = Join-Path $root "iso\spike-01.iso"
if (Test-Path $iso) { Remove-Item -Force $iso }
Push-Location "D:\AI\CC\Office Offline ISO\src"
cargo run -p officeiso-iso --release --offline --example make-iso -- $staging $iso OLTSC2024
Pop-Location
if ($LASTEXITCODE -ne 0) { throw "ISO build failed" }
Get-Item $iso | ForEach-Object { "ISO ready: {0} ({1:N0} bytes)" -f $_.FullName, $_.Length }
