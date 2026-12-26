import { describe, expect, it } from "vitest";
import { bytes, compressionFor, ms, baseName, fmtBox } from "./format";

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
  it("mirrors Rust compression presets (never upsampling, lossless keeps pixels)", () => {
    expect(compressionFor("lossless").color.downsample).toBe(false);
    expect(compressionFor("balanced").color).toMatchObject({ downsample: true, resolution: 300, codec: "auto", threshold: 1.5 });
    expect(compressionFor("small").mono.resolution).toBe(600);
  });
});
