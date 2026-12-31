const $=id=>document.getElementById(id);
const {cards,groups,validSorting}=Protocol;
const key='ambust-p5-1';
const order=Object.keys(cards);
let state=JSON.parse(sessionStorage.getItem(key)||'null'),busy=false;
function persist(){sessionStorage.setItem(key,JSON.stringify(state))}
function view(id){
  for(const name of ['welcome','play','review','thanks'])$(name).hidden=id!==name;
  $('leave').hidden=!['play','review'].includes(id);
  window.scrollTo(0,0);
}
$('device').value=innerWidth<660?'HP':innerWidth<1050?'Tablet':'Komputer';
$('agree').onchange=()=>{$('begin').disabled=!$('agree').checked};
$('begin').onclick=()=>{
  if(!$('agree').checked)return;
  for(let i=order.length-1;i>0;i--){
    const j=Math.floor(Math.random()*(i+1));
    [order[i],order[j]]=[order[j],order[i]];
  }
  state={id:crypto.randomUUID(),device:$('device').value,index:0,order,answers:{}};
  persist();render();
};
function render(){
  if(!state)return;
  if(state.sent){
    view('thanks');$('reference').textContent=state.id;return;
  }
  if(state.index===state.order.length){review();return}
  view('play');
  const id=state.order[state.index];
  $('back').disabled=state.index===0;
  $('step').textContent='Kartu '+(state.index+1)+' dari '+state.order.length;
  $('progress').value=Object.keys(state.answers).length;
  $('feature').textContent=cards[id]+'?';
  $('feature').focus({preventScroll:true});
  $('choices').replaceChildren();
  for(const [k,name] of Object.entries(groups)){
    const b=document.createElement('button');b.textContent=name;b.dataset.group=k;
    b.setAttribute('aria-pressed',String(state.answers[id]===k));
    b.onclick=()=>{
      if(id!==state.order[state.index])return;
      state.answers[id]=k;
      state.index++;persist();render();
    };
    $('choices').append(b);
  }
}
$('back').onclick=()=>{if(state.index>0){state.index--;persist();render()}};
function review(){
  view('review');$('answers').replaceChildren();
  $('review-title').focus({preventScroll:true});
  for(const id of state.order){
    const label=document.createElement('label');label.textContent=cards[id];label.className='line';
    const select=document.createElement('select');
    for(const [k,name] of Object.entries(groups))select.add(new Option(name,k));
    select.value=state.answers[id];select.disabled=!!state.pending;
    select.onchange=()=>{state.answers[id]=select.value;persist()};
    label.append(select);$('answers').append(label);
  }
  $('send').textContent=state.pending?'Kirim ulang':'Kirim hasil';
  if(state.pending)$('problem').textContent='Hasil belum terkonfirmasi. Coba kirim ulang tanpa menutup tab.';
}
async function send(){
  if(!state||busy||state.sent||!validSorting(state.answers))return;
  busy=true;state.pending=true;persist();review();
  $('problem').textContent='';$('send').disabled=$('leave').disabled=true;
  $('send').textContent='Mengirim…';
  try{
    const res=await fetch('/api/card-sorting',{method:'POST',headers:{'Content-Type':'application/json'},
      body:JSON.stringify({peserta:state.id,izin:true,perangkat:state.device,pilihan:state.answers}),signal:AbortSignal.timeout(15000)});
    if(!res.ok||!(await res.json()).ok)throw Error();
    state={id:state.id,sent:true};persist();render();
  }catch{review()}
  finally{busy=false;$('send').disabled=$('leave').disabled=false;}
}
$('send').onclick=send;
addEventListener('online',()=>{if(state?.pending)send()});
function reset(){sessionStorage.removeItem(key);location.reload()}
$('another').onclick=reset;
$('leave').onclick=()=>{if(!busy&&confirm('Hapus pilihan di tab ini dan keluar? Hasil yang telah diterima tim tidak ikut terhapus.'))reset()};
render();
