# Panduan Deployment Produksi — Ambust Marketplace

Ambust berjalan sebagai satu binary Rust tunggal (`ambust`) dengan SQLite WAL mode dan file unggahan di disk lokal. Pastikan Anda memasang **persistent volume** agar database dan gambar produk tidak hilang saat kontainer restart atau deploy ulang.

---

## 1. Daftar Environment Variables Wajib

Salin `.env.example` dan isi nilai produksi berikut (jangan pernah commit nilai rahasia ke repositori):

| Variabel | Contoh / Ketentuan Produksi |
|---|---|
| `HOST` | `0.0.0.0` |
| `PORT` | `3000` |
| `DATABASE_URL` | `sqlite:/data/ambust.db` (arah ke persistent volume) |
| `UPLOAD_DIR` | `/data/uploads` (arah ke persistent volume) |
| `SESSION_SECRET` | String acak minimal 32 karakter (mis. `openssl rand -hex 32`) |
| `APP_BASE_URL` | `https://tokoanda.com` (wajib `https://` agar cookie `Secure` aktif otomatis) |
| `ADMIN_BOOTSTRAP_EMAIL` | Email Admin awal (hanya dibaca sekali saat tabel `users` kosong) |
| `ADMIN_BOOTSTRAP_PASSWORD` | Kata sandi Admin awal minimal 10 karakter (hapus setelah bootstrap selesai) |

---

## 2. Publish ke VPS (Ubuntu/Debian + Docker + Caddy HTTPS)

1. Bangun dan jalankan kontainer dengan volume `/data`:
   ```bash
   docker build -t ambust:latest .
   docker run -d --name ambust --restart unless-stopped \
     -p 127.0.0.1:3000:3000 \
     -v ambust_data:/data \
     --env-file .env \
     ambust:latest
   ```
2. Pasang reverse proxy **Caddy** (`/etc/caddy/Caddyfile`) untuk TLS/HTTPS otomatis:
   ```caddy
   tokoanda.com {
       reverse_proxy 127.0.0.1:3000
   }
   ```
   *(Atau gunakan Nginx dengan `proxy_pass http://127.0.0.1:3000;`, `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`, dan `client_max_body_size 4M;`.)*

---

## 3. Publish ke Fly.io

1. Buat app dan persistent volume di region terdekat (`sin` / Singapura):
   ```bash
   fly launch --no-deploy
   fly volumes create ambust_data --region sin --size 1
   ```
2. Tambahkan mount di `fly.toml`:
   ```toml
   [mounts]
     source = "ambust_data"
     destination = "/data"

   [http_service]
     internal_port = 3000
     force_https = true
   ```
3. Set secret dan deploy:
   ```bash
   fly secrets set SESSION_SECRET="$(openssl rand -hex 32)" \
     DATABASE_URL="sqlite:/data/ambust.db" \
     UPLOAD_DIR="/data/uploads" \
     APP_BASE_URL="https://nama-app.fly.dev" \
     ADMIN_BOOTSTRAP_EMAIL="admin@domainanda.com" \
     ADMIN_BOOTSTRAP_PASSWORD="GantiPasswordKuatIni"
   fly deploy
   ```

---

## 4. Publish ke Railway

1. Hubungkan proyek atau deploy via Dockerfile.
2. Pada **Settings → Volumes**, tambahkan volume dengan mount path `/data`.
3. Pada **Variables**, isi seluruh variabel dari tabel di atas (`DATABASE_URL=sqlite:/data/ambust.db`, `UPLOAD_DIR=/data/uploads`, `SESSION_SECRET`, `APP_BASE_URL=https://${{RAILWAY_PUBLIC_DOMAIN}}`, serta variabel bootstrap Admin awal).
4. Atur Healthcheck Path ke `/healthz`.

---

## 5. Verifikasi Pasca-Deploy

- Pastikan `GET https://domain-anda.com/healthz` mengembalikan `200 OK` (`{"status":"ok","db":"ok"}`).
- Masuk menggunakan akun Admin bootstrap, lalu hapus `ADMIN_BOOTSTRAP_PASSWORD` dari environment dan ubah kata sandi bila diperlukan.

---

## 6. Mode Lokal Super Ringan (Tanpa Folder `target/`)

Agar folder `target/` Rust tidak menumpuk hingga beberapa GB di komputer lokal:

1. Bangun binary rilis ramping & otomatis hapus `target/`:
   ```powershell
   .\build-slim.ps1
   ```
   *(Tambahkan `-RunTests` jika ingin menjalankan `cargo test` terlebih dahulu.)*
2. Jalankan langsung binary ringan dari `dist\ambust.exe`:
   ```powershell
   .\run-ambust.ps1
   ```
