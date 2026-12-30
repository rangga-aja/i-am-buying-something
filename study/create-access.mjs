// Generate once on the researcher's own computer. Only the digest is published.
import fs from 'node:fs';
import {randomBytes,createHash} from 'node:crypto';
const origin=new URL(process.argv[2]);
if(origin.protocol!=='https:') throw Error('HTTPS diperlukan');
const key=randomBytes(32).toString('hex');
const digest=createHash('sha256').update(key).digest('hex');
const file='Ambust_Hasil_Privat.html';
if(fs.existsSync(file)||fs.existsSync('study/owner.sha256'))throw Error('Akses sudah dibuat. Jangan menimpa akses yang digunakan.');
fs.writeFileSync(file,`<!doctype html><html lang="id"><meta charset="utf-8"><meta name="referrer" content="no-referrer"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Ambust · Akses pribadi</title><style>body{font:18px/1.6 system-ui;max-width:32em;margin:12vh auto;padding:1em;color:#112960}a{display:inline-block;background:#142d65;color:white;border-radius:12px;padding:12px 18px;text-decoration:none}</style><h1>Hasil uji Ambust</h1><p>File ini berisi kunci akses pengelola. Simpan secara pribadi. Jangan bagikan file ini atau alamat tujuan tombol kepada peserta.</p><a href="${origin.origin}/hasil#${key}" rel="noreferrer">Buka hasil dan unduh CSV →</a></html>`,{flag:'wx'});
fs.writeFileSync('study/owner.sha256',digest+'\n',{flag:'wx'});
