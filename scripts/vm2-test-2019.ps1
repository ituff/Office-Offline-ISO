# VM2: LTSC 2019 component confirmation (task 0.9). Runs the 2019 ISO's
# installer with --autoinstall and checks the catalog's expected components.
param(
    [string]$Iso = "D:\VMachines\OfficeIso-Test\out2019\Office_LTSC_2019_x64_2langs_16.0.10417.20236.iso"
)
$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W10LTSC21"
$password = Get-Content -LiteralPath "D:\VMachines\OfficeIso-Test\guest-credentials-w10.txt" |
    Where-Object { $_ -like "Password:*" } |
    ForEach-Object { $_.Substring("Password: ".Length).Trim() }
$secure = ConvertTo-SecureString $password -AsPlainText -Force
$credential = New-Object System.Management.Automation.PSCredential("OfficeIso-W10\tester", $secure)

function Invoke-Guest([scriptblock]$script) {
    Invoke-Command -VMName $vmName -Credential $credential -ScriptBlock $script
}

Write-Host "== attach 2019 disc =="
Get-VMDvdDrive -VMName $vmName | Where-Object { $_.Path -like "*out2019*" } | Remove-VMDvdDrive -ErrorAction SilentlyContinue
Add-VMDvdDrive -VMName $vmName -Path $Iso
Start-Sleep 6

Write-Host "== install LTSC 2019 (autoinstall) =="
Invoke-Guest {
    $drive = (Get-CimInstance Win32_CDROMDrive | Where-Object {
        Test-Path (Join-Path $_.Drive "OfficeInstaller64.exe")
    } | Select-Object -First 1).Drive
    $out = "C:\Users\tester\autoinstall2019.txt"
    Remove-Item $out -ErrorAction SilentlyContinue
    $wrapper = "C:\Users\tester\run-autoinstall2019.cmd"
    Set-Content $wrapper -Encoding ascii -Value @(
        "@echo off",
        "`"$drive\OfficeInstaller64.exe`" --autoinstall > `"$out`" 2>&1",
        "echo EXIT=%ERRORLEVEL% >> `"$out`""
    )
    schtasks /Delete /F /TN OfficeIsoAuto2019 2>$null | Out-Null
    schtasks /Create /F /SC ONLOGON /TN OfficeIsoAuto2019 /TR $wrapper /RL HIGHEST | Out-Null
    schtasks /Run /TN OfficeIsoAuto2019 | Out-Null
    "autoinstall started from $drive"
} | ForEach-Object { Write-Host $_ }

Write-Host "== waiting for setup =="
$deadline = (Get-Date).AddMinutes(45)
while ((Get-Date) -lt $deadline) {
    Start-Sleep 20
    try {
        $text = Invoke-Guest {
            Get-Content "C:\Users\tester\autoinstall2019.txt" -ErrorAction SilentlyContinue | Out-String
        }
    } catch {
        continue
    }
    if ($text -match "EXIT=") { break }
    Write-Host "  ... installing"
}

Write-Host "== outputs =="
Invoke-Guest { Get-Content "C:\Users\tester\autoinstall2019.txt" -ErrorAction SilentlyContinue } |
    ForEach-Object { Write-Host $_ }

Write-Host "== 2019 component check =="
Invoke-Guest {
    $ctr = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Office\ClickToRun\Configuration" -ErrorAction SilentlyContinue
    $root = "C:\Program Files\Microsoft Office\root\Office16"
    "ProductReleaseIds=" + $ctr.ProductReleaseIds
    "Platform=" + $ctr.Platform
    "VersionToReport=" + $ctr.VersionToReport
    "Word=" + (Test-Path "$root\WINWORD.EXE")
    "Excel=" + (Test-Path "$root\EXCEL.EXE")
    "PowerPoint=" + (Test-Path "$root\POWERPNT.EXE")
    "Outlook=" + (Test-Path "$root\OUTLOOK.EXE")
    "OneNote=" + (Test-Path "$root\ONENOTE.EXE")
    "Access=" + (Test-Path "$root\MSACCESS.EXE")
    "Publisher=" + (Test-Path "$root\MSPUB.EXE")
    "SfB_lync=" + (Test-Path "$root\lync.exe")
    "Teams=" + (Test-Path "$root\ms-teams.exe")
} | ForEach-Object { Write-Host $_ }

& (Join-Path $PSScriptRoot "vm-thumbnail.ps1") -Width 640 -Height 480 -OutPng "C:\Users\hsiao\AppData\Local\Temp\vm2-2019.png"
