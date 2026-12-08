// Times the wasm module's exports in Node: best of 7 batches of at least 40 ms per cell.
import { readFileSync } from "node:fs";
const [file, ...names] = process.argv.slice(2);
const SIZES = [512, 544, 576, 608, 640, 704, 768, 1001, 1024, 1536, 2048, 4096, 4111, 16384, 65536, 1048576];
const { instance } = await WebAssembly.instantiate(readFileSync(file), {});
const x = instance.exports;
x.fill();
console.log("mismatches against the bytewise CRC: " + x.mismatches());
function best(f, len) {
  let iters = 1;
  for (;;) { const t = performance.now(); f(len, iters); if (performance.now() - t > 40) break; iters *= 2; }
  let b = Infinity;
  for (let k = 0; k < 7; k++) { const t = performance.now(); f(len, iters); b = Math.min(b, (performance.now() - t) * 1e6 / iters); }
  return b;
}
// Warm up the JIT tiers before the first cell.
for (const n of names) for (let k = 0; k < 2000; k++) x["run_" + n](4096, 1);
console.log("bytes".padStart(9) + names.map(n => (n + " ns").padStart(10)).join("") + names.slice(1).map(n => (n + " x").padStart(8)).join(""));
for (const len of SIZES) {
  const t = names.map(n => best(x["run_" + n], len));
  console.log(String(len).padStart(9) + t.map(v => v.toFixed(1).padStart(10)).join("") + t.slice(1).map(v => ((t[0] / v).toFixed(2) + "x").padStart(8)).join(""));
}

// The same call from different stack depths, which moves the fold's ring in memory.
for (const n of ["v1", "v5", "v5n"]) {
  const f = x["sweep_" + n];
  const t = [];
  for (let d = 0; d < 48; d++) {
    let iters = 256, b = Infinity;
    for (let k = 0; k < 4; k++) { const s = performance.now(); f(65536, iters, d); b = Math.min(b, (performance.now() - s) * 1e6 / iters); }
    t.push(b);
  }
  const s = [...t].sort((a, b) => a - b);
  console.log(`sweep ${n} 65536: min ${s[0].toFixed(0)} median ${s[24].toFixed(0)} max ${s[47].toFixed(0)} | ` + t.map(v => (v / s[0]).toFixed(2)).join(" "));
}
