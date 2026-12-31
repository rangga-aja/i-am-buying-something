// Shared by the browser and Worker. Keep published identifiers stable.
const Protocol = (() => {
  const cards = {
    search:'Cari produk', favorites:'Favorit', cart:'Keranjang', checkout:'Checkout',
    history:'Riwayat pesanan', tracking:'Lacak paket', returns:'Ajukan retur',
    profile:'Profil saya', address:'Alamat pengiriman', help:'Pusat bantuan',
    catalog:'Tambah produk', stock:'Kelola stok'
  };
  const groups = {
    shopping:'Belanja', orders:'Pesanan', account:'Akun', seller:'Toko saya',
    support:'Bantuan', unsure:'Belum yakin'
  };
  // Only count explicit actions with a verifiable error. Never send entered values.
  const errors = {
    B1:{login:'Akun ditolak'},
    B2:{filter:'Batas harga tidak sesuai',invalid:'Nilai filter tidak valid'},
    B3:{variant:'Produk atau varian tidak sesuai',quantity:'Jumlah akhir tidak sesuai',stock:'Stok tidak cukup'},
    B4:{address:'Alamat tidak valid',voucher:'Voucher tidak berlaku atau belum diterapkan',receipt:'Resi tidak sesuai'},
    P1:{login:'Akun ditolak'},
    P2:{name:'Nama produk tidak valid',sku:'Kode produk tidak valid',price:'Harga tidak valid',
        inventory:'Stok awal tidak valid',photo:'Foto belum dipilih atau ditolak',seo:'Judul atau slug tidak valid',
        duplicate:'SKU atau slug duplikat',variant:'Varian tidak valid'},
    P3:{sku:'SKU tidak sesuai',inventory:'Jumlah stok tidak sesuai'},
    P4:{receipt:'Resi tidak sesuai'},
    A1:{login:'Akun atau kode ditolak'},
    A2:{shop:'Tindakan verifikasi tidak sesuai'},
    A3:{payment:'Tindakan rekonsiliasi tidak sesuai'},
    A4:{stock:'Produk atau tindakan stok tidak sesuai'}
  };
  function validSorting(answers){
    return answers!==null && typeof answers==='object' && !Array.isArray(answers) &&
      Object.keys(answers).length===Object.keys(cards).length &&
      Object.keys(cards).every(k=>typeof answers[k]==='string'&&Object.hasOwn(groups,answers[k]));
  }
  function counts(task,events){
    if(!Object.hasOwn(errors,task)||!events||typeof events!=='object'||Array.isArray(events)) return null;
    const out={};
    for(const [code,value] of Object.entries(events)){
      if(!Object.hasOwn(errors[task],code)||!Number.isSafeInteger(value)||value<1||value>1000000)return null;
      out[code]=value;
    }
    return out;
  }
  function rate(rows){
    const measured=rows.filter(r=>r.versi==='P14-web-3'&&Number.isInteger(r.kesalahan_otomatis));
    const failures=measured.filter(r=>r.kesalahan_otomatis>0).length;
    const n=measured.length;
    return {n,failures,events:measured.reduce((a,x)=>a+x.kesalahan_otomatis,0),
      label:n?(100*failures/n).toLocaleString('id-ID',{maximumFractionDigits:2})+'%':'—'};
  }
  return {cards,groups,errors,validSorting,counts,rate};
})();
