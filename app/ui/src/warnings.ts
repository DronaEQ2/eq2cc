/** What a boss does, as a list with a switch on each line, and the bells in the story with the card one opens. All of it is learned from the fights with it.
 *  The list is in two places: the Warnings tab of a fight, and the Triggers window. */
import { invoke } from "@tauri-apps/api/core";
import { esc, num } from "./common";
import { alert, BELL, skulled, type Pic } from "./pictures";

/** \u0001 stands for somebody's name in it, \u0002 for that of whatever boss it is. */
export type Cue = { kind: "message"; text: string } | { kind: "says"; who: string; text: string } | { kind: "hit"; from: string; name: string };
export type Timing = { when: "after"; lo: number; hi: number; then: Cue | null } | { when: "told"; by: Cue; lo: number; hi: number } | { when: "every"; lo: number; hi: number } | { when: "unknown" };
export type When = { kind: "cue"; cue: Cue } | { kind: "chat" | "line"; text: string; regex: boolean } | { kind: "ability"; name: string; by: string } | { kind: "hand"; text: string } | { kind: "save" | "buff"; spell: string } | { kind: "shield"; sudden: boolean; off: string[] };
export type Place = { in: "general" } | { in: "class"; class: string } | { in: "zone"; zone: string } | { in: "boss"; boss: string; zones: string[] };
export type Whom = { who: "me" | "tank" | "healers" | "anybody" } | { who: "one"; name: string };
export type Play = { as: "any" | "healers" } | { as: "class"; class: string };
export type Trigger = { id: number; when: When; place: Place; on: boolean; words: string; voice: string; show: boolean; say: boolean; timer: boolean; secs?: [number, number]; sound: string; colour: number; early: boolean; early_secs: number; early_words: string; finish: boolean; anybody: boolean; whom: Whom; play: Play; note: string; from?: string };
export type Row = { cue: Cue; timing: Timing; label: "exact" | "range" | "message" | "nothing"; times: number; fights: number; of: number; died: number; people: number; most: number; sum: number; kind: string };
export type Item = Row & { trigger: Trigger | null; suggested: string; pic: Pic | null; then: Pic | null; below: string; any: boolean };
export type Page = { boss: string; place: string; items: Item[]; zones: string[] };

export const fresh = (when: When, place: Place, words: string, more: Partial<Trigger> = {}): Trigger => ({ id: 0, when, place, on: true, words, voice: "", show: true, say: true, timer: false, sound: "", colour: 0, early: false, early_secs: 3, early_words: "", finish: false, anybody: false, whom: { who: "anybody" }, play: { as: "any" }, note: "", ...more });

let list: Page | null = null, open: number | null = null;
export const load = async () => { const l = await invoke<Page | null>("warnings"); if (l?.boss !== list?.boss || l?.place !== list?.place) open = null; list = l; return !!l; };
export const count = () => list?.items.filter(i => i.trigger?.on).length ?? 0;
export const forgetCard = () => { open = null; };

const LABEL = { exact: "It always comes this long after", range: "It comes somewhere between these times", message: "You are warned when the message comes", nothing: "It comes at any time. You are told when it lands" } as const;
/** Up to a minute and a half in seconds, longer in minutes. */
export const long = (s: number) => s <= 90 ? `${s} s` : s % 60 ? `${Math.floor(s / 60)} min ${s % 60}` : `${s / 60} min`;
export const span = (t: { lo: number; hi: number }) => t.lo === t.hi ? long(t.lo) : t.hi <= 90 ? `${t.lo} – ${t.hi} s` : `${long(t.lo)} – ${long(t.hi)}`;
const times = (n: number) => n === 1 ? "once" : `${n} times`;
const BOSS = /\u0002('s)?/g;
export const plain = (c: Cue) => (c.kind === "hit" ? c.name : c.kind === "message" ? c.text : /^says?, "(.*)"$/.exec(c.text)?.[1] ?? `${c.who} ${c.text}`).replace(BOSS, "The boss$1");
export const someone = (html: string) => html.replace(/\u0001/g, `<span class="warn">somebody</span>`);
export const named = (c: Cue) => c.kind !== "hit" && c.text.includes("\u0001");
/** With a number that means something: not for what comes together with its message. */
export const counts = (i: Row) => i.timing.when !== "unknown" && !(i.timing.when === "told" && i.timing.hi <= 1);

/** The same thing, also if a name in it was not known to be one in that fight. */
function same(row: Cue, c: Cue) {
  if (row.kind !== c.kind) return false;
  if (row.kind === "hit") return c.kind === "hit" && row.name === c.name && row.from === c.from;
  if (c.kind === "hit" || row.kind === "says" && c.kind === "says" && row.who !== c.who) return false;
  return row.text === c.text || row.text.includes("\u0001") && new RegExp(`^${row.text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/\u0001/g, "\\p{L}+")}$`, "u").test(c.text);
}
export const find = (c: Cue | null) => c && list ? list.items.findIndex(i => same(i.cue, c)) : -1;

/** The trigger of a line, or the one it would be. */
export const usual = (i: Item, p: Page): Trigger => i.trigger ?? fresh({ kind: "cue", cue: i.cue }, p.boss ? { in: "boss", boss: p.boss, zones: [p.place] } : { in: "general" }, i.suggested, { on: false, timer: counts(i) });
/** The switch is only on as long as something is left to do. */
export async function change(i: Item, p: Page, by: Partial<Trigger>) {
  const t = { ...usual(i, p), ...by }; if (!t.words.trim()) t.words = i.suggested;
  if (t.on && !t.show && !t.say) { t.on = false; t.show = t.say = true; }
  if (by.on === false && await leftover(t, usual({ ...i, trigger: null }, p))) { i.trigger = null; return usual(i, p); }
  i.trigger = t; t.id = await invoke<number>("set_trigger", { trigger: t }); return t;
}
/** Switched on and off again without changing anything: that is nothing to keep, or the list of one's own fills up with what was only tried. */
export async function leftover(t: Trigger, was: Trigger) {
  if (t.from || t.secs || (Object.keys(was) as (keyof Trigger)[]).some(k => k !== "id" && k !== "on" && JSON.stringify(t[k]) !== JSON.stringify(was[k]))) return false;
  if (t.id) await invoke("drop_trigger", { id: t.id }); return true;
}

export function bell(c: Cue | null) {
  const at = find(c); if (at < 0) return "";
  const on = !!list!.items[at].trigger?.on; return `<button class="bell${on ? " set" : ""}" data-bell="${at}" title="${on ? "You are warned of this. Click to change it" : "Warn me next time"}">${BELL(on)}</button>`;
}

/** When it comes, in words. */
export function when(i: Row): string {
  const t = i.timing;
  if (t.when === "after") return t.then ? `<b>${esc(plain(t.then))}</b> ${span(t)} later` : `you died ${span(t)} later, ${times(i.died)}`;
  if (t.when === "told") return t.hi <= 1 ? `comes with “${someone(esc(plain(t.by)))}”` : `${span(t)} after “${someone(esc(plain(t.by)))}”`;
  return t.when === "every" ? `again after ${span(t)}` : "";
}
export const seen = (i: Row) => i.times ? `seen ${times(i.times)}${i.of > 1 ? ` in ${i.fights} of ${i.of} fights` : ""}` : "not seen in your saved fights";
const harm = (i: Row) => i.most ? `up to ${num(i.most)}${i.people > 1 ? ` on ${i.people} of you` : ""}` : "";
const pill = (i: Item) => { const s = i.trigger?.secs; return s ? span({ lo: s[0], hi: s[1] }) : counts(i) ? span(i.timing as { lo: number; hi: number }) : i.label === "nothing" ? "No pattern" : "Message"; };

/** The lines of a boss. One switch each; a click anywhere else opens it. */
export const rows = async (p: Page) => (await Promise.all(p.items.map(async (i, at) => {
  const on = !!i.trigger?.on, small = [when(i), harm(i), i.cue.kind === "hit" && p.boss && i.cue.from !== p.boss ? `from ${esc(i.cue.from)}` : "", seen(i)].filter(Boolean).join(" &nbsp;·&nbsp; ");
  return `<div class="wrow go" data-item="${at}">${i.pic ? await skulled(i.pic) : alert()}<span class="tx">${someone(esc(plain(i.cue)))}<small>${small}</small></span><span class="kinds"><i class="${i.label}" title="${LABEL[i.label]}">${pill(i)}</i></span><span class="mine">${on ? esc(i.trigger!.words) : i.any ? `<span title="It is on for any boss, under General">on for any boss</span>` : ""}</span><button class="sw${on ? "" : " off"}" data-warn="on" data-at="${at}" role="switch" aria-checked="${on}"></button></div>`;
}))).join("");

export async function warningsPage() {
  const l = list!, set = count();
  return `<div class="list"><div class="wtop"><span class="mut">What ${esc(l.boss)} does and says, learned from your ${l.items[0]?.of === 1 ? "fight" : `${l.items[0]?.of ?? 0} fights`} here. Click a line to change its words or its timer.</span><button class="tb${set ? "" : " idle"}" data-warn="test" title="${set ? "Shows and says what you switched on" : "Switch something on first"}">Test</button><button class="tb" data-warn="open">All triggers</button></div>${await rows(l) || `<div class="msg mut">Nothing yet. It fills up with every fight that is saved.</div>`}</div>`;
}
const spot = (l: Page) => `b:${l.boss}|${l.place}`;

const sw = (what: string, at: number, on: boolean) => `<button class="sw${on ? "" : " off"}" data-warn="${what}" data-at="${at}" role="switch" aria-checked="${on}"></button>`;
/** The card beside the story, for the bell that was clicked. */
export async function cardHtml() {
  const l = list, i = open !== null ? l?.items[open] : undefined; if (!i || !l || open === null) return "";
  const at = open, c = usual(i, l), t = i.timing, on = (k: "show" | "say" | "timer") => c.on && c[k];
  const lead = i.pic || !i.then ? null : i.then, pic = lead ? await skulled(lead) : i.pic ? await skulled(i.pic) : alert();
  const n = counts(i) && on("timer") ? "lo" in t && t.when !== "every" ? String(t.lo) : "5" : "";
  const what = t.when === "after" && t.then ? `Countdown to ${plain(t.then)}` : t.when === "after" ? "Countdown to when you died" : t.when === "told" ? "Countdown to the hit" : "Countdown to the next one";
  return `<h4>Warn me next time</h4><p>${someone(esc(plain(i.cue)))}<br>${[seen(i), i.died && t.when !== "after" ? `you died soon after it ${times(i.died)}` : when(i)].filter(Boolean).join(", ")}</p>
    <div><span>Big text</span><label class="fld cryin">${pic}<input class="bare" data-words="${at}" maxlength="40" spellcheck="false" value="${esc(i.trigger?.words ?? "")}" placeholder="${esc(i.suggested)}">${n ? `<b>${n}</b>` : ""}</label>${sw("show", at, on("show"))}</div>
    <div><span>Say it</span><span class="fld said">${esc(c.voice || c.words)}<button data-warn="listen" data-at="${at}">▶ listen</button></span>${sw("say", at, on("say"))}</div>
    ${counts(i) ? `<div><span>${esc(what)}<small>learned from your fights</small></span><b>${"lo" in t ? span(t) : ""}</b>${sw("timer", at, on("timer"))}</div>` : ""}
    ${named(i.cue) ? `<div><span>Also when it is not you<small>it names one of the group</small></span>${sw("anybody", at, c.on && c.anybody)}</div>` : ""}
    <div><span></span><button class="tb" data-warn="more" data-at="${at}">More options</button></div>`;
}
export const cardAt = () => open;

/** What was pressed. True if it was something of ours. */
export async function press(b: HTMLElement): Promise<boolean> {
  const d = b.dataset, at = Number(d.at ?? d.bell ?? d.item), i = list?.items[at];
  if (d.bell !== undefined && i) { if (open === at) open = null; else { open = at; if (!i.trigger?.on) await change(i, list!, { on: true }); } return true; }
  if (d.warn === "test") { const on = list!.items.flatMap(x => x.trigger?.on ? [x.trigger] : []); if (on.length) void invoke("try_out", { list: on }); return true; }
  if (d.warn === "open") { void invoke("open_triggers", { at: spot(list!) }); return true; }
  if (d.item !== undefined && !d.warn || d.warn === "more") { if (i) void invoke("open_triggers", { at: i.trigger ? `t:${i.trigger.id}` : `${spot(list!)}|${at}` }); return true; }
  if (!d.warn || !i) return !!d.warn;
  if (d.warn === "listen") { const t = usual(i, list!); void invoke("say", { words: t.voice || t.words }); }
  else if (d.warn === "on") await change(i, list!, { on: !usual(i, list!).on });
  else { const k = d.warn as "show" | "say" | "timer" | "anybody", c = usual(i, list!); await change(i, list!, c.on ? { [k]: !c[k] } : { on: true, show: k !== "say", say: k === "say", timer: k === "timer" && counts(i), anybody: k === "anybody" }); }
  return true;
}
/** Somebody wrote their own words for one. */
export async function wrote(e: HTMLInputElement) { const at = Number(e.dataset.words), i = list?.items[at]; if (i && e.value.trim() !== (i.trigger?.words ?? "")) await change(i, list!, { words: e.value.trim(), on: i.trigger?.on ?? !!e.value.trim() }); }
