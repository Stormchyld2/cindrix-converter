import { fograMismatch } from "./printcondition";
import { api, applyPreset, onDone, onProgress } from "./api";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type * as T from "./types";
import { baseName } from "./format";

export type Screen = "convert" | "preflight" | "profiles" | "recipes" | "icc" | "settings" | "history";
export type ItemState = "queued" | "inspecting" | "converting" | "validating" | "analyzing" | "publishing" | "succeeded" | "warning" | "failed" | "canceled";

export interface QueueItem {
  id: string;
  path: string;
  name: string;
  size: number;
  pages: number | null;
  error: string | null;
  checked: boolean;
  state: ItemState;
  page: number;
  total: number;
  message: string;
  jobId?: string;
  outputPath?: string | null;
  outputSize?: number | null;
  elapsedMs?: number;
  readiness?: T.Readiness;
  counts?: { pass: number; fail: number; warn: number; unknown: number };
  printerId?: string | null;
  /** Settings used for this file only (a copy of the global settings when the owner chose "own settings"). */
  override?: T.Options | null;
  /** Set on a duplicate: the queue entry it was copied from. */
  duplicateOf?: string;
  /** Recipe applied to this file (its options are copied into `override`). */
  recipeId?: string | null;
  recipeName?: string | null;
  /** Current source findings against the settings in force when they were measured. */
  preflight?: T.PreflightResult;
  preflightKey?: string;
  /** Full report of the last finished conversion: original source findings, applied corrections and output findings. */
  report?: T.Report;
  /** Settings fingerprint the report was produced with (so a later change is visibly "different settings"). */
  reportKey?: string;
}

export interface Toast {
  id: number;
  kind: "info" | "warn" | "error";
  text: string;
}

const emptyOptions = (): T.Options => ({} as T.Options);

export const app = $state({
  ready: false,
  screen: "convert" as Screen,
  info: null as T.AppInfo | null,
  engine: null as T.EngineStatus | null,
  settings: null as T.Settings | null,
  presets: [] as T.PrinterProfile[],
  icc: [] as T.IccRef[],
  iccReport: null as T.IccSyncReport | null,
  recipes: [] as T.Recipe[],
  defaultRecipeId: null as string | null,
  queue: [] as QueueItem[],
  selectedId: null as string | null,
  running: false,
  conflicts: [] as T.Conflict[],
  toasts: [] as Toast[],
  reportJobId: null as string | null,
  preflightTarget: null as { path: string; mode: "source" | "file" } | null,
  startupWarnings: [] as string[],
  dragOver: false,
  lightboxBack: null as { page: number; view: "original" | "converted" | "side" } | null,
  lightbox: null as { page: number; view: "original" | "converted" | "side" } | null,
});

let nextId = 1;
let toastId = 1;
let saveTimer: ReturnType<typeof setTimeout> | undefined;

export function toast(kind: Toast["kind"], text: string, ttl = 7000) {
  const id = toastId++;
  app.toasts.push({ id, kind, text });
  if (ttl > 0) setTimeout(() => dismissToast(id), ttl);
}
export function dismissToast(id: number) {
  const i = app.toasts.findIndex((t) => t.id === id);
  if (i >= 0) app.toasts.splice(i, 1);
}
export const errText = (e: unknown) => (typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e));

/** Fingerprint of everything that changes preflight/conversion results for one queue item. */
export function settingsKey(it?: QueueItem | null): string {
  const s = app.settings;
  if (!s) return "";
  return JSON.stringify([$state.snapshot(it?.override ?? s.options), it?.printerId ?? s.printerId]);
}

/** The options that apply to one queue item: its own settings when it has them, otherwise the global ones. */
export function effectiveOptions(it?: QueueItem | null): T.Options {
  return (it?.override ?? app.settings?.options ?? emptyOptions()) as T.Options;
}
/** Give the file its own copy of the current settings (edited independently of the global ones). */
export function useOwnSettings(it: QueueItem) {
  if (!app.settings || isBusy(it)) return;
  it.override = structuredClone($state.snapshot(app.settings.options)) as T.Options;
  revalidate();
}
export function useGlobalSettings(it: QueueItem) {
  it.override = null;
  it.recipeId = null;
  it.recipeName = null;
  revalidate();
}
/** Queue the same file again so it can be converted with different settings; the original entry is untouched. */
export function duplicateItem(it: QueueItem) {
  if (!app.settings) return;
  const copy: QueueItem = {
    ...structuredClone($state.snapshot(it)) as QueueItem,
    id: `q${nextId++}`,
    state: "queued",
    page: 0,
    message: "",
    jobId: undefined,
    outputPath: undefined,
    outputSize: undefined,
    elapsedMs: undefined,
    readiness: undefined,
    counts: undefined,
    report: undefined,
    reportKey: undefined,
    preflight: undefined,
    checked: true,
    duplicateOf: it.id,
    override: structuredClone($state.snapshot(it.override ?? app.settings.options)) as T.Options,
  };
  const i = app.queue.findIndex((q) => q.id === it.id);
  app.queue.splice(i + 1, 0, copy);
  app.selectedId = copy.id;
  revalidate();
}
export const preflightStale = (it?: QueueItem | null) => !!it?.preflight && it.preflightKey !== settingsKey(it);

export interface ConfigIssue {
  message: string;
  /** where the owner can fix it */
  fix?: { label: string; screen?: Screen; focus?: string };
}
/** Everything that makes starting a conversion pointless, found BEFORE Ghostscript is launched (A06). */
export function configIssues(): ConfigIssue[] {
  const s = app.settings;
  const out: ConfigIssue[] = [];
  if (!s) return out;
  if (app.engine && !app.engine.ok) out.push({ message: `Ghostscript engine unavailable: ${app.engine.error ?? "not found"}.`, fix: { label: "Open Settings → Engine", screen: "settings" } });
  if (!s.outputDir.trim()) out.push({ message: "No output folder chosen.", fix: { label: "Choose output folder", focus: "outdir" } });
  if (s.naming === "suffix" && !s.suffix.trim()) out.push({ message: "File naming is set to add a suffix, but the suffix is empty.", fix: { label: "Enter a suffix", focus: "suffix" } });
  for (const c of app.conflicts) {
    const icc = /icc|profile|output intent/i.test(c.field + " " + c.message);
    out.push({ message: c.message, fix: icc ? { label: "Open ICC & Color", screen: "icc" } : { label: "Review conversion settings", focus: "std" } });
  }
  return out;
}

/** Non-blocking warnings: manual choices that differ from what the selected printer profile documents (C05). */
export function configWarnings(): string[] {
  const s = app.settings;
  if (!s) return [];
  const out: string[] = [];
  const it = selected();
  const prn = app.presets.find((p) => p.id === (it?.override ? (it.printerId ?? s.printerId) : s.printerId));
  const icc = opts().icc;
  const hint = prn?.iccHint ?? "";
  if (prn && icc && hint) {
    const exact = fograMismatch(hint, `${icc.meta?.name ?? ""} ${icc.description} ${icc.meta?.printingCondition ?? ""}`);
    if (exact) out.push(`${prn.name}: ${exact} Confirm this choice with the printer.`);
    const keys = ["GRACoL", "SWOP", "CRPC", "sRGB"].filter((k) => hint.toLowerCase().includes(k.toLowerCase()));
    const sel = `${icc.meta?.name ?? ""} ${icc.description} ${icc.meta?.printingCondition ?? ""}`.toLowerCase();
    if (keys.length && !keys.some((k) => sel.includes(k.toLowerCase()))) {
      out.push(`${prn.name} names “${hint}”, but the selected ICC profile is “${icc.meta?.name || icc.description}”. The app does not substitute a printing condition silently: confirm this choice with the printer.`);
    }
  }
  return out;
}

export function openPreflight(path: string, mode: "source" | "file") {
  app.preflightTarget = { path, mode };
  app.screen = "preflight";
}

export function selected(): QueueItem | undefined {
  return app.queue.find((q) => q.id === app.selectedId);
}
export function opts(): T.Options {
  return effectiveOptions(selected());
}
/** Replace the options being edited (the selected file's own settings, or the global ones). */
export function setOptions(o: T.Options) {
  const it = selected();
  if (it?.override) it.override = o;
  else if (app.settings) app.settings.options = o;
}

export async function refreshEngine() {
  app.engine = await api.engineStatus();
}
export async function refreshIcc() {
  app.icc = await api.iccList();
  app.iccReport = await api.iccBundleReport();
}
const sortIcc = (a: T.IccRef, b: T.IccRef) => Number(!!b.meta?.essential) - Number(!!a.meta?.essential) || (a.meta?.origin === "bundled" ? 0 : 1) - (b.meta?.origin === "bundled" ? 0 : 1);
export async function refreshRecipes() {
  const l = await api.listRecipes();
  app.recipes = l.recipes;
  app.defaultRecipeId = l.defaultId;
}
/** Give files the recipe's settings (a frozen copy: later recipe edits do not change files already set up). */
export function applyRecipe(items: QueueItem[], r: T.Recipe): number {
  if (r.problems?.length) {
    toast("error", `${r.name} cannot be used here: ${r.problems.join(" ")}`, 12000);
    return 0;
  }
  let n = 0;
  for (const it of items) {
    if (isBusy(it) || it.error) continue;
    it.override = structuredClone($state.snapshot(r.options)) as T.Options;
    if (r.printerId) it.printerId = r.printerId;
    it.recipeId = r.id;
    it.recipeName = r.name;
    n++;
  }
  revalidate();
  return n;
}
export async function refreshPresets() {
  app.presets = await api.presets();
}

export function scheduleSave() {
  if (!app.settings) return;
  clearTimeout(saveTimer);
  saveTimer = setTimeout(async () => {
    try {
      await api.saveSettings($state.snapshot(app.settings) as T.Settings);
    } catch (e) {
      toast("error", `Could not save settings: ${errText(e)}`);
    }
    revalidate();
  }, 400);
}

let valTimer: ReturnType<typeof setTimeout> | undefined;
export function revalidate() {
  clearTimeout(valTimer);
  valTimer = setTimeout(async () => {
    if (!app.settings) return;
    try {
      { const it = selected(); app.conflicts = await api.validate($state.snapshot(opts()) as T.Options, it?.override ? (it.printerId ?? app.settings.printerId) : app.settings.printerId); }
    } catch (e) {
      app.conflicts = [{ field: "options", message: errText(e) }];
    }
  }, 120);
}

/** Pick a profile from the library whose component count matches the colour mode. */
function matchIcc(mode: T.ColorMode): T.IccRef | null {
  const n = mode === "cmyk" ? 4 : mode === "rgb" ? 3 : mode === "gray" ? 1 : 0;
  if (!n) return null;
  const pref = app.icc.find((p) => p.sha256 === app.settings?.iccDefaultId && p.components === n);
  return pref ?? [...app.icc].filter((p) => p.components === n && !["link", "abst", "nmcl", "spac"].includes(p.meta?.class ?? "")).sort(sortIcc)[0] ?? null;
}

export function setStandard(s: T.Standard) {
  const o = opts();
  o.standard = s;
  const xa = s === "pdfX1a" || s === "pdfX3";
  const x = xa || s === "pdfX4";
  const a = s === "pdfA1b" || s === "pdfA2b" || s === "pdfA3b";
  if (s === "pdfX1a" || s === "pdfX3" || s === "pdfA1b") o.preserveTransparency = false;
  if (x && o.colorMode === "preserve") setColorMode("cmyk");
  if (xa && o.colorMode === "rgb") setColorMode("cmyk");
  if (a && o.colorMode === "preserve") setColorMode("rgb");
  if (x || a) o.embedAllFonts = true;
  if ((x || a) && !o.icc) o.icc = matchIcc(o.colorMode);
  if (o.icc && !iccMatchesMode(o)) o.icc = matchIcc(o.colorMode);
  scheduleSave();
}
function iccMatchesMode(o: T.Options): boolean {
  const n = o.colorMode === "cmyk" ? 4 : o.colorMode === "rgb" ? 3 : o.colorMode === "gray" ? 1 : 0;
  return n === 0 || o.icc?.components === n;
}
export function setColorMode(m: T.ColorMode) {
  const o = opts();
  o.colorMode = m;
  if (!o.icc || !iccMatchesMode(o)) o.icc = matchIcc(m);
  scheduleSave();
}
export async function setPrinter(id: string) {
  const s = app.settings!;
  const it = selected();
  if (it?.override) it.printerId = id;
  else s.printerId = id;
  try {
    const cur = opts();
    const o = await applyPreset($state.snapshot(cur) as T.Options, id);
    o.icc = cur.icc && ((o.colorMode === "cmyk" && cur.icc.components === 4) || (o.colorMode === "gray" && cur.icc.components === 1) || (o.colorMode === "rgb" && cur.icc.components === 3)) ? cur.icc : matchIcc(o.colorMode);
    setOptions(o);
  } catch (e) {
    toast("error", errText(e));
  }
  scheduleSave();
}
export function printer(id: string | null | undefined) {
  return app.presets.find((p) => p.id === id);
}

export async function loadAll() {
  app.info = await api.appInfo();
  const b = await api.getSettings();
  app.settings = b.settings;
  app.startupWarnings = [...b.startupWarnings, ...(b.warning ? [b.warning] : [])];
  for (const w of app.startupWarnings) toast("warn", w, 0);
  await Promise.all([refreshEngine(), refreshIcc(), refreshPresets(), refreshRecipes().catch(() => {})]);
  if (app.settings && !app.settings.options.icc) {
    const o = app.settings.options;
    if (o.colorMode !== "preserve") o.icc = matchIcc(o.colorMode);
  }
  revalidate();
  await onProgress((e) => {
    const it = app.queue.find((q) => q.id === e.itemId);
    if (!it) return;
    it.jobId = e.jobId;
    it.state = (["inspecting", "converting", "validating", "analyzing", "publishing"].includes(e.phase) ? e.phase : it.state) as ItemState;
    it.page = e.page;
    it.total = e.total;
    it.message = e.message;
  });
  await onDone((e) => {
    const it = app.queue.find((q) => q.id === e.itemId);
    if (it) {
      it.jobId = e.jobId;
      it.state = e.status === "failed" ? "failed" : e.status === "canceled" ? "canceled" : e.status === "succeeded" ? "succeeded" : "warning";
      it.message = e.message;
      it.outputPath = e.outputPath;
      it.outputSize = e.outputSize;
      it.elapsedMs = e.elapsedMs;
      it.readiness = e.readiness;
      it.counts = { pass: e.pass, fail: e.fail, warn: e.warn, unknown: e.unknown };
      it.page = it.total;
      if (e.jobId) api.report(e.jobId).then((r) => { it.report = r; it.reportKey = JSON.stringify([r.options, it.printerId ?? app.settings?.printerId]); }).catch(() => {});
    }
    if (!app.queue.some((q) => isBusy(q))) app.running = false;
  });
  try {
    await getCurrentWebview().onDragDropEvent((ev) => {
      const p = ev.payload as { type: string; paths?: string[] };
      app.dragOver = p.type === "over" || p.type === "enter";
      if (p.type === "drop" && p.paths?.length) {
        app.screen = "convert";
        addPaths(p.paths);
      }
      if (p.type === "leave" || p.type === "drop") app.dragOver = false;
    });
  } catch {
    /* running in a plain browser (development): no native drag and drop */
  }
  app.ready = true;
}

export const isBusy = (q: QueueItem) => ["inspecting", "converting", "validating", "analyzing", "publishing"].includes(q.state);

export async function addPaths(paths: string[]) {
  try {
    const infos = await api.inspectInputs(paths);
    ingest(infos);
  } catch (e) {
    toast("error", errText(e));
  }
}
export function ingest(infos: T.FileInfo[]) {
  let dup = 0;
  let bad = 0;
  for (const f of infos) {
    if (app.queue.some((q) => q.path === f.path)) {
      dup++;
      continue;
    }
    if (f.error) bad++;
    app.queue.push({
      id: `q${nextId++}`,
      path: f.path,
      name: f.name,
      size: f.size,
      pages: f.pages,
      error: f.error,
      checked: !f.error,
      state: f.error ? "failed" : "queued",
      page: 0,
      total: f.pages ?? 0,
      message: f.error ?? "",
    });
  }
  const def = app.recipes.find((r) => r.id === app.defaultRecipeId);
  if (def && !def.problems?.length) applyRecipe(app.queue.filter((q) => !q.override && !q.recipeId && q.state === "queued"), def);
  if (!app.selectedId && app.queue.length) app.selectedId = app.queue.find((q) => !q.error)?.id ?? app.queue[0].id;
  if (dup) toast("info", `${dup} file(s) were already in the queue.`);
  if (bad) toast("warn", `${bad} file(s) could not be added (not a readable, unprotected PDF). See the queue for details.`);
}

export function removeItem(id: string) {
  const i = app.queue.findIndex((q) => q.id === id);
  if (i < 0 || isBusy(app.queue[i])) return;
  app.queue.splice(i, 1);
  if (app.selectedId === id) app.selectedId = app.queue[Math.min(i, app.queue.length - 1)]?.id ?? null;
}
export function selectItem(id: string) {
  app.selectedId = id;
  revalidate();
}
export function moveItem(id: string, d: number) {
  const i = app.queue.findIndex((q) => q.id === id);
  const j = i + d;
  if (i < 0 || j < 0 || j >= app.queue.length) return;
  const [x] = app.queue.splice(i, 1);
  app.queue.splice(j, 0, x);
}
export function clearAll() {
  app.queue = app.queue.filter((q) => isBusy(q));
  app.selectedId = app.queue[0]?.id ?? null;
}
export function clearCompleted() {
  app.queue = app.queue.filter((q) => !["succeeded", "warning"].includes(q.state));
  if (!app.queue.some((q) => q.id === app.selectedId)) app.selectedId = app.queue[0]?.id ?? null;
}

export function pendingItems(): QueueItem[] {
  return app.queue.filter((q) => q.checked && !q.error && ["queued", "failed", "canceled"].includes(q.state));
}

export async function startConvert(overwriteApproved = false, only?: QueueItem[]) {
  const s = app.settings!;
  const items = only ?? pendingItems();
  if (!items.length) {
    toast("info", "Nothing to convert: add PDFs and tick them in the queue.");
    return;
  }
  if (!s.outputDir.trim()) {
    toast("warn", "Choose an output folder first.");
    return;
  }
  // Validate the current options right now: the debounced validation may not have caught up with the last edit.
  clearTimeout(saveTimer);
  try {
    await api.saveSettings($state.snapshot(s) as T.Settings);
    app.conflicts = await api.validate($state.snapshot(s.options) as T.Options, s.printerId);
  } catch (e) {
    toast("error", `Could not validate settings: ${errText(e)}`);
    return;
  }
  if (app.conflicts.length) {
    toast("error", "Fix the incompatible settings first: " + app.conflicts.map((c) => c.message).join(" "), 10000);
    return;
  }
  // files with their own settings are checked individually, before anything is started
  for (const q of items) {
    if (!q.override) continue;
    try {
      const c = await api.validate($state.snapshot(q.override) as T.Options, q.printerId ?? s.printerId);
      if (c.length) {
        selectItem(q.id);
        toast("error", `${q.name} has its own settings that cannot be used: ${c.map((x) => x.message).join(" ")}`, 12000);
        return;
      }
    } catch (e) {
      toast("error", `Could not validate settings for ${q.name}: ${errText(e)}`);
      return;
    }
  }
  for (const it of items) {
    it.state = "queued";
    it.message = "Waiting";
    it.page = 0;
    it.counts = undefined;
    it.outputPath = undefined;
  }
  app.running = true;
  try {
    await api.startBatch({
      // every job receives its own frozen copy of the options: later edits never reach a job that has started
      items: items.map((q) => ({ id: q.id, path: q.path, printerId: q.printerId ?? s.printerId, options: $state.snapshot(q.override ?? s.options) })),
      options: $state.snapshot(s.options),
      outputDir: s.outputDir,
      naming: s.naming,
      suffix: s.suffix,
      collision: s.collision,
      overwriteApproved,
      concurrency: s.concurrency,
    });
  } catch (e) {
    app.running = false;
    toast("error", errText(e), 12000);
    for (const it of items) it.state = "queued";
  }
}

export async function cancelAll() {
  await api.cancelAll();
}
export async function retry(it: QueueItem) {
  if (app.running) return;
  await startConvert(false, [it]);
}

export async function runItemPreflight(it: QueueItem, withInk = false) {
  try {
    const key = settingsKey(it);
    it.preflight = await api.preflight(it.path, $state.snapshot(effectiveOptions(it)) as T.Options, it.printerId ?? app.settings!.printerId, "source", withInk);
    it.preflightKey = key;
  } catch (e) {
    toast("error", `Preflight failed: ${errText(e)}`);
  }
}
