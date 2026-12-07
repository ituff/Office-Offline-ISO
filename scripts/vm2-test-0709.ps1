# VM2 tests: task 0.7 (drive launch behavior) and 0.9/0.10 (LTSC 2021
# components). Expects the 2021 ISO produced by run-pipeline (out2021).
param(
    [string]$Iso = "D:\VMachines\OfficeIso-Test\out2021\Office_LTSC_2021_x64_2langs_16.0.14334.21048.iso"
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

Write-Host "== attach 2021 disc =="
Get-VMDvdDrive -VMName $vmName | Where-Object { $_.Path -like "*out2021*" } | Remove-VMDvdDrive -ErrorAction SilentlyContinue
Add-VMDvdDrive -VMName $vmName -Path $Iso
Start-Sleep 6

Write-Host "== task 0.7: drive launch behavior =="
Invoke-Guest {
    $drive = (Get-CimInstance Win32_CDROMDrive | Where-Object {
        Test-Path (Join-Path $_.Drive "OfficeInstaller64.exe")
    } | Select-Object -First 1).Drive
    "DISC=$drive"
    # Approximations of a user double-click: ShellExecute on the drive root
    # and explorer.exe with the drive path. AutoPlay/Explorer decide whether
    # autorun.inf's open= command runs; record what actually happens.
    $before = (Get-Process OfficeInstaller* -ErrorAction SilentlyContinue | Measure-Object).Count
    try {
        Start-Process -FilePath "$drive\"
        "shellexecute: invoked"
    } catch {
        "shellexecute: failed - $($_.Exception.Message)"
    }
    try {
        Start-Process -FilePath "explorer.exe" -ArgumentList "$drive\"
        "explorer: invoked"
    } catch {
        "explorer: failed - $($_.Exception.Message)"
    }
    Start-Sleep 8
    $after = Get-Process OfficeInstaller* -ErrorAction SilentlyContinue
    "processes before=$before after=$($after.Count)"
    $after | ForEach-Object { "  $($_.Name) pid=$($_.Id) window=$($_.MainWindowTitle)" }
    # Kill anything the launch left waiting on UAC (non-elevated session).
    taskkill /F /IM OfficeInstaller64.exe 2>$null | Out-Null
    taskkill /IM OfficeInstaller.exe 2>$null | Out-Null
    $policy = Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers" -ErrorAction SilentlyContinue
    "autoplay_disabled=" + $policy.DisableAutoplay
} | ForEach-Object { Write-Host $_ }

Write-Host "== task 0.9: install LTSC 2021 payload (autoinstall) =="
Invoke-Guest {
    $drive = (Get-CimInstance Win32_CDROMDrive | Where-Object {
        Test-Path (Join-Path $_.Drive "OfficeInstaller64.exe")
    } | Select-Object -First 1).Drive
    $out = "C:\Users\tester\autoinstall2021.txt"
    Remove-Item $out -ErrorAction SilentlyContinue
    $wrapper = "C:\Users\tester\run-autoinstall2021.cmd"
    Set-Content $wrapper -Encoding ascii -Value @(
        "@echo off",
        "`"$drive\OfficeInstaller64.exe`" --autoinstall > `"$out`" 2>&1",
        "echo EXIT=%ERRORLEVEL% >> `"$out`""
    )
    schtasks /Delete /F /TN OfficeIsoAuto2021 2>$null | Out-Null
    schtasks /Create /F /SC ONLOGON /TN OfficeIsoAuto2021 /TR $wrapper /RL HIGHEST | Out-Null
    schtasks /Run /TN OfficeIsoAuto2021 | Out-Null
    "autoinstall started from $drive"
} | ForEach-Object { Write-Host $_ }

Write-Host "== waiting for setup (10-25 min) =="
$deadline = (Get-Date).AddMinutes(45)
while ((Get-Date) -lt $deadline) {
    Start-Sleep 20
    try {
        $text = Invoke-Guest {
            Get-Content "C:\Users\tester\autoinstall2021.txt" -ErrorAction SilentlyContinue | Out-String
        }
    } catch {
        Write-Host "  (guest busy, retrying)"
        continue
    }
    if ($text -match "EXIT=") { break }
    Write-Host "  ... installing"
}

Write-Host "== outputs =="
Invoke-Guest { Get-Content "C:\Users\tester\autoinstall2021.txt" -ErrorAction SilentlyContinue } |
    ForEach-Object { Write-Host $_ }

Write-Host "== 2021 component check (0.9/0.10) =="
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

& (Join-Path $PSScriptRoot "vm-thumbnail.ps1") -Width 640 -Height 480 -OutPng "C:\Users\hsiao\AppData\Local\Temp\vm2-2021.png"
