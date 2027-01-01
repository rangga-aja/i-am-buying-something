# Demo daring Ambust

[Buka Ambust](https://ambust-unpab.mr-p-0907.chatgpt.site/) dan pilih Pembeli, Penjual, atau Admin. Gunakan Keluar untuk berganti peran. Setiap sesi berjalan di tab browser dengan data contoh. Tidak ada tugas wajib atau pencatatan observasi baru dalam demo.

Untuk membayar, pilih E-Wallet saat checkout. Pindai QR dengan kamera HP lalu buka tautannya, atau pilih **Bayar di perangkat ini**. Kembali ke tab checkout untuk melihat pesanan. QR berlaku sepuluh menit. Simulasi ini tidak menggunakan layanan keuangan. Server demo menyimpan ID acak, nominal, batas waktu, dan status konfirmasi. Entri kedaluwarsa dibersihkan saat QR baru dibuat.

[Unduh QR per peran](https://ambust-unpab.mr-p-0907.chatgpt.site/qr). Untuk menjalankan versi demo lokal, gunakan Node.js 24 atau lebih baru dan jalankan `node study/preview.mjs` dari direktori proyek. Untuk pemindaian lintas perangkat, gunakan situs publik.

## Card Sorting (P5)

Bagikan [Card Sorting](https://ambust-unpab.mr-p-0907.chatgpt.site/card-sorting) untuk menguji pengelompokan menu. Setiap peserta mengelompokkan 12 kartu acak ke lima kategori yang sudah ditentukan atau memilih **Belum yakin**. Peserta bisa meninjau dan mengubah pilihan sebelum mengirim. Kode sesi dan tabel penyimpanan terpisah dari uji tugas. Buka tab **Card Sorting** pada rekap privat untuk melihat matriks, mengekspor CSV atau JSON, dan menghapus sesi sesuai permintaan. Jumlah sesi tidak menunjukkan jumlah individu unik.

## Membaca dan menghapus hasil

Buka **Ambust_Hasil_Privat.html** di komputer pemilik akses, lalu tekan **Buka hasil dan unduh CSV**. Akses dikelola dengan kunci acak dalam file lokal. Jangan membagikan file, alamat tujuan tombol, atau hasil peserta. Simpan cadangan kunci secara privat. Tekan **Kunci rekap** setelah selesai. Akun admin marketplace hanya untuk simulasi.

Pilih **Muat ulang**, unduh CSV atau JSON, lalu pisahkan sesi yang terputus atau diulang sesuai protokol kelompok. Untuk permintaan penghapusan, cocokkan kode sesi lengkap dan gunakan **Hapus sesi**. Periksa juga salinan ekspor yang sudah diunduh. Hasil tersimpan sampai dihapus oleh pengelola.

- Durasi dimulai setelah layar tugas siap. Versi P14-web-2 dan P14-web-3 berhenti saat tombol Selesai atau Akhiri tugas ditekan. Waktu dalam formulir dikecualikan. Kolom detik_target mencatat waktu deteksi otomatis bila ada. B4 memerlukan verifikasi resi khusus. Versi P14-web-1 berhenti otomatis pada target atau saat konfirmasi resi B4. Rerata waktu ditampilkan per versi. Berpindah tab tetap dihitung. Waktu mengetik kredensial tidak diukur.
- Kolom bukti menunjukkan pencapaian yang dideteksi antarmuka. Konfirmasi hasil, bantuan, kolom kesalahan manual dan komentar berasal dari peserta. Kolom kesalahan kosong berarti jumlah tidak dilaporkan atau peserta tidak yakin. Penilaian mandiri ini tidak menyediakan observasi langsung atau rekaman.
- Mulai P14-web-3, Error Rate = jumlah percobaan terkirim dengan setidaknya satu kesalahan otomatis dibagi seluruh percobaan terkirim dengan pengukuran otomatis, dikali 100%. Beberapa kesalahan pada satu percobaan menambah jumlah kejadian, tetapi percobaannya dihitung sekali. Versi lama tidak masuk penyebut. Lihat kolom jenis_otomatis dan kesalahan_otomatis pada ekspor. Hanya tindakan yang bisa diverifikasi oleh aplikasi yang dihitung, misalnya filter yang salah, resi yang keliru, atau validasi formulir gagal. Klik acak, penggunaan petunjuk, dan kegagalan menyelesaikan tugas tidak otomatis dihitung sebagai kesalahan.
- Penyebut tingkat penyelesaian hanya percobaan terkirim untuk tugas itu. Sesi yang ditinggalkan sebelum pengiriman tidak terhitung. Rerata durasi memakai tugas selesai saja. Laporan memisahkan mandiri dan dibantu. Jangan gabungkan jumlah sesi dengan responden kuesioner lama.

## Pemeliharaan

Aplikasi utama tetap memakai Rust, Axum dan SQLite. Untuk prototipe publik, `study/build.mjs` menggabungkan aset `static/` dengan adapter simulasi di `study/public/js/api.js` serta contoh keluaran demo Rust di `study/fixtures.json`. Perubahan produk, foto, pesanan dan login hanya hidup selama tugas. Fitur di luar 12 tugas terbatas. Uji ini tidak menilai kinerja server Rust, pembayaran riil, keamanan login atau interaksi lintas akun.

Di akar repositori, jalankan `node study/preview.mjs` dengan Node.js yang mendukung `node:sqlite`. Buka http://127.0.0.1:3284. Rekap lokal memakai SQLite dalam memori dan hilang saat proses berhenti. Jalankan `node --test tests/study.test.mjs` untuk validasi penyimpanan lokal.

Publikasi situs terpisah dari push GitHub. Gunakan direktori host khusus berisi `static/`, `study/`, `drizzle/` serta manifes hosting dengan binding D1 bernama `DB`. Jalankan `node study/build.mjs` di sana. Migrasi 0001_card_sorts.sql menambahkan tabel card_sorts tanpa mengubah observations. Pertahankan binding DB yang sama saat menerbitkan pembaruan. Jangan jalankan build hosting di atas direktori rilis Rust. Hanya digest kunci berada di `study/owner.sha256`. Pembuatan akses untuk instalasi baru memakai `node study/create-access.mjs https://alamat-situs` di salinan terpisah tanpa digest lama. Jangan mengganti digest situs aktif tanpa menyiapkan kunci baru dan menerbitkan ulang.
