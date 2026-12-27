import { invoke } from "@tauri-apps/api/core";
import { emit, listen } from "@tauri-apps/api/event";
import { BELL } from "./pictures";
import { isLight, theme } from "./theme";
import { lines, type Sort, type Tab } from "./chat";
import { act, ARROW, fresh, line, update, type Update } from "./newer";
import { badge, BIGGEST, classIcon, clock, colour, esc, GEAR, late, look, NORMAL, num, present, skull, SMALLEST, time, WIDE, type Fight, type Outcome, type Player } from "./common";

type Past = { title: string; outcome: Outcome; start: number; secs: number; dps: number };
type Screen = { folder: boolean; places: number; character: string | null; fight: Fight | null; live: number | null; past: Past[] };

const frame = document.getElementById("w")!, box = document.getElementById("c")!;
let tab = (localStorage.getItem("tab") as Tab) || "DPS";
let picked: number | null = null, liveThen: number | null = null, shown = 0;
let open = false;
let locked = false;
let now: Fight | null = null;
let drawing = false, again = false;

/** The window's width, and how big everything in it is drawn. The height follows from how many people there are. */
let width = NORMAL, scale = 1, least = 310, view = look(), sort: Sort = "dps", words = [""];
/** The All tab has a width of its own. Both are kept as they are at 100%, so a change of size counts for both. */
const kept = () => tab === "All" ? "wideAll" : "wide";
function reread() {
  scale = Number(localStorage.getItem("scale")) || 1; view = look(); sort = (localStorage.getItem("sort") as Sort) || "dps";
  const old = Number(localStorage.getItem("width")); if (old) { localStorage.setItem("wide", String(old / scale)); localStorage.removeItem("width"); }      // up to 0.5.0
  width = (Number(localStorage.getItem(kept())) || (tab === "All" ? WIDE : NORMAL)) * scale; least = tab === "All" ? least : 310;
  locked = localStorage.getItem("locked") === "1"; frame.classList.toggle("locked", locked);
  frame.classList.toggle("glass", view.clear >= 20);
  // Bright things of the game show through a light window more than through a dark one, so there the same setting lets less through.
  const clear = view.clear / 100; frame.style.setProperty("--solid", String(1 - (isLight(theme()) ? clear ** 1.4 : clear)));
}
reread();
const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));
const fitting = () => clamp(width, least * scale, 1000 * scale);
async function apply(byHand = false, left = false) {
  scale = clamp(scale, SMALLEST, BIGGEST); const width = fitting();
  frame.style.setProperty("zoom", String(scale)); frame.style.width = `${width / scale}px`; shorten();
  await invoke("fit", { width, height: Math.ceil(frame.getBoundingClientRect().height), byHand, left });
}
for (const e of document.querySelectorAll<HTMLElement>(".edge")) {
  const x = !e.classList.contains("bottom"), left = e.classList.contains("left"), y = !left && !e.classList.contains("right");
  let from: { x: number; y: number; w: number; h: number; s: number } | null = null, waiting = false;
  e.addEventListener("pointerdown", p => { if (p.button) return; e.setPointerCapture(p.pointerId); from = { x: p.screenX, y: p.screenY, w: fitting(), h: frame.getBoundingClientRect().height, s: scale }; });
  e.addEventListener("pointermove", p => {
    if (!from) return;
    // Sideways makes it wider. Down makes everything bigger, so the edge stays under the mouse.
    if (y) scale = clamp(from.s * (from.h + p.screenY - from.y) / from.h, SMALLEST, BIGGEST);
    if (x) width = from.w + (p.screenX - from.x) * (left ? -1 : 1);
    if (!waiting) { waiting = true; requestAnimationFrame(() => { waiting = false; void apply(true, left); }); }
  });
  const done = () => { if (!from) return; from = null; width = fitting(); void apply(true, left); localStorage.setItem(kept(), String(width / scale)); localStorage.setItem("scale", String(scale)); void emit("look"); };
  for (const t of ["pointerup", "pointercancel", "lostpointercapture"]) e.addEventListener(t, done);
  if (x && y) e.addEventListener("dblclick", () => { localStorage.removeItem(kept()); localStorage.removeItem("scale"); void emit("look"); });
}

/** A clock turned back: the past fights. */
const PAST = `<svg viewBox="0 0 24 24" width="100%" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 12a8.5 8.5 0 1 0 2.6-6.1L3.5 8.4"/><path d="M3.5 3.6v4.8h4.8"/><path d="M12 7.6V12l3.2 2"/></svg>`;
const COPY = `<svg viewBox="0 0 24 24" width="17" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15H4V5a1 1 0 0 1 1-1h10v1"/></svg>`;
/** Locked, the meter can be neither dragged nor resized by hand. */
const lock = (on: boolean) => `<svg viewBox="0 0 24 24" width="100%" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="11" width="14" height="10" rx="2"/><path d="${on ? "M8 11V7.5a4 4 0 0 1 8 0V11" : "M8 11V7.5a4 4 0 0 1 7.8-1.2"}"/></svg>`;
const grab = () => `<div class="grab"${locked ? "" : " data-tauri-drag-region"}></div>`;
let copied = 0, waiting = 0, newer: Update | null = null;
/** A fight has begun since the meter was started. A last fight from before is shown too, and that one does not count. */
let fought = false;

/** Counts down without redrawing everything: see tick(). */
function pill(ready: number, secs: number) {
  const left = Math.ceil(ready - Date.now() / 1000);
  return left > 0 ? `<span class="pill wait" data-ready="${ready}" data-secs="${secs}" title="Every ${secs} s, as far as the log shows" style="--done:${Math.min(100, (secs - left) / secs * 100).toFixed(0)}%">${left} s</span>` : `<span class="pill ready">Ready</span>`;
}
setInterval(() => { for (const e of box.querySelectorAll<HTMLElement>("[data-ready]")) e.outerHTML = pill(Number(e.dataset.ready), Number(e.dataset.secs)); }, 500);

const cell = (v: string, w: number, cls = "", style = "") => `<span class="c ${cls}" style="width:${w}px;${style}">${v}</span>`;
const zero = (v: number) => v ? String(v) : `<span class="dim">0</span>`;
type Column = { head: string; width: number; of: (p: Player) => string; total?: string; sort?: Sort };

async function body(f: Fight) {
  const cures = tab === "Cures", everything = tab === "All";
  const value = (p: Player) => everything ? p[sort] : tab === "DPS" ? p.dps : tab === "HPS" ? p.hps : p.det + p.curse;
  const list = present(f).sort((a, b) => value(b) - value(a) || b.damage - a.damage);
  const sum = (g: (p: Player) => number) => list.reduce((s, p) => s + g(p), 0), top = Math.max(...list.map(value), 0);
  // Only while following the game: how long until each one can cure a curse again.
  const wait = (cures || everything) && view.countdown && list.some(p => p.curse_ready !== null);
  const big = (v: string) => `<span class="big">${v}</span>`;
  const rate = (k: "dps" | "hps", head: string): Column => ({ head, width: 84, of: p => big(num(p[k])), total: num(sum(p => p[k])), sort: k });
  const share = (k: "dps" | "hps", width: number): Column => { const all = sum(p => p[k]); return { head: "%", width, of: p => `<span class="pc">${(all ? p[k] / all * 100 : 0).toFixed(0)}%</span>` }; };
  const count = (k: "det" | "curse", head: string, width: number): Column => ({ head, width, of: p => big(zero(p[k])), total: String(sum(p => p[k])), sort: k });
  const columns: Column[] = everything ? [rate("dps", "DPS"), ...(view.percent ? [share("dps", 52)] : []), rate("hps", "HPS"), count("det", "Det", 50), count("curse", "Curse", 58)]
    : cures ? [count("det", "Det", wait ? 52 : 60), count("curse", "Curse", wait ? 62 : 66)] : [rate(tab === "DPS" ? "dps" : "hps", tab), ...(view.percent ? [share(tab === "DPS" ? "dps" : "hps", 58)] : [])];
  if (wait) columns.push({ head: "Cure Curse", width: everything ? 100 : 96, of: p => p.curse_ready === null ? "" : p.down ? `<span class="pill down">Dead</span>` : pill(p.curse_ready, p.curse_secs) });
  // The All tab always keeps room for a name: icon and edges, the name, and the columns.
  least = everything ? 70 + 90 + columns.reduce((s, c) => s + c.width, 0) : 310;

  const head = columns.map(c => cell(everything && c.sort ? `<button class="by${c.sort === sort ? " on" : ""}" data-sort="${c.sort}" title="Sort by ${c.head}">${c.head}${c.sort === sort ? " ▾" : ""}</button>` : c.head, c.width)).join("");
  const rows = await Promise.all(list.map(async p => {
    const v = value(p), bar = v ? `<div class="f" style="width:${(v / top * 100).toFixed(1)}%;background:${colour(p.class)}"></div>` : "";
    return `<div class="r go${p.me ? " me" : ""}" data-player="${esc(p.name)}">${bar}${await classIcon(p.class)}<span class="nm">${esc(p.name)}${view.skulls ? skull(p) : ""}${late(p)}</span>${columns.map(c => cell(c.of(p), c.width)).join("")}</div>`;
  }));
  const total = everything ? `<div class="sum"><span class="mut">Group</span>${columns.map(c => cell(c.total ?? "", c.width)).join("")}</div>` : "";
  const det = sum(p => p.det), curse = sum(p => p.curse), all = num(sum(value));
  // A narrow meter has no room for all the words beside the tabs. shorten() picks what fits, the tooltip has it all.
  words = everything ? [""] : cures ? [`Group ${det} det, ${curse} curse`, `${det} det, ${curse} curse`, `${det} / ${curse}`] : [`Group ${all}`, all];
  const tabs = (["DPS", "HPS", "Cures", "All"] as Tab[]).map(t => `<button class="tb${t === tab ? " on" : ""}" data-tab="${t}"${t === "All" ? ` title="DPS, HPS and cures together"` : ""}>${t}</button>`).join("");
  return `<div class="cols mut"><span style="flex:1"></span>${head}</div><div class="rows">${rows.join("")}</div>${total}<div class="ft">${tabs}${Date.now() < copied ? `<span class="g ok">✓ Copied</span>` : `<span class="g mut" title="${words[0]}">${words[0]}</span><button class="cp" data-copy title="Copy this tab, one line for each person, to paste into chat">${COPY}</button>`}</div>`;
}
function shorten() {
  const g = box.querySelector<HTMLElement>(".g.mut"); if (!g) return;
  const fits = () => g.scrollWidth <= g.clientWidth, bar = g.parentElement!;
  bar.classList.remove("tight");
  for (const w of words) { g.textContent = w; if (fits()) return; }
  bar.classList.add("tight");
}

function picker(s: Screen) {
  const rows = s.past.map(p => `<button class="p${p.start === picked ? " on" : ""}" data-pick="${p.start}">${badge(p.outcome)}<span class="nm">${esc(p.title)}</span><span class="mut c">${clock(p.start)}</span><span class="mut c" style="width:46px">${time(p.secs)}</span><span class="c" style="width:62px;font-weight:600">${num(p.dps)}</span></button>`).join("");
  return `<div class="cols mut" style="padding:8px 14px 3px"><span style="flex:1">Past fights</span><span class="c" style="width:46px">Length</span><span class="c" style="width:72px">Your DPS</span></div><div class="rows">${rows || `<div class="msg mut">No boss fights yet.</div>`}</div><div class="ft"><button class="tb" data-zone title="Everything since you came into this zone, added up">Whole zone</button></div>`;
}

async function draw() {
  if (drawing) { again = true; return; }
  drawing = true;
  try {
    let s = await invoke<Screen>("screen", { start: picked });
    // A new fight has begun since this past one was picked: show it.
    if (picked !== null && s.live !== null && s.live !== liveThen) { picked = null; open = false; s = await invoke<Screen>("screen", { start: null }); }
    if (picked === null) liveThen = s.live;
    shown = s.fight?.start ?? 0;
    const f = s.fight, past = picked !== null; now = f;
    const x = `${newer && fresh(newer) ? `<button class="x gear away uparrow" data-up="open" title="Version ${esc(newer.newer!.version)} is here">${ARROW}</button>` : ""}<button class="x gear${waiting ? "" : " away"}" data-triggers title="${waiting ? `${waiting} from others wait for you` : "Triggers and timers"}"${waiting ? ` style="color:var(--warn)"` : ""}>${BELL(waiting > 0)}</button><button class="x gear away" data-all title="All past fights">${PAST}</button><button class="x gear away" data-settings title="Settings">${GEAR}</button><button class="x gear lock" data-lock title="${locked ? "Locked. Press to move the meter again" : "Lock the meter in its place"}">${lock(locked)}</button><button class="x quit" data-quit title="Close the meter">✕</button>`;
    let html: string;
    if (f) {
      const mark = f.live ? `<span class="dot"></span>` : badge(f.outcome);
      html = `<div class="hd${past ? " past" : ""}">${mark}<button class="pick" data-open><span>${esc(f.title)}</span><span class="mut">▾</span></button>${grab()}<span class="t">${time(f.secs)}</span>${x}</div>`;
      if (past) html += `<div class="note">Past fight, ${clock(f.start)}<button class="tb on" style="margin-left:auto" data-live>Back to live</button></div>`;
      html += open ? picker(s) : await body(f);
    } else {
      const msg = !s.folder ? `${s.places > 1 ? "EverQuest II is here more than once." : "I can't find EverQuest II."}<br><button class="tb on" style="margin-top:10px" data-folder>${s.places > 1 ? "Choose one" : "Help me find it"}</button>`
        : !s.character ? `No combat log yet. In the game, type <b>/log</b> to turn it on.` : `Following <b>${esc(s.character)}</b>. Waiting for a fight.`;
      html = `<div class="hd"><span>Combat Companion</span>${grab()}${x}</div><div class="msg">${msg}</div>`;
    }
    fought ||= s.live !== null; if (s.folder && newer && !fought && !past && !open) html += line(newer);
    const y = box.querySelector(".rows")?.scrollTop ?? 0;
    box.innerHTML = html;
    const r = box.querySelector(".rows"); if (r) r.scrollTop = y;
    await apply();
  } finally {
    drawing = false;
    if (again) { again = false; void draw(); }
  }
}

// Pressing, not clicking: a redraw between press and release would swallow a click.
box.addEventListener("mousedown", e => {
  const b = (e.target as HTMLElement).closest<HTMLElement>("button, [data-player]"); if (!b || e.button) return;
  const d = b.dataset, deaths = !!(e.target as HTMLElement).closest("[data-deaths]");
  if (d.up) { void (d.up === "open" ? invoke("open_update") : act(d.up)); return; }
  if (d.tab) { tab = d.tab as Tab; localStorage.setItem("tab", tab); reread(); }
  else if (d.sort) localStorage.setItem("sort", sort = d.sort as Sort);
  else if (d.player) { void invoke("open_details", { player: d.player, start: shown, deaths }); return; }
  else if (d.pick) { picked = Number(d.pick); open = false; }
  else if (d.open !== undefined) open = !open;
  else if (d.all !== undefined || d.zone !== undefined) { open = false; void invoke("open_history", { start: shown, zone: d.zone !== undefined }); }
  else if (d.live !== undefined) { picked = null; open = false; }
  else if (d.folder !== undefined) { void invoke("open_find"); return; }
  else if (d.copy !== undefined) { if (now) void invoke("copy", { text: lines(now, tab, sort) }).then(() => { copied = Date.now() + 1500; void draw(); setTimeout(() => void draw(), 1550); }); return; }
  else if (d.triggers !== undefined) { void invoke("open_triggers", { at: waiting ? "inbox" : null }); return; }
  else if (d.lock !== undefined) { localStorage.setItem("locked", locked ? "0" : "1"); reread(); }
  else if (d.settings !== undefined) { void invoke("open_settings"); return; }
  else if (d.quit !== undefined) { void invoke("quit"); return; }
  void draw();
});
document.addEventListener("contextmenu", e => e.preventDefault());
void listen("changed", () => void draw());
/** So many triggers from others wait. Never told in the middle of a fight. */
void listen<number>("waiting", e => { waiting = e.payload; void draw(); }); void invoke<number>("waiting").then(n => { waiting = n; void draw(); });
void listen("look", () => { reread(); void draw(); });
/** A newer version of the app itself. */
const look2 = () => update().then(u => { newer = u; return draw(); }); void listen("update", () => void look2());
// The program that started this one waits for this: the meter is there, so the new version works.
void look2().then(() => invoke("drawn"));
