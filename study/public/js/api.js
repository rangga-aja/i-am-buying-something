// Hosted sandbox only. Production Rust endpoints are not used here.
const Study = (() => {
  let signed=null,data;
  const messages=[];
  function reject(msg){throw Error(msg)}
  const now = () => new Date().toISOString();
  const ready = fetch('/fixtures.json').then(r => r.json()).then(seed => {
    data = seed;
    const sent=structuredClone(data['/orders'].orders[0]);
    Object.assign(sent.order,{id:'sent',order_code:'AMB-KIRIM-02',order_status:'dikirim',tracking_number:'AMB-728461',payment_status:'paid'});
    data['/orders'].orders.unshift(sent);
    const paid=structuredClone(sent);
    Object.assign(paid.order,{id:'paid',order_code:'AMB-LUNAS-03',order_status:'diproses',tracking_number:null});
    data['/seller/orders'].orders.unshift({...paid,buyer_name:data.pembeli.name});
    data['/seller/dashboard'].new_orders=1;
  });

  function products(q) {
    const catalog=data['/products'];
    const max=Number(q.max_price||Infinity);
    const items=catalog.products.filter(p=>
      (!q.category||p.category===q.category)&&(!q.city||p.shop_city===q.city)&&
      p.rating>=Number(q.min_rating||0)&&p.price>=Number(q.min_price||0)&&p.price<=max&&
      [p.name,p.category,p.shop_name,p.description].join(' ').toLowerCase().includes((q.q||'').toLowerCase()));
    if(q.sort==='price_asc')items.sort((a,b)=>a.price-b.price);
    if(q.sort==='price_desc')items.sort((a,b)=>b.price-a.price);
    if(q.sort==='newest')items.reverse();
    return {...catalog,products:items,total:items.length};
  }
  function updateCart(){
    const c=data['/cart'];
    c.total_items=c.items.reduce((n,i)=>n+i.quantity,0);
    c.subtotal=c.items.reduce((n,i)=>n+i.quantity*i.unit_price,0);
    return c;
  }
  function addCart(b){
    const {product:p,variants}=data['/products/'+b.product_id];
    const v=variants.find(x=>x.id===b.variant_id);
    const items=data['/cart'].items;
    const previous=items.find(i=>i.product_id===p.id&&i.variant_id===b.variant_id);
    if(variants.length&&!v)reject('Pilih varian dahulu.','variant');
    if((previous?.quantity||0)+b.quantity>(v?.stock??p.stock))reject('Stok tidak cukup.','stock');

    if(previous)previous.quantity+=b.quantity;
    else items.push({...b,id:crypto.randomUUID(),product_name:p.name,shop_id:p.shop_id,shop_name:p.shop_name,shop_city:p.shop_city,
      available_stock:v?.stock??p.stock,character_option:v?.character_option,side_option:v?.side_option,
      image_url:JSON.parse(p.images_json)[0],unit_price:p.price+(v?.price_delta||0)});
    return updateCart();
  }
  async function checkout(b){
    const cart=data['/cart'];
    if(!cart.items.length||b.shipping_address.length<8)reject('Isi alamat contoh minimal delapan karakter.','address');
    const discount=b.voucher_code?Math.min(100000,Math.floor(cart.subtotal/2)):0;
    const shipping=b.shipping_cost*new Set(cart.items.map(i=>i.shop_id)).size;
    const total=cart.subtotal+shipping-discount;
    if(b.payment_method==='E-Wallet')await waitForDemoPayment(total);
    const order={...b,id:crypto.randomUUID(),order_code:'AMB-DEMO-'+String(Date.now()).slice(-5),created_at:now(),payment_status:'paid',
      escrow_status:'held',order_status:'diproses',shipping_cost:shipping,subtotal:cart.subtotal,
      discount_amount:discount,total_amount:cart.subtotal+shipping-discount};
    data['/orders'].orders.unshift({order,shop_name:cart.items[0].shop_name,items:cart.items.map(i=>({...i,variant_label:i.character_option||''}))});
    cart.items=[];updateCart();
    return {message:b.payment_method==='E-Wallet'?'Pembayaran berhasil. Pesanan demo sedang diproses.':'Pesanan simulasi dibuat.'};
  }
  function seller(method,path,b){
    const list=data['/seller/products'].products;
    if(path==='/seller/products'||path.startsWith('/seller/products/')){
      const old=list.find(x=>x.id===path.split('/')[3]);
      if(method==='DELETE'&&old){
        list.splice(list.indexOf(old),1);
        data['/seller/dashboard'].total_products=list.length;
        return {message:'Produk dihapus dari demo.'};
      }
      if(!b.image_url)reject('Pilih foto produk atau gunakan foto contoh.');
      if(!b.name||!b.sku||!b.meta_title||!b.slug||b.price<=0||b.stock<0)reject('Lengkapi informasi produk, harga, stok, dan metadata.');
      b.sku=b.sku.toUpperCase();
      if(list.some(x=>x!==old&&x.sku.toUpperCase()===b.sku))reject('SKU sudah digunakan. Pilih kode lain.');
      if(list.some(x=>x!==old&&x.slug===b.slug))reject('Slug sudah digunakan. Ubah alamat produk.');
      const entry={...b,images_json:JSON.stringify([b.image_url]),status:'active',specs_json:'[]',stock:b.stock,b2b_stock_expected:b.stock};
      if(old)Object.assign(old,entry);
      else {
        list.unshift({...entry,id:crypto.randomUUID(),created_at:now(),sold_count:0,rating:0});
        data['/seller/dashboard'].total_products++;
      }
      return {message:'Produk tersimpan di sesi demo.'};
    }
    if(path==='/seller/stock/scan'){
      const p=list.find(x=>x.sku.toUpperCase()===b.sku.toUpperCase());
      if(!p)reject('SKU tidak ditemukan. Periksa daftar produk.','sku');
      if(!Number.isInteger(b.new_stock)||b.new_stock<0)reject('Periksa jumlah stok.','inventory');
      data['/seller/stock/logs'].logs.unshift({...b,sku_scanned:p.sku,product_name:p.name,previous_stock:p.stock,
        b2b_discrepancy:Math.abs(b.new_stock-p.b2b_stock_expected),created_at:now()});
      p.stock=b.new_stock;
      return {message:'Stok diperbarui.'};
    }
    if(path==='/seller/shop'){
      Object.assign(data['/seller/dashboard'].shop,b);
      Object.assign(data['/seller/products'].shop,b);
      Object.assign(data.penjual.shop,b);
      return {message:'Profil toko disimpan.'};
    }
    if(path.startsWith('/seller/orders/')){
      const o=data['/seller/orders'].orders.find(i=>i.order.id===path.split('/')[3])?.order;
      if(!o)reject('Pesanan tidak ditemukan.');
      if(b.action==='ship'){
        if(!b.tracking_number)reject('Isi nomor resi.');
        o.tracking_number=b.tracking_number;o.order_status='dikirim';
      }else o.order_status='dibatalkan';
      data['/seller/dashboard'].new_orders=data['/seller/orders'].orders.filter(i=>i.order.order_status==='diproses').length;
      return {message:'Pesanan diperbarui.'};
    }
    if(path.startsWith('/seller/returns/')){
      const r=data['/seller/returns'].returns.find(x=>x.id===path.split('/')[3]);
      if(r)r.status=b.action==='approve_refund'?'refunded':'escalated';
      return {message:'Status retur diperbarui.'};
    }
  }
  function admin(path,b){
    const queue=data['/admin/health'].queue;
    const [,,group,id,action]=path.split('/');
    const entry=data['/admin/moderation'][group]?.find(x=>x.id===id);
    if(entry){
      if(group==='users')entry.active=b.active;
      if(group==='shops'){entry.verification_status=b.status;queue.shops=0;}
      if(group==='products')entry.status=b.action==='restore'?'active':'inactive';
      if(group==='disputes'){entry.status='resolved';entry.resolution=b.resolution;}
      return {message:'Perubahan disimpan.'};
    }
    if(group==='payments'&&action==='reconcile'){
      const p=data['/admin/payments'];
      const event=p.webhooks.find(x=>x.id===id);
      if(!event)reject('Transaksi tidak ditemukan.');
      event.status='reconciled';event.retry_count++;
      const order=p.orders.find(o=>o.id===event.order_id)||p.orders[0];
      if(b.action==='cancel_fraud')order.order_status='dibatalkan';
      else if(b.action==='hold_escrow')order.escrow_status='held';
      else Object.assign(order,{payment_status:'paid',order_status:'diproses'});
      queue.payments=0;return {message:'Rekonsiliasi selesai.'};
    }
    if(group==='stock-control'){
      const p=data['/admin/stock-control'].products.find(x=>x.id===id);
      if(!p)reject('Produk tidak ditemukan.');
      if(action==='lock')p.is_locked_oversell=1;
      else {p.b2b_stock_expected=p.stock;p.is_locked_oversell=0;queue.stock=0;}
      return {message:'Status stok diperbarui.'};
    }
  }
  async function request(method,url,b={}){
    await ready;
    const [path,query]=url.split('?');
    if(path==='/auth/options')return {google:false,demo:true,promo:true};
    if(path==='/auth/me')return signed?data[signed]:reject('Masuk dengan akun demo.');
    if(path==='/auth/login'){
      const selected=['pembeli','penjual','admin'].find(r=>data[r].email===b.email);
      if(!selected||b.password!=='AmbustDemo26')reject('Pilih akun demo Pembeli, Penjual, atau Admin.','login');
      signed=selected;return {user:data[signed]};
    }
    if(path==='/auth/logout'){signed=null;return {};}
    if(path==='/notifications')return {notifications:[],unread_count:0};
    if(path==='/products')return products(Object.fromEntries(new URLSearchParams(query)));
    if(method==='GET'&&Object.hasOwn(data,path))return structuredClone(data[path]);
    if(path==='/cart'&&method==='POST')return addCart(b);
    if(path.startsWith('/cart/')){
      const c=data['/cart'], id=path.split('/')[2];
      if(method==='DELETE')c.items=c.items.filter(i=>i.id!==id);
      else c.items.find(i=>i.id===id).quantity=b.quantity;
      return updateCart();
    }
    if(path==='/checkout')return checkout(b);
    if(path==='/vouchers/validate'){
      if(b.code?.toUpperCase()!=='AMBUST50')reject('Kode demo tidak berlaku.','voucher');
      return {code:'AMBUST50',discount_amount:Math.min(100000,Math.floor(b.subtotal/2)),message:'Voucher digunakan.'};
    }
    if(path.startsWith('/wishlist/')){
      const w=data['/wishlist'], id=path.split('/')[2],add=!w.product_ids.includes(id);
      w.product_ids=add?[...w.product_ids,id]:w.product_ids.filter(x=>x!==id);
      w.items=w.product_ids.map(x=>data['/products/'+x].product);w.count=w.items.length;
      return {...w,wishlisted:add,message:add?'Ditambahkan ke favorit.':'Dihapus dari favorit.'};
    }
    const id=path.split('/')[2];
    const saved={message:'Perubahan disimpan di sesi demo.'};
    if(path==='/support/inbox')return [data.pembeli];
    if(path==='/support'){
      if(method==='GET')return messages.map(m=>({...m,mine:m.from===signed}));
      messages.push({id:messages.length+1,body:b.text,at:now(),from:signed});
      return saved;
    }
    if(path==='/notifications/read-all')return saved;
    if(path==='/addresses'||path.startsWith('/addresses/')){
      const a=data['/addresses'];
      if(method==='DELETE')a.addresses=a.addresses.filter(x=>x.id!==id);
      else{
        if(b.is_default)a.addresses.forEach(x=>x.is_default=false);
        a.addresses.unshift({...b,id:crypto.randomUUID()});
      }
      return saved;
    }
    if(path==='/returns'){
      data['/returns'].returns.unshift({...b,id:crypto.randomUUID(),status:'Diajukan',created_at:now()});
      return saved;
    }
    if(path.startsWith('/orders/')&&path.endsWith('/confirm')){
      const o=data['/orders'].orders.find(i=>i.order.id===id)?.order;
      if(!o||o.order_status!=='dikirim')reject('Pesanan belum dikirim.');
      Object.assign(o,b,{order_status:'selesai',escrow_status:'released'});
      return {message:'Pesanan diterima. Terima kasih atas ulasanmu.'};
    }
    if(/^\/(seller|admin)\/vouchers(\/|$)/.test(path)){
      const v=data[path.split('/').slice(0,3).join('/')];
      if(method==='DELETE')v.vouchers=v.vouchers.filter(x=>x.id!==path.split('/')[3]);
      else{
        if(v.vouchers.some(x=>x.code===b.code))reject('Kode sudah digunakan.');
        v.vouchers.unshift({...b,id:crypto.randomUUID(),active:true,used_count:0});
      }
      return saved;
    }
    const response=signed==='penjual'?seller(method,path,b):signed==='admin'?admin(path,b):undefined;
    return response||reject('Tidak dapat memproses tindakan ini. Periksa kembali pilihanmu.');
  }
  return {ready,request};
})();
const AmbustAPI={
  setCsrfToken(){},clearCsrf(){},
  get:p=>Study.request('GET',p),post:(p,b)=>Study.request('POST',p,b),
  put:(p,b)=>Study.request('PUT',p,b),patch:(p,b)=>Study.request('PATCH',p,b),del:p=>Study.request('DELETE',p),
  uploadFile:async file=>{
    if(!['image/jpeg','image/webp','image/png'].includes(file.type)||file.size>2097152)throw Error('Pilih foto JPG, PNG atau WebP maksimal 2 MB.');
    return {url:URL.createObjectURL(file),size:file.size};
  }
};
