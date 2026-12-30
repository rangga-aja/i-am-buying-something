for(const button of document.querySelectorAll('[data-url]')){
  button.onclick=async()=>{
    try{
      await navigator.clipboard.writeText(button.dataset.url);
      button.textContent='Tautan tersalin ✓';
      setTimeout(()=>button.textContent='Salin tautan',2400);
    }catch{prompt('Salin tautan ini',button.dataset.url)}
  };
}
