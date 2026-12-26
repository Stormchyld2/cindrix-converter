//! Optional independent validators. Only veraPDF (PDF/A) is wired up: veraPDF
//! does not validate PDF/X, so no PDF/X validator exists in this application and
//! PDF/X output always stays "unverified" (see docs/ACCEPTANCE.md A04).

use crate::options::OutputStandard;
use crate::report::ValidatorResult;
use crate::types::Result;
use std::path::Path;
use std::process::{Command, Stdio};

pub fn flavour(std: OutputStandard) -> Option<&'static str> {
    match std {
        OutputStandard::PdfA1b => Some("1b"),
        OutputStandard::PdfA2b => Some("2b"),
        OutputStandard::PdfA3b => Some("3b"),
        _ => None,
    }
}

pub fn version(cli: &Path) -> Result<String> {
    let o = Command::new(cli).arg("--version").stdin(Stdio::null()).output().map_err(|e| format!("cannot start veraPDF: {e}"))?;
    let t = String::from_utf8_lossy(&o.stdout);
    Ok(t.lines().find(|l| l.to_lowercase().contains("verapdf")).unwrap_or("veraPDF").trim().to_string())
}

pub fn run_verapdf(cli: &Path, pdf: &Path, std: OutputStandard) -> Result<ValidatorResult> {
    let fl = flavour(std).ok_or("veraPDF validates PDF/A only")?;
    let ver = version(cli)?;
    let o = Command::new(cli)
        .arg("--flavour")
        .arg(fl)
        .arg("--format")
        .arg("text")
        .arg(pdf)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run veraPDF: {e}"))?;
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    let first = out.lines().next().unwrap_or("").trim().to_string();
    let compliant = first.starts_with("PASS");
    if !compliant && !first.starts_with("FAIL") {
        return Err(format!("unexpected veraPDF output: {}", first));
    }
    Ok(ValidatorResult { tool: "veraPDF".into(), version: ver, flavour: format!("PDF/A-{}", fl), compliant, summary: first })
}
