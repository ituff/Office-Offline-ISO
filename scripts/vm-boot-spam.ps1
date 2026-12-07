# Restarts the test VM and presses Enter through the "Press any key to boot
# from CD" prompt via the Hyper-V WMI keyboard (works without a running OS).
# Usage: powershell -ExecutionPolicy Bypass -File vm-boot-spam.ps1

$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W11"

# Guest services needed later for Copy-VMFile.
Get-VMIntegrationService -VMName $vmName | Where-Object Name -like "*Guest Service*" |
    Enable-VMIntegrationService

Write-Host "power-cycling $vmName ..."
Stop-VM -Name $vmName -TurnOff -Force
Start-Sleep 2
Start-VM -Name $vmName

$ns = "root\virtualization\v2"
$deadline = (Get-Date).AddMinutes(5)
$pressed = 0
while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 300
    $vm = Get-WmiObject -Namespace $ns -Class Msvm_ComputerSystem |
        Where-Object { $_.ElementName -eq $vmName }
    if (-not $vm) { continue }
    $keyboard = Get-WmiObject -Namespace $ns -Query "ASSOCIATORS OF {$vm} WHERE ResultClass = Msvm_Keyboard" |
        Select-Object -First 1
    if ($keyboard) {
        # Enter (VK_RETURN); harmless when the prompt is not showing.
        $null = $keyboard.TypeKey(13)
        $pressed++
    }
    $heartbeat = (Get-VM -Name $vmName).Heartbeat
    if ($heartbeat -eq "OkApplicationsNormal" -or $heartbeat -eq "Ok") {
        Write-Host "heartbeat OK after $pressed Enter presses"
        break
    }
}
Get-VM -Name $vmName | Format-Table Name, State, Heartbeat, CPUUsage -AutoSize
