// Run with node --test tests/study.test.mjs. All inputs and keys are ephemeral.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import { randomBytes, createHash } from 'node:crypto';

const token=randomBytes(32).toString('hex');
const digest=createHash('sha256').update(token).digest('hex');
const code='const ASSETS={},OWNER_DIGEST="'+digest+'";\n'+fs.readFileSync('study/public/protocol.js','utf8')+'\n'+fs.readFileSync('study/worker.mjs','utf8');
const {default:app}=await import('data:text/javascript;base64,'+Buffer.from(code).toString('base64'));
const db=new DatabaseSync(':memory:');
for(const name of fs.readdirSync('drizzle').filter(n=>n.endsWith('.sql')).sort())db.exec(fs.readFileSync('drizzle/'+name,'utf8'));
function prepare(sql,args=[]){
  const statement=db.prepare(sql);
  return {bind:(...values)=>prepare(sql,values),run:()=>statement.run(...args),all:()=>({results:statement.all(...args)})};
}
const base='https://example.test';
const request=(path,options)=>app.fetch(new Request(base+path,options),{DB:{prepare}});
const owner={authorization:'Bearer '+token};
const post=(obj,origin=base)=>request('/api/observasi',{method:'POST',headers:{origin,'content-type':'application/json'},body:JSON.stringify(obj)});
const list=async()=>await (await request('/api/hasil',{headers:owner})).json();
const row={izin:true,peserta:crypto.randomUUID(),tugas:'B1',mulai:new Date().toISOString(),detik:1,
  perangkat:'HP',hasil:'Tidak selesai',bukti:false,kesalahan:null,catatan:''};

test('Only the holder of the study key can read and delete the recap',async()=>{
  assert.equal((await request('/api/hasil')).status,401);
  assert.equal((await request('/api/hasil?id='+row.peserta,{method:'DELETE'})).status,401);
  assert.deepEqual(await list(),[]);
});
test('Reject missing consent, invalid measurements, invalid tasks and other origins',async()=>{
  for(const change of [{izin:false},{tugas:'P5'},{detik:-1},{kesalahan:-1},{hasil:'Mandiri'},{catatan:'x'.repeat(601)}]){
    assert.equal((await post({...row,...change})).status,400);
  }
  assert.equal((await post(row,'https://elsewhere.test')).status,403);
  assert.deepEqual(await list(),[]);
});
test('Retry is idempotent, missing error counts stay null, unrelated fields are discarded',async()=>{
  assert.equal((await post({...row,password:'must-never-be-recorded'})).status,200);
  assert.equal((await post(row)).status,200);
  const rows=await list();
  assert.equal(rows.length,1);
  assert.equal(rows[0].kesalahan,null);
  assert(!('password' in rows[0]));
});
test('Keep old measurements distinct from participant-confirmed durations',async()=>{
  const v2={...row,versi:'P14-web-2',tugas:'B2',bukti:true,hasil:'Mandiri',detik:5.16,detik_target:1.2};
  assert.equal((await post({...v2,detik_target:6})).status,400);
  assert.equal((await post(v2)).status,200);
  const rows=await list();
  const fresh=rows.find(x=>x.tugas==='B2');
  assert.equal(fresh.versi,'P14-web-2');
  assert.equal(fresh.detik,5.16);
  assert.equal(fresh.detik_target,1.2);
  assert.equal(rows.find(x=>x.tugas==='B1').versi,'P14-web-1');
});
test('Automatic errors are counted on V3 only and cannot be inflated via a posted total',async()=>{
  const sample={...row,versi:'P14-web-3',tugas:'P2',tutorial:false,detik_target:null,
    jenis_otomatis:{name:1,photo:2},kesalahan_otomatis:75};
  for(const bad of [{name:-1},{password:1},{name:2.1},{sku:'X'},null]){
    assert.equal((await post({...sample,jenis_otomatis:bad})).status,400);
  }
  const old=await list();
  assert.equal((await post(sample)).status,200);
  const data=await list();
  const saved=data.find(x=>x.tugas==='P2');
  assert.equal(saved.kesalahan_otomatis,3);
  assert.equal(saved.kesalahan,null);
  assert.deepEqual(data.filter(x=>x.tugas!=='P2'),old);
  const {default:protocol}=await import('data:text/javascript;base64,'+Buffer.from(fs.readFileSync('study/public/protocol.js','utf8')+'\nexport default Protocol;').toString('base64'));
  const rate=protocol.rate([...data,{versi:'P14-web-3',kesalahan_otomatis:0}]);
  assert.equal(rate.n,2);
  assert.equal(rate.failures,1);
  assert.equal(rate.label,'50%');
  assert.equal(rate.events,3);
});

test('Card Sorting accepts one choice for each card and has independent private storage',async()=>{
  const choices='search favorites cart checkout history tracking returns profile address help catalog stock'.split(' ');
  const pilihan=Object.fromEntries(choices.map(id=>[id,'shopping']));
  const response={peserta:row.peserta,izin:true,perangkat:'HP',pilihan};
  const save=b=>request('/api/card-sorting',{method:'POST',headers:{origin:base,'content-type':'application/json'},body:JSON.stringify(b)});
  const readSort=async()=>await (await request('/api/sort-results',{headers:owner})).json();
  const existing=await list();
  for(const patch of [{izin:false},{pilihan:{}},{pilihan:{...pilihan,help:'other'}},{pilihan:{...pilihan,extra:'help'}}]){
    assert.equal((await save({...response,...patch})).status,400);
  }
  assert.equal((await save(response)).status,200);
  assert.equal((await save(response)).status,200);
  assert.equal((await request('/api/sort-results')).status,401);
  const data=await readSort();
  assert.equal(data.length,1);
  assert.deepEqual(data[0].pilihan,pilihan);
  const path='/api/sort-results?id='+row.peserta;
  assert.equal((await request(path,{method:'DELETE'})).status,401);
  assert.equal((await request(path,{method:'DELETE',headers:owner})).status,200);
  assert.deepEqual(await readSort(),[]);
  assert.deepEqual(await list(),existing);
});


test('Deleting one participant retains other sessions',async()=>{
  const other={...row,peserta:crypto.randomUUID(),tugas:'A2',bukti:true,hasil:'Mandiri',kesalahan:0};
  await post(other);
  await request('/api/hasil?id='+row.peserta,{method:'DELETE',headers:owner});
  const rows=await list();
  assert.equal(rows.length,1);
  assert.equal(rows[0].peserta,other.peserta);
  assert.equal(rows[0].kesalahan,0);
  assert.equal(rows[0].peran,'Admin');

});

test('Demo QR isolates amounts, repeat scans and expired links',async()=>{
 const post={method:'POST',headers:{origin:base}};
 const path='/api/demo-payment?';
 const create=async amount=>(await (await request(path+'amount='+amount,post)).json()).id;
 assert.equal((await request(path+'amount=-1',post)).status,400);
 const id=await create(12345),second=await create(800);
 const url=path+'id='+id;
 assert.equal((await request(url,{method:'POST',headers:{origin:'https://elsewhere.test'}})).status,403);
 assert.equal((await (await request(url)).json()).paid,0);
 for(let i=0;i<2;i++)assert.deepEqual(await (await request(url,post)).json(),{paid:1,amount:12345});
 assert.equal((await (await request(path+'id='+second)).json()).paid,0);
 db.prepare('UPDATE demo_payments SET expires=0 WHERE id=?').run(id);
 assert.equal((await request(url,post)).status,410);
});
test.after(()=>db.close());
