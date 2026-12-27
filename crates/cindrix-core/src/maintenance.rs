//! Data-folder maintenance (Package M): backup, restore, reset and a portable-folder check.
//!
//! Everything is plain files in the data folder. A backup is a folder with a manifest of SHA-256 hashes; a restore
//! verifies it first, shows what it would overwrite, refuses to overwrite anything without explicit authorisation and
//! keeps a copy of the replaced data. Nothing leaves the machine.

use crate::icc::sha256_file;
use crate::types::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const BACKUP_FORMAT: &str = "cindrix-backup";
pub const BACKUP_VERSION: u32 = 1;
const FILES: &[&str] = &["settings.json", "presets.json", "recipes.json", "icc.json", "history.json"];
const DIRS: &[&str] = &["icc", "reports"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub format: String,
    pub version: u32,
    pub created: String,
    pub app_version: String,
    pub files: Vec<BackupEntry>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RestorePlan {
    pub created: String,
    pub app_version: String,
    pub files: usize,
    /// Files that already exist and would be replaced.
    pub will_overwrite: Vec<String>,
    pub new_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreReport {
    pub restored: usize,
    /// Where the replaced data was kept.
    pub previous_data_copy: Option<String>,
}

fn collect(data: &Path) -> Vec<String> {
    let mut v: Vec<String> = FILES.iter().filter(|f| data.join(f).is_file()).map(|f| f.to_string()).collect();
    for d in DIRS {
        if let Ok(rd) = std::fs::read_dir(data.join(d)) {
            for e in rd.flatten() {
                if e.path().is_file() {
                    v.push(format!("{d}/{}", e.file_name().to_string_lossy()));
                }
            }
        }
    }
    v.sort();
    v
}

/// A relative path from a manifest is accepted only if it names a known file or a file directly inside a known folder.
fn safe_rel(p: &str) -> bool {
    if p.contains("..") || p.contains('\\') || p.starts_with('/') || p.contains(':') {
        return false;
    }
    match p.split_once('/') {
        None => FILES.contains(&p),
        Some((d, f)) => DIRS.contains(&d) && !f.is_empty() && !f.contains('/'),
    }
}

fn copy_file(from: &Path, to: &Path) -> Result<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("cannot create {}: {e}", d.display()))?;
    }
    let tmp = to.with_extension("cindrix-tmp");
    std::fs::copy(from, &tmp).map_err(|e| format!("cannot copy {}: {e}", from.display()))?;
    std::fs::rename(&tmp, to).map_err(|e| format!("cannot place {}: {e}", to.display()))
}

/// Copy the data folder's settings, recipes, profiles, ICC library, history and reports into a new folder
/// `<dest_parent>/CindrixBackup-<stamp>` (never into an existing one).
pub fn backup(data: &Path, dest_parent: &Path, stamp: &str, app_version: &str) -> Result<PathBuf> {
    let dest = dest_parent.join(format!("CindrixBackup-{stamp}"));
    if dest.exists() {
        return Err(format!("{} already exists: a backup never overwrites an earlier one.", dest.display()));
    }
    std::fs::create_dir_all(&dest).map_err(|e| format!("cannot create {}: {e}", dest.display()))?;
    let mut entries = vec![];
    for rel in collect(data) {
        let from = data.join(&rel);
        let to = dest.join(&rel);
        copy_file(&from, &to)?;
        entries.push(BackupEntry { size: std::fs::metadata(&to).map(|m| m.len()).unwrap_or(0), sha256: sha256_file(&to)?, path: rel });
    }
    let m = BackupManifest { format: BACKUP_FORMAT.into(), version: BACKUP_VERSION, created: stamp.into(), app_version: app_version.into(), files: entries };
    std::fs::write(dest.join("manifest.json"), serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Read and verify a backup folder: format, version, safe paths and every file's SHA-256.
pub fn inspect_backup(dir: &Path) -> Result<BackupManifest> {
    let text = std::fs::read(dir.join("manifest.json")).map_err(|_| "This folder is not a Cindrix backup (no manifest.json).".to_string())?;
    let m: BackupManifest = serde_json::from_slice(&text).map_err(|e| format!("The backup manifest is damaged: {e}"))?;
    if m.format != BACKUP_FORMAT {
        return Err("This folder is not a Cindrix backup.".into());
    }
    if m.version > BACKUP_VERSION {
        return Err(format!("This backup was written by a newer version of the application (format {}).", m.version));
    }
    for f in &m.files {
        if !safe_rel(&f.path) {
            return Err(format!("The backup lists a path that is not allowed: {}", f.path));
        }
        let p = dir.join(&f.path);
        if !p.is_file() {
            return Err(format!("The backup is incomplete: {} is missing.", f.path));
        }
        if sha256_file(&p)? != f.sha256 {
            return Err(format!("The backup is damaged: {} does not match its recorded SHA-256.", f.path));
        }
    }
    Ok(m)
}

pub fn restore_plan(backup_dir: &Path, data: &Path) -> Result<RestorePlan> {
    let m = inspect_backup(backup_dir)?;
    let mut plan = RestorePlan { created: m.created.clone(), app_version: m.app_version.clone(), files: m.files.len(), ..Default::default() };
    for f in &m.files {
        if data.join(&f.path).exists() {
            plan.will_overwrite.push(f.path.clone());
        } else {
            plan.new_files.push(f.path.clone());
        }
    }
    Ok(plan)
}

/// Restore a verified backup. Existing files are replaced only when `authorized`; the replaced data is first copied
/// to `<data>/backups/before-restore-<stamp>`.
pub fn restore(backup_dir: &Path, data: &Path, authorized: bool, stamp: &str) -> Result<RestoreReport> {
    let plan = restore_plan(backup_dir, data)?;
    if !plan.will_overwrite.is_empty() && !authorized {
        return Err(format!("Restoring would replace {} existing file(s) ({}). Nothing was changed: confirm the replacement to continue.", plan.will_overwrite.len(), plan.will_overwrite.iter().take(6).cloned().collect::<Vec<_>>().join(", ")));
    }
    let m = inspect_backup(backup_dir)?;
    let mut prev = None;
    if !plan.will_overwrite.is_empty() {
        let keep = data.join("backups").join(format!("before-restore-{stamp}"));
        for rel in &plan.will_overwrite {
            copy_file(&data.join(rel), &keep.join(rel))?;
        }
        prev = Some(keep.display().to_string());
    }
    for f in &m.files {
        copy_file(&backup_dir.join(&f.path), &data.join(&f.path))?;
    }
    Ok(RestoreReport { restored: m.files.len(), previous_data_copy: prev })
}

/// Reset the given settings files to defaults by moving them to `<data>/backups/before-reset-<stamp>`; the application
/// recreates defaults on next load. Only whole known files can be named.
pub fn reset(data: &Path, files: &[&str], stamp: &str) -> Result<Vec<String>> {
    let keep = data.join("backups").join(format!("before-reset-{stamp}"));
    let mut moved = vec![];
    for f in files {
        if !FILES.contains(f) {
            return Err(format!("'{f}' is not a resettable file."));
        }
        let p = data.join(f);
        if p.is_file() {
            copy_file(&p, &keep.join(f))?;
            std::fs::remove_file(&p).map_err(|e| format!("cannot remove {}: {e}", p.display()))?;
            moved.push(f.to_string());
        }
    }
    Ok(moved)
}

/// Replace the user's name in paths so a diagnostic report can be shared without it.
pub fn redact(text: &str, user_markers: &[String]) -> String {
    let mut t = text.to_string();
    for m in user_markers {
        if m.len() >= 3 {
            t = t.replace(m.as_str(), "<user>");
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(dir: &Path) {
        std::fs::create_dir_all(dir.join("icc")).unwrap();
        std::fs::create_dir_all(dir.join("reports")).unwrap();
        std::fs::write(dir.join("settings.json"), "{\"a\":1}").unwrap();
        std::fs::write(dir.join("recipes.json"), "{\"r\":1}").unwrap();
        std::fs::write(dir.join("icc/x.icc"), b"profile-bytes").unwrap();
        std::fs::write(dir.join("reports/j1.json"), "{}").unwrap();
        std::fs::write(dir.join("settings.json.bak"), "old").unwrap();
    }

    #[test]
    fn backup_restore_round_trip_never_overwrites_without_authorisation() {
        let t = tempfile::tempdir().unwrap();
        let (d, out) = (t.path().join("data"), t.path().join("out"));
        data(&d);
        std::fs::create_dir_all(&out).unwrap();
        let b = backup(&d, &out, "20261227-101500", "0.1.0").unwrap();
        let m = inspect_backup(&b).unwrap();
        assert_eq!(m.files.len(), 4, "{:?}", m.files.iter().map(|f| &f.path).collect::<Vec<_>>());
        assert!(!m.files.iter().any(|f| f.path.ends_with(".bak")), ".bak files are not part of a backup");
        assert!(backup(&d, &out, "20261227-101500", "0.1.0").is_err(), "an earlier backup is never overwritten");

        // restoring into an empty folder needs no authorisation
        let fresh = t.path().join("fresh");
        let r = restore(&b, &fresh, false, "s1").unwrap();
        assert_eq!(r.restored, 4);
        assert!(r.previous_data_copy.is_none());
        assert_eq!(std::fs::read_to_string(fresh.join("settings.json")).unwrap(), "{\"a\":1}");

        // restoring over existing data is refused until authorised, and nothing changes meanwhile
        std::fs::write(d.join("settings.json"), "{\"a\":2}").unwrap();
        let before = sha256_file(&d.join("settings.json")).unwrap();
        let plan = restore_plan(&b, &d).unwrap();
        assert!(plan.will_overwrite.contains(&"settings.json".to_string()));
        let e = restore(&b, &d, false, "s2").unwrap_err();
        assert!(e.contains("Nothing was changed"), "{e}");
        assert_eq!(sha256_file(&d.join("settings.json")).unwrap(), before);
        // authorised: replaced data is kept first
        let r = restore(&b, &d, true, "s3").unwrap();
        let keep = PathBuf::from(r.previous_data_copy.unwrap());
        assert_eq!(std::fs::read_to_string(keep.join("settings.json")).unwrap(), "{\"a\":2}");
        assert_eq!(std::fs::read_to_string(d.join("settings.json")).unwrap(), "{\"a\":1}");
    }

    #[test]
    fn damaged_or_hostile_backups_are_rejected_before_anything_is_written() {
        let t = tempfile::tempdir().unwrap();
        let (d, out) = (t.path().join("data"), t.path().join("out"));
        data(&d);
        std::fs::create_dir_all(&out).unwrap();
        let b = backup(&d, &out, "x", "0.1.0").unwrap();
        // flipped byte
        std::fs::write(b.join("icc/x.icc"), b"tampered").unwrap();
        assert!(inspect_backup(&b).unwrap_err().contains("damaged"));
        // missing file
        std::fs::remove_file(b.join("recipes.json")).unwrap();
        assert!(inspect_backup(&b).is_err());
        // path escape in the manifest
        let b2 = backup(&d, &out, "y", "0.1.0").unwrap();
        let mut m: BackupManifest = serde_json::from_slice(&std::fs::read(b2.join("manifest.json")).unwrap()).unwrap();
        m.files[0].path = "../../evil.json".into();
        std::fs::write(b2.join("manifest.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        assert!(inspect_backup(&b2).unwrap_err().contains("not allowed"));
        let target = t.path().join("target");
        assert!(restore(&b2, &target, true, "z").is_err());
        assert!(!target.exists() || std::fs::read_dir(&target).unwrap().next().is_none(), "nothing may be written");
        // not a backup
        assert!(inspect_backup(t.path()).unwrap_err().contains("not a Cindrix backup"));
    }

    #[test]
    fn reset_keeps_a_copy_and_only_touches_named_known_files() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("data");
        data(&d);
        assert!(reset(&d, &["icc/x.icc"], "s").is_err());
        assert!(reset(&d, &["../x"], "s").is_err());
        let moved = reset(&d, &["settings.json", "history.json"], "s9").unwrap();
        assert_eq!(moved, vec!["settings.json".to_string()]);
        assert!(!d.join("settings.json").exists());
        assert_eq!(std::fs::read_to_string(d.join("backups/before-reset-s9/settings.json")).unwrap(), "{\"a\":1}");
        assert!(d.join("recipes.json").exists(), "other files are untouched");
    }

    #[test]
    fn redaction_removes_user_names_from_paths() {
        assert_eq!(redact("C:\\Users\\jason\\Docs and /home/jason/x", &["jason".into()]), "C:\\Users\\<user>\\Docs and /home/<user>/x");
        assert_eq!(redact("ab", &["ab".into()]), "ab", "too short to be a safe marker");
    }
}
