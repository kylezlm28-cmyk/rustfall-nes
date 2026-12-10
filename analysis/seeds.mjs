import fs from "fs";
const p = fs.readFileSync("prg.bin");
const word = a => p.readUInt16LE(a - 0x8000);
const seeds = new Map([[word(0xfffa),"nmi"],[word(0xfffc),"reset"],[word(0xfffe),"irq"]]);
const tables = [];
for (let i = 0; i + 3 < p.length; i++) {
  if (p[i] === 0x20 && p[i+1] === 0x82 && p[i+2] === 0xac) {
    let a = 0x8000 + i + 3, end = 0x10000; const t = [];
    while (a < end && a < 0xfffa) {
      const w = word(a); if (w < 0x8000) break;
      t.push(w); if (w > 0x8000 + i && w < end) end = w; a += 2;
    }
    tables.push({ call: (0x8000+i).toString(16), targets: t.map(x => x.toString(16)) });
    for (const w of t) if (!seeds.has(w)) seeds.set(w, null);
  }
}
fs.writeFileSync("seeds.tsv", [...seeds].map(([a,n]) => `0x${a.toString(16)}\tfunction${n ? "\t"+n : ""}`).join("\n")+"\n");
console.log(JSON.stringify(tables)); console.log("seeds", seeds.size);
