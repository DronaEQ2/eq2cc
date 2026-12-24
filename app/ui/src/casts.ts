/** The card of an ADC number: every cast, and why some do not count. */
import { esc, time } from "./common";

export type Cast = { at: number; on: string; hits: number; missed: boolean; doubled: boolean | null; why: string | null };
const YES = "rgb(var(--green))", NO = "var(--single)", OUT = "var(--dim)", ROWS = 8;
const some = (n: number, what: string) => `${n.toLocaleString("en")} ${what}${n === 1 ? "" : "s"}`;
const dot = (c: string) => `<i class="dot2" style="background:${c}"></i>`;

/** `lines`: how many hits one normal cast writes, for direct attacks. The log does not mark their double. `single`: one ability, and not all of them together. */
export function castsCard(name: string, hits: number, casts: Cast[], lines: number | null, over: boolean, single = true) {
  const yes = casts.filter(c => c.doubled === true).length, no = casts.filter(c => c.doubled === false).length, out = new Map<string, number>();
  for (const c of casts) if (c.doubled === null) out.set(c.why ?? "not known", (out.get(c.why ?? "not known") ?? 0) + 1);
  const left = casts.length - yes - no, line = (c: string, k: string, n: number) => `<div>${dot(c)}<span>${k}</span><b>${n.toLocaleString("en")}</b></div>`;
  const how = !single ? "" : lines ? `One cast is ${some(lines, "hit")}, a doubled one ${lines * 2}.` : over ? "One cast is all its ticks. If it is doubled, every tick hits twice." : "A doubled cast hits again at once. The game marks that hit.";
  const rows = single && casts.length <= ROWS ? casts.map(c => `<div class="cast"><u>${time(c.at)}</u><span>${esc(c.on)}</span><em>${c.missed ? `${c.hits} ${c.hits === 1 ? "try" : "tries"}` : some(c.hits, "hit")}</em><b style="color:${c.doubled ? "var(--good)" : c.doubled === false ? "var(--amber)" : "var(--mut)"}">${c.doubled ? "doubled" : c.doubled === false ? "not doubled" : esc(c.why ?? "not known")}</b></div>`).join("") : "";
  const targets = casts.some((c, i) => i > 0 && casts[i - 1].at === c.at && casts[i - 1].on !== c.on) ? ", each target counted" : "";
  if (!casts.length) return `<h4>${esc(name)}</h4><p>It never landed in this fight, so there is nothing to judge.</p>`;
  return `<h4>${esc(name)}</h4><p>${some(casts.length, "cast")}${targets}, ${some(hits, "hit")}</p>${how ? `<p class="how">${how}</p>` : ""}${rows}<div class="tries" style="margin-top:9px">${[[yes, YES], [no, NO], [left, OUT]].filter(x => x[0]).map(([n, c]) => `<i style="flex:${n};background:${c}"></i>`).join("")}</div>`
    + line(YES, "Doubled", yes) + line(NO, "Not doubled", no) + [...out].sort((a, b) => b[1] - a[1]).map(([k, n]) => line(OUT, `Left out: ${esc(k)}`, n)).join("")
    + (left ? `<p class="how">Left out, because the second hit may be what is missing.</p>` : "");
}
export const noDouble = (name: string) => `<h4>${esc(name)}</h4><p class="how">It does not double cast, as far as your fights show.</p>`;
