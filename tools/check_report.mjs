// Prints what the wipe report says about every wipe in a log, in the words the window uses, and checks the words. PASS or FAIL.
// target/release/examples/why <log file> json > wipes.jsonl;  node tools/check_report.mjs wipes.jsonl     Real names stay on this computer.
import fs from "node:fs"; import path from "node:path"; import { pathToFileURL } from "node:url"; import os from "node:os";
const { build } = await import(pathToFileURL(path.resolve("app/node_modules/vite/dist/node/index.js")));
const out = fs.mkdtempSync(path.join(os.tmpdir(), "eq2words-"));
await build({ configFile: false, logLevel: "error", build: { outDir: out, emptyOutDir: true, lib: { entry: path.resolve("app/ui/src/report.ts"), formats: ["es"], fileName: "report" } } });
const f = fs.readdirSync(out).find(x => x.startsWith("report")), { words } = await import(pathToFileURL(path.join(out, f)));
let n = 0, bad = 0;
for (const l of fs.readFileSync(process.argv[2], "utf8").trim().split(/\r?\n/)) {
  const { title, secs, report: r } = JSON.parse(l); console.log(`\n${title}, ${secs} s, ${r.rows.length} deaths, ${r.kills} kills${r.gave_up === null ? "" : `, gave up at ${r.gave_up}`}`);
  for (const x of r.reasons) { const [a, b] = words(x, r.kills, r.rows.length); n++; if (/undefined|NaN|null|Infinity|  /.test(a + b) || !b.endsWith(".")) { bad++; console.log("  BAD"); } console.log(`  ${a}\n     ${b}`); }
}
console.log(`\n${bad || !n ? "FAIL" : "PASS"} ${n} reasons, ${bad} badly worded`); process.exit(bad || !n ? 1 : 0);
