# Tasks 0.2 + 0.5: ONE /configure call installs Office + Visio + Project,
# Access and Outlook excluded, Lync NOT excluded (R-04: does Skype for
# Business install?), zh-cn primary + en-us additional. Offline from disc.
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

$adapter = Get-VMNetworkAdapter -VMName $vmName | Select-Object -First 1
Disconnect-VMNetworkAdapter -VMNetworkAdapter $adapter
Write-Host "network disconnected"

Add-VMDvdDrive -VMName $vmName -Path "D:\VMachines\OfficeIso-Test\iso\spike-01.iso"
Start-Sleep 4

$result = Invoke-Guest {
    $disc = Get-CimInstance Win32_CDROMDrive | Where-Object {
        Test-Path (Join-Path $_.Drive "config-02-multi.xml")
    } | Select-Object -First 1
    if (-not $disc) { throw "spike disc not found" }
    $discDrive = $disc.Drive
    Write-Output "DISC=$discDrive"
    $xml = Get-Content -LiteralPath (Join-Path $discDrive "config-02-multi.xml") -Raw
    $xml = $xml.Replace('SourcePath="D:\"', "SourcePath=`"$discDrive`"")
    $localConfig = Join-Path $env:TEMP "config-02-multi.xml"
    Set-Content -LiteralPath $localConfig -Value $xml -Encoding UTF8
    $process = Start-Process -FilePath (Join-Path $discDrive "setup.exe") `
        -ArgumentList "/configure", "`"$localConfig`"" `
        -WorkingDirectory $discDrive -Wait -PassThru
    Write-Output "SETUP_EXIT=$($process.ExitCode)"
}
$result | ForEach-Object { Write-Host $_ }

Start-Sleep 5
$verify = Invoke-Guest {
    $ctr = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Office\ClickToRun\Configuration" -ErrorAction SilentlyContinue
    $root = "C:\Program Files\Microsoft Office\root\Office16"
    [PSCustomObject]@{
        ProductReleaseIds = $ctr.ProductReleaseIds
        Platform          = $ctr.Platform
        Languages         = $ctr.ClientCulture
        Word              = (Test-Path "$root\WINWORD.EXE")
        Excel             = (Test-Path "$root\EXCEL.EXE")
        PowerPoint        = (Test-Path "$root\POWERPNT.EXE")
        Visio             = (Test-Path "$root\VISIO.EXE")
        Project           = (Test-Path "$root\WINPROJ.EXE")
        Access_installed  = (Test-Path "$root\MSACCESS.EXE")
        Outlook_installed = (Test-Path "$root\OUTLOOK.EXE")
        SfB_lync_exe      = (Test-Path "$root\lync.exe")
        Dir_zh_cn         = (Test-Path "$root\2052")
        Dir_en_us         = (Test-Path "$root\1033")
    }
}
$verify | Format-List
