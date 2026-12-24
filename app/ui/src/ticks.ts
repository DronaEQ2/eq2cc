import { esc } from "./common";

/** What something that works over time did. `each`: the number of the cast, and its ticks on one target. */
export type Ticks = { ticks: number; casts: number; full: number; most: number; doubled: [number, number] | null; each: [number, number][]; cast: boolean };
const some = (n: number, what: string) => `${n.toLocaleString("en")} ${what}${n === 1 ? "" : "s"}`;
/** Not every ability is cast: some set themselves off, and the log does not say which. */
const word = (t: Ticks) => t.cast ? "cast" : "use";
const ROWS = 8;

/** Beside the damage type, under the ability's name. */
export const under = (t: Ticks) => `<span class="ticks">${some(t.ticks, "tick")}, ${some(t.casts, word(t))}</span>`;

/** Shown while pointing at the Hits number. */
export function ticksCard(name: string, hits: number, t: Ticks, heal: boolean) {
  const line = (k: string, v: number, x: string) => `<div><span>${k}</span><b>${v.toLocaleString("en")}</b><em>${x}</em></div>`, w = word(t);
  const targets = t.each.length > t.casts, last = t.each.length - ROWS;
  const rows = t.each.slice(0, last === 1 ? ROWS + 1 : ROWS).map(([c, n], i, all) => `<div class="run"><u>${i && all[i - 1][0] === c ? "" : c}</u>${Array.from({ length: Math.max(n, t.full) }, (_, k) => `<i${k < n ? ` class="on"` : ""}></i>`).join("")}<em>${n}</em></div>`).join("");
  return `<h4>${esc(name)}</h4><p>${some(hits, heal ? "heal" : "hit")} in the log</p>${line(w === "cast" ? "Casts" : "Uses", t.casts, "")}${line(heal ? "Ticks that healed" : "Ticks", t.ticks, `of ${t.most.toLocaleString("en")}`)}${t.doubled === null ? "" : line("Doubled ticks", t.doubled[0], `of ${t.doubled[1].toLocaleString("en")}`)}`
    + `<p class="how">Ticks of each ${w}${targets ? " on each target" : ""}, ${t.full} is a full one</p>${rows}${last > 1 ? `<p class="how">and ${last.toLocaleString("en")} more</p>` : ""}${heal ? `<p class="how">Empty: everybody had full health, which the log does not write, or the cast was cut short.</p>` : ""}`;
}
/** After a click on a Hits number that has no ticks: why not. */
export const noTicks = (name: string, hits: number, by: boolean, ward: boolean, heal: boolean) => `<h4>${esc(name[0].toUpperCase() + name.slice(1))}</h4><p>${some(hits, heal ? "heal" : "hit")} in the log</p><p class="how">${!by ? "Ticks are only counted for what somebody does, not for what is done to them." : ward ? "A ward. It stops damage and has no ticks." : "No ticks to show. It works at once, or the log is not clear enough to tell its casts apart."}</p>`;
