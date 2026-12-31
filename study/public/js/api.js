// Browser-only business data for each usability task. Never used by the Rust server.
const Study = (() => {
  const task = new URLSearchParams(location.search).get('t') || '';
  const role = { B:'pembeli', P:'penjual', A:'admin' }[task[0]];
  const first = task.endsWith('1');
  let signed = first ? null : role;
  const user = () => signed;
  let data, checkedOut = false;
  function goal(code) {
    if (task === code && parent !== window) parent.postMessage({goal:code}, location.origin);
  }
  function mistake(reason) {
    if(task&&reason&&window!==parent)parent.postMessage({task,mistake:reason},location.origin);
  }
  function reject(msg,reason) { mistake(reason);throw new Error(msg); }
  const now = () => new Date().toISOString();
  const ready = fetch('/fixtures.json').then(r => r.json()).then(seed => {
    data = seed;
    // Independent initial states let later tasks proceed even after a skipped task.
    const sent=structuredClone(data['/orders'].orders[0]);
    Object.assign(sent.order,{id:'sent',order_code:'AMB-KIRIM-02',order_status:'dikirim',tracking_number:'AMB-728461',payment_status:'paid'});
    data['/orders'].orders.unshift(sent);
    const paid=structuredClone(sent);
    Object.assign(paid.order,{id:'paid',order_code:'AMB-LUNAS-03',order_status:'diproses',tracking_number:null});
    data['/seller/orders'].orders.unshift({...paid,buyer_name:data.pembeli.name});
    data['/seller/dashboard'].new_orders=1;
    if(task==='B4')addCart({product_id:'demo-1',variant_id:'AMB-001-0',quantity:2});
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
    if(q.category==='Elektronik'&&max===300000&&items.some(p=>p.id==='demo-5'))goal('B2');
    return {...catalog,products:items,total:items.length};
  }
  function updateCart(){
    const c=data['/cart'];
    c.total_items=c.items.reduce((n,i)=>n+i.quantity,0);
    c.subtotal=c.items.reduce((n,i)=>n+i.quantity*i.unit_price,0);
    if(c.items.some(i=>i.product_id==='demo-1'&&i.variant_id==='AMB-001-0'&&i.quantity===2))goal('B3');
    return c;
  }
  function addCart(b){
    const {product:p,variants}=data['/products/'+b.product_id];
    const v=variants.find(x=>x.id===b.variant_id);
    const items=data['/cart'].items;
    const previous=items.find(i=>i.product_id===p.id&&i.variant_id===b.variant_id);
    if(variants.length&&!v)reject('Pilih varian dahulu.','variant');
    if((previous?.quantity||0)+b.quantity>(v?.stock??p.stock))reject('Stok tidak cukup.','stock');
    if(task==='B3'){
      if(p.id!=='demo-1'||b.variant_id!=='AMB-001-0')mistake('variant');
      else if((previous?.quantity||0)+b.quantity>2)mistake('quantity');
    }
    if(previous)previous.quantity+=b.quantity;
    else items.push({...b,id:crypto.randomUUID(),product_name:p.name,shop_id:p.shop_id,shop_name:p.shop_name,shop_city:p.shop_city,
      available_stock:v?.stock??p.stock,character_option:v?.character_option,side_option:v?.side_option,
      image_url:JSON.parse(p.images_json)[0],unit_price:p.price+(v?.price_delta||0)});
    return updateCart();
  }
  function checkout(b){
    const cart=data['/cart'];
    if(!cart.items.length||b.shipping_address.length<8)reject('Isi alamat contoh minimal delapan karakter.','address');
    const discount=b.voucher_code?Math.min(100000,Math.floor(cart.subtotal/2)):0;
    const shipping=b.shipping_cost*new Set(cart.items.map(i=>i.shop_id)).size;
    const order={...b,id:crypto.randomUUID(),order_code:'AMB-UJI-'+String(Date.now()).slice(-5),created_at:now(),payment_status:'paid',
      escrow_status:'held',order_status:'diproses',shipping_cost:shipping,subtotal:cart.subtotal,
      discount_amount:discount,total_amount:cart.subtotal+shipping-discount};
    data['/orders'].orders.unshift({order,shop_name:cart.items[0].shop_name,items:cart.items.map(i=>({...i,variant_label:i.character_option||''}))});
    cart.items=[];updateCart();checkedOut=true;
    return {message:'Pesanan simulasi dibuat.'};
  }
  function seller(method,path,b){
    const list=data['/seller/products'].products;
    if(path==='/seller/products'||path.startsWith('/seller/products/')){
      const old=list.find(x=>x.id===path.split('/')[3]);
      if(!b.image_url)reject('Pilih foto produk atau gunakan foto contoh.');
      if(!b.name||!b.sku||!b.meta_title||!b.slug||b.price<=0||b.stock<0)reject('Lengkapi informasi produk, harga, stok, dan metadata.');
      b.sku=b.sku.toUpperCase();
      if(list.some(x=>x!==old&&x.sku.toUpperCase()===b.sku))reject('SKU sudah digunakan. Pilih kode lain.');
      if(list.some(x=>x!==old&&x.slug===b.slug))reject('Slug sudah digunakan. Ubah alamat produk.');
      const entry={...b,images_json:JSON.stringify([b.image_url]),status:'active',specs_json:'[]',stock:b.stock,b2b_stock_expected:b.stock};
      if(old)Object.assign(old,entry);
      else {
        list.unshift({...entry,id:crypto.randomUUID(),created_at:now(),sold_count:0,rating:0});
        data['/seller/dashboard'].total_products++;goal('P2');
      }
      return {message:'Produk tersimpan di sesi demo.'};
    }
    if(path==='/seller/stock/scan'){
      const p=list.find(x=>x.sku.toUpperCase()===b.sku.toUpperCase());
      if(!p||(task==='P3'&&p.sku!=='AMB-003'))reject('Periksa kembali kode SKU pada petunjuk.','sku');
      if(task==='P3'&&b.new_stock!==10)reject('Jumlah berbeda dari stok fisik pada petunjuk.','inventory');
      if(!Number.isInteger(b.new_stock)||b.new_stock<0)reject('Periksa jumlah stok.','inventory');
      data['/seller/stock/logs'].logs.unshift({...b,sku_scanned:p.sku,product_name:p.name,previous_stock:p.stock,
        b2b_discrepancy:Math.abs(b.new_stock-p.b2b_stock_expected),created_at:now()});
      p.stock=b.new_stock;
      if(p.sku==='AMB-003'&&p.stock===10)goal('P3');
      return {message:'Stok diperbarui.'};
    }
    if(path==='/seller/orders/paid'&&b.action==='ship'){
      if(!b.tracking_number||(task==='P4'&&b.tracking_number.toUpperCase()!=='AMBUST-9999'))reject('Gunakan nomor resi contoh pada petunjuk.','receipt');
      const o=data['/seller/orders'].orders.find(i=>i.order.id==='paid').order;
      o.tracking_number=b.tracking_number;o.order_status='dikirim';data['/seller/dashboard'].new_orders=0;
      goal('P4');return {message:'Pesanan demo dikirim.'};
    }
  }
  function admin(path,b){
    const queue=data['/admin/health'].queue;
    if(task==='A2'&&path.endsWith('/verify')&&(path!=='/admin/shops/baru/verify'||b.status!=='verified'))mistake('shop');
    if(task==='A3'&&path.endsWith('/reconcile')&&(path!=='/admin/payments/event-demo/reconcile'||b.action!=='retry_reconcile'))mistake('payment');
    if(task==='A4'&&path.startsWith('/admin/stock-control/')&&path!=='/admin/stock-control/demo-3/sync')mistake('stock');
    if(path==='/admin/shops/baru/verify'&&b.status==='verified'){
      data['/admin/moderation'].shops.find(x=>x.id==='baru').verification_status='verified';
      queue.shops=0;goal('A2');return {message:'Toko terverifikasi.'};
    }
    if(path==='/admin/payments/event-demo/reconcile'&&b.action==='retry_reconcile'){
      const p=data['/admin/payments'];
      p.webhooks[0].status='reconciled';p.webhooks[0].retry_count++;
      Object.assign(p.orders[0],{payment_status:'paid',order_status:'diproses'});
      queue.payments=0;goal('A3');return {message:'Rekonsiliasi selesai.'};
    }
    if(path==='/admin/stock-control/demo-3/sync'||path==='/admin/stock-control/demo-3/lock'){
      const p=data['/admin/stock-control'].products.find(x=>x.id==='demo-3');
      if(path.endsWith('lock'))p.is_locked_oversell=1;
      else {p.b2b_stock_expected=p.stock;p.is_locked_oversell=0;queue.stock=0;goal('A4');}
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
      if(!selected||(role&&selected!==role)||b.password!=='AmbustDemo26')reject('Gunakan akun demo sesuai tugas.','login');
      if(selected==='admin'&&b.otp!=='260026'){
        document.getElementById('login-otp').value='260026';
        throw Object.assign(new Error('Kode simulasi telah diisi. Tekan Masuk sekali lagi.'),{data:{otp_required:true}});
      }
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
    const response=signed==='penjual'?seller(method,path,b):signed==='admin'?admin(path,b):undefined;
    return response||reject('Fitur ini berada di luar sesi uji. Kembali ke petunjuk tugas.');
  }
  return {ready,role,task,first,user,request,goal,mistake,ordered:()=>checkedOut};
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
