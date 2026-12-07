# Grabs the Gen2 console frame via WMI GetVirtualSystemThumbnailImage and
# converts it to a PNG. Pixel data is raw 16bpp RGB565 after a 4-byte header.
param(
    [int]$Width = 320,
    [int]$Height = 240,
    [string]$OutPng = "C:\Users\hsiao\AppData\Local\Temp\vm-thumb.png"
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$ns = "root\virtualization\v2"
$vm = Get-WmiObject -Namespace $ns -Class Msvm_ComputerSystem |
    Where-Object { $_.ElementName -eq "OfficeIso-Test-W11" }
if (-not $vm) { throw "VM not found" }

$service = Get-WmiObject -Namespace $ns -Class Msvm_VirtualSystemManagementService
$result = $service.GetVirtualSystemThumbnailImage($vm, $Width, $Height)
if ($result.ReturnValue -ne 0) { throw "thumbnail call failed: $($result.ReturnValue)" }
$bytes = [byte[]]$result.ImageData
if ($bytes.Length -lt $Width * $Height * 2) { throw "unexpected payload: $($bytes.Length) bytes" }
# Skip the leading 4-byte header (width/height).
$offset0 = $bytes.Length - $Width * $Height * 2

$bitmap = New-Object System.Drawing.Bitmap($Width, $Height)
for ($y = 0; $y -lt $Height; $y++) {
    for ($x = 0; $x -lt $Width; $x++) {
        $index = $offset0 + ($y * $Width + $x) * 2
        $low = $bytes[$index]
        $high = $bytes[$index + 1]
        $pixel = ($high -shl 8) -bor $low
        $r = (($pixel -shr 11) -band 0x1F) * 255 / 31
        $g = (($pixel -shr 5) -band 0x3F) * 255 / 63
        $b = ($pixel -band 0x1F) * 255 / 31
        $bitmap.SetPixel($x, $y, [System.Drawing.Color]::FromArgb(255, [int]$r, [int]$g, [int]$b))
    }
}
$bitmap.Save($OutPng, [System.Drawing.Imaging.ImageFormat]::Png)
$bitmap.Dispose()
Write-Host "saved $OutPng"
