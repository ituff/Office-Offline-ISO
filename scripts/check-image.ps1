param(
    [Parameter(Mandatory = $true)][string]$Paths
)
$ErrorActionPreference = "Continue"
foreach ($path in $Paths.Split(';')) {
    if (-not (Test-Path -LiteralPath $path)) {
        Write-Host "MISSING  $path"
        continue
    }
    $item = Get-Item -LiteralPath $path
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    # Read first 4 KB to prove the content is local (no cloud recall pending).
    $stream = [System.IO.File]::Open($path, 'Open', 'Read', 'Read')
    $buffer = New-Object byte[] 4096
    $null = $stream.Read($buffer, 0, 4096)
    $stream.Close()
    $sw.Stop()
    $isIso = ($buffer[0] -eq 0x43 -and $buffer[1] -eq 0x44 -and $buffer[2] -eq 0x30 -and $buffer[3] -eq 0x30 -and $buffer[4] -eq 0x30 -and $buffer[5] -eq 0x31)
    "{0,8:N0} ms  attrs=[{1}]  ISO9660={2}  {3}" -f $sw.ElapsedMilliseconds, $item.Attributes, $isIso, $item.Name
}
