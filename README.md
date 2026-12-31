# Ambust — Marketplace & E-Commerce Multi-Peran

Ambust mempertemukan pembeli, mitra UMKM, dan admin melalui aplikasi web responsif. Rust dan Axum melayani API serta antarmuka HTML, CSS, dan JavaScript. SQLite menyimpan akun, katalog, pesanan, dan chat.

## Uji peserta lewat HP

Gunakan [tautan peserta Ambust](https://ambust-unpab.mr-p-0907.chatgpt.site/) atau buka [demo tanpa pencatatan](https://ambust-unpab.mr-p-0907.chatgpt.site/ambust). Setiap peran memiliki empat tugas. Akun demo diisi otomatis setelah peserta menekan **Mulai tugas**.

[Card Sorting](https://ambust-unpab.mr-p-0907.chatgpt.site/card-sorting) dapat diikuti secara terpisah dari uji tugas. Versi daring menggunakan antarmuka yang sama dengan aplikasi Rust, dengan transaksi simulasi yang terpisah per tugas di browser. Hanya hasil yang dikirim peserta masuk ke basis data studi. Baca [panduan pengelola P5 dan P14](study/README.md) untuk cara membagikan tautan, membuka rekap, dan membaca batasan pengukuran.

## Coba versi laporan

Jalankan `cargo run --locked -- --demo`, lalu buka [Ambust lokal](http://127.0.0.1:3100). Pilih **Masuk → Akun untuk uji coba**. Mode ini menyimpan data contoh di database terpisah. Saat menjalankan aplikasi biasa, akun contoh tidak dibuat.

Baca [panduan demo](DEMO.md) untuk skenario setiap peran, kode admin, pengaturan Google, 2FA, serta pemulihan akun. Pembayaran dan escrow masih berupa simulasi. Status pengiriman mengikuti pembaruan penjual.

## Tech Stack

- **Backend**: Rust (`axum`, `tokio`, `sqlx`, `serde`, `serde_json`, `tower-http`, `chrono`, `uuid`, `dotenvy`, `argon2`, `hmac`, `sha2`, `hex`, `subtle`, `tracing`, `tracing-subscriber`).
- **Database**: **SQLite** lokal dengan **WAL mode**, foreign keys aktif, dan migrasi skema otomatis saat startup (`migrations/0001_init.sql` – `0004_support_and_auth.sql`). Siap diarahkan melalui variabel `DATABASE_URL`.
- **Frontend**: HTML5 semantik, CSS3 responsif (`375×812` mobile & `1440×900` desktop) tanpa framework JS, font self-hosted di `static/fonts/`, serta ikon SVG inline.
- **UX & Aksesibilitas**: Kontras tinggi WCAG AAA (`#09183B` pada `#F97316`), `<dialog id="ambust-dialog">`, `tabular-nums`, format Rupiah baku (`Rp 16.000`), evaluasi heuristik Nielsen (H1–H10), dukungan `@media (prefers-reduced-motion: reduce)`, dan *tactile micro-interactions* murni CSS (`hover`/`active` press, ripple klik, spinner `busy`, centang `success`, `shake` saat error, `pop` badge/counter, dan toast `success`/`error`/`info`).

---

## Fitur Lengkap (3 Aktor Utama)

### 1. Pembeli & Katalog Publik
- **Eksplorasi Katalog**: Hero banner, tab kategori horizontal (`Untukmu`, `Elektronik`, `Fashion`, `Olahraga`, `Hobi`, `Kebutuhan Harian`, `Kecantikan`), pencarian dengan dropdown saran & riwayat, filter harga min/maks, rating, kota toko, sorting (Terpopuler, Terbaru, Harga Terendah/Tertinggi), serta sinkronisasi URL parameter.
- **Modal Detail Produk**: Galeri thumbnail, badge toko resmi (bisa diklik untuk membuka **Etalase Profil Toko Publik** `/api/shops/:id`), pilihan varian wajib sebelum tombol keranjang aktif, kontrol kuantitas (`+/-`/hapus), indikator `"Sudah Ada di Keranjang"`, tombol **Favorit (Wishlist)**, tombol `Tambah ke Keranjang` & `Beli Langsung`, tooltip ongkir/garansi, dan daftar **Ulasan Pembeli Terverifikasi**.
- **Favorit (Wishlist) & Buku Alamat**: Tab `Favorit & Alamat` untuk menyimpan/menghapus produk favorit dan CRUD alamat pengiriman dengan opsi alamat utama (otomatis terisi di Checkout).
- **Keranjang & One-Page Checkout**: Ubah jumlah/hapus dengan konfirmasi `<dialog>` saat kuantitas `1` dikurangi, validasi stok real-time ke SQLite, pilihan ekspedisi & metode bayar (`E-Wallet`, `Transfer Bank`, `COD`), validasi & pemakaian **Voucher Promo Diskon** dengan pengurangan kuota atomik, serta perlindungan Escrow.
- **Lacak Paket, Ulasan & Pusat Bantuan**: FAQ, chat dengan admin, timeline status pengiriman, tombol `Konfirmasi Terima & Beri Ulasan` (otomatis menyimpan ke `product_reviews` dan memperbarui rating rata-rata produk), dan form pengajuan retur dengan unggah foto bukti nyata (`JPG`/`PNG`/`WebP`, maks. 2 MB).

### 2. Penjual / Mitra UMKM
- **Dashboard & Profil Toko**: Status verifikasi toko (`pending`/`verified`/`rejected`/`suspended`), ringkasan pendapatan terbayar, pesanan baru, produk aktif, komplain terbuka, peringatan stok menipis (≤ 15 unit), dan form **Edit Profil Toko UMKM**.
- **Kelola Produk & SEO On-Page**: Tambah/edit produk dengan unggah foto asli ke server (`UPLOAD_DIR`), varian opsional, serta panel SEO (`Meta Title`, `Slug URL`, `Kata Kunci`, *Live Snippet Preview*). Tombol **Hapus / Arsipkan** menghapus permanen produk yang belum pernah dipesan dan mengarsipkan otomatis produk yang sudah memiliki riwayat transaksi.
- **Voucher Promo Toko**: Buat, pantau kuota pemakaian, dan hapus voucher diskon persen/nominal khusus produk toko.
- **Kelola Stok per SKU**: Pindai QR atau masukkan SKU secara manual untuk memperbarui stok di SQLite dengan riwayat log audit di `qr_stock_logs`.
- **Proses Pesanan, Komplain & Laporan CSV**: Konfirmasi pesanan & input resi, batalkan pesanan (refund otomatis), setujui refund atau eskalasi sengketa retur ke Admin, serta **Unduh Laporan CSV** (`laporan-penjualan-toko.csv`).

### 3. Admin Platform
- **Dashboard Kesehatan Sistem**: Status koneksi SQLite WAL, uptime peladen, total request, error 5xx, rata-rata latency API aktual dari middleware Axum, dan log audit keamanan terbaru.
- **Moderasi Platform**: Kelola akses pengguna, antrean verifikasi pendaftaran toko UMKM (`Setujui Verifikasi` / `Tolak dengan Catatan Revisi`), audit produk (`Takedown` / `Pulihkan` / `Suspend Akun Toko`), dan keputusan tiket eskalasi sengketa retur (`Refund Pembeli` / `Tolak Retur & Lepas Escrow`).
- **Monitoring Transaksi, Escrow & Voucher Platform**: Log webhook pembayaran dengan aksi rekonsiliasi manual, tahan escrow, atau batalkan fraud/duplikat; CRUD **Voucher Platform Global**; serta **Ekspor Laporan CSV** seluruh transaksi (`laporan-transaksi-ambust.csv`).
- **Kontrol Stok Terpusat B2B/B2C**: Rekonsiliasi stok B2C vs target B2B, aksi kunci item sementara (*Prevent Overselling*), sinkronisasi stok terpusat, dan log audit stok.

### 4. Fitur Lintas Peran
- **Notifikasi In-App**: Lonceng notifikasi di header untuk Pembeli, Penjual, dan Admin (pesanan baru, resi dikirim, pembatalan, pengajuan/keputusan retur, eskalasi sengketa, dan verifikasi toko) lengkap dengan badge jumlah belum dibaca dan *mark-as-read*.
- **Autentikasi & Akun**: Registrasi Pembeli atau Penjual UMKM, login dengan opsi `"Tetap Login"`, ubah kata sandi (mencabut sesi perangkat lain), dan bootstrap akun Admin awal hanya sekali saat tabel `users` kosong melalui environment variables.

---

## Keamanan Produksi

- **Hashing Password**: `argon2`.
- **Manajemen Sesi**: Opaque session tersimpan di tabel `sessions` dengan cookie ditandatangani HMAC-SHA256 (`HttpOnly`, `SameSite=Lax`, dan `Secure` otomatis saat `APP_BASE_URL` memakai `https://`).
- **Proteksi CSRF**: Token CSRF unik per sesi (dan double-submit cookie untuk pra-login/registrasi) wajib melalui header `X-CSRF-Token` pada seluruh endpoint mutasi.
- **Rate Limiting**: Pembatasan frekuensi pada endpoint autentikasi (`15` request / `60` detik).
- **RBAC & Kepemilikan Data**: Validasi peran dan kepemilikan toko/pesanan/alamat/notifikasi di sisi backend pada setiap endpoint.
- **Upload Aman**: Validasi tipe gambar (`jpg`/`png`/`webp`), batas ukuran maks. **2 MB**, dan nama file acak UUID di `UPLOAD_DIR`.
- **CSP Ketat & Security Headers**: `Content-Security-Policy` tanpa inline script maupun inline style (`default-src 'self'; style-src 'self'; script-src 'self'; font-src 'self'; img-src 'self' data: blob:; object-src 'none'; frame-ancestors 'none'`), `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: strict-origin-when-cross-origin`.
- **Proteksi Ekspor CSV**: Sanitasi formula injection (`=`, `+`, `-`, `@`, `\t`, `\r`) pada seluruh sel CSV.

---

## Struktur Direktori

```text
.
├── Cargo.toml                  # Dependensi Rust ramping + profil dev/test/release hemat disk
├── Cargo.lock                  # Lockfile untuk build reproducible
├── .env.example                # Template variabel environment produksi
├── .gitignore                  # Mengabaikan /target/, /dist/, /data/, .env, dll.
├── .dockerignore               # Mengecualikan aset lokal dari build context Docker
├── Dockerfile                  # Multi-stage build runtime minimal (debian:bookworm-slim)
├── DEPLOY.md                   # Panduan deploy VPS/Fly.io/Railway & mode lokal ringan
├── build-slim.ps1              # Build release -> dist/ambust.exe -> hapus target/ (0 MB)
├── run-ambust.ps1              # Jalankan dist/ambust.exe dengan default lokal aman
├── migrations/
│   ├── 0001_init.sql           # Skema inti (users, shops, products, orders, audit, dll.)
│   ├── 0002_production_sessions.sql # Tabel sessions persisten + CSRF token
│   └── 0003_ecommerce_features.sql  # vouchers, wishlists, buyer_addresses, product_reviews, notifications
├── src/
│   ├── main.rs                 # Entry point, tracing, & graceful shutdown
│   ├── lib.rs                  # Router Axum, middleware latency/security, compression, healthz
│   ├── config.rs               # Pembacaan & validasi konfigurasi environment
│   ├── db.rs                   # Pool SQLite WAL + auto-migrate
│   ├── bootstrap.rs            # Bootstrap Admin awal sekali saat DB kosong
│   ├── security.rs             # Argon2, HMAC cookie, CSRF, rate limiter, upload guard
│   ├── models.rs               # Struct state & row database SQLx
│   └── routes/
│       ├── mod.rs              # Helper auth/RBAC/CSRF/audit/notifikasi/CSV/diskon
│       ├── auth.rs             # Register, login, CSRF, me, change-password, logout
│       ├── uploads.rs          # Upload gambar produk & bukti retur
│       ├── buyer.rs            # Katalog, toko publik, wishlist, alamat, voucher, cart, checkout, order, retur
│       ├── seller.rs           # Dashboard, profil toko, produk/hapus/arsip, voucher, stok, order, retur, CSV
│       └── admin.rs            # Health, moderasi, payment reconcile, voucher global, kontrol stok, CSV
├── static/
│   ├── index.html              # Antarmuka SPA multi-peran (bebas inline script/style)
│   ├── css/styles.css          # Design system, responsivitas, animasi, reduced-motion
│   ├── fonts/                  # Plus Jakarta Sans (.woff2 self-hosted)
│   └── js/
│       ├── api.js              # Fetch wrapper + header X-CSRF-Token & upload multipart
│       ├── app.js              # Auth, toast, dialog, micro-interactions, notifikasi header
│       ├── buyer.js            # Alur Pembeli & katalog publik
│       ├── seller.js           # Alur Penjual UMKM
│       └── admin.js            # Alur Admin Platform
└── tests/
    └── integration_tests.rs    # Integration test end-to-end (auth, RBAC, upload, checkout, 5 fitur baru)
```

---

## Ringkasan Skema Database

- `users`, `sessions`, `shops`
- `products`, `product_variants`, `qr_stock_logs`
- `cart_items`, `orders`, `order_items`, `payment_webhooks`
- `disputes_returns`, `audit_logs`
- `vouchers`, `wishlists`, `buyer_addresses`, `product_reviews`, `notifications`

---

## Peta Endpoint REST API

- **Sistem**: `GET /healthz`
- **Autentikasi (`/api/auth`)**: `GET /csrf`, `POST /register`, `POST /login`, `GET /me`, `POST /change-password`, `POST /logout`, `GET /options`, `GET /google`, `GET /google/callback`, `POST /reset`
- **Notifikasi (`/api/notifications`)**: `GET /`, `POST /read-all`, `PATCH /:id/read`
- **Upload (`/api/uploads`)**: `POST /`
- **Chat bantuan (`/api`)** mendukung `GET /support`, `POST /support`, dan `GET /support/inbox` khusus admin untuk daftar percakapan.
- **Publik & Pembeli (`/api`)**: `GET /products`, `GET /products/suggestions`, `GET /products/:id`, `GET /shops/:id`, `GET /wishlist`, `POST /wishlist/:product_id`, `GET|POST /addresses`, `DELETE /addresses/:id`, `POST /vouchers/validate`, `GET|POST /cart`, `PATCH|DELETE /cart/:item_id`, `POST /checkout`, `GET /orders`, `POST /orders/:id/confirm`, `GET|POST /returns`
- **Penjual (`/api/seller`)**: `GET /dashboard`, `PUT /shop`, `GET|POST /products`, `PUT|DELETE /products/:id`, `GET|POST /vouchers`, `DELETE /vouchers/:id`, `POST /stock/scan`, `GET /stock/logs`, `GET /orders`, `GET /orders/export`, `PATCH /orders/:id`, `GET /returns`, `PATCH /returns/:id`
- **Admin (`/api/admin`)**: `GET /health`, `GET /moderation`, `PATCH /shops/:id/verify`, `PATCH /products/:id/moderate`, `PATCH /disputes/:id/resolve`, `GET /payments`, `POST /payments/:webhook_id/reconcile`, `GET|POST /vouchers`, `DELETE /vouchers/:id`, `GET /orders/export`, `GET /stock-control`, `POST /stock-control/:product_id/lock`, `POST /stock-control/:product_id/sync`

---

## Cara Menjalankan di Lokal (Mode Super Ringan)

1. **Salin konfigurasi environment** (opsional untuk custom port / bootstrap admin awal):
   ```powershell
   Copy-Item .env.example .env
   ```
   Isi `SESSION_SECRET` (min. 32 karakter acak), serta `ADMIN_BOOTSTRAP_EMAIL` dan `ADMIN_BOOTSTRAP_PASSWORD` jika database masih kosong.

2. **Build binary rilis ramping & bersihkan folder `target/` otomatis**:
   ```powershell
   .\build-slim.ps1
   ```
   *(Tambahkan `-RunTests` untuk menjalankan `cargo test` terlebih dahulu.)*

3. **Jalankan server dari `dist\ambust.exe`**:
   ```powershell
   .\run-ambust.ps1
   ```
   Buka `http://127.0.0.1:3000` di browser. Cek status kesehatan server di `http://127.0.0.1:3000/healthz`.

Untuk deployment produksi ke **VPS (Docker + Caddy/Nginx HTTPS)**, **Fly.io**, atau **Railway**, lihat [DEPLOY.md](DEPLOY.md).
