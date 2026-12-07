# Task 0.1a + 0.3: install the x64 edition offline from the read-only spike
# disc with a locked build, then collect the detection registry values (0.11).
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

# 1. disconnect the network (offline verification, task 0.3)
$adapter = Get-VMNetworkAdapter -VMName $vmName | Select-Object -First 1
Disconnect-VMNetworkAdapter -VMNetworkAdapter $adapter
Write-Host "network disconnected"

# 2. attach the spike disc
Add-VMDvdDrive -VMName $vmName -Path "D:\VMachines\OfficeIso-Test\iso\spike-01.iso"
Start-Sleep 4

# 3. locate the disc drive holding the config, then run setup /configure
$result = Invoke-Guest { param($vmName2)
    $disc = Get-CimInstance Win32_CDROMDrive | Where-Object {
        Test-Path (Join-Path $_.Drive "config-01b-x86.xml")
    } | Select-Object -First 1
    if (-not $disc) { throw "spike disc not found among CD-ROM drives" }
    $discDrive = $disc.Drive
    Write-Output "DISC=$discDrive"
    $setup = Join-Path $discDrive "setup.exe"
    $config = Join-Path $discDrive "config-01b-x86.xml"
    # Fix the SourcePath in the config to this disc's drive letter.
    $xml = Get-Content -LiteralPath $config -Raw
    $xml = $xml.Replace('SourcePath="D:\"', "SourcePath=`"$discDrive`"")
    $localConfig = Join-Path $env:TEMP "config-01b-x86.xml"
    Set-Content -LiteralPath $localConfig -Value $xml -Encoding UTF8
    Write-Output "running setup from $setup"
    $process = Start-Process -FilePath $setup -ArgumentList "/configure", "`"$localConfig`"" `
        -WorkingDirectory $discDrive -Wait -PassThru
    Write-Output "SETUP_EXIT=$($process.ExitCode)"
} @($vmName)
$result | ForEach-Object { Write-Host $_ }

# 4. verify installation state (task 0.11 registry values)
Start-Sleep 5
$verify = Invoke-Guest {
    $ctr = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Office\ClickToRun\Configuration" -ErrorAction SilentlyContinue
    $word = "C:\Program Files\Microsoft Office\root\Office16\WINWORD.EXE"
    [PSCustomObject]@{
        ProductReleaseIds = $ctr.ProductReleaseIds
        Platform          = $ctr.Platform
        VersionToReport   = $ctr.VersionToReport
        ClientFolder      = $ctr.ClientFolder
        WordInstalled     = (Test-Path $word)
    }
}
$verify | Format-List
