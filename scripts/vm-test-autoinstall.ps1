# End-to-end install smoke without UI interaction (TC-04 style):
# runs OfficeInstaller64.exe --autoinstall from the read-only disc, elevated,
# waits for the setup exit code, then verifies the installed state.
# Usage: powershell -File vm-test-autoinstall.ps1 [-Iso <path>]
param(
    [string]$Iso = "D:\VMachines\OfficeIso-Test\iso\smoke-installer.iso"
)
$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W11"
$password = Get-Content -LiteralPath "D:\VMachines\OfficeIso-Test\guest-credentials.txt" |
    Where-Object { $_ -like "Password:*" } |
    ForEach-Object { $_.Substring("Password: ".Length).Trim() }
$secure = ConvertTo-SecureString $password -AsPlainText -Force
$credential = New-Object System.Management.Automation.PSCredential("OfficeIso-W11\tester", $secure)

function Invoke-Guest([scriptblock]$script) {
    Invoke-Command -VMName $vmName -Credential $credential -ScriptBlock $script
}

Write-Host "== attach disc =="
Get-VMDvdDrive -VMName $vmName | Where-Object { $_.Path -like "*Office_*" -or $_.Path -like "*smoke*" } | Remove-VMDvdDrive -ErrorAction SilentlyContinue
Add-VMDvdDrive -VMName $vmName -Path $Iso
Start-Sleep 5

Write-Host "== run autoinstall =="
Invoke-Guest {
    $disc = Get-CimInstance Win32_CDROMDrive | Where-Object {
        Test-Path (Join-Path $_.Drive "OfficeInstaller64.exe")
    } | Select-Object -First 1
    $drive = $disc.Drive
    $out = "C:\Users\tester\autoinstall.txt"
    Remove-Item $out -ErrorAction SilentlyContinue
    $wrapper = "C:\Users\tester\run-autoinstall.cmd"
    Set-Content $wrapper -Encoding ascii -Value @(
        "@echo off",
        "`"$drive\OfficeInstaller64.exe`" --autoinstall > `"$out`" 2>&1",
        "echo EXIT=%ERRORLEVEL% >> `"$out`""
    )
    schtasks /Delete /F /TN OfficeIsoAutoInstall 2>$null | Out-Null
    schtasks /Create /F /SC ONLOGON /TN OfficeIsoAutoInstall /TR $wrapper /RL HIGHEST | Out-Null
    schtasks /Run /TN OfficeIsoAutoInstall | Out-Null
    "autoinstall started from $drive"
} | ForEach-Object { Write-Host $_ }

Write-Host "== waiting for setup to finish =="
$deadline = (Get-Date).AddMinutes(40)
$done = $false
while ((Get-Date) -lt $deadline) {
    Start-Sleep 20
    $text = Invoke-Guest {
        Get-Content "C:\Users\tester\autoinstall.txt" -ErrorAction SilentlyContinue | Out-String
    }
    if ($text -match "EXIT=") { $done = $true; break }
    Write-Host "  ... installing"
}
if (-not $done) { Write-Host "TIMED OUT waiting for setup" }

Write-Host "== autoinstall output =="
Invoke-Guest { Get-Content "C:\Users\tester\autoinstall.txt" -ErrorAction SilentlyContinue } |
    ForEach-Object { Write-Host $_ }

Write-Host "== installed state =="
Invoke-Guest {
    $ctr = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Office\ClickToRun\Configuration" -ErrorAction SilentlyContinue
    "ProductReleaseIds=" + $ctr.ProductReleaseIds
    "Platform=" + $ctr.Platform
    "VersionToReport=" + $ctr.VersionToReport
    "Word=" + (Test-Path "C:\Program Files\Microsoft Office\root\Office16\WINWORD.EXE")
    "Access=" + (Test-Path "C:\Program Files\Microsoft Office\root\Office16\MSACCESS.EXE")
    "SfB_lync=" + (Test-Path "C:\Program Files\Microsoft Office\root\Office16\lync.exe")
    "ospp=" + (Test-Path "C:\Program Files\Microsoft Office\Office16\ospp.vbs")
} | ForEach-Object { Write-Host $_ }

& (Join-Path $PSScriptRoot "vm-thumbnail.ps1") -Width 640 -Height 480 -OutPng "C:\Users\hsiao\AppData\Local\Temp\vm-installed.png"
