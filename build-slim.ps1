param(
  [switch]$RunTests
)

$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\.local\mingw64\mingw64\bin;$env:PATH"

if ($RunTests) {
  Write-Host "Menjalankan integration tests..." -ForegroundColor Cyan
  cargo test
  if ($LASTEXITCODE -ne 0) {
    throw "cargo test gagal dengan exit code $LASTEXITCODE"
  }
}

Write-Host "Membangun binary rilis ramping Ambust..." -ForegroundColor Cyan
cargo build --release
if ($LASTEXITCODE -ne 0) {
  throw "cargo build --release gagal dengan exit code $LASTEXITCODE"
}

$targetBytes = 0
if (Test-Path "target") {
  $targetBytes = (Get-ChildItem "target" -Recurse -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum
}
$targetMB = [math]::Round($targetBytes / 1MB, 2)

New-Item -ItemType Directory -Force -Path "dist" | Out-Null
Copy-Item "target\release\ambust.exe" "dist\ambust.exe" -Force
$binBytes = (Get-Item "dist\ambust.exe").Length
$binMB = [math]::Round($binBytes / 1MB, 2)

Write-Host "Ukuran folder target/ sebelum dibersihkan: $targetMB MB" -ForegroundColor Yellow
Write-Host "Menghapus folder target/ agar disk tetap ringan (0 MB)..." -ForegroundColor Cyan
cargo clean
if ($LASTEXITCODE -ne 0) {
  throw "cargo clean gagal dengan exit code $LASTEXITCODE"
}

Write-Host "SELESAI! Binary siap jalan: dist\ambust.exe ($binMB MB, $binBytes bytes)" -ForegroundColor Green
