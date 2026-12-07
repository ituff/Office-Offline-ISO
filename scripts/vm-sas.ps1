# Sends Ctrl+Alt+Del to the VM via Hyper-V WMI (Msvm_Keyboard::TypeCtrlAltDel).
$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W11"
$ns = "root\virtualization\v2"
$vm = Get-WmiObject -Namespace $ns -Class Msvm_ComputerSystem |
    Where-Object { $_.ElementName -eq $vmName }
if (-not $vm) { throw "VM not found" }
$keyboard = Get-WmiObject -Namespace $ns -Query "ASSOCIATORS OF {$vm} WHERE ResultClass = Msvm_Keyboard" |
    Select-Object -First 1
if (-not $keyboard) { throw "keyboard object not found" }
$result = $keyboard.TypeCtrlAltDel()
"TypeCtrlAltDel return: {0}" -f $result.ReturnValue
