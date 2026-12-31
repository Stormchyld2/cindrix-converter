// Mirrors the JSON produced by crates/cindrix-core (serde camelCase).

export type Standard = "pdf" | "pdfX1a" | "pdfX3" | "pdfX4" | "pdfA1b" | "pdfA2b" | "pdfA3b";
export type ColorMode = "preserve" | "cmyk" | "rgb" | "gray";
export type Intent = "perceptual" | "relativeColorimetric" | "saturation" | "absoluteColorimetric";
export type Units = "inches" | "millimetres" | "points";
export interface GeometryEdit {
  enabled: boolean;
  units: Units;
  pages: string;
  trimSize: [number, number] | null;
  trimOffset: [number, number];
  bleed: [number, number, number, number] | null;
  crop: "keep" | "trim" | "bleed";
  removeArt: boolean;
  authorizeVisibleChange: boolean;
}
export type Preset = "maximumQuality" | "printQuality" | "balanced" | "digitalPublication" | "screenProof" | "custom";
export interface QualityProfile {
  id: Preset;
  name: string;
  summary: string;
  compression: Compression;
  embedAllFonts: boolean;
  subsetFonts: boolean;
  flattenDpi: number;
  transparency: string;
  notes: string[];
}
export interface QualityInfo { profiles: QualityProfile[]; limitations: string[] }
export type CheckStatus = "pass" | "fail" | "warning" | "notApplicable" | "cannotVerify";
export type JobStatus = "succeeded" | "succeededWithWarnings" | "failed" | "canceled";
export type Readiness = "notReady" | "unverified" | "verified";

export interface ImageClass {
  downsample: boolean;
  resolution: number;
  threshold: number;
  method: "bicubic" | "average" | "subsample";
  codec: "auto" | "flate" | "jpeg";
  qfactor: number;
}
export interface Compression {
  preset: Preset;
  color: ImageClass;
  gray: ImageClass;
  mono: ImageClass;
}
export interface IccMeta {
  origin: "bundled" | "imported" | "system" | "";
  bundledId?: string | null;
  name: string;
  class: string;
  version: string;
  intendedUse: string;
  printingCondition?: string | null;
  source: string;
  license: string;
  essential: boolean;
}
export interface IccRef {
  path: string;
  sha256: string;
  description: string;
  colorSpace: string;
  components: number;
  meta?: IccMeta;
}
export interface IccCandidate { profile: IccRef; incompatible: string | null }
export interface NotBundled { id: string; name: string; printingCondition: string; reason: string; source: string; download: string; alternative: string }
export interface IccSyncReport { dir: string; registered: string[]; updated: string[]; unchanged: number; missing: string[]; rejected: string[]; removed: string[]; notBundled: NotBundled[] }
export interface Options {
  standard: Standard;
  colorMode: ColorMode;
  icc: IccRef | null;
  outputIntentIcc?: IccRef | null;
  sourceRgbIcc: IccRef | null;
  sourceGrayIcc: IccRef | null;
  sourceCmykIcc: IccRef | null;
  renderingIntent: Intent;
  blackPointCompensation: boolean;
  blackPreservation: "off" | "kOnly" | "kPlane";
  compression: Compression;
  embedAllFonts: boolean;
  subsetFonts: boolean;
  preserveTransparency: boolean;
  flattenDpi: number;
  convertSpotColors: boolean;
  tacLimit: number | null;
  smallTextPt: number;
  checkBlackText: boolean;
  preserveTrimBleed: boolean;
  bleedInches: number;
  reconstructMissingTrim: boolean;
  allowFontSubstitution: boolean;
  geometry: GeometryEdit;
  strict: boolean;
  allowUnverifiedOutput: boolean;
  maxEffectivePpiWarn: number;
  minEffectivePpiWarn: number;
  minEffectivePpiGray: number;
  minEffectivePpiMono: number;
  maxEffectivePpiEnforced: boolean;
  minEffectivePpiEnforced: boolean;
}
export interface Settings {
  gsCustomPath: string;
  verapdfPath: string;
  outputDir: string;
  naming: "suffix" | "original";
  suffix: string;
  collision: "number" | "fail" | "overwrite";
  concurrency: number;
  options: Options;
  printerId: string;
  iccDefaultId: string;
}
export interface SettingsBundle {
  settings: Settings;
  warning: string | null;
  startupWarnings: string[];
}
export interface Conflict {
  field: string;
  message: string;
}
export interface GsEngine {
  exe: string;
  root: string;
  version: string;
  origin: string;
  tested: boolean;
  devices: string[];
  missingDevices: string[];
  licenseFile: string | null;
}
export interface EngineStatus {
  ok: boolean;
  engine: GsEngine | null;
  error: string | null;
  licenseTextAvailable: boolean;
}
export interface AppInfo {
  version: string;
  appDir: string;
  dataDir: string;
  platform: string;
  webview: string;
  testedGs: string;
  selftest: string | null;
  buildCommit: string;
  portableData: boolean;
}
export interface Source {
  title: string;
  url: string;
  verifiedOn: string;
  coverage: string;
}
export interface PrinterProfile {
  id: string;
  name: string;
  printer: string;
  product: "interior" | "cover" | "any";
  colorKind: string;
  version: number;
  builtin: boolean;
  sources: Source[];
  allowedStandards: Standard[];
  recommendedStandard: Standard;
  allowedColorModes: ColorMode[];
  iccHint: string | null;
  bleedOuterIn: number | null;
  bleedBindingIn: number | null;
  minPpiColor: number | null;
  minPpiGray: number | null;
  minPpiMono: number | null;
  maxPpi: number | null;
  tacLimit: number | null;
  smallTextKOnlyPt: number | null;
  embedFonts: boolean;
  flattenTransparency: boolean;
  forbidMarks: boolean;
  forbidEncryption: boolean;
  forbidSpotColors: boolean;
  trimSizeIn: [number, number] | null;
  notes: string[];
  unautomatable: string[];
}
export interface Requirement { label: string; value: string; level: "enforced" | "advisory" | "manual"; source: string }
export interface IccInfo {
  size: number;
  sha256: string;
  version: string;
  class: string;
  colorSpace: string;
  components: number;
  pcs: string;
  description: string;
  headerIntent: number;
  tagCount: number;
  warnings: string[];
}
export interface SystemProfile {
  path: string;
  info: IccInfo | null;
  error: string | null;
}
export interface FileInfo {
  path: string;
  name: string;
  size: number;
  pages: number | null;
  error: string | null;
}
export interface CheckResult {
  id: string;
  title: string;
  status: CheckStatus;
  reason: string;
  measured: string | null;
  expected: string | null;
  tool: string;
  evidence: string[];
  required: boolean;
  againstConfig?: boolean;
}
export type Box = [number, number, number, number];
export interface PageInfo {
  index: number;
  media: Box;
  crop: Box | null;
  trim: Box | null;
  bleed: Box | null;
  art: Box | null;
  rotate: number;
  userUnit: number;
  annotSubtypes: string[];
  transparencyReasons: string[];
  pageGroup: boolean;
  colorSpaces: string[];
  spotNames: string[];
  textBuckets: { class: string; size: number; count: number }[];
  unscanned: string[];
  imageCount: number;
}
export interface FontInfo {
  name: string;
  subtype: string;
  embedded: boolean;
  subset: boolean;
  standard14: boolean;
  pages: number[];
  fontFile?: string | null;
  embedFlags?: number | null;
}
export interface FontOutcome {
  name: string;
  subtype: string;
  pages: number[];
  sourceEmbedded: boolean;
  sourceSubset: boolean;
  fontFile: string | null;
  outcome: "retained" | "embeddedByEngine" | "substituted" | "couldNotEmbed" | "prohibited" | "missingInOutput";
  outputName: string | null;
  outputSubset: boolean | null;
  substitutedWith: string | null;
  embedPermission: string | null;
  note: string;
}
export interface ImageInfo {
  page: number;
  name: string;
  width: number;
  height: number;
  bpc: number;
  colorSpace: string;
  filters: string[];
  isMask: boolean;
  hasSmask: boolean;
  ppiX: number | null;
  ppiY: number | null;
}
export interface Inspection {
  path: string;
  sizeBytes: number;
  headerVersion: string;
  pageCount: number;
  encrypted: boolean;
  title: string | null;
  producer: string | null;
  gtsPdfxVersion: string | null;
  trapped: string | null;
  xmpPdfaPart: string | null;
  outputIntents: { subtype: string; conditionIdentifier: string; hasProfile: boolean; profile: IccInfo | null }[];
  pages: PageInfo[];
  fonts: FontInfo[];
  images: ImageInfo[];
  warnings: string[];
}
export interface PageInk {
  page: number;
  avgC: number;
  avgM: number;
  avgY: number;
  avgK: number;
  avgTotal: number;
  maxTac: number;
  maxAtPt: [number, number];
  overLimitPct: number | null;
  overLimitPixels: number;
}
export interface InkReport {
  dpi: number;
  limit: number | null;
  pages: PageInk[];
  maxTac: number;
  maxTacPage: number;
  pagesOverLimit: number[];
  method: string;
}
export interface Heatmap { image: string; widthPx: number; heightPx: number; reference: number; configured: boolean; maxTac: number; pctOver: number; pixelsOver: number; pixelsNear: number }
export type RemedyCategory = "automatic" | "ownerSetting" | "sourceFix" | "cannotVerify";
export type RemedyAction = { kind: "setOption"; field: string; value: unknown; label: string } | { kind: "open"; screen: string; label: string };
export interface Remedy {
  checkId: string;
  category: RemedyCategory;
  title: string;
  finding: string;
  explanation: string;
  action: RemedyAction | null;
  previewable: boolean;
}
export interface AppliedCorrection {
  kind: string;
  title: string;
  detail: string;
  pages: number[];
  pageRanges: string;
  perPage: string[];
}
export interface ValidatorResult { tool: string; version: string; flavour: string; compliant: boolean; summary: string }
export interface PreflightResult {
  inspection: Inspection;
  checks: CheckResult[];
  ink: InkReport | null;
  readiness: Readiness;
  remedies: Remedy[];
}
export interface HistoryEntry {
  id: string;
  startedAt: string;
  sourcePath: string;
  outputPath: string | null;
  status: JobStatus;
  readiness: Readiness;
  standard: string;
  elapsedMs: number;
  sourceSize: number;
  outputSize: number | null;
  message: string;
}
export interface BoxDiff {
  page: number;
  name: string;
  expected: Box | null;
  actual: Box | null;
}
export interface Report {
  schema: number;
  jobId: string;
  startedAt: string;
  elapsedMs: number;
  tool: { app: string; ghostscript: string; ghostscriptOrigin: string; ghostscriptTestedVersion: boolean; inspector: string; platform: string };
  sourcePath: string;
  sourceSize: number;
  sourceSha256Before: string;
  sourceSha256After: string;
  sourceUnchanged: boolean;
  outputPath: string | null;
  outputSize: number | null;
  outputSha256: string | null;
  options: Options;
  status: JobStatus;
  readiness: Readiness;
  statusReason: string;
  configRejected: boolean;
  validation: { outcome: string; reason: string };
  markedUnverified: boolean;
  sourceChecks: CheckResult[];
  outputChecks: CheckResult[];
  geometryRepairs: string[];
  plannedCorrections: Remedy[];
  appliedCorrections: AppliedCorrection[];
  fonts: FontOutcome[];
  engineMessages: EngineMessage[];
  validator: ValidatorResult | null;
  geometryRemaining: BoxDiff[];
  gsArgs: string[];
  gsExitCode: number | null;
  gsStdoutTail: string;
  gsStderrTail: string;
  ink: InkReport | null;
  sourceInspection: Inspection | null;
  outputInspection: Inspection | null;
  phaseMs: [string, number][];
}
export interface ProgressEvent {
  itemId: string;
  jobId: string;
  phase: string;
  page: number;
  total: number;
  message: string;
}
export interface JobDone {
  itemId: string;
  jobId: string;
  status: JobStatus;
  readiness: Readiness;
  message: string;
  outputPath: string | null;
  outputSize: number | null;
  elapsedMs: number;
  markedUnverified: boolean;
  pass: number;
  fail: number;
  warn: number;
  unknown: number;
}

export interface Recipe {
  id: string;
  name: string;
  description: string;
  builtin: boolean;
  version: number;
  printerId: string | null;
  iccBundledId: string | null;
  options: Options;
  created: string;
  updated: string;
  problems?: string[];
}
export interface RecipeList { recipes: Recipe[]; defaultId: string | null }

export interface Verdict {
  conversionCompleted: boolean;
  measuredChecksPassed: boolean;
  unverifiedCompliance: boolean;
  independentlyVerified: boolean;
  requiredChecksFailed: number;
  requiredChecksUnverifiable: number;
  statement: string;
  state: string;
  stateLabel: string;
  validation: string;
  validationReason: string;
}
export interface ReportView { verdict: Verdict; sections: [string, string[]][] }
export interface EngineMessage { level: "warning" | "error"; text: string; count: number }

export interface ValidatorStatus { available: boolean; origin: string; path: string | null; version: string | null; error: string | null; java: string }
export interface Diagnostics { markdown: string; json: Record<string, unknown> }
export interface RestorePlan { created: string; appVersion: string; files: number; willOverwrite: string[]; newFiles: string[] }
export interface RestoreReport { restored: number; previousDataCopy: string | null }
export interface PortableFinding { id: string; message: string; fixable: boolean }

export interface Deviation { setting: string; profileValue: string; currentValue: string; basis?: "profile" | "appDefault" }
