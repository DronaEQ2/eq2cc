// Checks the text of the copy button. Usage: node tools/check_chat.mjs [fights.jsonl]   PASS or FAIL.
// Made-up groups always; with a file, every fight in it too (one JSON fight on each line, as the parser's example program writes them).
import { readFileSync } from "node:fs";
const root = new URL("../app/", import.meta.url), here = u => decodeURIComponent(u.pathname).replace(/^\/(\w:)/, "$1");
const { build } = await import(new URL("node_modules/vite/dist/node/index.js", root));
const made = await build({ configFile: false, logLevel: "error", root: here(root), ssr: { noExternal: true }, build: { ssr: here(new URL("ui/src/chat.ts", root)), write: false } });
const js = made.output[0].code;
const { lines, LONGEST } = await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));

let bad = 0, n = 0, longest = 0, without = 0, more = 0;
const fail = (why, s) => { if (bad++ < 5) console.log("FAIL", why, "\n" + s); };
const what = { DPS: p => p.dps, HPS: p => p.hps, Cures: p => p.det + p.curse }, BY = { All: ["dps", "hps", "det", "curse"] };
function check(f, small) {
  for (const tab of ["DPS", "HPS", "Cures", "All"]) for (const sort of BY[tab] ?? ["dps"]) {
    const s = lines(f, tab, sort), l = s.split("\r\n"); n++; longest = Math.max(longest, s.length);
    const who = f.players.filter(p => tab === "All" ? p.dps >= 1 || p.hps >= 1 || p.det + p.curse > 0 : what[tab](p) >= 1);
    if (s.length > LONGEST) fail(`too long: ${s.length}`, s);
    if (/undefined|NaN|Infinity|\n\n/.test(s) || l.some(x => !x.trim() || x !== x.trim())) fail("broken text", s);
    const cut = /^\+(\d+) more$/.exec(l.at(-1)); if (cut) more++;
    if (l.length - 1 - (cut ? 1 : 0) + (cut ? Number(cut[1]) : 0) !== who.length) fail(`${who.length} people`, s);
    if (small && (cut || who.some(p => !l.slice(1).some(x => x.replace(/^\d+\. /, "").startsWith(p.name + " "))))) fail("somebody is missing", s);
    if (tab === "All" && who.some(p => p.hps >= 1) && !cut && l.filter(x => x.includes("HPS")).length - 1 < who.filter(p => p.hps >= 1).length) without++;
  }
}
const one = (name, dps, hps = 0, det = 0, curse = 0) => ({ name, dps, hps, det, curse, damage: dps * 100, healing: hps * 100, taken: 0 });
const group = [one("Aaronimus", 5.6e12, 6.33e8), one("Bellaveth", 3.9e12, 1.85e8, 7), one("Corvinoth", 1.4e12, 2.1e9, 1), one("Dalinaria", 1.1e12, 4.6e9, 143, 17), one("Elderwyck", 7.42e11, 2.9e8), one("Fennimora Vale", 5.4e6, 1.41e8, 128)];
const f = (players, more = {}) => ({ title: "Baron Ferrothax the Unforgiving", secs: 1450, live: false, outcome: "Wipe", players, ...more });
check(f(group), true); check(f(group, { live: true }), true); check(f([one("Solo", 1e9)]), true); check(f([one("Solo", 0.4, 0, 0, 1)]), true); check(f([]), true);
check(f(Array.from({ length: 24 }, (_, i) => one(`Raider${i}`, 1e12 / (i + 1), 1e9 * i, i, i % 3))), false);
console.log(lines(f(group), "All", "dps") + `\n(${lines(f(group), "All", "dps").length} characters)\n`);
const file = process.argv[2];
if (file) { const all = readFileSync(file, "utf8").trim().split("\n").map(x => JSON.parse(x)); for (const x of all) check(x, x.players.length <= 6); console.log(all.length, "fights from the file");
  const big = all.filter(x => x.title.startsWith("Desecratia")).at(-1); if (big) for (const t of ["DPS", "Cures", "All"]) console.log(lines(big, t, "dps") + "\n"); }
console.log(bad ? `FAIL ${bad} of ${n}` : "PASS", `${n} texts, longest ${longest} of ${LONGEST} characters, ${without} with some small numbers left out, ${more} with "+n more"`); process.exit(bad ? 1 : 0);
