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
function removeButton(person){
  const b=document.createElement('button');b.textContent='Hapus sesi';
  b.onclick=async()=>{
    if(!confirm('Hapus permanen semua tugas untuk kode '+person+'?'))return;
    const r=await fetch('/api/hasil?id='+encodeURIComponent(person),{headers,method:'DELETE'});
    if(r.ok)load();else alert('Gagal menghapus sesi.');
  };
  return b;
}
async function load(){
  $('dashboard').hidden=true;
  try{
    const r=await fetch('/api/hasil',{headers});
    if(!r.ok)throw Error(r.status===401?'Buka file akses privat milik pengelola di komputer.':'Penyimpanan belum siap.');
    data=await r.json();
    const ids=[...new Set(data.map(x=>x.peserta))];
    $('status').textContent=ids.length+' sesi · '+ids.filter(id=>data.filter(x=>x.peserta===id).length===4).length+' sesi dengan empat hasil · '+data.length+' percobaan terkirim.';
    $('dashboard').hidden=false;
    $('csv').disabled=$('json').disabled=!data.length;
    const stats=[];
    const current=x=>x.versi==='P14-web-2';
    const mean=rows=>{
      if(!rows.length)return '—';
      const hundredths=rows.reduce((sum,x)=>sum+Math.round(x.detik*100),0);
      return (Math.round(hundredths/rows.length)/100).toLocaleString('id-ID',{minimumFractionDigits:2,maximumFractionDigits:2});
    };
    for(const role of 'BPA')for(let n=1;n<=4;n++){
      const task=role+n,rows=data.filter(x=>x.tugas===task),done=rows.filter(x=>x.hasil!=='Tidak selesai');
      const mandiri=done.filter(x=>x.hasil==='Mandiri').length;
      stats.push([task,rows.length,mandiri,done.length-mandiri,rows.length-done.length,rows.length?(done.length*100/rows.length).toFixed(1)+'%':'—',mean(done.filter(current)),mean(done.filter(x=>!current(x)))]);
    }
    table('summary',['Tugas','Terkirim','Mandiri','Dibantu','Tidak selesai','Selesai','Rerata baru (dtk)','Rerata lama (dtk)'],stats);
    table('rows',['Kode','Peran','Tugas','Hasil','Tutorial','Durasi (dtk)','Target otomatis (dtk)','Timer','Kesalahan','Catatan','Perangkat','Diterima UTC','Kelola'],data.map(x=>[x.peserta,x.peran,x.tugas,x.hasil,x.tutorial==null?null:x.tutorial?'Ya':'Tidak',x.detik,x.detik_target,current(x)?'Baru':'Lama',x.kesalahan,x.catatan||'—',x.perangkat,x.diterima_utc,removeButton(x.peserta)]));
  }catch(e){$('status').textContent=e.message}
}
function exportData(json){
  const quote=v=>{
    let s=String(v??'');
    if(/^[\s]*[=+@-]/.test(s))s="'"+s;
    return '"'+s.replaceAll('"','""')+'"';
  };
  const columns=[...new Set(data.flatMap(x=>Object.keys(x)))];
  const content=json?JSON.stringify(data,null,2):'\uFEFF'+[columns,...data.map(x=>columns.map(k=>x[k]))].map(row=>row.map(quote).join(',')).join('\r\n');
  const a=document.createElement('a');
  a.href=URL.createObjectURL(new Blob([content],{type:json?'application/json':'text/csv;charset=utf-8'}));
  a.download='Ambust-P14-'+new Date().toISOString().slice(0,10)+(json?'.json':'.csv');a.click();
  setTimeout(()=>URL.revokeObjectURL(a.href),2000);
}
$('exit').onclick=()=>{sessionStorage.removeItem('access');location.reload()};
$('refresh').onclick=load;$('csv').onclick=()=>exportData(false);$('json').onclick=()=>exportData(true);load();
