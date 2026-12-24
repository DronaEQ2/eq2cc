/** Asks where EverQuest II is: not found, or found more than once. */
import "./theme";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { day, esc } from "./common";

type Place = { path: string; kind: string; who: string | null; when: number | null; characters: number; running: boolean };
type Ask = { places: Place[]; wrong: string | null; folder: string | null };
const box = document.getElementById("c")!, frame = document.getElementById("w")!;
let picked: string | null = null, places: Place[] = [];

const today = new Date();
function last(t: number) {
  const d = new Date(t * 1000); if (d.toDateString() === today.toDateString()) return "today";
  return d.getFullYear() === today.getFullYear() ? day(t) : d.toLocaleDateString([], { day: "numeric", month: "long", year: "numeric" });
}
const info = (p: Place) => p.who === null ? "No logs in it yet." : `Last played ${last(p.when!)}, with ${esc(p.who)}. ${p.characters === 1 ? "1 character has a log" : `${p.characters} characters have logs`}.`;
const tag = (p: Place, i: number) => p.running ? "running now" : i === 0 && p.when !== null ? "played last" : "";
const line = (p: Place, i: number) => `<button class="place${p.path === picked ? " on" : ""}" data-pick="${i}"><span class="rd"></span><span class="grow"><b>${p.kind}</b>${tag(p, i) ? `<i>${tag(p, i)}</i>` : ""}<br><span class="dir">${esc(p.path)}</span><small>${info(p)}</small></span></button>`;
const wrong = (w: string | null) => w === null ? "" : `<div class="notit"><b>That is not it.</b> There is no EverQuest2.exe in <span class="dir">${esc(w)}</span>. In Steam: right-click the game, Manage, Browse local files. That folder is the right one.</div>`;
const none = (w: string | null) => `<h2>Where is EverQuest II?</h2><p>It is not where Steam or Daybreak's launcher normally put it. Do one of these two:</p>${wrong(w)}
  <div class="place"><span class="nr">1</span><span class="grow"><b>Start EverQuest II</b><small>The app sees where the running game is, and this window closes by itself.</small></span><span class="puls"></span><span class="watching">watching</span></div>
  <div class="place"><span class="nr">2</span><span class="grow"><b>Or show me the folder</b><small>The one with EverQuest2.exe in it. Its logs folder is fine too.</small></span><button class="tb on" data-choose>Choose the folder</button></div>`;
const many = (w: string | null) => `<h2>EverQuest II is here more than once</h2><p>Which one do you play? You can change it later in Settings.</p>${wrong(w)}${places.map(line).join("")}
  <div class="choice"><p>If you start the game from another one, I ask again.</p><button class="tb" data-choose>Another folder…</button><button class="tb on" data-use>Use this one</button></div>`;

async function draw() {
  const a = await invoke<Ask>("places_found"); places = a.places; const several = places.length > 1;
  // What was clicked stays. Otherwise the running game, the one in use, or the one played last.
  if (!places.some(p => p.path === picked)) picked = (places.find(p => p.running) ?? places.find(p => p.path === a.folder) ?? places[0])?.path ?? null;
  box.innerHTML = `<div class="hd"><span>EQ2 Combat Companion</span><div class="grab" data-tauri-drag-region></div><button class="x" data-close title="Close">✕</button></div><div class="where">${several ? many(a.wrong) : none(a.wrong)}</div>`;
  const width = several ? 860 : 760; frame.style.width = `${width}px`;
  await invoke("fit_find", { width, height: Math.ceil(frame.getBoundingClientRect().height) });
}
box.addEventListener("mousedown", e => {
  const b = (e.target as HTMLElement).closest<HTMLElement>("button"); if (!b || e.button) return; const d = b.dataset;
  if (d.close !== undefined) void invoke("close_find");
  else if (d.choose !== undefined) void invoke("choose_folder");
  else if (d.use !== undefined) void invoke("use_place", { path: picked });
  else if (d.pick) { picked = places[Number(d.pick)]!.path; box.querySelectorAll(".place").forEach((o, i) => o.classList.toggle("on", i === Number(d.pick))); }
});
document.addEventListener("contextmenu", e => e.preventDefault());
void listen("find", () => { picked = null; void draw(); }); void listen("look", () => void draw());
void draw();
