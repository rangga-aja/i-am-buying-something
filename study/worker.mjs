// OWNER_DIGEST and ASSETS are included at build time. No plaintext access key on the server.
const common={'Cache-Control':'no-store','Referrer-Policy':'no-referrer','X-Content-Type-Options':'nosniff','X-Robots-Tag':'noindex, nofollow','Permissions-Policy':'camera=(), microphone=(), geolocation=()'};
const json=(data,status=200)=>Response.json(data,{status,headers:common});
const invalid=()=>json({error:'Data tidak valid.'},400);
const uuid=s=>typeof s==='string'&&/^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/.test(s);
const limited=(s,max)=>typeof s==='string'&&s.length<=max;
async function authorized(req){
  const auth=req.headers.get('authorization')||'';
  if(!/^Bearer [a-f0-9]{64}$/.test(auth))return false;
  const bytes=await crypto.subtle.digest('SHA-256',new TextEncoder().encode(auth.slice(7)));
  return Array.from(new Uint8Array(bytes),b=>b.toString(16).padStart(2,'0')).join('')===OWNER_DIGEST;
}
function sanitize(body){
  if(!body||body.izin!==true)return null;
  const {peserta,tugas,mulai,detik,hasil,bukti,kesalahan,catatan,perangkat}=body;
  if(!uuid(peserta)||typeof tugas!=='string'||!/[BPA][1-4]/.test(tugas)||tugas.length!==2)return null;
  if(!limited(mulai,24)||!Number.isFinite(Date.parse(mulai))||new Date(mulai).toISOString()!==mulai)return null;
  if(!Number.isFinite(detik)||detik<0||detik>86400)return null;
  if(!['Mandiri','Dengan bantuan','Tidak selesai'].includes(hasil)||typeof bukti!=='boolean'||(!bukti&&hasil!=='Tidak selesai'))return null;
  if(kesalahan!==null&&(!Number.isInteger(kesalahan)||kesalahan<0||kesalahan>999))return null;
  if(!limited(catatan,600)||!['HP','Tablet','Komputer'].includes(perangkat))return null;
  if(body.tutorial===true&&hasil==='Mandiri')return null;
  const v3=body.versi==='P14-web-3';
  const v2=v3||body.versi==='P14-web-2';
  const jenis=v3?Protocol.counts(tugas,body.jenis_otomatis):null;
  if(v3&&(!jenis||typeof body.tutorial!=='boolean'))return null;
  const automatic=v3?{jenis_otomatis:jenis,kesalahan_otomatis:Object.values(jenis).reduce((a,b)=>a+b,0)}:{};
  const target=v2?body.detik_target:null;
  if(target!==null&&(!Number.isFinite(target)||target<0||target>detik||!bukti))return null;
  return {peserta,peran:{B:'Pembeli',P:'Penjual',A:'Admin'}[tugas[0]],tugas,mulai,detik,hasil,bukti,kesalahan,catatan,perangkat,metode:'Daring mandiri',izin:true,...automatic,versi:v2?body.versi:'P14-web-1',tutorial:typeof body.tutorial==='boolean'?body.tutorial:null,detik_target:target};
}
function sanitizeSort(b){
  if(!b||b.izin!==true||!uuid(b.peserta)||!Protocol.validSorting(b.pilihan))return null;
  if(!['HP','Tablet','Komputer'].includes(b.perangkat))return null;
  return {peserta:b.peserta,perangkat:b.perangkat,versi:'P5-closed-1',izin:true,pilihan:b.pilihan};
}
export default {
  async fetch(req,env){
    const url=new URL(req.url),p=url.pathname,method=req.method;
    try {
      if(p==='/api/demo-payment'){
        const now=Date.now();
        const id=url.searchParams.get('id');
        if(method==='POST'){
          if(req.headers.get('origin')!==url.origin)return json({},403);
          if(!id){
            const amount=Number(url.searchParams.get('amount'));
            if(!Number.isSafeInteger(amount)||amount<1||amount>1e12)return invalid();
            const key=crypto.randomUUID();
            await env.DB.prepare('DELETE FROM demo_payments WHERE expires<=?').bind(now).run();
            await env.DB.prepare('INSERT INTO demo_payments(id,amount,expires) VALUES(?,?,?)').bind(key,amount,now+600000).run();
            return json({id:key});
          }
          if(!uuid(id))return invalid();
          await env.DB.prepare('UPDATE demo_payments SET paid=1 WHERE id=? AND expires>? AND paid=0').bind(id,now).run();
        }
        if(!uuid(id)||!['GET','POST'].includes(method))return invalid();
        const {results}=await env.DB.prepare('SELECT amount,paid FROM demo_payments WHERE id=? AND expires>?').bind(id,now).all();
        return results.length?json(results[0]):json({error:'Kode kedaluwarsa.'},410);
      }
      const sort=p==='/api/card-sorting';
      if((p==='/api/observasi'||sort)&&method==='POST'){
        if(req.headers.get('origin')&&req.headers.get('origin')!==url.origin)return json({},403);
        if(!req.headers.get('content-type')?.startsWith('application/json')||Number(req.headers.get('content-length'))>6000)return invalid();
        const raw=await req.text();
        if(raw.length>5000)return invalid();
        let d;
        try{d=(sort?sanitizeSort:sanitize)(JSON.parse(raw))}catch{return invalid()}
        if(!d)return invalid();
        if(sort){
          await env.DB.prepare('INSERT INTO card_sorts (participant,record) VALUES (?,?) ON CONFLICT(participant) DO NOTHING').bind(d.peserta,JSON.stringify(d)).run();
          return json({ok:true});
        }
        const sql='INSERT INTO observations (participant, task, record) VALUES (?, ?, ?) ON CONFLICT(participant, task) DO NOTHING';
        await env.DB.prepare(sql).bind(d.peserta,d.tugas,JSON.stringify(d)).run();
        return json({ok:true});
      }
      if(p==='/api/hasil'||p==='/api/sort-results'){
        const fromSort=p==='/api/sort-results';
        if(!await authorized(req))return json({error:'Akses pengelola diperlukan.'},401);
        if(method==='GET'){
          const {results}=await env.DB.prepare(fromSort?'SELECT received,record FROM card_sorts ORDER BY received DESC, rowid DESC':'SELECT received,record FROM observations ORDER BY received DESC, rowid DESC').all();
          return json(results.map(r=>({...JSON.parse(r.record),diterima_utc:r.received})));
        }
        if(method==='DELETE'&&uuid(url.searchParams.get('id'))){
          await env.DB.prepare(fromSort?'DELETE FROM card_sorts WHERE participant=?':'DELETE FROM observations WHERE participant=?').bind(url.searchParams.get('id')).run();
          return json({ok:true});
        }
        return invalid();
      }
      const page=p==='/'?'/ambust':p;
      if(!['GET','HEAD'].includes(method)||!Object.hasOwn(ASSETS,page))return json({error:'Tidak ditemukan.'},404);
      const [type,content,binary]=ASSETS[page];
      const headers={...common,'Content-Type':type+(binary?'':'; charset=utf-8'),'Content-Security-Policy':"default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; script-src 'self'; form-action 'self'; base-uri 'self'; object-src 'none'; frame-ancestors 'self'"};
      if(binary)headers['Cache-Control']='public,max-age=86400';
      return new Response(method==='HEAD'?null:binary?Uint8Array.from(atob(content),x=>x.charCodeAt(0)):content,{headers});
    }catch{return json({error:'Penyimpanan belum tersedia. Coba lagi.'},503)}
  }
};
