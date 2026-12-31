const $=id=>document.getElementById(id);
const roles={
  pembeli:['B','Pembeli','Cari produk, belanja dan lacak paket','M3 4h2l3 12h11l2-9H6 M10 20a1 1 0 1 1-2 0 1 1 0 1 1 2 0 M19 20a1 1 0 1 1-2 0 1 1 0 1 1 2 0'],
  penjual:['P','Penjual','Kelola produk, stok dan pengiriman','M4 12v9h16v-9 M3 10l2-7h14l2 7a3 3 0 0 1-6 0 3 3 0 0 1-6 0 3 3 0 0 1-6 0 M9 21v-6h6v6'],
  admin:['A','Admin','Tinjau toko, transaksi dan stok','M12 2l8 3v6q0 7-8 11-8-4-8-11V5z M8 11l3 3 5-5']
};
const tasks={
  B1:['Masuk sebagai pembeli','Gunakan akun demo yang sudah terisi untuk masuk ke beranda pembeli.'],
  B2:['Temukan produk elektronik','Tampilkan kategori Elektronik dengan batas harga maksimum Rp300.000.'],
  B3:['Siapkan keranjang','Masukkan dua unit Headphone Wireless Aura Pro varian Standar ke keranjang.'],
  B4:['Buat pesanan dan cari resi','Pesan isi keranjang dengan alamat contoh. Temukan resi pesanan berstatus dikirim, lalu masukkan resi itu di Akhiri tugas.'],
  P1:['Buka ringkasan toko','Masuk sebagai penjual menggunakan akun yang terisi dan periksa ringkasan toko MAD PIXELS.'],
  P2:['Tambahkan produk','Isi nama produk, harga dan stok. Pilih Gunakan foto contoh lalu simpan. SKU dan data pencarian terisi otomatis.'],
  P3:['Cocokkan stok','Sesuaikan stok AMB-003 dengan jumlah fisik 10 unit. Gunakan input SKU manual dan periksa riwayat.'],
  P4:['Kirim pesanan','Kirim satu pesanan yang telah dibayar menggunakan resi contoh AMBUST-9999.'],
  A1:['Periksa peringatan','Masuk sebagai admin. Setelah kode simulasi terisi, lanjutkan masuk. Buka satu peringatan aktif di Perlu ditinjau.'],
  A2:['Tinjau toko baru','Periksa pengajuan Kriya Deli dan setujui toko tersebut jika sesuai.'],
  A3:['Periksa pembayaran','Rekonsiliasi transaksi simulasi AMB-DEMO-01 yang tertunda.'],
  A4:['Selaraskan stok','Periksa selisih stok Kamera Mirrorless Retro X1 pada dua kanal. Samakan jumlahnya dan pastikan kunci stok terbuka.']
};
const query=new URLSearchParams(location.search).get('peran');
let choice=Object.hasOwn(roles,query)?query:'pembeli';
const key='ambust-study-v1';
let s=JSON.parse(sessionStorage.getItem(key)||'null'), active=false, started=0, ended=0, paused=0, success=false;
const save=()=>sessionStorage.setItem(key,JSON.stringify(s));
const code=()=>roles[s.role][0]+s.n;
let feedbackStart=null;
const elapsed=()=>Math.round(((feedbackStart??performance.now())-started)/10)/100;
$('response').addEventListener('close',()=>{
  if(active&&feedbackStart!==null)started+=performance.now()-feedbackStart;
  feedbackStart=null;
});
const market=$('market');
const submit=$('submit');
let events={};
function countError(reason){
  if(active&&!success&&Object.hasOwn(Protocol.errors[code()],reason))
    events[reason]=(events[reason]||0)+1;
}
$('errors').onchange=()=>{
  const more=$('errors').value==='more';
  $('extra-errors').hidden=!more;
  $('exact-errors').disabled=!more;
};
const buttons=[...Object.entries(roles)].map(([role,[,name,desc,icon]])=>{
  const b=document.createElement('button');b.className='role';b.dataset.role=role;
  b.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="'+icon+'"/></svg><strong>'+name+'<small>'+desc+'</small></strong>';
  b.onclick=()=>{choice=role;highlight()};$('roles').append(b);return b;
});
function highlight(){buttons.forEach(b=>b.setAttribute('aria-pressed',String(choice===b.dataset.role)))}
highlight();
$('device').value=innerWidth<660?'HP':innerWidth<1050?'Tablet':'Komputer';
$('consent').onchange=()=>{$('next').disabled=!$('consent').checked};
$('next').onclick=()=>{
  if(!$('consent').checked)return;
  s={id:crypto.randomUUID(),role:choice,device:$('device').value,n:1,measurement:3};save();brief();
};
function reset(){
  if(s.pending||!confirm('Tutup sesi ini? Hasil yang sudah dikirim tetap tersimpan.'))return;
  sessionStorage.removeItem(key);location.replace(location.pathname+location.search);
}
function brief(){
  document.body.classList.add('active');
  $('select').hidden=true;$('brief').hidden=false;$('work').hidden=true;$('home').hidden=false;
  const role=roles[s.role][1];
  $('identity').textContent='Kode sesi · '+s.id;
  const panel=$('brief');
  if(s.pending){
    panel.innerHTML='<h2>Hasil belum terkirim</h2><p>Periksa koneksi lalu coba lagi. Jangan tutup tab ini sebelum berhasil.</p><button class="cta" id="retry">Kirim ulang</button>';
    $('retry').onclick=sync;
  }else if(s.n>4){
    panel.innerHTML='<p class="eyebrow">'+role+' · 4 dari 4</p><h2>Terima kasih!</h2><p>Semua hasil tugas sudah dikirim. Kamu boleh menutup tab ini. Simpan kode sesi jika ingin meminta penghapusan hasil.</p><p class="code">'+s.id+'</p><div class="actions"><a href="/card-sorting">Ikuti Card Sorting (opsional)</a></div><button id="reset" class="plain">Tutup sesi</button>';
  }else{
    const [title,text]=tasks[code()];
    panel.innerHTML='<p class="eyebrow">'+role+' · Tugas '+s.n+' dari 4</p><progress max="4" value="'+(s.n-1)+'"></progress><h2>'+title+'</h2><p class="task">'+text+'</p><p>'+(s.interrupted?'Tugas sebelumnya terputus dan belum dikirim. Mulai ulang tugas ini. ':s.n>1?'Hasil sebelumnya sudah dikirim. Kamu masuk otomatis ke akun demo. ':'Email dan kata sandi demo sudah disiapkan. ')+'Waktu dimulai saat Ambust siap. Tekan Selesai setelah memeriksa hasil tugas. Setiap tugas memakai data contoh terpisah. Bingung? Tekan Tunjukkan caranya untuk melihat sorotan. Penggunaan tutorial dihitung sebagai bantuan.</p><button class="cta" id="start">Mulai tugas <span>→</span></button><button class="plain" id="reset">Berhenti atau ganti peran</button>';
    $('start').onclick=start;
  }
  if($('reset'))$('reset').onclick=reset;
  window.scrollTo(0,0);
}
function start(){
  if(s.measurement!==3&&!confirm('Sesi diperbarui. Izinkan pencatatan otomatis jenis dan jumlah kesalahan untuk tugas berikutnya?'))return;
  s.measurement=3;events={};
  s.interrupted=true;save();active=false;success=false;ended=0;started=0;
  guide.reset();$('answer').reset();$('errors').onchange();$('notice').hidden=true;$('tip').hidden=false;$('info').setAttribute('aria-expanded','true');
  $('info').textContent=code()+' · Petunjuk';$('tip').textContent=tasks[code()][1];
  $('home').hidden=true;$('work').hidden=false;$('time').textContent='--:--';$('finish').textContent='Kembali';
  market.src='/ambust?t='+code();
}
$('info').onclick=()=>{$('tip').hidden=!$('tip').hidden;$('info').setAttribute('aria-expanded',String(!$('tip').hidden))};
addEventListener('message',e=>{
  if(e.origin!==location.origin||e.source!==market.contentWindow||!s||$('work').hidden)return;
  if(!e.data)return;
  if(e.data.task===code()&&typeof e.data.mistake==='string')countError(e.data.mistake);
  if(e.data.ready===code()&&!active){
    started=performance.now();s.stamp=new Date().toISOString();active=true;
    $('finish').textContent='Akhiri tugas';$('time').textContent='00:00';
  }
  if(e.data.offline){$('tip').textContent='Gagal memuat Ambust. Kembali dan coba lagi.';}
  if(active&&e.data.goal===code()&&!success){
    success=true;ended=elapsed();
    $('notice').hidden=false;$('notice').textContent='✓ Sasaran terdeteksi. Periksa hasil lalu tekan Selesai untuk menghentikan waktu.';
    $('tip').hidden=true;$('info').setAttribute('aria-expanded','false');$('finish').textContent='Selesai';
  }
});
setInterval(()=>{
  if(!active)return;
  const secs=Math.floor(elapsed());
  $('time').textContent=[Math.floor(secs/60),secs%60].map(n=>String(n).padStart(2,'0')).join(':');
},250);
$('finish').onclick=()=>{
  if(!active){market.src='about:blank';brief();return}
  feedbackStart=performance.now();
  paused=elapsed();
  const receipt=code()==='B4'&&market.contentWindow.evalReadyForReceipt?.();
  $('step').textContent=code()+' · '+roles[s.role][1];
  $('question').textContent=success?'Bagaimana tugas ini?':receipt?'Temukan nomor resi?':'Akhiri tanpa selesai?';
  $('explain').textContent=success?'Durasi tugas '+paused.toLocaleString('id')+' detik. Waktu mengisi tanggapan tidak dihitung.':receipt?'Masukkan resi untuk mengonfirmasi hasil, atau pilih Tidak selesai.':'Sasaran belum terdeteksi. Kamu bisa kembali atau kirim sebagai Tidak selesai.';
  $('receipt').hidden=!receipt;
  $('achieved').hidden=!success&&!receipt;
  $('outcome').disabled=$('achieved').hidden;
  if(guide.used()&&!$('achieved').hidden){
    $('outcome').options[1].disabled=true;
    $('outcome').value='Dengan bantuan';
    $('explain').textContent+=' Tutorial dibuka, jadi penyelesaian dicatat dengan bantuan.';
  }
  $('warning').textContent='';submit.disabled=false;
  submit.textContent=$('achieved').hidden?'Kirim sebagai tidak selesai':'Kirim hasil tugas';
  $('response').showModal();
};
$('resume').onclick=()=>$('response').close();
$('answer').onsubmit=e=>{
  e.preventDefault();
  const result=$('achieved').hidden?'Tidak selesai':$('outcome').value;
  if(!$('receipt').hidden&&result!=='Tidak selesai'&&$('tracking').value.trim().toUpperCase()!=='AMB-728461'){
    countError('receipt');
    $('warning').textContent='Resi belum cocok. Periksa kembali pesanan berstatus dikirim.';return;
  }
  const seconds=paused;
  if(seconds>86400){$('warning').textContent='Sesi lebih dari sehari. Muat ulang untuk mengulang tugas.';return;}
  submit.disabled=true;
  s.pending={tutorial:guide.used(),versi:'P14-web-3',jenis_otomatis:events,detik_target:success?ended:null,peserta:s.id,tugas:code(),perangkat:s.device,izin:true,mulai:s.stamp,detik:seconds,
    hasil:result,bukti:success||result!=='Tidak selesai',kesalahan:$('errors').value==='unknown'?null:Number($('errors').value==='more'?$('exact-errors').value:$('errors').value),catatan:$('comment').value.trim()};
  save();active=false;$('response').close();market.src='about:blank';brief();sync();
};
let saving=false;
async function sync(){
  if(saving||!s.pending)return;
  saving=true;$('retry').disabled=true;$('retry').textContent='Mengirim…';
  try{
    const res=await fetch('/api/observasi',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(s.pending),signal:AbortSignal.timeout(15000)});
    if(!res.ok||!(await res.json()).ok)throw Error();
    s.n++;delete s.pending;delete s.interrupted;save();
  }catch{}finally{saving=false;brief();}
}
addEventListener('online',()=>{if(s?.pending)sync()});
if(s){brief();if(s.pending)sync()}
