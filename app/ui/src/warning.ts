/** The big text in the middle of the screen: picture, order, countdown, and the name of what comes. */
import "./theme";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { cry, type Pic } from "./pictures";

/** Times in milliseconds on this PC's clock. No `from`: nobody knows when it comes, so there is no number. */
type Text = { id: number; words: string; name: string; pic: Pic | null; colour: number | null; from: number | null; to: number | null; until: number };
const frame = document.getElementById("w")!, box = document.getElementById("c")!;
let texts: Text[] = [], arranging = false, turn = 0;

/** Down to the first moment it can come. From then on: now. */
const number = (t: Text) => { if (t.from === null) return ""; const n = Math.ceil((t.from - Date.now()) / 1000); return n > 0 ? String(n) : "NOW"; };
const block = (t: Text) => cry(t.id, t.words, t.name, t.pic, number(t), t.colour);

async function draw() {
  const mine = ++turn;
  const sample: Text = { id: 0, words: "Get back", name: "Drag the big text to where you want it", pic: { name: "", from: "a", kind: "poison", pet: false, ward: false, auto: false, icon: null, boss: true }, colour: null, from: Date.now() + 4000, to: null, until: 0 };
  const html = (await Promise.all((arranging ? [sample] : texts).map(block))).join(""); if (mine !== turn) return;
  frame.classList.toggle("arranging", arranging);
  box.innerHTML = arranging ? `<div class="hold" data-tauri-drag-region></div>${html}<button class="tb on" data-done>Done</button>` : html;
  fit();
}
/** Long orders are drawn smaller, so that they stay on one line and in the window. */
function fit() {
  frame.style.setProperty("zoom", String(innerWidth / 1000));
  for (const e of box.querySelectorAll<HTMLElement>(".order")) { e.style.removeProperty("font-size"); const room = 960, w = e.scrollWidth; if (w > room) e.style.fontSize = `${Math.max(.45, room / w)}em`; }
}
setInterval(() => { if (!arranging) for (const t of texts) { const e = box.querySelector(`[data-id="${t.id}"] b`), n = number(t); if (e && e.textContent !== n) e.textContent = n; } }, 50);

addEventListener("resize", fit);
box.addEventListener("mousedown", e => { if (!e.button && (e.target as HTMLElement).closest("[data-done]")) void invoke("arrange", { on: false }); });
document.addEventListener("contextmenu", e => e.preventDefault());
void listen<Text[]>("texts", e => { texts = e.payload; void draw(); });
void listen<boolean>("arrange", e => { arranging = e.payload; void draw(); });
void Promise.all([invoke<Text[]>("texts"), invoke<{ arranging: boolean }>("setup")]).then(([t, s]) => { texts = t; arranging = s.arranging; void draw(); });
