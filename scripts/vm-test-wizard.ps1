# Phase-2 smoke test on the VM (development plan 2.9):
#   1. restore the `clean` baseline (no Office installed)
#   2. attach the smoke disc
#   3. run OfficeInstaller64.exe --selftest from the read-only disc
#   4. launch the wizard elevated in the desktop session and screenshot it
$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W11"
$password = Get-Content -LiteralPath "D:\VMachines\OfficeIso-Test\guest-credentials.txt" |
    Where-Object { $_ -like "Password:*" } |
    ForEach-Object { $_.Substring("Password: ".Length).Trim() }
$secure = ConvertTo-SecureString $password -AsPlainText -Force
$credential = New-Object System.Management.Automation.PSCredential("OfficeIso-W11\tester", $secure)

Write-Host "== restore baseline =="
Restore-VMSnapshot -VMName $vmName -Name "clean" -Confirm:$false
$deadline = (Get-Date).AddMinutes(8)
while ((Get-Date) -lt $deadline) {
    Start-Sleep 10
    $vm = Get-VM -Name $vmName
    if ($vm.State -eq "Running" -and $vm.Heartbeat -eq "OkApplicationsNormal") { break }
}
Write-Host "guest ready"

function Invoke-Guest([scriptblock]$script) {
    Invoke-Command -VMName $vmName -Credential $credential -ScriptBlock $script
}

Write-Host "== attach smoke disc =="
Get-VMDvdDrive -VMName $vmName | Where-Object { $_.Path -like "*smoke-installer*" } | Remove-VMDvdDrive -ErrorAction SilentlyContinue
Add-VMDvdDrive -VMName $vmName -Path "D:\VMachines\OfficeIso-Test\iso\smoke-installer.iso"
Start-Sleep 6

Write-Host "== selftest from disc =="
$result = Invoke-Guest {
    $disc = Get-CimInstance Win32_CDROMDrive | Where-Object {
        Test-Path (Join-Path $_.Drive "OfficeInstaller64.exe")
    } | Select-Object -First 1
    if (-not $disc) { throw "smoke disc not found" }
    $drive = $disc.Drive
    "DISC=$drive"
    # The exe manifest requires elevation; a PS Direct session is not
    # elevated, so run through a highest-privilege scheduled task. A small
    # .cmd wrapper avoids schtasks quoting pitfalls and captures output.
    $wrapper = "C:\Users\tester\run-selftest.cmd"
    $out = "C:\Users\tester\selftest.txt"
    Remove-Item $out -ErrorAction SilentlyContinue
    Set-Content -LiteralPath $wrapper -Encoding ascii -Value @(
        "@echo off",
        "`"$drive\OfficeInstaller64.exe`" --selftest > `"$out`" 2>&1",
        "echo EXIT=%ERRORLEVEL% >> `"$out`""
    )
    schtasks /Delete /F /TN OfficeIsoSelfTest 2>$null | Out-Null
    schtasks /Create /F /SC ONLOGON /TN OfficeIsoSelfTest /TR $wrapper /RL HIGHEST | Out-Null
    schtasks /Run /TN OfficeIsoSelfTest | Out-Null
    $deadline = (Get-Date).AddMinutes(3)
    while ((Get-Date) -lt $deadline) {
        Start-Sleep 2
        if ((Test-Path $out) -and (Select-String -Path $out -Pattern "EXIT=" -Quiet)) { break }
    }
    "SELFTEST_OUTPUT:"
    Get-Content -LiteralPath $out -ErrorAction SilentlyContinue
    "DISC_ROOT:"; (Get-ChildItem $drive | Select-Object -ExpandProperty Name) -join ", "
}
$result | ForEach-Object { Write-Host $_ }

Write-Host "== launch wizard (elevated, desktop) =="
$launch = Invoke-Guest {
    $disc = Get-CimInstance Win32_CDROMDrive | Where-Object {
        Test-Path (Join-Path $_.Drive "OfficeInstaller64.exe")
    } | Select-Object -First 1
    $drive = $disc.Drive
    $wrapper = "C:\Users\tester\run-wizard.cmd"
    Set-Content -LiteralPath $wrapper -Encoding ascii -Value @(
        "@echo off",
        "`"$drive\OfficeInstaller64.exe`""
    )
    schtasks /Delete /F /TN OfficeIsoWizard 2>$null | Out-Null
    schtasks /Create /F /SC ONLOGON /TN OfficeIsoWizard /TR $wrapper /RL HIGHEST | Out-Null
    schtasks /Run /TN OfficeIsoWizard | Out-Null
    "wizard task started from $drive"
}
$launch | ForEach-Object { Write-Host $_ }
Start-Sleep 10

Write-Host "== screenshot =="
& "D:\AI\CC\Office Offline ISO\scripts\vm-unlock.ps1" | Out-Null
Start-Sleep 2
& "D:\AI\CC\Office Offline ISO\scripts\vm-thumbnail.ps1" -Width 640 -Height 480 -OutPng "C:\Users\hsiao\AppData\Local\Temp\vm-wizard.png"

Write-Host "== guest processes =="
Invoke-Guest {
    Get-Process | Where-Object { $_.ProcessName -like "OfficeInstaller*" } |
        Select-Object ProcessName, Id, MainWindowTitle | Format-Table -AutoSize | Out-String
}
