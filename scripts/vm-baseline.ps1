# Cleans the test artifacts left by the channel verification, re-checkpoints
# the VM as `clean`, and exercises checkpoint restore (last task-0.0 item).
$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W11"
$password = Get-Content -LiteralPath "D:\VMachines\OfficeIso-Test\guest-credentials.txt" |
    Where-Object { $_ -like "Password:*" } |
    ForEach-Object { $_.Substring("Password: ".Length).Trim() }
$secure = ConvertTo-SecureString $password -AsPlainText -Force
$credential = New-Object System.Management.Automation.PSCredential("OfficeIso-W11\tester", $secure)

# 1. remove guest artifacts
Invoke-Command -VMName $vmName -Credential $credential -ScriptBlock {
    schtasks /Delete /F /TN OfficeIsoDemo 2>$null
    Remove-Item "C:\Users\tester\Desktop\ui-demo.exe" -Force -ErrorAction SilentlyContinue
    Stop-Process -Name ui-demo -Force -ErrorAction SilentlyContinue
    "guest cleaned"
}

# 2. detach the extra test DVD (keep the OS install ISO attached)
Get-VMDvdDrive -VMName $vmName |
    Where-Object { $_.Path -like "*w10-ltsc*" } |
    Remove-VMDvdDrive

# 3. re-checkpoint clean
Get-VMSnapshot -VMName $vmName | Where-Object Name -eq "clean" | Remove-VMSnapshot
Checkpoint-VM -VMName $vmName -SnapshotName "clean"

# 4. restore drill
Restore-VMSnapshot -Name "clean" -VMName $vmName -Confirm:$false
$deadline = (Get-Date).AddMinutes(10)
while ((Get-Date) -lt $deadline) {
    Start-Sleep 15
    $vm = Get-VM -Name $vmName
    if ($vm.State -eq "Running" -and $vm.Heartbeat -eq "OkApplicationsNormal") { break }
}
Get-VM -Name $vmName | Format-Table State, Heartbeat, CPUUsage, UpTime -AutoSize
Get-VMSnapshot -VMName $vmName | Format-Table Name -AutoSize
"restore drill complete"
