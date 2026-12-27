import { describe, it, expect } from "vitest";
import { convertEdit, STANDARD_SIZES } from "./geometry";

describe("geometry units", () => {
  it("converts a trim size and bleed between inches and millimetres", () => {
    const g = { trimSize: [6, 9] as [number, number], trimOffset: [0, 0] as [number, number], bleed: [0.125, 0.125, 0.125, 0.125] as [number, number, number, number] };
    convertEdit(g, "inches", "millimetres");
    expect(g.trimSize).toEqual([152.4, 228.6]);
    expect(g.bleed![0]).toBeCloseTo(3.18, 2);
    convertEdit(g, "millimetres", "inches");
    expect(g.trimSize).toEqual([6, 9]);
  });
  it("lists standard sizes", () => expect(STANDARD_SIZES.length).toBeGreaterThan(5));
});
