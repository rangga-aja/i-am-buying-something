// Quick access to the three browser-local demo accounts.
document.addEventListener('DOMContentLoaded',async()=>{
  const byId=id=>document.getElementById(id);
  await Study.ready;
  await new Promise(resolve=>setTimeout(resolve,0));
  const demo=byId('demo-info');
  demo.querySelector('p:last-child').textContent='Gunakan data contoh. Perubahan hanya berlaku di tab ini.';
  const sample=document.createElement('button');
  sample.type='button';sample.id='sample';sample.textContent='Gunakan foto contoh';sample.className='btn-outline';
  byId('sp-image-file').before(sample);
  byId('sp-upload-status').textContent='Foto hanya diproses di tab ini. Gunakan gambar contoh.';
  sample.onclick=()=>{
    byId('sp-image-url').value='/images/product-4.webp';
    byId('sp-image-preview').src='/images/product-4.webp';
    byId('sp-image-preview').classList.remove('hidden');
    byId('sp-upload-status').textContent='Foto contoh dipilih.';
    byId('sp-image-url').dispatchEvent(new Event('change'));
  };
  {
    demo.open=true;
    const strip=document.createElement('div');
    strip.className='demo-free';
    strip.textContent='Demo bebas · Masuk sebagai ';
    const options=['pembeli','penjual','admin'];
    const choose=role=>{
      byId('header-login-btn').click();
      demo.querySelector('[data-demo="'+role+'"]').click();
      byId('login-form').requestSubmit();
    };
    for(const name of options){
      const button=document.createElement('button');
      button.textContent=name[0].toUpperCase()+name.slice(1);
      button.onclick=()=>choose(name);
      strip.append(button);
    }
    document.body.prepend(strip);
    const requested=new URLSearchParams(location.search).get('peran');
    if(options.includes(requested)){
      history.replaceState({},'',location.pathname);
      choose(requested);
    }
  }
});
