/** Tables that are sorted by a click on a column. */
import { esc } from "./common";

/** What a row is sorted by. Null is for a bare dash: there is nothing to compare. A list counts its first number, then the next one. */
type Value = string | number | null | number[];
/** `more` decides between two that are equal, whichever way round it is sorted. */
export type Column<T> = { key: string; head: string; hint?: string; words?: true; of: (row: T) => Value; more?: (row: T) => number };
export type Order = { key: string; up: boolean };

const compare = (a: Value, b: Value): number => typeof a === "string" ? a.localeCompare(b as string, undefined, { sensitivity: "base", numeric: true })
  : Array.isArray(a) ? a.reduce((d, v, i) => d || v - (b as number[])[i], 0) : (a as number) - (b as number);
/** Each row with the place it came in: the cards on the numbers look their row up by it. What has only a dash is last either way, and equal ones stay as they came. */
export function sorted<T>(rows: T[], columns: Column<T>[], by: Order | null): [T, number][] {
  const all = rows.map((r, i): [T, number] => [r, i]), c = columns.find(x => x.key === by?.key); if (!c || !by) return all;
  const v = rows.map(c.of), n = rows.map(r => c.more?.(r) ?? 0);
  return all.sort(([, i], [, j]) => v[i] === null || v[j] === null ? Number(v[i] === null) - Number(v[j] === null) || i - j : (by.up ? 1 : -1) * compare(v[i], v[j]) || n[j] - n[i] || i - j);
}
/** The first click puts the biggest first, or A to Z. The next one on the same column turns it round. */
export const clicked = <T>(columns: Column<T>[], by: Order | null, key: string): Order => by?.key === key ? { key, up: !by.up } : { key, up: !!columns.find(c => c.key === key)?.words };
export const heads = <T>(columns: Column<T>[], by: Order | null, lit: boolean) => columns.map(c => { const on = c.key === by?.key;
  return `<th data-col="${c.key}" class="${on ? `on${lit ? " lit" : ""}` : ""}" title="${esc(c.hint ? `${c.hint}\n\nClick to sort` : "Click to sort")}"><span>${c.head}${on ? `<i>${by!.up ? "▴" : "▾"}</i>` : ""}</span></th>`; }).join("");
