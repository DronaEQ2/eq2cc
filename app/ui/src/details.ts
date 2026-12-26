import "./theme";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { edges } from "./edges";
import { badge, classIcon, clock, colour, day, esc, late, num, present, skull, spellIcon, time, type Fight, type Player } from "./common";
import { busy, filter, history, pressed } from "./history";
import { icon, none, type Pic } from "./pictures";
import { hover, report, type Report } from "./report";
import { choose, forget, point as spot, storyPage, summaryPage, type Summary } from "./summary";
import { castsCard, noDouble, type Cast } from "./casts";
import { card, line } from "./misses";
import { cardAt, cardHtml, count, forgetCard, load, press, warningsPage, wrote } from "./warnings";
import { clicked, heads, sorted, type Column, type Order } from "./sort";
import { noTicks, ticksCard, under, type Ticks } from "./ticks";

type Row = { name: string; from: string | null; total: number; pct: number; per_sec: number; hits: number; missed: number[]; zero: number; to_hit: number; avg: number; min: number; max: number; crit: number; doubled: number; uses: number; adc: number | null; unjudged: string | null; casts: Cast[]; lines: number | null; legendary: number; fabled: number; mythical: number; kind: string; pet: boolean; ward: boolean; auto: boolean; stopped: number; icon: [number, number] | null; boss: boolean; ticks: Ticks | null };
type Cure = { effect: string; on: string; curse: boolean; times: number };
type Totals = { hits: number; to_hit: number; crit: number; doubled: number; uses: number; adc: number | null; unjudged: string | null; legendary: number; fabled: number; mythical: number };
type Details = { fight: Fight; breakdown: { player: Player; totals: Totals; damage_out: Row[]; damage_in: Row[]; heal_out: Row[]; heal_in: Row[]; cures: Cure[]; recaps: Recap[] }; show_deaths: boolean; show_fight: boolean; list: boolean; key: Key | null; whole: boolean };
export type Key = { server: string; me: string; start: number };
type Recap = { at: number; by: string; seconds: { through: number; stopped: number; healed: number; hits: number }[]; hits: (Pic & { through: number; stopped: number; max: number; hits: number })[]; help: { name: string; from: string; total: number; ward: boolean }[]; last: [number, number][] };
type Tab = "damage_out" | "damage_in" | "heal_out" | "heal_in" | "cures" | "deaths";

const box = document.getElementById("c")!, frame = document.getElementById("w")!;
let tab = (localStorage.getItem("detailsTab") as Tab) || "damage_out";
let last = 0, timer = 0, listed = false, sure = 0;
/** A fight that is over has a summary, a story, everyone's numbers, and what its boss can be warned about. Picked from the list, it opens on the summary or the story, whichever was used last. */
type View = "summary" | "story" | "numbers" | "warnings";
const page = (): View => localStorage.getItem("fightView") === "story" ? "story" : "summary";
let view: View = "numbers", told: Summary | null = null, wiped: Report | null = null, toldKey = "";
/** Which death is shown: seconds into the fight. Null is this person's last one. */
let deathAt: number | null = null;

const pct = (v: number) => `${v.toFixed(0)}%`;
const tiers = (r: { legendary: number; fabled: number; mythical: number }) => r.legendary + r.fabled + r.mythical ? `${r.legendary} / ${r.fabled} / ${r.mythical}` : none;
/** The rate, and under it how many casts it comes from: 100% of one cast is not 100% of seventy. A bare dash is only for what does not double. */
const adc = (r: { adc: number | null; unjudged: string | null; doubled: number; uses: number }) => r.adc !== null ? `<div>${pct(r.adc)}<small>${r.doubled} of ${r.uses}</small></div>`
  : r.unjudged ? `<div><span class="dim">–</span><small>${esc(r.unjudged)}</small></div>` : `<span class="dim">–</span>`;
const ADC = "Ability double cast: how many casts landed twice. A spell that works over time counts once, not for every tick. Point at a number to see every cast.";
const STOPPED = "How much of it was stopped by wards and interceptions. The totals show the full hits.";
const LFM = "Legendary, Fabled and Mythical crits";

/** Only what somebody did, not what was done to them. */
const ticking = (r: Row) => tab === "damage_out" || tab === "heal_out" ? r.ticks : null;

/** What each table is sorted by, as long as the window lives: it stays for the next person, so the same column can be compared. Afterwards it is the total again. */
const orders: Partial<Record<Tab, Order>> = {}, TOTAL: Order = { key: "total", up: false };
const order = (): Order | null => orders[tab] ?? (tab === "cures" ? null : TOTAL);
/** Sorted as it always is, no column is lit. */
const lit = () => { const o = order(); return !!o && !(tab !== "cures" && o.key === "total" && !o.up); };
function columns(): Column<Row>[] {
  const out = tab === "damage_out", into = tab === "damage_in", crits = (r: Row) => r.legendary + r.fabled + r.mythical;
  return [{ key: "name", head: "Ability", words: true, of: r => r.name }, { key: "total", head: "Total", of: r => r.total }, { key: "pct", head: "%", of: r => r.total }, { key: "rate", head: "Per sec", of: r => r.per_sec }, { key: "hits", head: "Hits", of: r => r.hits },
    { key: "avg", head: "Average", of: r => r.avg }, { key: "min", head: "Min", of: r => r.min }, { key: "max", head: "Max", of: r => r.max },
    ...(out || into ? [{ key: "landed", head: out ? "To hit" : "Landed", of: (r: Row) => r.to_hit, more: (r: Row) => r.hits }] : []), ...(into ? [{ key: "stopped", head: "Absorbed", hint: STOPPED, of: (r: Row) => r.stopped || null }] : []),
    { key: "crit", head: "Crit", of: r => r.ward ? null : r.crit, more: r => r.hits }, ...(out ? [{ key: "adc", head: "ADC", hint: ADC, of: (r: Row) => r.adc, more: (r: Row) => r.uses }] : []),
    ...(into ? [] : [{ key: "tiers", head: "L / F / M", hint: `${LFM}. Sorted by Mythical, then Fabled, then Legendary`, of: (r: Row) => crits(r) ? [r.mythical, r.fabled, r.legendary] : null }])];
}
const CURES: Column<Cure>[] = [{ key: "effect", head: "Effect cured", words: true, of: c => c.effect }, { key: "on", head: "Cured from", words: true, of: c => c.on }, { key: "type", head: "Type", words: true, of: c => c.curse ? "Curse" : "Det" }, { key: "times", head: "Times", of: c => c.times }];

async function table(d: Details) {
  const b = d.breakdown, out = tab === "damage_out", into = tab === "damage_in", healing = tab === "heal_out" || tab === "heal_in";
  const rows = b[tab as Exclude<Tab, "cures" | "deaths">];
  if (!rows.length) return `<div class="msg mut">Nothing here in this fight.</div>`;
  const top = rows[0].total || 1, c = out ? colour(b.player.class) : into ? "rgb(var(--red))" : "var(--heal)";
  const cols = columns(), by = order(), l = lit() ? cols.findIndex(c => c.key === by!.key) : -1, mark = (at: number, also = "") => { const c = [at === l ? "lit" : "", also].filter(Boolean).join(" "); return c ? ` class="${c}"` : ""; };
  const t = b.totals, p = b.player;
  const all = out ? `<tr class="all">${["All abilities", num(p.damage), "100%", num(p.dps), String(t.hits), "", "", "", pct(t.to_hit), pct(t.crit), adc(t), tiers(t)].map((x, at) => `<td${at === 10 ? ` data-adc="-1"` : ""}${mark(at)}>${x}</td>`).join("")}</tr>` : "";
  // The bars show the total, whatever the table is sorted by.
  const lines = await Promise.all(sorted(rows, cols, by).map(async ([r, i]) => {
    const who = r.from === null ? "" : r.from === "Unknown" ? "unknown source" : esc(r.from);
    const small = [who, r.ward ? "ward" : healing ? "" : r.kind, ticking(r) ? under(ticking(r)!) : ""].filter(Boolean).join(" · ");
    const name = esc(r.name[0].toUpperCase() + r.name.slice(1));
    const cells = [
      `<div class="an">${await icon(r, healing)}<span title="${name}">${name}<small>${small || "&nbsp;"}</small></span></div>`,
      `<div class="bar"><i style="width:${(r.total / top * 100).toFixed(1)}%;background:${c}"></i><b>${num(r.total)}</b></div>`,
      `${r.pct.toFixed(1)}%`, num(r.per_sec), String(r.hits), num(r.avg), num(r.min), num(r.max),
      ...(healing ? [] : [pct(r.to_hit)]), ...(into ? [r.stopped ? pct(r.stopped) : none] : []), r.ward ? none : pct(r.crit), ...(out ? [adc(r)] : []), ...(into ? [] : [tiers(r)]),
    ];
    return `<tr>${cells.map((x, at) => at === 4 ? `<td data-hits="${i}"${mark(at, ticking(r) ? "has" : "")}>${x}</td>` : at === 8 && !healing ? `<td data-miss="${i}"${mark(at)}>${x}</td>` : out && at === 10 ? `<td data-adc="${i}"${mark(at)}>${x}</td>` : `<td${mark(at)}>${x}</td>`).join("")}</tr>`;
  }));
  return `<table><tr>${heads(cols, by, l >= 0)}</tr>${all}${lines.join("")}</table>`;
}

async function cures(list: Cure[]) {
  if (!list.length) return `<div class="msg mut">No cures in this fight.</div>`;
  const [det, curse] = await Promise.all([spellIcon(747, 316), spellIcon(785, 316)]);
  const by = order(), l = CURES.findIndex(c => c.key === by?.key);
  const rows = sorted(list, CURES, by).map(([c]) => { const u = c.curse ? curse : det; return `<tr>${[`<div class="an"><span class="ab">${u ? `<img src="${u}">` : ""}</span><span>${esc(c.effect)}</span></div>`, esc(c.on), c.curse ? "Curse" : "Det", `<b>${c.times}</b>`].map((x, at) => `<td${at === l ? ` class="lit"` : ""}>${x}</td>`).join("")}</tr>`; });
  return `<table><tr>${heads(CURES, by, true)}</tr>${rows.join("")}</table>`;
}

const RED = "rgb(var(--red))", BLUE = "var(--absorbed)", GREEN = "rgb(var(--green))";
/** What the killer did in the last second, in words. The log does not always name the killer, nor always the hit. */
function howDied(r: Recap) {
  const hidden = r.by === "Unknown" ? "The game does not say what killed them. " : "";
  if (!r.last.length) return hidden || "The log does not show the final hit.";
  const top = Math.max(...r.last.map(h => h[0])), big = r.last.filter(h => h[0] >= top / 4), shown = big.slice(-3).map(h => num(h[0]));
  const list = shown.length > 1 ? `${shown.slice(0, -1).join(", ")} and ${shown.at(-1)}` : shown[0];
  const stopped = big.reduce((s, h) => s + h[1], 0);
  return `${hidden}Last second: ${big.length > 1 ? `${big.length} big hits, ${big.length > 3 ? "the last three " : ""}` : "one big hit, "}${list}${stopped ? " got through" : ""}. ${stopped ? `Wards stopped another ${num(stopped)}.` : `The log shows no ward on ${big.length > 1 ? "them" : "it"}.`}`;
}
/** Bars up: what hit. Bars down: healing. One scale for both. */
function chart(r: Recap) {
  const up = Math.max(...r.seconds.map(s => s.through + s.stopped), 1), down = Math.max(...r.seconds.map(s => s.healed)), room = 150, k = room / (up + down), base = 18 + up * k;
  const cols = r.seconds.map((s, i) => {
    const ago = r.seconds.length - 1 - i, all = s.through + s.stopped, bar = (v: number, c: string, round: string) => v ? `<i style="height:${Math.max(v * k, 1.5).toFixed(1)}px;background:${c};border-radius:${round}"></i>` : "";
    return `<div class="sec" title="Got through ${num(s.through)}, absorbed ${num(s.stopped)}, healed ${num(s.healed)}, ${s.hits} hits"><div class="up" style="height:${base.toFixed(1)}px">${all ? `<span>${num(all)}</span>` : ""}${bar(s.stopped, BLUE, "3px 3px 0 0")}${bar(s.through, RED, s.stopped ? "0" : "3px 3px 0 0")}</div><div class="down">${bar(s.healed, GREEN, "0 0 3px 3px")}${s.healed ? `<span>+${num(s.healed)}</span>` : ""}</div><b class="${ago ? "mut" : "end"}">${ago ? `−${ago} s` : "died"}</b></div>`;
  });
  const key = (c: string, t: string) => `<span class="key" style="background:${c}"></span>${t}`;
  return `<div class="ch"><div class="keys mut"><span>Last 10 seconds</span>${key(RED, "got through")}${key(BLUE, "absorbed")}${key(GREEN, "healed")}</div><div class="secs" style="height:${room + 58}px"><i class="base" style="top:${base.toFixed(1)}px"></i>${cols.join("")}</div></div>`;
}
async function deaths(d: Details) {
  const p = d.breakdown.player, r = d.breakdown.recaps.find(x => x.at === deathAt) ?? d.breakdown.recaps.at(-1);
  if (!r) return `<div class="msg mut">${d.fight.died.length ? `${esc(p.name)} did not die in this fight. Pick a death on the left.` : "Nobody died in this fight."}</div>`;
  const killer = r.by === "Unknown" ? undefined : r.hits.find(h => h.from === r.by);
  const hits = await Promise.all(r.hits.filter(h => h.through + h.stopped > 0).map(async h => `<tr><td><div class="an">${await icon(h, false)}<span title="${esc(h.name)}">${esc(h.name)}<small>${h.from === "Unknown" ? "unknown source" : esc(h.from ?? "")}</small></span></div></td><td><b>${num(h.through)}</b></td><td>${h.stopped ? num(h.stopped) : none}</td><td>${num(h.max)}</td><td>${h.hits}</td></tr>`));
  const help = r.help.slice(0, 8).map(h => `<tr><td><div class="an"><span>${esc(h.name)}<small>${esc(h.from)}</small></span></div></td><td><b>${num(h.total)}</b><small>${h.ward ? "absorbed" : "healed"}</small></td></tr>`);
  return `<div class="kill">${killer ? await icon(killer, false) : ""}<span><b>${r.by === "Unknown" ? "Died" : `Killed by ${esc(r.by)}`}</b> at ${time(r.at)}<br><small>${howDied(r)}</small></span></div>${chart(r)}
    <div class="two"><table><tr><th>What hit ${esc(p.name)}</th><th>Got through</th><th>Absorbed</th><th>Biggest</th><th>Hits</th></tr>${hits.join("") || `<tr><td class="mut" colspan="5">Nothing in the log.</td></tr>`}</table><table><tr><th>Who helped</th><th></th></tr>${help.join("") || `<tr><td class="mut" colspan="2">Nobody, as far as the log shows.</td></tr>`}</table></div>`;
}

let turn = 0;
async function draw() {
  if (writing) return;                                                          // or the words would vanish while they are written
  last = Date.now(); const mine = ++turn;
  const d = await invoke<Details | null>("details");
  if (!d) {
    if (!listed) { listed = true; fit(); }
    const left = await history(null, null); if (mine !== turn) return;
    now = null; delete box.dataset.key;
    box.innerHTML = `<div class="hd"><span>Past fights</span><div class="grab" data-tauri-drag-region></div><button class="x" data-close title="Close">✕</button></div><div class="main"><div class="pastlist">${left}</div></div>`;
    return;
  }
  const f = d.fight, p = d.breakdown.player, secs = f.secs, over = !f.live && !d.whole;
  if (d.list !== listed) { listed = d.list; fit(); }
  if (d.show_deaths) { tab = "deaths"; deathAt = null; view = "numbers"; }
  if (d.show_fight) { view = page(); deathAt = null; sure = 0; forget(); }
  const id = `${d.key?.server}|${d.key?.me}|${f.start}|${secs}`;
  if (over && view !== "numbers" && toldKey !== id) { const [s, r] = await Promise.all([invoke<Summary | null>("summary"), f.outcome === "Wipe" ? invoke<Report | null>("report") : null]); if (mine !== turn) return; [told, wiped, toldKey] = [s, r, id]; }
  const warned = over && await load(); if (mine !== turn) return;
  const shown: View = view === "warnings" ? warned ? view : "numbers" : over && told && toldKey === id ? view : "numbers";
  const shownDeath = deathAt ?? d.breakdown.recaps.at(-1)?.at;
  const body = shown !== "numbers" ? "" : tab === "cures" ? await cures(d.breakdown.cures) : tab === "deaths" ? await deaths(d) : await table(d);
  const views = over ? `<div class="views">${([["summary", "Summary"], ["story", "Story"], ["numbers", "Everyone's numbers"], ...(warned ? [["warnings", `Warnings${count() ? ` <b class="warn">${count()}</b>` : ""}`]] : [])] as [View, string][]).map(([k, t]) => `<button class="tb${k === shown ? " on" : ""}" data-view="${k}">${t}</button>`).join("")}</div>` : "";
  const parts = shown === "summary" && wiped ? await report(wiped, f) : { before: "", after: "" };
  const right = shown !== "numbers" ? `<div class="half">${views}${shown === "warnings" ? await warningsPage() : shown === "story" ? await storyPage(told!, f) : await summaryPage(told!, f, parts.before, parts.after)}</div>` : `<div class="who">${await people(d, shownDeath)}</div><div class="half">${views}<div class="tabs">${tabs(p, secs)}</div>${tab === "damage_out" || tab === "damage_in" ? line(d.breakdown[tab], tab === "damage_out") : ""}<div class="list">${body}</div></div>`;
  const left = d.list ? `<div class="pastlist">${await history(d.key, d.whole ? f.start : null)}</div>` : "";
  const cls = p.class ? p.class[0].toUpperCase() + p.class.slice(1) : "", mark = f.live ? `<span class="dot"></span>` : d.whole ? "" : badge(f.outcome);
  const since = p.joined === null ? "" : `<span class="since" title="From the first thing they did to the end of the fight">Joined at ${time(p.joined)} &nbsp;·&nbsp; since then <b>${num(p.joined_dps)}</b> DPS${p.healing ? ` &nbsp;<b>${num(p.joined_hps)}</b> HPS` : ""}</span>`;
  const when = f.live ? "" : `${day(f.start) === day(Date.now() / 1000) ? "" : `${day(f.start)} `}${clock(f.start)}, `;
  const title = shown !== "numbers" ? `${mark}<span>${esc(f.title)}</span><span class="t">${when}${time(secs)}</span>` : `${await classIcon(p.class)}<span>${esc(p.name)}</span><span class="t">${cls}</span><span class="t">·</span>${mark}<span class="t">${esc(f.title)}, ${when}${time(secs)}${d.whole ? " of fighting" : ""}</span>${since}`;
  const bin = d.list && d.key && !f.live ? `<button class="tb${Date.now() < sure ? " red" : ""}" data-delete title="Delete this fight from the Saved fights folder">${Date.now() < sure ? "Sure? Click again" : "Delete"}</button>` : "";
  if (mine !== turn) return;
  const key = `${tab}|${p.name}|${f.start}|${shown}|${tab === "deaths" ? shownDeath : ""}|${JSON.stringify(orders[tab] ?? "")}`, same = box.dataset.key === key, y = box.querySelector(".list")?.scrollTop ?? 0, s = box.querySelector(".story")?.scrollTop ?? 0, z = box.querySelector(".pastlist .scroll")?.scrollTop ?? 0;
  const askHtml = shown === "story" ? await cardHtml() : ""; if (mine !== turn) return;
  box.innerHTML = `<div class="hd"><button class="tb${d.list ? " on" : ""}" data-list title="${d.list ? "Hide" : "Show"} your past fights">☰ Fights</button>${title}<div class="grab" data-tauri-drag-region></div>${bin}<button class="x" data-close title="Close">✕</button></div><div class="main">${left}${right}</div>`;
  box.dataset.key = key; now = d;
  ask.innerHTML = askHtml; ask.hidden = !askHtml;
  if (same) { box.querySelector(".list")!.scrollTop = y; const e = box.querySelector(".story"); if (e) e.scrollTop = s; }
  const past = box.querySelector(".pastlist .scroll"); if (past) past.scrollTop = z;
  place();
  point();
}
let now: Details | null = null;
/** The people in the fight, or on the Deaths tab everyone who died, in order. */
async function people(d: Details, shownDeath?: number) {
  const f = d.fight, p = d.breakdown.player;
  if (tab === "deaths" && f.died.length) return `<div class="h2">Deaths in order</div>` + (await Promise.all(f.died.map(async x => { const q = f.players.find(y => y.name === x.who); return `<div class="r go${x.who === p.name && x.at === shownDeath ? " on" : ""}" data-player="${esc(x.who)}" data-at="${x.at}"><span class="at mut">${time(x.at)}</span>${await classIcon(q?.class ?? "")}<span class="nm">${esc(x.who)}</span></div>`; }))).join("");
  const list = present(f), top = Math.max(...list.map(x => x.damage), 1);
  return (await Promise.all(list.map(async x => `<div class="r go${x.name === p.name ? " on" : ""}" data-player="${esc(x.name)}"><div class="f" style="width:${(x.damage / top * 100).toFixed(1)}%;background:${colour(x.class)}"></div>${await classIcon(x.class)}<span class="nm">${esc(x.name)}${skull(x)}${late(x, true)}</span><span class="big">${num(x.dps)}</span></div>`))).join("");
}
function tabs(p: Player, secs: number) {
  const one = (k: Tab, label: string, v: number) => `<button class="tab${k === tab ? " on" : ""}" data-tab="${k}"><div class="k">${label}</div><div class="v">${num(v / secs)}<small> /s &nbsp;${num(v)}</small></div></button>`;
  return one("damage_out", "Outgoing damage", p.damage) + one("damage_in", "Incoming damage", p.taken) + one("heal_out", "Outgoing heals", p.healing) + one("heal_in", "Incoming heals", p.healed)
    + `<button class="tab${tab === "cures" ? " on" : ""}" style="flex:.8" data-tab="cures"><div class="k">Cures</div><div class="v">${p.det}<small> det</small> ${p.curse}<small> curse</small></div></button><button class="tab${tab === "deaths" ? " on" : ""}" style="flex:.5" data-tab="deaths"><div class="k">Deaths</div><div class="v">${p.deaths}</div></button>`;
}
/** The card of a bell in the story: right of that line, and always all of it in the window. */
const ask = document.createElement("div"); ask.className = "misscard ask"; ask.hidden = true; frame.append(ask);
function place() {
  if (ask.hidden) return; const b = box.querySelector(`[data-bell="${cardAt()}"]`)?.closest(".ev")?.getBoundingClientRect(), s = box.querySelector(".story")?.getBoundingClientRect(); if (!b || !s) return;
  const z = Number(frame.style.getPropertyValue("zoom")) || 1, w = frame.getBoundingClientRect();
  ask.style.left = `${(s.right - w.left) / z + 6}px`; ask.style.top = `${Math.max(60, Math.min((b.top - w.top) / z - 40, w.height / z - ask.offsetHeight - 14))}px`;
}
/** Words are being written. This is the only time the window takes the keyboard from the game. */
let writing = false;
frame.addEventListener("focusin", e => { if ((e.target as HTMLElement).dataset.words !== undefined) writing = true; });
frame.addEventListener("focusout", e => { const i = e.target as HTMLInputElement; if (i.dataset.words === undefined) return; writing = false; void invoke("typing", { on: false }); void wrote(i).then(draw); });
frame.addEventListener("keydown", e => { const i = e.target as HTMLInputElement; if (i.dataset.words === undefined) return; if (e.key === "Enter") i.blur(); if (e.key === "Escape") { i.value = i.defaultValue; i.blur(); } });
frame.addEventListener("mousedown", e => { const i = (e.target as HTMLElement).closest<HTMLElement>("label, input")?.closest("label, .wrow")?.querySelector<HTMLInputElement>("[data-words]"); if (i && !e.button) void invoke("typing", { on: true }).then(() => i.focus()); });
ask.addEventListener("mousedown", e => { const b = (e.target as HTMLElement).closest<HTMLElement>("[data-warn]"); if (b && !e.button) void press(b).then(draw); });
/** At most once a second while a fight is running, so the numbers can be read. */
const soon = () => { if (!timer) timer = window.setTimeout(() => { timer = 0; void draw(); }, Math.max(0, 1000 - (Date.now() - last))); };

// The whole table always fits: a wider window means bigger text, a taller one means more rows.
const fit = () => { const z = Math.min(1.6, Math.max(.5, innerWidth / (listed ? 1570 : 1240))); frame.style.setProperty("zoom", String(z)); frame.style.height = `${innerHeight / z}px`; };
addEventListener("resize", fit); fit();

box.addEventListener("mousedown", e => {
  const b = (e.target as HTMLElement).closest<HTMLElement>("button, [data-player], [data-fight], [data-fold], [data-item], [data-col]"); if (!b || e.button) return;
  const d = b.dataset;
  if (d.col) { orders[tab] = tab === "cures" ? clicked(CURES, order(), d.col) : clicked(columns(), order(), d.col); void draw(); return; }
  if (d.close !== undefined) { void invoke("close_details"); return; }
  if (d.list !== undefined) { void invoke("show_list", { on: !listed }).then(draw); return; }
  if (d.bell !== undefined || d.warn || d.item) { void press(b).then(draw); return; }
  if (d.view) { view = d.view as View; forgetCard(); if (view === "summary" || view === "story") localStorage.setItem("fightView", view); void draw(); return; }
  if (d.metric || d.solo !== undefined) { choose(d.metric, d.solo); void draw(); return; }
  if (d.delete !== undefined) {
    if (Date.now() >= sure) { sure = Date.now() + 4000; setTimeout(() => void draw(), 4050); void draw(); return; }
    sure = 0; const key = now?.key; if (key) void invoke("delete_fight", { key }).then(() => next(key)).catch(e => failed(e)); return;
  }
  if (d.player) {
    if ((e.target as HTMLElement).closest("[data-deaths]") || (view !== "numbers" && d.at !== undefined)) tab = "deaths"; else if (view !== "numbers" && tab === "deaths") tab = "damage_out";
    view = "numbers";
    deathAt = d.at === undefined ? null : Number(d.at); void invoke("look_at", { player: d.player }).then(draw); return;
  }
  if (d.tab) { tab = d.tab as Tab; deathAt = null; localStorage.setItem("detailsTab", tab); void draw(); return; }
  const go = pressed(b); if (go) void go.then(draw).catch(e => failed(e)); else void draw();
});
/** The card of the To hit or Hits number under the mouse, or of the one that was clicked: that one stays. Looked up again after every redraw, or it would vanish each second of a running fight. */
const tip = document.createElement("div"); tip.className = "misscard"; tip.hidden = true; frame.append(tip);
let mouse: [number, number] | null = null;
type Pin = { kind: "hits" | "miss" | "adc"; name: string; from: string | null; tab: Tab; player: string };
let pin: Pin | null = null;
const CELLS = "[data-miss], [data-hits], [data-adc]", ALL = "All abilities";
const kindOf = (cell: HTMLElement): Pin["kind"] => cell.dataset.hits !== undefined ? "hits" : cell.dataset.adc !== undefined ? "adc" : "miss";
/** The row a number stands in. For the line above all others: everything together. */
function rowOf(cell: HTMLElement): Row | undefined {
  if (!now || tab === "cures" || tab === "deaths") return undefined;
  const rows = now.breakdown[tab], i = Number(cell.dataset[kindOf(cell)]);
  return i < 0 ? { ...rows[0], name: ALL, from: null, hits: now.breakdown.totals.hits, casts: rows.flatMap(r => r.casts), adc: now.breakdown.totals.adc, unjudged: now.breakdown.totals.unjudged } : rows[i];
}
function pinned() {
  if (!pin || !now || pin.tab !== tab || pin.player !== now.breakdown.player.name) return null;
  if (pin.name === ALL) return box.querySelector<HTMLElement>(`[data-adc="-1"]`);
  const i = now.breakdown[pin.tab as "damage_out"].findIndex(r => r.name === pin!.name && r.from === pin!.from);
  return box.querySelector<HTMLElement>(`[data-${pin.kind}="${i}"]`);
}
function point() {
  spot(box, card2, frame, mouse);
  const stay = pinned(); if (!stay) pin = null;
  const at = mouse && document.elementFromPoint(...mouse)?.closest<HTMLElement>(CELLS);
  // A number without ticks only answers a click. A card at every number the mouse passes would be in the way.
  const cell = stay ?? (at && (at.dataset.miss !== undefined || at.dataset.adc !== undefined && !!at.querySelector("small") || at.classList.contains("has")) ? at : null), row = cell ? rowOf(cell) : undefined;
  box.querySelectorAll(".pinned").forEach(x => x.classList.remove("pinned")); stay?.classList.add("pinned");
  // Scrolled out of sight: the card waits until its number is back.
  const c = cell?.getBoundingClientRect(), l = box.querySelector(".list")?.getBoundingClientRect();
  tip.hidden = !row || !c || !l || c.bottom < l.top || c.top > l.bottom; if (tip.hidden || !row || !cell || !c) return;
  const hits = cell.dataset.hits !== undefined, double = cell.dataset.adc !== undefined, name = row.name[0].toUpperCase() + row.name.slice(1), over = ticking(row), heal = tab === "heal_out" || tab === "heal_in";
  tip.classList.toggle("wide", double);
  tip.innerHTML = double ? row.adc === null && row.unjudged === null ? noDouble(name) : castsCard(name, row.hits, row.casts, row.lines, !!row.ticks, row.name !== ALL) : !hits ? card(row, tab === "damage_out") : over ? ticksCard(row.name, row.hits, over, heal) : noTicks(row.name, row.hits, tab === "damage_out" || tab === "heal_out", row.ward, heal);
  const z = Number(frame.style.getPropertyValue("zoom")) || 1, w = frame.getBoundingClientRect();
  // Beside the number, on the side where it hides least: left of To hit, right of Hits.
  tip.style.left = hits ? `${(c.right - w.left) / z + 8}px` : ""; tip.style.right = hits ? "" : `${(w.right - c.left) / z + 8}px`; tip.style.top = `${Math.max(8, Math.min((c.top - w.top) / z - 12, w.height / z - tip.offsetHeight - 12))}px`;
}
const card2 = document.createElement("div"); card2.className = "misscard spot"; card2.hidden = true; frame.append(card2);
addEventListener("mousemove", e => { mouse = [e.clientX, e.clientY]; point(); });
document.addEventListener("mouseleave", () => { mouse = null; point(); });
// A click keeps the card open. A second one on the same number, or one anywhere else, closes it.
box.addEventListener("mousedown", e => {
  if (e.button) return;
  if (!ask.hidden && !(e.target as HTMLElement).closest("[data-bell]")) { forgetCard(); ask.hidden = true; }
  const cell = (e.target as HTMLElement).closest<HTMLElement>(CELLS), row = cell && rowOf(cell), was = pinned();
  pin = row && cell !== was ? { kind: kindOf(cell), name: row.name, from: row.from, tab, player: now!.breakdown.player.name } : null;
  mouse = [e.clientX, e.clientY]; point();
});
box.addEventListener("scroll", () => { point(); place(); }, true);
box.addEventListener("mousemove", e => { const s = (e.target as HTMLElement).closest<SVGSVGElement>("svg.line"); if (s && wiped) hover(s, e.clientX, wiped); });
/** After deleting one: the one below it in the list. */
async function next(gone: Key) { const k = filter.after(gone); if (k) await invoke("open_fight", { key: k }); await draw(); }
function failed(why: unknown) { filter.error = String(why); void draw(); }
edges();
document.addEventListener("contextmenu", e => e.preventDefault());
// Somebody was clicked on the meter: their numbers, not the report.
void listen<boolean>("opened", e => { if (e.payload) view = "numbers"; void draw(); });
void listen("changed", soon);
void listen("triggers", () => { if (!writing) void draw(); });
// More fights in the folder: the list is out of date, and a wipe may have more kills to be compared with.
// Every saved fight teaches something, also about the one on the screen.
void listen("saved", () => { if (!busy()) toldKey = ""; soon(); });
void draw();
