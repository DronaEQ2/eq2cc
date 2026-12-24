/** The timer bars: a window of its own over the game, that clicks go through. */
import "./theme";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { barEnd, barFull, barHtml, barLeft, type Bar } from "./pictures";

const frame = document.getElementById("w")!, box = document.getElementById("c")!;
let bars: Bar[] = [], arranging = false, turn = 0;
const sample = (): Bar[] => [["Drag the bars", 9, 0], ["to where you", 32, 2], ["want them", 570, 4]].map(([name, s, colour], i) => ({ id: i, name: String(name), pic: null, colour: Number(colour), start: Date.now() - 12000, from: Date.now() + Number(s) * 1000, to: Date.now() + Number(s) * 1000, until: 0, early: null }));

async function draw() {
  const mine = ++turn, now = Date.now(), html = (await Promise.all((arranging ? sample() : bars).map(b => barHtml(b, now)))).join(""); if (mine !== turn) return;
  frame.classList.toggle("arranging", arranging); box.innerHTML = arranging ? `<div class="hold" data-tauri-drag-region></div>${html}<button class="tb on" data-done>Done</button>` : html; fit();
}
const fit = () => frame.style.setProperty("zoom", String(innerWidth / 340));
setInterval(() => { if (arranging) return; const now = Date.now(); for (const b of bars) { const e = box.querySelector<HTMLElement>(`[data-id="${b.id}"]`); if (!e) continue; e.querySelector("i")!.style.width = `${barFull(b, now)}%`; const t = e.querySelector("em")!, n = barLeft(b, now); if (t.textContent !== n) t.textContent = n; e.classList.toggle("end", barEnd(b, now)); } }, 50);

addEventListener("resize", fit);
box.addEventListener("mousedown", e => { if (!e.button && (e.target as HTMLElement).closest("[data-done]")) void invoke("arrange", { on: false }); });
document.addEventListener("contextmenu", e => e.preventDefault());
void listen<Bar[]>("bars", e => { bars = e.payload; void draw(); });
void listen<boolean>("arrange", e => { arranging = e.payload; void draw(); });
void Promise.all([invoke<Bar[]>("bars"), invoke<{ arranging: boolean }>("setup")]).then(([b, s]) => { bars = b; arranging = s.arranging; void draw(); });
