// Only included in the hosted sandbox. No payment provider or personal details.
async function demoPayment(query,method='GET'){
  const response=await fetch('/api/demo-payment?'+query,{method,cache:'no-store',signal:AbortSignal.timeout(8000)});
  if(!response.ok)throw Error(response.status===410?'QR tidak berlaku lagi. Buat QR baru dari keranjang.':'Koneksi terputus. Silakan coba lagi.');
  return response.json();
}
const rupiah=value=>new Intl.NumberFormat('id-ID',{style:'currency',currency:'IDR',maximumFractionDigits:0}).format(value);

async function scanPayment(){
  const id=location.hash.slice(1);
  const set=(key,value)=>document.getElementById('pay-'+key).textContent=value;
  try{
    if(!/^[a-f0-9-]{36}$/.test(id))throw Error('Pindai QR dari halaman checkout Ambust.');
    const {amount,paid}=await demoPayment('id='+id,'POST');
    if(!paid)throw Error('Pindai ulang kode di keranjang.');
    set('icon','✓');set('status','Pembayaran berhasil');set('value',rupiah(amount));
    set('info','Kembali ke tab checkout untuk melihat pesananmu.');
  }catch(e){
    set('icon','!');set('status','Pembayaran belum terkonfirmasi');set('info',e.message);
  }
}
if(location.pathname==='/bayar')scanPayment();

async function waitForDemoPayment(amount){
  const {id}=await demoPayment('amount='+amount,'POST');
  const link=location.origin+'/bayar#'+id;
  const qr=qrcode(0,'M');
  qr.addData(link);qr.make();
  const modal=document.createElement('dialog');
  modal.className='pay-card';
  modal.setAttribute('aria-labelledby','pay-title');
  modal.innerHTML='<small>SIMULASI AMBUST</small><h2 id="pay-title">Pindai untuk membayar</h2><strong></strong><div class="pay-qr"></div><p>Pindai dengan kamera HP dan buka tautannya. QR berlaku 10 menit. Tidak ada uang yang ditransfer.</p><a target="_blank" rel="noopener">Bayar di perangkat ini</a><button type="button">Kembali ke keranjang</button>';
  modal.querySelector('strong').textContent=rupiah(amount);
  modal.querySelector('a').href=link;
  modal.querySelector('.pay-qr').innerHTML=qr.createSvgTag({cellSize:5,margin:20,scalable:true});
  document.body.append(modal);
  modal.querySelector('button').onclick=()=>modal.close();
  try{
    modal.showModal();
    let failures=0;
    while(modal.open){
      await new Promise(resolve=>setTimeout(resolve,1500));
      if(!modal.open)break;
      try{
        const status=await demoPayment('id='+id);
        if(status.paid&&modal.open)return;
        failures=0;
      }catch(e){
        if(++failures>=3||e.message.includes('berlaku'))throw e;
      }
    }
    throw Error('Checkout dibatalkan. Keranjang tetap tersimpan.');
  }finally{modal.close();modal.remove();}
}
