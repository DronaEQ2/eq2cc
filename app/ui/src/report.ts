/** The wipe report: what was different from the kills, how it went, and every death. */
import { classIcon, clock, day, esc, num, time, type Fight } from "./common";
import { icon, none, type Pic } from "./pictures";

export type Reason =
  | { kind: "attack"; name: string; from: string; share: number; hits: number; hits_kill: number; deaths: number }
  | { kind: "adds"; name: string; wave: [number, number] | null; life: number; life_kill: number; at: number; alive: number; alive_kill: number }
  | { kind: "shield"; on: string; off: string; left: number; share: number; kills: number[] }
  | { kind: "curse"; name: string; missed: { at: number; died: number | null; who: string | null }[]; of: number }
  | { kind: "slow"; secs: number; dps: number; kills: [number, number] }
  | { kind: "crowd"; kinds: [string, number, number][]; most_kill: number }
  | { kind: "passed"; name: string; who: { who: string; times: number; from: number; to: number }[] }
  | { kind: "refused"; why: string; times: number; from: number; to: number };
type Row = { at: number; who: string; class: string; by: string; big: (Pic & { max: number }) | null; through: number; stopped: number; healed: number; curse: number | null; late: boolean };
export type Report = { most: { name: string; from: string; share: number; times: number | null } | null; reasons: Reason[]; chart: { name: string | null; this: number[]; kill: number[]; kill_start: number } | null; rows: Row[]; gave_up: number | null; kills: number };

const WORDS = ["None", "One", "Two", "Three", "Four", "Five", "Six"];
const pct = (v: number) => `${Math.round(v * 100)}%`;
const list = (v: string[]) => v.length > 1 ? `${v.slice(0, -1).join(", ")} and ${v.at(-1)}` : v[0];
const times = (n: number) => n === 1 ? "once" : n === 2 ? "twice" : `${n} times`;
/** "a rat" -> "rats". The game's names follow the usual rule well enough. */
const many = (s: string) => { const n = s.replace(/^an? /i, ""); return /(s|x|ch|sh)$/.test(n) ? `${n}es` : /[^aeiou]y$/.test(n) ? `${n.slice(0, -1)}ies` : `${n}s`; };
const upper = (s: string) => s[0].toUpperCase() + s.slice(1);

/** A title and one line that says what was counted. No advice, and nothing that was not measured. */
export function words(r: Reason, kills: number, deaths: number): [string, string] {
  if (r.kind === "attack") {
    const what = r.name === "Auto Attack" ? `Plain hits by ${r.from}` : r.name;
    return [`${what} landed`, `It hit ${times(r.hits)} and did ${r.share >= .995 ? "nearly all" : pct(r.share)} of the damage on your group${r.deaths ? `. It was the biggest hit before ${r.deaths} of ${deaths} deaths` : ""}. ${r.hits_kill ? `In your ${kills} kills it did far less` : `It never landed in your ${kills} kills`}.`];
  }
  if (r.kind === "adds") {
    const wave = r.wave ? `${WORDS[r.wave[0]] ?? r.wave[0]} come${r.wave[0] === 1 ? "s" : ""} every ${r.wave[1]} seconds. ` : "";
    return [`The ${many(r.name)} were not killed fast enough`, `${wave}They lived about ${r.life} seconds, ${r.life_kill} in the kill. At ${time(r.at)} there were ${r.alive} of them. In the kill there were never more than ${r.alive_kill}.`];
  }
  if (r.kind === "shield") return ["The boss was shielded for longer", `From "${r.on}" until "${r.off}" only about ${pct(r.left)} of your damage gets through. That was ${pct(r.share)} of this fight, against ${list(r.kills.map(pct))} of ${r.kills.length > 1 ? "the kills" : "the kill"}.`];
  if (r.kind === "slow") return ["Much less damage at the start", `${num(r.dps)} a second in the first ${r.secs} seconds. In your ${kills} kills it was between ${num(r.kills[0])} and ${num(r.kills[1])}.`];
  if (r.kind === "crowd") {
    const dead = r.kinds.reduce((n, k) => n + k[2], 0);
    return ["Adds kept coming and were not killed", `${list(r.kinds.map(k => `${k[1]} ${many(k[0])}`))} came. The log shows ${dead ? `only ${dead}` : "none"} of them killed. In ${kills === 1 ? "your kill" : `your ${kills} kills`} the boss was dead before more than ${r.most_kill} were there.`];
  }
  if (r.kind === "passed") return [`Cures did not reach ${list(r.who.map(w => w.who))}`, `While others were freed of ${r.name}, ${list(r.who.map(w => `${w.who} still had it ${times(w.times)} (${time(w.from)} to ${time(w.to)})`))}. The log does not say why.`];
  if (r.kind === "refused") return [`You were ${r.why}`, `The game refused what you tried to use ${times(r.times)}${r.from === r.to ? ` at ${time(r.from)}` : `, from ${time(r.from)} to ${time(r.to)}`}. It only says so when you press something, so it may have lasted longer.`];
  const died = r.missed.filter(m => m.died !== null), gaps = new Set(died.map(m => m.died! - m.at)), gap = [...gaps][0];
  const after = !died.length ? "" : died.length === r.missed.length ? `, and somebody died ${gaps.size === 1 ? `${gap} seconds later${died.length > 1 ? " each time" : ""}` : "soon after"}` : `. Somebody died soon after ${died.length} of them`;
  return [`The curse was missed ${times(r.missed.length)}`, `${r.name}: no cure at ${list(r.missed.map(m => time(m.at)))}${after}. The other ${r.of - r.missed.length} were cured.`];
}

const THIS = "var(--this)", KILL = "var(--kill)", RED = "rgb(var(--red))", W = 1040, LEFT = 44, RIGHT = W - 18;
function axis(secs: number, y: number) {
  const step = [15, 30, 60, 120, 300, 600].find(s => secs / s <= 8) ?? 1200; let s = "";
  for (let t = 0; t <= secs; t += step) s += `<text x="${x(t, secs)}" y="${y}" text-anchor="middle">${time(t)}</text>`;
  return s;
}
const x = (t: number, secs: number) => Number((LEFT + t / Math.max(secs, 1) * (RIGHT - LEFT)).toFixed(1));
/** How many adds were alive, in this fight and in the kill. */
function adds(r: Report, secs: number) {
  const c = r.chart!, H = 226, low = H - 26, top = Math.max(...c.this, ...c.kill, 4), step = [1, 2, 5, 10, 20, 50].find(s => top / s <= 4) ?? 100, high = Math.ceil(top / step) * step;
  const len = Math.max(secs, c.kill.length - 1), y = (v: number) => Number((low - v / high * (low - 14)).toFixed(1));
  const line = (v: number[]) => { let d = `M${x(0, len)},${y(v[0])}`; for (let t = 1; t < v.length; t++) if (v[t] !== v[t - 1] || t === v.length - 1) d += `H${x(t, len)}V${y(v[t])}`; return d; };
  let s = ""; for (let v = 0; v <= high; v += step) s += `<line x1="${LEFT}" x2="${RIGHT}" y1="${y(v)}" y2="${y(v)}" stroke="var(--line)"/><text x="${LEFT - 9}" y="${y(v) + 4}" text-anchor="end">${v}</text>`;
  if (r.gave_up !== null) { const g = x(r.gave_up, len), left = g > W / 2; s += `<line x1="${g}" x2="${g}" y1="${y(high)}" y2="${low}" stroke="var(--mut)" stroke-dasharray="4 4"/><text x="${g + (left ? -8 : 8)}" y="${y(high) + 13}" text-anchor="${left ? "end" : "start"}">you gave up, ${time(r.gave_up)}</text>`; }
  s += `<path d="${line(c.kill)}" stroke="${KILL}"/><path d="${line(c.this)}" stroke="${THIS}"/>`;
  for (const d of r.rows.filter(d => !d.late)) s += `<circle cx="${x(d.at, len)}" cy="${y(c.this[Math.min(d.at, c.this.length - 1)])}" r="6" fill="${RED}" stroke="rgb(var(--back))" stroke-width="2"/><text class="sk2" x="${x(d.at, len)}" y="${y(c.this[Math.min(d.at, c.this.length - 1)]) - 11}" text-anchor="middle">☠</text>`;
  const key = (col: string, t: string) => `<span class="key" style="background:${col}"></span>${t}`;
  return `<div class="ch"><div class="keys mut"><span>${c.name ? `${esc(upper(many(c.name)))} alive` : "Adds that came and were not killed"}</span><b class="tip"></b>${key(THIS, "this fight")}${key(KILL, `the kill on ${day(c.kill_start)}, ${clock(c.kill_start)}`)}</div>
    <svg class="line" viewBox="0 0 ${W} ${H}" data-secs="${len}">${s}${axis(len, H - 6)}<line class="hair" y1="${y(high)}" y2="${low}" stroke="var(--ink)" visibility="hidden"/></svg></div>`;
}
export async function report(r: Report, f: Fight) {
  const said = r.reasons.map((x, i) => { const [a, b] = words(x, r.kills, r.rows.length); return `<div class="why"><b>${i + 1}</b><span><strong>${esc(a)}</strong><small>${esc(b)}</small></span></div>`; }).join("");
  // No clear reason. What hit the group most is still worth knowing, and whether it is more than usual.
  const m = r.most, usual = !m || m.times === null ? "" : m.times >= 1.5 ? `, ${m.times >= 9.5 ? Math.round(m.times) : m.times.toFixed(1)} times as much per second as in ${r.kills === 1 ? "your kill" : "a usual kill"}` : m.times <= .67 ? `, less per second than in ${r.kills === 1 ? "your kill" : "a usual kill"}` : `, about as much per second as in ${r.kills === 1 ? "your kill" : "a usual kill"}`;
  const nothing = `${r.kills ? `Nothing stood out clearly against your ${r.kills === 1 ? "kill" : `${r.kills} kills`} of this boss.` : "No kill of this boss is saved yet, so there is nothing to compare with."}${m ? ` Most damage on your group came from <b>${esc(m.name === "Auto Attack" ? "plain hits" : m.name)}</b> by ${esc(m.from)}: ${pct(m.share)}${usual}.` : ""} The deaths are at the bottom.`;
  const box = `<div class="whys${said ? "" : " calm"}">${said ? `<div class="h">${r.kills ? "What was different from your kills" : "What went wrong"}</div>${said}` : nothing}</div>`;
  const early = r.rows.filter(d => !d.late).length;
  const rows = await Promise.all(r.rows.map(async (d, i) => {
    const line = d.late && i === early ? `<tr class="cut"><td colspan="7">After you gave up at ${time(r.gave_up!)}</td></tr>` : "";
    const big = d.big ? `<div class="an">${await icon(d.big, false)}<span>${esc(d.big.name === "Auto Attack" ? "Auto attack" : d.big.name)}<small>${num(d.big.max)}</small></span></div>` : `<span class="dim">not in the log</span>`;
    return `${line}<tr class="go${d.late ? " late2" : ""}" data-player="${esc(d.who)}" data-at="${d.at}"><td class="mut">${time(d.at)}</td><td><div class="an">${await classIcon(d.class)}<span>${esc(d.who)}${d.curse !== null ? `<small class="bad">curse not cured at ${time(d.curse)}</small>` : ""}</span></div></td><td>${d.by === "Unknown" ? `<span class="dim">not in the log</span>` : esc(d.by)}</td><td>${big}</td><td><b>${num(d.through)}</b></td><td>${d.stopped ? num(d.stopped) : none}</td><td>${d.healed ? `<span class="good">${num(d.healed)}</span>` : none}</td></tr>`;
  }));
  const table = rows.length ? `<table class="died"><tr><th>Time</th><th>Who died</th><th>Killed by</th><th>Biggest hit</th><th>Got through</th><th>Absorbed</th><th>Healed</th></tr>${rows.join("")}</table><div class="mut foot">Got through, absorbed and healed are for the last 10 seconds before each death. Click a line to see them second by second.</div>` : "";
  return { before: box, after: (r.chart ? adds(r, f.secs) : "") + table };
}
/** Under the mouse: the time, and how many there were. */
export function hover(svg: SVGSVGElement, clientX: number, r: Report) {
  const c = r.chart, hair = svg.querySelector(".hair"), tip = svg.parentElement!.querySelector(".tip"); if (!c || !hair || !tip) return;
  const b = svg.getBoundingClientRect(), len = Number(svg.dataset.secs), t = Math.round(((clientX - b.left) / b.width * W - LEFT) / (RIGHT - LEFT) * len);
  const on = t >= 0 && t <= len; hair.setAttribute("visibility", on ? "visible" : "hidden"); if (!on) { tip.textContent = ""; return; }
  hair.setAttribute("x1", String(x(t, len))); hair.setAttribute("x2", String(x(t, len)));
  tip.textContent = `${time(t)}:  ${c.this[t] ?? "–"} here, ${c.kill[t] ?? "–"} in the kill`;
}
