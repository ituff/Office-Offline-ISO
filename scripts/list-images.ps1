param(
    [Parameter(Mandatory = $true)][string]$Dir
)
$ErrorActionPreference = "Continue"
Get-ChildItem -LiteralPath $Dir -Recurse -Force -ErrorAction SilentlyContinue | Where-Object { -not $_.PSIsContainer } | ForEach-Object {
    "{0,10:N2} GB  {1}  [{2}]" -f ($_.Length / 1GB), $_.FullName.Substring($Dir.Length), $_.Attributes
}
