import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { emit, listen } from "@tauri-apps/api/event";
import { chosen, followWindows, THEMES, wear, windowsIsLight, type Theme } from "./theme";
import type { View } from "./library";
import { act, fresh, isOlder, update } from "./newer";
import { BIGGEST, classIcon, clock, esc, GEAR, look, setLook, SMALLEST } from "./common";

type Game = { folder: string | null; character: string | null; class: string; last_line: number | null; log: string | null; log_size: number; split: boolean; split_mb: number; split_error: string | null };
const SECTIONS = ["Game", "Look", "Meter", "Triggers", "Library", "Saved fights", "About"] as const;
const box = document.getElementById("c")!;
type Setup = { loud: number; size: number; arranging: boolean; late: { seconds: number; usual: number; tenth: number } | null };
const tenths = (ms: number) => `${(Math.max(0, ms) / 1000).toFixed(1)} s`;
let at: typeof SECTIONS[number] = "Game", wrongFolder = false, sure = 0, version = "", report = "";

const row = (title: string, small: string, control: string) => `<div class="o"><span>${title}${small ? `<small title="${small.replace(/<[^>]*>/g, "")}">${small}</small>` : ""}</span>${control}</div>`;
const button = (what: string, text: string, cls = "") => `<button class="bt ${cls}" data-do="${what}">${text}</button>`;
const slider = (what: string, v: number, from: number, to: number, unit = "%") => `<div class="sl" data-slide="${what}" data-from="${from}" data-to="${to}" data-unit="${unit}"><i style="width:${(v - from) / (to - from) * 100}%"></i><b style="left:${(v - from) / (to - from) * 100}%"></b></div><span class="vl${unit === "%" ? "" : " long"}">${v}${unit}</span>`;
const toggle = (what: "percent" | "skulls" | "countdown") => `<button class="sw${look()[what] ? "" : " off"}" data-switch="${what}" role="switch" aria-checked="${!!look()[what]}"></button>`;
/** Each one is drawn in its own colours: a small meter, with yourself in the middle. */
const themes = () => `<div class="o wear"><span>Theme</span><div>${(Object.keys(THEMES) as Theme[]).map(t => `<button data-wear="${t}" class="${chosen().includes(t) ? "on" : ""}" title="${t === "midnight" ? "The usual look" : "Calmer: fewer boxes and lines"}"><span class="mini" data-theme="${t}">${["mage", "own", "fighter"].map((c, i) => `<i style="width:${[100, 74, 48][i]}%;background:var(--${c})"></i>`).join("")}<u></u></span>${THEMES[t]}</button>`).join("")}</div></div>`;
/** On: every click above changes the theme for a light Windows, or the one for a dark one. */
const like = () => { const on = look().windows, [l, d] = chosen(), now = windowsIsLight(); return row("Like Windows", on ? `Light: ${THEMES[l!]}${now ? " (now)" : ""}. Dark: ${THEMES[d!]}${now ? "" : " (now)"}` : "One theme for light, one for dark", `<button class="sw${on ? "" : " off"}" data-like role="switch" aria-checked="${on}"></button>`); };
const size = () => Number(localStorage.getItem("scale")) || 1;

/** As the Explorer counts, and the splitting. */
const mb = (n: number) => n < 1 << 20 ? "under 1 MB" : `${Math.round(n / (1 << 20))} MB`;
/** A quiet minute is normal in the game, so silence is reported, not called an error. */
const QUIET = 60;
function state(g: Game) {
  const dot = (c: string) => `<i class="led" style="background:${c}"></i>`;
  if (!g.character) return `${dot("var(--warn)")}No combat log yet. In the game, type /log`;
  if (g.last_line !== null && Date.now() / 1000 - g.last_line <= QUIET) return `${dot("var(--led)")}The log is being written`;
  return `${dot("var(--dim)")}${g.last_line === null ? "Nothing in the log yet" : `Last line at ${clock(g.last_line)}`}. If logging is off, type /log`;
}
async function section() {
  if (at === "Game") {
    const g = await invoke<Game>("game");
    return row("EverQuest II folder", wrongFolder ? `<span class="warn">EverQuest II is not in that folder. Nothing was changed.</span>` : g.folder ? esc(g.folder) : `<span class="warn">Not found</span>`, button("folder", g.folder ? "Change" : "Choose"))
      + (g.folder ? row(g.character ? `Following ${esc(g.character)}` : "No character yet", state(g), g.character ? await classIcon(g.class) : "") : "")
      + (g.log ? row("Log file", `<bdi>${esc(g.log)}</bdi>`, `<span class="vl long">${mb(g.log_size)}</span>${button("log", "Show")}`).replace("<small", `<small class="end"`) : "")
      + (g.folder ? row("Split the log", g.split_error ? `<span class="warn">Not possible. ${esc(g.split_error)}</span>` : g.split ? "When the game is closed. Nothing is deleted" : "The game never starts a new one, so it only grows", `<button class="sw${g.split ? "" : " off"}" data-split="${!g.split}" role="switch" aria-checked="${g.split}"></button>`)
        + (g.split ? row("Once it is over", "Usual: 64 MB", slider("split", g.split_mb, 16, 1024, " MB")) : "") : "");
  }
  if (at === "Look") {
    const always = await invoke<boolean>("on_top");
    return themes() + like() + row("See-through", "Text always stays sharp", slider("clear", look().clear, 0, 90))
    + row("Size", "Or drag the corner", slider("size", Math.round(size() * 100), SMALLEST * 100, BIGGEST * 100))
    + row("Keep on top", "Of the game, or of everything", `<span class="either">${[["game", "With the game"], ["always", "Always"]].map(([k, t]) => `<button class="tb${(k === "always") === always ? " on" : ""}" data-top="${k}">${t}</button>`).join("")}</span>`)
    + row("Position", "If the meter got lost off the screen", button("middle", "Move to the middle"));
  }
  if (at === "Meter") return row("% column", "Everyone's share of the group", toggle("percent")) + row("Skulls", "Beside the name of who died", toggle("skulls")) + row("Cure Curse countdown", "On the tabs Cures and All", toggle("countdown"));
  if (at === "Triggers") {
    const w = await invoke<Setup>("setup");
    return row("What to tell you", "Boss warnings, buffs of the others, your own", button("triggers", "Open")) + row("Place", "Of the big text and the timer bars", button("arrange", w.arranging ? "Done" : "Move it")) + row("Size", "Of the text and the bars", slider("words", Math.round(w.size * 100), 50, 200)) + row("Voice", w.loud ? "How loud" : "Off", slider("loud", w.loud, 0, 100))
      + row("Try it", w.late ? `Delay of the game's log: ${tenths(w.late.usual)}, sometimes ${tenths(w.late.tenth)}` : "Shows and says a sample", button("try", "Test"));
  }
  if (at === "Library") {
    const v = await invoke<View>("library", { list: false }), sw = (what: string, on: boolean) => `<button class="sw${on ? "" : " off"}" data-lib="${esc(what)}" role="switch" aria-checked="${on}"></button>`;
    const libs = v.libs.map((l, i) => { const small = `${l.ours ? "Ours, we look at everything in it" : `<span class="warn wraps">Not checked by us.</span> ${esc(l.at)}`}. ${l.wrong ? `<span class="warn">${esc(l.wrong)}</span>` : `${l.count} trigger${l.count === 1 ? "" : "s"}`}`; return row(esc(l.name), small, `${i ? `<button class="tb" data-lib="up|${esc(l.at)}" title="If two have the same trigger, the upper one counts">▲</button>` : ""}${l.ours ? "" : `<button class="tb" data-lib="drop|${esc(l.at)}">Remove</button>`}${sw(`${l.on ? "off" : "on"}|${l.at}`, l.on)}`); }).join("");
    return row("Use the library", v.on ? "Triggers from other players, on the Triggers page" : "Off: nothing is downloaded for it", sw("use", v.on)) + (!v.on ? "" : libs + row("If its author changes one of yours", v.auto ? "It is changed, unless you wrote your own words" : "It asks first, on the Triggers page", `<span class="either">${[["ask", "Ask"], ["auto", "Just do it"]].map(([k, t]) => `<button class="tb${(k === "auto") === v.auto ? " on" : ""}" data-lib="${k}">${t}</button>`).join("")}</span>`)
      + `<div class="addlib">${tried?.count !== undefined && !tried.wrong ? `<div><span class="grow"><b>${esc(tried.name)}</b>, ${tried.count} trigger${tried.count === 1 ? "" : "s"}${tried.by ? `, by ${esc(tried.by)}` : ""}</span><button class="tb" data-lib="no">Cancel</button><button class="tb on" data-lib="add|${esc(tried.at)}">Add it</button></div><div class="hint"><span class="warn">We do not check this one.</span> Triggers are only words and numbers and cannot start programs. But the words can be wrong or rude.</div>`
        : `<div><input class="fld" data-field="address" maxlength="200" spellcheck="false" value="${esc(typed)}" placeholder="github.com/name/project"><button class="tb on" data-lib="try">Add a library</button></div><div class="hint">${tried?.wrong ? `<span class="warn">${esc(tried.wrong)}</span>` : "Your guild or a friend tells you the address."}</div>`}</div>`);
  }
  if (at === "Saved fights") {
    const h = await invoke<{ folder: string; error: string | null }>("history", { show: "bosses", limit: 1 });
    return row("Folder", h.error ? `<span class="warn">Fights cannot be saved here. ${esc(h.error)}</span>` : esc(h.folder), button("fights", "Open"))
      + row("Past fights", "Kept until you delete them", button("history", "Show"));
  }
  const u = await update(), busy = u.stage.kind !== "idle" && u.stage.kind !== "failed", at2 = new Date(u.looked * 1000), when = at2.toDateString() === new Date().toDateString() ? `today at ${clock(u.looked)}` : at2.toLocaleDateString([], { day: "numeric", month: "long" });
  const known = u.stage.kind === "looking" ? "Looking..." : u.wrong ? `<span class="warn">GitHub does not answer</span>` : u.newer ? `<span class="warn">Version ${esc(u.newer.version)} is here</span>${u.skipped ? ". You skipped it" : ""}` : u.looked ? `Looked ${when}. This is the newest` : "";
  return row(`Version ${esc(version)}`, known, busy ? button("newer", "Show") : fresh(u) ? button("newer", "See what is new") : button("up:look", "Look now"))
    + row("Look for new versions", "Once at each start, on GitHub", `<button class="sw${u.look ? "" : " off"}" data-do="up:${u.look ? "no" : "yes"}" role="switch" aria-checked="${!!u.look}"></button>`)
    + (u.back ? row(isOlder(u.back, u.version) ? `Go back to ${esc(u.back)}` : `Go to ${esc(u.back)} again`, "It lies beside this one, as eq2cc_old.exe", busy ? "" : button("back", isOlder(u.back, u.version) ? "Go back" : "Go")) : "")
    + row("Report a problem", report || "Saves a file to send. No names and no chat in it", button("report", "Save the file"))
    + row("Settings", "Your triggers and fights stay", Date.now() < sure ? button("reset", "Sure? Click again", "red") : button("reset", "Reset all settings"))
    + `<div class="legal">A fan-made program, not affiliated with or endorsed by Daybreak Game Company. EverQuest II is their trademark. It changes nothing in the game and sends nothing anywhere. It only goes online to look for new versions and for the library of triggers, if you switch those on.</div>`;
}
/** Another library, before it is added. */
type Tried = { at: string; name: string; by: string; count: number; zones: number; wrong: string }; let tried: Tried | null = null, typed = "", writing = false;
async function library(what: string) {
  const [k, a] = [what.split("|")[0], what.slice(what.indexOf("|") + 1)], v = await invoke<View>("library", { list: false });
  if (k === "use") await invoke("library_set", { on: !v.on, auto: null, nick: null }); else if (k === "ask" || k === "auto") await invoke("library_set", { on: null, auto: k === "auto", nick: null });
  else if (k === "try") tried = typed.trim() ? await invoke<Tried>("library_try", { address: typed }) : null; else if (k === "no") tried = null; else { await invoke("library_change", { at: a, what: k }); if (k === "add") { tried = null; typed = ""; } }
  await draw();
}
box.addEventListener("focusin", e => { if ((e.target as HTMLElement).dataset.field) writing = true; });
box.addEventListener("focusout", e => { const i = e.target as HTMLInputElement; if (!i.dataset.field) return; writing = false; typed = i.value; void invoke("typing", { on: false }); });
box.addEventListener("keydown", e => { const i = e.target as HTMLInputElement; if (!i.dataset.field) return; if (e.key === "Enter") { i.blur(); void library("try"); } if (e.key === "Escape") i.blur(); });
let turn = 0;
async function draw() {
  if (writing) return;
  const mine = ++turn, html = await section();
  if (mine !== turn || sliding) return;
  const nav = SECTIONS.map(s => `<button class="${s === at ? "on" : ""}" data-go="${s}">${s}</button>`).join("");
  box.innerHTML = `<div class="hd"><span class="gear">${GEAR}</span><span>Settings</span><div class="grab" data-tauri-drag-region></div><button class="x" data-do="close" title="Close">✕</button></div><div class="main"><div class="nav">${nav}</div><div class="page">${html}</div></div>`;
}

let sliding: HTMLElement | null = null;
/** These are the app's and not the page's, so they are only sent when the slider is let go. */
const set: { words?: number; loud?: number; split?: number } = {};
function slide(x: number) {
  const e = sliding!, r = e.getBoundingClientRect(), from = Number(e.dataset.from), to = Number(e.dataset.to), step = e.dataset.slide === "size" ? 5 : e.dataset.slide === "split" ? 16 : 1;
  const v = Math.round((from + Math.min(1, Math.max(0, (x - r.left) / r.width)) * (to - from)) / step) * step, part = `${(v - from) / (to - from) * 100}%`;
  e.querySelector("i")!.style.width = part; e.querySelector("b")!.style.left = part; e.nextElementSibling!.textContent = `${v}${e.dataset.unit}`;
  if (e.dataset.slide === "words" || e.dataset.slide === "loud" || e.dataset.slide === "split") { set[e.dataset.slide] = v; return; }
  if (e.dataset.slide === "clear") setLook({ clear: v });
  else localStorage.setItem("scale", String(v / 100));
  void emit("look");
}
box.addEventListener("pointerdown", e => {
  const s = (e.target as HTMLElement).closest<HTMLElement>("[data-slide]"); if (!s || e.button) return;
  sliding = s; box.setPointerCapture(e.pointerId); slide(e.clientX);
});
box.addEventListener("pointermove", e => { if (sliding) slide(e.clientX); });
for (const t of ["pointerup", "pointercancel", "lostpointercapture"]) box.addEventListener(t, () => { if (sliding) { sliding = null; const { words, loud, split } = set; delete set.words; delete set.loud; delete set.split; void (split !== undefined ? invoke("set_split", { on: null, mb: split }) : words === undefined && loud === undefined ? Promise.resolve() : invoke("set_warning", { size: words === undefined ? null : words / 100, loud: loud ?? null })).then(draw); } });

box.addEventListener("mousedown", e => {
  const i = (e.target as HTMLElement).closest<HTMLInputElement>("input[data-field]"); if (i) { void invoke("typing", { on: true }).then(() => i.focus()); return; }
  const b = (e.target as HTMLElement).closest<HTMLElement>("button"); if (!b || e.button) return; if (writing) { e.preventDefault(); (document.activeElement as HTMLElement | null)?.blur(); }
  const d = b.dataset; if (d.lib) { void library(d.lib); return; }
  if (d.go) { at = d.go as typeof at; tried = null; wrongFolder = false; sure = 0; report = ""; }
  else if (d.switch) { const k = d.switch as "percent" | "skulls" | "countdown"; setLook({ [k]: !look()[k] }); void emit("look"); }
  else if (d.top) { void invoke("set_on_top", { always: d.top === "always" }).then(draw); return; }
  else if (d.wear) { setLook(wear(d.wear as Theme)); void emit("look"); }
  else if (d.like !== undefined) { setLook(followWindows(!look().windows)); void emit("look"); }
  else if (d.split) { void invoke("set_split", { on: d.split === "true", mb: null }).then(draw); return; }
  else if (d.do === "log") { void invoke("show_log"); return; }
  else if (d.do === "close") { void invoke("close_settings"); at = "Game"; wrongFolder = false; sure = 0; }
  else if (d.do === "folder") { wrongFolder = false; void invoke("change_folder"); }
  else if (d.do === "fights") void invoke("show_folder");
  else if (d.do === "history") void invoke("open_history", { start: null, zone: false });
  else if (d.do === "arrange") { void invoke<Setup>("setup").then(s => invoke("arrange", { on: !s.arranging })); return; }
  else if (d.do === "triggers") void invoke("open_triggers", { at: "" });
  else if (d.do === "try") void invoke("try_out", { list: [] });
  else if (d.do === "report") { void invoke("save_report").then(() => "Saved. The Explorer shows it", e => `Could not be saved. ${esc(String(e))}`).then(t => { report = t; void draw(); }); return; }
  else if (d.do?.startsWith("up:")) { void act(d.do.slice(3)); return; }
  else if (d.do === "newer") { void invoke("open_update"); return; }
  else if (d.do === "back") { void act("back"); void invoke("open_update"); return; }
  else if (d.do === "middle") void invoke("middle");
  else if (d.do === "reset") {
    if (Date.now() < sure) { sure = 0; localStorage.clear(); void invoke("reset_settings").then(() => emit("look")); }
    else { sure = Date.now() + 4000; setTimeout(() => void draw(), 4050); }
  }
  void draw();
});
document.addEventListener("contextmenu", e => e.preventDefault());
void listen("look", () => void draw());
void listen("update", () => { if (at === "About") void draw(); });
void listen("library", () => { if (at === "Library") void draw(); });
void listen("changed", () => { if (at === "Game") void draw(); });
void listen<boolean>("folder_chosen", e => { wrongFolder = !e.payload; void draw(); });
setInterval(() => { if (at === "Game") void draw(); }, 5000);
void getVersion().then(v => { version = v; void draw(); });
void draw();
