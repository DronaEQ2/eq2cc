/** The Library tab of the Triggers window: what others made, to pick from, and sending in one's own. The left list and the right side are drawn here, `triggers.ts` puts them into the window. */
import { invoke } from "@tauri-apps/api/core";
import { esc } from "./common";
import { drawn, type Pic } from "./pictures";
import { long, plain, someone, span, type Place, type Trigger } from "./warnings";

type Way = { t: Trigger; by: string; people: number; at: string };
export type Entry = { key: string; place: Place; ways: Way[]; lo: number | null; hi: number | null; with: string[]; people: number; at: string; lib: string; ours: boolean; times: number | null; pic: Pic | null; problem: string | null; have: number | null; news: number | null; /** It weakens an enemy. */ debuff: boolean };
export type Lib = { at: string; name: string; on: boolean; ours: boolean; count: number; wrong: string | null };
export type View = { on: boolean; auto: boolean; nick: string; busy: boolean; looked: number; libs: Lib[]; list: Entry[] };
type Mine = { id: number; t: Trigger; lo: number | null; hi: number | null; pic: Pic | null; state: "new" | "words" | "there"; words: string; name: [string, string, string] | null };
type Sending = { nick: string; list: Mine[]; libs: [string, string][] };
/** What the window lends: its folds, its search and how it writes things. */
export type Tools = { search: () => string; has: (...s: string[]) => boolean; head: (key: string, name: string, count: string, usual: boolean, body: string) => string; isOpen: (key: string, usual: boolean) => boolean; bar: (c: string) => string; zoneName: (z: string) => string; short: (z: string) => string; version: (z: string) => string; upper: (s: string) => string; sorted: (z: string[]) => string[]; kinds: (z: string[]) => { buttons: string; wanted: (z: string) => boolean }; does: (t: Trigger, lo: number | null, hi: number | null) => string; draw: () => Promise<void>; go: (of: string, send?: boolean) => void };
/** Who is where, and what the player has. */
export type Here = { zone: string; class: string; group: string[]; list: Trigger[] };

let view: View | null = null, stale = true;
export const spoil = () => { stale = true; };
export async function load() { if (stale || !view) { stale = false; view = await invoke<View>("library", { list: true }); } return view; }
/** True once, when the first entries have come: then the page goes to where the player is, as if it had just been opened. */
let bare = true;
export const arrived = () => { const was = bare; bare = !view?.on || !view.list.length; return was && !bare; };
export const look = (force: boolean) => void invoke("library_look", { force });

/** What was on the page before is no news any more. */
const seen = new Set<string>(JSON.parse(localStorage.getItem("librarySeen") ?? "[]") as string[]);
export function left(of: string) { const n = seen.size; for (const e of view?.list ?? []) if (inside(e, of)) seen.add(e.key); if (seen.size !== n) localStorage.setItem("librarySeen", JSON.stringify([...seen].slice(-6000))); }
const off = new Set<string>(), way = new Map<string, number>(), heard = new Map<string, number>(); let open = "", told = "";
export const reset = () => { open = ""; told = ""; };

const zones = (p: Place) => p.in === "zone" ? [p.zone] : p.in === "boss" ? p.zones : [];
/** "z|zone", "c|class", "g|boss", "g|else", "news", "all". */
const belongs = (t: Trigger, of: string) => { const [k, v] = [of.split("|")[0], of.slice(of.indexOf("|") + 1)], p = t.place; return of === "all" || (k === "z" ? zones(p).includes(v) : k === "c" ? p.in === "class" && p.class === v || !!v && t.play.as === "class" && t.play.class === v : k === "g" && p.in === "general" && (t.when.kind === "cue") === (v === "boss")); };
const inside = (e: Entry, of: string) => of === "news" ? e.news !== null : belongs(e.ways[0].t, of);
const free = (e: Entry) => e.have === null && !e.problem, isNew = (e: Entry) => free(e) && !seen.has(e.key);
const words = (t: Trigger) => t.when.kind === "cue" ? plain(t.when.cue) : "text" in t.when ? t.when.text : "spell" in t.when ? t.when.spell : "name" in t.when ? t.when.name : "";
const hit = (e: Entry, h: Tools) => h.has(words(e.ways[0].t), ...e.ways.flatMap(w => [w.t.words, w.t.voice, w.by]), e.place.in === "boss" ? e.place.boss : e.place.in === "class" ? e.place.class : "", ...zones(e.place));
const times = (n: number) => n === 1 ? "once" : `${n} times`, many = (n: number, one: string, more = `${one}s`) => n === 1 ? `one ${one}` : `${n} ${more}`;

/** The parts that suit the player now: where they are, what they play, whom they play with. */
const suits = (b: Here) => [...new Set([b.zone && `z|${b.zone}`, b.class && `c|${b.class}`, ...b.group.map(c => `c|${c}`), "g|boss", "g|else"].filter(Boolean))];
export const news = (b: Here) => { const s = suits(b); return view?.on ? view.list.filter(e => e.news !== null || isNew(e) && s.some(of => inside(e, of))).length : 0; };
/** Where the tab begins: at the zone the player is in. */
export const first = (b: Here) => b.zone && view?.list.some(e => inside(e, `z|${b.zone}`)) ? `z|${b.zone}` : "home";

export function tree(b: Here, at: string, h: Tools) {
  if (!view?.on) return h.search() ? "" : `<div class="msg mut">Triggers from others are here once you switch the library on.</div>`;
  const all = view.list.filter(e => hit(e, h)), n = (of: string) => all.filter(e => inside(e, of)).length, note = (of: string) => { const l = all.filter(e => inside(e, of)), f = l.filter(isNew).length; return f && !h.search() ? `<b class="you">${f} new</b>` : l.length ? String(l.length) : "nothing yet"; };
  const row = (of: string, name: string, cls = "zn", more = "") => `<button class="${cls}${at === of ? " sel" : ""}" data-lib="${esc(of)}">${name}<em>${more}${note(of)}</em></button>`, zone = (z: string) => row(`z|${z}`, `<span>${h.zoneName(z)}</span>`), cls = (c: string, more = "") => row(`c|${c}`, c ? h.bar(c) : "Any class", c ? "bo" : "zn", more);
  const mates = b.group.filter(c => c !== b.class && n(`c|${c}`)), fresh = n("news");
  let html = h.search() ? "" : h.head("here", "For you now", "", true, (fresh ? row("news", "Written anew by its author") : "") + (b.zone ? zone(b.zone) : "") + (b.class && n(`c|${b.class}`) ? cls(b.class, "you, ") : "") + mates.map(c => cls(c, "in your group, ")).join("") + (!b.zone && !n(`c|${b.class}`) && !mates.length && !fresh ? `<div class="msg mut">Your zone and class come here when you are in the game.</div>` : ""));
  html += h.head("general", "General", "", true, [["g|boss", "Any boss"], ["g|else", "Anything else"]].filter(x => n(x[0])).map(x => row(x[0], x[1])).join(""));
  const classes = [...new Set(all.flatMap(e => e.place.in === "class" ? [e.place.class] : []))].sort((x, y) => Number(!!x) - Number(!!y) || Number(y === b.class) - Number(x === b.class) || x.localeCompare(y)), some = h.search() || h.isOpen("moreclasses", false) ? classes.length : 7;
  html += h.head("class", "Class", String(all.filter(e => e.place.in === "class").length), true, classes.slice(0, some).map(c => cls(c)).join("") + (classes.length > some ? `<button class="bo lkk" data-fold="l:moreclasses" data-open="">${many(classes.length - some, "more class", "more classes")}</button>` : ""));
  const where = h.sorted([...new Set(all.flatMap(e => zones(e.place)))]), k = h.kinds(where), shown = where.filter(k.wanted);
  html += h.head("zones", "Zones", where.length ? String(all.filter(e => zones(e.place).length).length) : "", true, where.length ? k.buttons + shown.map(zone).join("") + (h.search() && shown.length < where.length ? `<div class="msg mut">${many(where.length - shown.length, "more zone")} behind the buttons above.</div>` : "") : "");
  return html || (h.search() ? "" : `<div class="msg mut">${view.busy ? "Getting the library…" : "The library is empty."}</div>`);
}
/** Below the list: how old it is. */
export const foot = () => !view?.on ? "" : `<div class="lfoot"><span>${view.busy ? "Looking…" : view.libs.some(l => l.on && l.wrong) ? `<span class="warn">${many(view.libs.filter(l => l.on && l.wrong).length, "library could", "libraries could")} not be reached</span>` : view.looked ? `${upper(many(view.libs.filter(l => l.on).length, "library", "libraries"))}, looked at ${ago(view.looked)}` : ""}</span><button class="tb" data-libdo="again">Look again</button></div>`;
const ago = (t: number) => { const d = new Date(t * 1000), n = new Date(); return d.toDateString() === n.toDateString() ? `today ${d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}` : d.toLocaleDateString([], { day: "numeric", month: "short" }); };
const date = (s: string) => new Date(`${s}T12:00:00`).toLocaleDateString([], { day: "numeric", month: "short", ...(s.slice(0, 4) === String(new Date().getFullYear()) ? {} : { year: "numeric" }) });

const ask = () => `<div class="ttl"><span>Look at triggers from others?</span></div><div class="saying">The library is on the internet, on GitHub. To show it, eq2cc has to download a list from there.</div>
  <div class="way"><div class="yeses"><span><b class="good">✓</b> It only gets the list, and sends nothing of yours</span><span><b class="good">✓</b> Nothing is added before you tick it</span><span><b class="good">✓</b> You can switch it off again in Settings, Library</span></div><button class="tb on" data-libdo="on">Switch it on</button></div><div class="hint">GitHub sees your internet address, as every website does.</div>`;
const title = (of: string, h: Tools) => { const v = of.slice(of.indexOf("|") + 1); return of === "news" ? "Written anew" : of === "g|boss" ? "Any boss" : of === "g|else" ? "Anything else" : of[0] === "c" ? h.upper(v) || "Any class" : of[0] === "z" ? h.short(v) : "Library"; };
const names = (l: Entry[]) => new Set(l.flatMap(e => [e.ways[0].by, ...e.with]).filter(Boolean)).size;

export async function page(of: string, b: Here, h: Tools) {
  if (!view?.on) return ask(); const back = view.libs.filter(l => l.on && l.wrong), wrong = back.length ? `<div class="way hint"><span class="warn">${back.map(l => `${esc(l.name)}: ${esc(l.wrong!)}`).join(" ")}</span>${view.list.length ? " The last copy is shown." : ""} <button class="lk" data-libdo="again">Try again</button></div>` : "";
  if (of === "home") {
    const l = suits(b).filter(x => view!.list.some(e => inside(e, x)));
    return `<div class="ttl"><span>Library</span><span class="sp"></span><button class="tb" data-send="all">Send in yours</button></div><div class="saying">${view.list.length ? `${many(view.list.length, "trigger")} from ${many(names(view.list), "person", "people")}. Pick a zone or a class at the left, and tick what you want.` : view.busy ? "Getting the library…" : "Nothing is in it yet. Be the first to send something in."}</div>${wrong}${l.length ? `<div class="cards">${l.slice(0, 4).map(x => { const f = view!.list.filter(e => inside(e, x) && free(e)).length; return `<button data-lib="${esc(x)}">${esc(title(x, h))}${x[0] === "z" && h.version(x) ? ` <span class="vs">${esc(h.version(x))}</span>` : ""}<small>${f ? `${upper(many(f, "trigger"))} you do not have` : "You have them all"}</small></button>`; }).join("")}</div>` : ""}`;
  }
  const whole = view.list.filter(e => inside(e, of)), hits = whole.filter(e => hit(e, h)), list = h.search() && hits.length ? hits : whole, v = of.slice(2); void listen(list, h);
  const groups = new Map<string, Entry[]>(), boss = (e: Entry) => of === "news" ? e.place.in === "boss" ? `${e.place.boss}, ${h.short(e.place.zones[0])}` : e.place.in === "class" ? h.upper(e.place.class) || "Any class" : e.place.in === "zone" ? h.short(e.place.zone) : "General" : e.place.in === "boss" ? e.place.boss : of[0] === "z" ? "The whole zone" : "";
  for (const e of list) groups.set(boss(e), [...groups.get(boss(e)) ?? [], e]);
  const rows = (await Promise.all([...groups].map(async ([n, l]) => (n ? `<div class="bn">${esc(n)}<em>${many(l.length, "trigger")}</em></div>` : "") + (await Promise.all(l.map(e => row(e, h)))).join("")))).join("");
  const can = whole.filter(free), chosen = can.filter(e => !off.has(e.key)), have = whole.filter(e => e.have !== null).length;
  return `<div class="ttl"><span>${esc(title(of, h))}${of[0] === "z" && h.version(v) ? `<span class="vs">${esc(h.version(v))}</span>` : ""}</span>${of[0] === "z" && v.includes(": ") ? `<small>${esc(v.split(": ")[0])}</small>` : ""}<span class="sp"></span><button class="tb" data-send="${esc(of)}">Send in yours</button></div>
    <div class="saying">${of === "news" ? "Whoever made these has changed the words since you picked them. Yours stay until you say so." : !whole.length ? "Nobody has sent in anything for this yet. If you have a good one, be the first." : `${upper(many(whole.length, "trigger"))} from ${many(names(whole) || 1, "person", "people")}. Tick what you want: it is copied to <b>My triggers</b>, where you can change it.${of[0] === "c" ? " Times of buffs differ with gear and spell tier: your app uses its own as soon as it has seen it." : ""}`}</div>${wrong}<div class="lrows">${rows}</div>
    ${can.length || told ? `<div class="pfoot"><span>${told ? `<b class="good">✓</b> ${told}` : `<b>${chosen.length} chosen</b> &nbsp;<span class="mut">${have ? `${have} you have already, yours ${have === 1 ? "stays as it is" : "stay as they are"}` : ""}</span>`}</span>${can.length ? `<button class="tb${chosen.length ? "" : " idle"}" data-libdo="test">▶ Test</button><button class="tb" data-libdo="${chosen.length ? "none" : "every"}">${chosen.length ? "None" : "All"}</button><button class="tb on${chosen.length ? "" : " idle"}" data-libdo="add">Add ${chosen.length || ""}</button>` : ""}</div>` : ""}`;
}
const upper = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
const by = (n: string) => n ? `by ${esc(n)}` : `<span class="mut">no name given</span>`;
/** What is said beside the name: the most useful one of these. */
const second = (e: Entry) => e.ways.length > 1 ? `${e.ways.length} wordings` : e.with.length ? `improved by ${esc(e.with.slice(-2).join(" and "))}` : e.people > 1 ? `${e.people} people agree` : e.at ? `sent in ${date(e.at)}` : "";
const pill = (t: Trigger, lo: number | null, hi: number | null) => `<span class="kinds">${t.timer && lo !== null ? `<i class="${lo === hi ? "exact" : "range"}">${lo === hi ? long(lo) : span({ lo, hi: hi! })}</i>` : `<i class="${t.when.kind === "cue" && t.when.cue.kind === "hit" ? "nothing" : "message"}">${t.when.kind === "cue" && t.when.cue.kind === "hit" ? "Attack" : t.when.kind === "buff" ? "Buff" : t.when.kind === "save" ? "Death save" : t.when.kind === "ability" ? "Ability" : t.when.kind === "cue" ? "Message" : "Words"}</i>`}</span>`;
const listensFor = (t: Trigger, debuff = false) => debuff ? `on the enemy${t.whom.who === "anybody" ? "" : `, by ${{ me: "you", tank: "the tank", healers: "a healer", one: "somebody" }[t.whom.who]}`}` : t.when.kind === "cue" ? t.when.cue.kind === "hit" ? `the attack ${esc(t.when.cue.name)}` : `“${someone(esc(plain(t.when.cue)))}”` : t.when.kind === "buff" ? `when it is cast on ${{ me: "you", tank: "the tank", healers: "a healer", anybody: "anybody of the group", one: "somebody" }[t.whom.who]}` : t.when.kind === "save" ? `when ${t.when.spell ? "it" : "a death save"} saves somebody` : t.when.kind === "ability" ? `when ${esc(t.when.name)} hits or heals` : t.when.kind === "chat" ? `“${esc(words(t))}” in the group or raid chat` : t.when.kind === "hand" ? `when you write “${esc(words(t))}”` : `“${esc(words(t))}”`;
/** The same in full, where no name stands above it. */
const sayWhat = (t: Trigger) => t.when.kind === "buff" || t.when.kind === "save" && t.when.spell ? `<b>${esc((t.when as { spell: string }).spell)}</b>, ${listensFor(t)}` : listensFor(t);
async function row(e: Entry, h: Tools) {
  const n = way.get(e.key) ?? 0, w = e.ways[n] ?? e.ways[0], t = w.t, name = t.when.kind === "buff" || t.when.kind === "save" && t.when.spell ? (t.when as { spell: string }).spell : t.words, count = e.times ?? heard.get(e.key), own = e.times !== null, is = open === e.key;
  const st = e.news !== null ? `<span class="warn">changed</span>` : e.have !== null ? `<span class="good">You have this</span>` : e.problem ? `<span class="bad">cannot be used</span>` : count === undefined ? "" : count ? `${times(count)} in your ${own ? "fights" : "log"}` : `not in your ${own ? "fights" : "log"} yet`;
  const mark = e.have !== null ? `<span class="tick kept">✓</span>` : e.problem ? `<span class="tick no">✕</span>` : `<button class="tick${off.has(e.key) ? "" : " yes"}" data-tick="${e.key}" role="checkbox" aria-checked="${!off.has(e.key)}">✓</button>`;
  return `<div class="wrow go lrow${is ? " open" : ""}" data-row="${e.key}">${mark}${await drawn(e.pic)}<span class="tx">${esc(name)}<small>${listensFor(t, e.debuff)}</small></span><span class="by">${by(w.by)}<small>${second(e)}</small></span>${pill(t, e.lo, e.hi)}<span class="st">${st}</span></div>${is ? more(e, n, h) : ""}`;
}
function more(e: Entry, n: number, h: Tools) {
  const choose = e.ways.length > 1 && e.have === null;
  const one = (w: Way, i: number) => `<div class="wpick${i === n && choose ? " on" : ""}"${choose ? ` data-way="${i}"` : ""}>${choose ? `<span class="rd"></span>` : ""}<span class="tx">${upper(h.does(w.t, e.lo, e.hi))}${w.t.note ? `<small>${esc(w.t.note)}</small>` : ""}</span>${e.ways.length > 1 ? `<span class="mut">${by(w.by)}${w.people > 1 ? `, ${w.people} people` : ""}</span>` : ""}<button class="tb" data-trylib="${i}">▶ Test</button></div>`;
  const ask = e.news === null ? "" : `<div class="wpick on"><span class="tx">${esc(e.ways[e.news].by || "Its author")} changed it: ${h.does(e.ways[e.news].t, e.lo, e.hi)}</span><button class="tb" data-newway="no">Keep mine</button><button class="tb on" data-newway="yes">Use the new one</button></div>`;
  return `<div class="lmore"><div class="hint">Listens for: ${sayWhat(e.ways[0].t)}${e.problem ? `. <span class="bad">${esc(e.problem)}</span>` : ""}</div>${ask}${e.ways.length > 1 ? `<div class="hint">People sent the same trigger with other words. It is one entry${choose ? ": you choose the words" : ""}. The time comes from all of them.</div>` : ""}${e.ways.map(one).join("")}<div class="lmeta">${e.at ? `<span>Last confirmed <b>${date(e.at)}</b></span>` : ""}<span>From <b>${esc(e.lib)}</b>${e.ours ? "" : `, <span class="warn">not checked by us</span>`}</span><span class="sp"></span>${e.have !== null ? `<button class="lk" data-trigger="${e.have}">Go to yours</button>` : ""}<button class="lk" data-libdo="wrong">Something is wrong with it</button></div></div>`;
}
/** Lines, chat and abilities are not in the saved fights, so the end of the log is asked. */
let asking = false;
async function listen(l: Entry[], h: Tools) { const keys = l.filter(e => e.times === null && !e.problem && !heard.has(e.key)).map(e => e.key); if (!keys.length || asking) return; asking = true; const r = await invoke<Record<string, number>>("library_heard", { keys }); for (const k of keys) heard.set(k, r[k] ?? 0); asking = false; await h.draw(); }

// ---- Sending in ----
let sending: Sending | null = null, swaps: { id: number; name: string; to: string }[] = [], to = "", result = ""; const picks = new Map<number, boolean>();
export const begin = () => { picks.clear(); swaps = []; result = ""; to = ""; };
const wanted = (m: Mine) => picks.get(m.id) ?? m.state !== "there";
export async function sendPage(of: string, b: Here, h: Tools) {
  if (!view?.on) return ask(); const mine = b.list.filter(t => t.on && t.when.kind !== "shield" && t.when.kind !== "hand" && belongs(t, of)), s = sending = await invoke<Sending>("send_page", { ids: mine.map(t => t.id), swaps }), list = s.list, go = list.filter(wanted), named = go.filter(m => m.name), v = of.slice(2); if (!s.libs.some(l => l[0] === to)) to = s.libs[0]?.[0] ?? "";
  const said = { new: `<b class="good">New</b><small>Nobody has sent this one yet</small>`, words: `<b>There with other words</b>`, there: `<b>Already there</b><small>Yours confirms that it works</small>` };
  const rows = (await Promise.all(list.map(async m => `<div class="wrow lrow"><button class="tick${wanted(m) ? " yes" : ""}" data-sendtick="${m.id}" role="checkbox" aria-checked="${wanted(m)}">✓</button>${await drawn(m.pic)}<span class="tx">${esc(m.t.words)}<small>${listensFor(m.t)}</small></span><span class="by wide">${said[m.state]}${m.state === "words" ? `<small>“${esc(m.words)}”. Yours goes in as a second wording</small>` : ""}</span>${pill(m.t, m.lo, m.hi)}</div>`))).join("");
  return `<div class="ttl"><span>Send in yours</span><small>${of === "all" ? "everything you have switched on" : `${esc(title(of, h))}${of[0] === "z" && h.version(v) ? `, ${esc(h.version(v))}` : ""}`}</small><span class="sp"></span>${of === "all" ? "" : `<button class="tb" data-send="all">Show all of mine</button>`}<button class="tb" data-libdo="back">Back</button></div><div class="saying">For everybody. Somebody looks at it before it appears in the library.</div>
    <div class="lrows">${rows || `<div class="msg mut">You have nothing switched on for this.</div>`}</div>
    ${named.map(m => { const [name, text, better] = m.name!, out = text.replace(new RegExp(`(?<!\\p{L})${name}(?!\\p{L})`, "giu"), better); return `<div class="named"><span><b class="warn">A name of a player?</b> &nbsp;One of your texts says “${esc(text)}”. Names must not go in.</span><button class="tb on" data-swap="${m.id}" data-name="${esc(name)}" data-to="${esc(better)}">Write “${esc(out)}”</button><button class="tb" data-sendtick="${m.id}">Leave it out</button><button class="tb" data-swap="${m.id}" data-name="${esc(name)}" data-to="${esc(name)}">It is no name</button></div>`; }).join("")}
    ${list.length ? `<div class="fm"><span class="n">Your name</span><span class="f"><input class="fld" data-field="nick" maxlength="24" spellcheck="false" value="${esc(s.nick)}" placeholder="no name"><span class="hint">any nickname, or leave it empty. It is never taken from your character</span></span></div>${s.libs.length > 1 ? `<div class="fm"><span class="n">Where to</span><span class="f"><span class="chips2">${s.libs.map(([a, n]) => `<button class="chip${a === to ? " yes" : ""}" data-sendto="${esc(a)}">${esc(n)}</button>`).join("")}</span></span></div>` : ""}
    <div class="stps"><div><b><i>1</i>You press Send in</b>GitHub opens in your browser with everything filled in. You need a free account there.</div><div><b><i>2</i>It is checked</b>First by a small program, then by a person. That can take some days.</div><div><b><i>3</i>Everybody has it</b>It appears in the library, with your nickname.</div></div>
    <div class="pfoot"><span>${result ? `<b class="good">✓</b> ${result}` : named.length ? `<span class="warn">There is still a name in it</span>` : `<b>${go.length} go${go.length === 1 ? "es" : ""} along</b> &nbsp;<span class="mut">no names of people, no lines of your log, nothing from your screen</span>`}</span><button class="tb${go.length && !named.length ? "" : " idle"}" data-libdo="copy" title="For somebody who sends it in for you">No GitHub? Copy as text</button><button class="tb on${go.length && !named.length ? "" : " idle"}" data-libdo="send">Send in ${go.length || ""}</button></div>` : ""}`;
}

/** A click on something of this page. False: it was something else. */
export async function press(d: DOMStringMap, of: string, h: Tools): Promise<boolean> {
  const e = view?.list.find(x => x.key === (d.tick ?? d.row ?? open)), list = view?.list.filter(x => inside(x, of)) ?? [], can = list.filter(free), chosen = can.filter(x => !off.has(x.key)), picked = (x: Entry) => ({ key: x.key, way: way.get(x.key) ?? 0 }), test = (l: Trigger[]) => { if (l.length) void invoke("try_out", { list: l.slice(0, 8) }); };
  if (d.lib !== undefined) { h.go(d.lib); return true; } if (d.send !== undefined) { begin(); h.go(d.send, true); return true; }
  if (d.tick && e) { told = ""; if (!off.delete(e.key)) off.add(e.key); await h.draw(); return true; } if (d.row && e) { open = open === e.key ? "" : e.key; await h.draw(); return true; }
  if (d.way !== undefined && e) { way.set(e.key, Number(d.way)); await h.draw(); return true; } if (d.trylib !== undefined && e) { test([e.ways[Number(d.trylib)].t]); return true; }
  if (d.newway && e) { await invoke("library_news", { id: e.have, take: d.newway === "yes" }); stale = true; await h.draw(); return true; }
  if (d.sendtick) { const m = sending?.list.find(x => x.id === Number(d.sendtick)); if (m) picks.set(m.id, !wanted(m)); result = ""; await h.draw(); return true; } if (d.swap) { swaps.push({ id: Number(d.swap), name: d.name!, to: d.to! }); result = ""; await h.draw(); return true; } if (d.sendto) { to = d.sendto; await h.draw(); return true; }
  switch (d.libdo) {
    case "on": await invoke("library_set", { on: true, auto: null, nick: null }); stale = true; break; case "again": look(true); return true; case "none": told = ""; for (const x of can) off.add(x.key); break; case "every": for (const x of can) off.delete(x.key); break;
    case "test": test(chosen.map(x => (x.ways[way.get(x.key) ?? 0] ?? x.ways[0]).t)); return true; case "add": { const n = await invoke<number>("library_take", { picks: chosen.map(picked) }); told = `Added ${many(n, "trigger")}. ${n === 1 ? "It is" : "They are"} switched on, under My triggers.`; stale = true; break; }
    case "wrong": if (e) void invoke("library_wrong", { key: e.key }); return true; case "back": h.go(of === "all" ? "home" : of); return true;
    case "send": case "copy": { const go = sending?.list.filter(wanted) ?? [], r = await invoke<string>("send_in", { ids: go.map(m => m.id), swaps, to, title: `Triggers: ${go.length === 1 ? go[0].t.words : of === "all" ? "several" : title(of, h)}${go.length > 1 && of[0] === "z" && h.version(of) ? ` ${h.version(of)}` : ""}`, page: d.libdo === "send" });
      result = r === "browser" ? "GitHub is open in your browser. Press the green button there." : r === "paste" ? "GitHub is open in your browser. Click below the text there, press Ctrl and V, then the green button." : r === "copied" ? "Copied. Paste it on Discord, for somebody who sends it in." : ""; break; }
    default: return false;
  }
  await h.draw(); return true;
}
