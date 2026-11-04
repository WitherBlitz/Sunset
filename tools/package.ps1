# Writes target/sunset-<version>.hnmod: horizon-native.json and mixins/sunset/ (its .rs and .toml
# files), the layout the Horizon launcher installs. Run from the repository root:
#   powershell -ExecutionPolicy Bypass -File tools\package.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$meta = Get-Content (Join-Path $root 'horizon-native.json') -Raw | ConvertFrom-Json
$out = Join-Path $root "target\sunset-$($meta.version).hnmod"
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
if (Test-Path $out) { Remove-Item $out }
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::Open($out, 'Create')
try {
    $files = @('horizon-native.json') + (Get-ChildItem (Join-Path $root 'mixins\sunset') -File |
        Where-Object { $_.Extension -in '.rs', '.toml' } | Sort-Object Name |
        ForEach-Object { "mixins/sunset/$($_.Name)" })
    foreach ($f in $files) {
        $entry = $zip.CreateEntry($f, 'Optimal')
        $entry.LastWriteTime = [DateTimeOffset]::new(2026, 11, 3, 0, 0, 0, [TimeSpan]::Zero)
        $bytes = [System.IO.File]::ReadAllBytes((Join-Path $root ($f -replace '/', '\')))
        $s = $entry.Open(); $s.Write($bytes, 0, $bytes.Length); $s.Dispose()
    }
} finally { $zip.Dispose() }
$hash = (Get-FileHash $out -Algorithm SHA256).Hash.ToLower()
"$out`n$hash"
