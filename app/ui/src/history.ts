/** The list of past fights at the left of the details window. */
import { invoke } from "@tauri-apps/api/core";
import { badge, clock, day, esc, num, time, type Outcome } from "./common";
import type { Key } from "./details";

type Entry = Key & { title: string; named: boolean; outcome: Outcome; secs: number; dps: number; deaths: number };
type Visit = { zone: string; server: string; me: string; start: number; last: number; fights: Entry[] };
type History = { visits: Visit[]; more: boolean; busy: boolean; error: string | null; folder: string };
const SHOW = { bosses: "Bosses", everything: "Everything", wipes: "Wipes" } as const, STEP = 120;

let show: keyof typeof SHOW = "bosses", limit = STEP, at: History | null = null;
/** Zone visits that are folded up, by when they began and whose they are. */
const folded = new Set<string>();
const fold = (v: Visit) => `${v.server}|${v.me}|${v.last}`;
export const busy = () => at?.busy ?? true;
export const filter = {
  error: "",
  /** The fight below this one, or the one above it if it was the last. */
  after(k: Key): Key | null {
    const all = (at?.visits ?? []).flatMap(v => v.fights), i = all.findIndex(f => f.start === k.start && f.me === k.me && f.server === k.server), f = all[i + 1] ?? all[i - 1];
    return i >= 0 && f ? { server: f.server, me: f.me, start: f.start } : null;
  },
};
/** "The Duchy of the Dead: Inhumed Gardens [Heroic] 2" -> "Inhumed Gardens [Heroic]" */
const place = (z: string) => z.replace(/^.*?: /, "").replace(/ \d+$/, "") || "Unknown zone";

export async function history(shown: Key | null, whole: number | null) {
  at = await invoke<History>("history", { show, limit });
  const same = (f: Key) => shown !== null && f.start === shown.start && f.me === shown.me && f.server === shown.server;
  // Names only matter if there is more than one character in the list.
  const several = new Set(at.visits.map(v => `${v.server}|${v.me}`)).size > 1, today = day(Date.now() / 1000);
  const visits = at.visits.map((v, i) => {
    const shut = folded.has(fold(v)), d = day(v.start);
    const head = `<div class="visit"><button class="fold" data-fold="${esc(fold(v))}" title="${esc(v.zone)}"><i>${shut ? "▸" : "▾"}</i><span>${esc(place(v.zone))}</span></button><span class="mut">${d === today ? "today" : d}${several ? `, ${esc(v.me)}` : ""}</span><button class="tb${whole !== null && whole === v.start ? " on" : ""}" data-whole="${i}" title="Everything in this visit added up, small fights too">Total</button></div>`;
    return head + (shut ? "" : v.fights.map((f, j) => `<div class="fight${same(f) ? " on" : ""}" data-fight="${i}.${j}">${badge(f.outcome)}<span class="tx"><b>${esc(f.title[0].toUpperCase() + f.title.slice(1))}</b><small>${clock(f.start)}, ${time(f.secs)}${f.deaths ? `<em>☠ ${f.deaths}</em>` : ""}</small></span><span class="big">${num(f.dps)}</span></div>`).join(""));
  }).join("");
  const wrong = filter.error || (at.error ? `Fights cannot be saved in ${at.folder}. ${at.error}` : "");
  const empty = at.busy ? "" : `<div class="msg mut">${show === "wipes" ? "No wipes." : show === "bosses" ? "No boss fights. All others are under Everything." : "No fights saved yet."}</div>`;
  return `<div class="views">${(Object.keys(SHOW) as (keyof typeof SHOW)[]).map(k => `<button class="tb${k === show ? " on" : ""}" data-show="${k}">${SHOW[k]}</button>`).join("")}</div>${wrong ? `<div class="msg warn">${esc(wrong)}</div>` : ""}${at.busy ? `<div class="msg mut">Reading your logs…</div>` : ""}<div class="scroll">${visits || empty}${at.more ? `<button class="tb more" data-more>Show older fights</button>` : ""}</div>
    <div class="ft"><button class="tb" data-folder title="${esc(at.folder)}">Open the folder</button><span class="mut">Your DPS</span></div>`;
}
/** What was pressed in the list. Something to wait for, or null if a redraw is enough. */
export function pressed(b: HTMLElement): Promise<unknown> | null {
  const d = b.dataset, v = at?.visits ?? []; filter.error = "";
  if (d.show) { show = d.show as typeof show; limit = STEP; }
  else if (d.more !== undefined) limit += STEP * 2;
  else if (d.fold) { if (!folded.delete(d.fold)) folded.add(d.fold); }
  else if (d.folder !== undefined) return invoke("show_folder");
  else if (d.whole) { const x = v[Number(d.whole)]; return invoke("open_zone", { server: x.server, me: x.me, start: x.start, last: x.last, zone: place(x.zone) }); }
  else if (d.fight) { const [i, j] = d.fight.split(".").map(Number), f = v[i].fights[j]; return invoke("open_fight", { key: { server: f.server, me: f.me, start: f.start } }); }
  return null;
}
