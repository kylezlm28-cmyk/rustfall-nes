import fs from "fs"; import {dis} from "./dis.mjs";
const p=fs.readFileSync(new URL("prg.bin",import.meta.url));
const w=a=>p.readUInt16LE(a-0x8000);
for(const [name,op] of [["aa98","2098aa"],["aa82","2082aa"],["acb7 chr0","20b7ac"],["accb chr1","20cbac"],["9e07","20079e_"],["aa5f","205faa"],["aa6b","206baa"],["aa78","2078aa"],["aa52","2052aa"]]){
 if(op.endsWith("_"))continue; const n=Buffer.from(op,"hex");let i=-1;const r=[];while((i=p.indexOf(n,i+1))>=0){const a=0x8000+i;r.push(a.toString(16)+(name==="aa98"?"->"+w(a+3).toString(16):name.startsWith("acb")||name.startsWith("accb")?"(A="+(p[i-2]===0xa9?p[i-1]:"?")+")":""))}console.log(name,r.join(" "))}
