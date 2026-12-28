//! Optional independent validators. Only veraPDF (PDF/A) is wired up: veraPDF
//! does not validate PDF/X, so no PDF/X validator exists in this application and
//! PDF/X output always stays "unverified" (see docs/ACCEPTANCE.md A04).

use crate::options::OutputStandard;
use crate::report::ValidatorResult;
use crate::types::Result;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn flavour(std: OutputStandard) -> Option<&'static str> {
    match std {
        OutputStandard::PdfA1b => Some("1b"),
        OutputStandard::PdfA2b => Some("2b"),
        OutputStandard::PdfA3b => Some("3b"),
        _ => None,
    }
}

/// Where the validator was found.
#[derive(Debug, Clone, serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ValidatorStatus {
    pub available: bool,
    /// `settings` (owner-configured path), `bundled` (validators/verapdf next to the application) or `none`.
    pub origin: String,
    pub path: Option<String>,
    pub version: Option<String>,
    pub error: Option<String>,
    /// Java runtime used: bundled (validators/jre) or the system one.
    pub java: String,
}

fn script_name() -> &'static str {
    if cfg!(windows) { "verapdf.bat" } else { "verapdf" }
}

/// A runtime shipped beside the validator (`validators/jre`), used instead of any system Java when present.
pub fn bundled_jre(cli: &Path) -> Option<PathBuf> {
    let dir = cli.parent()?;
    for c in [dir.join("jre"), dir.parent()?.join("jre")] {
        if c.join("bin").join(if cfg!(windows) { "java.exe" } else { "java" }).is_file() {
            return Some(c);
        }
    }
    None
}

fn command(cli: &Path) -> Command {
    let mut c = Command::new(cli);
    if let Some(j) = bundled_jre(cli) {
        // verapdf.bat starts plain `java` (it ignores JAVA_HOME), so the bundled runtime must come first on PATH
        let mut paths = vec![j.join("bin")];
        if let Some(p) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&p));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            c.env("PATH", joined);
        }
        c.env("JAVA_HOME", j);
    }
    c
}

/// Find veraPDF: the owner's configured path first, then `validators/verapdf/` beside the application. Nothing is
/// downloaded or installed by the application.
pub fn locate(app_dir: &Path, custom: Option<&Path>) -> (Option<PathBuf>, &'static str) {
    if let Some(c) = custom {
        return (Some(c.to_path_buf()), "settings");
    }
    let b = app_dir.join("validators").join("verapdf").join(script_name());
    if b.is_file() {
        return (Some(b), "bundled");
    }
    (None, "none")
}

pub fn status(app_dir: &Path, custom: Option<&Path>) -> ValidatorStatus {
    let (cli, origin) = locate(app_dir, custom);
    let Some(cli) = cli else {
        return ValidatorStatus { origin: "none".into(), java: "n/a".into(), ..Default::default() };
    };
    let java = match bundled_jre(&cli) {
        Some(j) => format!("bundled ({})", j.display()),
        None => "system Java (JAVA_HOME or PATH)".into(),
    };
    match version(&cli) {
        Ok(v) => ValidatorStatus { available: true, origin: origin.into(), path: Some(cli.display().to_string()), version: Some(v), error: None, java },
        Err(e) => ValidatorStatus { available: false, origin: origin.into(), path: Some(cli.display().to_string()), version: None, error: Some(e), java },
    }
}

pub fn version(cli: &Path) -> Result<String> {
    let o = command(cli).arg("--version").stdin(Stdio::null()).output().map_err(|e| format!("cannot start veraPDF: {e}"))?;
    let t = String::from_utf8_lossy(&o.stdout);
    match t.lines().find(|l| l.to_lowercase().contains("verapdf")) {
        Some(l) if o.status.success() => Ok(l.trim().to_string()),
        _ => Err(format!(
            "veraPDF did not report a version (exit {:?}): {}",
            o.status.code(),
            String::from_utf8_lossy(&o.stderr).lines().take(2).collect::<Vec<_>>().join(" | ")
        )),
    }
}

pub fn run_verapdf(cli: &Path, pdf: &Path, std: OutputStandard) -> Result<ValidatorResult> {
    let fl = flavour(std).ok_or("veraPDF validates PDF/A only")?;
    let ver = version(cli)?;
    let o = command(cli)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locate_prefers_the_owner_setting_then_the_bundled_folder_and_never_invents_one() {
        let d = std::env::temp_dir().join(format!("cx-val-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("validators/verapdf")).unwrap();
        assert_eq!(locate(&d, None).1, "none");
        assert!(!status(&d, None).available);
        std::fs::write(d.join("validators/verapdf").join(script_name()), "#!/bin/sh\necho veraPDF 0.0-test\n").unwrap();
        assert_eq!(locate(&d, None).1, "bundled");
        let custom = d.join("mine");
        assert_eq!(locate(&d, Some(&custom)).1, "settings");
        // a configured path that does not run is reported as unavailable with the reason, not silently ignored
        let st = status(&d, Some(&custom));
        assert!(!st.available && st.error.is_some() && st.origin == "settings");
        // the runtime next to the validator is preferred over system Java
        assert!(bundled_jre(&d.join("validators/verapdf").join(script_name())).is_none());
        std::fs::create_dir_all(d.join("validators/jre/bin")).unwrap();
        std::fs::write(d.join("validators/jre/bin").join(if cfg!(windows) { "java.exe" } else { "java" }), "x").unwrap();
        assert!(bundled_jre(&d.join("validators/verapdf").join(script_name())).is_some());
        let _ = std::fs::remove_dir_all(&d);
    }
}
