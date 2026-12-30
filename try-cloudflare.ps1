param(
  [int]$Port = 3000
)

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$binPath = Join-Path $PSScriptRoot "dist\ambust.exe"
if (-not (Test-Path $binPath)) {
  Write-Host "dist\ambust.exe belum ada. Jalankan .\build-slim.ps1 terlebih dahulu." -ForegroundColor Red
  exit 1
}

if (-not (Get-Command cloudflared -ErrorAction SilentlyContinue)) {
  Write-Host "cloudflared belum terpasang. Menginstall via winget..." -ForegroundColor Yellow
  winget install --id Cloudflare.cloudflared --accept-package-agreements --accept-source-agreements
  if ($LASTEXITCODE -ne 0) {
    Write-Host "Gagal install otomatis. Jalankan manual: winget install --id Cloudflare.cloudflared" -ForegroundColor Red
    exit 1
  }
  $env:PATH = [System.Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [System.Environment]::GetEnvironmentVariable("Path", "User")
}

$env:HOST = "127.0.0.1"
$env:PORT = "$Port"
if (-not $env:DATABASE_URL) { $env:DATABASE_URL = "sqlite:data/ambust.db" }
if (-not $env:UPLOAD_DIR) { $env:UPLOAD_DIR = "./data/uploads" }
if (-not $env:APP_BASE_URL) { $env:APP_BASE_URL = "http://localhost:$Port" }
if (-not $env:SESSION_SECRET) {
  $env:SESSION_SECRET = [guid]::NewGuid().ToString("N") + [guid]::NewGuid().ToString("N")
}

$proc = Start-Process -FilePath $binPath -WorkingDirectory $PSScriptRoot -PassThru -NoNewWindow
try {
  Write-Host "Menunggu Ambust aktif di http://127.0.0.1:$Port ..." -ForegroundColor Cyan
  $ready = $false
  for ($i = 0; $i -lt 20; $i++) {
    try {
      $r = Invoke-WebRequest -Uri "http://127.0.0.1:$Port/healthz" -UseBasicParsing -TimeoutSec 2
      if ($r.StatusCode -eq 200) { $ready = $true; break }
    } catch {}
    Start-Sleep -Milliseconds 500
  }
  if (-not $ready) {
    throw "Ambust gagal merespons /healthz di port $Port."
  }

  Write-Host "Ambust aktif! Membuka Cloudflare Quick Tunnel (tekan Ctrl+C untuk berhenti)..." -ForegroundColor Green
  cloudflared tunnel --url "http://127.0.0.1:$Port"
} finally {
  if ($proc -and -not $proc.HasExited) {
    Write-Host "`nMenghentikan Ambust lokal..." -ForegroundColor Yellow
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
  }
}
