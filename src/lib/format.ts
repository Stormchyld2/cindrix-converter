import type { CheckStatus, Readiness, JobStatus, Standard, Box } from "./types";

export function bytes(n: number | null | undefined): string {
  if (n == null) return "–";
  const u = ["B", "KB", "MB", "GB"];
  let i = 0;
  let v = n;
  while (v >= 1024 && i < u.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(i === 0 ? 0 : 1)} ${u[i]}`;
}
export function ms(n: number): string {
  if (n < 1000) return `${n} ms`;
  const s = n / 1000;
  if (s < 90) return `${s.toFixed(1)} s`;
  return `${Math.floor(s / 60)} min ${Math.round(s % 60)} s`;
}
export const standardLabel: Record<Standard, string> = {
  pdf: "PDF (no standard)",
  pdfX1a: "PDF/X-1a:2001",
  pdfX3: "PDF/X-3:2002",
  pdfX4: "PDF/X-4",
  pdfA1b: "PDF/A-1b",
  pdfA2b: "PDF/A-2b",
  pdfA3b: "PDF/A-3b",
};
export const statusText: Record<CheckStatus, string> = {
  pass: "Pass",
  fail: "Fail",
  warning: "Warning",
  notApplicable: "N/A",
  cannotVerify: "Cannot verify",
};
export const readinessText: Record<Readiness, string> = {
  notReady: "NOT READY – required checks failed",
  unverified: "UNVERIFIED – measured checks passed; standard not independently validated",
  verified: "VERIFIED – all required checks and independent validation passed",
};
export const jobText: Record<JobStatus, string> = {
  succeeded: "Succeeded",
  succeededWithWarnings: "Converted (see checks)",
  failed: "Failed",
  canceled: "Canceled",
};
export const fmtBox = (b: Box | null) => (b ? `[${b.map((x) => +x.toFixed(2)).join(", ")}]` : "–");
export const inches = (pt: number) => (pt / 72).toFixed(3);
export function baseName(p: string): string {
  return p.split(/[\\/]/).pop() ?? p;
}

import type { Compression, ImageClass } from "./types";
/** Mirror of Compression::for_preset in cindrix-core (kept in sync by a unit test). */
export function compressionFor(p: "lossless" | "balanced" | "small"): Compression {
  const c = (down: boolean, res: number, codec: ImageClass["codec"], q: number): ImageClass => ({ downsample: down, resolution: res, threshold: 1.5, method: "bicubic", codec, qfactor: q });
  if (p === "lossless") return { preset: p, color: c(false, 300, "flate", 0.15), gray: c(false, 300, "flate", 0.15), mono: c(false, 1200, "flate", 0.15) };
  if (p === "small") return { preset: p, color: c(true, 150, "jpeg", 0.4), gray: c(true, 150, "jpeg", 0.4), mono: c(true, 600, "flate", 0.4) };
  return { preset: p, color: c(true, 300, "auto", 0.15), gray: c(true, 300, "auto", 0.15), mono: c(true, 1200, "flate", 0.15) };
}
