// Local preview only. Results exist in memory for this run, never in the live study.
import {createServer} from 'node:http';
import {DatabaseSync} from 'node:sqlite';
import fs from 'node:fs';
import './build.mjs';
const {default:app}=await import('../target/study-preview/server/index.js');
const db=new DatabaseSync(':memory:');
for(const name of fs.readdirSync('drizzle').filter(n=>n.endsWith('.sql')).sort())db.exec(fs.readFileSync('drizzle/'+name,'utf8'));
function query(sql,params=[]){
  const stmt=db.prepare(sql);
  return {bind:(...values)=>query(sql,values),all:()=>({results:stmt.all(...params)}),run:()=>stmt.run(...params)};
}
const port=Number(process.env.PORT||3284);
createServer(async(req,res)=>{
  const chunks=[];
  for await(const c of req)chunks.push(c);
  const request=new Request('http://'+req.headers.host+req.url,{method:req.method,headers:req.headers,body:chunks.length?Buffer.concat(chunks):null});
  const response=await app.fetch(request,{DB:{prepare:query}});
  res.writeHead(response.status,Object.fromEntries(response.headers));
  res.end(Buffer.from(await response.arrayBuffer()));
}).listen(port,'127.0.0.1',()=>console.log('http://127.0.0.1:'+port));
