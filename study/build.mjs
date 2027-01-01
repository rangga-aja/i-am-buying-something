import fs from 'node:fs';
import path from 'node:path';
const read=f=>fs.readFileSync(f,'utf8');
const digest=read('study/owner.sha256').trim();
if(!/^[0-9a-f]{64}$/.test(digest)) throw Error('Digest tidak valid');
const bundle={};
for(const dir of ['static','study/public']) {
  for(const name of fs.readdirSync(dir,{recursive:true})) {
    const file=path.join(dir,name);
    if(!fs.statSync(file).isFile())continue;
    let url='/'+name.replaceAll('\\','/');
    const ext=path.extname(name).slice(1);
    const type={js:'text/javascript',css:'text/css',html:'text/html',jpeg:'image/jpeg',webp:'image/webp',woff2:'font/woff2',svg:'image/svg+xml',png:'image/png',ico:'image/x-icon',zip:'application/zip'}[ext];
    if(!type) continue;
    const binary=!type.startsWith('text/');
    let data=binary?fs.readFileSync(file).toString('base64'):read(file);
    if(dir==='static'&&url==='/index.html') {
      url='/ambust';
      data=data.replace('</head>','<link rel="stylesheet" href="/demo.css"></head>').replace('</body>','<script src="/qrcode.js"></script><script src="/payment.js"></script><script src="/connect.js"></script></body>');
    }else if(url==='/index.html')url='/';
    if(url==='/payment.html')url='/bayar';
    if(url==='/sorting.html')url='/card-sorting';
    if(url==='/qr.html')url='/qr';
    if(url==='/hasil.html')url='/hasil';
    bundle[url]=[type,data,binary];
  }
}
bundle['/fixtures.json']=['application/json',JSON.stringify(JSON.parse(read('study/fixtures.json'))),false];
const out=fs.existsSync('.openai/hosting.json')?'dist':'target/study-preview';
fs.mkdirSync(out+'/server',{recursive:true});
fs.cpSync('drizzle',out+'/drizzle',{recursive:true});
if(out==='dist'){
  fs.mkdirSync(out+'/.openai',{recursive:true});
  fs.copyFileSync('.openai/hosting.json',out+'/.openai/hosting.json');
}
fs.writeFileSync(out+'/server/index.js','const OWNER_DIGEST='+JSON.stringify(digest)+';\nconst ASSETS='+JSON.stringify(bundle)+';\n'+read('study/public/protocol.js')+'\n'+read('study/worker.mjs'));
console.log('Built',Object.keys(bundle).length,'routes');
