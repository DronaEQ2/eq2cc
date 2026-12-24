/** Which colours the windows wear. The colours are in themes.css. */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { look } from "./common";

export const THEMES = { midnight: "Midnight", graphite: "Graphite", daylight: "Daylight", bronze: "Bronze", dusk: "Dusk" } as const;
export type Theme = keyof typeof THEMES;
export const theme = (): Theme => look().theme in THEMES ? look().theme as Theme : "midnight";
function dress() { const e = document.documentElement, t = theme(); e.dataset.theme = t; e.classList.toggle("calm", t !== "midnight"); }
dress(); void listen("look", dress);

/** A window that is half behind another program comes forward when it is clicked, as any window does. */
addEventListener("pointerdown", () => void invoke("touched"), true);

// Every window loads this file, so here is also where an error in a page is written down for "Report a problem".
const page = location.pathname.replace(/^\/|\.html$/g, "") || "meter";
addEventListener("error", e => void invoke("page_error", { page, text: `${e.message} at ${e.lineno}:${e.colno}` }));
addEventListener("unhandledrejection", e => void invoke("page_error", { page, text: String(e.reason) }));
