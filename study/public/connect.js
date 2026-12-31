// Connect the unchanged marketplace UI to the study container.
document.addEventListener('DOMContentLoaded',async()=>{
  const byId=id=>document.getElementById(id);
  const {task,role,goal}=Study;
  const send=msg=>{if(parent!==window)parent.postMessage(msg,location.origin)};
  try{await Study.ready;}catch{send({offline:true});return;}
  await new Promise(resolve=>setTimeout(resolve,0)); // Let the app finish selecting its initial workspace.
  const demo=byId('demo-info');
  demo.querySelector('p:last-child').textContent='Kode admin simulasi akan diisi otomatis.';
  if(role){
    document.body.classList.add('testing');
    demo.style.display='none';
    for(const id of ['login-email','login-password','login-otp']){
      byId(id).readOnly=true;
      byId(id).autocomplete='off';
    }
    const hint=document.createElement('p');
    hint.className='demo-note';
    hint.textContent='Akun demo '+role+' sudah diisi. '+(role==='admin'?'Kode admin juga terisi otomatis.':'Tekan Masuk untuk melanjutkan.');
    byId('login-form').before(hint);
    if(Study.first){
      byId('header-login-btn').click();
      demo.querySelector('[data-demo="'+role+'"]').click();
      document.activeElement?.blur();scrollTo(0,0);
    }
    document.addEventListener('click',e=>{
      if(task==='A1'&&e.target.closest('#admin-queue button')?.querySelector('.warn'))goal('A1');
    });
    if(task==='B1'||task==='P1'){
      const observer=new MutationObserver(()=>{
        if((task==='B1'&&document.body.dataset.role==='buyer'&&document.querySelector('.open-product-btn'))||
           (task==='P1'&&document.body.dataset.role==='seller'&&byId('seller-shop-status-badge').textContent.includes('MAD PIXELS'))){
          observer.disconnect();goal(task);
        }
      });
      observer.observe(document.body,{childList:true,subtree:true,attributes:true,attributeFilter:['data-role']});
    }
    if(task==='B4')byId('co-address').value='Jalan Uji Coba No. 26, Medan';
  }
  const sample=document.createElement('button');
  sample.type='button';sample.id='sample';sample.textContent='Gunakan foto contoh';sample.className='btn-outline';
  byId('sp-image-file').before(sample);
  if(task==='P2')byId('sp-image-file').hidden=true;
  byId('sp-upload-status').textContent='Foto hanya diproses di tab ini. Gunakan gambar contoh.';
  sample.onclick=()=>{
    byId('sp-image-url').value='/images/product-4.webp';
    byId('sp-image-preview').src='/images/product-4.webp';
    byId('sp-image-preview').classList.remove('hidden');
    byId('sp-upload-status').textContent='Foto contoh dipilih.';
    byId('sp-image-url').dispatchEvent(new Event('change'));
  };
  if(!role){
    demo.open=true;
    const strip=document.createElement('div');
    strip.className='demo-free';
    strip.innerHTML='Demo Ambust · Data simulasi di tab ini. <a href="/">Ikuti uji tugas</a>';
    document.body.prepend(strip);
  }
  if(role){
    // A native submit can emit several invalid events, one for each invalid field.
    // Record only the first one for each attempted submission.
    let invalid=false;
    document.addEventListener('invalid',e=>{
      if(invalid)return;
      const form=e.target.form?.id;
      const reason=form==='filters'?'invalid':form==='checkout-form'?'address':
        form==='seller-stock-form'?(e.target.id==='stock-sku-input'?'sku':'inventory'):null;
      if(!reason)return;
      invalid=true;setTimeout(()=>invalid=false,0);Study.mistake(reason);
    },true);
    byId('seller-product-form').addEventListener('product-issue',e=>{
      if(task==='P2')Study.mistake(e.detail);
    });
    byId('filters').addEventListener('submit',()=>{
      const min=Number(byId('filter-min-price').value),max=Number(byId('filter-max-price').value);
      if(task==='B2'&&(max!==300000||min>max))Study.mistake('filter');
    });
    byId('checkout-form').addEventListener('voucher-missing',()=>Study.mistake('voucher'));
  }
  send({ready:task});
});
window.evalReadyForReceipt = Study.ordered;
