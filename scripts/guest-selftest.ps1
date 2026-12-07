# Guest-side selftest runner (deployed with UTF-8 BOM).
# Finds the disc drive holding the installer, runs --selftest elevated
# (the task itself runs with /RL HIGHEST) and captures both output streams.
$ErrorActionPreference = "Stop"
$out = "C:\Users\tester\selftest2.txt"
$err = "C:\Users\tester\selftest2.err.txt"
Remove-Item $out, $err -ErrorAction SilentlyContinue
$disc = Get-CimInstance Win32_CDROMDrive |
    Where-Object { Test-Path (Join-Path $_.Drive "OfficeInstaller64.exe") } |
    Select-Object -First 1
if (-not $disc) {
    "NO_DISC" | Set-Content $out
    exit 9
}
$exe = Join-Path $disc.Drive "OfficeInstaller64.exe"
$process = Start-Process -FilePath $exe -ArgumentList "--selftest" `
    -Wait -PassThru -NoNewWindow `
    -RedirectStandardOutput $out -RedirectStandardError $err
"EXIT=$($process.ExitCode)" | Add-Content $out
if (Test-Path $err) {
    Get-Content $err | Add-Content $out
}
