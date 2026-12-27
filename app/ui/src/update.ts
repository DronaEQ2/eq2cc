/** The window about a newer version: what is new, getting it, and what went wrong. */
import "./theme";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { esc } from "./common";
import { act, fresh, isOlder, update, type Update } from "./newer";

const box = document.getElementById("c")!, frame = document.getElementById("w")!;
const button = (what: string, text: string, main = false) => `<button class="tb${main ? " on" : ""}" data-do="${what}">${text}</button>`;
const link = (what: string, text: string) => `<span class="grow"></span><button class="uplink" data-do="${what}">${text}</button>`;
/** The words come from GitHub. Of their marks only bold and code count, and nothing in them is taken for a page. */
const news = (list: string[]) => list.length ? `<ul>${list.map(p => `<li>${esc(p).replace(/\*\*(.+?)\*\*/g, "<b>$1</b>").replace(/`(.+?)`/g, "$1").replace(/\[(.+?)\]\([^)]*\)/g, "$1")}</li>`).join("")}</ul>` : "";
const page = (title: string, text: string, buttons: string, more = "") => `<h2>${title}</h2>${text ? `<p>${text}</p>` : ""}${more}${buttons ? `<div class="upbts">${buttons}</div>` : ""}`;
const steps = (at: number) => `<div class="upsteps">${["Download it from GitHub", "Check that nothing is broken or changed", "Start the new one"].map((t, i) => `<div class="${i < at ? "past1" : i === at ? "now1" : ""}">${i < at ? "✓" : i === at ? "●" : "○"} ${t}</div>`).join("")}</div>`;
const mb = (n: number) => (n / 1e6).toFixed(n < 1e7 ? 1 : 0);

function show(u: Update) {
  const s = u.stage, v = esc(u.newer?.version ?? ""), still = `You still have ${u.version}`;
  if (s.kind === "getting") return page(`Getting ${v}`, "", button("cancel", "Cancel"), `<div class="upbar"><i style="width:${s.all ? Math.min(100, s.done / s.all * 100).toFixed(1) : 0}%"></i></div><p>${mb(s.done)} of ${mb(s.all)} MB</p>${steps(0)}`);
  if (s.kind === "checking") return page("Checking it", "", "", steps(1));
  if (s.kind === "starting") return page("Starting the other version", "The meter is away for a few seconds.", "");
  if (s.kind === "waiting") return page("You are in a fight", "Everything is ready. It starts when the fight is over.", button("close", "Fine", true) + button("cancel", "Not today"));
  if (s.kind === "failed") {
    if (s.why === "undone") return page(`Back to ${u.version}`, `${esc(s.more)} did not start on this PC, so the old one is back. Nothing of yours is lost.`, button("done", "Fine", true) + button("report", "Save a report"));
    if (s.why === "changed") return page("Not installed", `What came is not the file that was published, so it was not used. ${still}.`, button("start", "Try again", true) + button("done", "Later") + link("page", "Open the page"));
    if (s.why === "files") return page("Not installed", `Windows did not let eq2cc change its own file. ${still}, and it works as before.`, button("start", "Try again", true) + button("done", "Later") + link("page", "Open the page"), `<p class="upwhy">${esc(s.more)}</p>`);
    return page("That did not work", `GitHub does not answer. ${still}, and it works as before.`, button("start", "Try again", true) + button("done", "Later") + link("page", "Open the page"));
  }
  if (fresh(u)) return page(`Version ${v} is here`, `You have ${u.version}.${u.newer!.news.length ? " This is what is new:" : ""}`, button("start", "Update now", true) + button("close", "Later") + link("skip", "Skip this one"), news(u.newer!.news)) + `<p class="upsmall">About ${Math.round(u.newer!.size / 1e6)} MB. The meter is away for a few seconds. Your triggers, fights and settings stay.</p>`;
  if (u.just !== null) return page(`This is ${u.version} now`, isOlder(u.just, u.version) ? "This is what is new:" : `You went back from ${esc(u.just)}.`, button("close", "Fine", true), isOlder(u.just, u.version) ? news(u.news) : "");
  return page("This is the newest", `You have ${u.version}.`, button("close", "Fine", true));
}

let first = true, last = "";
async function draw() {
  const html = `<div class="hd"><span>EQ2 Combat Companion</span><div class="grab" data-tauri-drag-region></div><button class="x" data-do="close" title="Close">✕</button></div><div class="upage">${show(await update())}</div>`;
  // The bar moves several times a second: a button must not be exchanged under the mouse for nothing.
  if (html !== last) { const y = box.querySelector("ul")?.scrollTop ?? 0; box.innerHTML = last = html; const l = box.querySelector("ul"); if (l) l.scrollTop = y; }
  await invoke("fit_update", { width: 560, height: Math.ceil(frame.getBoundingClientRect().height), first }); first = false;
}
box.addEventListener("mousedown", e => {
  const b = (e.target as HTMLElement).closest<HTMLElement>("[data-do]"); if (!b || e.button) return; const d = b.dataset.do!;
  if (d === "report") { void invoke("save_report"); return; }
  if (d === "done" || d === "skip" || d === "cancel") { void act(d === "done" ? "seen" : d); void invoke("close_update"); return; }
  if (d === "close") { void invoke("close_update"); if (box.querySelector("[data-do=report]")) void act("seen"); return; }
  void act(d);
});
document.addEventListener("contextmenu", e => e.preventDefault());
void listen("update", () => void draw()); void listen("look", () => void draw());
void draw();
