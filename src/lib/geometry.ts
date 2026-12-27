import type { Units } from "./types";

/** Common finished (trim) sizes in inches, portrait. Offered as shortcuts only; every value stays editable. */
export const STANDARD_SIZES: { name: string; w: number; h: number }[] = [
  { name: "US Trade 5.5 × 8.5 in", w: 5.5, h: 8.5 },
  { name: "Digest 5.5 × 8.25 in", w: 5.5, h: 8.25 },
  { name: "Trade 6 × 9 in", w: 6, h: 9 },
  { name: "Royal 6.14 × 9.21 in", w: 6.14, h: 9.21 },
  { name: "US Letter 8.5 × 11 in", w: 8.5, h: 11 },
  { name: "A4 210 × 297 mm", w: 210 / 25.4, h: 297 / 25.4 },
  { name: "A5 148 × 210 mm", w: 148 / 25.4, h: 210 / 25.4 },
  { name: "Square 8.5 × 8.5 in", w: 8.5, h: 8.5 },
];

export function fromInches(v: number, u: Units): number {
  return u === "inches" ? v : u === "millimetres" ? v * 25.4 : v * 72;
}
export function toInches(v: number, u: Units): number {
  return u === "inches" ? v : u === "millimetres" ? v / 25.4 : v / 72;
}
export function round(v: number, u: Units): number {
  const d = u === "inches" ? 4 : u === "millimetres" ? 2 : 2;
  return Math.round(v * 10 ** d) / 10 ** d;
}
/** Convert every number of a geometry edit from one unit to another. */
export function convertEdit<T extends { trimSize: [number, number] | null; trimOffset: [number, number]; bleed: [number, number, number, number] | null }>(g: T, from: Units, to: Units): void {
  const c = (x: number) => round(fromInches(toInches(x, from), to), to);
  if (g.trimSize) g.trimSize = [c(g.trimSize[0]), c(g.trimSize[1])];
  g.trimOffset = [c(g.trimOffset[0]), c(g.trimOffset[1])];
  if (g.bleed) g.bleed = [c(g.bleed[0]), c(g.bleed[1]), c(g.bleed[2]), c(g.bleed[3])];
}
