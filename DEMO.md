# Ambust | Panduan demo dan pengujian

## Demo daring untuk peninjauan

[Buka Ambust](https://ambust-unpab.mr-p-0907.chatgpt.site/) atau langsung masuk melalui salah satu tautan berikut. Demo ini bebas dijelajahi tanpa urutan tugas dan tidak mengirim hasil observasi.

| Peran | Contoh kegiatan |
| --- | --- |
| [Pembeli](https://ambust-unpab.mr-p-0907.chatgpt.site/?peran=pembeli) | Cari produk, pilih varian, lalu coba pembayaran QR. |
| [Penjual](https://ambust-unpab.mr-p-0907.chatgpt.site/?peran=penjual) | Tambah produk dengan foto contoh dan perbarui stok. |
| [Admin](https://ambust-unpab.mr-p-0907.chatgpt.site/?peran=admin) | Tinjau verifikasi toko dan status transaksi. |

[Unduh QR akses demo](https://ambust-unpab.mr-p-0907.chatgpt.site/qr). QR pembayaran dibuat terpisah saat pembeli memilih **E-Wallet** dan melanjutkan checkout. Biarkan tab checkout terbuka, pindai dengan kamera HP, lalu buka tautan yang muncul. Jika menggunakan satu perangkat, pilih **Bayar di perangkat ini**. Setelah konfirmasi, kembali ke tab checkout untuk melihat pesanan. Kode berlaku 10 menit dan tidak memindahkan uang.

Gunakan data contoh. Pilih **Keluar** untuk berganti peran. Data demo di tab akan diatur ulang saat halaman dimuat kembali. Hasil pengujian pada laporan berasal dari tahap evaluasi sebelum demo bebas diterbitkan.

## Aplikasi Rust lokal

## Menjalankan demo lokal

Untuk paket Windows, ekstrak seluruh ZIP ke folder yang bisa ditulis, lalu klik dua kali **Mulai Ambust.cmd**. Biarkan terminal terbuka selama presentasi. Buka [Ambust di komputer ini](http://127.0.0.1:3100). Tekan Ctrl+C di terminal untuk menghentikan server.

Dari folder sumber, jalankan `cargo run --locked -- --demo`. Jika port 3100 terpakai, tentukan `$env:AMBUST_DEMO_PORT = "3101"` di PowerShell sebelum menjalankan perintah, lalu buka port tersebut.

Pilih **Masuk → Akun untuk uji coba**, lalu pilih peran dan tekan **Masuk**. Untuk mencoba beberapa peran bersamaan, gunakan profil atau peramban yang berbeda karena tab biasa berbagi sesi.

| Peran | Email demo | Contoh tugas |
| --- | --- | --- |
| Pembeli | pembeli@ambust.test | Beli produk, lacak paket, beri ulasan, dan ajukan retur |
| Penjual | penjual@ambust.test | Kelola MAD PIXELS, perbarui stok, dan kirim pesanan |
| Admin | admin@ambust.test | Verifikasi toko, cek pembayaran, audit stok, dan balas chat |

Kata sandi ketiga akun demo adalah `AmbustDemo26`. Untuk kode admin, buka **Kode Admin.cmd** dalam paket atau jalankan `cargo run --locked -- --demo --demo-otp` di terminal kedua dari folder proyek. Kode berganti setiap 30 detik dan hanya dapat digunakan sekali. Saat menjalankan demo, komputer yang sama berperan sebagai perangkat autentikator untuk pengujian.

Gunakan data fiktif selama presentasi. Mode ini terikat pada 127.0.0.1 dan memakai `data/ambust-demo.db` serta `data/demo-uploads`. Perubahan disimpan, tetapi sesi login berakhir saat server demo dimulai ulang. Untuk mengulang skenario dari awal, ekstrak paket ke folder kosong yang lain. Jangan publikasikan mode demo atau database contoh.

## Skenario sesuai Bab III dan IV

1. **Katalog dan varian.** Buka Elektronik, pilih Headphone Wireless Aura Pro, periksa tombol yang belum aktif, pilih Standar, dan tambahkan dua unit. Periksa angka keranjang. Coba kata kunci yang tidak ditemukan dan gunakan Atur ulang.
2. **Checkout.** Tambahkan satu Tote Bag Kanvas Olive dari toko lain. Masukkan alamat contoh minimal delapan karakter, pilih JNE Reguler, lalu tekan Pakai untuk kode `AMBUST50`. Harga awal ketiga unit Rp 1.097.000, ongkir dua toko Rp 30.000 dan diskon Rp 100.000. Total Rp 1.027.000 menghasilkan dua pesanan.
3. **Pengiriman.** Masuk sebagai penjual MAD PIXELS dan masukkan resi pada pesanan yang sudah dibayar. Buka riwayat pembeli. Halaman mengambil status dari server setiap 15 detik selama terbuka. Konfirmasi barang diterima hanya setelah dikirim. Beri nilai dan ulasan.
4. **Bantuan.** Buka Bantuan, kirim pesan, lalu masuk sebagai admin dan buka Chat pembeli untuk membalas. Chat mengambil 100 pesan terakhir setiap lima detik saat jendela aktif. Formulir retur tersedia untuk pembeli yang sudah masuk.
5. **Katalog toko.** Tambahkan barang dengan foto JPG, PNG, atau WebP maksimal 2 MB, harga, stok, judul SEO dan slug unik. Untuk memperbarui stok, pindai kode QR berisi teks SKU, misalnya `AMB-003`. Kamera memerlukan izin serta dukungan BarcodeDetector pada HTTPS atau localhost. Jika tidak tersedia, ketik SKU dan jumlah fisik.
6. **Admin.** Buka Perlu ditinjau, verifikasi Kriya Deli, rekonsiliasi transaksi simulasi AMB-DEMO-01 yang berstatus timeout, dan periksa selisih stok kamera. Samakan stok menetapkan target B2B sesuai jumlah B2C saat ini dan membuka kunci stok. Penangguhan pengguna mengakhiri sesi akun tersebut.

Pembayaran, penahanan dana, pengembalian dana, dan rekonsiliasi menggunakan status simulasi di SQLite. Resi dan status dikirim berasal dari penjual. Aplikasi belum terhubung ke jaringan kurir atau gateway pembayaran eksternal. Foto katalog dan banner demo merupakan ilustrasi produk buatan AI.

## Pengaturan instalasi biasa

Tanpa `--demo`, gunakan konfigurasi lingkungan proyek. Simpan cadangan database sebelum memulai versi baru. Migrasi 0004 menambah penyimpanan chat, kode pemulihan, akun Google, dan penanda langkah OTP. Database biasa tidak menerima akun dan produk demo.

- Untuk mengaktifkan 2FA pada akun admin yang sudah ada, jalankan `cargo run --locked -- --enable-2fa EMAIL_ADMIN` dengan konfigurasi database yang sama. Simpan kunci sekali tampil di aplikasi autentikator TOTP enam digit dengan periode 30 detik. Perintah ini menutup sesi admin.
- Setelah memverifikasi identitas pemilik akun, pengelola lokal dapat menerbitkan kode dengan `cargo run --locked -- --reset-code EMAIL_AKUN`. Sampaikan kode secara privat. Pengguna memilih **Lupa kata sandi?** Kode berlaku 15 menit. Reset berhasil mengakhiri semua sesi lama. Pengiriman email otomatis belum disediakan.
- Untuk login Google, atur `GOOGLE_CLIENT_ID` dan `GOOGLE_CLIENT_SECRET` khusus di server. Daftarkan URI pengalihan berupa nilai `APP_BASE_URL` diikuti `/api/auth/google/callback`. Gunakan alamat situs yang sama persis dengan konfigurasi. Tombol hanya muncul saat kedua variabel terisi. Google membuat akun pembeli terpisah dan tidak menautkan akun kata sandi secara otomatis.
- Jalankan `cargo test --locked` untuk memeriksa alur Rust. Validasi dengan responden, SUS, UEQ, dan SEQ masih perlu dilakukan secara terpisah.
