import fs from "fs";
const p = fs.readFileSync(new URL("prg.bin", import.meta.url));
const T = {};
const add=(m,list)=>{for(const [op,mode] of list)T[op]=[m,mode]};
const grp=(m,base,modes)=>add(m,modes.map(([off,md])=>[base+off,md]));
const alu=[[1,"izx"],[5,"zp"],[9,"imm"],[13,"abs"],[17,"izy"],[21,"zpx"],[25,"aby"],[29,"abx"]];
["ORA","AND","EOR","ADC","STA","LDA","CMP","SBC"].forEach((m,i)=>grp(m,i*32,alu.filter(a=>!(m==="STA"&&a[1]==="imm"))));
["ASL","ROL","LSR","ROR"].forEach((m,i)=>grp(m,i*32,[[6,"zp"],[10,"acc"],[14,"abs"],[22,"zpx"],[30,"abx"]]));
grp("DEC",0xc0,[[6,"zp"],[14,"abs"],[22,"zpx"],[30,"abx"]]); grp("INC",0xe0,[[6,"zp"],[14,"abs"],[22,"zpx"],[30,"abx"]]);
add("LDX",[[0xa2,"imm"],[0xa6,"zp"],[0xae,"abs"],[0xb6,"zpy"],[0xbe,"aby"]]); add("LDY",[[0xa0,"imm"],[0xa4,"zp"],[0xac,"abs"],[0xb4,"zpx"],[0xbc,"abx"]]);
add("STX",[[0x86,"zp"],[0x8e,"abs"],[0x96,"zpy"]]); add("STY",[[0x84,"zp"],[0x8c,"abs"],[0x94,"zpx"]]);
add("CPX",[[0xe0,"imm"],[0xe4,"zp"],[0xec,"abs"]]); add("CPY",[[0xc0,"imm"],[0xc4,"zp"],[0xcc,"abs"]]); add("BIT",[[0x24,"zp"],[0x2c,"abs"]]);
add("JMP",[[0x4c,"abs"],[0x6c,"ind"]]); add("JSR",[[0x20,"abs"]]);
for (const [o,m] of [[0x10,"BPL"],[0x30,"BMI"],[0x50,"BVC"],[0x70,"BVS"],[0x90,"BCC"],[0xb0,"BCS"],[0xd0,"BNE"],[0xf0,"BEQ"]]) T[o]=[m,"rel"];
for (const [o,m] of Object.entries({0:"BRK",8:"PHP",24:"CLC",40:"PLP",56:"SEC",64:"RTI",72:"PHA",88:"CLI",96:"RTS",104:"PLA",120:"SEI",136:"DEY",138:"TXA",152:"TYA",154:"TXS",168:"TAY",170:"TAX",184:"CLV",186:"TSX",200:"INY",202:"DEX",216:"CLD",232:"INX",234:"NOP",248:"SED"})) T[o]=[m,"imp"];
const h=(v,n=2)=>"$"+v.toString(16).padStart(n,"0");
export function dis(a,end){const out=[];while(a<end){const i=a-0x8000,e=T[p[i]];if(!e){out.push(`${a.toString(16)} .byte ${h(p[i])}`);a++;continue;}const[m,md]=e;const b=p[i+1],w=b|(p[i+2]<<8);let n=2,s="";
if(md==="imp"||md==="acc"){n=1}else if(md==="imm")s="#"+h(b);else if(md==="zp")s=h(b);else if(md==="zpx")s=h(b)+",X";else if(md==="zpy")s=h(b)+",Y";else if(md==="izx")s=`(${h(b)},X)`;else if(md==="izy")s=`(${h(b)}),Y`;else if(md==="rel")s=h(a+2+((b<<24)>>24),4);else{n=3;s=md==="abs"?h(w,4):md==="abx"?h(w,4)+",X":md==="aby"?h(w,4)+",Y":`(${h(w,4)})`}
out.push(`${a.toString(16)} ${m} ${s}`);a+=n;}return out.join("\n");}
if(process.argv[2]){for(let i=2;i<process.argv.length;i+=2){console.log("---");console.log(dis(parseInt(process.argv[i],16),parseInt(process.argv[i+1],16)));}}
