// Run with node --test tests/study.test.mjs. All inputs and keys are ephemeral.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import { randomBytes, createHash } from 'node:crypto';

const token=randomBytes(32).toString('hex');
const digest=createHash('sha256').update(token).digest('hex');
const code='const ASSETS={},OWNER_DIGEST="'+digest+'";\n'+fs.readFileSync('study/worker.mjs','utf8');
const {default:app}=await import('data:text/javascript;base64,'+Buffer.from(code).toString('base64'));
const db=new DatabaseSync(':memory:');
db.exec(fs.readFileSync('drizzle/0000_study.sql','utf8'));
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
test('Deleting one participant retains other sessions',async()=>{
  const other={...row,peserta:crypto.randomUUID(),tugas:'A2',bukti:true,hasil:'Mandiri',kesalahan:0};
  await post(other);
  await request('/api/hasil?id='+row.peserta,{method:'DELETE',headers:owner});
  const rows=await list();
  assert.equal(rows.length,1);
  assert.equal(rows[0].peserta,other.peserta);
  assert.equal(rows[0].kesalahan,0);
  assert.equal(rows[0].peran,'Admin');
  db.close();
});
