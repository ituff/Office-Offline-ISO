# Task 0.8: activation flow via ospp.vbs — set KMS host, activate, query
# status, clear host. Records the raw output shapes the installer must parse.
param(
    [Parameter(Mandatory = $true)][string]$KmsHost
)
$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W11"
$password = Get-Content -LiteralPath "D:\VMachines\OfficeIso-Test\guest-credentials.txt" |
    Where-Object { $_ -like "Password:*" } |
    ForEach-Object { $_.Substring("Password: ".Length).Trim() }
$secure = ConvertTo-SecureString $password -AsPlainText -Force
$credential = New-Object System.Management.Automation.PSCredential("OfficeIso-W11\tester", $secure)

# 1. reconnect the network (KMS needs reachability)
$adapter = Get-VMNetworkAdapter -VMName $vmName | Select-Object -First 1
Connect-VMNetworkAdapter -VMNetworkAdapter $adapter -SwitchName "Default Switch"
Start-Sleep 4
Write-Host "network reconnected"

# 2. run the ospp.vbs sequence (ProPlus x64 install root)
Invoke-Command -VMName $vmName -Credential $credential -ArgumentList $KmsHost -ScriptBlock { param($host_)
    # Real C2R locations, in probe order (root-less Office16 measured first).
    $candidates = @(
        "C:\Program Files\Microsoft Office\Office16\ospp.vbs",
        "C:\Program Files\Microsoft Office\root\Office16\ospp.vbs",
        "C:\Program Files (x86)\Microsoft Office\Office16\ospp.vbs",
        "C:\Program Files (x86)\Microsoft Office\root\Office16\ospp.vbs"
    )
    $ospp = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $ospp) { throw "ospp.vbs not found in any candidate location" }
    Write-Output "OSPP=$ospp"
    $cscript = "C:\Windows\System32\cscript.exe"
    $run = { param($osppArgs)
        $out = & $cscript //nologo $ospp $osppArgs 2>&1
        "----- ospp ($($osppArgs -join " ")) (exit $LASTEXITCODE) -----"
        $out | ForEach-Object { "$_" }
    }
    Write-Output (& $run ("/dstatusall"))
    Write-Output (& $run ("/sethst:$host_"))
    Write-Output (& $run ("/act"))
    Write-Output (& $run ("/dstatusall"))
    Write-Output (& $run ("/remhst"))
    Write-Output (& $run ("/dstatusall"))
} | ForEach-Object { Write-Host $_ }
