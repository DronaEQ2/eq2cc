import { esc } from "./common";

/** What became of the attacks that did not land, in the order of `Stat::missed` in the parser. */
const KINDS = [["resisted", "var(--k1)"], ["parried", "var(--k2)"], ["riposted", "var(--k3)"], ["dodged", "var(--k4)"], ["blocked", "var(--k5)"], ["missed", "var(--k6)"], ["stopped another way", "var(--k7)"]] as const;
const HIT = "var(--tried)", ZERO = "var(--zero)";
export type Tries = { hits: number; missed: number[]; zero: number };
const sum = (v: number[]) => v.reduce((a, b) => a + b, 0);
const tries = (t: Tries) => t.hits + sum(t.missed);
const share = (n: number, all: number) => { const v = n / all * 100; return v > 0 && v < .1 ? "&lt;0.1%" : n < all && v > 99.9 ? "99.9%" : `${v.toFixed(1)}%`; };
const dot = (c: string) => `<i class="dot2" style="background:${c}"></i>`;
/** Hits, hits for nothing, then each kind of miss. A rare kind still gets a sliver, so that it is seen. */
const bar = (t: Tries) => `<div class="tries">${[[t.hits - t.zero, HIT], [t.zero, ZERO], ...KINDS.map(([, c], i) => [t.missed[i], c])].filter(x => x[0]).map(([n, c], i) => `<i style="flex:${n};background:${c}${i ? ";min-width:3px" : ""}"></i>`).join("")}</div>`;

/** The line above the table: everything this person tried, or everything that was tried on them. */
export function line(rows: Tries[], out: boolean) {
  const t: Tries = { hits: sum(rows.map(r => r.hits)), zero: sum(rows.map(r => r.zero)), missed: KINDS.map((_, i) => sum(rows.map(r => r.missed[i]))) }, all = tries(t);
  if (!all) return "";
  const part = (c: string, n: string, what: string) => `<span>${dot(c)}<b>${n}</b> <span class="mut">${what}</span></span>`;
  return `<div class="allmiss"><div><span><b>${all.toLocaleString("en")}</b> <span class="mut">${out ? all === 1 ? "try" : "tries" : all === 1 ? "attack" : "attacks"}</span></span>${part(HIT, share(t.hits, all), "hit")}${t.zero ? part(ZERO, String(t.zero), "of them for 0 damage") : ""}${KINDS.map(([k, c], i) => t.missed[i] ? part(c, String(t.missed[i]), `${k} ${share(t.missed[i], all)}`) : "").join("")}</div>${bar(t)}</div>`;
}
/** The same for one ability, shown while pointing at its To hit number. */
export function card(r: Tries & { name: string; from: string | null }, out: boolean) {
  const all = tries(r), one = (c: string, k: string, n: number) => n ? `<div>${dot(c)}<span>${k}</span><b>${n}</b><em>${share(n, all)}</em></div>` : "";
  return `<h4>${esc(r.name[0].toUpperCase() + r.name.slice(1))}</h4><p>${r.from && r.from !== "Unknown" ? `${esc(r.from)}: ` : ""}${all.toLocaleString("en")} ${out ? all === 1 ? "try" : "tries" : all === 1 ? "attack" : "attacks"}, ${share(r.hits, all)} hit</p>${bar(r)}${one(HIT, r.zero ? "Hit for damage" : "Hit", r.hits - r.zero)}${one(ZERO, "Hit for 0 damage", r.zero)}${KINDS.map(([k, c], i) => one(c, k[0].toUpperCase() + k.slice(1), r.missed[i])).join("")}`;
}
