//! The conversion pipeline:
//! inventory/source preflight -> option & profile checks -> Ghostscript job ->
//! geometry restoration -> independent output inspection -> render checks ->
//! policy decision -> atomic no-clobber publish -> report.
//!
//! The source file is only ever read. Outputs are written to a temp file in
//! the destination folder and renamed into place after the decision.

use crate::analysis;
use crate::checks::{self, OutputCtx};
use crate::geometry::{self, BoxDiff};
use crate::gs::{self, GsEngine, TESTED_VERSION};
use crate::icc;
use crate::inspect::{self, BoxEdit, PdfInspection};
use crate::options::*;
use crate::presets::PrinterProfile;
use crate::report::*;
use crate::types::{CheckResult, CheckStatus as S, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
pub enum Naming {
    /// `<stem><suffix>.pdf`
    Suffix(String),
    /// Same file name in a different folder.
    Original,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Collision {
    /// Append " (2)", " (3)" ... never overwrite.
    Number,
    /// Fail the job.
    Fail,
    /// Replace an existing OUTPUT file. Requires `overwrite_approved`.
    Overwrite,
}

#[derive(Debug, Clone)]
pub struct JobSpec {
    pub id: String,
    pub input: PathBuf,
    pub output_dir: PathBuf,
    pub naming: Naming,
    pub collision: Collision,
    pub overwrite_approved: bool,
    pub options: ConversionOptions,
    pub printer: Option<PrinterProfile>,
    pub verapdf: Option<PathBuf>,
    pub temp_root: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub job_id: String,
    pub phase: String,
    pub page: u32,
    pub total: u32,
    pub message: String,
}

pub fn iso_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    // civil from days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y, m, d, rem / 3600, (rem % 3600) / 60, rem % 60)
}

pub fn new_job_id() -> String {
    use std::sync::atomic::AtomicU64;
    static N: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    format!("{:x}-{:x}-{:x}", t, std::process::id(), N.fetch_add(1, Ordering::SeqCst))
}

fn canon(p: &Path) -> PathBuf {
    if let Ok(c) = std::fs::canonicalize(p) {
        return c;
    }
    match (p.parent().and_then(|d| std::fs::canonicalize(d).ok()), p.file_name()) {
        (Some(d), Some(n)) => d.join(n),
        _ => p.to_path_buf(),
    }
}

fn key(p: &Path) -> String {
    let s = canon(p).to_string_lossy().to_string();
    if cfg!(windows) { s.to_lowercase() } else { s }
}

pub fn same_file(a: &Path, b: &Path) -> bool {
    if key(a) == key(b) {
        return true;
    }
    // hard links / junction aliases: compare metadata identity where available
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(x), Ok(y)) = (std::fs::metadata(a), std::fs::metadata(b)) {
            return x.dev() == y.dev() && x.ino() == y.ino();
        }
    }
    false
}

/// Allocation result: the chosen path plus the unnumbered base name, so publishing can continue
/// numbering (`Base`, `Base (2)`, `Base (3)` ...) if another job takes the name first.
pub struct Allocation {
    pub path: PathBuf,
    pub base: String,
    pub number: u32,
}

/// Compute the target output path honouring naming and collision policy.
pub fn resolve_output(spec: &JobSpec) -> Result<PathBuf> {
    resolve_allocation(spec).map(|a| a.path)
}

pub fn resolve_allocation(spec: &JobSpec) -> Result<Allocation> {
    let stem = spec.input.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "output".into());
    let base = match &spec.naming {
        // earlier conversions' suffixes and collision numbers are folded away, so re-converting an output
        // yields `X_converted (2)` rather than `X_converted_converted`
        Naming::Suffix(s) => crate::naming::output_base(&stem, s),
        Naming::Original => stem.clone(),
    };
    if base.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        return Err("The output name contains characters that are not allowed in file names.".into());
    }
    let first = spec.output_dir.join(format!("{}.pdf", base));
    if same_file(&first, &spec.input) && !(spec.collision == Collision::Number && matches!(spec.naming, Naming::Suffix(_))) {
        return Err("The output would overwrite the source file. Choose another output folder or a name suffix.".into());
    }
    if !first.exists() {
        return Ok(Allocation { path: first, base, number: 1 });
    }
    match spec.collision {
        Collision::Fail => Err(format!("Output already exists: {}", first.display())),
        Collision::Overwrite => {
            if spec.overwrite_approved { Ok(Allocation { path: first, base, number: 1 }) } else { Err("Overwriting an existing output needs explicit approval.".into()) }
        }
        Collision::Number => {
            for n in 2..10_000u32 {
                let c = spec.output_dir.join(format!("{}.pdf", crate::naming::numbered(&base, n)));
                if same_file(&c, &spec.input) {
                    continue;
                }
                if !c.exists() {
                    return Ok(Allocation { path: c, base, number: n });
                }
            }
            Err("Could not find a free output name.".into())
        }
    }
}

enum Pub {
    Done,
    Exists,
}

/// Move `tmp` to `dst` without replacing an existing file.
fn publish_no_clobber(tmp: &Path, dst: &Path) -> Result<Pub> {
    match std::fs::hard_link(tmp, dst) {
        Ok(()) => {
            let _ = std::fs::remove_file(tmp);
            Ok(Pub::Done)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(Pub::Exists),
        Err(_) => {
            // file system without hard links: reserve the name atomically, then rename over our placeholder
            match std::fs::OpenOptions::new().write(true).create_new(true).open(dst) {
                Ok(_) => {
                    std::fs::rename(tmp, dst).map_err(|e| format!("cannot publish output: {e}"))?;
                    Ok(Pub::Done)
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(Pub::Exists),
                Err(e) => Err(format!("cannot create output {}: {e}", dst.display())),
            }
        }
    }
}

fn tail(s: &str, n: usize) -> String {
    let lines: Vec<&str> = s.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

struct Timer {
    marks: Vec<(String, u64)>,
    t: Instant,
}
impl Timer {
    fn lap(&mut self, name: &str) {
        self.marks.push((name.into(), self.t.elapsed().as_millis() as u64));
        self.t = Instant::now();
    }
}

fn tool_info(engine: &GsEngine) -> ToolInfo {
    ToolInfo {
        app: format!("Cindrix Converter core {}", env!("CARGO_PKG_VERSION")),
        ghostscript: engine.version.clone(),
        ghostscript_origin: engine.origin.clone(),
        ghostscript_tested_version: engine.version == TESTED_VERSION,
        inspector: "lopdf 0.48".into(),
        platform: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
    }
}

fn rejected(mut r: ConversionReport) -> ConversionReport {
    r.config_rejected = true;
    r
}

fn fail_report(spec: &JobSpec, engine: &GsEngine, started: String, t0: Instant, status: JobStatus, reason: impl Into<String>, mut r: Option<ConversionReport>) -> ConversionReport {
    let reason = reason.into();
    if let Some(mut rep) = r.take() {
        rep.status = status;
        rep.status_reason = reason;
        rep.readiness = Readiness::NotReady;
        rep.elapsed_ms = t0.elapsed().as_millis() as u64;
        return rep;
    }
    ConversionReport {
        schema: REPORT_SCHEMA,
        job_id: spec.id.clone(),
        started_at: started,
        elapsed_ms: t0.elapsed().as_millis() as u64,
        tool: tool_info(engine),
        source_path: spec.input.display().to_string(),
        source_size: std::fs::metadata(&spec.input).map(|m| m.len()).unwrap_or(0),
        source_sha256_before: String::new(),
        source_sha256_after: String::new(),
        source_unchanged: true,
        output_path: None,
        output_size: None,
        output_sha256: None,
        validated_sha256: None,
        options: spec.options.clone(),
        printer_profile: spec.printer.as_ref().map(|p| (p.id.clone(), p.version)),
        status,
        readiness: Readiness::NotReady,
        status_reason: reason,
        config_rejected: false,
        validation: Default::default(),
        marked_unverified: false,
        source_checks: vec![],
        output_checks: vec![],
        geometry_repairs: vec![],
        planned_corrections: vec![],
        applied_corrections: vec![],
        geometry_remaining: vec![],
        fonts: vec![],
        engine_messages: vec![],
        gs_args: vec![],
        gs_exit_code: None,
        gs_stdout_tail: String::new(),
        gs_stderr_tail: String::new(),
        ink: None,
        visual_compare: None,
        validator: None,
        source_inspection: None,
        output_inspection: None,
        phase_ms: vec![],
    }
}

struct Cleanup {
    paths: Vec<PathBuf>,
    dirs: Vec<PathBuf>,
}
impl Drop for Cleanup {
    fn drop(&mut self) {
        for p in &self.paths {
            let _ = std::fs::remove_file(p);
        }
        for d in &self.dirs {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}

/// Run one conversion job. Never panics on bad input; all failures are in the report.
pub fn run_job(engine: &GsEngine, spec: &JobSpec, cancel: &AtomicBool, emit: &mut dyn FnMut(Progress)) -> ConversionReport {
    let t0 = Instant::now();
    let started = iso_now();
    let mut timer = Timer { marks: vec![], t: Instant::now() };
    let mut say = |phase: &str, page: u32, total: u32, msg: &str| {
        emit(Progress { job_id: spec.id.clone(), phase: phase.into(), page, total, message: msg.into() });
    };
    let o = &spec.options;
    let canceled = || cancel.load(Ordering::SeqCst);

    say("inspecting", 0, 0, "Checking options and source");
    if let Err(e) = engine.require_ready() {
        return fail_report(spec, engine, started, t0, JobStatus::Failed, e, None);
    }
    let conflicts = o.validate();
    if !conflicts.is_empty() {
        let msg = conflicts.iter().map(|c| c.message.clone()).collect::<Vec<_>>().join(" ");
        return rejected(fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Incompatible options: {msg}"), None));
    }
    if let Some(p) = &spec.printer {
        let bad = p.incompatibilities(o);
        if !bad.is_empty() {
            let msg = bad.iter().map(|c| c.message.clone()).collect::<Vec<_>>().join(" ");
            return rejected(fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Incompatible profile and settings: {msg}"), None));
        }
    }
    if !spec.input.is_file() {
        return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Source file not found: {}", spec.input.display()), None);
    }
    let alloc = match resolve_allocation(spec) {
        Ok(t) => t,
        Err(e) => return fail_report(spec, engine, started, t0, JobStatus::Failed, e, None),
    };
    if let Err(e) = std::fs::create_dir_all(&spec.output_dir) {
        return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Cannot create output folder: {e}"), None);
    }
    let tmp_out = spec.output_dir.join(format!(".cindrix-{}.tmp.pdf", spec.id));
    // writability probe (denied output is reported before any work)
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp_out) {
        Ok(_) => {}
        Err(e) => return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Cannot write to the output folder {}: {e}", spec.output_dir.display()), None),
    }
    let job_dir = spec.temp_root.join(format!("cindrix-{}", spec.id));
    let mut cleanup = Cleanup { paths: vec![tmp_out.clone()], dirs: vec![job_dir.clone()] };
    if let Err(e) = std::fs::create_dir_all(&job_dir) {
        return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Cannot create temp folder: {e}"), None);
    }

    // source hash + inspection
    let sha_before = match icc::sha256_file(&spec.input) {
        Ok(h) => h,
        Err(e) => return fail_report(spec, engine, started, t0, JobStatus::Failed, e, None),
    };
    let src = match inspect::inspect_pdf(&spec.input) {
        Ok(i) => i,
        Err(e) => return fail_report(spec, engine, started, t0, JobStatus::Failed, e, None),
    };
    timer.lap("inspect source");
    let total = src.page_count;
    let geo_problems = geometry::plan_problems(&src.pages, o);
    if !geo_problems.is_empty() {
        return rejected(fail_report(spec, engine, started, t0, JobStatus::Failed, format!("The requested page geometry cannot be applied: {}", geo_problems.join(" ")), None));
    }
    let unknown_fonts = checks::unknown_unembedded(&src);
    if !unknown_fonts.is_empty() && !o.allow_font_substitution {
        let names = unknown_fonts.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", ");
        return rejected(fail_report(
            spec,
            engine,
            started,
            t0,
            JobStatus::Failed,
            format!("Not started: these fonts are not embedded in the source and have no known equivalent: {names}. The engine would have to guess a replacement. Acknowledge the substitution in the settings to proceed, or re-export the document with the fonts embedded."),
            None,
        ));
    }
    let src_checks = checks::source_checks(&src, o, spec.printer.as_ref());

    let mut report = fail_report(spec, engine, started.clone(), t0, JobStatus::Failed, "in progress", None);
    report.source_sha256_before = sha_before.clone();
    report.planned_corrections = crate::remedies::remedies(&src_checks, o);
    report.source_checks = src_checks;
    report.source_inspection = Some(src.clone());

    if canceled() {
        return fail_report(spec, engine, started, t0, JobStatus::Canceled, "Canceled before conversion.", Some(report));
    }

    // ICC profile: identity guard, then copy to an ASCII path in the job folder
    let mut profile_copy: Option<PathBuf> = None;
    let mut src_icc_sha: Option<String> = None;
    if let Some(r) = &o.icc {
        let info = match icc::parse_file(&r.path) {
            Ok(i) => i,
            Err(e) => return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("ICC profile {}: {}", r.path.display(), e), Some(report)),
        };
        if info.sha256 != r.sha256 {
            return fail_report(spec, engine, started, t0, JobStatus::Failed, "The ICC profile file changed since it was imported (hash mismatch); re-import it.", Some(report));
        }
        if info.components != r.components {
            return fail_report(spec, engine, started, t0, JobStatus::Failed, "ICC profile component count does not match the library entry.", Some(report));
        }
        let want = match o.color_mode {
            ColorMode::Cmyk => 4,
            ColorMode::Rgb => 3,
            ColorMode::Gray => 1,
            ColorMode::Preserve => info.components,
        };
        if info.components != want {
            return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("ICC profile has {} components but the colour mode needs {}.", info.components, want), Some(report));
        }
        let dst = job_dir.join("profile.icc");
        if let Err(e) = std::fs::copy(&r.path, &dst) {
            return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Cannot stage ICC profile: {e}"), Some(report));
        }
        if icc::sha256_file(&dst).ok().as_deref() != Some(info.sha256.as_str()) {
            return fail_report(spec, engine, started, t0, JobStatus::Failed, "Staged ICC profile differs from the selected profile.", Some(report));
        }
        src_icc_sha = Some(info.sha256);
        profile_copy = Some(dst);
    }

    // optional separate output-intent profile (gray content under a CMYK/RGB printing condition)
    let mut intent_copy: Option<PathBuf> = None;
    if let Some(r) = &o.output_intent_icc {
        let info = match icc::parse_file(&r.path) {
            Ok(i) => i,
            Err(e) => return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Output-intent profile {}: {}", r.path.display(), e), Some(report)),
        };
        if info.sha256 != r.sha256 {
            return fail_report(spec, engine, started, t0, JobStatus::Failed, "The output-intent ICC profile file changed since it was imported (hash mismatch); re-import it.", Some(report));
        }
        let dst = job_dir.join("intent.icc");
        if let Err(e) = std::fs::copy(&r.path, &dst) {
            return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Cannot stage the output-intent profile: {e}"), Some(report));
        }
        if icc::sha256_file(&dst).ok().as_deref() != Some(info.sha256.as_str()) {
            return fail_report(spec, engine, started, t0, JobStatus::Failed, "Staged output-intent profile differs from the selected profile.", Some(report));
        }
        src_icc_sha = Some(info.sha256);
        intent_copy = Some(dst);
    }

    // default source profiles for untagged content (R03): same identity guard, staged to ASCII paths
    let mut source_profiles: Vec<(&'static str, PathBuf)> = Vec::new();
    for (sw, file, want, r) in [
        ("DefaultRGBProfile", "src_rgb.icc", 3u8, &o.source_rgb_icc),
        ("DefaultGrayProfile", "src_gray.icc", 1u8, &o.source_gray_icc),
        ("DefaultCMYKProfile", "src_cmyk.icc", 4u8, &o.source_cmyk_icc),
    ] {
        let Some(r) = r else { continue };
        let info = match icc::parse_file(&r.path) {
            Ok(i) => i,
            Err(e) => return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Source profile {}: {}", r.path.display(), e), Some(report)),
        };
        if info.sha256 != r.sha256 {
            return fail_report(spec, engine, started, t0, JobStatus::Failed, "A default source ICC profile changed since it was imported (hash mismatch); re-import it.", Some(report));
        }
        if info.components != want {
            return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Default source profile {} has {} components but {} needs {}.", r.description, info.components, sw, want), Some(report));
        }
        let dst = job_dir.join(file);
        if let Err(e) = std::fs::copy(&r.path, &dst) {
            return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Cannot stage source profile: {e}"), Some(report));
        }
        if icc::sha256_file(&dst).ok().as_deref() != Some(info.sha256.as_str()) {
            return fail_report(spec, engine, started, t0, JobStatus::Failed, "Staged source profile differs from the selected profile.", Some(report));
        }
        source_profiles.push((sw, dst));
    }

    // plan + run
    let title = spec.input.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let prefix_file = job_dir.join(match o.standard {
        s if s.is_x() => "pdfx_def.ps",
        s if s.is_a() => "pdfa_def.ps",
        _ => "prefix.ps",
    });
    let plan = build_plan(
        o,
        &PlanPaths { input: &spec.input, output: &tmp_out, job_dir: &job_dir, prefix_file: &prefix_file, profile_copy: profile_copy.as_deref(), intent_copy: intent_copy.as_deref(), source_profiles: &source_profiles, title: &title },
    );
    if let Err(e) = std::fs::write(&prefix_file, &plan.prefix_ps) {
        return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Cannot write job prefix: {e}"), Some(report));
    }
    report.gs_args = plan.args.iter().map(|a| a.to_string_lossy().to_string()).collect();
    say("converting", 0, total, "Running Ghostscript");
    let outcome = {
        let mut on_page = |n: u32| say("converting", n.min(total), total, "Converting pages");
        gs::run(engine, &plan.args, cancel, None, &mut on_page)
    };
    let outcome = match outcome {
        Ok(o) => o,
        Err(e) => return fail_report(spec, engine, started, t0, JobStatus::Failed, e, Some(report)),
    };
    // report pages seen as a final progress tick
    say("converting", outcome.pages_seen.min(total), total, "Ghostscript finished");
    report.gs_exit_code = outcome.exit_code;
    report.gs_stdout_tail = tail(&outcome.stdout, 40);
    report.gs_stderr_tail = tail(&outcome.stderr, 40);
    timer.lap("convert");
    if outcome.canceled {
        return fail_report(spec, engine, started, t0, JobStatus::Canceled, "Canceled by user; temporary output removed.", Some(report));
    }
    if outcome.exit_code != Some(0) {
        let msg = outcome.stderr.lines().chain(outcome.stdout.lines()).filter(|l| l.contains("Error") || l.contains("error") || l.contains("Unrecoverable")).take(3).collect::<Vec<_>>().join(" | ");
        return fail_report(
            spec,
            engine,
            started,
            t0,
            JobStatus::Failed,
            format!("Ghostscript failed (exit code {:?}). {}", outcome.exit_code, msg),
            Some(report),
        );
    }
    let out_len = std::fs::metadata(&tmp_out).map(|m| m.len()).unwrap_or(0);
    if out_len < 100 {
        return fail_report(spec, engine, started, t0, JobStatus::Failed, "Ghostscript exited normally but produced no usable output file.", Some(report));
    }

    // inspect candidate (independent parser), restore geometry
    say("validating", 0, total, "Inspecting output and restoring page boxes");
    let mut out_insp = match inspect::inspect_pdf(&tmp_out) {
        Ok(i) => i,
        Err(e) => return fail_report(spec, engine, started, t0, JobStatus::Failed, format!("Output could not be read back: {e}"), Some(report)),
    };
    let mut notes: Vec<String> = vec![];
    let expected: Vec<geometry::ExpectedPage> = src.pages.iter().map(|p| geometry::expected_for(p, o)).collect();
    for e in &expected {
        notes.extend(e.notes.iter().cloned());
    }
    notes.sort();
    notes.dedup();
    let mut diffs = compute_diffs(&src, &out_insp, &expected);
    let initial_diffs = diffs.clone();
    if !diffs.is_empty() && src.page_count == out_insp.page_count && o.preserve_trim_bleed {
        let only_boxes = diffs.iter().all(|d| d.name != "Page size");
        if only_boxes {
            let edits: Vec<BoxEdit> = out_insp
                .pages
                .iter()
                .zip(expected.iter())
                .map(|(op, e)| geometry::to_user_space(e.boxes.as_ref().unwrap(), op))
                .collect();
            let fixed = job_dir.join("boxes.pdf");
            match inspect::rewrite_boxes(&tmp_out, &fixed, &edits) {
                Ok(()) => {
                    // never trust the repair: re-inspect the rewritten file independently
                    match inspect::inspect_pdf(&fixed) {
                        Ok(re) => {
                            let after = compute_diffs(&src, &re, &expected);
                            for d in &diffs {
                                let original = src.pages.get(d.page as usize - 1).and_then(|p| match d.name.as_str() {
                                    "TrimBox" => p.trim,
                                    "BleedBox" => p.bleed,
                                    "ArtBox" => p.art,
                                    "CropBox" => p.crop,
                                    _ => None,
                                });
                                report.geometry_repairs.push(format!(
                                    "p{} {}: original source {}; authorised target {}; raw engine output {}; written to the authorised target and re-inspected",
                                    d.page,
                                    d.name,
                                    original.map(geometry::fmt_box).unwrap_or_else(|| "absent".into()),
                                    d.expected.map(geometry::fmt_box).unwrap_or_else(|| "absent".into()),
                                    d.actual.map(geometry::fmt_box).unwrap_or_else(|| "absent".into())
                                ));
                            }
                            if std::fs::copy(&fixed, &tmp_out).is_ok() {
                                out_insp = re;
                                diffs = after;
                            }
                        }
                        Err(e) => report.geometry_repairs.push(format!("box restoration produced an unreadable file ({e}); discarded")),
                    }
                }
                Err(e) => report.geometry_repairs.push(format!("box restoration failed: {e}")),
            }
        }
    }
    // structured record of what was corrected (A04/L): reconstruction of a box the source never had is kept apart from
    // restoration of an existing source box that Ghostscript dropped
    {
        let still: std::collections::HashSet<(u32, String)> = diffs.iter().map(|d| (d.page, d.name.clone())).collect();
        let mut groups: std::collections::BTreeMap<(String, String), Vec<(u32, String)>> = Default::default();
        for d in initial_diffs.iter().filter(|d| !still.contains(&(d.page, d.name.clone()))) {
            let had = src.pages.get(d.page as usize - 1).map(|p| match d.name.as_str() {
                "TrimBox" => p.trim.is_some(),
                "BleedBox" => p.bleed.is_some(),
                "ArtBox" => p.art.is_some(),
                "CropBox" => p.crop.is_some(),
                _ => true,
            }).unwrap_or(true);
            let (kind, title) = if geometry::selected(o, d.page) && d.name != "Page size" {
                ("geometrySet".to_string(), format!("{} set to the owner-specified geometry", d.name))
            } else if d.expected.is_none() {
                ("artBoxRemoved".to_string(), format!("{} removed (PDF/X allows TrimBox or ArtBox, not both)", d.name))
            } else if had {
                ("boxRestored".to_string(), format!("{} restored from the source (Ghostscript dropped it)", d.name))
            } else {
                ("trimReconstructed".to_string(), format!("{} reconstructed (the source had none)", d.name))
            };
            groups.entry((kind, title)).or_default().push((d.page, d.describe()));
        }
        for ((kind, title), items) in groups {
            let pages: Vec<u32> = items.iter().map(|x| x.0).collect();
            let detail = match kind.as_str() {
                "trimReconstructed" => format!("Reconstructed from the owner-configured bleed offset of {} in (MediaBox inset). Boundary metadata only: no artwork was cropped, scaled or added.", o.bleed_inches),
                "geometrySet" => "Written from the owner-specified geometry (metadata only: no artwork was scaled, cropped, moved or created; the MediaBox is unchanged). The final file was re-inspected and compared with the intended geometry.".to_string(),
                "boxRestored" => "The box existed in the source and is written back with the source values after conversion; the final file was re-inspected.".to_string(),
                _ => "Removed to satisfy the PDF/X rule; TrimBox is kept.".to_string(),
            };
            report.applied_corrections.push(crate::report::AppliedCorrection {
                kind,
                title,
                detail,
                page_ranges: crate::report::page_ranges(&pages),
                pages,
                per_page: items.into_iter().map(|x| x.1).collect(),
            });
        }
        if !matches!(o.color_mode, ColorMode::Preserve) {
            report.applied_corrections.push(crate::report::AppliedCorrection {
                kind: "colorConverted".into(),
                title: format!("Content converted to {:?}{}", o.color_mode, o.icc.as_ref().map(|i| format!(" using {}", i.description)).unwrap_or_default()),
                detail: "Conversion by Ghostscript through the selected ICC profile; verify colours in the converted preview or a printer proof.".into(),
                pages: vec![],
                page_ranges: "all".into(),
                per_page: vec![],
            });
        }
    }
    timer.lap("geometry");
    if canceled() {
        return fail_report(spec, engine, started, t0, JobStatus::Canceled, "Canceled by user; temporary output removed.", Some(report));
    }

    // render comparison
    say("validating", 0, total, "Comparing rendered pages");
    let cmp = match analysis::compare_visual(engine, &spec.input, &tmp_out, cancel, &mut |i| say("validating", i as u32, total, "Comparing rendered pages")) {
        Ok(c) => Some(c),
        Err(e) if e == "canceled" => return fail_report(spec, engine, started, t0, JobStatus::Canceled, "Canceled by user; temporary output removed.", Some(report)),
        Err(e) => {
            report.gs_stderr_tail.push_str(&format!("\n[render comparison failed: {e}]"));
            None
        }
    };
    timer.lap("render compare");

    // ink analysis
    let ink = if o.tac_limit.is_some() {
        say("analyzing", 0, total, "Measuring ink coverage");
        match analysis::analyze_ink(engine, &tmp_out, o.tac_limit, cancel, &mut |i| say("analyzing", i as u32, total, "Measuring ink coverage")) {
            Ok(r) => Some(r),
            Err(e) if e == "canceled" => return fail_report(spec, engine, started, t0, JobStatus::Canceled, "Canceled by user; temporary output removed.", Some(report)),
            Err(e) => {
                report.gs_stderr_tail.push_str(&format!("\n[ink analysis failed: {e}]"));
                None
            }
        }
    } else {
        None
    };
    timer.lap("ink");

    // everything below (inspection, ink, validator) examines these exact bytes; publishing must not change them
    report.validated_sha256 = icc::sha256_file(&tmp_out).ok();
    // optional independent validator (PDF/A only)
    let (validator, validator_error) = match (&spec.verapdf, crate::validator::flavour(o.standard)) {
        (Some(cli), Some(_)) => match crate::validator::run_verapdf(cli, &tmp_out, o.standard) {
            Ok(r) => (Some(r), None),
            Err(e) => (None, Some(e)),
        },
        _ => (None, None),
    };
    let flavour = crate::validator::flavour(o.standard);
    let validation = match (&validator, &validator_error, flavour, &spec.verapdf) {
        (Some(v), _, _, _) => ValidationNote {
            outcome: if v.compliant { "passed" } else { "failed" }.into(),
            reason: format!("{} {} validated the output against {}: {}", v.tool, v.version, v.flavour, v.summary),
        },
        (None, Some(e), _, _) => ValidationNote { outcome: "unavailable".into(), reason: format!("The validator was found but could not run: {e}") },
        (None, None, Some(_), None) => ValidationNote {
            outcome: "unavailable".into(),
            reason: "A PDF/A validator (veraPDF with its Java runtime) was not found: it is expected in the application's validators folder (or the path set in Settings) and neither exists.".into(),
        },
        (None, None, None, _) if o.standard.is_x() => ValidationNote {
            outcome: "notPerformed".into(),
            reason: format!("No independent validator exists in this application for {}; veraPDF validates PDF/A only. The result stays unverified.", o.standard.label()),
        },
        _ => ValidationNote { outcome: "notPerformed".into(), reason: "A plain PDF carries no standards claim, so no validator was run.".into() },
    };

    let subs = checks::parse_substitutions(&format!("{}\n{}", outcome.stdout, outcome.stderr));
    let out_checks = checks::output_checks(&OutputCtx {
        opts: o,
        printer: spec.printer.as_ref(),
        src: &src,
        out: &out_insp,
        geometry: &diffs,
        geometry_notes: &notes,
        compare: cmp.as_deref(),
        ink: ink.as_ref(),
        run: &outcome,
        validator: validator.as_ref(),
        validator_error: validator_error.as_deref(),
        src_icc_sha: src_icc_sha.as_deref(),
        substitutions: &subs,
    });
    timer.lap("checks");

    // original must be untouched
    let sha_after = icc::sha256_file(&spec.input).unwrap_or_default();
    let unchanged = sha_after == sha_before;
    let mut all_out = out_checks;
    all_out.push(
        CheckResult::new("out.source_intact", "Source file unchanged", if unchanged { S::Pass } else { S::Fail }, "SHA-256 of the source before and after the job")
            .measured(sha_after.clone())
            .expected(sha_before.clone())
            .tool("sha2"),
    );

    let readiness_all: Vec<CheckResult> = report.source_checks.iter().filter(|c| c.status == S::Fail).cloned().chain(all_out.iter().cloned()).collect();
    let readiness = checks::readiness(&readiness_all, o.standard);
    let blocking: Vec<&CheckResult> = checks::blocking(&all_out, o.strict).into_iter().chain(report.source_checks.iter().filter(|c| c.status == S::Fail && c.required)).collect();
    let warnings = all_out.iter().chain(report.source_checks.iter()).filter(|c| c.status == S::Warning).count();

    report.source_sha256_after = sha_after;
    report.source_unchanged = unchanged;
    report.output_checks = all_out.clone();
    report.fonts = checks::font_outcomes(&src, &out_insp, &subs);
    report.engine_messages = checks::engine_messages(&format!("{}\n{}", outcome.stdout, outcome.stderr));
    report.geometry_remaining = diffs;
    report.ink = ink;
    report.visual_compare = cmp;
    report.validator = validator;
    report.validation = validation;
    report.output_inspection = Some(out_insp);
    report.readiness = readiness;
    report.options = o.clone();

    let publish_marked = !blocking.is_empty() && !o.strict && o.allow_unverified_output;
    if !blocking.is_empty() && !publish_marked {
        let why = blocking.iter().take(4).map(|c| format!("{}: {}", c.title, c.reason)).collect::<Vec<_>>().join("; ");
        report.status = JobStatus::Failed;
        report.status_reason = format!("Output rejected, not published. {why}");
        report.elapsed_ms = t0.elapsed().as_millis() as u64;
        report.phase_ms = timer.marks;
        return report;
    }

    // publish (atomic, no clobber)
    say("publishing", total, total, "Saving output");
    let pub_base = if publish_marked { format!("{}-UNVERIFIED", alloc.base) } else { alloc.base.clone() };
    let mut final_target = spec.output_dir.join(format!("{}.pdf", crate::naming::numbered(&pub_base, alloc.number)));
    let overwrite = spec.collision == Collision::Overwrite && spec.overwrite_approved && final_target.exists();
    let mut published = false;
    if overwrite {
        if same_file(&final_target, &spec.input) {
            report.status = JobStatus::Failed;
            report.status_reason = "Refusing to overwrite the source file.".into();
        } else if let Err(e) = std::fs::rename(&tmp_out, &final_target) {
            report.status = JobStatus::Failed;
            report.status_reason = format!("Cannot replace existing output: {e}");
        } else {
            published = true;
        }
    } else {
        // another job may take the chosen name first; keep numbering upward and never overwrite
        let mut n = alloc.number;
        for _ in 0..10_000 {
            let cand = spec.output_dir.join(format!("{}.pdf", crate::naming::numbered(&pub_base, n)));
            if same_file(&cand, &spec.input) {
                n += 1;
                continue;
            }
            match publish_no_clobber(&tmp_out, &cand) {
                Ok(Pub::Done) => {
                    published = true;
                    final_target = cand;
                    break;
                }
                Ok(Pub::Exists) => {
                    if spec.collision != Collision::Number {
                        report.status = JobStatus::Failed;
                        report.status_reason = format!("Output already exists: {}", cand.display());
                        break;
                    }
                    n = if n < 2 { 2 } else { n + 1 };
                }
                Err(e) => {
                    report.status = JobStatus::Failed;
                    report.status_reason = e;
                    break;
                }
            }
        }
    }
    if published {
        cleanup.paths.retain(|p| p != &tmp_out);
        report.output_path = Some(final_target.display().to_string());
        report.output_size = std::fs::metadata(&final_target).ok().map(|m| m.len());
        report.output_sha256 = icc::sha256_file(&final_target).ok();
        if report.validated_sha256 != report.output_sha256 {
            report.status = JobStatus::Failed;
            report.status_reason = "The published file differs from the candidate that was inspected and validated; treat it as unverified and re-run.".into();
        }
        report.marked_unverified = publish_marked;
        if publish_marked {
            report.status = JobStatus::SucceededWithWarnings;
            report.status_reason = format!("Published as UNVERIFIED diagnostic output ({} failed checks). Not print-ready.", blocking.len());
        } else if warnings > 0 || report.readiness != Readiness::Verified {
            report.status = JobStatus::SucceededWithWarnings;
            report.status_reason = match report.readiness {
                Readiness::Unverified => "Converted. Measured checks passed; standards compliance and/or some printer requirements are NOT independently verified.".into(),
                _ => format!("Converted with {warnings} warnings."),
            };
        } else {
            report.status = JobStatus::Succeeded;
            report.status_reason = "Converted; every required check passed and independent validation succeeded.".into();
        }
    } else if report.status != JobStatus::Failed {
        report.status = JobStatus::Failed;
        report.status_reason = "Output could not be published.".into();
    }
    if !unchanged {
        report.status = JobStatus::Failed;
        report.status_reason = "CRITICAL: the source file changed during conversion.".into();
    }
    report.elapsed_ms = t0.elapsed().as_millis() as u64;
    timer.lap("publish");
    report.phase_ms = timer.marks;
    say("done", total, total, &report.status_reason);
    drop(cleanup);
    report
}

pub fn compute_diffs(src: &PdfInspection, out: &PdfInspection, expected: &[geometry::ExpectedPage]) -> Vec<BoxDiff> {
    let mut v = vec![];
    for (i, sp) in src.pages.iter().enumerate() {
        let _ = sp;
        let Some(op) = out.pages.get(i) else {
            continue;
        };
        if let Some(e) = expected.get(i).and_then(|e| e.boxes.as_ref()) {
            v.extend(geometry::diff_page(op.index, e, &geometry::visual(op)));
        }
    }
    v
}

/// Source-only preflight (no conversion): used by the Preflight screen.
pub fn preflight_only(path: &Path, o: &ConversionOptions, printer: Option<&PrinterProfile>) -> Result<(PdfInspection, Vec<CheckResult>)> {
    let i = inspect::inspect_pdf(path)?;
    let c = checks::source_checks(&i, o, printer);
    Ok((i, c))
}
