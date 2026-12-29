import { describe, expect, it } from "vitest";
import { previewScale } from "./previewscale";

describe("previewScale", () => {
  it("renders at the device-pixel size of the displayed page so no resampling is needed", () => {
    // Letter page in a 900x700 pane, HiDPI 1.25: the page fills the height
    const s = previewScale(612, 792, 900, 700, 1, 1.25);
    const devW = Math.round(s.cssWidth * 1.25);
    expect(devW).toBe(Math.round((612 / 72) * s.renderDpi));
    expect(s.cssWidth * 1.25).toBeCloseTo(devW, 6);
    expect(s.cssDpi).toBeCloseTo(((700 - 16) / 792) * 72, 6);
  });
  it("fit is bounded by whichever dimension is tighter and zoom is relative to fit", () => {
    const wide = previewScale(612, 792, 2000, 500, 1, 1);
    const tall = previewScale(612, 792, 300, 2000, 1, 1);
    expect(wide.cssDpi).toBeCloseTo(((500 - 16) / 792) * 72, 6);
    expect(tall.cssDpi).toBeCloseTo(((300 - 16) / 612) * 72, 6);
    expect(previewScale(612, 792, 900, 700, 2, 1).cssDpi).toBeCloseTo(2 * previewScale(612, 792, 900, 700, 1, 1).cssDpi, 6);
  });
  it("fractional zoom and display scaling stay integral in device pixels", () => {
    for (const z of [0.8, 1.25, 1.5625, 3]) {
      for (const dpr of [1, 1.25, 1.5, 2]) {
        const s = previewScale(432, 648, 811, 633, z, dpr);
        expect(Number.isInteger(Math.round(s.cssWidth * dpr))).toBe(true);
        expect(Math.abs(s.cssWidth * dpr - Math.round(s.cssWidth * dpr))).toBeLessThan(1e-9);
        expect(s.renderDpi).toBeGreaterThanOrEqual(24);
        expect(s.renderDpi).toBeLessThanOrEqual(400);
      }
    }
  });
  it("tolerates an unknown device pixel ratio and tiny boxes", () => {
    const s = previewScale(612, 792, 10, 10, 1, NaN);
    expect(Number.isFinite(s.renderDpi)).toBe(true);
  });
});
