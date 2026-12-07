# Full wizard-driven install smoke on the VM (TC-04 style):
#   1. rebuild binaries + disc are prerequisites (make-smoke-disc.ps1)
#   2. restore clean, attach disc, launch wizard elevated
#   3. run the UIA driver elevated (advances the wizard, invokes install)
#   4. wait for the driver's result file and verify the install state
$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W11"
$repo = Split-Path -Parent $PSScriptRoot
$password = Get-Content -LiteralPath "D:\VMachines\OfficeIso-Test\guest-credentials.txt" |
    Where-Object { $_ -like "Password:*" } |
    ForEach-Object { $_.Substring("Password: ".Length).Trim() }
$secure = ConvertTo-SecureString $password -AsPlainText -Force
$credential = New-Object System.Management.Automation.PSCredential("OfficeIso-W11\tester", $secure)

function Invoke-Guest([scriptblock]$script, [object[]]$arguments = @()) {
    Invoke-Command -VMName $vmName -Credential $credential -ScriptBlock $script -ArgumentList $arguments
}

Write-Host "== prep: restore clean + attach disc =="
Invoke-Guest { taskkill /F /IM OfficeInstaller64.exe 2>$null | Out-Null }
Restore-VMSnapshot -VMName $vmName -Name "clean" -Confirm:$false
$deadline = (Get-Date).AddMinutes(8)
while ((Get-Date) -lt $deadline) {
    Start-Sleep 10
    $vm = Get-VM -Name $vmName
    if ($vm.State -eq "Running" -and $vm.Heartbeat -eq "OkApplicationsNormal") { break }
}
Get-VMDvdDrive -VMName $vmName | Where-Object { $_.Path -like "*smoke-installer*" } | Remove-VMDvdDrive -ErrorAction SilentlyContinue
Add-VMDvdDrive -VMName $vmName -Path "D:\VMachines\OfficeIso-Test\iso\smoke-installer.iso"
Start-Sleep 5

Write-Host "== deploy driver + launch wizard =="
$driver = Get-Content -LiteralPath (Join-Path $PSScriptRoot "uia-drive.ps1") -Raw
$b64 = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($driver))
$deploy = Invoke-Guest { param($b64)
    [IO.File]::WriteAllBytes("C:\Users\tester\uia-drive.ps1", [Convert]::FromBase64String($b64))
    $disc = Get-CimInstance Win32_CDROMDrive | Where-Object {
        Test-Path (Join-Path $_.Drive "OfficeInstaller64.exe")
    } | Select-Object -First 1
    $drive = $disc.Drive
    @("wizard","driver") | ForEach-Object { schtasks /Delete /F /TN "OfficeIso_$_" 2>$null | Out-Null }
    $wizardCmd = "C:\Users\tester\run-wizard.cmd"
    Set-Content $wizardCmd -Encoding ascii -Value @("@echo off", "`"$drive\OfficeInstaller64.exe`"")
    $driverCmd = "C:\Users\tester\run-driver.cmd"
    Set-Content $driverCmd -Encoding ascii -Value @(
        "@echo off",
        "powershell -NoProfile -ExecutionPolicy Bypass -File C:\Users\tester\uia-drive.ps1"
    )
    schtasks /Create /F /SC ONLOGON /TN OfficeIso_wizard /TR $wizardCmd /RL HIGHEST | Out-Null
    schtasks /Create /F /SC ONLOGON /TN OfficeIso_driver /TR $driverCmd /RL HIGHEST | Out-Null
    schtasks /Run /TN OfficeIso_wizard | Out-Null
    Start-Sleep 5
    schtasks /Run /TN OfficeIso_driver | Out-Null
    "tasks started from $drive"
} @($b64)
$deploy | ForEach-Object { Write-Host $_ }

Write-Host "== waiting for driver result (install may take 10-20 min) =="
$resultFile = "uia-result"
$deadline = (Get-Date).AddMinutes(50)
$lastStage = ""
while ((Get-Date) -lt $deadline) {
    Start-Sleep 20
    $text = Invoke-Guest {
        param($name)
        Get-Content "C:\Users\tester\$name.txt" -ErrorAction SilentlyContinue | Out-String
    } @($resultFile)
    if ($text -match "DONE") { break }
    if ($text -match "ERROR") { break }
    # progress heartbeat
    if ($text -match "install invoked") { $lastStage = "installing" }
    elseif ($text -match "next pressed") { $lastStage = "wizard" }
    Write-Host ("  ... stage: " + $(if ($lastStage) { $lastStage } else { "starting" }))
}
Write-Host "== driver output =="
Invoke-Guest { param($name) Get-Content "C:\Users\tester\$name.txt" -ErrorAction SilentlyContinue } @($resultFile) |
    ForEach-Object { Write-Host $_ }

Write-Host "== final state check =="
Invoke-Guest {
    $ctr = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Office\ClickToRun\Configuration" -ErrorAction SilentlyContinue
    "ProductReleaseIds=" + $ctr.ProductReleaseIds
    "Platform=" + $ctr.Platform
    "VersionToReport=" + $ctr.VersionToReport
    "Word=" + (Test-Path "C:\Program Files\Microsoft Office\root\Office16\WINWORD.EXE")
    "Access=" + (Test-Path "C:\Program Files\Microsoft Office\root\Office16\MSACCESS.EXE")
    "SfB_lync=" + (Test-Path "C:\Program Files\Microsoft Office\root\Office16\lync.exe")
} | ForEach-Object { Write-Host $_ }

Write-Host "== screenshot =="
& (Join-Path $PSScriptRoot "vm-thumbnail.ps1") -Width 640 -Height 480 -OutPng "C:\Users\hsiao\AppData\Local\Temp\vm-result.png"
