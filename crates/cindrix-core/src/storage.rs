//! Local JSON storage: versioned envelopes, atomic writes, backup and
//! corruption recovery. No SQL, no network, no accounts.

use crate::types::Result;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
struct Envelope<T> {
    schema: u32,
    data: T,
}

#[derive(Debug, Clone)]
pub struct Store {
    pub dir: PathBuf,
}

pub struct Loaded<T> {
    pub value: T,
    /// Set when the file was missing-but-recovered, corrupt, or from a newer schema.
    pub warning: Option<String>,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store> {
        std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create data folder {}: {e}", dir.display()))?;
        std::fs::create_dir_all(dir.join("reports")).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(dir.join("icc")).map_err(|e| e.to_string())?;
        Ok(Store { dir: dir.to_path_buf() })
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Atomic save: write temp file in the same folder, flush to disk, keep the
    /// previous version as `.bak`, then rename over the target.
    pub fn save<T: Serialize>(&self, name: &str, schema: u32, data: &T) -> Result<()> {
        let target = self.path(name);
        let tmp = self.path(&format!("{name}.tmp"));
        let bytes = serde_json::to_vec_pretty(&Envelope { schema, data }).map_err(|e| e.to_string())?;
        {
            let mut f = std::fs::File::create(&tmp).map_err(|e| format!("write {}: {e}", tmp.display()))?;
            f.write_all(&bytes).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
        }
        if target.exists() {
            let _ = std::fs::copy(&target, self.path(&format!("{name}.bak")));
        }
        std::fs::rename(&tmp, &target).map_err(|e| format!("replace {}: {e}", target.display()))
    }

    pub fn load<T: DeserializeOwned + Serialize + Default>(&self, name: &str, schema: u32) -> Loaded<T> {
        let target = self.path(name);
        if !target.exists() {
            return Loaded { value: T::default(), warning: None };
        }
        match Self::read_envelope::<T>(&target, schema) {
            Ok(v) => Loaded { value: v, warning: None },
            Err(e) => {
                let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                let quarantine = self.path(&format!("{name}.corrupt-{stamp}"));
                let _ = std::fs::rename(&target, &quarantine);
                let bak = self.path(&format!("{name}.bak"));
                if bak.exists() {
                    if let Ok(v) = Self::read_envelope::<T>(&bak, schema) {
                        let _ = self.save(name, schema, &v);
                        return Loaded { value: v, warning: Some(format!("{name} was unreadable ({e}); restored the previous backup. The damaged file was kept as {}.", quarantine.display())) };
                    }
                }
                Loaded { value: T::default(), warning: Some(format!("{name} was unreadable ({e}); started with defaults. The damaged file was kept as {}.", quarantine.display())) }
            }
        }
    }

    fn read_envelope<T: DeserializeOwned>(p: &Path, schema: u32) -> Result<T> {
        let b = std::fs::read(p).map_err(|e| e.to_string())?;
        let env: Envelope<T> = serde_json::from_slice(&b).map_err(|e| format!("invalid JSON: {e}"))?;
        if env.schema > schema {
            return Err(format!("file schema {} is newer than supported {}", env.schema, schema));
        }
        Ok(env.data)
    }
}

pub const SETTINGS_SCHEMA: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    /// Optional custom Ghostscript executable (diagnostics); empty = bundled.
    pub gs_custom_path: String,
    pub verapdf_path: String,
    pub output_dir: String,
    pub naming: String,        // "suffix" | "original"
    pub suffix: String,
    pub collision: String,     // "number" | "fail" | "overwrite"
    pub concurrency: u32,
    pub options: crate::options::ConversionOptions,
    pub printer_id: String,
    pub icc_default_id: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            gs_custom_path: String::new(),
            verapdf_path: String::new(),
            output_dir: String::new(),
            naming: "suffix".into(),
            suffix: "_converted".into(),
            collision: "number".into(),
            concurrency: 1,
            options: crate::options::ConversionOptions::default(),
            printer_id: "generic-x4".into(),
            icc_default_id: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct IccLibrary {
    pub profiles: Vec<crate::options::IccRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserPresets {
    pub profiles: Vec<crate::presets::PrinterProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub started_at: String,
    pub source_path: String,
    pub output_path: Option<String>,
    pub status: crate::report::JobStatus,
    pub readiness: crate::report::Readiness,
    pub standard: String,
    pub elapsed_ms: u64,
    pub source_size: u64,
    pub output_size: Option<u64>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct History {
    pub entries: Vec<HistoryEntry>,
}

pub const HISTORY_CAP: usize = 2000;

impl Store {
    pub fn add_history(&self, e: HistoryEntry) -> Result<()> {
        let mut h: History = self.load("history.json", 1).value;
        h.entries.insert(0, e);
        h.entries.truncate(HISTORY_CAP);
        self.save("history.json", 1, &h)
    }
    pub fn clear_history(&self) -> Result<()> {
        self.save("history.json", 1, &History::default())?;
        if let Ok(rd) = std::fs::read_dir(self.path("reports")) {
            for f in rd.flatten() {
                let _ = std::fs::remove_file(f.path());
            }
        }
        Ok(())
    }
    pub fn save_report(&self, r: &crate::report::ConversionReport) -> Result<PathBuf> {
        let p = self.path("reports").join(format!("{}.json", r.job_id));
        std::fs::write(&p, serde_json::to_vec_pretty(r).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        Ok(p)
    }
}


impl Store {
    /// Copy a profile into the local library (the user's original stays where it is).
    /// Rejects anything that is not a valid ICC profile.
    pub fn import_icc(&self, src: &Path) -> Result<crate::options::IccRef> {
        let info = crate::icc::parse_file(src)?;
        // identical content (same SHA-256) is already registered: keep that entry, bundled or imported
        let existing: IccLibrary = self.load("icc.json", 1).value;
        if let Some(p) = existing.profiles.iter().find(|p| p.sha256 == info.sha256 && p.path.is_file()) {
            return Ok(p.clone());
        }
        let name: String = src
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "profile".into())
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        let dst = self.path("icc").join(format!("{}-{}.icc", &info.sha256[..12], name));
        if !dst.exists() {
            std::fs::copy(src, &dst).map_err(|e| format!("cannot copy profile: {e}"))?;
        }
        let mut lib: IccLibrary = self.load("icc.json", 1).value;
        let r = crate::options::IccRef::from_info(dst, &info);
        lib.profiles.retain(|p| p.sha256 != r.sha256);
        lib.profiles.push(r.clone());
        self.save("icc.json", 1, &lib)?;
        Ok(r)
    }

    pub fn remove_icc(&self, sha256: &str) -> Result<()> {
        let mut lib: IccLibrary = self.load("icc.json", 1).value;
        if let Some(p) = lib.profiles.iter().find(|p| p.sha256 == sha256) {
            let _ = std::fs::remove_file(&p.path);
        }
        lib.profiles.retain(|p| p.sha256 != sha256);
        self.save("icc.json", 1, &lib)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_roundtrip_and_recovery() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(d.path()).unwrap();
        let mut a = AppSettings::default();
        a.suffix = "-one".into();
        s.save("settings.json", 1, &a).unwrap();
        a.suffix = "-two".into();
        s.save("settings.json", 1, &a).unwrap();
        assert_eq!(s.load::<AppSettings>("settings.json", 1).value.suffix, "-two");
        // corrupt the file: backup (-one) must be restored and the bad file quarantined
        std::fs::write(s.path("settings.json"), b"{ not json").unwrap();
        let l = s.load::<AppSettings>("settings.json", 1);
        assert_eq!(l.value.suffix, "-one");
        assert!(l.warning.unwrap().contains("restored"));
        assert!(std::fs::read_dir(d.path()).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains("corrupt")));
        // no leftover tmp
        assert!(!s.path("settings.json.tmp").exists());
    }

    #[test]
    fn corrupt_without_backup_uses_defaults() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(d.path()).unwrap();
        std::fs::write(s.path("history.json"), b"garbage").unwrap();
        let l = s.load::<History>("history.json", 1);
        assert!(l.value.entries.is_empty());
        assert!(l.warning.is_some());
    }

    #[test]
    fn newer_schema_is_rejected_not_misread() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(d.path()).unwrap();
        s.save("settings.json", 9, &AppSettings::default()).unwrap();
        let l = s.load::<AppSettings>("settings.json", 1);
        assert!(l.warning.unwrap().contains("newer"));
    }
}
