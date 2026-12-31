//! Developer/CI command line for the core library (not shipped to end users).
use cindrix_core::*;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match run(&args) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    };
    std::process::exit(code);
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(|s| s.as_str()) {
        Some("fixtures") => {
            let dir = PathBuf::from(args.get(1).ok_or("usage: fixtures <dir> [book-pages]")?);
            for p in fixtures::write_all(&dir) {
                println!("{}", p.display());
            }
            if let Some(n) = args.get(2) {
                let n: usize = n.parse().map_err(|_| "bad page count")?;
                println!("{}", fixtures::write(&dir, &format!("book_{n}.pdf"), &fixtures::book(n)).display());
            }
            println!("{}", fixtures::write(&dir, "softmask_tone.pdf", &fixtures::softmask_tone_page()).display());
            Ok(())
        }
        Some("inspect") => {
            let p = PathBuf::from(args.get(1).ok_or("usage: inspect <pdf>")?);
            let i = inspect::inspect_pdf(&p)?;
            println!("{}", serde_json::to_string_pretty(&i).unwrap());
            Ok(())
        }
        Some("compare") => {
            // alignment check between two PDFs, per page (developer evidence for CV-AT-020)
            let a = PathBuf::from(args.get(1).ok_or("usage: compare <source.pdf> <output.pdf>")?);
            let b = PathBuf::from(args.get(2).ok_or("usage: compare <source.pdf> <output.pdf>")?);
            let app = std::env::current_exe().map_err(|e| e.to_string())?;
            let e = gs::locate(app.parent().unwrap(), None)?;
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let v = analysis::compare_visual(&e, &a, &b, &cancel, &mut |_| {})?;
            for p in &v {
                println!(
                    "p{:<3} mismatch {:6.2}% displaced {} shift {:?}",
                    p.page,
                    p.mismatch * 100.0,
                    p.displaced(),
                    p.shift_estimate.as_ref().map(|s| (s.dx_pt, s.dy_pt))
                );
            }
            Ok(())
        }
        Some("gs") => {
            let app = std::env::current_exe().map_err(|e| e.to_string())?;
            let e = gs::locate(app.parent().unwrap(), None)?;
            println!("{}", serde_json::to_string_pretty(&e).unwrap());
            Ok(())
        }
        Some("icc") => {
            let p = PathBuf::from(args.get(1).ok_or("usage: icc <file>")?);
            println!("{}", serde_json::to_string_pretty(&icc::parse_file(&p)?).unwrap());
            Ok(())
        }
        Some("convert") => convert_cmd(&args[1..]),
        _ => Err("usage: cindrix-cli fixtures|inspect|gs|icc|convert ...".into()),
    }
}

fn convert_cmd(args: &[String]) -> Result<(), String> {
    use options::*;
    let input = PathBuf::from(args.first().ok_or("usage: convert <in.pdf> <outdir> [--standard pdf|x1a|x3|x4|a1b|a2b|a3b] [--color cmyk|rgb|gray|preserve] [--icc file] [--tac N] [--nonstrict] [--keep-transparency|--flatten] [--preset id] [--report file.json]")?);
    let outdir = PathBuf::from(args.get(1).ok_or("missing outdir")?);
    let mut o = ConversionOptions::default();
    let mut report_path: Option<PathBuf> = None;
    let mut preset: Option<String> = None;
    let mut i = 2;
    let mut icc_path: Option<PathBuf> = None;
    while i < args.len() {
        let a = args[i].as_str();
        let mut val = || -> Result<String, String> {
            i += 1;
            args.get(i).cloned().ok_or_else(|| format!("{a} needs a value"))
        };
        match a {
            "--standard" => {
                o.standard = match val()?.as_str() {
                    "pdf" => OutputStandard::Pdf,
                    "x1a" => OutputStandard::PdfX1a,
                    "x3" => OutputStandard::PdfX3,
                    "x4" => OutputStandard::PdfX4,
                    "a1b" => OutputStandard::PdfA1b,
                    "a2b" => OutputStandard::PdfA2b,
                    "a3b" => OutputStandard::PdfA3b,
                    x => return Err(format!("unknown standard {x}")),
                }
            }
            "--color" => {
                o.color_mode = match val()?.as_str() {
                    "cmyk" => ColorMode::Cmyk,
                    "rgb" => ColorMode::Rgb,
                    "gray" => ColorMode::Gray,
                    "preserve" => ColorMode::Preserve,
                    x => return Err(format!("unknown colour mode {x}")),
                }
            }
            "--icc" => icc_path = Some(PathBuf::from(val()?)),
            "--tac" => o.tac_limit = Some(val()?.parse().map_err(|_| "bad --tac")?),
            "--nonstrict" => o.strict = false,
            "--allow-unverified" => o.allow_unverified_output = true,
            "--flatten" => o.preserve_transparency = false,
            "--keep-transparency" => o.preserve_transparency = true,
            "--reconstruct-trim" => o.reconstruct_missing_trim = true,
            "--preset" => preset = Some(val()?),
            "--report" => report_path = Some(PathBuf::from(val()?)),
            x => return Err(format!("unknown option {x}")),
        }
        i += 1;
    }
    let printer = match preset {
        Some(id) => {
            let p = presets::builtin().into_iter().find(|p| p.id == id).ok_or("unknown preset")?;
            let (std, color, tp) = (o.standard, o.color_mode, o.preserve_transparency);
            let _ = (std, color, tp);
            p.apply_to(&mut o);
            Some(p)
        }
        None => None,
    };
    if let Some(p) = icc_path {
        let info = icc::parse_file(&p)?;
        o.icc = Some(IccRef::from_info(p, &info));
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let engine = gs::locate(exe.parent().unwrap(), None)?;
    let spec = convert::JobSpec {
        id: convert::new_job_id(),
        input,
        output_dir: outdir,
        naming: convert::Naming::Suffix("_converted".into()),
        collision: convert::Collision::Number,
        overwrite_approved: false,
        options: o,
        printer,
        verapdf: None,
        temp_root: std::env::temp_dir(),
    };
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let r = convert::run_job(&engine, &spec, &cancel, &mut |p| eprintln!("[{}] {} {}/{}", p.phase, p.message, p.page, p.total));
    if let Some(rp) = report_path {
        std::fs::write(&rp, serde_json::to_vec_pretty(&r).unwrap()).map_err(|e| e.to_string())?;
    }
    println!("{:?} / readiness {:?}: {}", r.status, r.readiness, r.status_reason);
    for c in r.source_checks.iter().chain(r.output_checks.iter()) {
        println!("  {:?}\t{}\t{}", c.status, c.title, c.measured.clone().unwrap_or_default());
    }
    if let Some(p) = &r.output_path {
        println!("output: {p}");
    }
    match r.status {
        report::JobStatus::Failed | report::JobStatus::Canceled => Err("job failed".into()),
        _ => Ok(()),
    }
}
