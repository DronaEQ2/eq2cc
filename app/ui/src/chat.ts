import { num, present, time, type Fight, type Player } from "./common";

export type Tab = "DPS" | "HPS" | "Cures" | "All";
export type Sort = "dps" | "hps" | "det" | "curse";
/** What the game's chat box takes in one paste. ACT's help says "about 250". Every line break counts as two. */
export const LONGEST = 250;
const BREAK = "\r\n";

export const cured = (det: number, curse: number) => [det && `${det} det`, curse && `${curse} curse`].filter(Boolean).join(" ");
const sum = (list: Player[], g: (p: Player) => number) => list.reduce((s, p) => s + g(p), 0);
/** Whole numbers only, as on the meter: less than 1 a second is shown as 0. */
const some = (v: number) => v >= 1;

/** The tab on show, one line for each person: the game's chat posts every line by itself. */
export function lines(f: Fight, tab: Tab, sort: Sort) {
  const list = present(f), how = f.live ? " so far" : f.outcome === "Ended" ? "" : ` ${f.outcome.toLowerCase()}`, head = `${f.title} ${time(f.secs)}${how} | `;
  const det = sum(list, p => p.det), curse = sum(list, p => p.curse), dps = sum(list, p => p.dps), hps = sum(list, p => p.hps);
  const fits = (l: string[]) => l.join(BREAK).length <= LONGEST;
  /** Only for a group too big for the chat box even at its shortest. */
  const cut = (l: string[]) => { let n = 0; while (!fits(n ? [...l, `+${n} more`] : l) && l.length > 2) { l.pop(); n++; } return (n ? [...l, `+${n} more`] : l).join(BREAK); };

  if (tab !== "All") {
    const value = (p: Player) => tab === "DPS" ? p.dps : tab === "HPS" ? p.hps : p.det + p.curse, all = sum(list, value);
    const who = list.filter(p => some(value(p))).sort((a, b) => value(b) - value(a));
    const top = head + (tab === "Cures" ? `Group ${cured(det, curse) || "0"}` : `Group ${num(all)} ${tab}`);
    const make = (share: boolean) => [top, ...who.map((p, i) => `${i + 1}. ${p.name} ${tab === "Cures" ? cured(p.det, p.curse) : num(value(p)) + (share ? ` ${(value(p) / all * 100).toFixed(0)}%` : "")}`)];
    return fits(make(true)) ? make(true).join(BREAK) : cut(make(false));
  }
  // Everything about everyone. If that is too long, the parts that matter least go first, but nobody loses their last one.
  type Part = { text: string; share: number };
  const who = list.map(p => ({ name: p.name, by: p[sort], parts: [
    some(p.dps) && { text: num(p.dps), share: p.dps / dps }, some(p.hps) && { text: `${num(p.hps)} HPS`, share: p.hps / hps },
    p.det + p.curse > 0 && { text: cured(p.det, p.curse), share: Math.max(p.det / (det || 1), p.curse / (curse || 1)) },
  ].filter(Boolean) as Part[] })).filter(p => p.parts.length).sort((a, b) => b.by - a.by);
  const make = () => [`${head}${num(dps)} DPS, ${num(hps)} HPS`, ...who.map(p => `${p.name} ${p.parts.map(x => x.text).join(" | ")}`)];
  while (!fits(make())) {
    const least = who.filter(p => p.parts.length > 1).flatMap(p => p.parts.map(x => ({ p, x }))).sort((a, b) => a.x.share - b.x.share)[0];
    if (!least) break;
    least.p.parts = least.p.parts.filter(x => x !== least.x);
  }
  return cut(make());
}
