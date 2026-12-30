param(
  [string]$BindHost = "127.0.0.1",
  [int]$Port = 3000,
  [switch]$Demo
)

$ErrorActionPreference = "Stop"
$binPath = "dist\ambust.exe"
if (-not (Test-Path $binPath)) {
  Write-Host "dist\ambust.exe belum ada. Jalankan .\build-slim.ps1 terlebih dahulu." -ForegroundColor Red
  exit 1
}

if ($Demo) {
  if ($PSBoundParameters.ContainsKey('Port')) { $env:AMBUST_DEMO_PORT = "$Port" }
  & $binPath --demo
  exit $LASTEXITCODE
}

if (-not $env:HOST) { $env:HOST = $BindHost }
if (-not $env:PORT) { $env:PORT = "$Port" }
if (-not $env:DATABASE_URL) { $env:DATABASE_URL = "sqlite:data/ambust.db" }
if (-not $env:UPLOAD_DIR) { $env:UPLOAD_DIR = "./data/uploads" }
if (-not $env:APP_BASE_URL) { $env:APP_BASE_URL = "http://localhost:$($env:PORT)" }
if (-not $env:SESSION_SECRET) {
  $env:SESSION_SECRET = [guid]::NewGuid().ToString("N") + [guid]::NewGuid().ToString("N")
}

Write-Host "Menjalankan Ambust dari $binPath di http://$($env:HOST):$($env:PORT)" -ForegroundColor Green
& $binPath
