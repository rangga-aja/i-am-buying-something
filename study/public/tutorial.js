// Optional help. Highlight only, never click a control on behalf of the participant.
const guide=(()=>{
  const toggle=$('tutorial'), hint=$('hint');
  let used=false,on=false,last=null;
  function reset(){
    last?.classList.remove('guided');last=null;used=on=false;
    toggle.hidden=false;toggle.textContent='Tunjukkan caranya';toggle.setAttribute('aria-pressed','false');
    hint.hidden=true;
    $('outcome').options[1].disabled=false;
  }
  function next(d){
    const find=q=>[...d.querySelectorAll(q)].find(x=>x.getClientRects().length);
    const step=(q,t)=>[find(q),t];
    const tab=(q,name)=>find(q)?step(q,'Pilih '+name+'.'):step('#role-menu','Buka menu di bagian atas.');
    if(find('#login-submit-btn'))return step('#login-submit-btn',find('#login-otp')?'Kode sudah diisi. Tekan Masuk lagi.':'Akun sudah terisi. Tekan Masuk.');
    const task=code();
    if(task==='A1')return step('#admin-queue button','Tekan Pengajuan toko di bagian Perlu ditinjau.');
    if(task==='B2'){
      if(!find('[data-cat=Elektronik].active'))return step('[data-cat=Elektronik]','Pilih kategori Elektronik di bawah banner.');
      const max=find('#filter-max-price');
      if(!max)return step('#filter-toggle','Tekan Filter untuk membuka batas harga.');
      if(+max.value!==300000)return [max,'Isi Harga Maks dengan 300000 tanpa titik.'];
      return step('#apply-filter-btn','Tekan tombol untuk menerapkan filter.');
    }
    if(task==='B3'){
      if(!find('#pm-qty-input'))return step('.open-product-btn[data-id="demo-1"]','Ketuk nama Headphone Wireless Aura Pro.');
      if(!find('[data-char=Standar].active'))return step('[data-char=Standar]','Pilih varian Standar.');
      const qty=+find('#pm-qty-input').value;
      if(qty!==2)return qty<2?step('#pm-qty-plus','Tekan + hingga jumlahnya 2.'):step('#pm-qty-minus','Kurangi jumlah menjadi 2.');
      return step('#pm-add-cart-btn','Tekan Tambah ke Keranjang.');
    }
    if(task==='B4'){
      if(market.contentWindow.evalReadyForReceipt?.()){
        const resi=[...d.querySelectorAll('#buyer-orders-list strong')].find(x=>x.textContent.trim()==='AMB-728461');
        return [resi,'Catat resi yang disorot. Tekan Akhiri tugas, lalu ketik resinya.'];
      }
      if(find('#checkout-submit-btn'))return step('#checkout-submit-btn','Biarkan alamat contoh. Tekan tombol checkout di bawah total.');
      return step('#header-cart-btn','Buka keranjang di bagian atas.');
    }
    if(task==='P2'){
      const invalid=find('#seller-product-form [aria-invalid=true]');
      if(invalid)return [invalid,find('#sp-error')?.textContent||'Periksa isian ini.'];
      if(!find('#sp-name'))return step('[data-quick=products]','Buka pengelolaan produk dari ringkasan toko.');
      for(const [id,text] of [['name','Nama produk, misalnya Tas Kanvas.'],['sku','Isi kode unik, misalnya TAS-101.'],['price','Masukkan harga, misalnya 99000.'],['stock','Masukkan stok awal, misalnya 5.'],['meta-title','Isi Meta Title, misalnya Tas Kanvas Medan.'],['slug','Isi Slug URL, misalnya tas-kanvas-medan.']]){
        const field=find('#sp-'+id);
        if(!field)continue;
        if(!field.value.trim()||!field.validity.valid)return [field,text];
        if(d.activeElement===field)return [field,'Selesai mengetik? Ketuk di luar kolom untuk lanjut.'];
      }
      if(!d.querySelector('#sp-image-url').value)return step('#sample','Tekan Gunakan foto contoh.');
      return step('#sp-submit-btn','Simpan produk dengan tombol ini.');
    }
    if(task==='P3'){
      if(!find('#stock-sku-input'))return tab('[data-seller-tab=stock]','menu stok');
      if(find('#stock-sku-input').value.trim().toUpperCase()!=='AMB-003')return step('#stock-sku-input','Ketik AMB-003 di kolom SKU.');
      if(+find('#stock-new-qty').value!==10)return step('#stock-new-qty','Isi jumlah stok fisik dengan 10.');
      return step('#stock-submit-btn','Simpan stok dan lihat riwayatnya.');
    }
    if(task==='P4'){
      const field=find('.seller-resi-input');
      if(!field)return tab('[data-seller-tab=orders]','menu pesanan');
      if(field.value.trim()!=='AMBUST-9999')return [field,'Ketik AMBUST-9999 di kolom resi.'];
      return step('.seller-ship-btn','Tekan tombol kirim pesanan.');
    }
    const a={
      A2:['moderation','moderasi','.admin-verify-shop[data-id=baru]','Periksa Kriya Deli lalu tekan tombol verifikasi.'],
      A3:['payments','pembayaran','[data-act=retry_reconcile][data-id=event-demo]','Tekan Rekonsiliasi pada transaksi AMB-DEMO-01.'],
      A4:['stock','kontrol stok','.admin-sync-btn[data-id=demo-3]','Cari kamera lalu tekan Samakan stok.']
    }[task];
    if(a)return find(a[2])?step(a[2],a[3]):tab('[data-admin-tab='+a[0]+']',a[1]);
    return [null,'Tunggu sampai halaman akun terbuka.'];
  }
  function update(){
    if(!on||!active||$('response').open)return;
    const [el,text]=success?[$('finish'),'Target tercapai. Tekan Selesai di atas.']:next(market.contentDocument);
    if(last===el&&hint.textContent===text)return;
    last?.classList.remove('guided');last=el;
    hint.textContent=el?text:'Kembali ke halaman tugas untuk melihat sorotan berikutnya.';
    if(!el)return;
    el.classList.add('guided');
    if(!success)el.scrollIntoView({block:'center',inline:'center',behavior:'instant'});
  }
  toggle.onclick=()=>{
    if(!active)return;
    on=!on;used=true;
    toggle.textContent=on?'Tutup tutorial':'Lihat tutorial';
    toggle.setAttribute('aria-pressed',String(on));hint.hidden=!on;
    if(on){$('tip').hidden=true;$('info').setAttribute('aria-expanded','false');update()}
    else{last?.classList.remove('guided');last=null;}
  };
  setInterval(update,220);
  return {reset,used:()=>used};
})();
