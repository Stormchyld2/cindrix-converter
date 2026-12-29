use crate::analysis::{InkReport, PageCompare};
use crate::geometry::BoxDiff;
use crate::inspect::PdfInspection;
use crate::options::ConversionOptions;
use crate::types::{CheckResult, CheckStatus};
use serde::{Deserialize, Serialize};

pub const REPORT_SCHEMA: u32 = 2;

/// Compress sorted page numbers into ranges: `1-5, 7, 9-12`.
pub fn page_ranges(pages: &[u32]) -> String {
    let mut v: Vec<u32> = pages.to_vec();
    v.sort_unstable();
    v.dedup();
    let mut out: Vec<String> = vec![];
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        while j + 1 < v.len() && v[j + 1] == v[j] + 1 {
            j += 1;
        }
        out.push(if j == i { v[i].to_string() } else { format!("{}-{}", v[i], v[j]) });
        i = j + 1;
    }
    out.join(", ")
}

/// A correction the conversion actually applied (Package A04/L): identical operations are grouped with their page
/// ranges while the complete per-page detail is kept.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineMessage {
    /// warning | error
    pub level: String,
    pub text: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontOutcome {
    pub name: String,
    pub subtype: String,
    pub pages: Vec<u32>,
    pub source_embedded: bool,
    pub source_subset: bool,
    pub font_file: Option<String>,
    /// retained | embeddedByEngine | substituted | couldNotEmbed | prohibited | missingInOutput
    pub outcome: String,
    pub output_name: Option<String>,
    pub output_subset: Option<bool>,
    pub substituted_with: Option<String>,
    pub embed_permission: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppliedCorrection {
    /// `trimReconstructed` (box did not exist in the source), `boxRestored` (an existing source box Ghostscript dropped was put back),
    /// `artBoxRemoved`, `colorConverted`.
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub pages: Vec<u32>,
    pub page_ranges: String,
    pub per_page: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobStatus {
    Succeeded,
    SucceededWithWarnings,
    Failed,
    Canceled,
}

/// Separate from conversion success (R06): what can honestly be said about print readiness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Readiness {
    /// At least one required check failed.
    NotReady,
    /// All measurable required checks passed, but at least one required check
    /// (typically independent standards validation) could not be verified.
    Unverified,
    /// Every required check passed, including independent validation.
    Verified,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub app: String,
    pub ghostscript: String,
    pub ghostscript_origin: String,
    pub ghostscript_tested_version: bool,
    pub inspector: String,
    pub platform: String,
}

/// What happened to independent validation, stated separately from the measured checks.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ValidationNote {
    /// "passed" | "failed" | "unavailable" (a validator exists for this standard but could not be located or run)
    /// | "notPerformed" (no validator exists for this standard, or nothing was produced to validate) | "" (not reached)
    pub outcome: String,
    /// The actual reason, naming what was looked for or what failed.
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidatorResult {
    pub tool: String,
    pub version: String,
    pub flavour: String,
    pub compliant: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionReport {
    pub schema: u32,
    pub job_id: String,
    pub started_at: String,
    pub elapsed_ms: u64,
    pub tool: ToolInfo,
    pub source_path: String,
    pub source_size: u64,
    pub source_sha256_before: String,
    pub source_sha256_after: String,
    pub source_unchanged: bool,
    pub output_path: Option<String>,
    pub output_size: Option<u64>,
    pub output_sha256: Option<String>,
    /// SHA-256 of the candidate at the time it was inspected/validated (after page-box restoration). Must equal output_sha256.
    #[serde(default)]
    pub validated_sha256: Option<String>,
    pub options: ConversionOptions,
    pub printer_profile: Option<(String, u32)>,
    pub status: JobStatus,
    pub readiness: Readiness,
    pub status_reason: String,
    /// True when the job was rejected before any source or output work because the configuration is invalid or incompatible.
    #[serde(default)]
    pub config_rejected: bool,
    #[serde(default)]
    pub validation: ValidationNote,
    /// True when the published file is a diagnostic output that failed checks.
    pub marked_unverified: bool,
    pub source_checks: Vec<CheckResult>,
    pub output_checks: Vec<CheckResult>,
    pub geometry_repairs: Vec<String>,
    /// Corrections the findings called for, as planned from the source checks and the settings snapshot.
    #[serde(default)]
    pub planned_corrections: Vec<crate::remedies::Remedy>,
    #[serde(default)]
    pub applied_corrections: Vec<AppliedCorrection>,
    pub geometry_remaining: Vec<BoxDiff>,
    /// Per-font account: embedded in the source and retained, embedded by the engine, substituted, could not be embedded, prohibited.
    #[serde(default)]
    pub fonts: Vec<FontOutcome>,
    /// Warnings/errors the engine printed (de-duplicated).
    #[serde(default)]
    pub engine_messages: Vec<EngineMessage>,
    pub gs_args: Vec<String>,
    pub gs_exit_code: Option<i32>,
    pub gs_stdout_tail: String,
    pub gs_stderr_tail: String,
    pub ink: Option<InkReport>,
    pub visual_compare: Option<Vec<PageCompare>>,
    pub validator: Option<ValidatorResult>,
    pub source_inspection: Option<PdfInspection>,
    pub output_inspection: Option<PdfInspection>,
    pub phase_ms: Vec<(String, u64)>,
}

impl ConversionReport {
    pub fn count(&self, s: CheckStatus) -> usize {
        self.source_checks.iter().chain(self.output_checks.iter()).filter(|c| c.status == s).count()
    }

}
