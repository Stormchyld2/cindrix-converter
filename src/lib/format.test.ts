import { describe, expect, it } from "vitest";
import { bytes, ms, baseName, fmtBox } from "./format";

describe("format", () => {
  it("formats sizes and times", () => {
    expect(bytes(0)).toBe("0 B");
    expect(bytes(1536)).toBe("1.5 KB");
    expect(bytes(null)).toBe("–");
    expect(ms(250)).toBe("250 ms");
    expect(ms(125000)).toBe("2 min 5 s");
  });
  it("handles Windows and POSIX names", () => {
    expect(baseName("C:\\a b\\ü.pdf")).toBe("ü.pdf");
    expect(baseName("/x/y.pdf")).toBe("y.pdf");
    expect(fmtBox([0, 0, 1.234, 2])).toBe("[0, 0, 1.23, 2]");
  });
});
