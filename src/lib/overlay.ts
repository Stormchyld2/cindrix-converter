import type { Inspection } from "./types";

export interface OverlayRect { cls: "trim" | "bleed" | "safe"; s: string }
type Page = Inspection["pages"][number];

/** Visual-frame overlay rectangles in percent of the page (page rotation applied). `safeInches` adds a production
 *  safe-area guide inside the TrimBox (a guide only, never a content check). */
export function overlayRects(pg: Page | undefined, safeInches = 0): OverlayRect[] {
  if (!pg) return [];
  const m = pg.media;
  const w = m[2] - m[0], h = m[3] - m[1];
  const rot = ((pg.rotate % 360) + 360) % 360;
  const map = (b: number[]) => {
    let x0 = b[0] - m[0], y0 = b[1] - m[1], x1 = b[2] - m[0], y1 = b[3] - m[1];
    let rw = w, rh = h;
    for (let i = 0; i < rot / 90; i++) {
      [x0, y0, x1, y1] = [y0, rw - x1, y1, rw - x0];
      [rw, rh] = [rh, rw];
    }
    return { l: (x0 / rw) * 100, t: (1 - y1 / rh) * 100, w: ((x1 - x0) / rw) * 100, h: ((y1 - y0) / rh) * 100 };
  };
  const out: OverlayRect[] = [];
  const css = (r: { l: number; t: number; w: number; h: number }) => `left:${r.l}%;top:${r.t}%;width:${r.w}%;height:${r.h}%`;
  for (const [cls, b] of [["trim", pg.trim], ["bleed", pg.bleed]] as const) {
    if (b) out.push({ cls, s: css(map(b)) });
  }
  if (safeInches > 0 && pg.trim) {
    const d = safeInches * 72;
    const t = pg.trim;
    if (t[2] - t[0] > 2 * d && t[3] - t[1] > 2 * d) out.push({ cls: "safe", s: css(map([t[0] + d, t[1] + d, t[2] - d, t[3] - d])) });
  }
  return out;
}

/** Page size in points as displayed (rotation applied). */
export function visualSize(pg: Page | undefined): { w: number; h: number } {
  if (!pg) return { w: 612, h: 792 };
  const w = pg.media[2] - pg.media[0], h = pg.media[3] - pg.media[1];
  const rot = ((pg.rotate % 360) + 360) % 360;
  return rot === 90 || rot === 270 ? { w: h, h: w } : { w, h };
}
