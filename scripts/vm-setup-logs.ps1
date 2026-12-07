# Tails the newest Office setup logs inside the guest.
$ErrorActionPreference = "Stop"
$vmName = "OfficeIso-Test-W11"
$password = Get-Content -LiteralPath "D:\VMachines\OfficeIso-Test\guest-credentials.txt" |
    Where-Object { $_ -like "Password:*" } |
    ForEach-Object { $_.Substring("Password: ".Length).Trim() }
$secure = ConvertTo-SecureString $password -AsPlainText -Force
$credential = New-Object System.Management.Automation.PSCredential("OfficeIso-W11\tester", $secure)

Invoke-Command -VMName $vmName -Credential $credential -ScriptBlock {
    $dirs = @(
        "C:\Program Files\Microsoft Office\Logs",
        "$env:TEMP"
    )
    foreach ($dir in $dirs) {
        if (-not (Test-Path $dir)) { continue }
        $log = Get-ChildItem $dir -Filter *.log -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTime -Descending | Select-Object -First 2
        foreach ($file in $log) {
            Write-Output "===== $($file.FullName) ====="
            Get-Content -LiteralPath $file.FullName -Tail 25
        }
    }
}
