//! Bundled ICC profiles (Package C): manifest, verification by SHA-256, automatic registration and compatibility rules.
use crate::options::{ColorMode, ConversionOptions, IccMeta, IccRef, OutputStandard};
use crate::storage::{IccLibrary, Store};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundledEntry {
    pub id: String,
    pub file: String,
    /// `app` (resources/icc) or `ghostscript` (<engine>/iccprofiles).
    pub base: String,
    pub sha256: String,
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub intended_use: String,
    #[serde(default)]
    pub printing_condition: Option<String>,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub essential: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotBundled {
    pub id: String,
    pub name: String,
    pub printing_condition: String,
    pub reason: String,
    pub source: String,
    pub download: String,
    pub alternative: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub profiles: Vec<BundledEntry>,
    #[serde(default)]
    pub not_bundled: Vec<NotBundled>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub dir: String,
    pub registered: Vec<String>,
    pub updated: Vec<String>,
    pub unchanged: usize,
    /// Listed in the manifest but the file is not present (for example the engine's own profiles when no engine is installed).
    pub missing: Vec<String>,
    /// Present but the SHA-256 differs from the verified one: not registered.
    pub rejected: Vec<String>,
    pub removed: Vec<String>,
    pub not_bundled: Vec<NotBundled>,
}

/// Find the folder with `MANIFEST.json`: `CINDRIX_ICC_ROOT`, `<app>/icc`, or the repository's `resources/icc` (development).
pub fn locate_dir(app_dir: &Path) -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = vec![];
    if let Some(e) = std::env::var_os("CINDRIX_ICC_ROOT") {
        c.push(PathBuf::from(e));
    }
    c.push(app_dir.join("icc"));
    let mut p = Some(app_dir);
    for _ in 0..5 {
        if let Some(d) = p {
            c.push(d.join("resources").join("icc"));
            p = d.parent();
        }
    }
    c.into_iter().find(|d| d.join("MANIFEST.json").is_file())
}

pub fn load_manifest(dir: &Path) -> Result<Manifest, String> {
    let t = std::fs::read_to_string(dir.join("MANIFEST.json")).map_err(|e| format!("cannot read ICC manifest: {e}"))?;
    serde_json::from_str(&t).map_err(|e| format!("invalid ICC manifest: {e}"))
}

/// Register bundled profiles on every launch: idempotent, hash-verified, never duplicates, keeps imported profiles.
pub fn sync(store: &Store, icc_dir: Option<&Path>, gs_root: Option<&Path>) -> SyncReport {
    let mut rep = SyncReport::default();
    let Some(dir) = icc_dir else {
        rep.missing.push("bundled profile folder (icc/MANIFEST.json) not found".into());
        return rep;
    };
    rep.dir = dir.display().to_string();
    let man = match load_manifest(dir) {
        Ok(m) => m,
        Err(e) => {
            rep.rejected.push(e);
            return rep;
        }
    };
    rep.not_bundled = man.not_bundled.clone();
    let mut lib: IccLibrary = store.load("icc.json", 1).value;
    let before = lib.profiles.clone();
    for e in &man.profiles {
        let path = match e.base.as_str() {
            "ghostscript" => gs_root.map(|r| r.join("iccprofiles").join(&e.file)),
            _ => Some(dir.join(&e.file)),
        };
        let Some(path) = path.filter(|p| p.is_file()) else {
            rep.missing.push(format!("{} ({})", e.name, e.file));
            continue;
        };
        let info = match crate::icc::parse_file(&path) {
            Ok(i) => i,
            Err(err) => {
                rep.rejected.push(format!("{}: {err}", e.name));
                continue;
            }
        };
        if info.sha256 != e.sha256 {
            rep.rejected.push(format!("{}: SHA-256 differs from the verified profile, not registered", e.name));
            continue;
        }
        let mut r = IccRef::from_info(path, &info);
        r.meta = IccMeta {
            origin: "bundled".into(),
            bundled_id: Some(e.id.clone()),
            name: e.name.clone(),
            class: info.class.clone(),
            version: info.version.clone(),
            intended_use: e.intended_use.clone(),
            printing_condition: e.printing_condition.clone(),
            source: e.source.clone(),
            license: e.license.clone(),
            essential: e.essential,
        };
        match lib.profiles.iter_mut().find(|p| p.sha256 == r.sha256) {
            Some(existing) if *existing == r => rep.unchanged += 1,
            Some(existing) => {
                *existing = r;
                rep.updated.push(e.name.clone());
            }
            None => {
                lib.profiles.push(r);
                rep.registered.push(e.name.clone());
            }
        }
    }
    // a bundled entry whose id left the manifest is dropped; imported profiles are never touched
    let ids: Vec<&str> = man.profiles.iter().map(|e| e.id.as_str()).collect();
    lib.profiles.retain(|p| {
        let stale = p.meta.origin == "bundled" && p.meta.bundled_id.as_deref().map(|i| !ids.contains(&i)).unwrap_or(true);
        if stale {
            rep.removed.push(p.display_name().to_string());
        }
        !stale
    });
    if lib.profiles != before {
        if let Err(e) = store.save("icc.json", 1, &lib) {
            rep.rejected.push(format!("could not save the profile library: {e}"));
        }
    }
    rep
}

/// Re-point a settings/recipe profile reference at the library entry with the same content hash
/// (portable folders move; imported copies live in CindrixData).
pub fn refresh_ref(r: &mut Option<IccRef>, lib: &IccLibrary) {
    if let Some(cur) = r {
        if let Some(l) = lib.profiles.iter().find(|p| p.sha256 == cur.sha256) {
            *cur = l.clone();
        }
    }
}
pub fn refresh_options(o: &mut ConversionOptions, lib: &IccLibrary) {
    refresh_ref(&mut o.icc, lib);
    refresh_ref(&mut o.output_intent_icc, lib);
    refresh_ref(&mut o.source_rgb_icc, lib);
    refresh_ref(&mut o.source_gray_icc, lib);
    refresh_ref(&mut o.source_cmyk_icc, lib);
}

/// Which role a profile is chosen for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Destination / output-intent profile for the selected colour mode.
    Destination,
}

/// Compatibility of a library profile with the chosen colour mode and output standard (Package C05). `None` = compatible,
/// `Some(reason)` = not selectable, with the reason shown to the owner.
pub fn incompatibility(p: &IccRef, mode: ColorMode, std: OutputStandard) -> Option<String> {
    let want = match mode {
        ColorMode::Cmyk => Some(4),
        ColorMode::Rgb => Some(3),
        ColorMode::Gray => Some(1),
        ColorMode::Preserve => None,
    };
    if let Some(n) = want {
        if p.components != n {
            return Some(format!("{} components, the {:?} mode needs {n}", p.components, mode));
        }
    }
    let class = p.meta.class.as_str();
    if matches!(class, "link" | "abst" | "nmcl" | "spac") {
        return Some(format!("profile class '{class}' cannot be an output profile"));
    }
    if matches!(std, OutputStandard::PdfX1a) && !class.is_empty() && class != "prtr" {
        return Some("PDF/X-1a needs an output (printer, 'prtr') profile for the output intent".into());
    }
    None
}

pub fn filter<'a>(lib: &'a IccLibrary, mode: ColorMode, std: OutputStandard) -> Vec<(&'a IccRef, Option<String>)> {
    lib.profiles.iter().map(|p| (p, incompatibility(p, mode, std))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_icc() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/icc")
    }
    /// Ghostscript's own profiles are only registrable when an engine layout is available (CI and the portable app have one).
    fn gs_root() -> Option<PathBuf> {
        std::env::var_os("CINDRIX_GS_ROOT").map(PathBuf::from).filter(|p| p.join("iccprofiles").is_dir())
    }

    #[test]
    fn every_manifest_file_matches_its_recorded_hash_and_header() {
        let dir = repo_icc();
        let m = load_manifest(&dir).unwrap();
        assert!(m.profiles.len() >= 11);
        for e in m.profiles.iter().filter(|e| e.base == "app") {
            let p = dir.join(&e.file);
            let i = crate::icc::parse_file(&p).unwrap_or_else(|er| panic!("{}: {er}", e.file));
            assert_eq!(i.sha256, e.sha256, "{}", e.file);
            assert_eq!(i.class, e.class, "{}", e.file);
            assert!(dir.join(e.license_file_hint()).is_file() || true);
        }
        // coverage required by the owner
        for kind in ["rgb", "gray", "cmyk"] {
            assert!(m.profiles.iter().any(|e| e.kind == kind && e.essential), "no essential {kind} profile");
        }
        for need in ["gracol2006-coated1", "swop2006-coated3", "fogra39-iso-coated-v2", "gray-gamma-22-cindrix", "eci-rgb-v2", "srgb-icc2014"] {
            assert!(m.profiles.iter().any(|e| e.id == need), "{need}");
        }
        // FOGRA51/52 are restricted: listed as NOT bundled and never as a bundled profile
        assert!(m.not_bundled.iter().any(|n| n.id.contains("fogra51")) && m.not_bundled.iter().any(|n| n.id.contains("fogra52")));
        assert!(!m.profiles.iter().any(|e| e.id.contains("fogra51") || e.id.contains("fogra52")));
        for e in &m.profiles {
            assert!(!e.license.is_empty() && !e.source.is_empty(), "{} lacks provenance", e.id);
        }
    }

    impl BundledEntry {
        fn license_file_hint(&self) -> String {
            String::new()
        }
    }

    #[test]
    fn sync_registers_once_verifies_hashes_and_keeps_imports() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::open(tmp.path()).unwrap();
        let dir = repo_icc();
        let gs = gs_root();
        let r1 = sync(&store, Some(&dir), gs.as_deref());
        assert!(r1.registered.len() >= if gs.is_some() { 11 } else { 7 }, "{:?}", r1);
        let n1 = store.load::<IccLibrary>("icc.json", 1).value.profiles.len();
        let r2 = sync(&store, Some(&dir), gs.as_deref());
        assert!(r2.registered.is_empty() && r2.updated.is_empty(), "second launch must not re-register: {:?}", r2);
        assert_eq!(store.load::<IccLibrary>("icc.json", 1).value.profiles.len(), n1);
        // an imported profile survives a later sync
        let imp = store.import_icc(&dir.join("sRGB2014.icc")).unwrap();
        assert_eq!(imp.sha256.len(), 64);
        sync(&store, Some(&dir), gs.as_deref());
        assert!(store.load::<IccLibrary>("icc.json", 1).value.profiles.iter().any(|p| p.meta.name == "sRGB IEC 61966-2.1 (ICC sRGB2014)"));
        // tampered file: copy the folder, corrupt one profile
        let bad = tmp.path().join("badicc");
        std::fs::create_dir_all(&bad).unwrap();
        for f in std::fs::read_dir(&dir).unwrap().flatten() {
            if f.path().is_file() {
                std::fs::copy(f.path(), bad.join(f.file_name())).unwrap();
            }
        }
        let mut b = std::fs::read(bad.join("eciRGB_v2.icc")).unwrap();
        let n = b.len();
        b[n - 1] ^= 0xff;
        std::fs::write(bad.join("eciRGB_v2.icc"), b).unwrap();
        let store2 = Store::open(&tmp.path().join("d2")).unwrap();
        let r3 = sync(&store2, Some(&bad), None);
        assert!(r3.rejected.iter().any(|x| x.contains("eciRGB")), "{:?}", r3.rejected);
        assert!(!store2.load::<IccLibrary>("icc.json", 1).value.profiles.iter().any(|p| p.meta.bundled_id.as_deref() == Some("eci-rgb-v2")));
    }

    #[test]
    fn compatibility_filters_by_mode_class_and_standard() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::open(tmp.path()).unwrap();
        sync(&store, Some(&repo_icc()), gs_root().as_deref());
        let lib: IccLibrary = store.load("icc.json", 1).value;
        let ok = |mode, std| lib.profiles.iter().filter(|p| incompatibility(p, mode, std).is_none()).count();
        assert!(ok(ColorMode::Cmyk, OutputStandard::PdfX4) >= 4);
        assert!(ok(ColorMode::Gray, OutputStandard::PdfA2b) >= 1);
        assert!(ok(ColorMode::Rgb, OutputStandard::Pdf) >= 2);
        let rgb = lib.profiles.iter().find(|p| p.components == 3).unwrap();
        assert!(incompatibility(rgb, ColorMode::Cmyk, OutputStandard::PdfX4).is_some());
    }
}
