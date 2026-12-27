/** What the app knows about a newer version of itself (`update.rs`). For the meter, the settings and the window about it. */
import { invoke } from "@tauri-apps/api/core";
import { esc } from "./common";

export type Newer = { version: string; news: string[]; size: number };
export type Stage = { kind: "idle" | "looking" | "checking" | "waiting" | "starting" } | { kind: "getting"; done: number; all: number } | { kind: "failed"; why: "offline" | "changed" | "files" | "undone"; more: string };
export type Update = { version: string; look: boolean | null; looked: number; newer: Newer | null; skipped: boolean; stage: Stage; wrong: boolean; just: string | null; closed: boolean; back: string | null; news: string[] };

export const update = () => invoke<Update>("update");
export const act = (what: string) => invoke("update_do", { what });
/** Is there one to tell about? */
export const fresh = (u: Update) => u.newer !== null && !u.skipped;
/** a.b.c, as numbers. */
export const isOlder = (a: string, b: string) => { const x = a.split(".").map(Number), y = b.split(".").map(Number); for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i]! < y[i]!; return false; };

/** An arrow into a tray. */
export const ARROW = `<svg viewBox="0 0 24 24" width="100%" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3.5v11M7 10l5 5 5-5M4.5 15v5h15v-5"/></svg>`;

/** The line under the meter until the first fight begins. Then only the arrow stays. */
export function line(u: Update) {
  if (u.just !== null) return `<div class="upline done"><span>✓ This is ${esc(u.version)} now</span><button class="tb" data-up="open">What is new</button><button class="x" data-up="close" title="Close">✕</button></div>`;
  if (fresh(u)) return u.closed ? "" : `<div class="upline"><span>Version ${esc(u.newer!.version)} is here</span><button class="tb on" data-up="open">See what is new</button><button class="x" data-up="close" title="Close. The arrow above stays">✕</button></div>`;
  if (u.look === null) return `<div class="upask"><b>Look for new versions?</b><p>Once at each start, on GitHub. It sends nothing of yours. You always decide when to update.</p><button class="tb on" data-up="yes">Yes, look</button><button class="tb" data-up="no">No</button></div>`;
  return "";
}
