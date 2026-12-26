/** Which colours the windows wear. The colours are in themes.css. */
import { invoke } from "@tauri-apps/api/core";
import { emit, listen } from "@tauri-apps/api/event";
import { look } from "./common";

export const THEMES = { midnight: "Midnight", graphite: "Graphite", daylight: "Daylight", bronze: "Bronze", dusk: "Dusk", slate: "Slate", granite: "Granite", sepia: "Sepia" } as const;
export type Theme = keyof typeof THEMES;
const known = (t: string, or: Theme): Theme => t in THEMES ? t as Theme : or;
export const isLight = (t: Theme) => t === "daylight" || t === "sepia";
/** How Windows shows its programs now. */
const bright = matchMedia("(prefers-color-scheme: light)");
export const windowsIsLight = () => bright.matches;
export const theme = (): Theme => { const l = look(); return !l.windows ? known(l.theme, "midnight") : bright.matches ? known(l.light, "daylight") : known(l.dark, "midnight"); };
/** The themes that are chosen: one, or one for a light Windows and one for a dark one. */
export const chosen = (): Theme[] => { const l = look(); return l.windows ? [known(l.light, "daylight"), known(l.dark, "midnight")] : [theme()]; };
/** Like Windows: a click changes the one of its kind. */
export const wear = (t: Theme) => look().windows ? (isLight(t) ? { light: t } : { dark: t }) : { theme: t };
/** Switching it on or off does not change what is worn now. */
export const followWindows = (on: boolean) => ({ windows: on, theme: theme(), ...(on ? isLight(theme()) ? { light: theme() } : { dark: theme() } : {}) });
function dress() { const e = document.documentElement, t = theme(); e.dataset.theme = t; e.classList.toggle("calm", t !== "midnight"); }
dress(); void listen("look", dress);

/** A window that is half behind another program comes forward when it is clicked, as any window does. */
addEventListener("pointerdown", () => void invoke("touched"), true);

// Every window loads this file, so here is also where an error in a page is written down for "Report a problem".
const page = location.pathname.replace(/^\/|\.html$/g, "") || "meter";
// Windows went from light to dark or back. One window tells all of them.
bright.addEventListener("change", () => { dress(); if (page === "meter" && look().windows) void emit("look"); });
addEventListener("error", e => void invoke("page_error", { page, text: `${e.message} at ${e.lineno}:${e.colno}` }));
addEventListener("unhandledrejection", e => void invoke("page_error", { page, text: String(e.reason) }));
