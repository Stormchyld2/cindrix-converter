// Scripted self-test for real-WebView2 validation. Enabled only when CINDRIX_SELFTEST holds a JSON spec:
//   {"scenario":"main|missing-engine|behaviors|overlay|book|persist-write|persist-check|dragdrop|batch|recipes|maintenance", "result":"...", ...}
// It drives the real UI DOM (clicks real buttons, reads rendered text, image sizes and pixels) and writes a
// JSON result. It is a scripted check, not a substitute for a human trying the app.
import { api } from "./api";
import { emit } from "@tauri-apps/api/event";
import { removeItem } from "./state.svelte";
import { loadAll, app, addPaths, refreshIcc, refreshEngine, refreshRecipes, setPrinter, setColorMode, setStandard, scheduleSave, isBusy } from "./state.svelte";

interface Spec {
  scenario?: string;
  inputs?: string[];
  outDir?: string;
  icc?: string;
  result: string;
  hold?: number;
  expectReject?: string[];
  book?: string;
  fileAsDir?: string;
  badDir?: string;
  gsPath?: string;
  mixed?: string;
  expectValidator?: boolean;
  expect?: { suffix?: string; concurrency?: number; standard?: string; outputDir?: string; tac?: number | null };
}
type Step = { step: string; ok: boolean; detail?: string };
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
async function until(fn: () => boolean, ms: number, what: string) {
  const t0 = Date.now();
  while (!fn()) {
    if (Date.now() - t0 > ms) throw new Error("timeout waiting for " + what);
    await sleep(50);
  }
}
const q = <T extends Element>(sel: string) => document.querySelector(sel) as T | null;
const btnByText = (t: string, root: ParentNode = document) => Array.from(root.querySelectorAll<HTMLButtonElement>("button")).find((b) => b.textContent?.trim().startsWith(t));
const done = (it: { state: string }) => ["succeeded", "warning", "failed", "canceled"].includes(it.state);

export function selftestInstallErrorHook(result: string) {
  const send = (m: string) => api.selftestResult(result + ".jserr", m).catch(() => {});
  window.addEventListener("error", (e) => send(`error: ${e.message} @ ${e.filename}:${e.lineno}`));
  window.addEventListener("unhandledrejection", (e) => send(`rejection: ${String(e.reason)}`));
}

export async function selftestRun() {
  const steps: Step[] = [];
  let spec: Spec | null = null;
  const rec = (step: string, ok: boolean, detail?: string) => {
    steps.push({ step, ok, detail });
    if (spec) api.selftestResult(spec.result + ".progress", JSON.stringify(steps, null, 1)).catch(() => {});
  };
  const extra: Record<string, unknown> = {};
  try {
    spec = JSON.parse(app.info!.selftest!) as Spec;
    selftestInstallErrorHook(spec.result);
    await api.selftestResult(spec.result + ".started", "js running");
    rec("webview", true, `${app.info!.webview} on ${app.info!.platform}`);
    rec("engine-status", true, app.engine?.ok ? `${app.engine.engine!.version} ${app.engine.engine!.origin} ${app.engine.engine!.exe}` : `unavailable: ${app.engine?.error}`);
    rec("data-dir", true, app.info!.dataDir);
    try {
      const vs = await api.validatorStatus();
      extra.validator = vs;
      if (spec.expectValidator) {
        rec("validator-bundled-available", vs.available && vs.origin === "bundled" && vs.java.startsWith("bundled") && (vs.version ?? "").includes("veraPDF"), `${vs.version} origin=${vs.origin} java=${vs.java} ${vs.error ?? ""}`);
      }
    } catch (e) { rec("validator-bundled-available", !spec.expectValidator, String(e)); }
    try {
      const wi = await api.windowInfo();
      extra.window = wi;
      const win = app.info!.platform.toLowerCase().includes("windows");
      rec("window-maximized-visible", wi.visible && !wi.minimized && (wi.maximized || !win), JSON.stringify(wi) + (win ? "" : " (non-Windows: maximize needs a window manager, only verified on Windows)"));
    } catch (e) { rec("window-maximized-visible", false, String(e)); }
    try {
      const rep = await api.iccBundleReport();
      const lib = await api.iccList();
      const bundled = lib.filter((p) => p.meta?.origin === "bundled");
      extra.iccBundle = { registered: bundled.length, rejected: rep.rejected, missing: rep.missing, notBundled: rep.notBundled.map((n) => n.id) };
      const need = (spec.scenario === "missing-engine") ? 7 : 11;
      const cs = new Set(bundled.map((p) => p.components));
      const noResources = spec.scenario !== "main" && bundled.length === 0 && rep.missing.length > 0;
      rec("icc-bundled-registered", noResources || (rep.rejected.length === 0 && bundled.length >= need && cs.has(1) && cs.has(3) && cs.has(4)), `${bundled.length} bundled profiles registered; rejected ${rep.rejected.length}; unavailable ${rep.missing.length}${noResources ? " (this scenario runs a bare copy of the exe without the resources folder)" : ""}`);
    } catch (e) { rec("icc-bundled-registered", false, String(e)); }
    const sc = spec.scenario ?? "main";
    if (spec.icc && sc !== "missing-engine" && sc !== "persist-check") {
      const r = await api.iccImport(spec.icc);
      await refreshIcc();
      rec("icc-import", r.components === 4, r.description);
      setColorMode("cmyk");
    }
    if (sc === "main") await scMain(spec, rec);
    else if (sc === "missing-engine") await scMissing(spec, rec);
    else if (sc === "behaviors") await scBehaviors(spec, rec, extra);
    else if (sc === "overlay") await scOverlay(spec, rec);
    else if (sc === "book") await scBook(spec, rec, extra);
    else if (sc === "persist-write") await scPersistWrite(spec, rec);
    else if (sc === "persist-check") await scPersistCheck(spec, rec);
    else if (sc === "dragdrop") await scDrag(spec, rec);
    else if (sc === "batch") await scBatch(spec, rec);
    else if (sc === "recipes") await scRecipes(spec, rec);
    else if (sc === "maintenance") await scMaintenance(spec, rec);
    else rec("scenario", false, "unknown scenario " + sc);
  } catch (e) {
    rec("selftest-exception", false, String(e));
  }
  const ok = steps.every((s) => s.ok);
  const out = JSON.stringify({ ok, steps, extra, ua: navigator.userAgent, time: new Date().toISOString() }, null, 2);
  try { if (spec) await api.selftestResult(spec.result, out); } catch { /* reported by absence */ }
  await sleep(spec?.hold ?? 2500);
  await api.exit();
}

type Rec = (step: string, ok: boolean, detail?: string) => void;

async function setupOut(spec: Spec) {
  app.settings!.outputDir = spec.outDir!;
  await until(() => app.conflicts.length === 0, 10000, "settings validation").catch(() => {});
}
let lastConvertBlock = "";
async function clickConvert(): Promise<boolean> {
  const btn = q<HTMLButtonElement>('[data-testid="convert"]');
  if (!btn || btn.disabled) { lastConvertBlock = (q('[data-testid="config-issues"]')?.textContent ?? "no issues shown").slice(0, 700); return false; }
  btn.click();
  return true;
}
async function waitAll(ms: number) {
  await until(() => app.queue.length > 0 && app.queue.every(done), ms, "conversion " + "(states are reported on failure)").catch((e) => { throw new Error(String(e) + " :: " + app.queue.map((i) => `${i.name}:${i.state}:${i.message}`).join(" | ") + " :: " + JSON.stringify(lastConvertBlock)); });
}
async function listOut(dir: string): Promise<string[]> {
  try { return (await api.addFolder(dir, false)).map((f) => f.name).sort(); } catch { return []; }
}

// ---------------------------------------------------------------- main
async function scMain(spec: Spec, rec: Rec) {
  await addPaths(spec.inputs!);
  await until(() => app.queue.length === spec.inputs!.length, 15000, "queue");
  rec("queue", true, app.queue.map((x) => x.name).join(", "));
  // Drag-and-drop DROP HANDLER wiring: the webview's drag-drop events are injected through the Tauri event system. This proves the
  // registered handler queues paths and resets the highlight. It does NOT prove the operating system delivers a real Explorer
  // drag to the window; that stays an owner check (docs/ACCEPTANCE.md).
  {
    const last = app.queue[app.queue.length - 1];
    const path = last.path;
    removeItem(last.id);
    await sleep(200);
    const n0 = app.queue.length;
    await emit("tauri://drag-over", { position: { x: 10, y: 10 } }).catch(() => {});
    await emit("tauri://drag-enter", { paths: [path], position: { x: 10, y: 10 } }).catch(() => {});
    await sleep(300);
    const over = app.dragOver;
    await emit("tauri://drag-drop", { paths: [path], position: { x: 10, y: 10 } }).catch(() => {});
    await until(() => app.queue.length === n0 + 1, 15000, "handler drop").catch(() => {});
    rec("dragdrop-handler-event", over && app.queue.length === n0 + 1 && !app.dragOver && app.screen === "convert", `highlight on enter: ${over}; queued after injected drop: ${app.queue.length - n0}; highlight cleared: ${!app.dragOver} (handler wiring only, not an OS drag)`);
  }
  await setupOut(spec);
  rec("convert-button-enabled", !!q<HTMLButtonElement>('[data-testid="convert"]') && !q<HTMLButtonElement>('[data-testid="convert"]')!.disabled, q('[data-testid="convert"]')?.textContent ?? "missing");
  await clickConvert();
  await waitAll(240000);
  for (const it of app.queue) {
    if (spec.expectReject?.includes(it.name)) rec("expected-rejection:" + it.name, (it.state as string) === "failed" && it.message.includes("TrimBox") && !it.outputPath, `${it.state} ${it.readiness ?? ""} ${it.message}`);
    else rec("convert:" + it.name, it.state === "succeeded" || it.state === "warning", `${it.state} ${it.readiness ?? ""} ${it.message}`);
  }
  await sleep(300);
  rec("chips-rendered", document.querySelectorAll(".qrow .chip").length === app.queue.length, Array.from(document.querySelectorAll(".qrow .chip")).map((e) => e.textContent).join(" | "));
  const first = app.queue.find((x) => x.outputPath);
  if (first) {
    app.selectedId = first.id;
    await sleep(200);
    btnByText("Converted")?.click();
    await until(() => { const i = q<HTMLImageElement>(".preview img"); return !!i && i.complete && i.naturalWidth > 0; }, 30000, "converted preview image");
    const img = q<HTMLImageElement>(".preview img")!;
    rec("preview-converted-rendered", true, `${img.naturalWidth}x${img.naturalHeight}`);
    rec("trim-overlay", document.querySelectorAll(".preview .ov.trim").length === 1, "TrimBox overlay present on converted output");
    btnByText("Side by side")?.click();
    await until(() => !!q('[data-testid="preview-b"] img'), 30000, "side-by-side image").catch((e) => rec("side-by-side", false, String(e)));
    rec("side-by-side", !!q('[data-testid="preview-b"] img'), "two renderings shown");
    btnByText("Original")?.click();
    btnByText("Run source check") ?? btnByText("Re-run source check")?.click();
    await until(() => (q('[data-testid="convert-checks"]')?.textContent ?? "").includes("Pass"), 120000, "preflight checks").catch((e) => rec("preflight-wait", false, String(e)));
    rec("preflight-ui", (q('[data-testid="convert-checks"]')?.textContent ?? "").length > 20, (q('[data-testid="convert-checks"]')?.textContent ?? "").slice(0, 300));
  }
  // CV-AT-011: at fit-page zoom the preview bitmap is shown 1:1 in device pixels (no browser resampling)
  {
    app.screen = "convert";
    await sleep(500);
    await until(() => { const i = q<HTMLImageElement>(".preview img"); return !!i && i.complete && i.naturalWidth > 0; }, 30000, "fit preview").catch(() => {});
    const i = q<HTMLImageElement>(".preview img");
    if (i) {
      const dpr = window.devicePixelRatio || 1;
      const shown = i.getBoundingClientRect().width * dpr;
      rec("preview-fit-1to1", Math.abs(shown - i.naturalWidth) <= 2, `shown ${shown.toFixed(1)} device px, bitmap ${i.naturalWidth} px, dpr ${dpr}`);
    }
  }
  // CV-AT-027: three explicit report scopes; the source preflight uses the CURRENT settings, the conversion report keeps the job's
  {
    const it0 = app.queue.find((x) => x.outputPath && x.jobId);
    if (it0) {
      app.selectedId = it0.id;
      app.screen = "convert";
      await sleep(400);
      rec("report-actions", !!q('[data-testid="view-source-preflight"]') && !!q('[data-testid="view-conversion-report"]') && !!q('[data-testid="view-output-preflight"]'), "source preflight / conversion report / output preflight buttons");
      const keepMin = app.settings!.options.minEffectivePpiWarn;
      app.settings!.options.minEffectivePpiWarn = 222;
      await sleep(500);
      q<HTMLButtonElement>('[data-testid="view-source-preflight"]')!.click();
      await until(() => app.screen === "preflight" && !!q('[data-testid="pf-report"]') && !q<HTMLButtonElement>('[data-testid="pf-report"]')!.disabled, 60000, "source preflight run").catch(() => {});
      q<HTMLButtonElement>('[data-testid="pf-report"]')?.click();
      await sleep(800);
      const txt = q('[data-testid="pf-report-view"]')?.textContent ?? "";
      rec("source-preflight-uses-current-settings", /Source preflight report/.test(txt) && /minimum 222 colour/.test(txt) && !/Conversion report/.test(txt), txt.replace(/\s+/g, " ").slice(0, 200));
      rec("source-preflight-wording", /did not generate or assess any output file/.test(txt) && !/no output exists/i.test(txt), "no 'nothing converted / no output exists' wording");
      const names = await Promise.all([["sourcePreflight", "pdf"], ["conversionReport", "md"], ["outputPreflight", "json"], ["diagnostics", "pdf"]].map(([k, e]) => (window as any).__TAURI_INTERNALS__.invoke("report_default_path", { kind: k, doc: "C:\\x\\My Book.pdf", ext: e, dir: "" })));
      rec("report-default-names", names.join(" | ") === "My Book_Source-Preflight.pdf | My Book_Conversion-Report.md | My Book_Output-Preflight.json | CindrixConverter_Diagnostics.pdf", names.join(" | "));
      app.settings!.options.minEffectivePpiWarn = keepMin;
      app.screen = "convert";
      await sleep(400);
      app.reportJobId = it0.jobId!;
      await sleep(1500);
      const rt = q('[data-testid="report"]')?.textContent ?? "";
      rec("conversion-report-is-historical", /historical/.test(q('[data-testid="report-scope"]')?.textContent ?? "") && !/minimum 222/.test(rt), (q('[data-testid="report-scope"]')?.textContent ?? "").slice(0, 120));
      app.reportJobId = null;
      await sleep(300);
    } else rec("report-actions", false, "no converted item with a job id");
  }
  // CV-AT-024 (Remediation 02): an idle preview must not re-render, resize or re-zoom (regular and expanded, single and side by side)
  {
    app.screen = "convert";
    const st = () => ((window as any).__cindrixPreviewStats ??= { renders: 0, scaleChanges: 0 });
    const clickSeg = async (label: string, root = ".tools .seg button") => {
      const b = Array.from(document.querySelectorAll<HTMLButtonElement>(root)).find((x) => x.textContent?.trim() === label);
      if (b && !b.disabled) { b.click(); return true; }
      return false;
    };
    const settle = async (sel: string) => { await sleep(600); await until(() => { const i = q<HTMLImageElement>(sel); return !!i && i.complete && i.naturalWidth > 0 && !(q('[data-testid="render-state"]')?.textContent ?? "").trim(); }, 30000, "settled " + sel).catch(() => {}); };
    for (const view of ["Original", "Converted", "Side by side"]) {
      if (!(await clickSeg(view))) { rec("preview-idle:" + view, false, "view button unavailable"); continue; }
      await settle(".preview img");
      const w0 = q<HTMLImageElement>(".preview img")?.getBoundingClientRect().width ?? 0;
      const a = { ...st() };
      await sleep(4000);
      const b = { ...st() };
      const w1 = q<HTMLImageElement>(".preview img")?.getBoundingClientRect().width ?? 0;
      const quiet = b.renders === a.renders && b.scaleChanges === a.scaleChanges && Math.abs(w1 - w0) < 0.5 && !(q('[data-testid="render-state"]')?.textContent ?? "").trim();
      rec("preview-idle:" + view, quiet, `4 s idle: renders ${a.renders}->${b.renders}, scale changes ${a.scaleChanges}->${b.scaleChanges}, page width ${w0.toFixed(1)}->${w1.toFixed(1)} px`);
    }
    // expanded comparison
    for (const view of ["Original", "Side by side"]) {
      q<HTMLButtonElement>('[data-testid="expand-compare"]')?.click();
      await sleep(600);
      await clickSeg(view, '[data-testid="lightbox"] header .seg button');
      await sleep(800);
      await until(() => !(q('[data-testid="lb-render-state"]')?.textContent ?? "").trim() && !!q('[data-testid="lightbox"] .pg img'), 30000, "expanded settled").catch(() => {});
      const cs = () => ((window as any).__cindrixCompareStats ??= { renders: 0 });
      const wd = () => q<HTMLElement>('[data-testid="lightbox"] .pg')?.getBoundingClientRect().width ?? 0;
      const a = cs().renders, w0 = wd();
      await sleep(4000);
      rec("expanded-idle:" + view, cs().renders === a && Math.abs(wd() - w0) < 0.5 && !(q('[data-testid="lb-render-state"]')?.textContent ?? "").trim(), `4 s idle: renders ${a}->${cs().renders}, page width ${w0.toFixed(1)}->${wd().toFixed(1)} px`);
      q<HTMLButtonElement>('[data-testid="lb-close"]')?.click();
      await sleep(400);
    }
    await clickSeg("Original");
  }
  // CV-AT-012/013: profile limits, modified indication and restore, incompatible selections
  {
    const keepPrinter = app.settings!.printerId;
    const keepOptions = JSON.parse(JSON.stringify(app.settings!.options));
    await setPrinter("kdp-interior");
    await sleep(900);
    const lim = q('[data-testid="ppi-limits"]');
    rec("ppi-limits-panel", !!lim, lim ? "present" : "missing");
    const o = app.settings!.options;
    rec("profile-sets-resolution", o.minEffectivePpiWarn === 300 && o.maxEffectivePpiWarn === 600 && !o.maxEffectivePpiEnforced, `min ${o.minEffectivePpiWarn} max ${o.maxEffectivePpiWarn} enforced ${o.maxEffectivePpiEnforced}`);
    o.minEffectivePpiWarn = 200;
    await sleep(1200);
    rec("profile-modified-shown", !!q('[data-testid="profile-modified"]'), (q('[data-testid="profile-modified"]')?.textContent ?? "").slice(0, 160));
    q<HTMLButtonElement>('[data-testid="restore-profile"]')?.click();
    await sleep(1200);
    rec("profile-restore", app.settings!.options.minEffectivePpiWarn === 300 && !q('[data-testid="profile-modified"]'), `min ${app.settings!.options.minEffectivePpiWarn}`);
    // CV-AT-026 owner sequences: type into the minimum-resolution fields; the section must stay open, keep focus, and commit once
    {
      const typeInto = async (el: HTMLInputElement, text: string) => {
        el.focus();
        el.select();
        let cur = "";
        for (const ch of text) { cur += ch; el.value = cur; el.dispatchEvent(new Event("input", { bubbles: true })); await sleep(120); }
      };
      const dets = () => q<HTMLDetailsElement>('[data-testid="ppi-limits"]')!;
      const sequence = async (printer: string, fieldId: string, text: string, expectKey: "minEffectivePpiWarn" | "minEffectivePpiGray", label: string) => {
        await setPrinter(printer);
        await sleep(900);
        dets().open = true;
        await sleep(300);
        const input = q<HTMLInputElement>("#" + fieldId)!;
        await typeInto(input, text);
        await sleep(1200); // longer than the save/validate/deviation debounce
        const stillOpen = dets().open, focused = document.activeElement === input, mid = (app.settings!.options as any)[expectKey];
        input.blur();
        await sleep(1500);
        const committed = (app.settings!.options as any)[expectKey];
        rec("ppi-typing:" + label, stillOpen && focused && committed === Number(text), `section open while typing ${stillOpen}, field kept focus ${focused}, model while typing ${mid} (not committed until Enter/blur), after blur ${committed}, section open after commit ${dets().open}`);
        rec("ppi-section-persists:" + label, dets().open, `open after commit and deviation refresh: ${dets().open}`);
      };
      await sequence("generic-x4", "mincol", "300", "minEffectivePpiWarn", "generic-x4 minimum colour 150->300");
      rec("generic-modified-lists-minimum", /colour/i.test(q('[data-testid="profile-modified"]')?.textContent ?? "") && /application default/i.test(q('[data-testid="profile-modified"]')?.textContent ?? ""), (q('[data-testid="profile-modified"]')?.textContent ?? "").slice(0, 200));
      q<HTMLButtonElement>('[data-testid="restore-profile"]')?.click();
      await sleep(1200);
      rec("generic-restore-minimum", app.settings!.options.minEffectivePpiWarn === 150 && !q('[data-testid="profile-modified"]'), `min colour ${app.settings!.options.minEffectivePpiWarn}`);
      await sequence("dtrpg-interior-color", "mingray", "400", "minEffectivePpiGray", "dtrpg grayscale 300->400");
      q<HTMLButtonElement>('[data-testid="restore-profile"]')?.click();
      await sleep(1200);
      rec("dtrpg-restore-grayscale", app.settings!.options.minEffectivePpiGray === 300, `gray ${app.settings!.options.minEffectivePpiGray}`);
    }
    await setPrinter("generic-x4");
    await setStandard("pdfA2b");
    await sleep(1200);
    rec("incompatible-profile-detected-before-convert", app.conflicts.some((c) => /does not accept/i.test(c.message)) && !!q('[data-testid="convert"]') && q<HTMLButtonElement>('[data-testid="convert"]')!.disabled, app.conflicts.map((c) => c.message).join(" | ").slice(0, 200));
    await setPrinter("generic-pdf");
    await sleep(900);
    rec("generic-pdf-accepts-pdfa", !app.conflicts.some((c) => /does not accept/i.test(c.message)), app.conflicts.map((c) => c.message).join(" | ").slice(0, 200));
    // leave the settings as they were: later scenarios share the persisted settings
    app.settings!.printerId = keepPrinter;
    app.settings!.options = keepOptions;
    scheduleSave();
    await sleep(500);
  }
  for (const id of ["convert", "preflight", "profiles", "recipes", "icc", "settings", "history"] as const) {
    app.screen = id;
    await sleep(400);
    rec("screen:" + id, (document.querySelector(".main")?.textContent ?? "").length > 40, id);
    // no horizontal page overflow and no control cut off at the right edge (small windows, display scaling)
    const w = window.innerWidth;
    const over = Array.from(document.querySelectorAll<HTMLElement>(".main button, .main input, .main select")).filter((el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.right > w + 1 && !el.closest(".queue, .preview, .page, .content, table, pre, .panel, .centre, [style*='overflow']"); }).length;
    rec("layout:" + id, document.documentElement.scrollWidth <= w + 1 && over === 0, `viewport ${w}x${window.innerHeight}, document width ${document.documentElement.scrollWidth}, controls cut off: ${over}, devicePixelRatio ${window.devicePixelRatio}`);
  }
  // the smallest supported window (900 px wide, see tauri.conf minWidth): emulate it by narrowing the app container
  {
    const root = document.querySelector<HTMLElement>(".app");
    if (root) {
      const old = root.style.width;
      root.style.width = "900px"; root.style.overflow = "hidden";
      for (const id of ["convert", "recipes", "settings"] as const) {
        app.screen = id; await sleep(350);
        const cut = Array.from(document.querySelectorAll<HTMLElement>(".main button, .main select, .main input")).filter((el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.right > 901 && !el.closest(".queue, .preview, .page, .content, table, pre, .panel, .centre, [style*='overflow']"); }).map((el) => el.textContent?.trim().slice(0, 20) || el.getAttribute("aria-label") || el.tagName);
        rec("layout-900px:" + id, root.scrollWidth <= 902 && cut.length === 0, `scrollWidth ${root.scrollWidth}, cut off: ${cut.join(", ") || "none"} (emulated)`);
      }
      root.style.width = old; root.style.overflow = "";
    }
  }
  // CV-AT-004/010: the footer, status line and the problems banner stay fully visible at the supported window sizes
  {
    const root = document.querySelector<HTMLElement>(".app");
    const keepDir = app.settings!.outputDir;
    if (root) {
      app.screen = "convert";
      app.settings!.outputDir = ""; // produces the "conversion is disabled" problems banner
      const [oldW, oldH] = [root.style.width, root.style.height];
      for (const [w, h] of [[900, 600], [1024, 768], [1280, 720]]) {
        root.style.width = w + "px"; root.style.height = h + "px"; root.style.overflow = "hidden";
        await sleep(500);
        const rb = root.getBoundingClientRect().bottom;
        const probs = ['[data-testid="status"]', ".footer", '[data-testid="config-issues"]', '[data-testid="convert"]'].map((sel) => {
          const el = q<HTMLElement>(sel);
          if (!el) return `${sel}: missing`;
          const r = el.getBoundingClientRect();
          return r.bottom > rb + 1 || r.top < 0 || el.scrollHeight > el.clientHeight + 1 && getComputedStyle(el).overflowY === "hidden" ? `${sel}: clipped (bottom ${r.bottom.toFixed(0)} of ${rb.toFixed(0)})` : "";
        }).filter(Boolean);
        rec(`footer-visible-${w}x${h}`, probs.length === 0, probs.join("; ") || `footer, status, problems banner and Convert button fully inside ${w}x${h}`);
      }
      root.style.width = oldW; root.style.height = oldH; root.style.overflow = "";
      app.settings!.outputDir = keepDir;
      await sleep(300);
    }
  }
  app.screen = "settings";
  await sleep(300);
  const stx = document.querySelector(".main")?.textContent ?? "";
  rec("settings-validator-text-current", !/why veraPDF is not bundled/i.test(stx) && /bundles veraPDF/i.test(stx), "obsolete 'not bundled' text removed");
  rec("settings-engine-card", (q('[data-testid="engine-card"]')?.textContent ?? "").includes("Ghostscript"), (q('[data-testid="engine-card"]')?.textContent ?? "").slice(0, 200));
  app.screen = "convert";
  await sleep(500);
}

// ---------------------------------------------------------------- batch: per-file settings, duplicate, frozen snapshot (Package I)
async function scBatch(spec: Spec, rec: Rec) {
  await addPaths([spec.inputs![0]]);
  await until(() => app.queue.length === 1, 15000, "queue");
  await setupOut(spec);
  const first = app.queue[0];
  app.selectedId = first.id;
  await sleep(200);
  q<HTMLButtonElement>('[data-testid="use-own"]')?.click();
  await sleep(200);
  rec("own-settings-created", !!first.override && !!q('[data-testid="use-global"]'), first.override ? "override present" : "missing");
  // edit the file's own settings: plain PDF, colours untouched
  const own = first.override!;
  own.standard = "pdf"; own.colorMode = "preserve";
  await sleep(200);
  rec("global-untouched-by-own-edit", app.settings!.options.standard !== "pdf", String(app.settings!.options.standard));
  q<HTMLButtonElement>('[aria-label^="Duplicate "]')?.click();
  await sleep(300);
  rec("duplicate-queued", app.queue.length === 2 && app.queue[1].duplicateOf === first.id && !!app.queue[1].override, app.queue.map((x) => x.id + (x.duplicateOf ? "(dup)" : "")).join(", "));
  const dup = app.queue[1];
  q<HTMLButtonElement>('[data-testid="use-global"]')?.click();   // the duplicate goes back to the global settings
  await sleep(200);
  rec("duplicate-uses-global", !dup.override, dup.override ? "still own" : "global");
  const globalStd = app.settings!.options.standard;
  await sleep(200);
  await clickConvert();
  // change the global settings while the jobs are starting: a started job must keep its own frozen options
  await sleep(150);
  app.settings!.options.standard = "pdfA2b";
  await waitAll(240000);
  await until(() => app.queue.every((x) => !!x.report), 20000, "reports").catch(() => {});
  const a = app.queue[0].report, b = app.queue[1].report;
  rec("job1-own-snapshot", a?.options.standard === "pdf" && a?.options.colorMode === "preserve", `${a?.options.standard}/${a?.options.colorMode}`);
  rec("job2-global-snapshot", b?.options.standard === globalStd, `${b?.options.standard} (global at start: ${globalStd})`);
  rec("later-edit-not-applied", a?.options.standard !== "pdfA2b" && b?.options.standard !== "pdfA2b", "in-flight options unchanged by a later global edit");
  const names = app.queue.map((x) => (x.outputPath ?? "").split(/[\\/]/).pop());
  rec("outputs-distinct", names.every(Boolean) && new Set(names).size === 2, names.join(" | "));
  rec("own-settings-chip", !!document.querySelector(".qcard .chip.warn"), "own settings badge shown");
}

// ---------------------------------------------------------------- recipes (Package K)
async function scRecipes(spec: Spec, rec: Rec) {
  await addPaths([spec.inputs![0]]);
  await until(() => app.queue.length === 1, 15000, "queue");
  await setupOut(spec);
  const names = ["Cindrix Premium Print", "Cindrix Standard Print", "Cindrix Digital Edition", "Cindrix Grayscale Edition", "Cindrix Proof Copy", "Cindrix Archival Master"];
  await refreshRecipes();
  const builtin = app.recipes.filter((r) => r.builtin);
  rec("starter-recipes", names.every((n) => builtin.some((r) => r.name === n)) && builtin.every((r) => !r.problems?.length), builtin.map((r) => r.name + (r.problems?.length ? " !" + r.problems.join(";") : "")).join(", "));
  app.screen = "recipes";
  await sleep(400);
  rec("recipes-screen", !!q('[data-testid="recipe-list"]'), "rendered");
  // save the global settings as a recipe through the UI
  const name = q<HTMLInputElement>('[data-testid="recipe-name"]')!;
  name.value = "Selftest recipe"; name.dispatchEvent(new Event("input", { bubbles: true }));
  await sleep(100);
  q<HTMLButtonElement>('[data-testid="recipe-save-current"]')?.click();
  await until(() => app.recipes.some((r) => r.name === "Selftest recipe"), 5000, "saved").catch(() => {});
  const mine = app.recipes.find((r) => r.name === "Selftest recipe");
  rec("recipe-saved", !!mine && !mine.builtin, mine?.id ?? "missing");
  // persisted as JSON: reload from the backend
  await refreshRecipes();
  rec("recipe-persisted", app.recipes.some((r) => r.name === "Selftest recipe"), "present after reload");
  // starter recipes are read-only; duplicates are not; a clashing name is refused
  let ro = false; try { await api.saveRecipe({ ...builtin[0], name: "x" }); } catch { ro = true; }
  rec("starter-read-only", ro, "saving over a starter is refused");
  let clash = false; try { await api.saveRecipe({ ...mine!, id: "", name: "selftest RECIPE" }); } catch { clash = true; }
  rec("name-clash-refused", clash, "duplicate name refused");
  // export / import never overwrites
  const file = spec.outDir + "/recipe-export.json";
  await api.exportRecipe(mine!.id, file);
  const imp = await api.importRecipe(file);
  await refreshRecipes();
  rec("recipe-import", imp.id !== mine!.id && imp.name !== mine!.name && !imp.builtin && app.recipes.length >= 8, `${imp.name} (${imp.id})`);
  await api.deleteRecipe(imp.id);
  let delBuiltin = false; try { await api.deleteRecipe(builtin[0].id); } catch { delBuiltin = true; }
  rec("delete-rules", delBuiltin, "starter cannot be deleted; imported copy deleted");
  // default recipe applies to files added afterwards
  const std = app.recipes.find((r) => r.name === "Cindrix Standard Print")!;
  await api.setDefaultRecipe(std.id);
  await refreshRecipes();
  // apply the starter to the queued file through the UI and convert with it
  app.screen = "convert";
  await sleep(400);
  const sel = q<HTMLSelectElement>('[data-testid="recipe-select"]');
  if (sel) { sel.value = std.id; sel.dispatchEvent(new Event("change", { bubbles: true })); }
  await sleep(300);
  const it = app.queue[0];
  rec("recipe-applied-to-file", it.recipeName === "Cindrix Standard Print" && it.override?.standard === "pdfX1a", `${it.recipeName} ${it.override?.standard}`);
  await clickConvert();
  await waitAll(240000);
  await until(() => !!app.queue[0].report, 20000, "report").catch(() => {});
  const r = app.queue[0].report;
  rec("recipe-job-snapshot", r?.options.standard === "pdfX1a" && r?.options.compression.preset === "printQuality" && r?.options.colorMode === "cmyk", `${r?.options.standard}/${r?.options.compression.preset}/${r?.options.colorMode}`);
  // the fixture's rich-black areas exceed 300% ink: the recipe's ink check must reject it (a real decision), or the job succeeds
  const first = app.queue[0];
  rec("recipe-job-decided-by-checks", ["succeeded", "warning"].includes(first.state) || (first.state === "failed" && first.message.includes("Total area coverage") && !first.outputPath), `${first.state} ${first.message.slice(0, 120)}`);
  // a recipe without an ink limit publishes the same file
  const proof = app.recipes.find((x) => x.name === "Cindrix Proof Copy")!;
  const sel2 = q<HTMLSelectElement>('[data-testid="recipe-select"]');
  if (sel2) { sel2.value = proof.id; sel2.dispatchEvent(new Event("change", { bubbles: true })); }
  await sleep(300);
  await clickConvert();
  await waitAll(240000);
  await until(() => app.queue[0].report?.options.compression.preset === "screenProof", 20000, "report 2").catch(() => {});
  const r2 = app.queue[0].report;
  rec("recipe-job-result", ["succeeded", "warning"].includes(app.queue[0].state) && r2?.options.standard === "pdf" && r2?.options.compression.preset === "screenProof", `${app.queue[0].state} ${r2?.options.standard}/${r2?.options.compression.preset} ${app.queue[0].message.slice(0, 100)}`);
  // default recipe: a file added later gets it
  await api.setDefaultRecipe(std.id);
  await refreshRecipes();
  await addPaths([spec.inputs![0].replace("geometry_alternating", "images")]);
  await until(() => app.queue.length === 2, 10000, "second file").catch(() => {});
  rec("default-recipe-on-new-file", app.queue[1]?.recipeName === "Cindrix Standard Print", String(app.queue[1]?.recipeName));
  await api.setDefaultRecipe(null);
  await api.deleteRecipe(mine!.id);
}

// ---------------------------------------------------------------- settings, backup, restore, reset (Package M)
async function scMaintenance(spec: Spec, rec: Rec) {
  app.screen = "settings";
  await sleep(800);
  const txt = (id: string) => q(`[data-testid="${id}"]`)?.textContent ?? "";
  rec("build-commit-shown", /^[0-9a-f]{7,40}$/.test(txt("build-commit").trim()) || txt("build-commit").trim() === "unknown", txt("build-commit"));
  rec("validator-status-shown", txt("validator-status").length > 5, txt("validator-status").slice(0, 100));
  rec("inventory-shown", /ICC profiles: \d+/.test(txt("library-inventory")) && /recipes: \d+/.test(txt("library-inventory")), txt("library-inventory").slice(0, 140));
  rec("portable-check-shown", txt("portable-check").length > 10, txt("portable-check").slice(0, 100));
  const d = await api.diagnostics(true);
  rec("diagnostics", d.markdown.includes("diagnostic report") && d.markdown.includes("Ghostscript") && !d.markdown.includes(".pdf"), d.markdown.split("\n").slice(0, 3).join(" "));
  // backup, then restore over existing data: refused until authorised, then restored with the old data kept
  const bdir = await api.backupData(spec.outDir!);
  const plan = await api.restorePreview(bdir);
  rec("backup-verified", plan.files >= 2 && plan.willOverwrite.includes("settings.json"), `${plan.files} files; would replace ${plan.willOverwrite.join(", ")}`);
  let refused = false; try { await api.restoreData(bdir, false); } catch (x) { refused = String(x).includes("Nothing was changed"); }
  rec("restore-needs-authorisation", refused, "refused without confirmation");
  const rr = await api.restoreData(bdir, true);
  rec("restore-keeps-previous", rr.restored === plan.files && !!rr.previousDataCopy, rr.previousDataCopy ?? "none");
  const moved = await api.resetSettings("history");
  rec("reset-history", Array.isArray(moved), JSON.stringify(moved));
  const f = await api.portableCheck();
  rec("portable-check-runs", Array.isArray(f), f.map((x) => x.id).join(",") || "no findings");
  await loadAll();
  rec("reloaded-after-restore", !!app.settings && app.icc.length >= 1, `${app.icc.length} ICC profiles (a bare exe copy has no bundled resources; the imported profile must survive)`);
}

// ---------------------------------------------------------------- missing engine
async function scMissing(spec: Spec, rec: Rec) {
  rec("engine-reported-missing", app.engine?.ok === false, app.engine?.error ?? "engine unexpectedly ok");
  await sleep(300);
  const banner = q('[data-testid="engine-error"]');
  rec("banner-shown", !!banner, banner?.textContent ?? "no banner");
  await addPaths(spec.inputs!);
  await until(() => app.queue.length === spec.inputs!.length, 15000, "queue");
  await setupOut(spec);
  await sleep(300);
  const btn = q<HTMLButtonElement>('[data-testid="convert"]');
  rec("convert-disabled", !!btn && btn.disabled, btn ? `disabled=${btn.disabled}` : "no button");
  // preflight of an existing file (no engine needed unless ink is measured)
  try {
    const r = await api.preflight(spec.inputs![0], JSON.parse(JSON.stringify(app.settings!.options)), app.settings!.printerId, "file", false);
    rec("preflight-without-engine", r.checks.length > 5, `${r.checks.length} checks, readiness ${r.readiness}`);
  } catch (e) { rec("preflight-without-engine", false, String(e)); }
  // starting a batch directly must be refused by the backend, not just by the disabled button
  try {
    await api.startBatch({ items: [{ id: "x", path: spec.inputs![0], printerId: null }], options: JSON.parse(JSON.stringify(app.settings!.options)), outputDir: spec.outDir, naming: "suffix", suffix: "_c", collision: "number", overwriteApproved: false, concurrency: 1 });
    rec("backend-refuses-start", false, "start_batch succeeded without an engine");
  } catch (e) { rec("backend-refuses-start", true, String(e)); }
  // recovery through the custom engine folder (browse path)
  if (spec.gsPath) {
    app.settings!.gsCustomPath = spec.gsPath;
    scheduleSave();
    await sleep(900);
    await refreshEngine();
    await sleep(300);
    rec("custom-engine-folder-recovers", app.engine?.ok === true && !q('[data-testid="engine-error"]'), app.engine?.ok ? `${app.engine.engine!.origin} ${app.engine.engine!.exe}` : String(app.engine?.error));
  }
}

// ---------------------------------------------------------------- behaviours
async function scBehaviors(spec: Spec, rec: Rec, extra: Record<string, unknown>) {
  const src = spec.inputs![0];
  const shaBefore = await api.fileSha256(src);
  await addPaths([src]);
  await until(() => app.queue.length === 1, 15000, "queue");
  await setupOut(spec);
  const it = app.queue[0];
  const run1 = async (label: string) => {
    it.state = "queued"; it.checked = true;
    await sleep(100);
    await clickConvert();
    await until(() => done(it), 120000, label);
  };
  app.settings!.collision = "number";
  await run1("first conversion");
  let files = await listOut(spec.outDir!);
  rec("collision-first-output", files.length === 1 && (it.state as string) !== "failed", files.join(", "));
  await run1("second conversion");
  files = await listOut(spec.outDir!);
  rec("collision-number", files.length === 2 && new Set(files).size === 2, `${files.join(", ")} (state ${it.state})`);
  app.settings!.collision = "fail";
  await run1("collision fail");
  const after = await listOut(spec.outDir!);
  rec("collision-fail", (it.state as string) === "failed" && after.length === 2, `${it.state}: ${it.message}`);
  app.settings!.collision = "overwrite";
  it.state = "queued";
  await sleep(100);
  await clickConvert();
  await until(() => !!q('[role="alertdialog"]'), 5000, "overwrite confirmation").catch(() => {});
  rec("overwrite-asks-first", !!q('[role="alertdialog"]') && (it.state as string) === "queued", "confirmation dialog shown, nothing started yet");
  btnByText("Cancel", q('[role="alertdialog"]') ?? document)?.click();
  await sleep(500);
  rec("overwrite-cancel-keeps-queue", !q('[role="alertdialog"]') && (it.state as string) === "queued" && (await listOut(spec.outDir!)).length === 2, "declining starts nothing");
  await clickConvert();
  await until(() => !!q('[role="alertdialog"]'), 5000, "overwrite confirmation 2").catch(() => {});
  btnByText("Overwrite", q('[role="alertdialog"]') ?? document)?.click();
  await until(() => done(it), 120000, "overwrite conversion");
  files = await listOut(spec.outDir!);
  rec("overwrite-approved", (it.state as string) !== "failed" && files.length === 2, `${it.state}; files ${files.join(", ")}`);
  app.settings!.collision = "number";
  // output directory errors
  for (const [label, dir] of [["output-dir-is-a-file", spec.fileAsDir], ["output-dir-unwritable", spec.badDir]] as const) {
    if (!dir) continue;
    app.settings!.outputDir = dir;
    await until(() => app.conflicts.length === 0, 5000, "validation").catch(() => {});
    await run1(label);
    rec(label, (it.state as string) === "failed" && !it.outputPath, `${it.state}: ${it.message}`);
  }
  app.settings!.outputDir = spec.outDir!;
  // source preservation after everything above
  const shaAfter = await api.fileSha256(src);
  rec("source-unchanged", shaBefore === shaAfter, `${shaBefore.slice(0, 16)} -> ${shaAfter.slice(0, 16)}`);
  // open output folder (Explorer); the CI step verifies a window appeared
  { const win = app.info!.platform.toLowerCase().includes("windows"); try { await api.openPath(spec.outDir!, false); rec("open-output-folder-call", true, "explorer launched"); } catch (e) { rec("open-output-folder-call", !win, String(e) + (win ? "" : " (no file manager on this headless Linux)")); } }
  // history screen lists the conversions and exposes Report/Open actions
  app.screen = "history";
  await sleep(800);
  const rows = document.querySelectorAll('[data-testid="history"] tbody tr').length;
  rec("history-rows", rows >= 3, `${rows} rows`);
  {
    const showBtn0 = [...document.querySelectorAll('[data-testid="history"] button')].find((b) => b.textContent?.trim() === "Show") as HTMLElement | undefined;
    extra.showTarget = showBtn0?.closest("tr")?.getAttribute("data-output") ?? "";
  }
  const showRow = [...document.querySelectorAll('[data-testid="history"] tbody tr')].find((r) => r.getAttribute("data-output") === extra.showTarget) ?? q('[data-testid="history"]') ?? document;
  const repBtn = btnByText("Report", showRow as ParentNode);
  repBtn?.click();
  await until(() => (q('[data-testid="report"]')?.textContent ?? "").includes("Source:"), 10000, "report modal").catch(() => {});
  rec("report-modal", (q('[data-testid="report"]')?.textContent ?? "").includes("unchanged: yes"), (q('[data-testid="report"]')?.textContent ?? "").slice(0, 160));
  app.reportJobId = null;
  app.screen = "convert";
  // cancellation of a long job + temp cleanup (CI compares the temp folder before/after)
  if (spec.book) {
    app.queue.length = 0;
    app.selectedId = null;
    await addPaths([spec.book]);
    await until(() => app.queue.length === 1, 30000, "book queued");
    const b = app.queue[0];
    await sleep(200);
    await clickConvert();
    await until(() => b.state === "converting" && b.page > 2, 120000, "book converting");
    const cancelBtn = q<HTMLButtonElement>(`[aria-label^="Cancel "]`);
    rec("cancel-button-visible", !!cancelBtn, "per-file cancel while converting");
    const t0 = Date.now();
    cancelBtn?.click();
    await until(() => done(b), 60000, "cancel");
    rec("cancel-effective", b.state === "canceled", `${b.state} after ${Date.now() - t0} ms: ${b.message}`);
    await sleep(1500);
    const outs = await listOut(spec.outDir!);
    rec("cancel-no-output", !outs.some((n) => n.startsWith("book")), outs.join(", "));
    // retry after cancel works and can be cancelled again via the batch button
    await clickConvert();
    await until(() => b.state === "converting" && b.page > 1, 120000, "retry converting");
    btnByText("Cancel all")?.click();
    await until(() => done(b), 60000, "cancel all");
    rec("cancel-all", b.state === "canceled", b.state);
  }
  // History "Show" is exercised LAST so that later file activity in the folder cannot disturb the Explorer selection;
  // the CI step then inspects the real Explorer window for the exact selected file.
  {
    app.screen = "history";
    await sleep(800);
    const showBtn = [...document.querySelectorAll('[data-testid="history"] tbody tr')].find((r) => r.getAttribute("data-output") === extra.showTarget)?.querySelectorAll("button") ;
    const btn = showBtn ? ([...showBtn].find((x) => x.textContent?.trim() === "Show") as HTMLElement | undefined) : undefined;
    btn?.click();
    await sleep(3000);
    rec("history-show-clicked", !!btn && !!extra.showTarget, String(extra.showTarget));
    app.screen = "convert";
  }
}

// ---------------------------------------------------------------- overlay vs rendered pixels
async function scOverlay(spec: Spec, rec: Rec) {
  await addPaths([spec.mixed!]);
  await until(() => app.queue.length === 1, 15000, "queue");
  app.selectedId = app.queue[0].id;
  await sleep(300);
  const pages = [1, 2, 3, 4, 6];
  const nextBtn = () => q<HTMLButtonElement>('[aria-label="Next page"]')!;
  const prevBtn = () => q<HTMLButtonElement>('[aria-label="Previous page"]')!;
  while (!prevBtn().disabled) prevBtn().click(), await sleep(30);
  let prevSrc = "";
  for (let p = 1; p <= 6; p++) {
    if (pages.includes(p)) {
      // the image must be the NEW page's render, not the previous page still on screen
      await until(() => { const i = q<HTMLImageElement>(".preview img"); return !!i && i.complete && i.naturalWidth > 0 && i.src !== prevSrc && !!q(".preview .ov.trim"); }, 30000, "page " + p).catch(() => {});
      prevSrc = q<HTMLImageElement>(".preview img")?.src ?? prevSrc;
      await sleep(250);
      const img = q<HTMLImageElement>(".preview img")!;
      const c = document.createElement("canvas");
      c.width = img.naturalWidth; c.height = img.naturalHeight;
      const g = c.getContext("2d")!;
      g.drawImage(img, 0, 0);
      const d = g.getImageData(0, 0, c.width, c.height).data;
      let x0 = c.width, y0 = c.height, x1 = -1, y1 = -1;
      for (let y = 0; y < c.height; y++) for (let x = 0; x < c.width; x++) {
        const i = (y * c.width + x) * 4;
        if (d[i + 2] > 200 && d[i] < 60 && d[i + 1] < 60) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; }
      }
      const ov = q<HTMLElement>(".preview .ov.trim");
      const num = (s: string) => parseFloat(s);
      const exp = { l: (x0 / c.width) * 100, t: (y0 / c.height) * 100, w: ((x1 - x0 + 1) / c.width) * 100, h: ((y1 - y0 + 1) / c.height) * 100 };
      const got = { l: num(ov!.style.left), t: num(ov!.style.top), w: num(ov!.style.width), h: num(ov!.style.height) };
      const tol = 1.2;
      const okb = Math.abs(exp.l - got.l) < tol && Math.abs(exp.t - got.t) < tol && Math.abs(exp.w - got.w) < tol && Math.abs(exp.h - got.h) < tol;
      rec(`overlay-page-${p}`, okb && x1 > 0, `blue content ${JSON.stringify(exp, (_, v) => (typeof v === "number" ? +v.toFixed(2) : v))} vs overlay ${JSON.stringify(got, (_, v) => (typeof v === "number" ? +v.toFixed(2) : v))} image ${c.width}x${c.height}`);
    }
    if (!nextBtn().disabled) { nextBtn().click(); await sleep(300); }
  }
}

// ---------------------------------------------------------------- book workload + responsiveness
async function scBook(spec: Spec, rec: Rec, extra: Record<string, unknown>) {
  await addPaths([spec.book!]);
  await until(() => app.queue.length === 1, 60000, "queue");
  await setupOut(spec);
  const it = app.queue[0];
  // event-loop lag and UI round-trip probes while the engine runs
  let last = performance.now(), maxLag = 0, ticks = 0;
  const timer = setInterval(() => { const n = performance.now(); maxLag = Math.max(maxLag, n - last - 50); last = n; ticks++; }, 50);
  const nav: number[] = [];
  const t0 = performance.now();
  await clickConvert();
  while (!done(it) && performance.now() - t0 < 900000) {
    await sleep(2000);
    if (isBusy(it)) {
      const s = performance.now();
      app.screen = app.screen === "convert" ? "settings" : "convert";
      await until(() => !!q(app.screen === "settings" ? '[data-testid="engine-card"]' : '[data-testid="queue"]'), 5000, "screen switch").catch(() => {});
      nav.push(performance.now() - s);
    }
  }
  clearInterval(timer);
  app.screen = "convert";
  const wall = performance.now() - t0;
  rec("book-converted", it.state === "succeeded" || it.state === "warning", `${it.state} ${it.readiness ?? ""} ${it.message}`);
  extra.responsiveness = { maxEventLoopLagMs: Math.round(maxLag), ticks, screenSwitchMs: nav.map((n) => Math.round(n)), wallMs: Math.round(wall) };
  rec("ui-responsive-during-conversion", maxLag < 1000 && nav.length > 0 && Math.max(...nav) < 2000, JSON.stringify(extra.responsiveness));
  if (it.jobId) {
    const r = await api.report(it.jobId);
    extra.report = {
      status: r.status, readiness: r.readiness, elapsedMs: r.elapsedMs, phaseMs: r.phaseMs, sourceUnchanged: r.sourceUnchanged,
      geometryRemaining: r.geometryRemaining.length, geometryRepairs: r.geometryRepairs.length,
      sourcePages: r.sourceInspection?.pageCount, outputPages: r.outputInspection?.pageCount,
      sourceBytes: r.sourceSize, outputBytes: r.outputSize, inkMax: r.ink?.maxTac, outputPath: r.outputPath,
      checks: r.outputChecks.map((c) => `${c.id}:${c.status}`),
    };
    rec("book-report", r.sourceUnchanged && r.geometryRemaining.length === 0 && r.sourceInspection?.pageCount === r.outputInspection?.pageCount, JSON.stringify(extra.report).slice(0, 400));
  }
}

// ---------------------------------------------------------------- persistence
async function scPersistWrite(spec: Spec, rec: Rec) {
  const s = app.settings!;
  s.suffix = spec.expect!.suffix!;
  s.concurrency = spec.expect!.concurrency!;
  s.outputDir = spec.expect!.outputDir!;
  setStandard("pdfX3");
  s.options.tacLimit = spec.expect!.tac ?? null;
  scheduleSave();
  await sleep(1500);
  rec("settings-written", true, `suffix=${s.suffix} concurrency=${s.concurrency} standard=${s.options.standard} tac=${s.options.tacLimit}`);
}
async function scPersistCheck(spec: Spec, rec: Rec) {
  const s = app.settings!, e = spec.expect!;
  rec("persist-suffix", s.suffix === e.suffix, s.suffix);
  rec("persist-concurrency", s.concurrency === e.concurrency, String(s.concurrency));
  rec("persist-output-dir", s.outputDir === e.outputDir, s.outputDir);
  rec("persist-standard", s.options.standard === "pdfX3", s.options.standard);
  rec("persist-tac", s.options.tacLimit === (e.tac ?? null), String(s.options.tacLimit));
  rec("persist-no-startup-warning", app.startupWarnings.length === 0, app.startupWarnings.join(" | "));
}

// ---------------------------------------------------------------- native drag and drop (an external OLE drag is performed by the CI script)
async function scDrag(spec: Spec, rec: Rec) {
  await until(() => app.queue.length >= (spec.inputs?.length ?? 1), 90000, "files dropped by the external drag").catch((e) => rec("drop-wait", false, String(e)));
  rec("dragdrop-queued", app.queue.length >= (spec.inputs?.length ?? 1), app.queue.map((q) => q.name).join(", "));
}
