param(
    [Parameter(Mandatory=$true)][string]$Source,
    [string]$Output = (Join-Path $PSScriptRoot '..\..\assets\firmware')
)
$ErrorActionPreference = 'Stop'
if (!(Test-Path -LiteralPath $Source)) { throw "Source not found: $Source" }
$Collector = Join-Path $PSScriptRoot 'collect.py'
if (Get-Command py -ErrorAction SilentlyContinue) { & py -3 $Collector $Source --output $Output }
elseif (Get-Command python -ErrorAction SilentlyContinue) { & python $Collector $Source --output $Output }
else { throw 'Python 3 is required (standard library only).' }
if ($LASTEXITCODE -ne 0) { throw "Firmware extraction failed: $LASTEXITCODE" }
Get-FileHash -Algorithm SHA256 (Join-Path $Output 'firmware.zip')
