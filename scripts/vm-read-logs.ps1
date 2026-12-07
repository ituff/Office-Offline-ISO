# Powers the test VM off, mounts its VHDX read-only and prints the tail of
# the Windows setup logs that explain an unattend failure.
$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W11"
$vhdx = "D:\VMachines\OfficeIso-Test\$vmName.vhdx"

Stop-VM -Name $vmName -TurnOff -Force
Start-Sleep 3
Mount-VHD -Path $vhdx -ReadOnly
$disk = Get-VHD -Path $vhdx | Get-Disk
$partition = Get-Partition -DiskNumber $disk.Number | Where-Object DriveLetter | Select-Object -First 1
if (-not $partition) { throw "no mounted Windows partition found" }
$letter = $partition.DriveLetter
Write-Host "Windows partition: ${letter}:"

$logs = @(
    "${letter}:\Windows\Panther\setupact.log",
    "${letter}:\Windows\Panther\unattendgc\setupact.log",
    "${letter}:\Windows\System32\sysprep\Panther\setupact.log"
)
foreach ($log in $logs) {
    if (Test-Path -LiteralPath $log) {
        Write-Host "===== $log (tail 40) ====="
        Get-Content -LiteralPath $log -Tail 40
    }
}
# Specialization / OOBE clues
$clues = @(
    "${letter}:\Windows\Panther\UnattendGC\setuperr.log",
    "${letter}:\Windows\Panther\setuperr.log"
)
foreach ($log in $clues) {
    if (Test-Path -LiteralPath $log) {
        Write-Host "===== $log (tail 30) ====="
        Get-Content -LiteralPath $log -Tail 30
    }
}

Dismount-VHD -Path $vhdx
Write-Host "VHDX dismounted"
