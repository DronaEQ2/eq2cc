/** One finished fight on a page: how it went second by second, and what happened. */
import { classIcon, clock, day, esc, late, num, present, time, type Fight } from "./common";
import { none, shield } from "./pictures";
import { bell, type Cue } from "./warnings";

type Person = { name: string; dealt: number[]; healed: number[]; taken: number[] };
type Told = { at: number; cue: Cue | null } & (
  | { kind: "warning"; who: string; text: string; boss: boolean; times: number; until: number }
  | { kind: "attack"; name: string; from: string; people: number; sum: number; times: number; until: number }
  | { kind: "died"; who: string[]; by: string } | { kind: "killed"; who: string; times: number } | { kind: "cures"; n: number; until: number } | { kind: "curse"; name: string; on: string[]; by: string[] }
  | { kind: "joined"; who: string } | { kind: "froze"; until: number } | { kind: "gave_up" } | { kind: "end"; outcome: string; boss: string });
export type Summary = { people: Person[]; attacks: { name: string; from: string; total: number; share: number; at: number[] }[]; warnings: [number, string][]; cures: [number, number][]; froze: [number, number][]; other: { start: number; secs: number; dps: number; fastest: boolean } | null; story: Told[]; shield: { at: [number, number, number][]; lost: number; share: number; hits: number } | null };

/** One colour for each person, for the whole fight. Tested to be told apart, also by the colour blind. In a raid the rest is grey. */
const COL = ["var(--p1)", "var(--p2)", "var(--p3)", "var(--p4)", "var(--p5)", "var(--p6)", "var(--p7)", "var(--p8)"], REST = "var(--rest)";
const RED = "rgb(var(--red))", GREEN = "rgb(var(--green))", YELLOW = "var(--warning)", HIT = "var(--attack)", GRID = "var(--line)", INK = "var(--ink)";
const METRICS = { dealt: "Damage", healed: "Healing", taken: "Damage taken" } as const;
type Metric = keyof typeof METRICS;
let metric: Metric = (localStorage.getItem("graph") as Metric) in METRICS ? localStorage.getItem("graph") as Metric : "dealt";
/** The person picked in the legend. The others fade. */
let solo: string | null = null;

const list = (v: string[]) => v.length > 1 ? `${v.slice(0, -1).join(", ")} and ${v.at(-1)}` : v[0] ?? "";
const upper = (s: string) => s ? s[0].toUpperCase() + s.slice(1) : s;
const colour = (i: number) => COL[i] ?? REST;
/** Single seconds jump too much to be read. */
const smooth = (v: number[]) => v.map((_, i) => { const a = v.slice(Math.max(0, i - 2), i + 3); return a.reduce((x, y) => x + y, 0) / a.length; });
/** The next round number above, so that the scale can be read. */
const round = (v: number) => { const p = 10 ** Math.floor(Math.log10(Math.max(v, 1))); return [1, 1.5, 2, 3, 4, 5, 6, 8, 10].map(k => k * p).find(k => k >= v) ?? v; };
const short = (v: number) => num(v).replace(/\.0(?=[A-Z])/, "");

type Drawn = { left: number; right: number; width: number; low: number; secs: number; lines: { name: string; i: number; v: number[] }[]; s: Summary; f: Fight };
let drawn: Drawn | null = null;

function graph(s: Summary, f: Fight, wide: boolean) {
  const W = wide ? 1240 : 760, L = wide ? 170 : 58, R = W - 18, top = s.froze.length ? 26 : 12, h = wide ? 158 : 250, secs = f.secs;
  const x = (t: number) => Number((L + t / Math.max(secs, 1) * (R - L)).toFixed(1)), lines = s.people.map((p, i) => ({ name: p.name, i, v: smooth(p[metric]) }));
  const most = round(Math.max(...lines.flatMap(l => l.v), 1)), y = (v: number) => Number((top + h - v / most * h).toFixed(1)), step = [5, 10, 15, 30, 60, 120, 300, 600].find(k => secs / k <= (wide ? 9 : 7)) ?? 1200;
  const text = (at: number, down: number, t: string, how = "") => `<text x="${at}" y="${down}" ${how}>${t}</text>`;
  let out = ""; const lanes: string[] = []; let low = top + h + (wide ? 12 : 20);
  const lane = (name: string, title: string, marks: string) => { lanes.push(`<g><title>${esc(title)}</title><rect x="${L}" y="${low + 3}" width="${R - L}" height="18" rx="3" fill="var(--panel)"/>${text(14, low + 16, esc(name.length > 21 ? `${name.slice(0, 20)}…` : name), `style="fill:${INK}"`)}</g><g transform="translate(0 ${low + 12})">${marks}</g>`); low += 24; };
  const deaths = [...new Set(f.died.map(d => d.at))];
  if (wide) {
    if (deaths.length) lane("Deaths", "Somebody of your group died", deaths.map(t => `<circle cx="${x(t)}" r="6.5" fill="${RED}" stroke="rgb(var(--back))" stroke-width="2"/>`).join(""));
    if (s.shield) lane("Shielded", "Your hits on the boss did hardly anything", s.shield.at.map(([a, b]) => `<rect x="${x(a)}" y="-7" width="${Math.max(4, x(Math.min(b, secs)) - x(a))}" height="14" rx="3" style="fill:var(--hold)"/>`).join(""));
    if (s.warnings.length) lane("Warnings", "What enemies said and what the game showed on the screen", s.warnings.map(([t]) => `<path d="M${x(t)},-7l7,7l-7,7l-7,-7z" style="fill:${YELLOW};stroke:rgb(var(--back));stroke-width:2"/>`).join(""));
    for (const a of s.attacks) lane(a.name, `${a.name}, ${a.from}: ${num(a.total)}, ${Math.round(a.share * 100)}% of the damage on your group`, a.at.map(t => `<rect x="${x(t) - 2.5}" y="-7" width="5" height="14" rx="2" fill="${HIT}"/>`).join(""));
    if (s.cures.length) lane("Cures", "Cures by your group", s.cures.map(([t, n]) => `<circle cx="${x(t)}" r="${n > 2 ? 6.5 : 4.5}" fill="${GREEN}" stroke="rgb(var(--back))" stroke-width="1.5"/>`).join(""));
  } else {
    lanes.push(s.story.map(t => `<circle cx="${x(t.at)}" cy="${low - 6}" r="4.5" fill="${told(t)[0]}" stroke="rgb(var(--back))" stroke-width="1.5"/>`).join("")); low += 6;
  }
  for (const [a, b] of s.froze) out += `<rect x="${x(a)}" y="${top}" width="${x(b) - x(a)}" height="${low - top}" fill="var(--mut)" opacity=".13"><title>The game froze. What happened in these seconds was written all at once at the end, so it is shared out evenly.</title></rect>`;
  if (wide && metric === "dealt") for (const [a, b] of s.shield?.at ?? []) out += `<rect x="${x(a)}" y="${top}" width="${Math.max(2, x(Math.min(b, secs)) - x(a))}" height="${h}" style="fill:var(--hold)" opacity=".17"/>`;
  for (let t = step; t <= secs; t += step) out += `<line x1="${x(t)}" x2="${x(t)}" y1="${top}" y2="${low}" stroke="${GRID}" opacity=".6"/>`;
  for (const k of [0, .5, 1]) out += `<line x1="${L}" x2="${R}" y1="${y(most * k)}" y2="${y(most * k)}" stroke="${GRID}"/>${k ? text(L - 9, y(most * k) + 4, short(most * k), `text-anchor="end"`) : ""}`;
  if (wide) out += text(14, top + h / 2, `${METRICS[metric]}`, `style="fill:${INK};font-weight:600;font-size:14px"`) + text(14, top + h / 2 + 18, "per second");
  // Those who did least are drawn first, and whoever was picked last, on top.
  const order = [...lines].sort((a, b) => Number(a.name === solo) - Number(b.name === solo) || b.i - a.i);
  out += order.map(l => `<path d="M${l.v.map((v, t) => `${x(t)},${y(v)}`).join("L")}" stroke="${colour(l.i)}" ${solo && l.name !== solo ? `opacity=".16"` : ""}/>`).join("") + lanes.join("");
  if (wide) for (const t of deaths) out += `<line x1="${x(t)}" x2="${x(t)}" y1="${top}" y2="${low}" stroke="${RED}" opacity=".5"/>`;
  for (const [a, b] of s.froze) if (x(b) - x(a) > 40) out += text((x(a) + x(b)) / 2, top - 8, x(b) - x(a) > 66 ? "game froze" : "froze", `text-anchor="middle" style="font-size:11px"`);
  for (let t = 0; t <= secs; t += step) out += text(x(t), low + 19, time(t), `text-anchor="middle"`);
  drawn = { left: L, right: R, width: W, low, secs, lines, s, f };
  return `<svg class="line graph" viewBox="0 0 ${W} ${low + 26}">${out}<line class="hair" y1="${top - 6}" y2="${low}" stroke="${INK}" visibility="hidden"/></svg>`;
}
const buttons = (s: Summary) => `<div class="legend"><span>${(Object.keys(METRICS) as Metric[]).map(m => `<button class="tb${m === metric ? " on" : ""}" data-metric="${m}">${METRICS[m]}</button>`).join("")}</span>${s.people.slice(0, COL.length).map((p, i) => `<button class="who1${solo && solo !== p.name ? " off" : ""}" data-solo="${esc(p.name)}" title="Click to see only this person's line. Click again for all."><i style="background:${colour(i)}"></i>${esc(p.name)}</button>`).join("")}${s.people.length > COL.length ? `<span class="who1"><i style="background:${REST}"></i>others</span>` : ""}</div>`;

function tiles(s: Summary, f: Fight) {
  const tile = (k: string, v: string, sub: string, c = "") => `<div><small>${k}</small><b${c ? ` style="color:${c}"` : ""}>${v}</b><small>${sub || "&nbsp;"}</small></div>`;
  const sum = (k: "dps" | "hps" | "taken" | "det" | "curse") => f.players.reduce((a, p) => a + p[k], 0), o = s.other, by = o ? o.secs - f.secs : 0, kill = f.outcome === "Kill", cures = sum("det") + sum("curse");
  const versus = !o ? "" : o.fastest ? `your fastest kill took ${time(o.secs)}` : by === 0 ? "just like your last kill" : `${time(Math.abs(by))} ${by > 0 ? "faster" : "slower"} than your last kill`;
  const best = [...f.players].sort((a, b) => b.det + b.curse - a.det - a.curse)[0], names = [...new Set(f.died.map(d => d.who))];
  return `<div class="tiles"${o ? ` title="Compared with the kill on ${day(o.start)}, ${clock(o.start)}"` : ""}>${tile(kill ? "Killed in" : f.outcome === "Wipe" ? "Wiped after" : "Lasted", time(f.secs), versus, kill ? "var(--good)" : f.outcome === "Wipe" ? "var(--bad)" : "")}${tile("Group DPS", num(sum("dps")), o ? `${o.fastest ? "fastest" : "last"} kill ${num(o.dps)}` : "")}${tile("Group HPS", num(sum("hps")), `damage on you ${num(sum("taken") / f.secs)} /s`)}${tile("Deaths", String(f.died.length), !f.died.length ? "nobody died" : names.length === 1 ? `${esc(names[0])}, ${time(f.died[0].at)}` : `first at ${time(f.died[0].at)}`)}${tile("Cures", String(cures), cures && best ? `most by ${esc(best.name)}` : "")}</div>`;
}
async function table(s: Summary, f: Fight) {
  const all = f.players.reduce((a, p) => a + p.damage, 0) || 1, cell = (n: number, t: string) => `<td>${n ? t : none}</td>`;
  const rows = await Promise.all(present(f).map(async p => `<tr class="go" data-player="${esc(p.name)}"><td><div class="an"><i class="mark" style="background:${colour(s.people.findIndex(q => q.name === p.name))}"></i>${await classIcon(p.class)}<span>${esc(p.name)}${late(p, true)}</span></div></td>${cell(p.damage, `<b>${num(p.dps)}</b>`)}${cell(p.damage, `${Math.round(p.damage / all * 100)}%`)}${cell(p.healing, num(p.hps))}${cell(p.taken, num(p.taken / f.secs))}${cell(p.det + p.curse, String(p.det + p.curse))}${cell(p.deaths, `<span class="bad">${p.deaths}</span>`)}</tr>`));
  return `<table class="crew"><tr><th>Person</th><th>DPS</th><th>%</th><th>HPS</th><th>Damage taken /s</th><th>Cures</th><th>Deaths</th></tr>${rows.join("")}</table>`;
}

/** What it cost to hit a boss that took hardly any damage. */
function cost(s: Summary) {
  const b = s.shield; if (!b) return ""; const long = b.at.map(([a, z]) => z - a), lo = Math.min(...long), hi = Math.max(...long), n = b.at.length, much = b.at.map(x => x[2]).sort((x, y) => x - y)[n >> 1];
  const how = `${n === 1 ? "Once" : `${n} times`}, ${lo === hi ? `${lo} seconds${n > 1 ? " each" : ""}` : `${lo} to ${hi} seconds`}.`;
  return `<div class="shcost">${shield()}<span><b>${b.lost > 0 ? `The shield ate about ${num(b.lost)} of your damage, ${Math.max(1, Math.round(b.share * 100))}% of what you did` : "The boss was shielded, and you lost nothing to it"}</b><small>${how}${b.hits ? ` ${b.hits} of your hits landed in it${much <= 2 ? " and did next to nothing" : ` at about ${much}% of their usual size`}.` : ""}</small></span></div>`;
}
/** `before` and `after`: the parts of the wipe report. */
/** A fight whose log is gone, saved by a version that did not keep the seconds. */
const plot = (s: Summary, f: Fight, wide: boolean) => f.players.some(p => p.damage > 0) && !s.people.some(p => p.dealt.some(v => v > 0)) ? (drawn = null, `<div class="msg mut">This fight was saved by an older version, without its seconds, and its log is gone. So there is no graph.</div>`) : `${buttons(s)}<div class="plot">${graph(s, f, wide)}</div>`;
export const summaryPage = async (s: Summary, f: Fight, before: string, after: string) => `<div class="list">${before}${tiles(s, f)}${plot(s, f, true)}${cost(s)}${await table(s, f)}${after}</div>`;

/** The colour of its dot, and the words. Nothing in them that the log does not say. */
function told(t: Told): [string, string] {
  switch (t.kind) {
    case "warning": { const said = /^says?, "(.*)"$/.exec(t.text); return [YELLOW, `${t.who ? said ? `<b>${esc(upper(t.who))}:</b> “${esc(said[1])}”` : `<b>${esc(upper(t.who))}</b> ${esc(t.text)}` : esc(t.text)}${t.times > 1 ? ` <small>${t.times} times until ${time(t.until)}</small>` : ""}`]; }
    case "attack": return [HIT, t.times > 1 ? `<b>${esc(t.name)}</b> landed ${t.times} times until ${time(t.until)}, ${num(t.sum)} in all` : `<b>${esc(t.name)}</b> hit ${t.people === 1 ? "one" : t.people} of you${t.until > t.at ? ` until ${time(t.until)}` : ""} for ${num(t.sum)}`];
    case "died": return [RED, `<b>${esc(list(t.who))} died</b>${t.by === "Unknown" ? "" : `, killed by ${esc(t.by)}`}`];
    case "killed": return [GREEN, `${esc(t.who)} died${t.times > 1 ? `, ${t.times} of them` : ""}`];
    case "cures": return [GREEN, `${t.n} cures${t.until > t.at ? ` until ${time(t.until)}` : ""}`];
    case "curse": return [GREEN, `${esc(list(t.by))} cured the curse <b>${esc(t.name)}</b> on ${esc(list(t.on))}`];
    case "joined": return ["var(--accent)", `${esc(t.who)} joined the fight`];
    case "froze": return ["var(--mut)", `The game froze for ${t.until - t.at} seconds`];
    case "gave_up": return ["var(--mut)", "You gave up"];
    default: return [t.outcome === "Kill" ? GREEN : t.outcome === "Wipe" ? RED : "var(--mut)", `<b>${t.outcome === "Kill" ? `${esc(upper(t.boss))} died` : t.outcome === "Wipe" ? "Wipe" : "The fight ended"}</b>`];
  }
}
export const storyPage = async (s: Summary, f: Fight) => `${tiles(s, f)}<div class="tale"><div class="story"><div class="h2">What happened</div>${s.story.map(t => { const [c, w] = told(t); return `<div class="ev${t.kind === "died" ? " go" : ""}" data-t="${t.at}"${t.kind === "died" ? ` data-player="${esc(t.who[0])}" data-at="${t.at}" title="Click to see how"` : ""}><u>${time(t.at)}</u><i style="background:${c}"></i><span>${w}</span>${bell(t.cue)}</div>`; }).join("")}</div><div class="list">${plot(s, f, false)}${await table(s, f)}</div></div>`;

export function choose(m: string | undefined, person: string | undefined) {
  if (m) { metric = m as Metric; localStorage.setItem("graph", m); }
  if (person !== undefined) solo = solo === person ? null : person;
}
export const forget = () => { solo = null; };

/** The line and the card under the mouse, over the graph or a line of the story. */
export function point(box: HTMLElement, card: HTMLElement, frame: HTMLElement, mouse: [number, number] | null) {
  const svg = box.querySelector<SVGSVGElement>("svg.graph"), hair = svg?.querySelector(".hair"), over = mouse && document.elementFromPoint(...mouse), row = over?.closest<HTMLElement>(".ev");
  box.querySelectorAll(".near").forEach(e => e.classList.remove("near")); card.hidden = true;
  if (!svg || !hair || !drawn) return;
  const g = svg.getBoundingClientRect(), d = drawn, one = g.width / d.width; let t = -1;
  if (row) t = Number(row.dataset.t); else if (mouse && over && svg.contains(over)) t = Math.round(((mouse[0] - g.left) / one - d.left) / (d.right - d.left) * d.secs);
  const on = t >= 0 && t <= d.secs; hair.setAttribute("visibility", on ? "visible" : "hidden"); if (!on) return;
  const at = d.left + t / Math.max(d.secs, 1) * (d.right - d.left); hair.setAttribute("x1", String(at)); hair.setAttribute("x2", String(at)); if (row) return;
  const rows = [...box.querySelectorAll<HTMLElement>(".ev")], last = rows.filter(r => Number(r.dataset.t) <= t).at(-1); if (last) for (const r of rows) if (r.dataset.t === last.dataset.t) r.classList.add("near");
  const cut = (s: string) => s.length > 95 ? `${s.slice(0, 94)}…` : s, events: string[] = [];
  const dead = d.f.died.filter(x => x.at === t).map(x => x.who); if (dead.length) events.push(`<em class="bad">${esc(list(dead))} died</em>`);
  if (!rows.length) { for (const [w, text] of d.s.warnings) if (w === t) for (const l of text.split("\n").slice(0, 2)) events.push(`<em>${esc(cut(l.replace(/^says?, /, "")))}</em>`); const hit = d.s.attacks.filter(a => a.at.includes(t)).map(a => a.name); if (hit.length) events.push(`<em>${esc(list(hit))} landed</em>`); }
  card.innerHTML = `<h4>${time(t)}</h4>${events.join("")}${d.lines.map(l => ({ ...l, now: l.v[t] ?? 0 })).filter(l => !solo || l.name === solo).sort((a, b) => b.now - a.now).slice(0, 8).map(l => `<div><i style="background:${colour(l.i)}"></i><span>${esc(l.name)}</span><b>${num(l.now)}</b></div>`).join("")}<p class="how">Average of 5 seconds</p>`;
  card.hidden = false; const z = Number(frame.style.getPropertyValue("zoom")) || 1, w = frame.getBoundingClientRect(), px = (g.left + at * one - w.left) / z, right = px + 14 + card.offsetWidth < w.width / z - 6;
  card.style.left = `${right ? px + 14 : px - 14 - card.offsetWidth}px`; card.style.top = `${Math.max(8, Math.min((g.top - w.top) / z - 8, w.height / z - card.offsetHeight - 8))}px`;
}
