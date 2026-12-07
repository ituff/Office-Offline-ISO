# Development-plan task 0.0: verify every VM channel end to end.
#  1. File copy into the guest via PowerShell Direct (no guest service needed)
#  2. Launch a GUI in the user's desktop session via a scheduled task
#  3. Confirm the window renders (host-side console thumbnail)
#  4. Attach a DVD ISO and confirm the guest sees a CD-ROM
#  5. Disconnect the network adapter and confirm loss of connectivity
#  6. Create the `clean` baseline checkpoint

$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W11"
$password = Get-Content -LiteralPath "D:\VMachines\OfficeIso-Test\guest-credentials.txt" |
    Where-Object { $_ -like "Password:*" } |
    ForEach-Object { $_.Substring("Password: ".Length).Trim() }
$secure = ConvertTo-SecureString $password -AsPlainText -Force
$credential = New-Object System.Management.Automation.PSCredential("OfficeIso-W11\tester", $secure)

function Invoke-Guest([scriptblock]$script, [object[]]$arguments) {
    Invoke-Command -VMName $vmName -Credential $credential -ScriptBlock $script -ArgumentList $arguments
}

# --- 1. file copy via PS Direct ---
Write-Host "== 1. file copy =="
$demoSource = "D:\AI\CC\Office Offline ISO\src\target\release\examples\ui-demo.exe"
$bytes = [System.IO.File]::ReadAllBytes($demoSource)
$b64 = [Convert]::ToBase64String($bytes)
Write-Host ("payload: {0} bytes" -f $bytes.Length)
Invoke-Guest { param($b64)
    [System.IO.File]::WriteAllBytes("C:\Users\tester\Desktop\ui-demo.exe", [Convert]::FromBase64String($b64))
    (Get-Item "C:\Users\tester\Desktop\ui-demo.exe").Length
} @($b64)

# --- 2. GUI in desktop session ---
Write-Host "== 2. scheduled task launches GUI =="
Invoke-Guest {
    schtasks /Create /F /SC ONLOGON /TN OfficeIsoDemo `
        /TR "C:\Users\tester\Desktop\ui-demo.exe zh" | Out-Null
    schtasks /Run /TN OfficeIsoDemo | Out-Null
    "task started"
}
Start-Sleep 5

# --- 3. console thumbnail ---
Write-Host "== 3. console thumbnail =="
& "D:\AI\CC\Office Offline ISO\scripts\vm-thumbnail.ps1" -OutPng "C:\Users\hsiao\AppData\Local\Temp\vm-gui.png"

# --- 4. DVD attach ---
Write-Host "== 4. DVD attach =="
Add-VMDvdDrive -VMName $vmName -Path "D:\VMachines\OfficeIso-Test\iso\w10-ltsc-2021-zh-cn.iso"
Start-Sleep 4
Invoke-Guest {
    Get-CimInstance Win32_CDROMDrive | ForEach-Object { "$($_.Drive) [$($_.VolumeName)]" }
}

# --- 5. network off/on ---
Write-Host "== 5. network off/on =="
$adapter = Get-VMNetworkAdapter -VMName $vmName | Select-Object -First 1
Disconnect-VMNetworkAdapter -VMNetworkAdapter $adapter
$offline = Invoke-Guest {
    (Get-NetAdapter | Where-Object Status -eq "Up" | Measure-Object).Count
}
Write-Host "guest up-adapters while disconnected: $offline"
Connect-VMNetworkAdapter -VMNetworkAdapter $adapter -SwitchName "Default Switch"
Start-Sleep 4
$online = Invoke-Guest {
    (Get-NetAdapter | Where-Object Status -eq "Up" | Measure-Object).Count
}
Write-Host "guest up-adapters after reconnect: $online"

# --- 6. checkpoint ---
Write-Host "== 6. checkpoint =="
Checkpoint-VM -VMName $vmName -SnapshotName "clean"
Get-VMSnapshot -VMName $vmName | Format-Table Name, CreationTime -AutoSize

Write-Host "channel verification complete"
