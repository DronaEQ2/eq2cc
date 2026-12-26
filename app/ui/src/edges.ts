import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

/** Four sides and four corners to pull a window by. Only the pointer changes on them, as on any window. The corners come last, so they lie on top of the sides. */
const WAYS = { n: "North", s: "South", w: "West", e: "East", nw: "NorthWest", ne: "NorthEast", sw: "SouthWest", se: "SouthEast" } as const;
export function edges() {
  for (const [c, way] of Object.entries(WAYS)) {
    const e = document.createElement("div"); e.className = `side at-${c}`; let last = 0; if (c === "se") e.title = "Drag to resize. Double-click for the normal size.";
    e.addEventListener("mousedown", m => {
      if (m.button) return; const twice = c.length > 1 && m.timeStamp - last < 450; last = twice ? 0 : m.timeStamp;
      // While Windows resizes, the page hears nothing of the mouse. So a second press is a double click, not a "dblclick".
      void (twice ? invoke("normal_size") : getCurrentWindow().startResizeDragging(way));
    });
    document.body.append(e);
  }
}
