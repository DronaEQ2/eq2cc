/** The Triggers window: at the left the player's own triggers, or in the other tab what the app has learned, and at the right whatever is clicked. */
import "./theme";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { edges } from "./edges";
import * as library from "./library";
import { CLASSES, colour, esc } from "./common";
import { BELL, SHELF, SPARK, barHtml, cry, drawn, shield, type Pic } from "./pictures";
import { change, type Cue, fresh, leftover, long, named, plain, rows, someone, span, usual, when, type Item, type Page, type Place, type Play, type Row, type Trigger, type When, type Whom } from "./warnings";

type Line = Trigger & { lo: number | null; hi: number | null; here: boolean; debuff: boolean };
type Area = { zone: string; here: boolean; bosses: { boss: string; fights: number; found: number | null }[] };
type Board = { playing: boolean; all: boolean; on: number; here: number; me: string; class: string; list: Line[]; zones: Area[]; general: number; group: [string, string][]; classes: Record<string, number>; waiting: number; busy: boolean };
type Form = { lo: number | null; hi: number | null; pic: Pic | null; below: string; row: Row | null; zones: string[]; problem: string | null; /** What it does to an enemy that it weakens. */ does: string | null };
type Found = { times: number; lines: string[]; secs: number | null; since: number | null };
type Spell = { spell: string; class: string; works: number; saves: number; calls: number; on_me: number; on_group: number; on_others: number; secs: number; again: number; sure: boolean; ends: boolean; helps: string; does: string; by: string[]; pic: Pic | null; trigger: Trigger | null };
type Shield = { boss: string; cue: Cue | null; end: Cue | null; times: number; of: number; fights: number; usual: number; lo: number; hi: number; exact: boolean; through: number; key: string };
type Classes = { playing: boolean; met: Record<string, number>; group: [string, string][]; me: string; spells: Spell[]; /** Buffs of each class that never showed in the log. */ unseen: Record<string, string[]> };
/** What is at the right. A draft is a trigger that is not kept yet. */
type At = { k: "trigger"; t: Trigger; draft?: "new" | "learned" } | { k: "boss"; boss: string; zone: string } | { k: "general" } | { k: "class"; cls: string | null } | { k: "share"; t: Trigger | null; boss: string; zone: string; much: Much; back: At } | { k: "inbox" } | { k: "nothing" } | { k: "lib"; of: string } | { k: "send"; of: string };
/** How much of it goes along. */
type Much = "one" | "boss" | "zone" | "part";
type Seen = { t: Trigger; lo: number | null; hi: number | null; problem: string | null; missing: boolean; have: Trigger | null; have_lo: number | null; have_hi: number | null; pic: Pic | null };
type Shown = { id: number; from: string; how: string; at: number; list: Seen[] };
type Inbox = { items: Shown[]; group: boolean; raid: boolean; guild: boolean; everywhere: boolean; always: string[]; never: string[]; notice: string };

const frame = document.getElementById("w")!, box = document.getElementById("c")!;
let board: Board | null = null, at: At = { k: "nothing" }, page: Page | null = null, spells: Classes | null = null;
/** What was opened or closed by hand. Without that, the zone you are in is open. The headings are remembered, the zones only until you go to another one. */
const folds = new Map<string, boolean>(JSON.parse(localStorage.getItem("triggerFolds") ?? "[]") as [string, boolean][]);
/** "mine": what the player has. "learned": what the app found. They looked alike in one list, and nobody could tell which was which. "library": what others made. */
const TABS = ["mine", "learned", "library"] as const; type Tab = typeof TABS[number]; let tab: Tab = TABS.find(t => t === localStorage.getItem("triggerTab")) ?? "mine"; const was: Partial<Record<Tab, At>> = {};
const begin = (): At => tab === "mine" ? { k: "nothing" } : tab === "library" ? { k: "lib", of: library.first(around1()) } : { k: "general" };
/** Which kinds of zones are wanted: none is all of them. */
const picked = new Set<string>(JSON.parse(localStorage.getItem("triggerKinds") ?? "[]") as string[]);
const remember = () => { localStorage.setItem("triggerFolds", JSON.stringify([...folds].filter(f => !/^(on:|(m:|l:)?(z:|f:))/.test(f[0])))); localStorage.setItem("triggerKinds", JSON.stringify([...picked])); localStorage.setItem("triggerTab", tab); };
/** Whether somebody else is in the group. */
const mates = (x: { playing: boolean; group: [string, string][]; me: string }) => x.playing && x.group.some(g => g[0] !== x.me);
let copied = "", inside = 0, naming = "", notice = "";
let search = "", menu = "", more = false, sure = 0, picking = false, writing = false, found: Found | null = null, foundFor = "";

const upper = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
/** "Khor Boldir: Corrupted Burrow [Heroic]": the part people call it by, and which version it is. */
const short = (z: string) => z.replace(/\s*\[[^\]]*\]/g, "").split(": ").pop()!.trim();
const version = (z: string) => /\[([^\]]*)\]/.exec(z)?.[1].replace(" Heroic", "") ?? "";
const zoneName = (z: string) => `${esc(short(z))}${version(z) ? `<span class="vs">${esc(version(z))}</span>` : ""}`;
const time = (l: { lo: number | null; hi: number | null; timer: boolean }) => l.timer && l.lo !== null ? span({ lo: l.lo, hi: l.hi! }) : "";
/** "13", "13 - 18", "1:30", "10 min", "3 min 30": the seconds. Nothing written: the learned time. */
function seconds(s: string): [number, number] | null {
  const one = (x: string) => { const c = /^\s*(\d+):(\d\d)\s*$/.exec(x); if (c) return +c[1] * 60 + +c[2]; const m = /(\d+)\s*m[a-z]*\s*(\d+)?/i.exec(x); if (m) return +m[1] * 60 + +(m[2] ?? 0); return Number(/\d+/.exec(x)?.[0] ?? NaN); };
  const v = s.split(/–|-|\bto\b/).map(one).filter(n => n > 0); return v.length ? [Math.min(...v), Math.max(...v)] : null;
}

// ---- The list ----
const dot = (on: boolean) => `<span class="dt${on ? "" : " off"}"></span>`;
const isAt = (t: Trigger) => at.k === "trigger" && at.t.id === t.id && t.id > 0;
/** What it is called in the list. */
const label = (t: Trigger) => t.when.kind === "shield" ? "Shielded" : t.words;
const leaf = (t: Line, top = false) => `<button class="tg${isAt(t) ? " sel" : ""}${top ? " top" : ""}${t.on && board!.all ? "" : " idle"}" data-trigger="${t.id}">${dot(t.on)}<span>${esc(label(t))}</span><em>${t.whom.who === "tank" ? `${t.debuff ? "by" : "on"} the tank` : t.whom.who === "me" ? `${t.debuff ? "by" : "on"} me` : ""} ${time(t)}</em></button>`;
/** Each tab has folds of its own. */
const own = () => tab === "mine" ? "m:" : tab === "library" ? "l:" : "";
const isOpen = (key: string, usual: boolean) => search !== "" || (folds.get(own() + key) ?? usual);
/** What a click on it needs: which one, and what it is now. */
const folding = (key: string, open: boolean) => `data-fold="${esc(own() + key)}" data-open="${open ? 1 : ""}"`;
const arrow = (open: boolean) => `<i>${open ? "▾" : "▸"}</i>`;
/** A heading. It stays in sight while its part is scrolled, and tells what is on even when it is folded. */
const head = (key: string, name: string, count: string, usual: boolean, body: string) => { if (!body) return ""; const open = isOpen(key, usual); return `<button class="part${key === "here" ? " here1" : ""}" ${folding(key, open)}>${arrow(open)}${name}<em>${count}</em></button>${open ? body : ""}`; };
const has = (...s: string[]) => { const q = search.toLowerCase(); return !q || s.some(x => x.toLowerCase().includes(q)); };
const hit = (t: Line) => has(label(t), t.words, t.voice, t.note, t.when.kind === "cue" ? plain(t.when.cue) : "spell" in t.when ? t.when.spell : words(t));
/** Solo, Heroic, Untold and whatever else the game writes behind a zone's name. Without that it is overland, a city or the like. */
const KIND = ["", "Solo", "Heroic", "Untold"], place = (k: string) => (KIND.indexOf(k) + 1 || 9), kindName = (k: string) => k || "Overland";
const zonesOf = (t: Trigger) => t.place.in === "zone" ? [t.place.zone] : t.place.in === "boss" ? t.place.zones : [];

const on = (l: Trigger[]) => l.filter(t => t.on).length, count = (n: number) => n ? `${n} on` : "", leaves = (l: Line[], top = false) => l.map(t => leaf(t, top)).join("");
const bar = (c: string) => `<span class="cl" style="background:${colour(c)}"></span>${esc(upper(c))}`;
/** Leads to what is learned about it. */
const bossRow = (boss: string, zone: string, sel: boolean, note: string) => `<button class="bo${sel ? " sel" : ""}" data-boss="${esc(boss)}" data-in="${esc(zone)}" title="What ${esc(boss)} did in your fights">${esc(boss)}<em>${note}</em></button>`;
const classRow = (c: string, sel: boolean, note: string) => `<button class="bo${sel ? " sel" : ""}" data-class="${esc(c)}" title="What is known of this class">${bar(c)}<em>${note}</em></button>`;
/** The buttons Solo, Heroic and so on above a list of zones, and which of them that leaves. */
function kindBar(zones: string[]) {
  const kinds = [...new Set(zones.map(version))].sort((x, y) => place(x) - place(y) || x.localeCompare(y)), pressed = kinds.filter(k => picked.has(k)), wanted = (k: string) => !pressed.length || pressed.includes(k);
  const buttons = kinds.length > 1 ? `<div class="kds">${[["*", "All", zones.length] as const, ...kinds.map(k => [k, kindName(k), zones.filter(z => version(z) === k).length] as const)].map(([k, n, c]) => `<button class="chip${(k === "*" ? !pressed.length : pressed.includes(k)) ? " yes" : ""}" data-kinds="${esc(k)}"${k ? "" : ` title="Zones without Solo, Heroic or the like behind their name: overland, cities and others"`}>${esc(n)} <small>${c}</small></button>`).join("")}</div>` : "";
  return { kinds, pressed, wanted, buttons };
}
/** The versions of one zone stand together, the zone that was played last comes first. */
function sorted(zones: Area[]) { const base = (z: Area) => z.zone.replace(/\s*\[.*/, ""), order = [...new Set(zones.map(base))]; return [...zones].sort((x, y) => order.indexOf(base(x)) - order.indexOf(base(y)) || place(version(x.zone)) - place(version(y.zone))); }

/** Everything the player has, on or off, and nothing else. */
function mine(b: Board) {
  const all = sorted([...b.zones, ...[...new Set(b.list.flatMap(zonesOf))].filter(z => !b.zones.some(x => x.zone === z)).map(zone => ({ zone, here: false, bosses: [] as Area["bosses"] }))]), here = b.zones.find(z => z.here && (z.bosses.length || version(z.zone))), top = search ? undefined : here;
  const zone = (z: Area) => {
    const whole = has(z.zone), l = b.list.filter(t => zonesOf(t).includes(z.zone) && (whole || hit(t) || t.place.in === "boss" && has(t.place.boss))); if (!l.length) return "";
    const open = isOpen(`z:${z.zone}`, z.here || !here), names = [...new Set(l.flatMap(t => t.place.in === "boss" ? [t.place.boss] : []))];
    return `<button class="zn" ${folding(`z:${z.zone}`, open)} title="${esc(z.zone)}">${arrow(open)}<span>${zoneName(z.zone)}</span><em>${z.here && z !== top ? `<b class="you">you are here</b>` : count(on(l))}</em></button>${open ? leaves(l.filter(t => t.place.in === "zone")) + names.map(n => bossRow(n, z.zone, false, "") + leaves(l.filter(t => t.place.in === "boss" && t.place.boss === n))).join("") : ""}`;
  };
  let html = top ? head("here", "You are here", count(on(b.list.filter(t => zonesOf(t).includes(top.zone)))), true, zone(top) || `<div class="zn">${zoneName(top.zone)}</div><button class="bo lkk" data-tab="learned">Nothing of yours. See what its bosses do</button>`) : "";
  const general = b.list.filter(t => t.place.in === "general" && hit(t)), boss = (t: Trigger) => t.when.kind === "cue" || t.when.kind === "shield"; html += head("general", "General", count(on(general)), true, leaves(general.filter(boss), true) + leaves(general.filter(t => !boss(t)), true));
  const about = (c: string) => b.list.filter(t => t.place.in === "class" && t.place.class === c && (hit(t) || c && has(c))), classes = [...new Set(b.list.flatMap(t => t.place.in === "class" && t.place.class ? [t.place.class] : []))].filter(c => about(c).length).sort((x, y) => Number(y === b.class) - Number(x === b.class) || x.localeCompare(y));
  html += head("class", "Class", count(on(["", ...classes].flatMap(about))), true, leaves(about(""), true) + classes.map(c => classRow(c, false, c === b.class ? "you" : "") + leaves(about(c))).join(""));
  html += head("zones", "Zones", count(on(b.list.filter(t => zonesOf(t).some(z => z !== top?.zone)))), true, all.filter(z => z !== top).map(zone).join(""));
  const others = [...new Set(b.list.flatMap(t => t.from ? [t.from] : []))].sort().filter(o => has(o));
  return html + head("others", "From others", b.waiting ? `<b class="you">${b.waiting} new</b>` : "", b.waiting > 0 || others.length > 0, (!search ? `<button class="zn${at.k === "inbox" ? " sel" : ""}" data-inbox>Waiting for you<em>${b.waiting ? `<b class="you">${b.waiting} new</b>` : ""}</em></button>` : "")
    + others.map(o => { const l = b.list.filter(t => t.from === o), open = isOpen(`f:${o}`, false); return `<button class="zn" ${folding(`f:${o}`, open)}>${arrow(open)}<span>Added from ${esc(o)}</span><em>${on(l)} on</em></button>${open ? leaves(l) : ""}`; }).join(""));
}

/** What the app found in the fights: pages to switch something on. A dungeon the player has just entered is there before anything is known. */
function learnedList(b: Board) {
  const known = b.zones.filter(z => z.bosses.length || z.here && version(z.zone)), top = search ? undefined : known.find(z => z.here), from = at.k === "trigger" ? at.t : null, of = (n: number) => n ? `${n} learned` : "";
  const zone = (z: Area, tag: boolean) => {
    const whole = has(z.zone), bosses = z.bosses.filter(x => whole || has(x.boss)); if (search && !whole && !bosses.length) return "";
    const open = isOpen(`z:${z.zone}`, z.here) && (!search || !whole || bosses.length < 9), n = z.bosses.length;
    return `<button class="zn" ${folding(`z:${z.zone}`, open)} title="${esc(z.zone)}">${arrow(open)}<span>${tag ? zoneName(z.zone) : esc(short(z.zone))}</span><em>${z.here && z !== top ? `<b class="you">you are here</b>` : n ? `${n} ${n === 1 ? "boss" : "bosses"}` : ""}</em></button>` + (!open ? "" : !n ? `<div class="msg mut">Nothing is known here yet. Its bosses come with the first fights.</div>`
      : bosses.map(x => { const l = on(b.list.filter(t => t.place.in === "boss" && t.place.boss === x.boss && t.place.zones.includes(z.zone))); return bossRow(x.boss, z.zone, at.k === "boss" && at.boss === x.boss && at.zone === z.zone || from?.place.in === "boss" && from.place.boss === x.boss && from.place.zones.includes(z.zone), [count(l), of(x.found ?? 0)].filter(Boolean).join(", ")); }).join(""));
  };
  let html = top ? head("here", "You are here", "", true, zone(top, true)) : "";
  html += head("general", "What bosses do", "", !top, has("many bosses", "any boss", "general") ? `<button class="zn${at.k === "general" || from?.place.in === "general" && from.when.kind === "cue" ? " sel" : ""}" data-general>Many bosses<em>${of(b.general)}</em></button>` : "");
  // Yours first, then those of the group, then the others. A few are enough until somebody wants them all.
  const group = b.group.map(g => g[1]).filter(Boolean), together = mates(b), near = together ? group : [], first = (c: string) => c === b.class ? 0 : near.includes(c) ? 1 : 2, classes = [...new Set([...Object.keys(b.classes), ...near])].filter(c => c && has(c)).sort((x, y) => first(x) - first(y) || x.localeCompare(y)), some = search || isOpen("moreclasses", false) ? classes.length : Math.max(6, classes.filter(c => first(c) < 2).length);
  const row = (c: string) => classRow(c, at.k === "class" && at.cls === c || from?.place.in === "class" && from.place.class === c, `${c === b.class ? "you, " : near.includes(c) ? "in your group, " : ""}${b.classes[c] ?? "nothing"}`), whole = (cls: string, name: string, n: string) => search ? "" : `<button class="zn${at.k === "class" && (at.cls ?? "") === cls ? " sel" : ""}" data-class="${cls}">${name}<em>${n}</em></button>`;
  html += head("class", "Buffs and debuffs by class", of(Object.values(b.classes).reduce((x, y) => x + y, 0)), !top, (together ? whole("", "In your group now", String(group.length)) : "") + whole("*", "All classes", "") + classes.slice(0, some).map(row).join("") + (classes.length > some ? `<button class="bo lkk" data-fold="moreclasses" data-open="">${classes.length - some} more ${classes.length - some === 1 ? "class" : "classes"}</button>` : ""));

  const zones = sorted(known.filter(z => z !== top)), { kinds, pressed, wanted, buttons } = kindBar(zones.map(z => z.zone));
  const shown = zones.filter(z => wanted(version(z.zone))).map(z => zone(z, pressed.length !== 1)).join("");
  // What a button hides is still told, or a zone that is searched for would seem to be gone.
  const hidden = !search ? "" : kinds.filter(k => !wanted(k)).map(k => { const n = zones.filter(z => version(z.zone) === k && zone(z, false)).length; return n ? `<button class="zn also" data-kinds="${esc(k)}">Also in ${esc(kindName(k))}<em>${n} found</em></button>` : ""; }).join("");
  return html + head("zones", "Bosses by zone", zones.length ? `${zones.length} ${zones.length === 1 ? "zone" : "zones"}` : "", true, shown + hidden ? buttons + shown + hidden : search ? "" : `<div class="msg mut">${b.busy ? "Reading your old logs…" : "Zones and bosses appear here with your fights."}</div>`);
}
/** For the library: where the player is, what they play and with whom. */
const around1 = (): library.Here => { const b = board, here = b?.zones.find(z => z.here && (z.bosses.length || version(z.zone))); return { zone: here?.zone ?? "", class: b?.class ?? "", group: b && mates(b) ? b.group.map(g => g[1]).filter(Boolean) : [], list: b?.list ?? [] }; };
const tools: library.Tools = { search: () => search, has: (...s) => has(...s), head: (...a) => head(...a), isOpen: (k, u) => isOpen(k, u), bar: c => bar(c), zoneName, short, version, upper, sorted: z => sorted(z.map(zone => ({ zone, here: false, bosses: [] }))).map(x => x.zone).sort((x, y) => short(x).localeCompare(short(y)) || place(version(x)) - place(version(y))), kinds: z => { const k = kindBar(z); return { buttons: k.buttons, wanted: x => k.wanted(version(x)) }; }, does: (t, lo, hi) => does(t, lo, hi), draw: () => draw(), go: (of, send) => go(send ? { k: "send", of } : { k: "lib", of }) };
const listOf = (t: Tab, b: Board) => t === "mine" ? mine(b) : t === "learned" ? learnedList(b) : library.tree(around1(), at.k === "lib" ? at.of : "", tools);
/** The list of the tab that is open. A search tells when the others have something too. */
function tree(b: Board) {
  const html = listOf(tab, b); if (!search) return html;
  const now = tab, also = TABS.filter(t => { if (t === now) return false; tab = t; const l = listOf(t, b); tab = now; return !!l; });
  return (html || `<div class="msg mut">Nothing with these words${also.length ? " here" : ""}.</div>`) + also.map(t => `<button class="zn also" data-tab="${t}">Also in ${{ mine: "My triggers", learned: "Learned", library: "Library" }[t]}<em>›</em></button>`).join("");
}

// ---- One trigger ----
const sw = (what: string, on: boolean) => `<button class="sw${on ? "" : " off"}" data-set="${what}" role="switch" aria-checked="${on}"></button>`;
const field = (what: string, value: string, hint = "", cls = "", most = 40) => `<input class="fld ${cls}" data-field="${what}" maxlength="${most}" spellcheck="false" value="${esc(value)}" placeholder="${esc(hint)}">`;
const line = (name: string, body: string, control = "") => `<div class="fm"><span class="n">${name}</span><span class="f">${body}</span>${control}</div>`;
const hint = (s: string) => `<span class="hint">${s}</span>`;
const chip = (what: string, value: string, text: string, on: boolean) => `<button class="chip${on ? " yes" : ""}" data-chip="${what}" data-value="${esc(value)}">${text}</button>`;
/** A list to choose from. The window never takes the keyboard, so the list of Windows itself does not work here. */
const drop = (what: string, now: string, options: [string, string][], cls = "") => `<span class="dd ${cls}"><button class="fld" data-menu="${what}"><span>${options.find(o => o[0] === now)?.[1] ?? esc(now)}</span><i>▼</i></button>${menu === what ? `<div class="menu">${options.map(([v, t]) => `<button data-pick="${what}" data-value="${esc(v)}" class="${v === now ? "on" : ""}">${t}</button>`).join("")}</div>` : ""}</span>`;
const KINDS: [string, string][] = [["chat", "Group or raid chat"], ["ability", "An ability"], ["line", "A line of the log"], ["hand", "By hand"], ["save", "Death save used"], ["buff", "Somebody casts"]];
const ABOUT: Record<string, string> = { chat: "what somebody types", ability: "used or hits, by anybody or me", line: "any words in it", hand: "a macro of yours starts it" };
const SOUNDS = ["Ding", "Chimes", "Chord", "Notify", "Alarm"];
const words = (t: Trigger) => t.when.kind === "ability" ? t.when.name : "text" in t.when ? t.when.text : "";

/** What it does, in one sentence. */
function sentence(t: Trigger, f: Form) {
  const w = t.when, who = { me: "you", tank: "the tank", healers: "a healer", anybody: "anybody", one: t.whom.who === "one" ? t.whom.name : "" }[t.whom.who], boss = t.place.in === "boss" ? esc(t.place.boss) : "a boss";
  const what = w.kind === "cue" ? w.cue.kind === "hit" ? `<b>${esc(w.cue.name)}</b> of ${boss} ${f.row?.timing.when === "told" || f.row?.timing.when === "every" ? "is about to come" : "lands"}` : w.cue.kind === "message" ? `<b>${boss}</b> gives this message` : `<b>${boss}</b> says or does this`
    : w.kind === "chat" ? `somebody writes <b>${esc(w.text) || "…"}</b> in the group or the raid` : w.kind === "line" ? `<b>${esc(w.text) || "…"}</b> comes in the log` : w.kind === "hand" ? `you write <b>${esc(w.text) || "…"}</b> yourself` : w.kind === "ability" ? `<b>${esc(w.name) || "…"}</b>${w.by === "me" ? " of yours" : w.by ? ` of ${esc(w.by)}` : ""} hits or heals ${esc(who)}`
    : w.kind === "save" ? `${w.spell ? `<b>${esc(w.spell)}</b>` : "a <b>death save</b>"} saves <b>${esc(who)}</b>` : f.does ? `<b>${esc((w as { spell: string }).spell)}</b>${who === "anybody" ? "" : ` of ${esc(who)}`} weakens an enemy` : `<b>${esc((w as { spell: string }).spell)}</b> is cast on ${esc(who === "anybody" ? "you or your group" : who)}`;
  const lo = t.secs?.[0] ?? f.lo ?? found?.secs, does = [t.show ? `show <b>${esc(t.words.toUpperCase())}</b>` : "", t.say ? `say <b>“${esc(t.voice || t.words)}”</b>` : "", t.timer ? w.kind === "save" ? "count down until it can be cast again" : lo ? `count down <b>${long(lo)}</b>` : "count down the time in the message" : ""].filter(Boolean);
  return `When ${what}, ${does.length ? does.join(", ").replace(/, ([^,]*)$/, " and $1") : "do nothing"}.${f.does && t.timer ? " On a boss the bar stays and says <b>missing</b> until it is cast again." : ""}`;
}
/** Where the learned time comes from. */
function learned(t: Trigger, f: Form) {
  const k = t.when.kind, back = t.secs && f.lo !== null ? ` <button class="lk" data-do="learned">back to ${span({ lo: f.lo, hi: f.hi! })}</button>` : "";
  if (t.secs) return `your own time.${back || ` <button class="lk" data-do="learned">undo</button>`}`;
  if (k === "cue") return f.row && f.lo !== null ? `learned: ${when(f.row)}. Type over it to change it` : "not known. Type the seconds if you know them";
  if (k === "save") return f.lo ? "the spell's own time, until it can be cast again" : "each spell's own time, until it can be cast again";
  if (k === "buff") return f.lo ? "how long it lasts. Type over it to change it" : "";
  return found?.secs ? `taken from the message, like ${long(found.secs)}. You can type another number` : "a number of seconds in the message, or type one here";
}
async function form(t: Trigger, draft?: "new" | "learned") {
  if (t.when.kind === "shield") return shieldForm(t);
  const f = await invoke<Form>("trigger_form", { trigger: t }), w = t.when, own = w.kind !== "cue", isNew = draft === "new"; if (own && !isNew || isNew) look(t);
  const kinds = own ? KINDS.filter(k => ABOUT[k[0]] || k[0] === w.kind) : [], name = t.place.in === "boss" ? `${t.place.boss}, ${short(t.place.zones[0] ?? "")}` : t.place.in === "zone" ? short(t.place.zone) : t.place.in === "class" ? `Class, ${upper(t.place.class) || "any"}` : "General";
  let html = isNew ? `<div class="ttl">New trigger<span class="sp"></span><button class="tb" data-do="cancel">Cancel</button><button class="tb on${f.problem ? " idle" : ""}" data-do="save">Save</button></div><div class="saying">For what the meter cannot find by itself. What a boss does or says is already under its name.</div><div class="cards">${KINDS.filter(k => ABOUT[k[0]]).map(([k, n]) => `<button class="${k === w.kind ? "on" : ""}" data-kind="${k}">${n}<small>${ABOUT[k]}</small></button>`).join("")}</div>`
    : `<div class="ttl"><span>${esc(t.words)}</span><small>${esc(name)}${t.from ? `, from ${esc(t.from)}` : ""}</small><span class="sp"></span><button class="tb" data-do="test">▶ Test</button>${sw("on", t.on)}</div><div class="saying">${sentence(t, f)} ${around(t)}</div>`;
  // When
  if (w.kind === "cue") html += line("When", `<span class="fld st kd">${w.cue.kind === "hit" ? "An attack" : w.cue.kind === "message" ? "Boss message" : "Boss says or does"}</span><span class="fld st wide">${someone(esc(plain(w.cue)))}</span>`);
  else if (w.kind === "save") html += line("When", drop("kind", w.kind, kinds, "kd") + drop("spell", w.spell, [["", "Any death save"], ...[...new Set([...(spells?.spells.filter(s => s.saves).map(s => s.spell) ?? []), ...(w.spell ? [w.spell] : [])])].map(s => [s, esc(s)] as [string, string])], "kd"));
  else if (w.kind === "buff") html += line("When", `<span class="fld st kd">${f.does ? "On the enemy" : "Somebody casts"}</span><span class="fld st wide">${esc(w.spell)}${f.does ? `<span class="hint">&nbsp; ${esc(f.does)}</span>` : ""}</span>`);
  else {
    html += line("When", (isNew ? "" : drop("kind", w.kind, kinds, "kd")) + field("text", words(t), { chat: "for example: bladedance ae prevent", line: "words of the line, * stands for anything", ability: "the name of the ability", hand: "a word of your own, for example go1" }[w.kind as string], "wide", 300) + (w.kind === "ability" ? drop("by", w.by, [["", "by anybody"], ["me", "by me"], ...(w.by && w.by !== "me" ? [[w.by, `by ${esc(w.by)}`] as [string, string]] : [])], "kd") : ""));
    html += `<div class="under">${f.problem ? words(t) ? `<span class="bad">✕</span> ${esc(f.problem)}` : esc(f.problem) : found && foundFor === key(t) ? found.times ? `<span class="good">✓</span> found ${found.times === 1 ? "once" : `${found.times} times`} in your log, like “${esc(found.lines[0] ?? "")}”` : `<span class="warn">–</span> not found in the end of your log${found.since ? `, since ${new Date(found.since * 1000).toLocaleDateString([], { day: "numeric", month: "short" })}` : ""}. It can still come` : "looking through your log…"}${w.kind === "chat" || w.kind === "line" ? ` &nbsp;·&nbsp; <button class="lk" data-do="pick">${picking ? "close the list" : "pick a line instead"}</button>` : w.kind === "hand" ? " &nbsp;·&nbsp; write it in any chat, for example with a macro that tells it to a friend or the group" : ""}</div>`;
    if (picking) html += `<div class="picks">${(lately ?? []).map((l, i) => `<button data-line="${i}">${esc(l)}</button>`).join("") || `<span class="msg mut">${lately ? "Nothing like that in the end of your log." : "Looking…"}</span>`}</div>`;
  }
  if (w.kind === "save" || w.kind === "buff" || w.kind === "ability") html += line(f.does ? "Cast by" : "On whom", `<span class="chips2">${([["me", "Me"], ["tank", "Tank"], ["healers", "Healers"], ["anybody", "Anybody"]] as const).map(([k, n]) => chip("whom", k, n, t.whom.who === k)).join("")}</span>${field("whom", t.whom.who === "one" ? t.whom.name : "", "or one name", "one1", 30)}`);
  html += line("Show", `${field("words", t.words, "", own ? "loud calm" : "loud")}${hint("big text in the middle")}`, sw("show", t.show)) + line("Say", `${field("voice", t.voice, t.words, "", 80)}<button class="tb" data-do="listen">▶ listen</button>${hint("Windows voice")}`, sw("say", t.say));
  html += line("Timer", `${field("secs", t.secs ? span({ lo: t.secs[0], hi: t.secs[1] }) : "", f.lo !== null ? span({ lo: f.lo, hi: f.hi! }) : found?.secs ? long(found.secs) : "seconds", `secs1${t.secs ? "" : " known"}`, 20)}${hint(learned(t, f))}`, sw("timer", t.timer));
  // Where
  if (t.place.in === "boss" && !own) { const p = t.place, all = [...new Set([...f.zones, ...p.zones])]; html += line("Where", `<span class="chips2">${all.map(z => chip("zone", z, all.filter(x => version(x) === version(z)).length > 1 || !version(z) ? esc(short(z)) + (version(z) ? ` ${esc(version(z))}` : "") : esc(version(z)), p.zones.includes(z))).join("")}</span>${hint(all.length > 1 ? "the versions you met this boss in" : "the only zone you met this boss in")}`); }
  else if (own && !(t.place.in === "class" && (w.kind === "save" || w.kind === "buff"))) { const p = t.place, z = p.in === "zone" ? p.zone : p.in === "boss" ? p.zones[0] : "", zones = board!.zones; const bosses = zones.find(x => x.zone === z)?.bosses ?? [];
    html += line("Where", drop("place", p.in === "class" ? `class:${p.class}` : z, [["", "General, everywhere"], ...[...new Set(["", ...mates(board!) ? board!.group.map(g => g[1]).filter(Boolean) : [], ...Object.keys(board!.classes).filter(Boolean).sort(), ...(p.in === "class" ? [p.class] : [])])].map(c => [`class:${c}`, `Class, ${esc(upper(c)) || "any"}`] as [string, string]), ...zones.map(x => [x.zone, `${zoneName(x.zone)}${x.here ? " <b class=\"you\">here</b>" : ""}`] as [string, string])], "pl") + (z ? drop("inboss", p.in === "boss" ? p.boss : "", [["", "the whole zone"], ...bosses.map(b => [b.boss, esc(b.boss)] as [string, string])], "pl") : "") + (p.in === "boss" ? hint("in the list under its name") : "")); }
  if (!isNew) {
    html += `<div class="fm mo"><button data-do="more">${more ? "▾" : "▸"} More options</button>${more ? "" : hint("sound, colour, warn again, which character, note")}<span class="sp"></span>${more ? "" : shareButton + last()}</div>`;
    if (more) html += line("Sound", `${drop("sound", t.sound, [["", "None"], ...SOUNDS.map(s => [s, s] as [string, string])], "kd")}${hint("before the voice")}`)
      + line("Colour", `<span class="sws">${[0, 1, 2, 3, 4].map(c => `<button data-colour="${c}" class="${c === t.colour ? "on" : ""}" style="background:var(--t${c})"></button>`).join("")}</span>${hint(own ? "of the bar and the big text" : "of the timer bar")}`)
      + line("Warn again", `${field("early_secs", String(t.early_secs), "", "secs1 sm", 3)}${hint("seconds before the end: the bar turns red and it says")}${field("early_words", t.early_words, t.voice || t.words, "", 60)}`, sw("early", t.early))
      + (f.does ? "" : line("Comes again", drop("finish", t.finish ? "y" : "", [["", "Start the timer over"], ["y", "Let it finish first"]], "pl")))
      + (w.kind === "cue" && named(w.cue) ? line("Only for me", hint("off: also when the message names somebody else"), sw("anybody", !t.anybody)) : "")
      + (w.kind === "chat" || w.kind === "line" ? line("Pattern", hint("the words are a regular expression, as in ACT"), sw("regex", w.regex)) : "")
      + line("When I play", drop("play", t.play.as === "class" ? t.play.class : t.play.as, [["any", "Any class"], ["healers", "Any healer"], ...CLASSES.map(c => [c, upper(c)] as [string, string])], "pl") + hint("quiet on your other characters"))
      + line("My note", field("note", t.note, "for example: hide behind the rock on the left", "wide", 300)) + `<div class="fm">${`<span class="sp"></span>${shareButton}${last()}`}</div>`;
  }
  // The preview
  const lo = t.secs?.[0] ?? f.lo ?? found?.secs ?? null, hi = t.secs?.[1] ?? f.hi ?? lo, now = Date.now(), part = .6, bar = t.timer && lo ? { id: 0, name: w.kind === "save" ? `${w.spell || "Redemption"} again` : t.words, pic: f.pic, colour: t.colour, start: now - lo * (1 - part) * 1000, from: now + lo * part * 1000, to: now + (lo * part + hi! - lo) * 1000, until: 0, early: null } : null;
  if (!more && !picking) html += `<div class="pv"><span class="lab">How it looks in the game</span>${t.show ? await cry(0, t.words || "…", own ? found?.lines[0] ?? f.below : f.below, f.pic, w.kind === "cue" && t.timer && lo ? String(Math.ceil(lo * part)) : "", own ? t.colour : null) : ""}${bar ? await barHtml(bar, now) : ""}${bar && f.does ? await barHtml({ ...bar, debuff: true, missing: true }, now) : ""}</div>`;
  return html;
}
/** The one for bosses that take hardly any damage, with all that were found. */
async function shieldForm(t: Trigger) {
  const w = t.when as When & { kind: "shield" }, all = await invoke<Shield[]>("shields"), said = (c: Cue) => `“${someone(esc(plain(c)))}”`;
  const list = all.map(s => { const on = !w.off.includes(s.key), secs = s.exact ? long(s.usual) : !s.cue && s.end ? "until line" : span({ lo: s.lo, hi: s.hi });
    return `<div class="wrow">${shield()}<b class="whose">${esc(s.boss || "Any boss")}</b><span class="tx">${s.cue ? said(s.cue) : `from the pull${s.end ? ` until ${said(s.end)}` : ""}`}<small>${s.times} of ${s.of} times, ${s.fights === 1 ? "one fight" : `${s.fights} fights`}${s.cue && s.end ? `, ends with ${said(s.end)}` : ""}</small></span><span class="thru"><b>${s.through}%</b><small>gets through</small></span><span class="kinds"><i class="${s.exact ? "exact" : s.cue || !s.end ? "range" : "message"}" title="${s.exact ? "It always lasts this long, so the bar counts down" : "It lasts longer or shorter, so the bar counts how long it has been"}">${secs}</i></span><button class="sw${on ? "" : " off"}" data-block="${esc(s.key)}" role="switch" aria-checked="${on}"></button></div>`; }).join("");
  return `<div class="ttl"><span>Shielded</span><small>General, any boss</small><span class="sp"></span><button class="tb" data-do="test">▶ Test</button>${sw("on", t.on)}</div><div class="saying">When a boss takes <b>less than half</b> of the usual damage, show <b>${esc(t.words.toUpperCase())}</b> for 3 seconds and a bar until your hits are normal again.</div>`
    + line("Show", `<span class="withpic">${shield()}${field("words", t.words, "", "loud blue")}</span>${hint("big text for 3 seconds. If another text of yours is up, only the bar")}`, sw("show", t.show))
    + line("Say", `${field("voice", t.voice, t.words, "", 80)}<button class="tb" data-do="listen">▶ listen</button>${hint("Windows voice")}`, sw("say", t.say))
    + line("Bar", hint("counts down if it always lasts the same, otherwise it shows how long it has been"), sw("timer", t.timer))
    + line("When it ends", `<span class="withpic">${shield(true)}${field("early_words", t.early_words, "Hit it", "loud green", 60)}</span>${hint("only after shields of")}${field("early_secs", String(t.early_secs), "", "secs1 sm", 3)}${hint("seconds and more")}`, sw("early", t.early))
    + line("Unannounced", hint("also call it when every hit does nothing for 5 seconds"), `<button class="sw${w.sudden ? "" : " off"}" data-sudden role="switch" aria-checked="${w.sudden}"></button>`)
    + `<div class="h2 blocks">Found in your fights <span class="hint">&nbsp;new bosses add themselves here after 3 times</span></div><div class="lines">${list || `<div class="msg mut">Nothing yet. It fills up with every fight that is saved.</div>`}</div>`;
}
const shareButton = `<button class="tb" data-do="share">Share</button>`;
const last = () => `<button class="tb${Date.now() < sure ? " red" : ""}" data-do="delete">${Date.now() < sure ? "Sure? Click again" : "Delete"}</button>`;

/** Tries it on the end of the log while it is being written. */
const key = (t: Trigger) => JSON.stringify([t.when, t.whom]);
let wait = 0, lately: string[] | null = null;
function look(t: Trigger) {
  const k = key(t); if (foundFor === k) return; if (t.when.kind === "cue") { found = null; foundFor = k; return; } clearTimeout(wait);
  wait = window.setTimeout(() => void invoke<Found>("look_for", { trigger: t }).then(f => { if (at.k !== "trigger" || key(at.t) !== k) return; found = f; foundFor = k; void draw(); }), foundFor ? 250 : 0); if (!found) return; found = null;
}
const pickLines = (t: Trigger) => { lately = null; void invoke<string[]>("last_lines", { words: "", chat: t.when.kind === "chat" }).then(l => { lately = l; void draw(); }); };

// ---- The lists ----
const chips = (now: string, l: [string, string][]) => `<span class="chips2">${l.map(([v, t]) => chip("view", v, t, v === now)).join("")}</span>`;
/** What stands at the right before anything is clicked. */
const homePage = (b: Board) => `<div class="ttl"><span>My triggers</span></div><div class="saying">${b.list.some(t => t.on) ? "Click one at the left to change it, test it or share it. More of them:" : "Nothing is on yet. Four ways to begin:"}</div>
  <div class="cards"><button data-tab="learned">Learned<small>What bosses and other players did in your fights. Switch on what you want to know next time.</small></button><button data-do="new">+ New<small>Your own, for anything the app does not find by itself.</small></button><button data-tab="library">Library<small>Made by other players, to pick from.</small></button><button data-inbox>From others<small>Open a file, or see what somebody sent you.</small></button></div>`;
/** From one trigger to everything that is known about the same boss or class. */
const around = (t: Trigger) => { const p = t.place; return p.in === "boss" ? `<button class="lk" data-boss="${esc(p.boss)}" data-in="${esc(p.zones[0])}">Everything ${esc(p.boss)} does ›</button>` : p.in === "general" && t.when.kind === "cue" ? `<button class="lk" data-general>Everything many bosses do ›</button>` : p.in === "class" && p.class ? `<button class="lk" data-class="${esc(p.class)}">Everything of the ${esc(p.class)} ›</button>` : ""; };
async function bossPage(p: Page) {
  const on = p.items.some(i => i.trigger?.on), all = [...new Set([...p.zones, p.place])];
  return `<div class="ttl"><span>${p.boss ? esc(p.boss) : "What many bosses do"}</span><small>${p.boss ? esc(short(p.place)) : "General"}</small>${p.boss && all.length > 1 ? chips(p.place, all.map(z => [z, all.filter(x => version(x) === version(z)).length > 1 || !version(z) ? `${esc(short(z))} ${esc(version(z))}` : esc(version(z))])) : ""}<span class="sp"></span><button class="tb${on ? "" : " idle"}" data-do="share">Share</button><button class="tb${on ? "" : " idle"}" data-do="testall">▶ Test</button></div>
    <div class="saying">${p.boss ? p.items[0] ? `Everything it did and said in your ${p.items[0].of === 1 ? "fight" : `${p.items[0].of} fights`} here.` : "Nothing is known about it yet." : "Seen with at least three bosses, whatever the zone. If a boss has its own trigger for the same thing, that one counts."} Switch on what you want: it is then under My triggers too. Click it to change the words or the timer.</div>
    <div class="lines">${await rows(p)}</div><div class="hint end">Something missing? <button class="lk" data-do="new">+ New</button> makes your own from any line of the log.</div>`;
}
/** How a spell is known, and what of it a trigger would tell. */
/** As much of what it does as fits in a line. The form says all of it. */
const brief = (does: string) => does.split(", ").reduce((x, y) => `${x}, ${y}`.length > 42 ? x : `${x}, ${y}`);
const known = (s: Spell) => s.helps === "e" ? `cast ${s.works === 1 ? "once" : s.works === 2 ? "twice" : `${s.works.toLocaleString("en")} times`}` : s.works ? `seen by what it does, ${s.works === 1 ? "once" : s.works === 2 ? "twice" : `${s.works} times`}${s.sure ? "" : ", length not sure yet"}` : s.saves ? `game says who was saved, ${s.saves === 1 ? "once" : `${s.saves} times`}` : s.calls > s.on_me + s.on_group + s.on_others ? `called in chat, ${s.calls === 1 ? "once" : `${s.calls} times`}` : `${s.ends ? "game says start and end" : "game says when it starts"}, ${s.on_me + s.on_group + s.on_others} times`;
function trig(s: Spell): Trigger {
  if (s.trigger) return s.trigger; const place: Place = { in: "class", class: s.class };
  if (s.helps === "e") return fresh({ kind: "buff", spell: s.spell }, place, s.spell.slice(0, 40), { on: false, timer: true, show: false, say: false, colour: 4 });
  return s.saves ? fresh({ kind: "save", spell: s.spell }, place, "Tank saved", { on: false, timer: true, colour: 4, whom: { who: "tank" } }) : fresh({ kind: "buff", spell: s.spell }, place, s.spell.slice(0, 40), { on: false, timer: true, show: false, say: false, colour: 2, whom: { who: s.helps === "o" && s.on_me ? "me" : "anybody" } });
}
async function classPage(c: Classes, cls: string | null) {
  // What anybody can cast counts for the group only while there is one.
  const here = new Set(mates(c) ? [...c.group.map(g => g[1]), ""] : []), all = cls === "*", wanted = (x: string) => cls && !all ? x === cls : all || here.has(x), by = [...new Set(c.spells.map(s => s.class))].filter(wanted).sort((x, y) => Number(!x) - Number(!y));
  const names = (x: string) => c.group.filter(g => g[1] === x).map(g => esc(g[0])).join(", ");
  // Whom one person's buff is on says who it is for. Of what weakens an enemy, `whom` is who casts it.
  const row = async (s: Spell, i: number) => { const t = trig(s), secs = s.saves ? s.again : s.secs, foe = s.helps === "e";
    return `<div class="wrow go" data-spell="${i}">${await drawn(s.pic)}<span class="tx">${esc(s.spell)}<small>${foe ? upper(esc(brief(s.does))) : s.saves ? "Saves one person from death" : s.helps === "p" ? "A companion that fights for a while" : s.helps === "s" ? "On themselves" : s.helps === "o" ? "Cast on one person" : "The whole group"}${s.by.length ? ` &nbsp;·&nbsp; by ${s.by.slice(0, 3).map(esc).join(", ")}` : ""}</small></span><span class="mine">${t.on ? foe && t.whom.who === "anybody" ? "on" : `${foe ? "by" : "on"} ${{ me: "me", tank: "the tank", healers: "healers", anybody: "anybody", one: t.whom.who === "one" ? esc(t.whom.name) : "" }[t.whom.who]}` : ""}</span><span class="kinds"><i class="exact" title="${s.saves ? "Until it can be cast again" : "How long it lasts"}">${secs ? long(t.secs?.[0] ?? secs) : "?"}</i></span><span class="hint src">${known(s)}</span><button class="sw${t.on ? "" : " off"}" data-cast="${i}" role="switch" aria-checked="${t.on}"></button></div>`; };
  const blocks = await Promise.all(by.map(async x => {
    const part = async (foe: boolean) => (await Promise.all(c.spells.map((s, i) => s.class === x && (s.helps === "e") === foe ? row(s, i) : ""))).join(""), them = await part(true), us = await part(false), one = cls === x;
    const head = (name: string, small = "") => `<div class="who2">${name} <span class="hint">&nbsp;${small}</span></div>`;
    // On the page of one class its name is already on top.
    return (one ? "" : head(esc(upper(x) || "Any class"), names(x))) + (them && (one ? head("On the enemy") : `<div class="who3b">On the enemy</div>`) + them) + (us && (one ? head("On themselves and others") : `<div class="who3b">On themselves and others</div>`) + us);
  }));
  const hidden = cls && !all && blocks.join("") ? c.unseen[cls] ?? [] : [];
  // Those the log shows nothing of are named as well, or it looks as if they were forgotten.
  const silent = Object.entries(c.met).filter(([x]) => all && !by.includes(x)).sort((x, y) => y[1] - x[1]).map(([x, n]) => `<div class="wrow silent"><b class="whose">${esc(upper(x))}</b><span class="hint">in ${n === 1 ? "one fight" : `${n} fights`} with you, but the log shows nothing of theirs that a timer could follow</span></div>`).join("");
  const quiet = cls && !all ? [] : [...here].filter(x => x && !by.includes(x));
  return `<div class="ttl"><span>${cls && !all ? esc(upper(cls)) : all ? "All classes" : "In your group now"}</span><span class="sp"></span>${chips(all ? "*" : cls || "", [["", "My group"], ["*", "All classes"]])}</div><div class="saying">${cls && !all ? `What ${/^[aeiou]/.test(cls) ? "an" : "a"} ${esc(cls)} does to the enemy, and casts on themselves and others.` : "What people do to the enemy, and cast on each other and on themselves, by class."} Switch on what you want to follow: it is then under My triggers too.</div>
    <div class="lines">${blocks.join("") + (silent && `<div class="who2">Nothing to follow</div>${silent}`) || `<div class="msg mut">${cls && !all ? `The log has shown nothing of ${/^[aeiou]/.test(cls) ? "an" : "a"} ${esc(cls)} yet.` : mates(c) || all ? "Nothing yet. It fills up with every fight that is saved." : `${c.playing ? "Nobody is in your group" : "The game is not running"}. When you play with others, their classes are here.`}</div>`}</div>
    <div class="hint end">${quiet.length ? `Nothing seen yet of: ${quiet.map(x => esc(upper(x))).join(", ")}. ` : ""}${hidden.length ? `Never seen in your log: ${hidden.slice(0, 10).map(esc).join(", ")}${hidden.length > 10 ? ` and ${hidden.length - 10} more` : ""}. Either nobody cast them, or the game does not write them. No bar can follow those, unless somebody calls them in the group with their time.` : "Some spells leave nothing in the log, like most of what people cast only on themselves. They are not listed: the meter cannot see them unless somebody calls them in the group with their time."}${c.spells.some(s => s.helps === "e" && by.includes(s.class)) ? " What is on the enemy starts with its hit and lasts as long as the spell list says. If it ticks, the bar also sees when it is gone." : ""}${c.spells.some(s => s.works && s.helps !== "e" && by.includes(s.class)) ? " “Seen by what it does” means that no line says when it was cast: its timer starts when it first does something. The spell list does not say which class has some of them: they are with the class that casts them, or under “Any class”." : ""}</div>`;
}

// ---- Sharing ----
/** What can go along: only this one, or all of the same boss, zone or part of the list. Only what is switched on, except the one that was asked for. */
function parts(a: At & { k: "share" }): { much: Much; name: string; list: Line[] }[] {
  const b = board!, on = b.list.filter(t => (t.on || t.id === a.t?.id) && t.when.kind !== "shield"), v: { much: Much; name: string; list: Line[] }[] = []; if (a.t) v.push({ much: "one", name: a.t.words, list: on.filter(t => t.id === a.t!.id) });
  if (a.boss) v.push({ much: "boss", name: a.boss, list: on.filter(t => t.place.in === "boss" && t.place.boss === a.boss && t.place.zones.includes(a.zone)) });
  if (a.zone) v.push({ much: "zone", name: short(a.zone), list: on.filter(t => t.place.in === "zone" && t.place.zone === a.zone || t.place.in === "boss" && t.place.zones.includes(a.zone)) });
  else { const kind = a.t?.place.in === "class" ? "class" : "general"; v.push({ much: "part", name: kind === "class" ? "Class" : "General", list: on.filter(t => t.place.in === kind) }); }
  return v;
}
const some = (n: number) => n === 1 ? "one trigger" : `${n} triggers`;
async function sharePage(a: At & { k: "share" }) {
  const all = parts(a), p = all.find(x => x.much === a.much) ?? all[0], out = await invoke<{ chat: string[]; problem: string; text: string }>("share_page", { ids: p.list.map(t => t.id) }), one = p.list.length === 1 ? p.list[0] : null; ready = { chat: out.chat.join("\n"), text: out.text };
  const said = (what: string, text: string) => copied === what ? "Copied ✓" : text, lost = one && out.chat.length ? [one.whom.who !== "anybody" ? "whom it is about" : "", one.play.as !== "any" ? "which character it is for" : ""].filter(Boolean).join(" and ") : "";
  return `<div class="ttl"><span>Share ${esc(p.name)}</span><small>${esc(a.boss && p.much !== "boss" ? `${a.boss}, ${short(a.zone)}` : a.zone ? short(a.zone) : "")}</small><span class="sp"></span><button class="tb" data-do="back">Back</button></div><div class="saying">Pick how much, then how.</div>
    <div class="cards">${all.map(x => `<button class="${x === p ? "on" : ""}" data-much="${x.much}">${x.much === "one" ? "Only" : "All of"} ${esc(x.name)}<small>${some(x.list.length)}</small></button>`).join("")}</div>
    <div class="way"><div class="ttl"><span>In game chat</span><span class="sp"></span><button class="tb on${out.chat.length ? "" : " idle"}" data-copy="chat">${said("chat", "Copy for chat")}</button></div><div class="hint">${out.chat.length ? `Copy it, paste it into group, raid or guild chat: ${out.chat.length === 1 ? "one line" : "one line for the trigger, one for its timer"}. Friends with eq2cc get it under From others.${lost ? ` It does not say ${lost}.` : ""}` : one ? `${esc(out.problem)} Send it as a file or as text.` : "One at a time. For several, use a file or a text."}</div>${out.chat.length ? `<pre>${out.chat.map(esc).join("\n")}</pre>` : ""}</div>
    <div class="way"><div class="ttl"><span>On Discord</span><span class="sp"></span><button class="tb" data-do="savefile">Save as file</button><button class="tb" data-copy="text">${said("text", "Copy as text")}</button></div><div class="hint">One small file: your friend drops it on the meter. ${out.text.length > 1900 ? "The text is too long for one message on Discord, so take the file." : "Or a text: your friend copies it and presses Paste under Waiting for you."}</div></div>
    <div class="along"><div><b class="good">✓ Goes along</b><span>what it listens for, your words and voice text, the timer and its colour, zone, boss, Solo or Heroic, your note</span></div><div><b class="bad">✕ Stays with you</b><span>your log, your fights, the names of people, what else you have switched on, where it sits on your screen</span></div></div>`;
}
let ready = { chat: "", text: "" };

const span2 = (lo: number | null, hi: number | null) => lo === null ? "" : span({ lo, hi: hi! });
const home = (t: Trigger) => t.place.in === "boss" ? `${t.place.boss}, ${short(t.place.zones[0])}` : t.place.in === "zone" ? short(t.place.zone) : t.place.in === "class" ? `Class${t.place.class ? `, ${upper(t.place.class)}` : ""}` : "General";
const does = (t: Trigger, lo: number | null, hi: number | null) => [t.show ? `shows <b class="cryed">${esc(t.words)}</b>` : "", t.say ? `says “${esc(t.voice || t.words)}”` : "", t.timer ? lo === null ? "a timer" : `timer ${span2(lo, hi)}` : ""].filter(Boolean).join(", ") || "does nothing";
const what = (s: Seen) => s.problem ? `<span class="bad">${esc(s.problem)}</span>` : s.have ? `Yours ${does(s.have, s.have_lo, s.have_hi)}. &nbsp;Theirs ${does(s.t, s.lo, s.hi)}.` : `${esc(home(s.t))}. ${upper(does(s.t, s.lo, s.hi))}.${s.missing ? " The line with its time has not come yet." : ""}`;
const listens = (s: Seen) => s.t.when.kind === "cue" ? someone(esc(plain(s.t.when.cue))) : esc("text" in s.t.when ? s.t.when.text : "spell" in s.t.when ? s.t.when.spell || "any death save" : "name" in s.t.when ? s.t.when.name : "");
const answers = (i: Shown, s: Seen, n: number | null) => { const d = `data-item2="${i.id}"${n === null ? "" : ` data-only="${n}"`}`, test = `<button class="tb" data-try="${i.id}" data-only="${n ?? 0}">▶ Test</button>`;
  return s.problem ? `<button class="tb" ${d} data-answer="no">Take it away</button>` : s.have ? `${test}<button class="tb" ${d} data-answer="theirs">Use theirs</button><button class="tb on" ${d} data-answer="no">Keep mine</button>` : `${test}<button class="tb" ${d} data-answer="no">No thanks</button><button class="tb on" ${d} data-answer="add">Add</button>`; };
async function inboxPage(b: Inbox) {
  const cards = await Promise.all(b.items.map(async i => {
    const clock = new Date(i.at * 1000), when = `${clock.toDateString() === new Date().toDateString() ? "" : `${clock.toLocaleDateString([], { day: "numeric", month: "short" })}, `}${clock.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`;
    const lead = i.how === "file" ? `<b>A file</b> &nbsp;${esc(i.from)}, ${when}` : i.how === "text" ? `<b>A text</b> &nbsp;pasted, ${when}` : `<b>${esc(i.from)}</b> &nbsp;in ${i.how === "chat" ? "" : `${i.how} `}chat, ${when}`;
    if (i.list.length === 1) { const s = i.list[0]; return `<div class="way got">${await drawn(s.pic)}<div class="tx"><small>${lead}</small><div class="nm2">${esc(s.t.words)}${s.have ? `<span class="vs have">you have this already</span>` : ""}</div><div class="hint">${what(s)}<br>Listens for: ${listens(s)}</div></div>${answers(i, s, null)}</div>`; }
    const by = new Map<string, number>(); for (const s of i.list) { const n = s.t.place.in === "boss" ? s.t.place.boss : home(s.t); by.set(n, (by.get(n) ?? 0) + 1); } const zones = [...new Set(i.list.map(s => s.t.place.in === "boss" ? short(s.t.place.zones[0]) : home(s.t)))], fresh = i.list.filter(s => !s.have && !s.problem).length, have = i.list.filter(s => s.have).length, bad = i.list.filter(s => s.problem).length;
    const rest = [have ? `${have === 1 ? "One of them you have" : `${have} of them you have`} already: yours stay${have === 1 ? "s" : ""}.` : "", bad ? `${bad} cannot be used here.` : ""].join(" "), open = inside === i.id;
    const list = open ? (await Promise.all(i.list.map(async (s, n) => `<div class="got in">${await drawn(s.pic)}<div class="tx"><b>${esc(s.t.words)}</b>${s.have ? `<span class="vs have">you have this already</span>` : ""}<div class="hint">${what(s)}<br>Listens for: ${listens(s)}</div></div>${answers(i, s, n)}</div>`))).join("") : "";
    return `<div class="way"><div class="got"><div class="tx"><small>${lead}</small><div class="nm2">${esc(zones.length < 3 ? zones.join(" and ") : `${zones.length} places`)}, ${i.list.length} triggers</div><div class="hint">${[...by].slice(0, 8).map(([n, c]) => `${esc(n)} ${c}`).join(", ")}${by.size > 8 ? " and more" : ""}. ${rest}</div></div><button class="tb" data-inside="${i.id}">${open ? "Close" : "Look inside"}</button><button class="tb" data-item2="${i.id}" data-answer="no">No thanks</button><button class="tb on${fresh ? "" : " idle"}" data-item2="${i.id}" data-answer="add">Add ${fresh || ""}</button></div>${list}</div>`;
  }));
  const people = (list: "always" | "never", l: string[]) => `${l.map(n => `<span class="fld who3">${esc(n)}<button data-person="${list}" data-name="${esc(n)}" title="Take it off">✕</button></span>`).join("")}${naming === list ? field(`name:${list}`, "", "the name", "one1", 20) : `<button class="tb" data-naming="${list}">+ name</button>`}`;
  return `<div class="ttl"><span>Waiting for you</span><span class="sp"></span><button class="tb" data-do="openfile">Open a file</button><button class="tb" data-do="paste">Paste</button></div><div class="saying">Nothing you get here does anything until you press <b>Add</b>. During a fight it waits quietly.</div>
    ${notice ? `<div class="way hint"><span class="bad">✕</span> ${esc(notice)}</div>` : ""}${cards.join("") || `<div class="way hint">Nothing is waiting. A trigger that somebody pastes into your group, raid or guild chat comes here by itself, also from ACT. A file can be dropped on the meter.<br><br>The zip of eq2cc has some triggers to begin with: press <b>Open a file</b> and choose <b>starter_triggers.json</b> in the folder starter_triggers.</div>`}<div class="gap2"></div>
    ${line("Listen in", `<span class="chips2">${(["group", "raid", "guild", "everywhere"] as const).map(k => `<button class="chip${b[k] ? " yes" : ""}" data-listen="${k}">${upper(k)}</button>`).join("")}</span>${hint("where a shared trigger is picked up")}`)}
    ${line("Always add", `${people("always", b.always)}${hint("from these people, no question asked")}`)}${line("Never add", `${people("never", b.never)}${hint("from these people")}`)}`;
}
let got: Inbox | null = null;

// ---- Drawing ----
let turn = 0;
async function draw() {
  if (writing) return; const mine = ++turn;
  const b = await invoke<Board>("board", { open: [...folds].filter(f => f[1] && f[0].startsWith("z:")).map(f => f[0].slice(2)) }); if (mine !== turn) return; const had = board && mates(board); board = b; await library.load(); if (mine !== turn) return;
  // It may have been changed in another window, or deleted.
  if (at.k === "trigger" && at.t.id && !writing) { const id = at.t.id, t = b.list.find(x => x.id === id); if (t) { const { lo: _, hi: __, here: ___, ...own } = t; at = { ...at, t: own }; } else at = begin(); }
  // Without a group the page of one's group would be empty. Pressing "My group" still says why.
  if (at.k === "class" && (at.cls === null || !at.cls && had && !mates(b))) at = { k: "class", cls: mates(b) ? null : "*" };
  if (at.k === "nothing") at = begin();
  let right = "";
  if (at.k === "boss" || at.k === "general") { page = await invoke<Page>("boss_page", at.k === "boss" ? { boss: at.boss, zone: at.zone } : { boss: "", zone: "" }); right = await bossPage(page); }
  else if (at.k === "class") { spells = await invoke<Classes>("class_page"); right = await classPage(spells, at.cls); }
  else if (at.k === "trigger") { if (at.t.when.kind === "save" && !spells) spells = await invoke<Classes>("class_page"); right = await form(at.t, at.draft); }
  else if (at.k === "share") right = await sharePage(at);
  else if (at.k === "lib") { if (at.of === "home" && !search) { const to = library.first(around1()); if (to !== "home" && (box.dataset.at !== where() || library.arrived())) at = { k: "lib", of: to }; } right = await library.page(at.of, around1(), tools); }
  else if (at.k === "send") right = await library.sendPage(at.of, around1(), tools);
  else if (at.k === "inbox") { got = await invoke<Inbox>("inbox"); if (got.notice) notice = got.notice; right = await inboxPage(got); }
  else right = homePage(b);
  if (!b.on && (at.k === "nothing" || at.k === "class" || at.k === "general")) right = `<div class="way hint">Nothing is on yet. The zip of eq2cc has some triggers to begin with, in the folder <b>starter_triggers</b>. <button class="lk" data-do="starter">Choose the file</button></div>${right}`;
  if (mine !== turn || writing) return;
  const scroll = [box.querySelector(".tree .scroll")?.scrollTop ?? 0, box.querySelector(".pane")?.scrollTop ?? 0], same = box.dataset.at === where();
  const fresh1 = library.news(around1());
  box.innerHTML = `<div class="hd"><span class="gear bl">${BELL(b.all && b.on > 0)}</span><span>Triggers</span><span class="t">${b.on ? `${b.on} on${b.playing ? `, ${b.here === b.on ? "all" : b.here} of them ${b.here === 1 && b.on !== 1 ? "works" : "work"} here` : ""}` : "nothing is on yet"}</span>${b.waiting && at.k !== "inbox" ? `<button class="lk you" data-inbox>${b.waiting} from others wait${b.waiting === 1 ? "s" : ""} for you</button>` : ""}<div class="grab" data-tauri-drag-region></div><button class="tb" data-do="arrange" title="Move the big text and the timer bars">Place on screen</button><span class="t">All on</span><button class="sw${b.all ? "" : " off"}" data-do="all" role="switch" aria-checked="${b.all}"></button><button class="x" data-do="close" title="Close">✕</button></div>
    <div class="main"><div class="tree"><div class="tabs2"><button class="${tab === "mine" ? "yes" : ""}" data-tab="mine"><b>My triggers</b></button><button class="${tab === "learned" ? "yes" : ""}" data-tab="learned" title="What bosses and other players did in your fights">${SPARK}<b>Learned</b></button><button class="${tab === "library" ? "yes" : ""}" data-tab="library" title="Made by other players, to pick from">${SHELF}<b>Library</b>${fresh1 ? `<small>${fresh1} new</small>` : ""}</button></div><div class="top2"><input class="fld wide" data-field="search" maxlength="40" spellcheck="false" value="${esc(search)}" placeholder="Search">${tab === "mine" ? `<button class="tb on" data-do="new">+ New</button>` : ""}</div><div class="scroll">${tree(b)}</div>${tab === "library" ? library.foot() : ""}</div><div class="pane${at.k === "lib" || at.k === "send" ? " lib" : ""}">${right}</div></div>`;
  box.dataset.at = where(); box.querySelector(".tree .scroll")!.scrollTop = box.dataset.tab === tab ? scroll[0] : 0; box.dataset.tab = tab; if (same) box.querySelector(".pane")!.scrollTop = scroll[1]; shrink();
  // A list near the bottom opens upwards.
  const m = box.querySelector(".menu"), p = box.querySelector(".pane")!.getBoundingClientRect(); if (m && m.getBoundingClientRect().bottom > p.bottom) m.classList.add("up");
}
const where = () => at.k === "trigger" ? `t${at.t.id}` : at.k === "share" ? "share" : JSON.stringify(at);
/** Long words in the preview are drawn smaller, as in the game. */
function shrink() { const e = box.querySelector<HTMLElement>(".pv .order"), room = (box.querySelector<HTMLElement>(".pv")?.clientWidth ?? 0) * .6; if (e && e.scrollWidth > room) e.style.fontSize = `${Math.max(.4, room / e.scrollWidth)}em`; }

// ---- Changing things ----
/** A change to the trigger at the right. It is kept at once, except for a new one. */
async function put(by: Partial<Trigger>) {
  if (at.k !== "trigger") return; const t: Trigger = { ...at.t, ...by }; if (!t.words.trim()) t.words = at.t.words || "Trigger"; at = { ...at, t };
  if (at.draft !== "new") { t.id = await invoke<number>("set_trigger", { trigger: t }); at = { k: "trigger", t }; } await draw();
}
/** To the other list, and back to what was at the right there. */
const turnTo = (to: Tab) => { if (to === tab) return; if (to === "library") library.look(false); was[tab] = at; tab = to; remember(); };
const go = (to: At) => { if (at.k === "lib") { library.left(at.of); library.reset(); } if (to.k === "lib" || to.k === "send") turnTo("library"); if (to.k === "general" || to.k === "boss" || to.k === "class") turnTo("learned"); if (to.k === "inbox" || to.k === "trigger" && (to.draft === "new" || tab === "library" && !to.draft)) turnTo("mine"); if (to.k !== "inbox") notice = ""; at = to; menu = ""; copied = ""; naming = ""; picking = false; sure = 0; if (to.k !== "trigger") { found = null; foundFor = ""; } void draw(); };
const newOne = () => { found = null; foundFor = ""; more = false; const p: Place = at.k === "boss" ? { in: "boss", boss: at.boss, zones: [at.zone] } : at.k === "class" && at.cls && at.cls !== "*" ? { in: "class", class: at.cls } : { in: "general" }; go({ k: "trigger", draft: "new", t: fresh({ kind: "chat", text: "", regex: false }, p, "", { timer: true, colour: 2 }) }); };
function kindOf(k: string, t: Trigger): When { const text = words(t); return k === "ability" ? { kind: k, name: text, by: "" } : k === "hand" ? { kind: k, text } : k === "save" ? { kind: k, spell: "" } : { kind: k as "chat" | "line", text, regex: false }; }

/** Somebody wrote in a field and left it. */
async function wrote(what: string, v: string) {
  if (what.startsWith("name:")) { naming = ""; if (v.trim()) await invoke("person", { list: what.slice(5), name: v, on: true }); return draw(); }
  if (what === "search") { search = v.trim(); return draw(); } if (what === "nick") { await invoke("library_set", { on: null, auto: null, nick: v }); return draw(); } if (at.k !== "trigger") return draw(); const t = at.t, w = t.when; v = v.trim();
  if (what === "words" || what === "voice" || what === "note" || what === "early_words") return put({ [what]: v });
  if (what === "secs") return put({ secs: seconds(v) ?? undefined, timer: seconds(v) ? true : t.timer });
  if (what === "early_secs") return put({ early_secs: Math.min(60, Math.max(1, parseInt(v) || 3)) });
  if (what === "whom") return put({ whom: v ? { who: "one", name: v } : t.whom.who === "one" ? { who: "anybody" } : t.whom });
  if (what === "text") { const n: When = w.kind === "ability" ? { ...w, name: v } : "text" in w ? { ...w, text: v } : w; const guess = v.replace(/[*\d].*$/, "").trim().split(/\s+/).slice(0, 2).join(" ").slice(0, 40); return put({ when: n, words: t.words && t.words !== auto ? t.words : auto = upper(guess) }); }
}
/** The words that were suggested, as long as nobody wrote better ones. */
let auto = "";
async function press(b: HTMLElement) {
  const d = b.dataset, t = at.k === "trigger" ? at.t : null;
  if (d.fold !== undefined) { if (search) return; folds.set(d.fold, !d.open); remember(); return draw(); }
  if (d.kinds !== undefined) { if (d.kinds === "*") picked.clear(); else if (!picked.delete(d.kinds)) picked.add(d.kinds); remember(); return draw(); }
  if (d.tab) { const to = d.tab as Tab; if (to === tab) return; turnTo(to); return go(was[to] ?? begin()); }
  if (d.inbox !== undefined) return go({ k: "inbox" });
  if (await library.press(d, at.k === "lib" || at.k === "send" ? at.of : "", tools)) return;
  if (d.much && at.k === "share") { copied = ""; at = { ...at, much: d.much as Much }; return draw(); }
  if (d.copy) { await invoke("copy", { text: ready[d.copy as "chat" | "text"] }); copied = d.copy; setTimeout(() => { copied = ""; void draw(); }, 2500); return draw(); }
  if (d.answer) { await invoke("answer", { id: Number(d.item2), what: d.answer, only: d.only === undefined ? null : Number(d.only) }); return draw(); }
  if (d.try) { const s = got?.items.find(i => i.id === Number(d.try))?.list[Number(d.only)]; if (s) void invoke("try_out", { list: [s.t] }); return; }
  if (d.inside) { inside = inside === Number(d.inside) ? 0 : Number(d.inside); return draw(); }
  if (d.listen && got) { await invoke("listen_in", { what: d.listen, on: !got[d.listen as "group"] }); return draw(); }
  if (d.person) { await invoke("person", { list: d.person, name: d.name, on: false }); return draw(); }
  if (d.naming) { naming = d.naming; await draw(); await invoke("typing", { on: true }); box.querySelector<HTMLInputElement>("[data-field^=name]")?.focus(); return; }
  if (d.trigger) { const l = board!.list.find(x => x.id === Number(d.trigger)); if (l) { const { lo: _, hi: __, here: ___, ...own } = l; found = null; foundFor = ""; go({ k: "trigger", t: own }); } return; }
  if (d.boss !== undefined) return go({ k: "boss", boss: d.boss, zone: d.in! });
  if (d.general !== undefined) return go({ k: "general" }); if (d.class !== undefined) return go({ k: "class", cls: d.class });
  if (d.warn === "on" && page) { const i = page.items[Number(d.at)]; await change(i, page, { on: !usual(i, page).on }); return draw(); }
  if (d.item !== undefined && page) { const x = usual(page.items[Number(d.item)], page); found = null; foundFor = ""; return go({ k: "trigger", t: x, draft: x.id ? undefined : "learned" }); }
  if (d.cast !== undefined && spells) { const x = trig(spells.spells[Number(d.cast)]); if (!x.on || !await leftover(x, trig({ ...spells.spells[Number(d.cast)], trigger: null }))) await invoke("set_trigger", { trigger: { ...x, on: !x.on } }); return draw(); }
  if (d.spell !== undefined && spells) { const x = trig(spells.spells[Number(d.spell)]); found = null; foundFor = ""; return go({ k: "trigger", t: x, draft: x.id ? undefined : "learned" }); }
  if (d.menu) { menu = menu === d.menu ? "" : d.menu; return draw(); }
  if (d.kind && t) { auto = ""; found = null; foundFor = ""; picking = false; return put({ when: kindOf(d.kind, t) }); }
  if (d.colour) return put({ colour: Number(d.colour) });
  if (d.line !== undefined && t && lately) { const text = lately[Number(d.line)]; picking = false; await wrote("text", text.slice(0, 300)); return; }
  if (d.pick && t) {
    const v = d.value!; menu = "";
    if (d.pick === "kind") { found = null; foundFor = ""; return put({ when: kindOf(v, t) }); } if (d.pick === "spell") return put({ when: { kind: "save", spell: v } }); if (d.pick === "by") return put({ when: { ...(t.when as { kind: "ability"; name: string; by: string }), by: v } });
    if (d.pick === "sound") { if (v) void invoke("play_sound", { name: v }); return put({ sound: v }); } if (d.pick === "finish") return put({ finish: v === "y" });
    if (d.pick === "play") return put({ play: (v === "any" || v === "healers" ? { as: v } : { as: "class", class: v }) as Play });
    const z = t.place.in === "zone" ? t.place.zone : t.place.in === "boss" ? t.place.zones[0] : ""; if (d.pick === "place") return put({ place: v.startsWith("class:") ? { in: "class", class: v.slice(6) } : v ? { in: "zone", zone: v } : { in: "general" } }); if (d.pick === "inboss") return put({ place: v ? { in: "boss", boss: v, zones: [z] } : { in: "zone", zone: z } });
    return draw();
  }
  if (d.chip) {
    const v = d.value!; if (d.chip === "view") return go(at.k === "boss" ? { ...at, zone: v } : { k: "class", cls: v }); if (!t) return;
    if (d.chip === "whom") return put({ whom: { who: v } as Whom });
    if (d.chip === "zone" && t.place.in === "boss") { const on = t.place.zones.includes(v), zones = on ? t.place.zones.filter(z => z !== v) : [...t.place.zones, v]; if (zones.length) return put({ place: { ...t.place, zones } }); } return;
  }
  if (t?.when.kind === "shield" && (d.block !== undefined || d.sudden !== undefined)) { const w = t.when, off = d.block === undefined ? w.off : w.off.includes(d.block) ? w.off.filter(k => k !== d.block) : [...w.off, d.block]; return put({ when: { ...w, sudden: d.sudden === undefined ? w.sudden : !w.sudden, off } }); }
  if (d.set && t) { const k = d.set; if (k === "regex") return put({ when: { ...(t.when as { kind: "chat"; text: string; regex: boolean }), regex: !(t.when as { regex: boolean }).regex } }); return put({ [k]: !t[k as "on" | "show" | "say" | "timer" | "early" | "anybody"] }); }
  switch (d.do) {
    case "close": menu = ""; void invoke("close_triggers"); return; case "arrange": { const s = await invoke<{ arranging: boolean }>("setup"); void invoke("arrange", { on: !s.arranging }); return; }
    case "all": await invoke("all_on", { on: !board!.all }); return draw(); case "new": auto = ""; return newOne(); case "cancel": return go(begin());
    case "share": { if (t && !t.id) { const id = await invoke<number>("set_trigger", { trigger: { ...t, on: false } }); at = { k: "trigger", t: { ...t, id, on: false } }; } const p = at.k === "trigger" ? at.t.place : null, back = at;
      return go({ k: "share", t: at.k === "trigger" ? at.t : null, boss: at.k === "boss" ? at.boss : p?.in === "boss" ? p.boss : "", zone: at.k === "boss" ? at.zone : p?.in === "boss" ? p.zones[0] : p?.in === "zone" ? p.zone : "", much: at.k === "trigger" ? "one" : at.k === "boss" ? "boss" : "part", back }); }
    case "back": return go(at.k === "share" ? at.back : begin()); case "starter": go({ k: "inbox" }); void invoke("open_triggers_file"); return; case "openfile": void invoke("open_triggers_file"); return; case "paste": notice = ""; await invoke("paste_triggers", { text: null }); return draw();
    case "savefile": if (at.k === "share") { const a = at, p = parts(a).find(x => x.much === a.much) ?? parts(a)[0]; void invoke("share_file", { ids: p.list.map(x => x.id), name: p.name }); } return;
    case "more": more = !more; return draw(); case "learned": return put({ secs: undefined }); case "listen": if (t) void invoke("say", { words: t.voice || t.words }); return;
    case "test": if (t) void invoke("try_out", { list: [t] }); return; case "testall": if (page) { const on = page.items.flatMap(i => i.trigger?.on ? [i.trigger] : []); if (on.length) void invoke("try_out", { list: on }); } return;
    case "pick": picking = !picking; if (picking && t) pickLines(t); return draw();
    case "save": if (t && !(await invoke<Form>("trigger_form", { trigger: t })).problem) { const id = await invoke<number>("set_trigger", { trigger: { ...t, words: t.words || upper(words(t)).slice(0, 40) } }); at = { k: "trigger", t: { ...t, id } }; await draw(); } return;
    case "delete": if (Date.now() < sure && t) { sure = 0; if (t.id) await invoke("drop_trigger", { id: t.id }); go(tab === "mine" ? begin() : t.place.in === "boss" ? { k: "boss", boss: t.place.boss, zone: t.place.zones[0] } : t.place.in === "class" ? { k: "class", cls: t.place.class || null } : begin()); } else { sure = Date.now() + 4000; setTimeout(() => void draw(), 4050); void draw(); } return;
  }
}
/** Words are being written. This is the only time the window takes the keyboard from the game. */
frame.addEventListener("focusin", e => { if ((e.target as HTMLElement).dataset.field) writing = true; });
frame.addEventListener("focusout", e => { const i = e.target as HTMLInputElement; if (!i.dataset.field) return; writing = false; void invoke("typing", { on: false }); naming = ""; void (i.value === i.defaultValue ? draw() : wrote(i.dataset.field, i.value)); });
frame.addEventListener("keydown", e => { const i = e.target as HTMLInputElement; if (!i.dataset.field) return; if (e.key === "Enter") i.blur(); if (e.key === "Escape") { i.value = i.defaultValue; i.blur(); } });
/** While somebody writes what to listen for, how often it was in the log is counted, and the list at the left follows the search. */
frame.addEventListener("input", e => {
  const i = e.target as HTMLInputElement; if (i.dataset.field === "search") { search = i.value.trim(); box.querySelector(".tree .scroll")!.innerHTML = tree(board!); return; }
  if (i.dataset.field !== "text" || at.k !== "trigger") return; const w = at.t.when, t = { ...at.t, when: w.kind === "ability" ? { ...w, name: i.value } : { ...w, text: i.value } as When }; clearTimeout(wait);
  wait = window.setTimeout(async () => { const f = await invoke<Found>("look_for", { trigger: t }), u = box.querySelector(".under"); if (writing && i.isConnected && u) u.innerHTML = i.value.trim() ? f.times ? `<span class="good">✓</span> found ${f.times === 1 ? "once" : `${f.times} times`} in your log, like “${esc(f.lines[0] ?? "")}”` : `<span class="warn">–</span> not found in the end of your log` : ""; }, 250);
});
frame.addEventListener("mousedown", e => {
  if (e.button) return; const el = e.target as HTMLElement, i = el.closest<HTMLInputElement>("input[data-field]"); if (i) { menu = ""; void invoke("typing", { on: true }).then(() => i.focus()); return; }
  const b = el.closest<HTMLElement>("[data-fold], button, [data-item], [data-spell], [data-way], [data-row]"); if (!b) { if (menu) { menu = ""; void draw(); } return; }
  // What is being written is kept first, or the click would throw it away.
  if (writing) { const a = document.activeElement as HTMLInputElement | null; e.preventDefault(); a?.blur(); setTimeout(() => void press(b), 60); } else void press(b);
});

const fit = () => { const z = Math.min(1.6, Math.max(.5, innerWidth / 1530)); frame.style.setProperty("zoom", String(z)); frame.style.height = `${innerHeight / z}px`; };
addEventListener("resize", () => { fit(); shrink(); }); fit();
edges();
document.addEventListener("contextmenu", e => e.preventDefault());
/** "t:7": a trigger. "b:Name|Zone": a boss, and with "|3" its fourth line. */
async function jump() {
  const s = await invoke<string | null>("go_to"); if (!s) return draw(); if (s === "inbox") return go({ k: "inbox" }); const [k, rest] = [s.slice(0, 2), s.slice(2)];
  if (k === "t:") { const b = await invoke<Board>("board", { open: [] }), l = b.list.find(x => x.id === Number(rest)); if (l) { const { lo: _, hi: __, here: ___, ...own } = l; turnTo("mine"); return go({ k: "trigger", t: own }); } }
  if (k === "b:") { const [boss, zone, n] = rest.split("|"); folds.set(`z:${zone}`, true); if (n === undefined) return go({ k: "boss", boss, zone }); page = await invoke<Page>("boss_page", { boss, zone }); const x: Item | undefined = page.items[Number(n)]; if (x) { const t = usual(x, page); turnTo("learned"); return go({ k: "trigger", t, draft: t.id ? undefined : "learned" }); } }
  return draw();
}
void listen("go", () => void jump()); void listen("look", () => void draw()); for (const e of ["triggers", "saved", "library"]) void listen(e, () => { library.spoil(); void draw(); });
void listen("waiting", () => void draw());
// Another zone: that one opens by itself, and the others fold.
void listen("place", () => { for (const k of [...folds.keys()]) if (/^(m:|l:)?z:/.test(k)) folds.delete(k); void draw(); });
library.look(false); void jump();
