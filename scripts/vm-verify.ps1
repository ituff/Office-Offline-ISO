# PowerShell Direct smoke check against the test VM (development plan 4.6).
# Usage: powershell -ExecutionPolicy Bypass -File vm-verify.ps1
$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W11"
$user = "tester"
$password = Get-Content -LiteralPath "D:\VMachines\OfficeIso-Test\guest-credentials.txt" |
    Where-Object { $_ -like "Password:*" } |
    ForEach-Object { $_.Substring("Password: ".Length).Trim() }
$secure = ConvertTo-SecureString $password -AsPlainText -Force
$credential = New-Object System.Management.Automation.PSCredential("OfficeIso-W11\$user", $secure)

$result = Invoke-Command -VMName $vmName -Credential $credential -ScriptBlock {
    $os = Get-CimInstance Win32_OperatingSystem
    $locale = Get-WinSystemLocale
    $uiCulture = (Get-UICulture).Name
    $admin = Get-LocalUser | Where-Object { $_.Enabled } | Select-Object -ExpandProperty Name
    [PSCustomObject]@{
        Caption     = $os.Caption
        Version     = $os.Version
        Locale      = $locale.Name
        UiCulture   = $uiCulture
        EnabledUsers = ($admin -join ",")
        HostName    = $env:COMPUTERNAME
    }
}
$result | Format-List
