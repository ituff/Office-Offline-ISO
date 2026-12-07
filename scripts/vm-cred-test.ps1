# Tries PowerShell Direct with several credential spellings to find one the
# guest accepts.
$ErrorActionPreference = "Continue"
$vmName = "OfficeIso-Test-W11"
$password = Get-Content -LiteralPath "D:\VMachines\OfficeIso-Test\guest-credentials.txt" |
    Where-Object { $_ -like "Password:*" } |
    ForEach-Object { $_.Substring("Password: ".Length) }
$secure = ConvertTo-SecureString $password -AsPlainText -Force

$variants = @(
    "tester",
    "OfficeIso-W11\tester",
    ".\tester",
    "OfficeIso-W11\Tester",
    "Administrator",
    "OfficeIso-W11\Administrator"
)
foreach ($name in $variants) {
    $credential = New-Object System.Management.Automation.PSCredential($name, $secure)
    try {
        $result = Invoke-Command -VMName $vmName -Credential $credential -ScriptBlock {
            "$env:COMPUTERNAME|$(whoami)"
        } -ErrorAction Stop
        Write-Host "SUCCESS with [$name] -> $result"
        break
    } catch {
        $message = $_.Exception.Message
        if ($message.Length -gt 60) { $message = $message.Substring(0, 60) }
        Write-Host "fail [$name]: $message"
    }
}
