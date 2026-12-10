import fs from "fs";
const p=fs.readFileSync(new URL("prg.bin",import.meta.url)); const at=(a,n)=>[...p.subarray(a-0x8000,a-0x8000+n)];
const s=v=>(v<<24)>>24;
console.log("gravity",at(0x898e,29).join(","));
console.log("points",[0,1,2,3,4].map(i=>{const [a,b]=at(0x9ca5+2*i,2);return Number((b*256+a).toString(16))}));
console.log("spawnIds",at(0x994e,7),"spawnMap",at(0x9956,19).join(","));
const rot=at(0x88ee,38); console.log("rot [B,A]",JSON.stringify(Array.from({length:19},(_,i)=>[rot[2*i],rot[2*i+1]])));
for(let o=0;o<19;o++){const t=at(0x8a9c+12*o,12);const c=[0,3,6,9].map(i=>[s(t[i+2]),s(t[i])]);console.log(o,"tile",t[1].toString(16),JSON.stringify(c))}
let r=0x8988,n=0;const seen=new Map();while(!seen.has(r)){seen.set(r,n++);const bit=((r>>9)^(r>>1))&1;r=(r>>1)|(bit<<15);}console.log("rng period",n-seen.get(r),"prefix",seen.get(r));
for(const L of [0,9,10,15,18,19]){let lines=0,lv=L;while(lv===L){lines++;if(lines%10===0){const t=parseInt(String(lines),16)>>4&255;if((lv-t)&0x80)lv++;}}console.log("start",L,"levels up at",lines)}
