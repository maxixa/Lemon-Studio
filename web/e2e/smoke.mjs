import fs from "node:fs";
import path from "node:path";
import { spawn } from "node:child_process";
import assert from "node:assert/strict";

const ROOT = path.resolve(import.meta.dirname, "../..");
const WEB = path.join(ROOT, "web");

function read(rel) {
  return fs.readFileSync(path.join(ROOT, rel), "utf8");
}

// 1. Verify zero stray colon-named files under crates/
for (const dir of ["crates/os-app/src", "crates/lemonstudio/src"]) {
  for (const name of fs.readdirSync(path.join(ROOT, dir))) {
    assert(!name.includes(":"), `Stray file found: ${dir}/${name}`);
  }
}

// 2. Verify sw.js ASSETS all exist on disk
const swSrc = read("web/sw.js");
const assetMatches = [...swSrc.matchAll(/"(\.\/[^"]*)"/g)].map((m) => m[1]);
assert(assetMatches.length >= 8, "Expected sw.js ASSETS list");
for (const a of assetMatches) {
  const rel = a === "./" ? "index.html" : a.slice(2);
  assert(fs.existsSync(path.join(WEB, rel)), `Missing PWA asset: ${a}`);
}

// 3. Verify every wasm-bindgen import in main.js exists in web/pkg/os_web.d.ts
const mainSrc = read("web/main.js");
const impMatch = mainSrc.match(/import init,\s*\{([^}]+)\}\s*from "\.\/pkg\/os_web\.js"/);
assert(impMatch, "Could not parse os_web.js imports in web/main.js");
const imports = impMatch[1].split(",").map((s) => s.trim()).filter(Boolean);
const dts = read("web/pkg/os_web.d.ts");
for (const fn of imports) {
  assert(dts.includes(`export function ${fn}(`), `Missing WASM export in os_web.d.ts: ${fn}`);
}

// 4. Verify every data-mact in web/index.html is handled in os-app
const htmlSrc = read("web/index.html");
const macts = [...new Set([...htmlSrc.matchAll(/data-mact="([^"]+)"/g)].map((m) => m[1]))];
const osAppMact = read("crates/os-app/src/wasm_mobile.rs") + read("crates/os-app/src/app.rs");
for (const cmd of macts) {
  assert(osAppMact.includes(`"${cmd}"`), `Unhandled data-mact command in os-app: ${cmd}`);
}

// 5. HTTP / gzip / brotli / MIME verification against web/serve.py
let srv = null;
async function ensureServer() {
  try {
    const r = await fetch("http://127.0.0.1:8080/index.html");
    if (r.ok) return;
  } catch {}
  srv = spawn("python3", [path.join(WEB, "serve.py")], { stdio: "ignore" });
  for (let i = 0; i < 30; i++) {
    try {
      const r = await fetch("http://127.0.0.1:8080/index.html");
      if (r.ok) return;
    } catch {}
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error("web/serve.py did not come up on :8080");
}

try {
  await ensureServer();
  for (const a of assetMatches) {
    const rel = a === "./" ? "" : a.slice(2);
    const res = await fetch(`http://127.0.0.1:8080/${rel}`, {
      headers: { "Accept-Encoding": "gzip, br" },
    });
    assert.equal(res.status, 200, `GET /${rel} failed`);
    if (rel.endsWith(".wasm")) {
      assert.equal(res.headers.get("content-type"), "application/wasm");
      assert.match(res.headers.get("vary") || "", /Accept-Encoding/i);
    }
  }
  console.log(`SMOKE PASS: ${assetMatches.length} assets, ${imports.length} WASM bindings, ${macts.length} mobile actions verified.`);
} finally {
  srv?.kill("SIGTERM");
}
