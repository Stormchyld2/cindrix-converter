//! The report as ten fixed sections, rendered to Markdown and to a printable PDF (Package L).
//!
//! The same section list feeds both outputs so they can never disagree. The PDF is a plain text report set in
//! the standard Courier faces; it is a document to read or print, not a print-ready production file.

use crate::fixtures::{build_document, PageSpec};
use crate::report::{ConversionReport, JobStatus, Readiness};
use crate::types::CheckStatus as S;
use crate::types::CheckResult;
use serde::Serialize;

/// The five different things a report can honestly say. They are never collapsed into one "success".
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    /// The engine produced and published an output file.
    pub conversion_completed: bool,
    /// Every measurable required check passed (nothing failed).
    pub measured_checks_passed: bool,
    /// The selected standard's compliance has not been established by an independent validator.
    pub unverified_compliance: bool,
    /// An independent validator confirmed the output against the selected standard.
    pub independently_verified: bool,
    pub required_checks_failed: u32,
    pub required_checks_unverifiable: u32,
    pub statement: String,
    /// Where the job ended: configurationRejected | sourcePreflightFailed | conversionFailed | outputPreflightFailed |
    /// independentValidationFailed | measuredChecksPassed | independentlyVerified | canceled
    pub state: String,
    pub state_label: String,
    /// Independent validation, stated separately: passed | failed | unavailable | notPerformed | "" (not reached)
    pub validation: String,
    pub validation_reason: String,
}

impl ConversionReport {
    pub fn verdict(&self) -> Verdict {
        let completed = matches!(self.status, JobStatus::Succeeded | JobStatus::SucceededWithWarnings) && self.output_path.is_some();
        let all: Vec<&CheckResult> = self.source_checks.iter().filter(|c| c.status == S::Fail && c.required).chain(self.output_checks.iter()).collect();
        let failed = all.iter().filter(|c| c.required && c.status == S::Fail).count() as u32;
        let unverifiable = self.output_checks.iter().chain(self.source_checks.iter()).filter(|c| c.required && c.status == S::CannotVerify).count() as u32;
        let verified = self.validator.as_ref().is_some_and(|v| v.compliant) && self.readiness == Readiness::Verified;
        let needs_claim = self.options.standard != crate::options::OutputStandard::Pdf;
        let source_failed = self.source_checks.iter().any(|c| c.required && c.status == S::Fail);
        let out_failed = self.output_checks.iter().any(|c| c.required && c.status == S::Fail);
        let val_failed = self.validator.as_ref().is_some_and(|v| !v.compliant);
        let (state, state_label) = if self.status == JobStatus::Canceled {
            ("canceled", "Canceled")
        } else if self.config_rejected {
            ("configurationRejected", "Configuration rejected: nothing was converted and no check ran")
        } else if !completed && self.output_checks.is_empty() && source_failed {
            ("sourcePreflightFailed", "Source preflight failed")
        } else if !completed && self.output_checks.is_empty() {
            ("conversionFailed", "Conversion failed")
        } else if val_failed {
            ("independentValidationFailed", "Independent validation failed")
        } else if failed > 0 || out_failed {
            ("outputPreflightFailed", "Output preflight failed: required checks failed")
        } else if verified {
            ("independentlyVerified", "Independently verified")
        } else {
            ("measuredChecksPassed", "Measured checks passed (not independently verified)")
        };
        let statement = if self.config_rejected {
            format!("The configuration was rejected before conversion: {} No output was produced and no source or output check ran.", self.status_reason)
        } else if !completed {
            "No output was published.".to_string()
        } else if failed > 0 {
            format!("An output file exists, but {failed} required check(s) failed: it is not print-ready.")
        } else if verified {
            format!("Every measurable required check passed and an independent validator confirmed {}.", self.options.standard.label())
        } else if needs_claim {
            format!("Conversion completed and the measured checks passed. Whether the file complies with {} has NOT been independently verified{}.", self.options.standard.label(), if unverifiable > 0 { format!(" ({unverifiable} required check(s) could not be verified)") } else { String::new() })
        } else {
            "Conversion completed and the measured checks passed. A plain PDF makes no standards claim.".to_string()
        };
        let (validation, validation_reason) = (self.validation.outcome.clone(), self.validation.reason.clone());
        Verdict { state: state.into(), state_label: state_label.into(), validation, validation_reason, conversion_completed: completed, measured_checks_passed: completed && failed == 0, unverified_compliance: completed && needs_claim && !verified, independently_verified: verified, required_checks_failed: failed, required_checks_unverifiable: unverifiable, statement }
    }

    /// The ten report sections: (title, lines). Lines starting with "- " are bullets.
    pub fn sections(&self) -> Vec<(String, Vec<String>)> {
        let v = self.verdict();
        let yn = |b: bool| if b { "yes" } else { "no" };
        let mut out: Vec<(String, Vec<String>)> = vec![];

        out.push(("1. Outcome".into(), vec![
            format!("Status: {:?}. {}", self.status, self.status_reason),
            v.statement.clone(),
            format!("- Conversion completed: {}", yn(v.conversion_completed)),
            format!("- Measured checks passed: {}", yn(v.measured_checks_passed)),
            format!("- Unverified compliance with {}: {}", self.options.standard.label(), yn(v.unverified_compliance)),
            format!("- Independently verified: {}", yn(v.independently_verified)),
            if self.config_rejected { "- Required checks: none were run (the configuration was rejected first)".into() } else { format!("- Required checks failed: {}   Required checks that could not be verified: {}", v.required_checks_failed, v.required_checks_unverifiable) },
            format!("- State: {}", v.state_label),
            format!("- Independent validation: {}{}", if v.validation.is_empty() { "not reached" } else { v.validation.as_str() }, if v.validation_reason.is_empty() { String::new() } else { format!(" - {}", v.validation_reason) }),
            if self.marked_unverified { "UNVERIFIED DIAGNOSTIC OUTPUT: the published file is marked and is not print-ready.".into() } else { String::new() },
            "A Ghostscript exit code or a PDF/X identifier is not evidence of standards compliance.".into(),
        ].into_iter().filter(|l| !l.is_empty()).collect()));

        out.push(("2. Source and output".into(), vec![
            format!("- Job {} started {} ({} ms)", self.job_id, self.started_at, self.elapsed_ms),
            format!("- Source: {} ({} bytes)", self.source_path, self.source_size),
            format!("- Source SHA-256 before {} / after {}; unchanged: {}", self.source_sha256_before, self.source_sha256_after, yn(self.source_unchanged)),
            format!("- Output: {}", self.output_path.clone().unwrap_or_else(|| "none".into())),
            format!("- Output size {} bytes, SHA-256 {}", self.output_size.map(|x| x.to_string()).unwrap_or_else(|| "-".into()), self.output_sha256.clone().unwrap_or_else(|| "-".into())),
            format!("- Tools: {} | Ghostscript {} ({}) | inspector {} | {}", self.tool.app, self.tool.ghostscript, self.tool.ghostscript_origin, self.tool.inspector, self.tool.platform),
        ]));

        let o = &self.options;
        out.push(("3. Settings used".into(), vec![
            format!("- Standard {}; colour mode {:?}; strict {}", o.standard.label(), o.color_mode, yn(o.strict)),
            format!("- Destination profile: {}{}", o.icc.as_ref().map(|i| i.display_name().to_string()).unwrap_or_else(|| "none".into()), o.icc.as_ref().map(|i| format!(" (SHA-256 {})", i.sha256)).unwrap_or_default()),
            format!("- Output-intent profile: {}", o.output_intent_icc.as_ref().map(|i| i.display_name().to_string()).unwrap_or_else(|| "same as destination".into())),
            format!("- Quality: {:?}; fonts embedded {}; subset {}; transparency kept {}; flatten {} dpi", o.compression.preset, yn(o.embed_all_fonts), yn(o.subset_fonts), yn(o.preserve_transparency), o.flatten_dpi),
            format!("- Total-ink limit {}; small text K-only {} pt", o.tac_limit.map(|t| format!("{t}%")).unwrap_or_else(|| "none".into()), o.small_text_pt),
            format!("- Geometry: {}", if o.geometry.enabled { format!("owner-specified boxes (pages {})", if o.geometry.pages.is_empty() { "all".into() } else { o.geometry.pages.clone() }) } else { "source boxes preserved".into() }),
            format!("- Font substitution acknowledged: {}", yn(o.allow_font_substitution)),
            format!("- Printer profile: {}", self.printer_profile.as_ref().map(|(n, v)| format!("{n} v{v}")).unwrap_or_else(|| "none".into())),
        ]));

        let table = |checks: &[CheckResult]| -> Vec<String> {
            if checks.is_empty() {
                return vec!["(none recorded)".into()];
            }
            checks.iter().map(|c| format!("- [{:?}{}] {}: {}{}{}", c.status, if c.required { "" } else { ", info" }, c.title, c.reason, c.measured.as_ref().map(|m| format!(" | measured {m}")).unwrap_or_default(), c.expected.as_ref().map(|m| format!(" | expected {m}")).unwrap_or_default())).collect()
        };
        out.push(("4. Original source findings".into(), table(&self.source_checks)));

        let mut planned: Vec<String> = self.planned_corrections.iter().map(|r| format!("- [{:?}] {}: {}", r.category, r.title, r.finding)).collect();
        if planned.is_empty() {
            planned.push("None planned.".into());
        }
        out.push(("5. Planned corrections".into(), planned));

        let mut applied: Vec<String> = vec![];
        for a in &self.applied_corrections {
            let kind = match a.kind.as_str() {
                "trimReconstructed" => "RECONSTRUCTED (the source had none)",
                "boxRestored" => "RESTORED (the source had it; the engine dropped it)",
                "geometrySet" => "SET (owner-specified geometry)",
                "artBoxRemoved" => "REMOVED (PDF/X rule)",
                "colorConverted" => "CONVERTED",
                _ => "APPLIED",
            };
            applied.push(format!("- {} {}, pages {}: {}", kind, a.title, a.page_ranges, a.detail));
        }
        for r in &self.geometry_repairs {
            applied.push(format!("- Box repair log: {r}"));
        }
        if !self.geometry_remaining.is_empty() {
            applied.push(format!("Remaining box differences: {}", self.geometry_remaining.iter().map(|d| d.describe()).collect::<Vec<_>>().join("; ")));
        }
        if applied.is_empty() {
            applied.push("No corrections were applied.".into());
        }
        out.push(("6. Applied corrections".into(), applied));

        out.push(("7. Output findings".into(), table(&self.output_checks)));

        let mut ind = vec![];
        match &self.validator {
            Some(vr) => ind.push(format!("{} {} against {}: {} ({})", vr.tool, vr.version, vr.flavour, if vr.compliant { "COMPLIANT" } else { "NOT COMPLIANT" }, vr.summary)),
            None => ind.push(match self.options.standard {
                s if s.is_x() => "No independent validator exists in this application for PDF/X: PDF/X output always stays unverified. veraPDF validates PDF/A only.".to_string(),
                s if s.is_a() => if self.validation.reason.is_empty() { "No independent validator ran.".to_string() } else { self.validation.reason.clone() },
                _ => "A plain PDF has no standard to validate against.".to_string(),
            }),
        }
        out.push(("8. Independent validation".into(), ind));

        let mut fc: Vec<String> = vec![];
        for f in &self.fonts {
            fc.push(format!("- Font {} ({}): {}{}{}", f.name, f.subtype, f.outcome, f.substituted_with.as_ref().map(|w| format!(", replaced by {w}")).unwrap_or_default(), f.embed_permission.as_ref().map(|p| format!(", permission: {p}")).unwrap_or_default()));
        }
        if fc.is_empty() {
            fc.push("No fonts recorded.".into());
        }
        if let Some(i) = &self.ink {
            fc.push(format!("Ink: configured limit {}; measured local maximum {:.0}% on page {}; pages over the limit: {}. {}", i.limit.map(|l| format!("{l}%")).unwrap_or_else(|| "none".into()), i.max_tac, i.max_tac_page, if i.pages_over_limit.is_empty() { "none".into() } else { i.pages_over_limit.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ") }, i.method));
        } else {
            fc.push("Ink coverage was not measured.".into());
        }
        out.push(("9. Fonts, colour and ink".into(), fc));

        let mut eng = vec![format!("Exit code {:?}.", self.gs_exit_code)];
        if self.engine_messages.is_empty() {
            eng.push("The engine printed no warnings or errors.".into());
        }
        for m in &self.engine_messages {
            eng.push(format!("- [{}] {}{}", m.level, m.text, if m.count > 1 { format!(" (x{})", m.count) } else { String::new() }));
        }
        eng.push(format!("Arguments: {}", self.gs_args.join(" ")));
        out.push(("10. Engine log and warnings".into(), eng));
        out
    }

    pub fn to_markdown(&self) -> String {
        let mut s = String::from("# Cindrix Converter report\n");
        for (title, lines) in self.sections() {
            s.push_str(&format!("\n## {title}\n\n"));
            for l in lines {
                s.push_str(&l.replace('\n', " "));
                s.push('\n');
                if !l.starts_with("- ") {
                    s.push('\n');
                }
            }
        }
        s
    }

    /// A printable PDF of the same ten sections (text only, Courier).
    pub fn to_pdf(&self) -> Vec<u8> {
        const COLS: usize = 92;
        const PER_PAGE: usize = 62;
        let mut rows: Vec<(bool, String)> = vec![(true, "Cindrix Converter report".into()), (false, String::new())];
        for (title, lines) in self.sections() {
            rows.push((false, String::new()));
            rows.push((true, title));
            for l in lines {
                let mut cur = String::new();
                let indent = if l.starts_with("- ") { "  " } else { "" };
                for w in l.split_whitespace() {
                    let w: Vec<char> = w.chars().collect();
                    for chunk in w.chunks(COLS - 4) {
                        let word: String = chunk.iter().collect();
                        if cur.chars().count() + word.chars().count() + 1 > COLS && !cur.is_empty() {
                            rows.push((false, std::mem::take(&mut cur)));
                            cur = indent.to_string();
                        }
                        if !cur.is_empty() && !cur.ends_with(' ') {
                            cur.push(' ');
                        }
                        cur.push_str(&word);
                    }
                }
                rows.push((false, cur));
            }
        }
        let esc = |t: &str| -> String {
            let mut o = String::new();
            for c in t.chars() {
                match c {
                    '(' | ')' | '\\' => {
                        o.push('\\');
                        o.push(c);
                    }
                    c if (c as u32) >= 32 && (c as u32) < 127 => o.push(c),
                    c if (c as u32) >= 160 && (c as u32) < 256 => o.push_str(&format!("\\{:03o}", c as u32)),
                    _ => o.push('?'),
                }
            }
            o
        };
        let total = rows.len().div_ceil(PER_PAGE).max(1);
        let pages: Vec<PageSpec> = rows
            .chunks(PER_PAGE)
            .enumerate()
            .map(|(i, chunk)| {
                let mut c = String::from("BT 11.5 TL 50 750 Td\n");
                for (bold, t) in chunk {
                    c.push_str(&format!("/{} {} Tf ({}) Tj T*\n", if *bold { "F2" } else { "F1" }, if *bold { 11 } else { 9 }, esc(t)));
                }
                c.push_str("ET\n");
                c.push_str(&format!("BT /F1 8 Tf 50 30 Td (Page {} of {}  |  job {}  |  generated by Cindrix Converter) Tj ET\n", i + 1, total, esc(&self.job_id)));
                PageSpec::new([0.0, 0.0, 612.0, 792.0], c).resources("/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >> /F2 << /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold /Encoding /WinAnsiEncoding >> >>")
            })
            .collect();
        build_document(&pages, |_| {})
    }
}
