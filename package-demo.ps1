# Jalankan dari direktori proyek setelah cargo build --release --locked.
$ErrorActionPreference = "Stop"
$source = Join-Path $PSScriptRoot 'target\release\ambust.exe'
if (-not (Test-Path -LiteralPath $source)) {
    throw 'Bangun aplikasi dengan cargo build --release --locked terlebih dahulu.'
}

$dist = Join-Path $PSScriptRoot 'dist'
New-Item -ItemType Directory -Path $dist -Force | Out-Null
Copy-Item -LiteralPath $source -Destination (Join-Path $dist 'ambust.exe') -Force
$archive = Join-Path $dist 'Ambust-Demo-Windows.zip'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$stream = [System.IO.File]::Create($archive)
$zip = [System.IO.Compression.ZipArchive]::new($stream, [System.IO.Compression.ZipArchiveMode]::Create)
function Add-DemoLauncher([string]$Name, [string]$Contents) {
    $writer = [System.IO.StreamWriter]::new($zip.CreateEntry("Ambust/$Name.cmd").Open(), [System.Text.Encoding]::ASCII)
    try {
        $writer.WriteLine('@echo off')
        $writer.WriteLine('cd /d "%~dp0"')
        $writer.WriteLine(($Contents -replace "\r?\n", [Environment]::NewLine))
        $writer.WriteLine('pause')
    } finally {
        $writer.Dispose()
    }
}

try {
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $source, 'Ambust/ambust.exe') | Out-Null
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, (Join-Path $PSScriptRoot 'DEMO.md'), 'Ambust/Panduan.txt') | Out-Null
    foreach ($file in Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'static') -Recurse -File) {
        $name = $file.FullName.Substring($PSScriptRoot.Length + 1).Replace('\', '/')
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $file.FullName, "Ambust/$name") | Out-Null
    }
    Add-DemoLauncher 'Mulai Ambust' @'
set "AMBUST_DEMO_PORT=3100"
echo Buka http://127.0.0.1:3100 di browser setelah server berjalan.
echo Tekan Ctrl+C untuk menghentikan demo Ambust.
ambust.exe --demo
'@
    Add-DemoLauncher 'Kode Admin' @'
ambust.exe --demo --demo-otp
'@
} finally {
    $zip.Dispose()
    $stream.Dispose()
}
Write-Host "Paket selesai $archive"
