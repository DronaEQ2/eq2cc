import { esc, spellIcon } from "./common";

/** An attack, a heal or a ward, as far as its picture needs it. */
export type Pic = { name: string; from: string | null; kind: string; pet: boolean; ward: boolean; auto: boolean; icon: [number, number] | null; boss: boolean };
/** The game's own art for what has no picture: picture number, backdrop. */
const KIND: Record<string, [number, number]> = { slashing: [302, 315], piercing: [338, 315], crushing: [756, 315], heat: [481, 315], cold: [771, 313], magic: [168, 314], mental: [262, 314], divine: [755, 317], disease: [803, 312], poison: [753, 312] };
const MINE: [number, number] = [661, -1], JAWS: [number, number] = [948, -1], WOLF: [number, number] = [554, -1], WARD: [number, number] = [154, 313], HEAL: [number, number] = [747, -1];

export async function icon(r: Pic, healing: boolean) {
  const enemy = !healing && r.from !== null;
  const [i, b] = r.auto ? (enemy ? JAWS : MINE) : r.icon ?? (r.pet ? WOLF : r.ward ? WARD : healing ? HEAL : KIND[r.kind] ?? JAWS);
  const url = await spellIcon(i, b);
  return `<span class="ab${enemy && r.boss ? " boss" : ""}">${url ? `<img src="${url}">` : esc(r.name.slice(0, 2))}</span>`;
}
/** The same with the skull badge that marks what an enemy does. */
export async function skulled(r: Pic) { const s = await spellIcon(639, -1); return `<span class="skulled">${await icon({ ...r, boss: true }, false)}${s ? `<img class="mark2" src="${s}">` : ""}</span>`; }
/** For a message without an attack that is known. */
export const alert = () => `<span class="alert">!</span>`;
export const none = `<span class="dim">–</span>`;
/** A boss that takes hardly any damage, and one that can be hurt again. */
export const shield = (open = false) => `<svg class="shd${open ? " open" : ""}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="M12 2l8.5 3v6.2c0 5.3-3.6 9-8.5 10.8-4.9-1.8-8.5-5.5-8.5-10.8V5z" fill="currentColor" fill-opacity=".3"/>${open ? `<path d="M13.500 4l-3.500 7 4 1.500-3 7" stroke="var(--white)" stroke-width="1.700"/>` : ""}</svg>`;
/** Something one of us casts has its plain picture, something an enemy does has the skull. */
export const drawn = async (p: Pic | null) => p ? p.kind === "shield" || p.kind === "open" ? shield(p.kind === "open") : p.boss ? skulled(p) : icon(p, true) : alert();
/** What the app found by itself. */
/** Books on a shelf: what others made. */
export const SHELF = `<svg class="spk" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 4h4v16H5zM9 6h4v14H9zM14.500 6.500l3.700-1 3.600 13.300-3.700 1z"/></svg>`;
export const SPARK = `<svg class="spk" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z"/><path d="M19 16v5M16.5 18.5h5"/></svg>`;
export const BELL = (on: boolean) => `<svg viewBox="0 0 24 24" fill="${on ? "currentColor" : "none"}" stroke="currentColor" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"><path d="M6 17V11a6 6 0 0 1 12 0v6l2 2H4z"/><path d="M10 21.5h4" fill="none"/></svg>`;

/** The big text as it stands on the game. `colour`: of a trigger of one's own; an attack is always red. */
export const cry = async (id: number, words: string, name: string, pic: Pic | null, n: string, colour: number | null) => `<div class="cry" data-id="${id}"><div class="order"${colour ? ` style="color:var(--o${colour})"` : ""}>${await drawn(pic)}<span>${esc(words)}</span><b>${n}</b></div><div class="what">${esc(name)}</div></div>`;

/** One timer bar. Times in milliseconds on this PC's clock. If the moment is only known to lie between two, `to` is the later one. */
export type Bar = { id: number; name: string; pic: Pic | null; colour: number; start: number; from: number; to: number; until: number; early: number | null;
  /** How long a shield lasts. `up`: nobody knows, so it counts how long it has been. */
  hold?: boolean; up?: boolean;
  /** It weakens an enemy. On a boss it stays when it is over, until somebody casts it again. */
  debuff?: boolean; missing?: boolean };
const left = (ms: number) => { const s = Math.ceil(ms / 1000); return s < 100 ? String(s) : `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`; };
const since = (ms: number) => { const s = Math.max(0, Math.floor(ms / 1000)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`; };
export const barLeft = (b: Bar, now: number) => b.missing ? "missing" : b.debuff && now >= b.from ? "0" : b.up ? since(now - b.start) : b.hold ? left(Math.max(0, b.from - now)) : now >= b.from ? "NOW" : b.to - b.from >= 1000 ? `${left(b.from - now)} – ${left(b.to - now)}` : left(b.from - now);
export const barFull = (b: Bar, now: number) => b.missing ? 0 : b.up ? 100 : Math.max(0, Math.min(100, (b.from - now) / Math.max(1, b.from - b.start) * 100));
/** It is time. */
export const barEnd = (b: Bar, now: number) => !b.hold && !b.missing && (b.early !== null && now >= b.early || now >= b.from);
export const barHtml = async (b: Bar, now: number) => `<div class="tmr${barEnd(b, now) ? " end" : b.missing ? " miss" : ""}" data-id="${b.id}"><i style="width:${barFull(b, now)}%;background:var(--t${b.colour})"></i>${await drawn(b.pic)}<b>${esc(b.name)}</b><em>${barLeft(b, now)}</em></div>`;
