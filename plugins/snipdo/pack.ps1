$ErrorActionPreference = "Stop"

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$outFile = Join-Path $scriptDir "pot-gpui.pbar"
$files = @("data.json", "script.ps1", "icon.png")

foreach ($f in $files) {
    $full = Join-Path $scriptDir $f
    if (-not (Test-Path -LiteralPath $full)) {
        throw "Missing required plugin file: $full"
    }
}

if (Test-Path -LiteralPath $outFile) {
    Remove-Item -LiteralPath $outFile -Force
}

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$zip = [System.IO.Compression.ZipFile]::Open($outFile, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($f in $files) {
        $full = Join-Path $scriptDir $f
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $zip,
            $full,
            $f,
            [System.IO.Compression.CompressionLevel]::Optimal
        ) | Out-Null
    }
} finally {
    $zip.Dispose()
}

Write-Host "Packed SnipDo extension: $outFile ($((Get-Item -LiteralPath $outFile).Length) bytes)"
