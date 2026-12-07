# Unlocks the guest session: wakes the screen, types the tester password.
$ErrorActionPreference = "Stop"
$ns = "root\virtualization\v2"
$vm = Get-WmiObject -Namespace $ns -Class Msvm_ComputerSystem |
    Where-Object { $_.ElementName -eq "OfficeIso-Test-W11" }
if (-not $vm) { throw "VM not found" }
$keyboard = Get-WmiObject -Namespace $ns -Query "ASSOCIATORS OF {$vm} WHERE ResultClass = Msvm_Keyboard" |
    Select-Object -First 1
if (-not $keyboard) { throw "keyboard not found" }

$password = Get-Content -LiteralPath "D:\VMachines\OfficeIso-Test\guest-credentials.txt" |
    Where-Object { $_ -like "Password:*" } |
    ForEach-Object { $_.Substring("Password: ".Length).Trim() }

# Wake the screen with a key press, wait, then type the password + Enter.
$null = $keyboard.TypeKey(13)
Start-Sleep 2
$null = $keyboard.TypeText($password)
Start-Sleep 1
$null = $keyboard.TypeKey(13)
Start-Sleep 3
"unlock sequence sent"
