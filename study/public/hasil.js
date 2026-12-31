const $=id=>document.getElementById(id);
const hash=location.hash.slice(1);
history.replaceState(null,'','/hasil');
if(/^[a-f0-9]{64}$/.test(hash))sessionStorage.setItem('access',hash);
const headers={Authorization:'Bearer '+sessionStorage.getItem('access')};
let data=[];
function table(id,columns,rows){
  const t=document.createElement('table');
  const head=t.createTHead().insertRow();
  for(const c of columns){const th=document.createElement('th');th.textContent=c;head.append(th)}
  const body=t.createTBody();
  for(const values of rows){
    const tr=body.insertRow();
    for(const x of values){
      const td=tr.insertCell();
      if(x instanceof Node)td.append(x);
      else{td.textContent=x??'—';if(typeof x==='string'&&x.length>20)td.className='notes'}
    }
  }
  $(id).replaceChildren(t);
}
function removeButton(person,sorting=false){
  const b=document.createElement('button');b.textContent='Hapus sesi';
  b.onclick=async()=>{
    if(!confirm((sorting?'Hapus hasil Card Sorting untuk kode ':'Hapus permanen semua tugas untuk kode ')+person+'?'))return;
    const r=await fetch((sorting?'/api/sort-results':'/api/hasil')+'?id='+encodeURIComponent(person),{headers,method:'DELETE'});
    if(r.ok)load();else alert('Gagal menghapus sesi.');
  };
  return b;
}
async function load(){
  $('dashboard').hidden=true;
  $('sort-count').textContent='Memuat sesi…';
  try{
    const r=await fetch('/api/hasil',{headers});
    if(!r.ok)throw Error(r.status===401?'Buka file akses privat milik pengelola di komputer.':'Penyimpanan belum siap.');
    data=await r.json();
    const ids=[...new Set(data.map(x=>x.peserta))];
    $('status').textContent=ids.length+' sesi uji tugas · '+ids.filter(id=>data.filter(x=>x.peserta===id).length===4).length+' sesi dengan empat hasil · '+data.length+' percobaan terkirim.';
    $('dashboard').hidden=false;
    $('csv').disabled=$('json').disabled=!data.length;
const rate=Protocol.rate(data);
    $('auto-rate').textContent=rate.n?rate.label+' · '+rate.failures+' dari '+rate.n+' percobaan':'Menunggu kiriman V3';
    $('coverage').textContent=rate.events+' kejadian terdeteksi. '+(data.length-rate.n)+' hasil lama tidak memiliki pencatatan otomatis. Jawaban peserta tetap terpisah.';
    const rates=[],details=[];
    for(const task of Object.keys(Protocol.errors)){
      const rows=data.filter(x=>x.tugas===task),m=Protocol.rate(rows);
      rates.push([task,m.n,m.n?m.failures:null,m.n?m.events:null,m.label]);
      for(const [id,name] of Object.entries(Protocol.errors[task])){
        const count=rows.reduce((n,r)=>n+(r.jenis_otomatis?.[id]||0),0);
        if(count)details.push([task,name,count,rows.filter(r=>r.jenis_otomatis?.[id]).length]);
      }
    }
    table('rates',['Tugas','Terukur','Ada kesalahan','Kejadian','Error Rate'],rates);
    table('breakdown',['Tugas','Jenis kejadian','Jumlah','Percobaan terdampak'],details);
    renderTasks();
    await loadSorting();
  }catch(e){$('status').hidden=false;$('status').textContent=e.message}
}
let sortRows=[];
async function loadSorting(){
  $('sort-csv').disabled=$('sort-json').disabled=true;
  $('sort-matrix').replaceChildren();$('sort-rows').replaceChildren();
  try{
    const r=await fetch('/api/sort-results',{headers});
    if(!r.ok)throw Error();
    sortRows=await r.json();
    $('sort-count').textContent=sortRows.length+' sesi Card Sorting terkirim';
    const groups=Object.entries(Protocol.groups),cards=Object.entries(Protocol.cards);
    const matrix=cards.map(([k,title])=>{
      const tally=groups.map(([g])=>sortRows.filter(r=>r.pilihan[k]===g).length);
      const highest=Math.max(...tally);
      const options=groups.filter((g,i)=>tally[i]===highest).map(g=>g[1]);
      const majority=highest?(options.length===1?options[0]:'Seri')+' · '+(highest*100/sortRows.length).toLocaleString('id-ID',{maximumFractionDigits:1})+'%':'—';
      return [title,majority,...tally];
    });
    table('sort-matrix',['Kartu','Terbanyak',...groups.map(g=>g[1])],matrix);
    table('sort-rows',['Kode','Perangkat','Diterima UTC',...cards.map(c=>c[1]),'Kelola'],
      sortRows.map(r=>[r.peserta,r.perangkat,r.diterima_utc,...cards.map(([k])=>Protocol.groups[r.pilihan[k]]),removeButton(r.peserta,true)]));
    $('sort-csv').disabled=$('sort-json').disabled=!sortRows.length;
  }catch{$('sort-count').textContent='Rekap Card Sorting belum dapat dimuat. Coba muat ulang.'}
}
function renderTasks(){
    const subset=data.filter(x=>!$('version').value||x.versi==='P14-web-'+$('version').value);
    const stats=[];
    const mean=rows=>rows.length?(Math.round(rows.reduce((n,x)=>n+Math.round(x.detik*100),0)/rows.length)/100).toLocaleString('id-ID',{minimumFractionDigits:2}):'—';
    for(const task of Object.keys(Protocol.errors)){
      const rows=subset.filter(x=>x.tugas===task),done=rows.filter(x=>x.hasil!=='Tidak selesai');
      const mandiri=done.filter(x=>x.hasil==='Mandiri').length;
      stats.push([task,rows.length,mandiri,done.length-mandiri,rows.length-done.length,rows.length?(done.length*100/rows.length).toFixed(1)+'%':'—',
        ...[3,2,1].map(v=>mean(done.filter(x=>x.versi==='P14-web-'+v)))]);
    }
    table('summary',['Tugas','Terkirim','Mandiri','Dibantu','Tidak selesai','Selesai','Rerata V3 (dtk)','V2 (dtk)','V1 (dtk)'],stats);
    table('rows',['Kode','Peran','Tugas','Hasil','Tutorial','Durasi (dtk)','Target otomatis (dtk)','Versi','Otomatis','Menurut peserta','Jenis otomatis','Catatan','Perangkat','Diterima UTC','Kelola'],
      subset.map(x=>[x.peserta,x.peran,x.tugas,x.hasil,x.tutorial==null?null:x.tutorial?'Ya':'Tidak',x.detik,x.detik_target,x.versi,x.kesalahan_otomatis,x.kesalahan,
        Object.entries(x.jenis_otomatis||{}).map(([id,n])=>Protocol.errors[x.tugas][id]+' × '+n).join(', ')||'—',x.catatan||'—',x.perangkat,x.diterima_utc,removeButton(x.peserta)]));
}
$('version').onchange=renderTasks;
function selectView(sorting){
  $('status').hidden=sorting;
  $('tasks-panel').hidden=sorting;$('sorting-panel').hidden=!sorting;
  $('tasks-tab').setAttribute('aria-pressed',String(!sorting));
  $('sort-tab').setAttribute('aria-pressed',String(sorting));
  $('csv').hidden=$('json').hidden=sorting;
  $('sort-csv').hidden=$('sort-json').hidden=!sorting;
}
$('tasks-tab').onclick=()=>selectView(false);
$('sort-tab').onclick=()=>selectView(true);
$('sort-csv').onclick=()=>exportData(false,true);
$('sort-json').onclick=()=>exportData(true,true);
function exportData(json,sorting=false){
  const records=sorting?sortRows:data;
  const flat=records.map(({jenis_otomatis,pilihan,...rest})=>{
    if(sorting)for(const [id,name] of Object.entries(Protocol.cards))rest[name]=Protocol.groups[pilihan[id]];
    else{
      rest.jenis_otomatis=jenis_otomatis?JSON.stringify(jenis_otomatis):'';
      rest.ada_kesalahan_otomatis=rest.kesalahan_otomatis==null?'':Number(rest.kesalahan_otomatis>0);
    }
    return rest;
  });

  const quote=v=>{
    let s=String(v??'');
    if(/^[\s]*[=+@-]/.test(s))s="'"+s;
    return '"'+s.replaceAll('"','""')+'"';
  };
  const columns=[...new Set(flat.flatMap(x=>Object.keys(x)))];
  const content=json?JSON.stringify(records,null,2):'\uFEFF'+[columns,...flat.map(x=>columns.map(k=>x[k]))].map(row=>row.map(quote).join(',')).join('\r\n');
  const a=document.createElement('a');
  a.href=URL.createObjectURL(new Blob([content],{type:json?'application/json':'text/csv;charset=utf-8'}));
  a.download=(sorting?'Ambust-P5-':'Ambust-P14-')+new Date().toISOString().slice(0,10)+(json?'.json':'.csv');a.click();
  setTimeout(()=>URL.revokeObjectURL(a.href),2000);
}
$('exit').onclick=()=>{sessionStorage.removeItem('access');location.reload()};
$('refresh').onclick=load;$('csv').onclick=()=>exportData(false);$('json').onclick=()=>exportData(true);load();
