// Smoke-Test der wasm-ABI: muss dieselben Steinzahlen liefern wie die CLI.
// Aufruf: node scripts/smoke-wasm.mjs
import { readFileSync } from "node:fs";
import assert from "node:assert";

const wasmBytes = readFileSync(
  new URL("../target/wasm32-unknown-unknown/release/lego_izer.wasm", import.meta.url),
);
const { instance } = await WebAssembly.instantiate(wasmBytes, {});
const w = instance.exports;

function legoize(fmt, bytes, mtlBytes, height, hollow) {
  const dp = w.wasm_alloc(bytes.length);
  new Uint8Array(w.memory.buffer, dp, bytes.length).set(bytes);
  let mp = 0;
  const ml = mtlBytes ? mtlBytes.length : 0;
  if (ml) {
    mp = w.wasm_alloc(ml);
    new Uint8Array(w.memory.buffer, mp, ml).set(mtlBytes);
  }
  const rp = w.legoize(fmt, dp, bytes.length, mp, ml, height, hollow ? 1 : 0);
  const head = new Uint32Array(w.memory.buffer, rp, 2);
  const [len, status] = head;
  const payload = new Uint8Array(w.memory.buffer, rp + 8, len).slice();
  w.wasm_free(dp, bytes.length);
  if (ml) w.wasm_free(mp, ml);
  w.wasm_free(rp, 8 + len);
  if (status !== 0) throw new Error(new TextDecoder().decode(payload));

  const u = new Uint32Array(payload.buffer);
  const [nx, ny, nz, nbricks, npal] = u;
  const colors = Array.from(u.subarray(5, 5 + npal));
  const bricks = [];
  for (let i = 0; i < nbricks; i++) {
    const o = 5 + npal + i * 6;
    bricks.push({ layer: u[o], x: u[o + 1], y: u[o + 2], w: u[o + 3], l: u[o + 4], color: u[o + 5] });
  }
  return { nx, ny, nz, colors, bricks };
}

// 1) STL, massiv — Referenz aus der CLI: 29x29x24, 1962 Steine, farblos.
const stl = readFileSync(new URL("../examples/sphere.stl", import.meta.url));
const r1 = legoize(0, stl, null, 24, false);
assert.deepEqual([r1.nx, r1.ny, r1.nz], [29, 29, 24]);
assert.equal(r1.bricks.length, 1962);
assert.ok(r1.bricks.every((b) => b.color === 255));
console.log("STL massiv:", r1.bricks.length, "Steine — ok");

// 2) OBJ+MTL, hohl — Referenz: 1085 Steine, 4 Farben.
const obj = readFileSync(new URL("../examples/beachball.obj", import.meta.url));
const mtl = readFileSync(new URL("../examples/beachball.mtl", import.meta.url));
const r2 = legoize(1, obj, mtl, 24, true);
assert.equal(r2.bricks.length, 1085);
const used = new Set(r2.bricks.map((b) => b.color));
assert.equal(used.size, 4);
assert.ok(r2.bricks.every((b) => b.color < r2.colors.length));
console.log("OBJ hohl:", r2.bricks.length, "Steine,", used.size, "Farben — ok");

// 3) Fehlerpfad: Müll-Input muss eine Fehlermeldung liefern, nicht crashen.
assert.throws(() => legoize(1, new TextEncoder().encode("kein obj"), null, 24, false));
console.log("Fehlerpfad — ok");
