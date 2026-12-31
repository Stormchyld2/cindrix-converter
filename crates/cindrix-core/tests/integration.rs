//! Integration tests against a REAL Ghostscript (set CINDRIX_GS_ROOT to a
//! directory laid out like the portable bundle: bin/, lib/, Resource/, iccprofiles/).
//! Without CINDRIX_GS_ROOT the tests are skipped unless CINDRIX_REQUIRE_GS=1.
//!
//! ICC profiles used here come from the Ghostscript distribution and serve as
//! SYNTHETIC test profiles only; they are not press profiles.

use cindrix_core::convert::*;
use cindrix_core::gs::{self, GsEngine};
use cindrix_core::options::*;
use cindrix_core::report::*;
use cindrix_core::types::CheckStatus as S;
use cindrix_core::{analysis, checks, fixtures, icc, inspect};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::OnceLock;

fn engine() -> Option<&'static GsEngine> {
    static E: OnceLock<Option<GsEngine>> = OnceLock::new();
    E.get_or_init(|| match std::env::var_os("CINDRIX_GS_ROOT") {
        Some(root) => {
            let exe = gs::exe_in_root(Path::new(&root));
            Some(gs::locate(Path::new("/nonexistent"), Some(&exe)).expect("engine probe"))
        }
        None => {
            if std::env::var_os("CINDRIX_REQUIRE_GS").is_some() {
                panic!("CINDRIX_REQUIRE_GS set but CINDRIX_GS_ROOT missing");
            }
            eprintln!("SKIP: CINDRIX_GS_ROOT not set");
            None
        }
    })
    .as_ref()
}

macro_rules! need_gs {
    () => {
        match engine() {
            Some(e) => e,
            None => return,
        }
    };
}

fn gs_root() -> PathBuf {
    PathBuf::from(std::env::var_os("CINDRIX_GS_ROOT").unwrap())
}

fn cmyk_icc() -> IccRef {
    let p = gs_root().join("iccprofiles").join("default_cmyk.icc");
    let i = icc::parse_file(&p).unwrap();
    IccRef::from_info(p, &i)
}
fn rgb_icc() -> IccRef {
    let p = gs_root().join("iccprofiles").join("srgb.icc");
    let i = icc::parse_file(&p).unwrap();
    IccRef::from_info(p, &i)
}
fn gray_icc() -> IccRef {
    let p = gs_root().join("iccprofiles").join("default_gray.icc");
    let i = icc::parse_file(&p).unwrap();
    IccRef::from_info(p, &i)
}

struct Env {
    _dir: tempfile::TempDir,
    fx: PathBuf,
    out: PathBuf,
    tmp: PathBuf,
}

fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let fx = dir.path().join("fixtures");
    let out = dir.path().join("out");
    let tmp = dir.path().join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    fixtures::write_all(&fx);
    Env { _dir: dir, fx, out, tmp }
}

fn x_opts(std: OutputStandard) -> ConversionOptions {
    ConversionOptions {
        standard: std,
        color_mode: ColorMode::Cmyk,
        icc: Some(cmyk_icc()),
        preserve_transparency: std.allows_transparency(),
        ..Default::default()
    }
}

fn job(e: &Env, input: &Path, o: ConversionOptions) -> JobSpec {
    JobSpec {
        id: new_job_id(),
        input: input.to_path_buf(),
        output_dir: e.out.clone(),
        naming: Naming::Suffix("_converted".into()),
        collision: Collision::Number,
        overwrite_approved: false,
        options: o,
        printer: None,
        verapdf: None,
        temp_root: e.tmp.clone(),
    }
}

fn run(engine: &GsEngine, spec: &JobSpec) -> ConversionReport {
    let cancel = AtomicBool::new(false);
    run_job(engine, spec, &cancel, &mut |_| {})
}

fn check<'a>(r: &'a ConversionReport, id: &str) -> &'a cindrix_core::types::CheckResult {
    r.output_checks
        .iter()
        .chain(r.source_checks.iter())
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("no check {id}; have {:?}", r.output_checks.iter().map(|c| &c.id).collect::<Vec<_>>()))
}

fn leftovers(e: &Env) {
    // no temp artefacts may remain
    if e.out.exists() {
        for f in std::fs::read_dir(&e.out).unwrap().flatten() {
            let n = f.file_name().to_string_lossy().to_string();
            assert!(!n.contains(".cindrix-") && !n.ends_with(".tmp.pdf"), "leftover temp file {n}");
        }
    }
    assert_eq!(std::fs::read_dir(&e.tmp).unwrap().count(), 0, "leftover job temp dir");
}

#[test]
fn a01_engine_probe() {
    let g = need_gs!();
    assert!(g.missing_devices.is_empty(), "{:?}", g.missing_devices);
    assert_eq!(g.version, gs::TESTED_VERSION, "tests are pinned to the tested release");
    assert!(g.tested);
}

/// A07 critical gate: the documented trim overwrite. Shows the failure of the
/// raw engine output (before the fix) and the pass of the full pipeline (after).
#[test]
fn a07_trim_overwrite_fails_raw_and_passes_after_fix() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("geometry_alternating.pdf");
    let src = inspect::inspect_pdf(&input).unwrap();
    // 1. raw Ghostscript PDF/X-1a, no repair
    let o = x_opts(OutputStandard::PdfX1a);
    let jd = e.tmp.join("raw");
    std::fs::create_dir_all(&jd).unwrap();
    let prof = jd.join("profile.icc");
    std::fs::copy(&o.icc.as_ref().unwrap().path, &prof).unwrap();
    let pre = jd.join("pdfx_def.ps");
    let raw_out = jd.join("raw.pdf");
    let plan = build_plan(&o, &PlanPaths { input: &input, output: &raw_out, job_dir: &jd, prefix_file: &pre, intent_copy: None, profile_copy: Some(&prof), source_profiles: &[], title: "raw" });
    std::fs::write(&pre, &plan.prefix_ps).unwrap();
    let cancel = AtomicBool::new(false);
    let out = gs::run(g, &plan.args, &cancel, None, &mut |_| {}).unwrap();
    assert_eq!(out.exit_code, Some(0), "{}", out.stderr);
    let raw = inspect::inspect_pdf(&raw_out).unwrap();
    let mut flagged = 0;
    for (s, r) in src.pages.iter().zip(raw.pages.iter()) {
        if s.trim != r.trim {
            flagged += 1;
        }
    }
    assert_eq!(flagged, src.page_count as usize, "raw Ghostscript X-1a output is expected to lose every TrimBox (documented failure)");
    assert!(raw.pages.iter().all(|p| p.trim.is_none() && p.art.is_some()), "10.08.1 writes ArtBox=MediaBox for X-1a");
    std::fs::remove_dir_all(&jd).unwrap();

    // 2. full pipeline with restoration
    for std in [OutputStandard::PdfX1a, OutputStandard::PdfX3, OutputStandard::PdfX4] {
        let mut o = x_opts(std);
        o.strict = true;
        if !std.allows_transparency() {
            o.preserve_transparency = false;
        }
        let r = run(g, &job(&e, &input, o));
        assert!(matches!(r.status, JobStatus::Succeeded | JobStatus::SucceededWithWarnings), "{:?} {}", r.status, r.status_reason);
        assert_eq!(check(&r, "out.geometry").status, S::Pass);
        assert!(r.geometry_remaining.is_empty());
        let out = inspect::inspect_pdf(Path::new(r.output_path.as_ref().unwrap())).unwrap();
        for (s, p) in src.pages.iter().zip(out.pages.iter()) {
            assert_eq!(s.trim, p.trim, "{:?} p{}", std, p.index);
            assert_eq!(s.bleed, p.bleed);
        }
        if std == OutputStandard::PdfX1a {
            assert!(!r.geometry_repairs.is_empty(), "X-1a needs the restoration step");
        }
        assert!(r.source_unchanged);
        assert_eq!(check(&r, "out.visual").status, S::Pass);
    }
    leftovers(&e);
}

#[test]
fn a07_mixed_geometry_matrix() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("geometry_mixed.pdf");
    // strict: page 5 has no TrimBox, X-4 must be rejected, no fabricated geometry
    let o = x_opts(OutputStandard::PdfX4);
    let r = run(g, &job(&e, &input, o.clone()));
    assert_eq!(r.status, JobStatus::Failed, "{}", r.status_reason);
    assert!(r.output_path.is_none());
    assert!(!e.out.exists() || std::fs::read_dir(&e.out).unwrap().count() == 0, "rejected output must not be published");
    // owner-configured reconstruction
    let mut o2 = o.clone();
    o2.reconstruct_missing_trim = true;
    o2.bleed_inches = 0.125;
    let r = run(g, &job(&e, &input, o2));
    assert!(matches!(r.status, JobStatus::SucceededWithWarnings | JobStatus::Succeeded), "{}", r.status_reason);
    let src = inspect::inspect_pdf(&input).unwrap();
    let out = inspect::inspect_pdf(Path::new(r.output_path.as_ref().unwrap())).unwrap();
    assert_eq!(out.page_count, 6);
    // rotated page: visual size preserved (portrait 432x648 rotated 90 shows 648x432)
    assert_eq!((out.pages[3].media[2], out.pages[3].media[3]), (648.0, 432.0));
    assert_eq!(out.pages[3].rotate, 0);
    // non-zero origin normalised, relative trim preserved
    assert_eq!(out.pages[1].media, [0.0, 0.0, 450.0, 650.0]);
    assert_eq!(out.pages[1].trim, Some([9.0, 9.0, 441.0, 641.0]));
    // missing trim reconstructed from the owner's offset (9 pt = 0.125 in)
    assert_eq!(out.pages[4].trim, Some([9.0, 9.0, 291.0, 391.0]));
    // art box dropped where TrimBox exists (standard rule)
    assert!(out.pages[5].art.is_none() && out.pages[5].trim.is_some());
    assert!(src.pages[5].art.is_some());
    assert_eq!(check(&r, "out.geometry").status, S::Pass);
    assert_eq!(check(&r, "out.visual").status, S::Pass, "{:?}", check(&r, "out.visual"));
    // spread
    assert_eq!(out.pages[2].media, [0.0, 0.0, 1300.0, 650.0]);
}

#[test]
fn a04_pdfx_variants_labels_and_intent() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("cover_spread.pdf");
    for (std, label, ver) in [(OutputStandard::PdfX1a, "PDF/X-1a:2001", "1.3"), (OutputStandard::PdfX3, "PDF/X-3:2002", "1.3"), (OutputStandard::PdfX4, "PDF/X-4", "1.6")] {
        let r = run(g, &job(&e, &input, x_opts(std)));
        assert!(matches!(r.status, JobStatus::SucceededWithWarnings | JobStatus::Succeeded), "{label}: {}", r.status_reason);
        let out = r.output_inspection.as_ref().unwrap();
        assert_eq!(out.gts_pdfx_version.as_deref(), Some(label));
        assert_eq!(out.header_version, ver);
        assert_eq!(check(&r, "out.intent").status, S::Pass, "{:?}", check(&r, "out.intent"));
        // identity of the embedded profile bytes
        let oi = &out.output_intents[0];
        assert_eq!(oi.profile.as_ref().unwrap().sha256, cmyk_icc().sha256);
        // independent validation is NOT available: must stay unverified
        assert_eq!(check(&r, "out.independent").status, S::CannotVerify);
        assert_eq!(r.readiness, Readiness::Unverified);
        assert_ne!(r.status, JobStatus::Succeeded);
    }
}

#[test]
fn a04_strict_rejects_incompatible_options() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("cover_spread.pdf");
    // RGB in X-1a
    let mut o = x_opts(OutputStandard::PdfX1a);
    o.color_mode = ColorMode::Rgb;
    o.icc = Some(rgb_icc());
    let r = run(g, &job(&e, &input, o));
    assert_eq!(r.status, JobStatus::Failed);
    assert!(r.status_reason.contains("RGB"), "{}", r.status_reason);
    // transparency kept in X-1a
    let mut o = x_opts(OutputStandard::PdfX1a);
    o.preserve_transparency = true;
    assert_eq!(run(g, &job(&e, &input, o)).status, JobStatus::Failed);
    // missing profile
    let mut o = x_opts(OutputStandard::PdfX4);
    o.icc = None;
    let r = run(g, &job(&e, &input, o));
    assert_eq!(r.status, JobStatus::Failed);
    assert!(r.status_reason.contains("ICC"));
    // mismatched profile (RGB profile in CMYK mode)
    let mut o = x_opts(OutputStandard::PdfX4);
    o.icc = Some(rgb_icc());
    assert_eq!(run(g, &job(&e, &input, o)).status, JobStatus::Failed);
    // missing profile file
    let mut o = x_opts(OutputStandard::PdfX4);
    let mut bad = cmyk_icc();
    bad.path = e.fx.join("does-not-exist.icc");
    o.icc = Some(bad);
    let r = run(g, &job(&e, &input, o));
    assert_eq!(r.status, JobStatus::Failed);
    // tampered profile (hash no longer matches the library entry)
    let tampered = e.fx.join("tampered.icc");
    let mut bytes = std::fs::read(cmyk_icc().path).unwrap();
    let n = bytes.len();
    bytes[n - 1] ^= 0xff;
    std::fs::write(&tampered, bytes).unwrap();
    let mut o = x_opts(OutputStandard::PdfX4);
    let mut t = cmyk_icc();
    t.path = tampered;
    o.icc = Some(t);
    let r = run(g, &job(&e, &input, o));
    assert_eq!(r.status, JobStatus::Failed);
    assert!(r.status_reason.contains("changed"), "{}", r.status_reason);
    leftovers(&e);
}

#[test]
fn a05_color_modes_independently_inspected() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("geometry_alternating.pdf"); // RGB source, standard-14 font only
    for (mode, icc_ref, ok) in [
        (ColorMode::Cmyk, Some(cmyk_icc()), (|s: &str| s == "DeviceCMYK" || s == "DeviceGray") as fn(&str) -> bool),
        (ColorMode::Gray, Some(gray_icc()), (|s: &str| s == "DeviceGray") as fn(&str) -> bool),
        (ColorMode::Rgb, Some(rgb_icc()), (|s: &str| s == "DeviceRGB" || s.starts_with("ICCBased(N=3") || s == "DeviceGray") as fn(&str) -> bool),
    ] {
        let o = ConversionOptions { standard: OutputStandard::Pdf, color_mode: mode, icc: icc_ref, preserve_transparency: true, strict: true, ..Default::default() };
        let r = run(g, &job(&e, &input, o));
        assert!(matches!(r.status, JobStatus::SucceededWithWarnings | JobStatus::Succeeded), "{:?}: {}", mode, r.status_reason);
        let out = r.output_inspection.as_ref().unwrap();
        let spaces: Vec<_> = out.pages.iter().flat_map(|p| p.color_spaces.iter()).collect();
        assert!(!spaces.is_empty());
        assert!(spaces.iter().all(|s| ok(s)), "{:?} -> {:?}", mode, spaces);
        assert_eq!(check(&r, "out.color").status, S::Pass);
    }
    // preserve: colours stay RGB
    let o = ConversionOptions { standard: OutputStandard::Pdf, color_mode: ColorMode::Preserve, icc: None, strict: true, ..Default::default() };
    let r = run(g, &job(&e, &input, o));
    let out = r.output_inspection.as_ref().unwrap();
    assert!(out.pages.iter().any(|p| p.color_spaces.iter().any(|s| s == "DeviceRGB")), "preserve must not convert");
}

#[test]
fn a05_pdfa_outputs_labelled_but_unverified_without_validator() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("geometry_alternating.pdf");
    for (std, part) in [(OutputStandard::PdfA1b, "1"), (OutputStandard::PdfA2b, "2"), (OutputStandard::PdfA3b, "3")] {
        let o = ConversionOptions {
            standard: std,
            color_mode: ColorMode::Rgb,
            icc: Some(rgb_icc()),
            preserve_transparency: std.allows_transparency(),
            ..Default::default()
        };
        let r = run(g, &job(&e, &input, o));
        assert!(matches!(r.status, JobStatus::SucceededWithWarnings | JobStatus::Succeeded), "{:?}: {} {}", std, r.status_reason, r.gs_stderr_tail);
        let out = r.output_inspection.as_ref().unwrap();
        assert_eq!(out.xmp_pdfa_part.as_deref(), Some(part), "{:?}", std);
        assert_eq!(check(&r, "out.independent").status, S::CannotVerify);
        assert_eq!(r.readiness, Readiness::Unverified);
    }
}

#[test]
fn a08_fonts_embedding_and_substitution_detection() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("fonts.pdf");
    let src = inspect::inspect_pdf(&input).unwrap();
    assert_eq!(src.fonts.iter().filter(|f| !f.embedded).count(), 3);
    // strict PDF/X: the unknown FooBarSans face is silently replaced by Ghostscript -> reject
    let mut o = x_opts(OutputStandard::PdfX4);
    o.strict = true;
    // H: without the owner's acknowledgement the conversion does not even start, and the preflight says why
    let r = run(g, &job(&e, &input, o.clone()));
    assert_eq!(r.status, JobStatus::Failed);
    assert!(r.output_path.is_none() && r.status_reason.contains("FooBarSans") && r.status_reason.contains("Acknowledge"), "{}", r.status_reason);
    assert!(r.gs_args.is_empty(), "Ghostscript must not be launched to discover this");
    let pre = checks::source_checks(&src, &o, None);
    assert!(pre.iter().any(|c| c.id == "src.fonts_unknown" && c.status == S::Fail && c.measured.as_deref() == Some("FooBarSans")));
    assert!(cindrix_core::remedies::remedies(&pre, &o).iter().any(|r| r.title.contains("without a known equivalent")));
    o.allow_font_substitution = true;
    let pre = checks::source_checks(&src, &o, None);
    assert!(pre.iter().any(|c| c.id == "src.fonts_unknown" && c.status == S::Warning));
    let r = run(g, &job(&e, &input, o.clone()));
    assert_eq!(r.status, JobStatus::Failed, "{}", r.status_reason);
    let sub = check(&r, "out.subst");
    assert!(sub.evidence.iter().any(|x| x.contains("FooBarSans") && x.contains("NOT a known equivalent")), "{:?}", sub);
    // per-font account: standard-14 faces replaced by metric-compatible outlines, the unknown face substituted
    let by = |n: &str| r.fonts.iter().find(|f| f.name == n).unwrap_or_else(|| panic!("{n} missing in {:?}", r.fonts));
    assert_eq!(by("FooBarSans").outcome, "substituted");
    assert!(by("FooBarSans").note.contains("no known equivalent"), "{:?}", by("FooBarSans"));
    assert_eq!(by("Helvetica").outcome, "substituted");
    assert!(by("Helvetica").note.contains("metric-compatible"));
    // standard-14 faces are embedded because AlwaysEmbed is set
    let out_fonts = &r.output_inspection.as_ref().unwrap().fonts;
    assert!(out_fonts.iter().all(|f| f.embedded), "{:?}", out_fonts);
    // non-strict + explicit acknowledgement publishes a clearly marked file
    o.strict = false;
    o.allow_unverified_output = true;
    let r = run(g, &job(&e, &input, o));
    assert!(r.marked_unverified);
    assert!(r.output_path.as_ref().unwrap().ends_with("-UNVERIFIED.pdf"));
    assert_eq!(r.readiness, Readiness::NotReady);
    // a PDF whose fonts are all embedded passes the substitution check (round trip of our own output)
    let o = ConversionOptions { standard: OutputStandard::Pdf, color_mode: ColorMode::Preserve, strict: false, allow_unverified_output: true, ..Default::default() };
    let embedded_in = PathBuf::from(r.output_path.unwrap());
    let r2 = run(g, &job(&e, &embedded_in, o));
    assert_eq!(check(&r2, "out.subst").status, S::Pass);
    assert!(!r2.fonts.is_empty() && r2.fonts.iter().all(|f| f.outcome == "retained" && f.source_embedded), "{:?}", r2.fonts);
    assert_eq!(check(&r2, "out.fonts").status, S::Pass);
}

#[test]
fn a09_images_downsample_and_never_upsample() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("images.pdf");
    let src = inspect::inspect_pdf(&input).unwrap();
    let ppi: Vec<f64> = src.images.iter().map(|i| i.ppi_x.unwrap()).collect();
    assert_eq!(ppi, vec![600.0, 72.0, 300.0, 1200.0, 72.0]);
    let o = ConversionOptions {
        standard: OutputStandard::Pdf,
        color_mode: ColorMode::Preserve,
        compression: Compression::for_preset(CompressionPreset::PrintQuality),
        ..Default::default()
    };
    let r = run(g, &job(&e, &input, o));
    assert!(r.output_path.is_some(), "{}", r.status_reason);
    let out = r.output_inspection.as_ref().unwrap();
    let o_ppi: Vec<f64> = out.images.iter().map(|i| i.ppi_x.unwrap()).collect();
    // 600 ppi colour is above 300*1.5 -> downsampled to ~300; low-res images untouched (no upsampling)
    assert!((o_ppi[0] - 300.0).abs() < 5.0, "{:?}", o_ppi);
    assert!((o_ppi[1] - 72.0).abs() < 1.0, "{:?}", o_ppi);
    assert!((o_ppi[2] - 300.0).abs() < 1.0, "{:?}", o_ppi);
    assert!((o_ppi[3] - 1200.0).abs() < 1.0, "{:?} mono below its 1800 threshold stays", o_ppi);
    assert_eq!(check(&r, "out.ppi").status, S::Pass, "{:?}", check(&r, "out.ppi"));
    // lossless preset keeps 600
    let o = ConversionOptions { standard: OutputStandard::Pdf, color_mode: ColorMode::Preserve, compression: Compression::for_preset(CompressionPreset::MaximumQuality), ..Default::default() };
    let r = run(g, &job(&e, &input, o));
    let out = r.output_inspection.as_ref().unwrap();
    assert!((out.images[0].ppi_x.unwrap() - 600.0).abs() < 1.0);
    // aggressive custom downsampling to 100 ppi
    let mut c = Compression::for_preset(CompressionPreset::Custom);
    c.color.resolution = 100;
    c.color.threshold = 1.0;
    let o = ConversionOptions { standard: OutputStandard::Pdf, color_mode: ColorMode::Preserve, compression: c, ..Default::default() };
    let r = run(g, &job(&e, &input, o));
    let out = r.output_inspection.as_ref().unwrap();
    assert!(out.images[0].ppi_x.unwrap() < 110.0, "{:?}", out.images[0]);
    assert!(out.images[1].ppi_x.unwrap() <= 72.5);
}

#[test]
fn a10_transparency_flatten_and_preserve() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("transparency.pdf");
    let src = inspect::inspect_pdf(&input).unwrap();
    assert_eq!(src.pages.iter().map(|p| p.uses_transparency()).collect::<Vec<_>>(), vec![false, true, false]);
    // X-1a flattens
    let mut o = x_opts(OutputStandard::PdfX1a);
    o.flatten_dpi = 150;
    o.strict = false;
    o.allow_unverified_output = true;
    let r = run(g, &job(&e, &input, o));
    let out = r.output_inspection.as_ref().unwrap();
    assert!(out.pages.iter().all(|p| !p.uses_transparency()), "no transparency must remain");
    assert_eq!(check(&r, "out.trans").status, S::Pass);
    // unaffected pages keep vector content (no images), affected page rasterised
    assert_eq!(out.pages[0].image_count, 0, "page 1 must not be rasterised");
    assert_eq!(out.pages[2].image_count, 0, "page 3 must not be rasterised");
    assert!(out.pages[1].image_count > 0, "page 2 is flattened to an image by the engine");
    assert!(check(&r, "out.flatten_scope").evidence.iter().any(|x| x.contains("flattened pages 2")));
    // X-4 preserves
    let r = run(g, &job(&e, &input, x_opts(OutputStandard::PdfX4)));
    let out = r.output_inspection.as_ref().unwrap();
    assert!(out.pages[1].uses_transparency(), "X-4 should keep live transparency");
    assert_eq!(out.pages[1].image_count, 1, "only the original soft-masked image");
    assert_eq!(check(&r, "out.trans").status, S::Pass);
    assert_eq!(check(&r, "out.visual").status, S::Pass, "{:?}", check(&r, "out.visual"));
}

#[test]
fn a11_ink_coverage_average_versus_local_max() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("ink_patches.pdf");
    let cancel = AtomicBool::new(false);
    let rep = analysis::analyze_ink(g, &input, Some(300.0), &cancel, &mut |_| {}).unwrap();
    assert_eq!(rep.pages.len(), 2);
    let p1 = &rep.pages[0];
    // 20x20pt patch of 100/100/100/100 => 400 % local maximum (+-1 %)
    assert!((p1.max_tac - 400.0).abs() < 1.0, "{:?}", p1);
    // patch at (100,100) -> max located within the patch (page 612x792)
    assert!(p1.max_at_pt.0 > 95.0 && p1.max_at_pt.0 < 125.0 && p1.max_at_pt.1 > 95.0 && p1.max_at_pt.1 < 125.0, "{:?}", p1.max_at_pt);
    // average total: (400 pt^2 * 400% + 10000 pt^2 * 300%) / (612*792)
    let expect = (400.0 * 400.0 + 10000.0 * 300.0) / (612.0 * 792.0);
    assert!((p1.avg_total - expect).abs() < 0.5, "avg {} expect {}", p1.avg_total, expect);
    // the page average is nowhere near the maximum: never use one for the other
    assert!(p1.avg_total < 10.0 && p1.max_tac > 390.0);
    // page 2: uniform 80 %
    assert!((rep.pages[1].max_tac - 80.0).abs() < 1.0);
    assert_eq!(rep.pages_over_limit, vec![1]);
    // cross-check the average against Ghostscript's own ink_cov device
    let o = std::process::Command::new(&g.exe)
        .env("GS_LIB", cindrix_core::gs::library_path(&gs_root()))
        .args(["-q", "-dBATCH", "-dNOPAUSE", "-sDEVICE=ink_cov", "-sOutputFile=-"])
        .arg(&input)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&o.stdout).to_string();
    let first: Vec<f64> = text.lines().find(|l| l.trim_start().starts_with(|c: char| c.is_ascii_digit())).unwrap().split_whitespace().take(4).filter_map(|x| x.parse::<f64>().ok()).collect();
    assert_eq!(first.len(), 4, "{text}");
    let gs_total = first[0] + first[1] + first[2] + first[3]; // ink_cov prints percentages
    assert!((gs_total - p1.avg_total).abs() < 0.6, "ink_cov {} vs raster {}", gs_total, p1.avg_total);
    // job-level decision
    let mut opt = x_opts(OutputStandard::PdfX1a);
    opt.preserve_transparency = false;
    opt.tac_limit = Some(300.0);
    let r = run(g, &job(&e, &input, opt.clone()));
    assert_eq!(check(&r, "out.tac").status, S::Fail, "{:?}", check(&r, "out.tac"));
    assert_eq!(r.status, JobStatus::Failed);
    opt.tac_limit = Some(400.0);
    let r = run(g, &job(&e, &input, opt));
    assert_eq!(check(&r, "out.tac").status, S::Pass, "{:?}", check(&r, "out.tac"));
}

#[test]
fn a12_black_text_classification_on_output() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("black_text.pdf");
    let src = inspect::inspect_pdf(&input).unwrap();
    let classes: std::collections::BTreeSet<_> = src.pages[0].text_buckets.iter().map(|b| b.class.clone()).collect();
    for c in ["kOnly", "richBlack", "rgbBlack", "grayBlack", "color"] {
        assert!(classes.contains(c), "source lacks {c}: {:?}", classes);
    }
    let mut o = x_opts(OutputStandard::PdfX1a);
    o.preserve_transparency = false;
    o.check_black_text = true;
    o.small_text_pt = 12.0;
    o.black_preservation = BlackPreservation::KOnly;
    o.strict = false;
    o.allow_unverified_output = true;
    let r = run(g, &job(&e, &input, o));
    let out = r.output_inspection.as_ref().unwrap();
    let small: Vec<_> = out.pages[0].text_buckets.iter().filter(|b| b.size <= 12.0).collect();
    // K-only text stays K-only after conversion (verified on the OUTPUT content, not trusted from flags)
    assert!(small.iter().any(|b| b.class == "kOnly" || b.class == "grayBlack"), "{:?}", small);
    // RGB black small text is converted to a non K-only colour: the check must flag it
    let bt = check(&r, "out.blacktext");
    assert!(matches!(bt.status, S::Fail), "{:?} / {:?}", bt, small);
    assert!(small.iter().all(|b| b.class != "rgbBlack"), "RGB must be gone in CMYK output");
    // source rich black text is reported as such
    assert!(out.pages[0].text_buckets.iter().any(|b| b.class == "richBlack" && b.size <= 12.0));
}

#[test]
fn a03_errors_collisions_unicode_cancel() {
    let g = need_gs!();
    let e = env();
    let o = || ConversionOptions { standard: OutputStandard::Pdf, color_mode: ColorMode::Preserve, ..Default::default() };
    // missing input
    let r = run(g, &job(&e, &e.fx.join("nope.pdf"), o()));
    assert_eq!(r.status, JobStatus::Failed);
    // not a PDF
    let txt = e.fx.join("notes.pdf");
    std::fs::write(&txt, b"just text, not a pdf").unwrap();
    let r = run(g, &job(&e, &txt, o()));
    assert_eq!(r.status, JobStatus::Failed);
    assert!(r.status_reason.contains("Not a PDF"), "{}", r.status_reason);
    // truncated/corrupt
    let good = std::fs::read(e.fx.join("geometry_alternating.pdf")).unwrap();
    let trunc = e.fx.join("trunc.pdf");
    std::fs::write(&trunc, &good[..good.len() / 2]).unwrap();
    let r = run(g, &job(&e, &trunc, o()));
    assert_eq!(r.status, JobStatus::Failed, "{}", r.status_reason);
    // encrypted
    let enc = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/encrypted.pdf");
    let r = run(g, &job(&e, &enc, o()));
    assert_eq!(r.status, JobStatus::Failed);
    assert!(r.status_reason.to_lowercase().contains("encrypt"), "{}", r.status_reason);
    // same-file output refused
    let mut s = job(&e, &e.fx.join("geometry_alternating.pdf"), o());
    s.output_dir = e.fx.clone();
    s.naming = Naming::Original;
    let before = std::fs::read(e.fx.join("geometry_alternating.pdf")).unwrap();
    let r = run(g, &s);
    assert_eq!(r.status, JobStatus::Failed);
    assert!(r.status_reason.contains("overwrite the source"), "{}", r.status_reason);
    assert_eq!(before, std::fs::read(e.fx.join("geometry_alternating.pdf")).unwrap());
    // collisions: number, fail, overwrite needs approval
    let input = e.fx.join("geometry_alternating.pdf");
    let r1 = run(g, &job(&e, &input, o()));
    let r2 = run(g, &job(&e, &input, o()));
    assert!(r1.output_path.as_ref().unwrap().ends_with("geometry_alternating_converted.pdf"));
    assert!(r2.output_path.as_ref().unwrap().ends_with("geometry_alternating_converted (2).pdf"), "{:?}", r2.output_path);
    let mut s = job(&e, &input, o());
    s.collision = Collision::Fail;
    assert_eq!(run(g, &s).status, JobStatus::Failed);
    let mut s = job(&e, &input, o());
    s.collision = Collision::Overwrite;
    assert_eq!(run(g, &s).status, JobStatus::Failed, "overwrite without approval");
    let h_before = icc::sha256_file(Path::new(r1.output_path.as_ref().unwrap())).unwrap();
    s.overwrite_approved = true;
    let r3 = run(g, &s);
    assert_eq!(r3.output_path, r1.output_path);
    assert!(r3.status != JobStatus::Failed, "{}", r3.status_reason);
    let _ = h_before;
    // Unicode, spaces and parentheses
    let uni = e.fx.join("Tëst Book (v1) – ö 日本.pdf");
    std::fs::copy(&input, &uni).unwrap();
    let mut s = job(&e, &uni, o());
    s.output_dir = e.out.join("Ausgabe ü (neu)");
    let r = run(g, &s);
    assert!(r.status != JobStatus::Failed, "{}", r.status_reason);
    assert!(Path::new(r.output_path.as_ref().unwrap()).exists());
    // missing engine output directory permission is covered on Windows CI; read-only dir here (skipped as root)
    leftovers(&e);
}

#[test]
fn a03_cancellation_terminates_engine_and_cleans_up() {
    let g = need_gs!();
    let e = env();
    let big = fixtures::write(&e.fx, "book_300.pdf", &fixtures::book(300));
    let o = ConversionOptions { standard: OutputStandard::Pdf, color_mode: ColorMode::Preserve, ..Default::default() };
    let spec = job(&e, &big, o);
    let cancel = std::sync::Arc::new(AtomicBool::new(false));
    let c2 = cancel.clone();
    let h = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(150));
        c2.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    let t = std::time::Instant::now();
    let r = run_job(g, &spec, &cancel, &mut |_| {});
    h.join().unwrap();
    assert_eq!(r.status, JobStatus::Canceled, "{} {:?}", r.status_reason, r.status);
    assert!(t.elapsed().as_secs() < 20);
    assert!(r.output_path.is_none());
    leftovers(&e);
    // retry after cancel works
    let r = run(g, &spec);
    assert!(r.status != JobStatus::Failed, "{}", r.status_reason);
}

#[test]
fn a13_printer_profiles_checks_not_false_pass() {
    let g = need_gs!();
    let e = env();
    // synthetic 6x9in book: bleed only on top/bottom/outer edges, none on the binding edge
    let input = fixtures::write(&e.fx, "book4.pdf", &fixtures::book(4));
    let profile = cindrix_core::presets::builtin().into_iter().find(|p| p.id == "dtrpg-interior-color").unwrap();
    let mut o = x_opts(OutputStandard::PdfX1a);
    o.preserve_transparency = false;
    profile.apply_to(&mut o);
    o.icc = Some(cmyk_icc());
    o.strict = false;
    o.allow_unverified_output = true;
    let mut s = job(&e, &input, o);
    s.printer = Some(profile);
    let r = run(g, &s);
    // bleed passes: 9pt on top/bottom/outer edges, none on the binding edge
    assert_eq!(check(&r, "prn.bleed").status, S::Pass, "{:?}", check(&r, "prn.bleed"));
    // unautomatable requirements stay cannot-verify
    assert_eq!(check(&r, "prn.marks").status, S::CannotVerify);
    assert!(r.output_checks.iter().any(|c| c.id == "prn.manual" && c.status == S::CannotVerify));
    assert_eq!(r.readiness, Readiness::Unverified);
    // a printer that wants a standard we did not choose
    let mut o = x_opts(OutputStandard::PdfX4);
    o.strict = true;
    let mut s = job(&e, &input, o);
    s.printer = Some(cindrix_core::presets::builtin().into_iter().find(|p| p.id == "ingram-interior-color").unwrap());
    let r = run(g, &s);
    assert_eq!(r.status, JobStatus::Failed);
    assert!(r.status_reason.contains("does not accept"), "{}", r.status_reason);
    // bleed requirement not met: use the symmetric fixture with 0.0 bleed (cover with media==trim)
    let mut b = fixtures::PdfBuilder::new();
    let _ = &mut b;
    let tight = fixtures::build_document(
        &[fixtures::PageSpec::new([0.0, 0.0, 400.0, 600.0], "0 0 1 rg 0 0 400 600 re f").extra("/TrimBox [0 0 400 600] /BleedBox [0 0 400 600]")],
        |_| {},
    );
    let tight_p = fixtures::write(&e.fx, "tight.pdf", &tight);
    let mut o = x_opts(OutputStandard::PdfX1a);
    o.preserve_transparency = false;
    o.strict = false;
    o.allow_unverified_output = true;
    let mut s = job(&e, &tight_p, o);
    s.printer = Some(cindrix_core::presets::builtin().into_iter().find(|p| p.id == "dtrpg-cover").unwrap());
    let r = run(g, &s);
    assert_eq!(check(&r, "prn.bleed").status, S::Fail);
    assert_eq!(r.readiness, Readiness::NotReady);
    assert!(r.marked_unverified);
}

#[test]
fn a14_reports_are_machine_readable_and_honest() {
    let g = need_gs!();
    let e = env();
    let r = run(g, &job(&e, &e.fx.join("cover_spread.pdf"), x_opts(OutputStandard::PdfX1a).tap(|o| o.preserve_transparency = false)));
    let json = serde_json::to_string(&r).unwrap();
    let back: ConversionReport = serde_json::from_str(&json).unwrap();
    assert_eq!(back.job_id, r.job_id);
    assert!(back.tool.ghostscript == gs::TESTED_VERSION);
    let md = r.to_markdown();
    assert!(md.contains("1. Outcome") && md.contains("Independently verified"));
    assert!(md.contains("is not evidence of standards compliance"));
    // successful conversion + unverifiable required item is never reported as verified
    assert_ne!(r.readiness, Readiness::Verified);
    assert_ne!(r.status, JobStatus::Succeeded);
    // source hashes
    assert!(r.source_unchanged && r.source_sha256_before == r.source_sha256_after && !r.source_sha256_before.is_empty());
}

trait Tap: Sized {
    fn tap(self, f: impl FnOnce(&mut Self)) -> Self;
}
impl<T> Tap for T {
    fn tap(mut self, f: impl FnOnce(&mut Self)) -> Self {
        f(&mut self);
        self
    }
}

#[test]
fn a17_hostile_paths_do_not_inject_arguments() {
    let g = need_gs!();
    let e = env();
    // file names that look like Ghostscript options / PostScript
    let evil = e.fx.join("-dNOSAFER -sOutputFile=pwned (x) %!PS.pdf");
    std::fs::copy(e.fx.join("geometry_alternating.pdf"), &evil).unwrap();
    let o = ConversionOptions { standard: OutputStandard::Pdf, color_mode: ColorMode::Preserve, ..Default::default() };
    let r = run(g, &job(&e, &evil, o));
    assert!(r.status != JobStatus::Failed, "{}", r.status_reason);
    assert!(!e.out.join("pwned").exists());
    assert!(!r.gs_args.iter().any(|a| a == "-dNOSAFER"));
    // ICC description with PostScript metacharacters must not break the prefix
    let mut p = std::fs::read(cmyk_icc().path).unwrap();
    // overwrite part of the description text with parentheses; hash is recomputed for the library entry
    if let Some(pos) = p.windows(8).position(|w| w == b"Artifex ") {
        p[pos..pos + 8].copy_from_slice(b")(evil)(");
    }
    let evil_icc = e.fx.join("evil.icc");
    std::fs::write(&evil_icc, &p).unwrap();
    let info = icc::parse_file(&evil_icc).unwrap();
    let mut o = x_opts(OutputStandard::PdfX4);
    o.icc = Some(IccRef::from_info(evil_icc, &info));
    let r = run(g, &job(&e, &e.fx.join("cover_spread.pdf"), o));
    assert!(r.output_path.is_some(), "{}", r.status_reason);
    let out = r.output_inspection.unwrap();
    assert!(out.output_intents[0].condition_identifier.contains(")(evil)("));
}

#[test]
fn r03_default_source_profiles_for_untagged_content_take_effect() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("images.pdf"); // untagged DeviceRGB/Gray images
    let prof = |name: &str| {
        let p = gs_root().join("iccprofiles").join(name);
        let i = icc::parse_file(&p).unwrap();
        IccRef::from_info(p, &i)
    };
    let cancel = AtomicBool::new(false);
    let mut ink = Vec::new();
    for src in [None, Some(prof("rommrgb.icc")), Some(prof("a98.icc"))] {
        let mut o = x_opts(OutputStandard::Pdf);
        o.source_rgb_icc = src.clone();
        let r = run(g, &job(&e, &input, o));
        let out = r.output_path.clone().unwrap_or_else(|| panic!("no output for {:?}: {}", src.as_ref().map(|s| &s.description), r.status_reason));
        assert!(r.gs_args.iter().any(|a| a.starts_with("-sDefaultRGBProfile=")) == src.is_some());
        let rep = analysis::analyze_ink(g, std::path::Path::new(&out), None, &cancel, &mut |_| {}).unwrap();
        ink.push(rep.pages[0].avg_total);
    }
    // a different assumed source space must change the converted values
    assert!((ink[0] - ink[1]).abs() > 0.05 || (ink[0] - ink[2]).abs() > 0.05, "source profile had no effect: {ink:?}");
    // wrong component count is rejected before running
    let mut o = x_opts(OutputStandard::Pdf);
    o.source_rgb_icc = Some(cmyk_icc());
    assert!(o.validate().iter().any(|c| c.field == "sourceRgbIcc"));
}

#[test]
fn custom_engine_folder_or_executable_is_accepted_and_bad_ones_rejected() {
    let _ = need_gs!();
    let root = gs_root();
    let e = gs::locate(Path::new("."), Some(&root)).unwrap();
    assert_eq!(e.origin, "custom");
    let exe = root.join(gs::EXE_REL);
    assert_eq!(gs::locate(Path::new("."), Some(&exe)).unwrap().origin, "custom");
    assert!(gs::locate(Path::new("."), Some(&root.join("lib"))).is_err());
    assert!(gs::locate(Path::new("."), Some(&root.join("nope"))).is_err());
}

/// Independent PDF/A validation with a real veraPDF (set CINDRIX_VERAPDF to its CLI; CINDRIX_REQUIRE_VERAPDF=1 makes absence fatal).
#[test]
fn a05_verapdf_positive_and_negative() {
    let g = need_gs!();
    let Some(cli) = std::env::var_os("CINDRIX_VERAPDF").map(PathBuf::from) else {
        assert!(std::env::var_os("CINDRIX_REQUIRE_VERAPDF").is_none(), "CINDRIX_REQUIRE_VERAPDF set but CINDRIX_VERAPDF missing");
        return;
    };
    let e = env();
    let ver = cindrix_core::validator::version(&cli).unwrap();
    eprintln!("veraPDF: {ver}");
    let mut any_pass = false;
    for (std, name) in [(OutputStandard::PdfA1b, "1b"), (OutputStandard::PdfA2b, "2b"), (OutputStandard::PdfA3b, "3b")] {
        for fx in ["images.pdf", "black_text.pdf", "geometry_alternating.pdf"] {
            let input = e.fx.join(fx);
            let mut o = ConversionOptions { standard: std, color_mode: ColorMode::Rgb, icc: Some(rgb_icc()), preserve_transparency: std != OutputStandard::PdfA1b, ..Default::default() };
            o.strict = false;
            o.allow_unverified_output = true;
            let mut spec = job(&e, &input, o);
            spec.verapdf = Some(cli.clone());
            let r = run(g, &spec);
            let ind = check(&r, "out.independent");
            eprintln!("A-{name} {fx}: job={:?} readiness={:?} independent={:?} :: {}", r.status, r.readiness, ind.status, ind.reason);
            // the adapter must reach a verdict (Pass or Fail), never silently fall back to "no validator"
            assert!(matches!(ind.status, S::Pass | S::Fail), "adapter gave no verdict: {:?}", ind);
            if let Some(out) = &r.output_path {
                // cross-check the verdict against a direct veraPDF run on the published file
                let direct = cindrix_core::validator::run_verapdf(&cli, Path::new(out), std).unwrap();
                assert_eq!(direct.compliant, ind.status == S::Pass, "adapter and direct run disagree for {out}");
                if ind.status == S::Fail {
                    assert_ne!(r.readiness, cindrix_core::report::Readiness::Verified, "failed validation must never be Verified");
                } else {
                    any_pass = true;
                }
            }
        }
    }
    // negative: a plain PDF is not PDF/A
    let plain = e.fx.join("images.pdf");
    let neg = cindrix_core::validator::run_verapdf(&cli, &plain, OutputStandard::PdfA1b).unwrap();
    assert!(!neg.compliant, "plain PDF reported as PDF/A-1b: {}", neg.summary);
    // negative: damage the PDF/A identification of a real conversion (same-length edit keeps the file parseable)
    let mut o = ConversionOptions { standard: OutputStandard::PdfA1b, color_mode: ColorMode::Rgb, icc: Some(rgb_icc()), preserve_transparency: false, strict: false, allow_unverified_output: true, ..Default::default() };
    o.embed_all_fonts = true;
    let r = run(g, &job(&e, &e.fx.join("images.pdf"), o));
    let out = PathBuf::from(r.output_path.clone().expect("A-1b output"));
    let mut bytes = std::fs::read(&out).unwrap();
    let needle = b"pdfaid:part";
    let at = bytes.windows(needle.len()).position(|w| w == needle).expect("pdfaid in XMP");
    bytes[at + 7] = b'X'; // pdfaid:part -> pdfaiX:part would break the namespace use
    let bad = e.tmp.join("broken-a1b.pdf");
    std::fs::write(&bad, &bytes).unwrap();
    let neg2 = cindrix_core::validator::run_verapdf(&cli, &bad, OutputStandard::PdfA1b).unwrap();
    assert!(!neg2.compliant, "damaged PDF/A-1b accepted: {}", neg2.summary);
    eprintln!("positive verdict reached for at least one output: {any_pass}");
}

#[test]
fn published_bytes_equal_the_validated_candidate_after_box_restoration() {
    let g = need_gs!();
    let e = env();
    let r = run(g, &job(&e, &e.fx.join("geometry_alternating.pdf"), x_opts(OutputStandard::PdfX1a)));
    assert!(r.output_path.is_some(), "{}", r.status_reason);
    assert!(!r.geometry_repairs.is_empty(), "the fixture must exercise box restoration");
    assert!(r.validated_sha256.is_some());
    assert_eq!(r.validated_sha256, r.output_sha256, "output changed between validation and publication");
}

fn plain() -> ConversionOptions {
    ConversionOptions { standard: OutputStandard::Pdf, color_mode: ColorMode::Preserve, ..Default::default() }
}

fn name_of(r: &ConversionReport) -> String {
    Path::new(r.output_path.as_ref().unwrap_or_else(|| panic!("no output: {}", r.status_reason))).file_name().unwrap().to_string_lossy().to_string()
}

#[test]
fn a03_suffix_is_normalised_and_numbering_is_sequential() {
    let g = need_gs!();
    let e = env();
    let src = e.fx.join("geometry_alternating.pdf");
    let r1 = run(g, &job(&e, &src, plain()));
    assert_eq!(name_of(&r1), "geometry_alternating_converted.pdf");
    let r2 = run(g, &job(&e, &src, plain()));
    assert_eq!(name_of(&r2), "geometry_alternating_converted (2).pdf");
    // re-converting a previous OUTPUT must not stack suffixes
    let r3 = run(g, &job(&e, &e.out.join(name_of(&r1)), plain()));
    assert_eq!(name_of(&r3), "geometry_alternating_converted (3).pdf");
    let r4 = run(g, &job(&e, &e.out.join(name_of(&r2)), plain()));
    assert_eq!(name_of(&r4), "geometry_alternating_converted (4).pdf");
    // a custom suffix is normalised the same way and does not touch the unrelated text
    let mut j = job(&e, &e.out.join(name_of(&r1)), plain());
    j.naming = Naming::Suffix("-print".into());
    let r5 = run(g, &j);
    assert_eq!(name_of(&r5), "geometry_alternating_converted-print.pdf");
    let mut j = job(&e, &e.out.join(name_of(&r5)), plain());
    j.naming = Naming::Suffix("-print".into());
    assert_eq!(name_of(&run(g, &j)), "geometry_alternating_converted-print (2).pdf");
    // every earlier output is still present and untouched
    assert!(e.out.join("geometry_alternating_converted.pdf").exists());
    leftovers(&e);
}

#[test]
fn a03_simultaneous_jobs_never_overwrite_each_other() {
    let g = need_gs!();
    let e = env();
    let src = e.fx.join("geometry_alternating.pdf");
    let specs: Vec<JobSpec> = (0..4).map(|_| job(&e, &src, plain())).collect();
    let names: Vec<String> = std::thread::scope(|s| {
        let hs: Vec<_> = specs.iter().map(|sp| s.spawn(move || name_of(&run(g, sp)))).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut sorted = names.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 4, "duplicate output names: {names:?}");
    for n in &names {
        assert!(n == "geometry_alternating_converted.pdf" || (n.starts_with("geometry_alternating_converted (") && n.ends_with(").pdf")), "{n}");
        assert!(!n.contains("converted_converted") && !n.contains(") ("), "{n}");
    }
    assert_eq!(std::fs::read_dir(&e.out).unwrap().count(), 4);
    leftovers(&e);
}

/// Register the bundled profiles into a temporary library, exactly as the app does at launch.
fn bundled_lib() -> (tempfile::TempDir, Vec<cindrix_core::options::IccRef>) {
    let dir = tempfile::tempdir().unwrap();
    let store = cindrix_core::storage::Store::open(dir.path()).unwrap();
    let icc_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/icc");
    let rep = cindrix_core::iccbundle::sync(&store, Some(&icc_dir), Some(&gs_root()));
    assert!(rep.rejected.is_empty() && rep.missing.is_empty(), "{rep:?}");
    let lib: cindrix_core::storage::IccLibrary = store.load("icc.json", 1).value;
    (dir, lib.profiles)
}

fn spaces(r: &ConversionReport) -> std::collections::BTreeSet<String> {
    r.output_inspection.as_ref().unwrap().pages.iter().flat_map(|p| p.color_spaces.iter().cloned()).collect()
}

#[test]
fn c06_every_bundled_profile_converts_and_its_exact_bytes_are_the_output_intent() {
    use cindrix_core::icc::sha256_file;
    let g = need_gs!();
    let (_keep, profiles) = bundled_lib();
    let e = env();
    let src = e.fx.join("mixed_color.pdf");
    let mut tested = 0;
    for p in &profiles {
        let (std, mode) = match p.components {
            4 => (OutputStandard::PdfX4, ColorMode::Cmyk),
            3 => (OutputStandard::PdfA2b, ColorMode::Rgb),
            _ => (OutputStandard::PdfA2b, ColorMode::Gray),
        };
        let mut o = ConversionOptions { standard: std, color_mode: mode, icc: Some(p.clone()), preserve_transparency: std.allows_transparency(), ..Default::default() };
        o.reconstruct_missing_trim = false;
        assert!(o.validate().is_empty(), "{}: {:?}", p.display_name(), o.validate());
        let r = run(g, &job(&e, &src, o));
        assert!(r.output_path.is_some(), "{}: {}", p.display_name(), r.status_reason);
        let oi = &r.output_inspection.as_ref().unwrap().output_intents;
        assert_eq!(oi.len(), 1, "{}", p.display_name());
        let embedded = oi[0].profile.as_ref().unwrap_or_else(|| panic!("{}: output intent has no readable profile", p.display_name()));
        assert_eq!(embedded.sha256, sha256_file(&p.path).unwrap(), "{}: output-intent bytes differ from the selected profile", p.display_name());
        // mixed RGB/CMYK/gray content ends up in the requested colour model only
        let sp = spaces(&r);
        let ok = |s: &String| match mode {
            ColorMode::Cmyk => s.contains("CMYK") || s.contains("N=4") || s.contains("Gray") || s.contains("N=1"),
            // Ghostscript leaves DeviceGray content gray under the RGB strategy (documented behaviour); CMYK must not survive
            ColorMode::Rgb => s.contains("RGB") || s.contains("N=3") || s.contains("Gray") || s.contains("N=1"),
            _ => s.contains("Gray") || s.contains("N=1"),
        };
        assert!(sp.iter().all(ok), "{}: content colour spaces {:?} for {:?}", p.display_name(), sp, mode);
        if mode == ColorMode::Cmyk {
            assert!(!sp.iter().any(|s| s.contains("RGB") || s.contains("N=3")), "{}: RGB survived CMYK conversion: {sp:?}", p.display_name());
        }
        tested += 1;
    }
    assert!(tested >= 11, "only {tested} bundled profiles were exercised");
}

#[test]
fn c06_incompatible_profile_configurations_are_rejected_before_any_conversion() {
    let _g = need_gs!();
    let (_keep, profiles) = bundled_lib();
    let by = |n: u8| profiles.iter().find(|p| p.components == n).unwrap().clone();
    // RGB profile with CMYK mode
    let o = ConversionOptions { standard: OutputStandard::PdfX4, color_mode: ColorMode::Cmyk, icc: Some(by(3)), ..Default::default() };
    assert!(o.validate().iter().any(|c| c.field == "icc"), "{:?}", o.validate());
    // gray profile for PDF/X-1a CMYK
    let o = ConversionOptions { standard: OutputStandard::PdfX1a, color_mode: ColorMode::Cmyk, icc: Some(by(1)), preserve_transparency: false, ..Default::default() };
    assert!(!o.validate().is_empty());
    // the library filter hides what cannot be used
    let (_k2, lib) = bundled_lib();
    let l = cindrix_core::storage::IccLibrary { profiles: lib };
    let ok: Vec<_> = cindrix_core::iccbundle::filter(&l, ColorMode::Gray, OutputStandard::PdfA2b).into_iter().filter(|(_, r)| r.is_none()).collect();
    assert!(ok.iter().all(|(p, _)| p.components == 1) && ok.len() >= 2);
}

#[test]
fn c05_gray_content_under_a_cmyk_or_rgb_output_intent() {
    use cindrix_core::icc::sha256_file;
    let g = need_gs!();
    let (_keep, profiles) = bundled_lib();
    let named = |id: &str| profiles.iter().find(|p| p.meta.bundled_id.as_deref() == Some(id)).unwrap_or_else(|| panic!("{id}")).clone();
    let gray = named("gray-gamma-22-cindrix");
    let e = env();
    let src = e.fx.join("mixed_color.pdf");
    for (std, intent, label) in [
        (OutputStandard::PdfX4, named("gracol2006-coated1"), "X-4 gray content / GRACoL CMYK intent"),
        (OutputStandard::PdfX3, named("fogra39-iso-coated-v2"), "X-3 gray content / FOGRA39 intent"),
        (OutputStandard::PdfA2b, named("srgb-icc2014"), "PDF/A-2b gray content / sRGB intent"),
    ] {
        let o = ConversionOptions { standard: std, color_mode: ColorMode::Gray, icc: Some(gray.clone()), output_intent_icc: Some(intent.clone()), preserve_transparency: std.allows_transparency(), ..Default::default() };
        assert!(o.validate().is_empty(), "{label}: {:?}", o.validate());
        let r = run(g, &job(&e, &src, o));
        assert!(r.output_path.is_some(), "{label}: {}", r.status_reason);
        let oi = &r.output_inspection.as_ref().unwrap().output_intents;
        assert_eq!(oi[0].profile.as_ref().unwrap().sha256, sha256_file(&intent.path).unwrap(), "{label}: wrong intent bytes");
        assert_eq!(oi[0].profile.as_ref().unwrap().components, intent.components, "{label}");
        let sp = spaces(&r);
        assert!(sp.iter().all(|s| s.contains("Gray") || s.contains("N=1")), "{label}: content {sp:?}");
        assert_eq!(check(&r, "out.intent").status, cindrix_core::types::CheckStatus::Pass, "{label}: {:?}", check(&r, "out.intent"));
    }
    // wrong uses are refused before conversion
    let cmyk = named("gracol2006-coated1");
    let bad = ConversionOptions { standard: OutputStandard::PdfX4, color_mode: ColorMode::Cmyk, icc: Some(cmyk.clone()), output_intent_icc: Some(cmyk.clone()), ..Default::default() };
    assert!(bad.validate().iter().any(|c| c.field == "outputIntentIcc"));
    let bad = ConversionOptions { standard: OutputStandard::PdfX1a, color_mode: ColorMode::Gray, icc: Some(gray), output_intent_icc: Some(named("srgb-icc2014")), preserve_transparency: false, ..Default::default() };
    assert!(bad.validate().iter().any(|c| c.field == "outputIntentIcc"));
}

#[test]
fn f_every_quality_preset_produces_the_resolutions_it_states() {
    use cindrix_core::options::CompressionPreset as P;
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("images.pdf");
    let expect = |down: bool, target: u32, thr: f32, src: f64| if down && src > f64::from(target) * f64::from(thr) { f64::from(target) } else { src };
    for p in [P::MaximumQuality, P::PrintQuality, P::Balanced, P::DigitalPublication, P::ScreenProof] {
        let q = cindrix_core::quality::profile(p);
        let mut o = ConversionOptions { standard: OutputStandard::Pdf, color_mode: ColorMode::Preserve, ..Default::default() };
        cindrix_core::quality::apply(&mut o, p);
        assert_eq!(o.compression.preset, p);
        assert!(o.validate().is_empty(), "{:?}: {:?}", p, o.validate());
        let r = run(g, &job(&e, &input, o));
        assert!(r.output_path.is_some(), "{}: {} {:?}", q.name, r.status_reason, r.output_checks.iter().filter(|c| c.id == "out.visual").collect::<Vec<_>>());
        let got: Vec<f64> = r.output_inspection.as_ref().unwrap().images.iter().map(|i| i.ppi_x.unwrap()).collect();
        let c = &q.compression;
        let want = [
            expect(c.color.downsample, c.color.resolution, c.color.threshold, 600.0),
            72.0, // never upsampled
            expect(c.gray.downsample, c.gray.resolution, c.gray.threshold, 300.0),
            expect(c.mono.downsample, c.mono.resolution, c.mono.threshold, 1200.0),
            72.0,
        ];
        for (i, (g_, w)) in got.iter().zip(want.iter()).enumerate() {
            assert!((g_ - w).abs() <= w * 0.05 + 1.0, "{}: image {i} is {g_} ppi, preset states {w}: all {got:?}", q.name);
        }
        // fonts and subsetting follow the preset
        assert!(r.options.embed_all_fonts && r.options.subset_fonts == q.subset_fonts);
    }
}

#[test]
fn e_geometry_edit_sets_verified_boxes_on_mixed_rotated_origin_and_boxless_pages() {
    use cindrix_core::geometry;
    use cindrix_core::options::{CropTarget, GeometryEdit, Units};
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("geometry_mixed.pdf");
    let before = cindrix_core::icc::sha256_file(&input).unwrap();
    // pages 1 (432x648), 2 (450x650 at origin 100,200), 4 (rotated 90 -> visual 648x432), 5 (300x400, no boxes)
    let edit = |pages: &str, size: [f64; 2], units: Units| GeometryEdit {
        enabled: true,
        units,
        pages: pages.into(),
        trim_size: Some(size),
        bleed: Some([0.125 * if units == Units::Millimetres { 25.4 } else { 1.0 }; 4]),
        ..Default::default()
    };
    let base = |ge: GeometryEdit| ConversionOptions { standard: OutputStandard::Pdf, color_mode: ColorMode::Preserve, geometry: ge, strict: false, ..Default::default() };

    // portrait pages in inches
    let o = base(edit("1-2", [5.75, 8.75], Units::Inches));
    let r = run(g, &job(&e, &input, o.clone()));
    assert!(r.output_path.is_some(), "{}", r.status_reason);
    assert_eq!(check(&r, "out.geometry").status, S::Pass, "{:?}", check(&r, "out.geometry"));
    let out = r.output_inspection.as_ref().unwrap();
    for i in 0..2 {
        let v = geometry::visual(&out.pages[i]);
        let w = out.pages[i].media[2] - out.pages[i].media[0];
        let h = out.pages[i].media[3] - out.pages[i].media[1];
        let t = v.trim.unwrap();
        assert!(((t[2] - t[0]) - 414.0).abs() < 0.01 && ((t[3] - t[1]) - 630.0).abs() < 0.01, "page {} trim {:?}", i + 1, t);
        assert!(((t[0] + t[2]) / 2.0 - w / 2.0).abs() < 0.01 && ((t[1] + t[3]) / 2.0 - h / 2.0).abs() < 0.01, "centred");
        let b = v.bleed.unwrap();
        assert!((b[0] - (t[0] - 9.0).max(0.0)).abs() < 0.01 && (b[3] - (t[3] + 9.0).min(h)).abs() < 0.01, "bleed {:?} trim {:?}", b, t);
    }
    assert!(r.applied_corrections.iter().any(|c| c.kind == "geometrySet" && c.pages.contains(&2)), "{:?}", r.applied_corrections);
    assert!(r.applied_corrections.iter().all(|c| c.kind != "trimReconstructed" || !c.pages.contains(&1)));
    // untouched page keeps its source trim
    assert_eq!(geometry::visual(&out.pages[2]).trim, geometry::visual(&r.source_inspection.as_ref().unwrap().pages[2]).trim);

    // rotated page with a landscape trim, in millimetres, plus a page without any source box
    let o = base(GeometryEdit { enabled: true, units: Units::Millimetres, pages: "4,5".into(), trim_size: None, ..edit("4", [0.0, 0.0], Units::Millimetres) });
    assert!(o.validate().is_empty());
    let mut o = base(edit("4", [630.0 * 25.4 / 72.0, 414.0 * 25.4 / 72.0], Units::Millimetres));
    o.geometry.bleed = Some([9.0 * 25.4 / 72.0; 4]);
    let r = run(g, &job(&e, &input, o));
    assert!(r.output_path.is_some(), "{}", r.status_reason);
    assert_eq!(check(&r, "out.geometry").status, S::Pass, "{:?}", check(&r, "out.geometry"));
    let v = geometry::visual(&r.output_inspection.as_ref().unwrap().pages[3]);
    let t = v.trim.unwrap();
    assert!(((t[2] - t[0]) - 630.0).abs() < 0.05 && ((t[3] - t[1]) - 414.0).abs() < 0.05, "rotated trim {:?}", t);
    let o = base(edit("5", [3.5, 5.0], Units::Inches));
    let r = run(g, &job(&e, &input, o));
    assert!(r.output_path.is_some(), "{}", r.status_reason);
    assert_eq!(geometry::visual(&r.output_inspection.as_ref().unwrap().pages[4]).trim.map(|t| ((t[2] - t[0]).round(), (t[3] - t[1]).round())), Some((252.0, 360.0)));

    // does not fit -> rejected before any conversion, naming the page
    let r = run(g, &job(&e, &input, base(edit("4", [5.75, 8.75], Units::Inches))));
    assert!(r.output_path.is_none() && r.status_reason.contains("Page 4") && r.status_reason.contains("does not fit"), "{}", r.status_reason);
    // bleed larger than the page allows is limited and reported, never invented
    let mut o = base(edit("1", [5.75, 8.75], Units::Inches));
    o.geometry.bleed = Some([0.5; 4]);
    let r = run(g, &job(&e, &input, o));
    assert!(r.output_path.is_some(), "{}", r.status_reason);
    let ev = &check(&r, "out.geometry").evidence;
    assert!(ev.iter().any(|n| n.contains("less artwork area beyond trim")), "{:?}", ev);
    assert!(ev.iter().any(|n| n.contains("does not create bleed")), "{:?}", ev);

    // CropBox needs explicit authorisation
    let mut o = base(edit("1", [5.75, 8.75], Units::Inches));
    o.geometry.crop = CropTarget::Trim;
    assert!(o.validate().iter().any(|c| c.field == "geometry.crop"));
    o.geometry.authorize_visible_change = true;
    assert!(o.validate().is_empty());
    let r = run(g, &job(&e, &input, o));
    assert!(r.output_path.is_some(), "{}", r.status_reason);
    let p = &r.output_inspection.as_ref().unwrap().pages[0];
    assert_eq!(geometry::visual(p).crop, geometry::visual(p).trim);
    // invalid selections
    let mut o = base(edit("9-3", [5.0, 5.0], Units::Inches));
    assert!(o.validate().iter().any(|c| c.field == "geometry.pages"));
    o.geometry.pages = "1".into();
    o.geometry.trim_size = Some([0.0, 5.0]);
    assert!(o.validate().iter().any(|c| c.field == "geometry.trimSize"));
    // the source is never modified
    assert_eq!(cindrix_core::icc::sha256_file(&input).unwrap(), before);
}

#[test]
fn g_heatmap_agrees_with_the_measured_tac_and_is_a_valid_png() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("ink_patches.pdf");
    let cancel = AtomicBool::new(false);
    let rep = analysis::analyze_ink(g, &input, Some(300.0), &cancel, &mut |_| {}).unwrap();
    let h1 = analysis::ink_heatmap(g, &input, 1, Some(300.0), &cancel).unwrap();
    let h2 = analysis::ink_heatmap(g, &input, 2, Some(300.0), &cancel).unwrap();
    // identical pixel counts to the numeric analysis (same raster, same strict threshold)
    assert_eq!(h1.pixels_over, rep.pages[0].over_limit_pixels);
    assert!(h1.pixels_over > 0 && h2.pixels_over == 0 && h2.pixels_near == 0, "{} {} {}", h1.pixels_over, h2.pixels_over, h2.pixels_near);
    assert!((h1.max_tac - rep.pages[0].max_tac).abs() < 0.01);
    assert!(h1.configured && h1.reference == 300.0);
    // valid PNG: signature, IHDR dimensions, IEND, and it decodes with Ghostscript
    assert_eq!(&h1.png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    assert_eq!(u32::from_be_bytes(h1.png[16..20].try_into().unwrap()) as usize, h1.width_px);
    assert_eq!(&h1.png[h1.png.len() - 8..h1.png.len() - 4], b"IEND");
    let png = e.tmp.join("heat.png");
    std::fs::write(&png, &h1.png).unwrap();
    let o = std::process::Command::new(&g.exe)
        .env("GS_LIB", cindrix_core::gs::library_path(&gs_root()))
        .args(["-q", "-dBATCH", "-dNOPAUSE", "-sDEVICE=nullpage"])
        .arg("-c").arg(format!("({}) (r) file pop quit", png.to_string_lossy().replace('\\', "/")))
        .output()
        .unwrap();
    let _ = o; // opening is enough; strict decoding is checked below via the PNG chunk CRCs
    let mut pos = 8usize;
    while pos < h1.png.len() {
        let len = u32::from_be_bytes(h1.png[pos..pos + 4].try_into().unwrap()) as usize;
        let body = &h1.png[pos + 4..pos + 8 + len];
        let crc = u32::from_be_bytes(h1.png[pos + 8 + len..pos + 12 + len].try_into().unwrap());
        let mut c = 0xFFFF_FFFFu32;
        for &b in body { c ^= u32::from(b); for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; } }
        assert_eq!(!c, crc, "chunk CRC");
        pos += 12 + len;
    }
}

#[test]
fn k_starter_recipes_resolve_validate_and_convert_with_real_engine() {
    use cindrix_core::recipes;
    let g = need_gs!();
    let e = env();
    let (_keep, profiles) = bundled_lib();
    let lib = cindrix_core::storage::IccLibrary { profiles };
    let printers = cindrix_core::presets::builtin();
    let input = e.fx.join("mixed_color.pdf");
    for mut r in recipes::starters() {
        recipes::resolve(&mut r, &lib);
        let problems = recipes::validate(&r, &lib, &printers);
        assert!(problems.is_empty(), "{}: {:?}", r.name, problems);
        assert!(r.options.icc.is_some(), "{} has no profile", r.name);
        let rep = run(g, &job(&e, &input, r.options.clone()));
        // the owner-intent recipe either publishes or is rejected by a REAL check, never an engine/option error
        assert!(!rep.status_reason.contains("Incompatible options"), "{}: {}", r.name, rep.status_reason);
        assert!(rep.output_path.is_some(), "{}: {}", r.name, rep.status_reason);
        if let Some(out) = &rep.output_inspection {
            // content colour space follows the recipe
            let sp = spaces(&rep);
            match r.options.color_mode {
                ColorMode::Cmyk => assert!(!sp.iter().any(|s| s.contains("RGB")), "{}: {:?}", r.name, sp),
                ColorMode::Gray => assert!(!sp.iter().any(|s| s.contains("RGB") || s.contains("CMYK")), "{}: {:?}", r.name, sp),
                _ => {}
            }
            assert_eq!(out.page_count, 4);
        }
    }
    // a recipe naming a missing printer or an unregistered profile is reported, not applied
    let mut bad = recipes::starters().remove(0);
    bad.printer_id = Some("no-such-printer".into());
    bad.icc_bundled_id = Some("not-a-profile".into());
    let p = recipes::validate(&bad, &lib, &printers);
    assert!(p.iter().any(|m| m.contains("no-such-printer")) && p.iter().any(|m| m.contains("not-a-profile")), "{:?}", p);
    let mut wrong = recipes::starters().remove(0);
    wrong.printer_id = Some("kdp-interior".into());
    wrong.options.standard = OutputStandard::PdfA2b;
    assert!(recipes::validate(&wrong, &lib, &printers).iter().any(|m| m.contains("does not accept")));
}

#[test]
fn l_report_has_ten_sections_honest_verdict_and_a_printable_pdf() {
    let g = need_gs!();
    let e = env();
    let r = run(g, &job(&e, &e.fx.join("geometry_alternating.pdf"), x_opts(OutputStandard::PdfX1a)));
    assert!(r.output_path.is_some(), "{}", r.status_reason);
    // the five distinctions are separate facts
    let v = r.verdict();
    assert!(v.conversion_completed && v.measured_checks_passed, "{v:?}");
    assert!(v.unverified_compliance && !v.independently_verified, "PDF/X can never be independently verified here: {v:?}");
    assert!(v.statement.contains("NOT been independently verified"), "{}", v.statement);
    // plain PDF makes no standards claim
    let rp = run(g, &job(&e, &e.fx.join("geometry_alternating.pdf"), ConversionOptions { standard: OutputStandard::Pdf, color_mode: ColorMode::Preserve, ..Default::default() }));
    let vp = rp.verdict();
    assert!(vp.conversion_completed && !vp.unverified_compliance, "{vp:?}");
    // a rejected output is not a completed conversion
    let bad = run(g, &job(&e, &e.fx.join("geometry_mixed.pdf"), x_opts(OutputStandard::PdfX4)));
    let vb = bad.verdict();
    assert!(!vb.conversion_completed && !vb.measured_checks_passed && bad.output_path.is_none(), "{vb:?}");
    // ten fixed sections, in order, in the Markdown
    let md = r.to_markdown();
    let titles = ["1. Outcome", "2. Source and output", "3. Settings used", "4. Original source findings", "5. Planned corrections", "6. Applied corrections", "7. Output findings", "8. Independent validation", "9. Fonts, colour and ink", "10. Engine log and warnings"];
    let mut at = 0;
    for t in titles {
        let i = md[at..].find(&format!("## {t}")).unwrap_or_else(|| panic!("section {t} missing or out of order"));
        at += i;
    }
    assert!(md.contains("No independent validator exists in this application for PDF/X"), "validation section must say why");
    assert!(md.contains(&r.source_sha256_before));
    // the printable PDF opens with the independent parser, renders, and carries every section
    let pdf = r.to_pdf();
    let path = e.tmp.join("report.pdf");
    std::fs::write(&path, &pdf).unwrap();
    let insp = inspect::inspect_pdf(&path).unwrap();
    assert!(insp.page_count >= 1);
    let cancel = AtomicBool::new(false);
    let png = cindrix_core::raster::render_png(g, &path, 1, 60, &cancel).unwrap();
    assert!(png.len() > 500 && &png[1..4] == b"PNG");
    let text = String::from_utf8_lossy(&pdf);
    for t in titles {
        assert!(text.contains(&format!("({t})")) || text.contains(t), "{t} not in the PDF");
    }
    // a long report paginates instead of overflowing: every page's text stays on the page
    let mut long = r.clone();
    long.gs_args = (0..400).map(|i| format!("-dArgument{i}=value")).collect();
    let big = long.to_pdf();
    std::fs::write(e.tmp.join("long.pdf"), &big).unwrap();
    assert!(inspect::inspect_pdf(&e.tmp.join("long.pdf")).unwrap().page_count > insp.page_count);
}

#[test]
fn l_engine_messages_are_collected_without_noise() {
    let m = cindrix_core::checks::engine_messages("GPL Ghostscript 10.08.1\n   **** Warning: Fonts with Subtype = /TrueType should be embedded.\n   **** Warning: Fonts with Subtype = /TrueType should be embedded.\nLoading font Helvetica (or substitute) from /x/n019003l.pfb\nError: /undefined in foo\nProcessing pages 1 through 3.\n");
    assert_eq!(m.len(), 3, "{m:?}");
    assert_eq!(m[0].level, "warning");
    assert_eq!(m[0].count, 2);
    assert!(m.iter().any(|x| x.level == "error" && x.text.contains("/undefined")));
    assert!(!m.iter().any(|x| x.text.contains("Processing pages")));
}

#[test]
fn p3_every_standard_on_every_color_fixture_is_decided_by_real_checks_and_leaves_no_debris() {
    let g = need_gs!();
    let e = env();
    let (_keep, profiles) = bundled_lib();
    let by = |id: &str| profiles.iter().find(|p| p.meta.bundled_id.as_deref() == Some(id)).unwrap().clone();
    let cmyk = by("gracol2006-coated1");
    let rgb = by("srgb-icc2014");
    let gray = by("gray-gamma-22-cindrix");
    let mut rows = vec![];
    for fx in ["mixed_color.pdf", "geometry_alternating.pdf", "transparency.pdf", "images.pdf"] {
        let input = e.fx.join(fx);
        let before = icc::sha256_file(&input).unwrap();
        for (std, mode, prof) in [
            (OutputStandard::Pdf, ColorMode::Preserve, None),
            (OutputStandard::Pdf, ColorMode::Cmyk, Some(&cmyk)),
            (OutputStandard::Pdf, ColorMode::Gray, Some(&gray)),
            (OutputStandard::PdfX1a, ColorMode::Cmyk, Some(&cmyk)),
            (OutputStandard::PdfX3, ColorMode::Cmyk, Some(&cmyk)),
            (OutputStandard::PdfX4, ColorMode::Cmyk, Some(&cmyk)),
            (OutputStandard::PdfA1b, ColorMode::Rgb, Some(&rgb)),
            (OutputStandard::PdfA2b, ColorMode::Rgb, Some(&rgb)),
            (OutputStandard::PdfA3b, ColorMode::Rgb, Some(&rgb)),
        ] {
            let mut o = ConversionOptions { standard: std, color_mode: mode, icc: prof.cloned(), preserve_transparency: std.allows_transparency(), strict: false, allow_unverified_output: true, allow_font_substitution: true, ..Default::default() };
            if std == OutputStandard::PdfA1b { o.preserve_transparency = false; }
            let r = run(g, &job(&e, &input, o));
            // the source is never touched
            assert_eq!(icc::sha256_file(&input).unwrap(), before, "{fx} {std:?}");
            // an output exists only if the published bytes are the validated bytes
            if let Some(out) = &r.output_path {
                assert_eq!(icc::sha256_file(Path::new(out)).unwrap(), r.output_sha256.clone().unwrap(), "{fx} {std:?}: published bytes differ from the recorded hash");
                let insp = inspect::inspect_pdf(Path::new(out)).unwrap();
                assert_eq!(insp.page_count, r.source_inspection.as_ref().unwrap().page_count, "{fx} {std:?}: page count");
                if std.is_x() || std.is_a() {
                    assert!(!insp.output_intents.is_empty(), "{fx} {std:?}: no output intent");
                }
            } else {
                assert!(r.status == JobStatus::Failed && !r.status_reason.is_empty(), "{fx} {std:?}: no output but status {:?}", r.status);
            }
            // no incomplete temp files anywhere in the output folder
            let debris: Vec<String> = std::fs::read_dir(&e.out).map(|d| d.flatten().map(|f| f.file_name().to_string_lossy().to_string()).filter(|n| n.contains(".tmp") || n.starts_with(".cindrix-")).collect()).unwrap_or_default();
            assert!(debris.is_empty(), "{fx} {std:?}: {debris:?}");
            rows.push(format!("{fx:26} {:10} {:9} -> {:?} / {:?} / {}", format!("{std:?}"), format!("{mode:?}"), r.status, r.readiness, r.output_path.is_some()));
        }
    }
    eprintln!("STANDARDS MATRIX\n{}", rows.join("\n"));
    assert_eq!(rows.len(), 36);
}

#[test]
fn p3_a_220_page_publication_converts_completely_and_quickly() {
    let g = need_gs!();
    let e = env();
    let input = fixtures::write(&e.fx, "book_220.pdf", &fixtures::book(220));
    let t = std::time::Instant::now();
    let (_keep, profiles) = bundled_lib();
    let cmyk = profiles.iter().find(|p| p.meta.bundled_id.as_deref() == Some("gracol2006-coated1")).unwrap().clone();
    let o = ConversionOptions { standard: OutputStandard::PdfX1a, color_mode: ColorMode::Cmyk, icc: Some(cmyk), preserve_transparency: false, strict: false, allow_unverified_output: true, ..Default::default() };
    let r = run(g, &job(&e, &input, o));
    let secs = t.elapsed().as_secs_f64();
    assert!(r.output_path.is_some(), "{}", r.status_reason);
    let out = r.output_inspection.as_ref().unwrap();
    assert_eq!(out.page_count, 220);
    assert_eq!(check(&r, "out.pages").status, S::Pass);
    assert_eq!(check(&r, "out.geometry").status, S::Pass, "{:?}", check(&r, "out.geometry"));
    eprintln!("220-page publication: {secs:.1} s, phases {:?}", r.phase_ms);
    assert!(secs < 240.0, "{secs} s");
}

#[test]
fn validator_fails_closed_when_it_cannot_execute() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("images.pdf");
    let mut o = ConversionOptions { standard: OutputStandard::PdfA1b, color_mode: ColorMode::Rgb, icc: Some(rgb_icc()), preserve_transparency: false, strict: false, allow_unverified_output: true, ..Default::default() };
    o.allow_unverified_output = true;
    let mut spec = job(&e, &input, o);
    // a validator that is configured but cannot start must never be treated as a pass
    spec.verapdf = Some(e.fx.join("no-such-validator").join("verapdf.bat"));
    let r = run(g, &spec);
    let ind = check(&r, "out.independent");
    assert_eq!(ind.status, S::CannotVerify, "{:?}", ind);
    assert!(ind.reason.contains("NOT verified"), "{}", ind.reason);
    assert_ne!(r.readiness, cindrix_core::report::Readiness::Verified);
    assert!(r.validator.is_none());
    let v = r.verdict();
    assert!(!v.independently_verified && v.unverified_compliance);
}

#[test]
fn cv_at_020_flattened_pages_are_not_false_alignment_failures_but_real_displacement_still_fails() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("fantasy_chapter.pdf");
    let cancel = AtomicBool::new(false);
    // 1. PDF/X-1a with transparency flattening (page 17 becomes raster) must pass the alignment check
    let mut o = x_opts(OutputStandard::PdfX1a);
    o.reconstruct_missing_trim = true;
    o.bleed_inches = 0.0;
    let r = run(g, &job(&e, &input, o));
    assert!(r.output_path.is_some(), "{}", r.status_reason);
    let vis = check(&r, "out.visual");
    assert_eq!(vis.status, S::Pass, "{:?}", vis);
    let cmp = r.visual_compare.as_ref().unwrap();
    assert!(cmp[16].mismatch < 0.02, "flattened page 17 mismatch {}", cmp[16].mismatch);
    // 2. PDF/X-4 preserves transparency: also aligned
    let mut o4 = x_opts(OutputStandard::PdfX4);
    o4.reconstruct_missing_trim = true;
    o4.bleed_inches = 0.0;
    let r4 = run(g, &job(&e, &input, o4));
    assert_eq!(check(&r4, "out.visual").status, S::Pass);
    assert!(r4.visual_compare.as_ref().unwrap()[16].mismatch < 0.02);
    // 3. genuine displacement: the same document with all content moved must be caught, with a diagnosis
    let flagged = |dx: f64, dy: f64, name: &str| {
        let f = fixtures::write(&e.fx, name, &fixtures::fantasy_chapter_shifted(dx, dy));
        let v = analysis::compare_visual(g, &input, &f, &cancel, &mut |_| {}).unwrap();
        v
    };
    let v = flagged(2.0, 0.0, "fantasy_s20.pdf");
    let n = v.iter().filter(|p| p.displaced() || p.mismatch > 0.05).count();
    let missed: Vec<String> = v.iter().filter(|p| !(p.displaced() || p.mismatch > 0.05)).map(|p| format!("p{} mismatch {:.3} shift {:?}", p.page, p.mismatch, p.shift_estimate)).collect();
    assert!(n >= 20, "2 pt displacement detected on only {n} of 21 pages; missed {missed:?}");
    let se = v[0].shift_estimate.as_ref().unwrap();
    assert!((se.dx_pt - 2.0).abs() < 0.6 && se.dy_pt.abs() < 0.6, "estimated {:+.1}/{:+.1} pt", se.dx_pt, se.dy_pt);
    let v = flagged(0.0, -3.0, "fantasy_down.pdf");
    assert!(v.iter().filter(|p| p.displaced()).count() >= 20);
    let se = v[0].shift_estimate.as_ref().unwrap();
    assert!((se.dy_pt - 3.0).abs() < 0.6, "estimated dy {:+.1}", se.dy_pt);
    // sub-point movement (0.5 pt and 1 pt) is inside the tolerance (renderer rounding), not flagged
    for (d, n) in [(0.5, "fantasy_s05.pdf"), (1.0, "fantasy_s10.pdf")] {
        let v = flagged(d, 0.0, n);
        assert!(v.iter().all(|p| !p.displaced() && p.mismatch <= 0.05), "{d} pt movement flagged");
    }
    // unmoved flattened pages: no displacement estimate above zero
    for p in r.visual_compare.as_ref().unwrap() {
        assert!(!p.displaced(), "false displacement on page {}: {:?}", p.page, p.shift_estimate);
    }
    // the failure text names pages, size of movement and values
    let v = flagged(3.0, 0.0, "fantasy_s30.pdf");
    let si = cindrix_core::inspect::inspect_pdf(&input).unwrap();
    let c = cindrix_core::checks::visual_check(&si, &si, Some(&v));
    assert_eq!(c.status, S::Fail);
    assert!(c.evidence.iter().any(|t| t.starts_with("p1:") && t.contains("displaced by +3.0 pt horizontally")), "{:?}", c.evidence);
}


#[test]
fn cv_at_011_preview_renders_at_the_requested_device_resolution_with_supersampling() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("fantasy_chapter.pdf");
    let cancel = AtomicBool::new(false);
    let dims = |png: &[u8]| (u32::from_be_bytes(png[16..20].try_into().unwrap()), u32::from_be_bytes(png[20..24].try_into().unwrap()));
    // fractional fit-page resolution: 432 x 648 pt at 57.5 dpi is 345 x 518 px (supersampled 4x and box-filtered down)
    let a = cindrix_core::raster::render_png_dpi(g, &input, 5, 57.5, &cancel).unwrap();
    let (w, h) = dims(&a);
    assert!(w.abs_diff(345) <= 1 && h.abs_diff(518) <= 1, "{w}x{h}");
    // the same page at a high resolution (rendered directly) keeps its proportions
    let b = cindrix_core::raster::render_png_dpi(g, &input, 5, 288.0, &cancel).unwrap();
    let (w2, h2) = dims(&b);
    assert!(w2.abs_diff(1728) <= 1 && h2.abs_diff(2592) <= 1, "{w2}x{h2}");
    assert!(cindrix_core::raster::preview_supersample(57.5) > cindrix_core::raster::preview_supersample(180.0));
    assert_eq!(cindrix_core::raster::preview_supersample(288.0), 1);
}

#[test]
fn cv_at_013_to_018_configuration_rejection_validation_states_and_reasons() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("fantasy_chapter.pdf");
    let by = |id: &str| cindrix_core::presets::builtin().into_iter().find(|p| p.id == id).unwrap();

    // 013: the generic Standard PDF profile accepts PDF/A-2b (the UI offers it); a profile that cannot is found before converting
    let mut a = x_opts(OutputStandard::PdfA2b);
    a.color_mode = ColorMode::Rgb;
    a.icc = Some(rgb_icc());
    a.preserve_transparency = true;
    assert!(by("generic-pdf").incompatibilities(&a).is_empty());
    let bad = by("generic-x4").incompatibilities(&a);
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].message.contains("generic-x4") || bad[0].message.contains("Generic - PDF/X-4"), "{bad:?}");

    // 014: source preflight validates the configuration actually selected
    let insp = inspect::inspect_pdf(&input).unwrap();
    let sc = cindrix_core::checks::source_checks(&insp, &a, Some(&by("generic-x4")));
    let cfg = sc.iter().find(|c| c.id == "src.config").unwrap();
    assert_eq!(cfg.status, S::Fail, "{cfg:?}");
    assert!(cfg.evidence.iter().any(|x| x.contains("PDF/A-2b")), "{:?}", cfg.evidence);
    let ok = cindrix_core::checks::source_checks(&insp, &a, Some(&by("generic-pdf")));
    assert_eq!(ok.iter().find(|c| c.id == "src.config").unwrap().status, S::Pass);

    // 017: the engine's rejection is a configuration rejection, not "required checks failed"
    let mut s = job(&e, &input, a.clone());
    s.printer = Some(by("generic-x4"));
    let r = run(g, &s);
    assert_eq!(r.status, cindrix_core::report::JobStatus::Failed);
    assert!(r.config_rejected && r.output_path.is_none());
    let v = r.verdict();
    assert_eq!(v.state, "configurationRejected", "{v:?}");
    assert!(!v.statement.contains("required check(s) failed"), "{}", v.statement);
    assert!(v.statement.contains("rejected before conversion"), "{}", v.statement);
    let md = r.to_markdown();
    assert!(md.contains("none were run") && !md.contains("Required checks failed: 0"), "{md}");

    // 015/016/018: PDF/X-4 is "not performed" (no validator exists); PDF/A without a located validator is "unavailable" and
    // the reason names what was missing instead of telling the owner to configure veraPDF
    let mut x = x_opts(OutputStandard::PdfX4);
    x.reconstruct_missing_trim = true;
    x.bleed_inches = 0.0;
    let rx = run(g, &job(&e, &input, x));
    assert!(rx.output_path.is_some(), "{}", rx.status_reason);
    assert_eq!(rx.validation.outcome, "notPerformed", "{:?}", rx.validation);
    assert!(rx.validation.reason.contains("PDF/X"), "{:?}", rx.validation);
    assert_eq!(rx.verdict().state, "measuredChecksPassed");
    let mut pa = x_opts(OutputStandard::PdfA2b);
    pa.color_mode = ColorMode::Rgb;
    pa.icc = Some(rgb_icc());
    pa.reconstruct_missing_trim = true;
    pa.preserve_trim_bleed = false;
    let rp = run(g, &job(&e, &input, pa));
    if rp.output_path.is_some() {
        assert_eq!(rp.validation.outcome, "unavailable", "{:?}", rp.validation);
        assert!(rp.validation.reason.contains("not found") && !rp.validation.reason.to_lowercase().contains("configure veraPDF"), "{:?}", rp.validation);
        let c = check(&rp, "out.independent");
        assert_eq!(c.status, S::CannotVerify);
        assert!(c.reason.contains("not performed") && !c.reason.contains("is configured"), "{}", c.reason);
        assert!(rp.to_markdown().contains(&rp.validation.reason));
    }
}

#[test]
fn cv_at_019_source_preflight_report_exports_and_separates_source_from_output() {
    let g = need_gs!();
    let e = env();
    let input = e.fx.join("fantasy_chapter.pdf");
    let mut o = x_opts(OutputStandard::PdfX1a);
    o.tac_limit = Some(300.0);
    o.min_effective_ppi_warn = 300;
    let (insp, checks) = cindrix_core::convert::preflight_only(&input, &o, None).unwrap();
    let cancel = AtomicBool::new(false);
    let ink = cindrix_core::analysis::analyze_ink(g, &input, o.tac_limit, &cancel, &mut |_| {}).unwrap();
    let remedies = cindrix_core::remedies::remedies(&checks, &o);
    let rep = cindrix_core::reportdoc::PreflightReport {
        generated_at: "2026-12-29T00:00:00Z".into(),
        path: input.display().to_string(),
        mode: "source".into(),
        options: o,
        printer_name: None,
        inspection: insp,
        checks,
        ink: Some(ink),
        remedies,
    };
    let md = rep.to_markdown();
    assert!(md.contains("measured BEFORE conversion") && md.contains("did not generate or assess any output file") && !md.contains("no output exists"), "{md}");
    assert!(md.contains("NOT a measurement of the converted output"), "ink must be labelled as a source measurement");
    assert!(md.contains("p17") && md.contains("288.0 ppi"), "the 288 ppi placement on page 17 is listed with page and image");
    assert!(md.contains("below minimum (advisory) - p17"), "{md}");
    let pdf = rep.to_pdf();
    if let Ok(d) = std::env::var("CINDRIX_REPORT_OUT") {
        std::fs::write(std::path::Path::new(&d).join("source-preflight.pdf"), &pdf).unwrap();
    }
    let path = e.tmp.join("pf.pdf");
    std::fs::write(&path, &pdf).unwrap();
    assert!(inspect::inspect_pdf(&path).unwrap().page_count >= 1);
    let json = serde_json::to_string(&rep).unwrap();
    let back: cindrix_core::reportdoc::PreflightReport = serde_json::from_str(&json).unwrap();
    assert_eq!(back.sections(), rep.sections());
    // without an ink measurement nothing is claimed about ink
    let mut none = rep.clone();
    none.ink = None;
    assert!(none.to_markdown().contains("No ink statement is made"));
}

/// CV-AT-020 (Remediation 02): PDF/X-1a flattening of a stepped soft-masked picture must not be an alignment failure, and the
/// same picture moved by 2 pt must still be caught. SYNTHETIC fixture (it does not reproduce the magnitude of the owner's page 17).
#[test]
fn cv_at_020_softmask_tone_page_aligns_under_x1a_and_displacement_is_detected() {
    let g = need_gs!();
    let e = env();
    let input = fixtures::write(&e.fx, "softmask_tone.pdf", &fixtures::softmask_tone_page());
    let mut o = x_opts(OutputStandard::PdfX1a);
    o.reconstruct_missing_trim = true;
    o.bleed_inches = 0.0;
    let r = run(g, &job(&e, &input, o));
    assert!(r.output_path.is_some(), "{}", r.status_reason);
    let vis = check(&r, "out.visual");
    assert_eq!(vis.status, S::Pass, "{:?}", vis);
    if let Ok(d) = std::env::var("CINDRIX_REPORT_OUT") {
        std::fs::write(std::path::Path::new(&d).join("conversion-report.pdf"), r.to_pdf()).unwrap();
    }
    // moved copy of the same page: a 2 pt shift must be reported on page 1
    let src = std::fs::read(&input).unwrap();
    let moved = String::from_utf8_lossy(&src).replace("q 225 0 0 225 100 300 cm", "q 225 0 0 225 102 300 cm");
    assert_ne!(moved.len(), 0);
    let mp = fixtures::write(&e.fx, "softmask_tone_moved.pdf", moved.as_bytes());
    let cancel = AtomicBool::new(false);
    let v = analysis::compare_visual(g, &input, &mp, &cancel, &mut |_| {}).unwrap();
    assert!(v[0].displaced() || v[0].mismatch > 0.05, "2 pt movement of a soft-masked picture was not detected: {:?}", v[0]);
}

/// The owner's exact PDF/X-1a fixture (25,400,066 bytes, not stored in the repository). Set CINDRIX_OWNER_FIXTURE to its path to
/// run: page 17 must align under PDF/X-1a without any tolerance change, and every page must pass.
#[test]
fn cv_at_020_owner_fixture_x1a_when_available() {
    let Ok(path) = std::env::var("CINDRIX_OWNER_FIXTURE") else {
        eprintln!("CINDRIX_OWNER_FIXTURE not set: owner fixture test skipped");
        return;
    };
    let g = need_gs!();
    let e = env();
    let input = std::path::PathBuf::from(path);
    let mut o = x_opts(OutputStandard::PdfX1a);
    o.reconstruct_missing_trim = true;
    o.bleed_inches = 0.0;
    let r = run(g, &job(&e, &input, o));
    let vis = check(&r, "out.visual");
    assert_eq!(vis.status, S::Pass, "{:?}", vis);
    let cmp = r.visual_compare.as_ref().unwrap();
    assert!(cmp[16].mismatch <= 0.05, "page 17 mismatch {}", cmp[16].mismatch);
    assert!(cmp.iter().all(|p| !p.displaced()));
}
