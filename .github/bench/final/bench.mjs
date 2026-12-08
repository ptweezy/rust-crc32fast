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

// The same call on messages that start at 64 consecutive addresses, which moves the message
// relative to the fold's ring.
for (const n of names.slice(1)) {
  const f = x["phase_" + n];
  const t = [];
  for (let off = 0; off < 64; off++) {
    let iters = 256, b = Infinity;
    for (let k = 0; k < 4; k++) { const s = performance.now(); f(65536, iters, off); b = Math.min(b, (performance.now() - s) * 1e6 / iters); }
    t.push(b);
  }
  const min = Math.min(...t), mean = t.reduce((a, b) => a + b) / t.length;
  console.log(`phase ${n} 65536: mean ${mean.toFixed(0)} min ${min.toFixed(0)} max ${Math.max(...t).toFixed(0)} | ` + t.map(v => (v / min).toFixed(2)).join(" "));
}
