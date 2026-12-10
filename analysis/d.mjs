import fs from "fs";
const p = fs.readFileSync(new URL("prg.bin", import.meta.url));
for (const s of process.argv.slice(2)) {
  const [a, n] = s.split(":").map(x => parseInt(x, 16));
  console.log(a.toString(16), [...p.slice(a - 0x8000, a - 0x8000 + n)].map(x => x.toString(16).padStart(2, "0")).join(" "));
}
