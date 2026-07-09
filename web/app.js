// UI + wasm-Glue. Die ABI ist in src/wasm.rs dokumentiert.
"use strict";

// Muss zu palette.rs passen (nur für die Anzeige der Teileliste).
const PALETTE_NAMES = [
  "White", "Black", "Red", "Blue", "Yellow", "Green", "Orange", "Tan",
  "Reddish Brown", "Light Bluish Gray", "Dark Bluish Gray", "Dark Red",
  "Dark Blue", "Dark Green", "Lime", "Medium Azure",
];
// Muss zu svg.rs passen: Größen-Farbcodierung für farblose Modelle.
const SIZE_COLORS = {
  "2x4": 0xc4281c, "2x3": 0xe8760d, "2x2": 0xf5cd2f, "1x4": 0x1e5aa8,
  "1x3": 0x00852b, "1x2": 0x069d9f, "1x1": 0x9c9c9c,
};
const NO_COLOR = 255;

const $ = (id) => document.getElementById(id);
let wasm = null;
let last = null; // {fmt, bytes, mtl, name}

function legoize(fmt, bytes, mtlBytes, height, hollow) {
  const w = wasm;
  const dp = w.wasm_alloc(bytes.length);
  new Uint8Array(w.memory.buffer, dp, bytes.length).set(bytes);
  let mp = 0;
  const ml = mtlBytes ? mtlBytes.length : 0;
  if (ml) {
    mp = w.wasm_alloc(ml);
    new Uint8Array(w.memory.buffer, mp, ml).set(mtlBytes);
  }
  const rp = w.legoize(fmt, dp, bytes.length, mp, ml, height, hollow ? 1 : 0);
  const [len, status] = new Uint32Array(w.memory.buffer, rp, 2);
  const payload = new Uint8Array(w.memory.buffer, rp + 8, len).slice();
  w.wasm_free(dp, bytes.length);
  if (ml) w.wasm_free(mp, ml);
  w.wasm_free(rp, 8 + len);
  if (status !== 0) throw new Error(new TextDecoder().decode(payload));

  const u = new Uint32Array(payload.buffer);
  const [nx, ny, nz, nbricks, npal] = u;
  const palette = Array.from(u.subarray(5, 5 + npal));
  const bricks = new Array(nbricks);
  for (let i = 0; i < nbricks; i++) {
    const o = 5 + npal + i * 6;
    bricks[i] = { layer: u[o], x: u[o + 1], y: u[o + 2], w: u[o + 3], l: u[o + 4], color: u[o + 5] };
  }
  return { nx, ny, nz, palette, bricks };
}

function sizeKey(b) {
  return `${Math.min(b.w, b.l)}x${Math.max(b.w, b.l)}`;
}

function hexOf(b, palette) {
  return b.color === NO_COLOR ? (SIZE_COLORS[sizeKey(b)] ?? 0x9c9c9c) : palette[b.color];
}

function rerun() {
  if (!last || !wasm) return;
  $("err").textContent = "";
  let r;
  try {
    r = legoize(last.fmt, last.bytes, last.mtl, +$("height").value, $("hollow").checked);
  } catch (e) {
    $("err").textContent = `${last.name}: ${e.message}`;
    return;
  }

  LegoGL.setModel(r.bricks, r.nx, r.ny, r.nz, (b) => {
    const h = hexOf(b, r.palette);
    return [(h >> 16 & 255) / 255, (h >> 8 & 255) / 255, (h & 255) / 255];
  });

  $("layer").max = r.nz;
  $("layer").value = r.nz;
  $("layerVal").textContent = r.nz;
  $("stats").textContent =
    `${last.name}\n${r.nx} x ${r.ny} Noppen, ${r.nz} Schichten\n${r.bricks.length} Steine`;

  // Teileliste: Größe + Farbe
  const groups = new Map();
  for (const b of r.bricks) {
    const key = `${sizeKey(b)}|${b.color}`;
    groups.set(key, (groups.get(key) || 0) + 1);
  }
  const rows = [...groups.entries()].map(([key, n]) => {
    const [size, color] = key.split("|");
    const [w, l] = size.split("x").map(Number);
    return { size, color: +color, n, area: w * l };
  });
  rows.sort((a, b) => b.area - a.area || a.size.localeCompare(b.size) || a.color - b.color);
  $("parts").innerHTML = rows.map((row) => {
    const hex = row.color === NO_COLOR ? (SIZE_COLORS[row.size] ?? 0x9c9c9c) : r.palette[row.color];
    const name = row.color === NO_COLOR ? "" : ` ${PALETTE_NAMES[row.color] ?? ""}`;
    const sw = `<span class="sw" style="background:#${hex.toString(16).padStart(6, "0")}"></span>`;
    return `<tr><td>${sw}${row.size}${name}</td><td>${row.n}</td></tr>`;
  }).join("");
}

async function loadFiles(files) {
  const main = [...files].find((f) => /\.(stl|obj)$/i.test(f.name));
  if (!main) {
    $("err").textContent = "Keine .stl- oder .obj-Datei dabei.";
    return;
  }
  const mtlFile = [...files].find((f) => /\.mtl$/i.test(f.name));
  const bytes = new Uint8Array(await main.arrayBuffer());
  const mtl = mtlFile ? new Uint8Array(await mtlFile.arrayBuffer()) : null;
  last = { fmt: /\.obj$/i.test(main.name) ? 1 : 0, bytes, mtl, name: main.name };
  rerun();
}

async function boot() {
  LegoGL.init($("canvas"));

  const resp = await fetch("lego_izer.wasm");
  const { instance } = await WebAssembly.instantiate(await resp.arrayBuffer(), {});
  wasm = instance.exports;

  $("height").addEventListener("input", () => {
    $("heightVal").textContent = $("height").value;
  });
  $("height").addEventListener("change", rerun);
  $("hollow").addEventListener("change", rerun);
  $("layer").addEventListener("input", () => {
    $("layerVal").textContent = $("layer").value;
    LegoGL.setMaxLayer(+$("layer").value - 1);
  });

  const drop = $("drop");
  drop.addEventListener("click", () => $("file").click());
  $("file").addEventListener("change", (e) => loadFiles(e.target.files));
  for (const ev of ["dragover", "dragleave", "drop"]) {
    document.body.addEventListener(ev, (e) => {
      e.preventDefault();
      drop.classList.toggle("hover", ev === "dragover");
      if (ev === "drop") loadFiles(e.dataTransfer.files);
    });
  }

  // Demo-Modell laden
  try {
    const [obj, mtl] = await Promise.all([
      fetch("beachball.obj").then((r) => r.arrayBuffer()),
      fetch("beachball.mtl").then((r) => r.arrayBuffer()),
    ]);
    last = { fmt: 1, bytes: new Uint8Array(obj), mtl: new Uint8Array(mtl), name: "beachball.obj (Demo)" };
    rerun();
  } catch {
    /* Demo optional */
  }
}

boot().catch((e) => ($("err").textContent = e.message));
