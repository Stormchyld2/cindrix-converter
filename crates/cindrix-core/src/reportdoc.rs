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
            let mut v = Vec::new();
            for c in checks {
                v.push(format!("- [{:?}{}] {}: {}{}{}", c.status, if c.required { "" } else { ", info" }, c.title, c.reason, c.measured.as_ref().map(|m| format!(" | measured {m}")).unwrap_or_default(), c.expected.as_ref().map(|m| format!(" | expected {m}")).unwrap_or_default()));
                // page-level evidence (page, value, threshold) is part of the finding
                for e in c.evidence.iter().take(60) {
                    v.push(format!("  - {e}"));
                }
                if c.evidence.len() > 60 {
                    v.push(format!("  - ... and {} more (see the JSON report)", c.evidence.len() - 60));
                }
            }
            v
        };
        out.push(("4. Original source findings".into(), {
            let mut t = vec!["These findings describe the original file. Items marked 'measured against your selected settings' compare it with the standard and correction settings chosen for this job; planned corrections (section 5) may change them in the output.".to_string()];
            t.extend(table(&self.source_checks));
            t
        }));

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
            if i.limit.is_none() {
                fc.push("No total-ink limit was configured, so output ink was not checked against a limit; the measurement below is informational only.".into());
            }
            fc.push(format!("Ink: configured limit {}; measured local maximum {:.0}% on page {}; pages over the limit: {}. {}", i.limit.map(|l| format!("{l}%")).unwrap_or_else(|| "none".into()), i.max_tac, i.max_tac_page, if i.pages_over_limit.is_empty() { "none".into() } else { i.pages_over_limit.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ") }, i.method));
        } else {
            fc.push("Output ink coverage was not measured (no ink limit was configured), so no ink statement is made about the output.".into());
        }
        out.push(("9. Fonts, colour and ink".into(), fc));

        let mut eng = vec![format!("Exit code {:?}.", self.gs_exit_code)];
        if self.engine_messages.is_empty() {
            eng.push("The engine printed no warnings or errors.".into());
        }
        if !self.engine_messages.is_empty() {
            let (w, e) = (self.engine_messages.iter().filter(|m| m.level == "warning").map(|m| m.count).sum::<u32>(), self.engine_messages.iter().filter(|m| m.level == "error").map(|m| m.count).sum::<u32>());
            eng.push(format!("{} message line(s) in {} distinct message(s) ({} warning line(s), {} error line(s)); every distinct message is listed.", w + e, self.engine_messages.len(), w, e));
        }
        for m in &self.engine_messages {
            eng.push(format!("- [{}] {}{}", m.level, m.text, if m.count > 1 { format!(" (x{})", m.count) } else { String::new() }));
        }
        eng.push(format!("Arguments: {}", self.gs_args.join(" ")));
        out.push(("10. Engine log and warnings".into(), eng));
        out
    }

    pub fn to_markdown(&self) -> String {
        render_markdown("Cindrix Converter report", &self.sections())
    }

    /// A printable PDF of the same ten sections (text only, Courier).
    pub fn to_pdf(&self) -> Vec<u8> {
        render_pdf(
            "Conversion report",
            &format!("Conversion report | {} | job {} | started {}", std::path::Path::new(&self.source_path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), self.job_id, self.started_at),
            &self.sections(),
        )
    }
}

/// Markdown for a list of (title, lines) sections; shared by the conversion report and the source preflight report.
pub fn render_markdown(title: &str, sections: &[(String, Vec<String>)]) -> String {
    let mut s = format!("# {title}\n");
    for (t, lines) in sections {
        s.push_str(&format!("\n## {t}\n\n"));
        for l in lines {
            s.push_str(&l.replace('\n', " "));
            s.push('\n');
            if !l.starts_with("- ") && !l.starts_with("  - ") {
                s.push('\n');
            }
        }
    }
    s
}

/// Helvetica advance widths (1/1000 em) for ASCII 32..=126, used to wrap proportional text without an external font library.
const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667,
    778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

fn pdf_ascii(t: &str) -> String {
    t.chars()
        .map(|c| match c {
            '\u{2013}' | '\u{2014}' => '-',
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201c}' | '\u{201d}' => '"',
            '\u{00b7}' | '\u{2022}' => '*',
            c if (c as u32) >= 32 && (c as u32) < 127 => c,
            _ => '?',
        })
        .collect()
}

fn text_width(t: &str, size: f64, bold: bool) -> f64 {
    let w: u32 = t.chars().map(|c| if (c as u32) >= 32 && (c as u32) < 127 { HELV[c as usize - 32] as u32 } else { 556 }).sum();
    w as f64 * size / 1000.0 * if bold { 1.06 } else { 1.0 }
}

/// Wrap `t` to `width` points; over-long tokens (hashes, paths) are split by characters.
fn wrap_text(t: &str, size: f64, bold: bool, width: f64) -> Vec<String> {
    wrap_text_w(t, size, bold, width, width)
}

/// As `wrap_text`, with a narrower first line (room taken by a status word or marker).
fn wrap_text_w(t: &str, size: f64, bold: bool, first: f64, width: f64) -> Vec<String> {
    let t = pdf_ascii(t);
    let limit = |n: usize| if n == 0 { first } else { width };
    let mut lines = vec![];
    let mut cur = String::new();
    for word in t.split_whitespace() {
        let mut word = word.to_string();
        while text_width(&word, size, bold) > limit(lines.len()) {
            let mut cut = String::new();
            for ch in word.chars() {
                if text_width(&format!("{cut}{ch}"), size, bold) > limit(lines.len()) {
                    break;
                }
                cut.push(ch);
            }
            if cut.is_empty() {
                break;
            }
            if !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
            }
            word = word[cut.len()..].to_string();
            lines.push(cut);
        }
        let cand = if cur.is_empty() { word.clone() } else { format!("{cur} {word}") };
        if text_width(&cand, size, bold) > limit(lines.len()) && !cur.is_empty() {
            lines.push(std::mem::replace(&mut cur, word));
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
}

fn status_colour(tag: &str) -> (f64, f64, f64) {
    match tag {
        "Pass" => (0.10, 0.50, 0.22),
        "Warning" => (0.72, 0.42, 0.0),
        "Fail" => (0.76, 0.12, 0.12),
        "CannotVerify" => (0.35, 0.35, 0.55),
        _ => (0.3, 0.3, 0.3),
    }
}

/// Count check lines ("- [Status...] ...") per status in a section.
fn status_counts(lines: &[String]) -> [(usize, &'static str); 4] {
    let mut c = [(0usize, "Pass"), (0, "Warning"), (0, "Fail"), (0, "CannotVerify")];
    for l in lines {
        if let Some(r) = l.strip_prefix("- [") {
            for e in c.iter_mut() {
                if r.starts_with(e.1) {
                    e.0 += 1;
                }
            }
        }
    }
    c
}

/// Printable report PDF: Helvetica, a title block, a findings summary, section headings, status-coloured findings with their
/// page-level evidence indented beneath, automatic pagination and "Page X of Y" in every footer. `footer_id` identifies the
/// report (job id, document and scope) on every page.
pub fn render_pdf(title: &str, footer_id: &str, sections: &[(String, Vec<String>)]) -> Vec<u8> {
    const L: f64 = 54.0;
    const W: f64 = 504.0;
    const TOP: f64 = 738.0;
    const BOTTOM: f64 = 62.0;
    struct Seg {
        text: String,
        bold: bool,
        rgb: (f64, f64, f64),
    }
    struct Row {
        segs: Vec<Seg>,
        size: f64,
        indent: f64,
        before: f64,
        rule_above: bool,
        keep_next: bool,
    }
    let mut rows: Vec<Row> = vec![];
    let plain = |t: String, size: f64, bold: bool, rgb| Row { segs: vec![Seg { text: t, bold, rgb }], size, indent: 0.0, before: 0.0, rule_above: false, keep_next: false };
    // title block
    let mut tr = plain(pdf_ascii(title), 20.0, true, (0.05, 0.12, 0.30));
    tr.before = 0.0;
    rows.push(tr);
    for l in wrap_text(footer_id, 9.0, false, W) {
        rows.push(plain(l, 9.0, false, (0.35, 0.35, 0.35)));
    }
    // findings summary (counts of the check lines in every findings section)
    let mut summary: Vec<(String, [(usize, &'static str); 4])> = vec![];
    for (t, lines) in sections {
        if t.to_lowercase().contains("correction") {
            continue;
        }
        let c = status_counts(lines);
        if c.iter().any(|x| x.0 > 0) {
            summary.push((t.clone(), c));
        }
    }
    if !summary.is_empty() {
        let mut h = plain("Findings summary".into(), 12.0, true, (0.05, 0.12, 0.30));
        h.before = 14.0;
        h.rule_above = true;
        h.keep_next = true;
        rows.push(h);
        for (t, c) in &summary {
            let mut segs = vec![Seg { text: format!("{}:   ", pdf_ascii(t.trim_start_matches(|ch: char| ch.is_ascii_digit() || ch == '.' || ch == ' '))), bold: true, rgb: (0.1, 0.1, 0.1) }];
            for (n, tag) in c.iter() {
                let label = if *tag == "CannotVerify" { "could not be verified" } else { *tag };
                segs.push(Seg { text: format!("{n} {label}    "), bold: *n > 0 && *tag != "Pass", rgb: if *n > 0 { status_colour(tag) } else { (0.5, 0.5, 0.5) } });
            }
            rows.push(Row { segs, size: 9.5, indent: 0.0, before: 2.0, rule_above: false, keep_next: false });
        }
    }
    for (t, lines) in sections {
        let mut h = plain(pdf_ascii(t), 12.0, true, (0.05, 0.12, 0.30));
        h.before = 16.0;
        h.rule_above = true;
        h.keep_next = true;
        rows.push(h);
        for l in lines {
            if l.is_empty() {
                continue;
            }
            let sub = l.starts_with("  - ");
            let bullet = l.starts_with("- ");
            let body = if sub { &l[4..] } else if bullet { &l[2..] } else { l.as_str() };
            let (size, indent) = if sub { (8.5, 28.0) } else if bullet { (9.5, 14.0) } else { (9.5, 0.0) };
            // "[Status, info] title: text" -> coloured status word, then the text
            let (tag, rest) = match body.strip_prefix('[').and_then(|r| r.split_once("] ")) {
                Some((t, r)) if ["Pass", "Warning", "Fail", "CannotVerify"].iter().any(|s| t.starts_with(s)) => (Some(t.to_string()), r.to_string()),
                _ => (None, body.to_string()),
            };
            let marker = if sub { "- " } else if bullet && tag.is_none() { "* " } else { "" };
            let lead = match &tag {
                Some(t) => {
                    let word = t.split(',').next().unwrap_or(t).to_string();
                    let info = t.contains("info");
                    let label = match word.as_str() {
                        "CannotVerify" => "COULD NOT VERIFY".to_string(),
                        w => w.to_uppercase(),
                    };
                    Some((format!("{}{}  ", label, if info { " (info)" } else { "" }), status_colour(&word)))
                }
                None => None,
            };
            let lead_w = lead.as_ref().map(|(t, _)| text_width(t, size, true)).unwrap_or(0.0);
            let avail = W - indent - text_width(marker, size, false);
            let all = wrap_text_w(&rest, size, false, (avail - lead_w).max(60.0), avail);
            for (i, w) in all.into_iter().enumerate() {
                let mut segs = vec![];
                if i == 0 {
                    if !marker.is_empty() {
                        segs.push(Seg { text: marker.into(), bold: false, rgb: (0.4, 0.4, 0.4) });
                    }
                    if let Some((t, c)) = &lead {
                        segs.push(Seg { text: t.clone(), bold: true, rgb: *c });
                    }
                }
                segs.push(Seg { text: w, bold: false, rgb: if sub { (0.25, 0.25, 0.25) } else { (0.05, 0.05, 0.05) } });
                let ind = if i == 0 { indent } else { indent + text_width(marker, size, false) };
                rows.push(Row { segs, size, indent: ind, before: if i == 0 { if sub { 1.0 } else { 3.5 } } else { 0.0 }, rule_above: false, keep_next: false });
            }
        }
    }
    // paginate
    let mut pages: Vec<String> = vec![String::new()];
    let mut y = TOP;
    let lh = |r: &Row| r.size * 1.28;
    let mut i = 0;
    while i < rows.len() {
        let r = &rows[i];
        let mut need = r.before + lh(r);
        if r.keep_next {
            if let Some(n) = rows.get(i + 1) {
                need += n.before + lh(n);
            }
        }
        if y - need < BOTTOM && y < TOP {
            pages.push(String::new());
            y = TOP;
        }
        let r = &rows[i];
        let page = pages.last_mut().unwrap();
        if y < TOP || r.before == 0.0 {
            y -= r.before;
        }
        if r.rule_above {
            page.push_str(&format!("0.75 0.78 0.85 RG 0.6 w {:.1} {:.1} m {:.1} {:.1} l S\n", L, y + 3.0, L + W, y + 3.0));
        }
        y -= r.size * 1.05;
        let mut x = L + r.indent;
        for sg in &r.segs {
            page.push_str(&format!("BT /{} {} Tf {:.2} {:.2} {:.2} rg {:.1} {:.1} Td ({}) Tj ET\n", if sg.bold { "F2" } else { "F1" }, r.size, sg.rgb.0, sg.rgb.1, sg.rgb.2, x, y, esc_pdf(&sg.text)));
            x += text_width(&sg.text, r.size, sg.bold);
        }
        y -= r.size * 0.23;
        i += 1;
    }
    let total = pages.len();
    let specs: Vec<PageSpec> = pages
        .into_iter()
        .enumerate()
        .map(|(n, mut c)| {
            c.push_str(&format!("0.75 0.78 0.85 RG 0.6 w {L} 46 m {} 46 l S\n", L + W));
            let foot = wrap_text(footer_id, 7.5, false, W - 90.0).into_iter().next().unwrap_or_default();
            c.push_str(&format!("BT /F1 7.5 Tf 0.35 0.35 0.35 rg {L} 34 Td ({}) Tj ET\n", esc_pdf(&foot)));
            let label = format!("Page {} of {}", n + 1, total);
            c.push_str(&format!("BT /F2 8 Tf 0.2 0.2 0.2 rg {:.1} 34 Td ({label}) Tj ET\n", L + W - text_width(&label, 8.0, true)));
            c.push_str(&format!("BT /F1 7 Tf 0.5 0.5 0.5 rg {L} 24 Td (Generated by Cindrix Converter. A measurement report, not a certification.) Tj ET\n"));
            PageSpec::new([0.0, 0.0, 612.0, 792.0], c).resources("/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >> /F2 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >> >>")
        })
        .collect();
    build_document(&specs, |_| {})
}

fn esc_pdf(t: &str) -> String {
    let mut o = String::new();
    for c in pdf_ascii(t).chars() {
        if matches!(c, '(' | ')' | '\\') {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

/// The source preflight report (before any conversion). It is a measurement of the SOURCE file against the selected
/// configuration: nothing was converted, so nothing is said about an output file.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreflightReport {
    pub generated_at: String,
    pub path: String,
    pub mode: String,
    pub options: crate::options::ConversionOptions,
    pub printer_name: Option<String>,
    pub inspection: crate::inspect::PdfInspection,
    pub checks: Vec<CheckResult>,
    pub ink: Option<crate::analysis::InkReport>,
    pub remedies: Vec<crate::remedies::Remedy>,
}

impl PreflightReport {
    pub fn sections(&self) -> Vec<(String, Vec<String>)> {
        let o = &self.options;
        let src = self.mode == "source";
        let i = &self.inspection;
        let yn = |b: bool| if b { "yes" } else { "no" };
        let failed = self.checks.iter().filter(|c| c.required && c.status == S::Fail).count();
        let warn = self.checks.iter().filter(|c| c.status == S::Warning).count();
        let unver = self.checks.iter().filter(|c| c.required && c.status == S::CannotVerify).count();
        let mut out: Vec<(String, Vec<String>)> = vec![];
        out.push(("1. What this report is".into(), vec![
            if src { "Source preflight: the file below was measured BEFORE conversion against the selected configuration. This preflight did not generate or assess any output file, so it makes no statement about one. A previous conversion of this file may have produced an output; that conversion has its own conversion report.".to_string() } else { "Preflight of an existing file against the selected standard and profile. It is not a conversion report.".to_string() },
            format!("- Required checks failed: {failed}; warnings: {warn}; required checks that could not be verified: {unver}"),
            "- Independent standards validation was not performed by a preflight. A PDF/X identifier or Ghostscript exit code is not evidence of compliance.".into(),
            "- The file was only read; it is never modified.".into(),
            if src { "- These findings describe how suitable the SOURCE is for the selected configuration. They are not an independent determination that any output would comply with the output standard.".into() } else { "- These findings measure the file against the selected configuration; they are not a certification.".into() },
        ]));
        out.push(("2. File".into(), vec![
            format!("- Path: {}", self.path),
            format!("- Generated: {}", self.generated_at),
            format!("- {} pages, {} bytes, PDF {}{}", i.page_count, i.size_bytes, i.header_version, i.gts_pdfx_version.as_ref().map(|v| format!(", declares {v}")).unwrap_or_default()),
            format!("- Encrypted: {}; fonts {} ({} not embedded); images {}", yn(i.encrypted), i.fonts.len(), i.fonts.iter().filter(|f| !f.embedded).count(), i.images.len()),
        ]));
        out.push(("3. Configuration measured against".into(), vec![
            format!("- Standard {}; colour mode {:?}; strict {}", o.standard.label(), o.color_mode, yn(o.strict)),
            format!("- Destination profile: {}", o.icc.as_ref().map(|x| x.display_name().to_string()).unwrap_or_else(|| "none".into())),
            format!("- Printer profile: {}", self.printer_name.clone().unwrap_or_else(|| "none".into())),
            format!("- Effective resolution limits (ppi): minimum {} colour / {} gray / {} mono (0 = not checked; {}); maximum {} ({})", o.min_effective_ppi_warn, o.min_effective_ppi_gray, o.min_effective_ppi_mono, if o.min_effective_ppi_enforced { "required" } else { "advisory" }, o.max_effective_ppi_warn, if o.max_effective_ppi_enforced { "required" } else { "advisory / unset" }),
            format!("- Total-ink limit {}", o.tac_limit.map(|t| format!("{t}%")).unwrap_or_else(|| "none".into())),
        ]));
        let findings: Vec<String> = self.checks.iter().flat_map(|c| {
            let mut v = vec![format!("- [{:?}{}] {}{}: {}{}{}", c.status, if c.required { "" } else { ", info" }, c.title, if c.against_config { " (measured against your selected settings)" } else { "" }, c.reason, c.measured.as_ref().map(|m| format!(" | measured {m}")).unwrap_or_default(), c.expected.as_ref().map(|m| format!(" | expected {m}")).unwrap_or_default())];
            v.extend(c.evidence.iter().take(200).map(|e| format!("  - {e}")));
            v
        }).collect();
        out.push(("4. Findings".into(), if findings.is_empty() { vec!["(none recorded)".into()] } else { findings }));
        let planned: Vec<String> = self.remedies.iter().map(|r| format!("- [{:?}] {}: {}", r.category, r.title, r.finding)).collect();
        out.push(("5. Planned corrections (not yet applied)".into(), if planned.is_empty() { vec!["None planned.".into()] } else { planned }));
        out.push(("6. Ink coverage of the SOURCE".into(), match &self.ink {
            Some(k) => vec![
                format!("- Measured on the source file before conversion: local maximum {:.0}% on page {}; configured limit {}; pages over the limit: {}.", k.max_tac, k.max_tac_page, k.limit.map(|l| format!("{l}%")).unwrap_or_else(|| "none".into()), if k.pages_over_limit.is_empty() { "none".into() } else { k.pages_over_limit.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ") }),
                "- This is NOT a measurement of the converted output: conversion changes ink values, and the output is measured again after conversion. It does not show that the output meets the limit.".into(),
                format!("- Method: {}", k.method),
            ],
            None => vec!["Source ink coverage was not measured (no ink limit was configured). No ink statement is made about the source or about any output.".into()],
        }));
        let mut imgs: Vec<String> = i.images.iter().filter(|m| m.ppi_x.is_some()).take(500).map(|m| format!("- p{} {} {}x{} px, {} bpc, {}: {:.1} ppi at placed size{}", m.page, m.name, m.width, m.height, m.bpc, m.color_space, m.ppi_x.unwrap_or(0.0).min(m.ppi_y.unwrap_or(f64::MAX)), match (m.placed_w_pt, m.placed_h_pt) { (Some(w), Some(h)) => format!(" ({:.2} x {:.2} in)", w / 72.0, h / 72.0), _ => String::new() })).collect();
        if imgs.is_empty() {
            imgs.push("No image with a determinable placed size.".into());
        } else if i.images.len() > 500 {
            imgs.push(format!("... {} more image(s) not listed", i.images.len() - 500));
        }
        out.push(("7. Images and effective resolution".into(), imgs));
        out
    }

    pub fn to_markdown(&self) -> String {
        render_markdown(if self.mode == "source" { "Cindrix Converter source preflight report" } else { "Cindrix Converter output preflight report" }, &self.sections())
    }

    pub fn to_pdf(&self) -> Vec<u8> {
        render_pdf(
            if self.mode == "source" { "Source preflight report" } else { "Output preflight report" },
            &format!("{} | {} | generated {}", if self.mode == "source" { "Source preflight" } else { "Output preflight" }, std::path::Path::new(&self.path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), self.generated_at),
            &self.sections(),
        )
    }
}
