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

    /// Human readable report (Markdown). Contains local paths: stays on this machine.
    pub fn to_markdown(&self) -> String {
        use std::fmt::Write;
        let mut s = String::new();
        let _ = writeln!(s, "# Cindrix Converter report\n");
        let _ = writeln!(s, "- Job: `{}` started {}", self.job_id, self.started_at);
        let _ = writeln!(s, "- Source: `{}` ({} bytes)", self.source_path, self.source_size);
        let _ = writeln!(s, "- Output: {}", self.output_path.as_deref().map(|p| format!("`{}`", p)).unwrap_or_else(|| "none".into()));
        let _ = writeln!(s, "- Standard requested: **{}**", self.options.standard.label());
        let _ = writeln!(s, "- Conversion status: **{:?}**", self.status);
        let _ = writeln!(s, "- Print readiness: **{:?}** (conversion success is not certification)", self.readiness);
        let _ = writeln!(s, "- Reason: {}", self.status_reason);
        let _ = writeln!(
            s,
            "- Source unchanged: {} (sha256 before {} / after {})",
            self.source_unchanged, self.source_sha256_before, self.source_sha256_after
        );
        let _ = writeln!(
            s,
            "- Tools: {} | Ghostscript {} ({}) | inspector {} | {}",
            self.tool.app, self.tool.ghostscript, self.tool.ghostscript_origin, self.tool.inspector, self.tool.platform
        );
        if self.marked_unverified {
            let _ = writeln!(s, "\n> **UNVERIFIED DIAGNOSTIC OUTPUT - not print-ready.**");
        }
        for (title, list) in [("Source preflight", &self.source_checks), ("Output preflight", &self.output_checks)] {
            let _ = writeln!(s, "\n## {}\n\n| Status | Check | Reason | Measured | Expected |\n|---|---|---|---|---|", title);
            for c in list {
                let _ = writeln!(
                    s,
                    "| {:?}{} | {} | {} | {} | {} |",
                    c.status,
                    if c.required { "" } else { " (info)" },
                    c.title,
                    c.reason.replace('|', "/"),
                    c.measured.clone().unwrap_or_default().replace('|', "/"),
                    c.expected.clone().unwrap_or_default().replace('|', "/")
                );
            }
        }
        if !self.geometry_repairs.is_empty() {
            let _ = writeln!(s, "\n## Geometry repairs applied after conversion\n");
            for r in &self.geometry_repairs {
                let _ = writeln!(s, "- {}", r);
            }
        }
        let _ = writeln!(s, "\n## Engine\n\nExit code {:?}. Arguments:\n\n```\n{}\n```", self.gs_exit_code, self.gs_args.join(" "));
        s
    }
}
