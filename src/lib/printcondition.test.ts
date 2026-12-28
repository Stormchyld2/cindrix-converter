import { describe, expect, it } from "vitest";
import { fogra, fograMismatch } from "./printcondition";

describe("printing condition identification", () => {
  it("identifies conditions by number or by their official names", () => {
    expect(fogra("PSO Coated v3 (FOGRA51)")).toBe("51");
    expect(fogra("PSOuncoated_v3_FOGRA52.icc")).toBe("52");
    expect(fogra("ISO Coated v2 (ECI)")).toBe("39");
    expect(fogra("PSO Uncoated ISO12647 (ECI)")).toBe("29");
    expect(fogra("SWOP2006_Coated3v2")).toBeNull();
  });
  it("never treats FOGRA39 or FOGRA29 as FOGRA51 or FOGRA52", () => {
    expect(fograMismatch("FOGRA51 (PSO Coated v3)", "ISO Coated v2 (ECI)")).toContain("FOGRA39");
    expect(fograMismatch("FOGRA52", "PSO Uncoated ISO12647 (ECI)")).toContain("FOGRA29");
    expect(fograMismatch("FOGRA51", "Artifex CMYK SWOP Profile")).toContain("cannot be identified");
    expect(fograMismatch("FOGRA51", "PSO Coated v3")).toBeNull();
    expect(fograMismatch("GRACoL 2006", "anything")).toBeNull();
  });
});
