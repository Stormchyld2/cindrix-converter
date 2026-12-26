// Scripted self-test for real-WebView2 validation. Enabled only when the CINDRIX_SELFTEST
// environment variable holds a JSON spec: {"inputs":[pdf...],"outDir":"...","icc":"...","result":"..."}.
// It drives the real UI DOM (clicks the real buttons, reads rendered text and image sizes) and
// writes a JSON result. It is a scripted check, not a substitute for a human trying the app.
import { api } from "./api";
import { app, addPaths, refreshIcc, setColorMode } from "./state.svelte";

interface Spec { inputs: string[]; outDir: string; icc?: string; result: string; hold?: number; expectReject?: string[] }
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
async function until(fn: () => boolean, ms: number, what: string) {
  const t0 = Date.now();
  while (!fn()) {
    if (Date.now() - t0 > ms) throw new Error("timeout waiting for " + what);
    await sleep(100);
  }
}
const q = <T extends Element>(sel: string) => document.querySelector(sel) as T | null;

export function selftestInstallErrorHook(result: string) {
  const send = (m: string) => api.selftestResult(result + ".jserr", m).catch(() => {});
  window.addEventListener("error", (e) => send(`error: ${e.message} @ ${e.filename}:${e.lineno}`));
  window.addEventListener("unhandledrejection", (e) => send(`rejection: ${String(e.reason)}`));
}

export async function selftestRun() {
  const steps: { step: string; ok: boolean; detail?: string }[] = [];
  const rec = (step: string, ok: boolean, detail?: string) => {
    steps.push({ step, ok, detail });
    if (spec) api.selftestResult(spec.result + ".progress", JSON.stringify(steps, null, 1)).catch(() => {});
  };
  const mark = (m: string) => { if (spec) api.selftestResult(spec.result + ".mark", m).catch(() => {}); };
  let spec: Spec | null = null;
  try {
    spec = JSON.parse(app.info!.selftest!) as Spec;
    selftestInstallErrorHook(spec.result);
    await api.selftestResult(spec.result + ".started", "js running");
    rec("webview", true, `${app.info!.webview} on ${app.info!.platform}`);
    rec("engine", !!app.engine?.ok, app.engine?.ok ? `${app.engine.engine!.version} ${app.engine.engine!.origin} ${app.engine.engine!.exe}` : (app.engine?.error ?? "none"));
    rec("data-dir", true, app.info!.dataDir);
    mark('if (spec.icc)');
    if (spec.icc) { const r = await api.iccImport(spec.icc); await refreshIcc(); rec("icc-import", r.components === 4, r.description); }
    mark('await addPaths(spec.inputs);');
    await addPaths(spec.inputs);
    mark('await until(() => app.queue.length');
    await until(() => app.queue.length === spec!.inputs.length, 15000, "queue");
    rec("queue", true, app.queue.map((x) => x.name).join(", "));
    // choose CMYK ICC for the default X-4 target if the library has one
    setColorMode("cmyk");
    app.settings!.outputDir = spec.outDir;
    await until(() => app.conflicts.length === 0, 10000, "settings validation").catch((e) => rec("validation", false, `${e}: ${app.conflicts.map((c) => c.message).join(" | ")}`));
    const btn = q<HTMLButtonElement>('[data-testid="convert"]');
    rec("convert-button-enabled", !!btn && !btn.disabled, btn?.textContent ?? "missing");
    mark('btn!.click();');
    btn!.click();
    mark('await until(() => app.queue.every');
    await until(() => app.queue.every((x) => ["succeeded", "warning", "failed", "canceled"].includes(x.state)), 240000, "conversion").catch((e) => {
      rec("conversion-wait", false, `${e}; states=${app.queue.map((x) => x.state + ":" + x.message).join(" | ")}; toasts=${app.toasts.map((t) => t.text).join(" | ")}; conflicts=${app.conflicts.map((c) => c.message).join(" | ")}; running=${app.running}`);
    });
    for (const it of app.queue) {
      if (spec.expectReject?.includes(it.name)) rec("expected-rejection:" + it.name, it.state === "failed" && it.message.includes("TrimBox") && !it.outputPath, `${it.state} ${it.readiness ?? ""} ${it.message}`);
      else rec("convert:" + it.name, it.state === "succeeded" || it.state === "warning", `${it.state} ${it.readiness ?? ""} ${it.message}`);
    }
    await sleep(300);
    rec("chips-rendered", document.querySelectorAll(".qrow .chip").length === app.queue.length, Array.from(document.querySelectorAll(".qrow .chip")).map((e) => e.textContent).join(" | "));
    const first = app.queue.find((x) => x.outputPath);
    if (first) {
      app.selectedId = first.id;
      await sleep(200);
      const conv = Array.from(document.querySelectorAll<HTMLButtonElement>(".seg button")).find((b) => b.textContent?.trim() === "Converted");
      conv?.click();
      await until(() => { const i = q<HTMLImageElement>(".preview img"); return !!i && i.complete && i.naturalWidth > 0; }, 30000, "converted preview image");
      const img = q<HTMLImageElement>(".preview img")!;
      rec("preview-converted-rendered", true, `${img.naturalWidth}x${img.naturalHeight}`);
      rec("trim-overlay", document.querySelectorAll(".preview .ov.trim").length === 1, "TrimBox overlay present on converted output");
      const rb = Array.from(document.querySelectorAll<HTMLButtonElement>(".panel button")).find((b) => b.textContent?.includes("Run Preflight"));
      rb?.click();
      await until(() => (q('[data-testid="convert-checks"]')?.textContent ?? "").includes("Pass"), 120000, "preflight checks").catch((e) => rec("preflight-ui", false, String(e)));
      rec("preflight-ui", (q('[data-testid="convert-checks"]')?.textContent ?? "").length > 20, (q('[data-testid="convert-checks"]')?.textContent ?? "").slice(0, 300));
    }
    for (const id of ["preflight", "profiles", "icc", "settings", "history"] as const) {
      app.screen = id;
      await sleep(400);
      rec("screen:" + id, (document.querySelector(".main")?.textContent ?? "").length > 40, id);
    }
    app.screen = "settings";
    await sleep(300);
    rec("settings-engine-card", (q('[data-testid="engine-card"]')?.textContent ?? "").includes("Ghostscript"), (q('[data-testid="engine-card"]')?.textContent ?? "").slice(0, 200));
    app.screen = "convert";
    await sleep(500);
  } catch (e) {
    rec("selftest-exception", false, String(e));
  }
  const ok = steps.every((s) => s.ok);
  const out = JSON.stringify({ ok, steps, ua: navigator.userAgent, time: new Date().toISOString() }, null, 2);
  try { if (spec) await api.selftestResult(spec.result, out); } catch { /* reported by absence */ }
  await sleep(spec?.hold ?? 2500); // leave time for an external screenshot
  await api.exit();
}
