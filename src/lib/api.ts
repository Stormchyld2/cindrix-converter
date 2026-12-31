import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import type * as T from "./types";

export const api = {
  appInfo: () => invoke<T.AppInfo>("app_info"),
  engineStatus: () => invoke<T.EngineStatus>("engine_status"),
  licenseText: () => invoke<string>("license_text"),
  getSettings: () => invoke<T.SettingsBundle>("get_settings"),
  saveSettings: (settings: T.Settings) => invoke<void>("save_settings", { settings }),
  validate: (options: T.Options, printerId?: string | null) => invoke<T.Conflict[]>("validate_options", { options, printerId: printerId ?? null }),
  presets: () => invoke<T.PrinterProfile[]>("list_presets"),
  savePreset: (profile: T.PrinterProfile) => invoke<void>("save_preset", { profile }),
  deletePreset: (id: string) => invoke<void>("delete_preset", { id }),
  exportPreset: (id: string, path: string) => invoke<void>("export_preset", { id, path }),
  importPreset: (path: string) => invoke<T.PrinterProfile>("import_preset", { path }),
  iccList: () => invoke<T.IccRef[]>("icc_list"),
  iccImport: (path: string, origin?: "system") => invoke<T.IccRef>("icc_import", { path, origin: origin ?? null }),
  inkHeatmap: (path: string, page: number, limit: number | null) => invoke<T.Heatmap>("ink_heatmap", { path, page, limit }),
  profileRequirements: (profile: T.PrinterProfile) => invoke<T.Requirement[]>("profile_requirements", { profile }),
  listRecipes: () => invoke<T.RecipeList>("list_recipes"),
  saveRecipe: (recipe: T.Recipe) => invoke<T.Recipe>("save_recipe", { recipe }),
  deleteRecipe: (id: string) => invoke<void>("delete_recipe", { id }),
  setDefaultRecipe: (id: string | null) => invoke<void>("set_default_recipe", { id }),
  exportRecipe: (id: string, path: string) => invoke<void>("export_recipe", { id, path }),
  importRecipe: (path: string) => invoke<T.Recipe>("import_recipe", { path }),
  reportView: (jobId: string) => invoke<T.ReportView>("report_view", { jobId }),
  validatorStatus: () => invoke<T.ValidatorStatus>("validator_status"),
  diagnostics: (redact: boolean) => invoke<T.Diagnostics>("diagnostics", { redact }),
  exportDiagnostics: (path: string, redact: boolean) => invoke<void>("export_diagnostics", { path, redact }),
  backupData: (destDir: string) => invoke<string>("backup_data", { destDir }),
  restorePreview: (backupDir: string) => invoke<T.RestorePlan>("restore_preview", { backupDir }),
  restoreData: (backupDir: string, authorizeOverwrite: boolean) => invoke<T.RestoreReport>("restore_data", { backupDir, authorizeOverwrite }),
  resetSettings: (which: "settings" | "recipes" | "printers" | "history") => invoke<string[]>("reset_settings", { which }),
  portableCheck: () => invoke<T.PortableFinding[]>("portable_check"),
  portableFix: () => invoke<string[]>("portable_fix"),
  qualityPresets: () => invoke<T.QualityInfo>("quality_presets"),
  applyQuality: (options: T.Options, preset: T.Preset) => invoke<T.Options>("apply_quality", { options, preset }),
  iccBundleReport: () => invoke<T.IccSyncReport>("icc_bundle_report"),
  iccCandidates: (mode: T.ColorMode, standard: T.Standard) => invoke<T.IccCandidate[]>("icc_candidates", { mode, standard }),
  iccRemove: (sha256: string) => invoke<void>("icc_remove", { sha256 }),
  iccInspect: (path: string) => invoke<T.IccInfo>("icc_inspect", { path }),
  iccScanSystem: () => invoke<T.SystemProfile[]>("icc_scan_system"),
  inspectInputs: (paths: string[]) => invoke<T.FileInfo[]>("inspect_inputs", { paths }),
  addFolder: (path: string, recursive: boolean) => invoke<T.FileInfo[]>("add_folder", { path, recursive }),
  preflight: (path: string, options: T.Options, printerId: string | null, mode: "source" | "file", withInk: boolean) =>
    invoke<T.PreflightResult>("preflight", { path, options, printerId, mode, withInk }),
  pageGeometry: (path: string) => invoke<T.Inspection>("page_geometry", { path }),
  preview: (path: string, page: number, dpi: number) => invoke<string>("render_preview", { path, page, dpi }),
  startBatch: (req: unknown) => invoke<void>("start_batch", { req }),
  cancelItem: (itemId: string) => invoke<void>("cancel_item", { itemId }),
  cancelAll: () => invoke<void>("cancel_all"),
  history: () => invoke<T.HistoryEntry[]>("history_list"),
  clearHistory: () => invoke<void>("history_clear"),
  report: (jobId: string) => invoke<T.Report>("get_report", { jobId }),
  exportReport: (jobId: string, format: "json" | "md" | "pdf", path: string) => invoke<void>("export_report", { jobId, format, path }),
  windowInfo: () => invoke<{ maximized: boolean; minimized: boolean; visible: boolean; x: number; y: number; width: number; height: number; monitorWidth: number; monitorHeight: number; scale: number }>("window_info"),
  openPath: (path: string, reveal: boolean) => invoke<void>("open_path", { path, reveal }),
  saveText: (path: string, contents: string) => invoke<void>("save_text", { path, contents }),
  selftestResult: (path: string, contents: string) => invoke<void>("write_selftest_result", { path, contents }),
  fileSha256: (path: string) => invoke<string>("file_sha256", { path }),
  exit: () => invoke<void>("exit_app"),
};

export function onProgress(cb: (e: T.ProgressEvent) => void): Promise<UnlistenFn> {
  return listen<T.ProgressEvent>("job-progress", (e) => cb(e.payload));
}
export function onDone(cb: (e: T.JobDone) => void): Promise<UnlistenFn> {
  return listen<T.JobDone>("job-done", (e) => cb(e.payload));
}

export async function pickPdfs(): Promise<string[]> {
  const r = await open({ multiple: true, filters: [{ name: "PDF", extensions: ["pdf"] }] });
  return Array.isArray(r) ? r : r ? [r] : [];
}
export async function pickFolder(): Promise<string | null> {
  const r = await open({ directory: true, multiple: false });
  return typeof r === "string" ? r : null;
}
export async function pickFile(name: string, extensions: string[]): Promise<string | null> {
  const r = await open({ multiple: false, filters: [{ name, extensions }] });
  return typeof r === "string" ? r : null;
}
export type ReportKind = "sourcePreflight" | "conversionReport" | "outputPreflight" | "diagnostics";
/** Save a report: the default name states its scope (<Doc>_Source-Preflight.pdf ...), is numbered if taken, and the person still chooses the location and may edit the name. */
export async function saveReportAs(kind: ReportKind, doc: string, ext: string, dir: string): Promise<string | null> {
  const def = await invoke<string>("report_default_path", { kind, doc: doc.split(/[\\/]/).pop() ?? doc, ext, dir });
  return await save({ defaultPath: def, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
}
export async function saveAs(name: string, ext: string): Promise<string | null> {
  return await save({ defaultPath: name, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
}

export const profileDeviations = (options: T.Options, id: string) => invoke<T.Deviation[]>("profile_deviations", { options, id });
export const applyPreset = (options: T.Options, id: string) => invoke<T.Options>("apply_preset", { options, id });

export const exportPreflightReport = (report: unknown, format: "md" | "pdf" | "json", path: string) => invoke<void>("export_preflight_report", { report, format, path });
export const preflightReportView = (report: unknown) => invoke<[string, string[]][]>("preflight_report_view", { report });
