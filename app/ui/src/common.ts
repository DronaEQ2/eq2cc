import { invoke } from "@tauri-apps/api/core";

export type Player = { name: string; class: string; me: boolean; damage: number; dps: number; healing: number; hps: number; taken: number; healed: number; det: number; curse: number; deaths: number; joined: number | null; joined_dps: number; joined_hps: number; curse_ready: number | null; curse_secs: number; down: boolean };
export type Outcome = "Kill" | "Wipe" | "Ended";
export type Fight = { title: string; outcome: Outcome; start: number; secs: number; live: boolean; players: Player[]; died: { at: number; who: string }[] };

const ROLE: Record<string, string> = {};
for (const [colour, list] of [
  ["var(--fighter)", "guardian berserker monk bruiser shadowknight paladin"],
  ["var(--scout)", "assassin ranger brigand swashbuckler troubador dirge beastlord"],
  ["var(--priest)", "templar inquisitor warden fury mystic defiler channeler"],
  ["var(--mage)", "wizard warlock conjuror necromancer coercer illusionist"],
]) for (const c of list.split(" ")) ROLE[c] = colour;
export const CLASSES = Object.keys(ROLE).sort();
export const colour = (cls: string) => ROLE[cls] ?? "var(--dim)";

/** Names come out of a log file, so they are never trusted as page code. */
export const esc = (s: string) => s.replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
export const num = (v: number) => {
  for (const [u, k] of [[1e15, "Q"], [1e12, "T"], [1e9, "B"], [1e6, "M"], [1e3, "K"]] as const)
    if (v >= u) { const x = v / u; return (x >= 99.95 ? x.toFixed(0) : x.toFixed(1)) + k; }
  return v.toFixed(0);
};
export const time = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
export const clock = (t: number) => new Date(t * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
export const day = (t: number) => new Date(t * 1000).toLocaleDateString([], { day: "numeric", month: "short" });
export const badge = (o: Outcome) => {
  const [c, g] = { Kill: ["rgb(var(--green))", "✓"], Wipe: ["rgb(var(--red))", "✕"], Ended: ["var(--dim)", "–"] }[o];
  return `<span class="badge" title="${o}" style="background:${c}">${g}</span>`;
};
/** A small clock face with the time beside it, for someone who joined late. */
export const late = (p: Player, short = false) => p.joined === null ? "" : `<span class="late" title="Joined at ${time(p.joined)}. DPS since joining: ${num(p.joined_dps)}">◷${short ? "" : ` ${time(p.joined)}`}</span>`;
/** A skull for someone who died, with how often. */
export const skull = (p: Player) => p.deaths ? `<span class="sk" data-deaths title="Died ${p.deaths === 1 ? "once" : `${p.deaths} times`}. Click to see how.">☠${p.deaths > 1 ? ` ${p.deaths}` : ""}</span>` : "";
/** Those with something to show. Someone who only stood near the fight is left out. */
export const present = (f: Fight) => f.players.filter(p => p.damage + p.healing + p.det + p.curse + p.taken > 0);

/** How the meter looks, as chosen in the settings window. All windows share this storage; the "look" event says that something changed. */
/** `windows`: light or dark as Windows is, with a theme for each of the two. */
export type Look = { theme: string; windows: boolean; light: string; dark: string; clear: number; percent: boolean; skulls: boolean; countdown: boolean };
const USUAL: Look = { theme: "midnight", windows: false, light: "daylight", dark: "midnight", clear: 7, percent: true, skulls: true, countdown: true };
export function look(): Look { try { return { ...USUAL, ...JSON.parse(localStorage.getItem("look") ?? "{}") }; } catch { return USUAL; } }
export const setLook = (change: Partial<Look>) => localStorage.setItem("look", JSON.stringify({ ...look(), ...change }));
/** The meter's normal width, that of the All tab, and how small and big it can be drawn. */
export const NORMAL = 420, WIDE = 600, SMALLEST = .55, BIGGEST = 2.5;
export const GEAR = `<svg viewBox="0 0 24 24" width="100%" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3.2"/><path d="M19.4 15a1.7 1.7 0 0 0 .34 1.87l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.7 1.7 0 0 0-2.88 1.2V21a2 2 0 0 1-4 0v-.09a1.7 1.7 0 0 0-2.9-1.2l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.7 1.7 0 0 0-1.2-2.88H3a2 2 0 0 1 0-4h.09a1.7 1.7 0 0 0 1.2-2.9l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.7 1.7 0 0 0 2.88-1.2V3a2 2 0 0 1 4 0v.09a1.7 1.7 0 0 0 2.9 1.2l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.7 1.7 0 0 0 1.2 2.88H21a2 2 0 0 1 0 4h-.09a1.7 1.7 0 0 0-1.51 1z"/></svg>`;

/** Each picture is asked for once. No answer (folder not found) is not kept, so it is tried again later. */
const pictures = new Map<string, Promise<string | null>>();
function picture(key: string, get: () => Promise<string | null>) {
  let p = pictures.get(key);
  if (!p) { p = get().then(u => { if (!u) pictures.delete(key); return u; }); pictures.set(key, p); }
  return p;
}
export async function classIcon(cls: string) {
  const url = cls ? await picture(cls, () => invoke("class_icon", { class: cls })) : null, c = colour(cls);
  return url ? `<img class="ci" src="${url}" title="${esc(cls)}">` : `<span class="ci no" style="border-color:${c};color:${c}">${cls ? esc(cls.slice(0, 2).toUpperCase()) : "?"}</span>`;
}
export const spellIcon = (icon: number, backdrop: number) => picture(`${icon},${backdrop}`, () => invoke("spell_icon", { icon, backdrop }));
