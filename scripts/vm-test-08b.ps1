# Task 0.8 follow-up: install the three catalog GVLKs, set the KMS host,
# activate, and query status — the exact sequence the installer's activation
# section will run.
param(
    [Parameter(Mandatory = $true)][string]$KmsHost,
    # Catalog GVLKs for the three installed products (ProPlus/VisioPro/ProjectPro 2024).
    [string[]]$Keys = @(
        "XJ2XN-FW8RK-P4HMP-DKDBV-GCVGB",
        "B7TN8-FJ8V3-7QYCP-HQPMV-YY89G",
        "FQQ23-N4YCY-73HQ3-FM9WC-76HF4"
    )
)
$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W11"
$password = Get-Content -LiteralPath "D:\VMachines\OfficeIso-Test\guest-credentials.txt" |
    Where-Object { $_ -like "Password:*" } |
    ForEach-Object { $_.Substring("Password: ".Length).Trim() }
$secure = ConvertTo-SecureString $password -AsPlainText -Force
$credential = New-Object System.Management.Automation.PSCredential("OfficeIso-W11\tester", $secure)

Invoke-Command -VMName $vmName -Credential $credential -ArgumentList @($KmsHost, $Keys) -ScriptBlock { param($host_, $keys)
    $ospp = "C:\Program Files\Microsoft Office\Office16\ospp.vbs"
    if (-not (Test-Path $ospp)) { throw "ospp.vbs not found" }
    $cscript = "C:\Windows\System32\cscript.exe"
    $run = { param($osppArgs)
        $out = & $cscript //nologo $ospp $osppArgs 2>&1
        "----- ospp ($($osppArgs -join " ")) (exit $LASTEXITCODE) -----"
        $out | ForEach-Object { "$_" }
    }
    foreach ($key in $keys) {
        Write-Output (& $run ("/inpkey:$key"))
    }
    Write-Output (& $run ("/sethst:$host_"))
    Write-Output (& $run ("/act"))
    Write-Output (& $run ("/dstatusall"))
} | ForEach-Object { Write-Host $_ }
