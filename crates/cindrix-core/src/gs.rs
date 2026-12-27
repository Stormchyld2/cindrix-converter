//! Locating, probing and safely running the bundled Ghostscript CLI.
//!
//! Ghostscript ships inside the portable application directory
//! (`<app>/ghostscript/{bin,lib,Resource,iccprofiles,doc}`) and is found by
//! application-relative path. No registry lookup, PATH search or separate
//! installation is used. A user may still point Settings at another
//! executable (diagnostics, newer patch release).

use crate::types::Result;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Release the converter was developed and verified against.
pub const TESTED_VERSION: &str = "10.08.1";
/// Oldest release that exposes the PDF/X-1a/X-3/X-4 behaviour documented in
/// docs/GHOSTSCRIPT-RESEARCH.md. Older engines are rejected (fail closed).
pub const MIN_VERSION: (u32, u32, u32) = (10, 6, 0);

#[cfg(windows)]
pub const EXE_REL: &str = "bin/gswin64c.exe";
#[cfg(not(windows))]
pub const EXE_REL: &str = "bin/gs";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GsEngine {
    pub exe: PathBuf,
    pub root: PathBuf,
    pub version: String,
    /// "bundled", "environment" or "custom".
    pub origin: String,
    pub tested: bool,
    pub devices: Vec<String>,
    pub missing_devices: Vec<String>,
    pub license_file: Option<PathBuf>,
}

pub const REQUIRED_DEVICES: &[&str] = &["pdfwrite", "png16m", "pamcmyk32", "pgmraw", "ink_cov"];

pub fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let mut it = s.trim().split('.');
    let a = it.next()?.parse().ok()?;
    let b = it.next()?.parse().ok()?;
    let c = it.next().unwrap_or("0").parse().ok()?;
    Some((a, b, c))
}

/// Application-relative Ghostscript root for a given application directory.
pub fn bundled_root(app_dir: &Path) -> PathBuf {
    app_dir.join("ghostscript")
}

pub fn exe_in_root(root: &Path) -> PathBuf {
    root.join(EXE_REL)
}

/// Locate and probe the engine. Order: explicit custom executable (Settings),
/// `CINDRIX_GS_ROOT` (development/CI only), the bundled directory next to the app.
pub fn locate(app_dir: &Path, custom: Option<&Path>) -> Result<GsEngine> {
    if let Some(c) = custom.filter(|p| !p.as_os_str().is_empty()) {
        // Either an engine folder (containing bin/<exe>, lib, Resource) or the executable itself.
        if c.is_dir() {
            let exe = exe_in_root(c);
            if !exe.is_file() {
                return Err(format!("The chosen Ghostscript folder {} does not contain {}.", c.display(), EXE_REL));
            }
            return probe(exe, c.to_path_buf(), "custom");
        }
        if !c.is_file() {
            return Err(format!("Configured Ghostscript folder or executable not found: {}", c.display()));
        }
        let root = c.parent().and_then(|p| p.parent()).unwrap_or(Path::new(".")).to_path_buf();
        return probe(c.to_path_buf(), root, "custom");
    }
    if let Some(env_root) = std::env::var_os("CINDRIX_GS_ROOT") {
        let root = PathBuf::from(env_root);
        let exe = exe_in_root(&root);
        if exe.is_file() {
            return probe(exe, root, "environment");
        }
    }
    let root = bundled_root(app_dir);
    let exe = exe_in_root(&root);
    if !exe.is_file() {
        return Err(format!(
            "Bundled Ghostscript not found at {}. The portable build must keep the 'ghostscript' folder next to the application. Rebuild with scripts/fetch-ghostscript.ps1, or choose an executable in Settings.",
            exe.display()
        ));
    }
    probe(exe, root, "bundled")
}

pub fn library_path(root: &Path) -> OsString {
    let sep = if cfg!(windows) { ";" } else { ":" };
    let mut s = OsString::new();
    for (i, d) in [root.join("lib"), root.join("Resource").join("Init"), root.join("Resource"), root.join("iccprofiles")]
        .iter()
        .enumerate()
    {
        if i > 0 {
            s.push(sep);
        }
        s.push(d);
    }
    s
}

fn base_command(exe: &Path, root: &Path) -> Command {
    let mut c = Command::new(exe);
    c.env("GS_LIB", library_path(root));
    for v in ["GS_OPTIONS", "GS_DEVICE", "GS_FONTPATH", "GS_DLL"] {
        c.env_remove(v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c.stdin(Stdio::null());
    c
}

fn probe(exe: PathBuf, root: PathBuf, origin: &str) -> Result<GsEngine> {
    let out = base_command(&exe, &root)
        .arg("--version")
        .output()
        .map_err(|e| format!("Cannot start Ghostscript ({}): {}. On a clean Windows system the Microsoft Visual C++ x64 runtime must be present (see docs/ARCHITECTURE.md).", exe.display(), e))?;
    let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let parsed = parse_version(&version).ok_or_else(|| format!("Unrecognised Ghostscript version output: {:?}", version))?;
    if parsed < MIN_VERSION {
        return Err(format!(
            "Ghostscript {} is older than the supported minimum {}.{:02}.{}. Refusing to convert.",
            version, MIN_VERSION.0, MIN_VERSION.1, MIN_VERSION.2
        ));
    }
    let help = base_command(&exe, &root).arg("-h").output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&help.stdout).to_string();
    let devices = parse_devices(&text);
    let missing_devices = REQUIRED_DEVICES.iter().filter(|d| !devices.iter().any(|x| x == *d)).map(|s| s.to_string()).collect();
    let license = root.join("doc").join("COPYING");
    Ok(GsEngine {
        exe,
        root,
        tested: version == TESTED_VERSION,
        version,
        origin: origin.into(),
        devices,
        missing_devices,
        license_file: license.is_file().then_some(license),
    })
}

pub fn parse_devices(help: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_block = false;
    for line in help.lines() {
        if line.starts_with("Available devices:") {
            in_block = true;
            continue;
        }
        if in_block {
            if line.starts_with("   ") {
                out.extend(line.split_whitespace().map(|s| s.to_string()));
            } else {
                break;
            }
        }
    }
    out
}

impl GsEngine {
    pub fn command(&self) -> Command {
        base_command(&self.exe, &self.root)
    }
    pub fn require_ready(&self) -> Result<()> {
        if !self.missing_devices.is_empty() {
            return Err(format!("Ghostscript is missing required devices: {}", self.missing_devices.join(", ")));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunOutcome {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub canceled: bool,
    pub timed_out: bool,
    pub millis: u64,
    pub pages_seen: u32,
}

const LOG_CAP: usize = 256 * 1024;

fn push_capped(buf: &mut String, line: &str) {
    if buf.len() < LOG_CAP {
        buf.push_str(line);
        buf.push('\n');
    } else if !buf.ends_with("[log truncated]\n") {
        buf.push_str("[log truncated]\n");
    }
}

enum Line {
    Out(String),
    Err(String),
}

/// Run Ghostscript with an explicit argument vector (never through a shell).
/// `on_page` is called with the page number parsed from "Page N" progress lines.
pub fn run(
    engine: &GsEngine,
    args: &[OsString],
    cancel: &AtomicBool,
    timeout: Option<Duration>,
    on_page: &mut dyn FnMut(u32),
) -> Result<RunOutcome> {
    let start = Instant::now();
    let mut child = engine
        .command()
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start Ghostscript: {e}"))?;
    let (tx, rx) = mpsc::channel::<Line>();
    let so = child.stdout.take().unwrap();
    let se = child.stderr.take().unwrap();
    let tx2 = tx.clone();
    let t1 = std::thread::spawn(move || {
        for l in BufReader::new(so).split(b'\n').map_while(|l| l.ok()) {
            let _ = tx.send(Line::Out(String::from_utf8_lossy(&l).trim_end_matches('\r').to_string()));
        }
    });
    let t2 = std::thread::spawn(move || {
        for l in BufReader::new(se).split(b'\n').map_while(|l| l.ok()) {
            let _ = tx2.send(Line::Err(String::from_utf8_lossy(&l).trim_end_matches('\r').to_string()));
        }
    });
    let mut out = RunOutcome::default();
    let mut status = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(Line::Out(l)) => {
                if let Some(rest) = l.strip_prefix("Page ") {
                    if let Ok(n) = rest.trim().parse::<u32>() {
                        out.pages_seen = out.pages_seen.max(n);
                        on_page(n);
                    }
                }
                push_capped(&mut out.stdout, &l);
            }
            Ok(Line::Err(l)) => push_capped(&mut out.stderr, &l),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {}
        }
        if status.is_none() {
            if cancel.load(Ordering::SeqCst) {
                let _ = child.kill();
                out.canceled = true;
            } else if timeout.is_some_and(|t| start.elapsed() > t) {
                let _ = child.kill();
                out.timed_out = true;
            }
            if let Ok(Some(s)) = child.try_wait() {
                status = Some(s);
            } else if out.canceled || out.timed_out {
                status = child.wait().ok();
            }
        }
        if status.is_some() {
            // drain remaining lines
            let _ = t1.is_finished();
            if t1.is_finished() && t2.is_finished() {
                while let Ok(l) = rx.try_recv() {
                    match l {
                        Line::Out(l) => push_capped(&mut out.stdout, &l),
                        Line::Err(l) => push_capped(&mut out.stderr, &l),
                    }
                }
                break;
            }
        }
    }
    let _ = t1.join();
    let _ = t2.join();
    out.exit_code = status.and_then(|s| s.code());
    out.millis = start.elapsed().as_millis() as u64;
    Ok(out)
}

/// Run Ghostscript and stream stdout bytes to `on_chunk` (used for raster PAM
/// streams). Returns outcome with `stderr` captured.
pub fn run_binary_stream(
    engine: &GsEngine,
    args: &[OsString],
    cancel: &AtomicBool,
    consume: &mut dyn FnMut(&mut dyn Read) -> Result<()>,
) -> Result<RunOutcome> {
    let start = Instant::now();
    let mut child = engine
        .command()
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start Ghostscript: {e}"))?;
    let mut so = child.stdout.take().unwrap();
    let se = child.stderr.take().unwrap();
    let t2 = std::thread::spawn(move || {
        let mut s = String::new();
        for l in BufReader::new(se).lines().map_while(|l| l.ok()) {
            push_capped(&mut s, &l);
        }
        s
    });
    // watchdog for cancellation
    let done = std::sync::Arc::new(AtomicBool::new(false));
    let pid_child = std::sync::Arc::new(std::sync::Mutex::new(child));
    let wc = pid_child.clone();
    let wd_done = done.clone();
    let cancel_flag: &AtomicBool = cancel;
    let canceled = std::thread::scope(|scope| {
        let w = scope.spawn(|| {
            let mut was_canceled = false;
            while !wd_done.load(Ordering::SeqCst) {
                if cancel_flag.load(Ordering::SeqCst) {
                    if let Ok(mut c) = wc.lock() {
                        let _ = c.kill();
                    }
                    was_canceled = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            was_canceled
        });
        let r = consume(&mut so);
        done.store(true, Ordering::SeqCst);
        let was = w.join().unwrap_or(false);
        (r, was)
    });
    let (consume_result, was_canceled) = canceled;
    // closing stdout lets Ghostscript finish if the consumer stopped early
    drop(so);
    let status = {
        let mut c = pid_child.lock().unwrap();
        let _ = c.kill();
        c.wait().ok()
    };
    let stderr = t2.join().unwrap_or_default();
    consume_result?;
    Ok(RunOutcome {
        exit_code: status.and_then(|s| s.code()),
        stderr,
        canceled: was_canceled,
        millis: start.elapsed().as_millis() as u64,
        ..Default::default()
    })
}

/// Escape nothing: arguments are passed as an argv vector. This helper only
/// builds an `-sName=value` argument from an OS path.
pub fn s_arg(name: &str, value: &Path) -> OsString {
    let mut s = OsString::from(format!("-s{}=", name));
    s.push(value);
    s
}

/// PostScript string literal for a path/value written into generated .ps files.
/// Backslashes and parentheses are escaped; non-ASCII is written as octal UTF-8 bytes.
pub fn ps_string(s: &str) -> String {
    let mut out = String::from("(");
    for b in s.bytes() {
        match b {
            b'(' => out.push_str("\\("),
            b')' => out.push_str("\\)"),
            b'\\' => out.push_str("\\\\"),
            b'\r' => out.push_str("\\r"),
            b'\n' => out.push_str("\\n"),
            0x20..=0x7e => out.push(b as char),
            _ => out.push_str(&format!("\\{:03o}", b)),
        }
    }
    out.push(')');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_parse() {
        assert_eq!(parse_version("10.08.1\n"), Some((10, 8, 1)));
        assert!(parse_version("10.08.1").unwrap() > (10, 6, 0));
        assert_eq!(parse_version("x"), None);
    }
    #[test]
    fn ps_string_escapes() {
        assert_eq!(ps_string("a(b)\\c"), "(a\\(b\\)\\\\c)");
        assert_eq!(ps_string("é"), "(\\303\\251)");
    }
    #[test]
    fn device_parse() {
        let h = "Foo\nAvailable devices:\n   a b c\n   d\nSearch path:\n";
        assert_eq!(parse_devices(h), vec!["a", "b", "c", "d"]);
    }
}
