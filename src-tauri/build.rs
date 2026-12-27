fn main() {
    // Build provenance shown in Settings and in diagnostics: the commit this binary was built from.
    println!("cargo:rerun-if-env-changed=CINDRIX_BUILD_COMMIT");
    println!("cargo:rerun-if-changed=../.git/HEAD");
    let commit = std::env::var("CINDRIX_BUILD_COMMIT").ok().filter(|s| !s.trim().is_empty()).or_else(|| {
        let o = std::process::Command::new("git").args(["rev-parse", "HEAD"]).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
    });
    println!("cargo:rustc-env=CINDRIX_BUILD_COMMIT={}", commit.unwrap_or_else(|| "unknown".into()));
    tauri_build::build()
}
