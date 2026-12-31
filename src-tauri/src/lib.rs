//! Tauri command boundary. The frontend has no shell, filesystem or network
//! authority: everything goes through these typed commands, and conversion
//! limits/strictness are enforced by cindrix-core, not by the UI.

use base64::Engine as _;
use cindrix_core::analysis;
use cindrix_core::checks;
use cindrix_core::convert::{self, Collision, JobSpec, Naming};
use cindrix_core::gs::{self, GsEngine};
use cindrix_core::icc::{self, IccInfo};
use cindrix_core::inspect::{self, PdfInspection};
use cindrix_core::options::{ConversionOptions, IccRef};
use cindrix_core::presets::{self, PrinterProfile};
use cindrix_core::report::{ConversionReport, JobStatus, Readiness};
use cindrix_core::storage::*;
use cindrix_core::types::CheckResult;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

pub struct AppState {
    app_dir: PathBuf,
    store: Store,
    data_warnings: Mutex<Vec<String>>,
    jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    batch_cancel: Mutex<Arc<AtomicBool>>,
    inspect_cache: Mutex<HashMap<String, Arc<PdfInspection>>>,
    icc_sync: Mutex<cindrix_core::iccbundle::SyncReport>,
}

fn s<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn pick_data_dir(app_dir: &Path) -> PathBuf {
    // Portable by default: data lives next to the executable if that folder is writable.
    let portable = app_dir.join("CindrixData");
    if std::fs::create_dir_all(&portable).is_ok() {
        let probe = portable.join(".write-test");
        if std::fs::write(&probe, b"x").is_ok() {
            let _ = std::fs::remove_file(&probe);
            return portable;
        }
    }
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("CindrixConverter")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    app_dir: String,
    data_dir: String,
    platform: String,
    webview: String,
    tested_gs: String,
    selftest: Option<String>,
    build_commit: String,
    portable_data: bool,
}

#[tauri::command]
fn app_info(app: AppHandle, st: State<AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        app_dir: st.app_dir.display().to_string(),
        data_dir: st.store.dir.display().to_string(),
        platform: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        webview: tauri::webview_version().unwrap_or_else(|_| "unknown".into()),
        tested_gs: gs::TESTED_VERSION.into(),
        build_commit: env!("CINDRIX_BUILD_COMMIT").into(),
        portable_data: st.store.dir.starts_with(&st.app_dir),
        selftest: std::env::var("CINDRIX_SELFTEST").ok().filter(|_| {
            let _ = &app;
            true
        }),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineStatus {
    ok: bool,
    engine: Option<GsEngine>,
    error: Option<String>,
    license_text_available: bool,
}

fn locate_engine(st: &AppState) -> Result<GsEngine, String> {
    let settings: AppSettings = st.store.load("settings.json", SETTINGS_SCHEMA).value;
    let custom = (!settings.gs_custom_path.trim().is_empty()).then(|| PathBuf::from(settings.gs_custom_path.trim()));
    gs::locate(&st.app_dir, custom.as_deref())
}

#[tauri::command]
async fn engine_status(st: State<'_, AppState>) -> Result<EngineStatus, String> {
    let r = locate_engine(&st);
    Ok(match r {
        Ok(e) => {
            let err = e.require_ready().err();
            let lic = e.license_file.is_some();
            EngineStatus { ok: err.is_none(), engine: Some(e), error: err, license_text_available: lic }
        }
        Err(e) => EngineStatus { ok: false, engine: None, error: Some(e), license_text_available: false },
    })
}

#[tauri::command]
fn license_text(st: State<AppState>) -> Result<String, String> {
    let e = locate_engine(&st)?;
    let p = e.license_file.ok_or("The Ghostscript license file (doc/COPYING) was not found in the bundle.")?;
    std::fs::read_to_string(p).map_err(s)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsBundle {
    settings: AppSettings,
    warning: Option<String>,
    startup_warnings: Vec<String>,
}

/// Register the bundled ICC profiles (idempotent, hash-verified). Runs at launch and when the engine location changes.
fn resync_icc(st: &AppState) {
    let gs_root = locate_engine(st).ok().map(|e| e.root.clone());
    let dir = cindrix_core::iccbundle::locate_dir(&st.app_dir);
    let rep = cindrix_core::iccbundle::sync(&st.store, dir.as_deref(), gs_root.as_deref());
    selftest_log(&format!("icc sync: registered {} updated {} unchanged {} missing {} rejected {}", rep.registered.len(), rep.updated.len(), rep.unchanged, rep.missing.len(), rep.rejected.len()));
    *st.icc_sync.lock().unwrap() = rep;
}

fn refreshed(st: &AppState, mut o: ConversionOptions) -> ConversionOptions {
    let lib = st.store.load::<IccLibrary>("icc.json", 1).value;
    cindrix_core::iccbundle::refresh_options(&mut o, &lib);
    o
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct QualityInfo {
    profiles: Vec<cindrix_core::quality::QualityProfile>,
    limitations: Vec<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HeatmapOut {
    image: String,
    width_px: usize,
    height_px: usize,
    reference: f32,
    configured: bool,
    max_tac: f64,
    pct_over: f64,
    pixels_over: u64,
    pixels_near: u64,
}

#[tauri::command]
async fn ink_heatmap(st: State<'_, AppState>, path: String, page: u32, limit: Option<f32>) -> Result<HeatmapOut, String> {
    let engine = locate_engine(&st)?;
    tauri::async_runtime::spawn_blocking(move || {
        let cancel = AtomicBool::new(false);
        let h = analysis::ink_heatmap(&engine, Path::new(&path), page.max(1), limit, &cancel)?;
        Ok::<_, String>(HeatmapOut {
            image: format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&h.png)),
            width_px: h.width_px,
            height_px: h.height_px,
            reference: h.reference,
            configured: h.configured,
            max_tac: h.max_tac,
            pct_over: h.pct_over,
            pixels_over: h.pixels_over,
            pixels_near: h.pixels_near,
        })
    })
    .await
    .map_err(s)?
}

#[tauri::command]
fn profile_requirements(profile: presets::PrinterProfile) -> Vec<presets::Requirement> {
    profile.requirements()
}

#[tauri::command]
async fn validator_status(st: State<'_, AppState>) -> Result<cindrix_core::validator::ValidatorStatus, String> {
    let app_dir = st.app_dir.clone();
    let sset: AppSettings = st.store.load("settings.json", SETTINGS_SCHEMA).value;
    let custom = (!sset.verapdf_path.trim().is_empty()).then(|| PathBuf::from(sset.verapdf_path.trim()));
    tauri::async_runtime::spawn_blocking(move || cindrix_core::validator::status(&app_dir, custom.as_deref())).await.map_err(s)
}

// ---- maintenance (Package M) --------------------------------------------

fn stamp() -> String {
    convert::iso_now().replace([':', '-'], "")
}

fn user_markers() -> Vec<String> {
    let mut v = vec![];
    for k in ["USERNAME", "USER"] {
        if let Ok(x) = std::env::var(k) {
            v.push(x);
        }
    }
    v
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Diagnostics {
    markdown: String,
    json: serde_json::Value,
}

fn build_diagnostics(st: &AppState, app: &AppHandle, redact: bool) -> Diagnostics {
    let settings: AppSettings = st.store.load("settings.json", SETTINGS_SCHEMA).value;
    let custom = (!settings.gs_custom_path.trim().is_empty()).then(|| PathBuf::from(settings.gs_custom_path.trim()));
    let engine = gs::locate(&st.app_dir, custom.as_deref());
    let lib = st.store.load::<IccLibrary>("icc.json", 1).value;
    let sync = st.icc_sync.lock().unwrap().clone();
    let vcustom = (!settings.verapdf_path.trim().is_empty()).then(|| PathBuf::from(settings.verapdf_path.trim()));
    let val = cindrix_core::validator::status(&st.app_dir, vcustom.as_deref());
    let recipes = recipe_list(st);
    let printers = all_printers(st);
    let hist: History = st.store.load("history.json", 1).value;
    let mut by_origin: std::collections::BTreeMap<String, u32> = Default::default();
    for p in &lib.profiles {
        *by_origin.entry(if p.meta.origin.is_empty() { "imported".into() } else { p.meta.origin.clone() }).or_default() += 1;
    }
    let (eng_json, eng_md) = match &engine {
        Ok(e) => (
            serde_json::json!({"ok": true, "version": e.version, "tested": e.tested, "origin": e.origin, "exe": e.exe.display().to_string(), "bundled": e.origin.contains("bundled") || e.origin.contains("app"), "devices": e.devices, "missingDevices": e.missing_devices}),
            format!("Ghostscript {} ({}) at {}; devices present {}, missing {}", e.version, e.origin, e.exe.display(), e.devices.len(), if e.missing_devices.is_empty() { "none".into() } else { e.missing_devices.join(", ") }),
        ),
        Err(x) => (serde_json::json!({"ok": false, "error": x}), format!("Ghostscript unavailable: {x}")),
    };
    let webview = tauri::webview_version().unwrap_or_else(|_| "unknown".into());
    let _ = app;
    let json = serde_json::json!({
        "application": {"name": "Cindrix Converter", "version": env!("CARGO_PKG_VERSION"), "buildCommit": env!("CINDRIX_BUILD_COMMIT"), "platform": format!("{} {}", std::env::consts::OS, std::env::consts::ARCH), "webview": webview},
        "folders": {"application": st.app_dir.display().to_string(), "data": st.store.dir.display().to_string(), "portableData": st.store.dir.starts_with(&st.app_dir)},
        "engine": eng_json,
        "validator": val,
        "processing": {"parallelFiles": settings.concurrency},
        "iccLibrary": {"total": lib.profiles.len(), "byOrigin": by_origin, "bundledRejected": sync.rejected.len(), "bundledUnavailable": sync.missing.len(), "notBundled": sync.not_bundled.iter().map(|n| n.id.clone()).collect::<Vec<_>>()},
        "printerProfiles": {"total": printers.len(), "custom": printers.iter().filter(|p| !p.builtin).count()},
        "recipes": {"total": recipes.recipes.len(), "custom": recipes.recipes.iter().filter(|r| !r.recipe.builtin).count(), "defaultId": recipes.default_id},
        "history": {"entries": hist.entries.len()},
    });
    let md = format!(
        "# Cindrix Converter diagnostic report\n\nGenerated {}. Contains no PDF content and no document names.\n\n## Application\n\n- Version {} (build commit {})\n- Platform {}; WebView {}\n- Application folder: {}\n- Data folder: {} ({})\n\n## Engine\n\n- {}\n- Parallel files: {}\n\n## Independent validator\n\n- {}\n\n## Libraries\n\n- ICC profiles: {} ({})\n- Printer profiles: {} ({} yours)\n- Recipes: {} ({} yours)\n- History entries: {}\n",
        convert::iso_now(), env!("CARGO_PKG_VERSION"), env!("CINDRIX_BUILD_COMMIT"), format!("{} {}", std::env::consts::OS, std::env::consts::ARCH), webview,
        st.app_dir.display(), st.store.dir.display(), if st.store.dir.starts_with(&st.app_dir) { "portable: beside the application" } else { "not beside the application" },
        eng_md, settings.concurrency,
        if val.available { format!("veraPDF {} ({}; Java: {})", val.version.clone().unwrap_or_default(), val.origin, val.java) } else { format!("not available{}", val.error.as_ref().map(|e| format!(" ({e})")).unwrap_or_default()) },
        lib.profiles.len(), by_origin.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", "),
        printers.len(), printers.iter().filter(|p| !p.builtin).count(), recipes.recipes.len(), recipes.recipes.iter().filter(|r| !r.recipe.builtin).count(), hist.entries.len(),
    );
    if redact {
        let m = user_markers();
        return Diagnostics { markdown: cindrix_core::maintenance::redact(&md, &m), json: serde_json::from_str(&cindrix_core::maintenance::redact(&json.to_string(), &m)).unwrap_or(json) };
    }
    Diagnostics { markdown: md, json }
}

#[tauri::command]
async fn diagnostics(st: State<'_, AppState>, app: AppHandle, redact: bool) -> Result<Diagnostics, String> {
    Ok(build_diagnostics(&st, &app, redact))
}

#[tauri::command]
async fn export_diagnostics(st: State<'_, AppState>, app: AppHandle, path: String, redact: bool) -> Result<(), String> {
    let d = build_diagnostics(&st, &app, redact);
    std::fs::write(path, d.markdown).map_err(s)
}

#[tauri::command]
fn backup_data(st: State<AppState>, dest_dir: String) -> Result<String, String> {
    let dest = cindrix_core::maintenance::backup(&st.store.dir, Path::new(&dest_dir), &stamp(), env!("CARGO_PKG_VERSION"))?;
    Ok(dest.display().to_string())
}

#[tauri::command]
fn restore_preview(st: State<AppState>, backup_dir: String) -> Result<cindrix_core::maintenance::RestorePlan, String> {
    cindrix_core::maintenance::restore_plan(Path::new(&backup_dir), &st.store.dir)
}

#[tauri::command]
fn restore_data(st: State<AppState>, backup_dir: String, authorize_overwrite: bool) -> Result<cindrix_core::maintenance::RestoreReport, String> {
    let r = cindrix_core::maintenance::restore(Path::new(&backup_dir), &st.store.dir, authorize_overwrite, &stamp())?;
    // bundled ICC profiles are re-registered from the application folder, never taken from a backup
    resync_icc(&st);
    Ok(r)
}

#[tauri::command]
fn reset_settings(st: State<AppState>, which: String) -> Result<Vec<String>, String> {
    let files: &[&str] = match which.as_str() {
        "settings" => &["settings.json"],
        "recipes" => &["recipes.json"],
        "printers" => &["presets.json"],
        "history" => &["history.json"],
        _ => return Err("Unknown reset scope.".into()),
    };
    cindrix_core::maintenance::reset(&st.store.dir, files, &stamp())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PortableFinding {
    id: String,
    message: String,
    fixable: bool,
}

#[tauri::command]
fn portable_check(st: State<AppState>) -> Vec<PortableFinding> {
    let s: AppSettings = st.store.load("settings.json", SETTINGS_SCHEMA).value;
    let mut v = vec![];
    let mut add = |id: &str, m: String, fixable: bool| v.push(PortableFinding { id: id.into(), message: m, fixable });
    if !st.store.dir.starts_with(&st.app_dir) {
        add("data-location", format!("The data folder ({}) is not beside the application, so moving the application folder does not move your settings. Copy the CindrixData folder next to the application to make it portable.", st.store.dir.display()), false);
    }
    if !s.output_dir.trim().is_empty() && !Path::new(s.output_dir.trim()).is_dir() {
        add("output-dir", format!("The output folder {} does not exist on this computer.", s.output_dir), true);
    }
    if !s.gs_custom_path.trim().is_empty() && !Path::new(s.gs_custom_path.trim()).exists() {
        add("gs-path", format!("The custom engine path {} does not exist; the bundled engine would be used.", s.gs_custom_path), true);
    }
    if !s.verapdf_path.trim().is_empty() && !Path::new(s.verapdf_path.trim()).exists() {
        add("verapdf-path", format!("The validator path {} does not exist.", s.verapdf_path), true);
    }
    let lib = st.store.load::<IccLibrary>("icc.json", 1).value;
    let missing: Vec<String> = lib.profiles.iter().filter(|p| p.meta.origin != "bundled" && !p.path.is_file()).map(|p| p.description.clone()).collect();
    if !missing.is_empty() {
        add("icc-files", format!("{} imported ICC profile(s) no longer have their file ({}). Re-import them in ICC & Color.", missing.len(), missing.iter().take(4).cloned().collect::<Vec<_>>().join(", ")), false);
    }
    if let Some(rep) = Some(st.icc_sync.lock().unwrap().clone()) {
        if !rep.rejected.is_empty() || !rep.missing.is_empty() {
            add("icc-bundled", format!("Bundled ICC profiles: {} rejected, {} unavailable. Re-extract the application folder.", rep.rejected.len(), rep.missing.len()), false);
        }
    }
    v
}

/// Clear stale machine-specific paths (they are copied to a backup first); never touches documents.
#[tauri::command]
fn portable_fix(st: State<AppState>) -> Result<Vec<String>, String> {
    let findings = portable_check(st.clone());
    let mut s: AppSettings = st.store.load("settings.json", SETTINGS_SCHEMA).value;
    cindrix_core::maintenance::reset(&st.store.dir, &[], &stamp())?;
    let keep = st.store.dir.join("backups").join(format!("before-portable-fix-{}", stamp()));
    let _ = std::fs::create_dir_all(&keep);
    let _ = std::fs::copy(st.store.path("settings.json"), keep.join("settings.json"));
    let mut done = vec![];
    for f in findings.iter().filter(|f| f.fixable) {
        match f.id.as_str() {
            "output-dir" => s.output_dir.clear(),
            "gs-path" => s.gs_custom_path.clear(),
            "verapdf-path" => s.verapdf_path.clear(),
            _ => continue,
        }
        done.push(f.message.clone());
    }
    st.store.save("settings.json", SETTINGS_SCHEMA, &s)?;
    Ok(done)
}

#[tauri::command]
fn quality_presets() -> QualityInfo {
    QualityInfo { profiles: cindrix_core::quality::all(), limitations: cindrix_core::quality::LIMITATIONS.to_vec() }
}

#[tauri::command]
fn apply_quality(options: ConversionOptions, preset: cindrix_core::options::CompressionPreset) -> ConversionOptions {
    let mut o = options;
    cindrix_core::quality::apply(&mut o, preset);
    o
}

#[tauri::command]
fn icc_bundle_report(st: State<AppState>) -> cindrix_core::iccbundle::SyncReport {
    st.icc_sync.lock().unwrap().clone()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IccCandidate {
    profile: IccRef,
    incompatible: Option<String>,
}

/// Library profiles with the reason each one cannot be used for the chosen colour mode and standard.
#[tauri::command]
fn icc_candidates(st: State<AppState>, mode: cindrix_core::options::ColorMode, standard: cindrix_core::options::OutputStandard) -> Vec<IccCandidate> {
    let lib = st.store.load::<IccLibrary>("icc.json", 1).value;
    cindrix_core::iccbundle::filter(&lib, mode, standard).into_iter().map(|(p, r)| IccCandidate { profile: p.clone(), incompatible: r }).collect()
}

#[tauri::command]
fn get_settings(st: State<AppState>) -> SettingsBundle {
    let l = st.store.load::<AppSettings>("settings.json", SETTINGS_SCHEMA);
    let mut v = l.value;
    v.options = refreshed(&st, v.options);
    v.options.compression.preset = cindrix_core::quality::detect(&v.options.compression);
    SettingsBundle { settings: v, warning: l.warning, startup_warnings: st.data_warnings.lock().unwrap().clone() }
}

#[tauri::command]
fn save_settings(st: State<AppState>, settings: AppSettings) -> Result<(), String> {
    let engine_moved = st.store.load::<AppSettings>("settings.json", SETTINGS_SCHEMA).value.gs_custom_path != settings.gs_custom_path;
    st.store.save("settings.json", SETTINGS_SCHEMA, &settings)?;
    if engine_moved {
        resync_icc(&st);
    }
    Ok(())
}

#[tauri::command]
fn list_presets(st: State<AppState>) -> Vec<PrinterProfile> {
    let mut v = presets::builtin();
    let user: UserPresets = st.store.load("presets.json", presets::PRESET_SCHEMA).value;
    v.extend(user.profiles);
    v
}

#[tauri::command]
fn save_preset(st: State<AppState>, mut profile: PrinterProfile) -> Result<(), String> {
    if presets::builtin().iter().any(|p| p.id == profile.id) {
        return Err("Built-in profiles are read-only. Duplicate the profile to edit it.".into());
    }
    profile.builtin = false;
    if profile.name.trim().is_empty() {
        return Err("A profile needs a name.".into());
    }
    let mut u: UserPresets = st.store.load("presets.json", presets::PRESET_SCHEMA).value;
    u.profiles.retain(|p| p.id != profile.id);
    u.profiles.push(profile);
    st.store.save("presets.json", presets::PRESET_SCHEMA, &u)
}

#[tauri::command]
fn delete_preset(st: State<AppState>, id: String) -> Result<(), String> {
    let mut u: UserPresets = st.store.load("presets.json", presets::PRESET_SCHEMA).value;
    let before = u.profiles.len();
    u.profiles.retain(|p| p.id != id);
    if u.profiles.len() == before {
        return Err("Only user-defined profiles can be deleted.".into());
    }
    st.store.save("presets.json", presets::PRESET_SCHEMA, &u)
}

#[tauri::command]
fn export_preset(st: State<AppState>, id: String, path: String) -> Result<(), String> {
    let p = list_presets(st).into_iter().find(|p| p.id == id).ok_or("Unknown profile")?;
    std::fs::write(path, serde_json::to_vec_pretty(&p).map_err(s)?).map_err(s)
}

#[tauri::command]
fn import_preset(st: State<AppState>, path: String) -> Result<PrinterProfile, String> {
    let b = std::fs::read(&path).map_err(s)?;
    if b.len() > 1 << 20 {
        return Err("Profile file is too large.".into());
    }
    let mut p: PrinterProfile = serde_json::from_slice(&b).map_err(|e| format!("Not a valid profile file: {e}"))?;
    p.builtin = false;
    p.id = format!("user-{}", convert::new_job_id());
    save_preset(st, p.clone())?;
    Ok(p)
}

// ---- production recipes (Package K) ------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecipeView {
    #[serde(flatten)]
    recipe: cindrix_core::recipes::Recipe,
    /// Why this recipe cannot be applied on this installation (empty = usable).
    problems: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecipeList {
    recipes: Vec<RecipeView>,
    default_id: Option<String>,
}

fn all_printers(st: &AppState) -> Vec<PrinterProfile> {
    let mut v = presets::builtin();
    v.extend(st.store.load::<UserPresets>("presets.json", presets::PRESET_SCHEMA).value.profiles);
    v
}

fn recipe_list(st: &AppState) -> RecipeList {
    use cindrix_core::recipes;
    let book: recipes::RecipeBook = st.store.load("recipes.json", recipes::RECIPE_SCHEMA).value;
    let lib = st.store.load::<IccLibrary>("icc.json", 1).value;
    let printers = all_printers(st);
    let mut out = Vec::new();
    for mut r in recipes::starters().into_iter().chain(book.recipes.into_iter()) {
        recipes::resolve(&mut r, &lib);
        let problems = recipes::validate(&r, &lib, &printers);
        out.push(RecipeView { recipe: r, problems });
    }
    RecipeList { recipes: out, default_id: book.default_id }
}

#[tauri::command]
fn list_recipes(st: State<AppState>) -> RecipeList {
    recipe_list(&st)
}

/// Create or replace a user recipe (same id = edit / rename). Built-in ids are read-only.
#[tauri::command]
fn save_recipe(st: State<AppState>, mut recipe: cindrix_core::recipes::Recipe) -> Result<cindrix_core::recipes::Recipe, String> {
    use cindrix_core::recipes;
    if recipes::starters().iter().any(|r| r.id == recipe.id) {
        return Err("The starter recipes are read-only. Duplicate one to change it.".into());
    }
    if recipe.name.trim().is_empty() {
        return Err("A recipe needs a name.".into());
    }
    let mut book: recipes::RecipeBook = st.store.load("recipes.json", recipes::RECIPE_SCHEMA).value;
    let now = convert::iso_now();
    if recipe.id.trim().is_empty() {
        recipe.id = format!("recipe-{}", convert::new_job_id());
    }
    if book.recipes.iter().any(|r| r.id != recipe.id && r.name.trim().eq_ignore_ascii_case(recipe.name.trim())) || recipes::starters().iter().any(|r| r.name.eq_ignore_ascii_case(recipe.name.trim())) {
        return Err(format!("A recipe named '{}' already exists.", recipe.name.trim()));
    }
    recipe.name = recipe.name.trim().to_string();
    recipe.builtin = false;
    recipe.icc_bundled_id = None;
    recipe.version = recipe.version.max(1);
    recipe.updated = now.clone();
    if let Some(old) = book.recipes.iter().find(|r| r.id == recipe.id) {
        recipe.created = old.created.clone();
    } else {
        recipe.created = now;
    }
    book.recipes.retain(|r| r.id != recipe.id);
    book.recipes.push(recipe.clone());
    st.store.save("recipes.json", recipes::RECIPE_SCHEMA, &book)?;
    Ok(recipe)
}

#[tauri::command]
fn delete_recipe(st: State<AppState>, id: String) -> Result<(), String> {
    use cindrix_core::recipes;
    let mut book: recipes::RecipeBook = st.store.load("recipes.json", recipes::RECIPE_SCHEMA).value;
    let before = book.recipes.len();
    book.recipes.retain(|r| r.id != id);
    if book.recipes.len() == before {
        return Err("Only your own recipes can be deleted; the starter recipes are built in.".into());
    }
    if book.default_id.as_deref() == Some(id.as_str()) {
        book.default_id = None;
    }
    st.store.save("recipes.json", recipes::RECIPE_SCHEMA, &book)
}

#[tauri::command]
fn set_default_recipe(st: State<AppState>, id: Option<String>) -> Result<(), String> {
    use cindrix_core::recipes;
    let mut book: recipes::RecipeBook = st.store.load("recipes.json", recipes::RECIPE_SCHEMA).value;
    if let Some(i) = &id {
        if !book.recipes.iter().any(|r| &r.id == i) && !recipes::starters().iter().any(|r| &r.id == i) {
            return Err("Unknown recipe.".into());
        }
    }
    book.default_id = id;
    st.store.save("recipes.json", recipes::RECIPE_SCHEMA, &book)
}

#[tauri::command]
fn export_recipe(st: State<AppState>, id: String, path: String) -> Result<(), String> {
    let r = recipe_list(&st).recipes.into_iter().find(|r| r.recipe.id == id).ok_or("Unknown recipe")?;
    let text = serde_json::to_vec_pretty(&cindrix_core::recipes::to_export(&r.recipe)).map_err(s)?;
    if let Some(parent) = std::path::Path::new(&path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(s)?;
        }
    }
    std::fs::write(path, text).map_err(s)
}

#[tauri::command]
fn import_recipe(st: State<AppState>, path: String) -> Result<RecipeView, String> {
    use cindrix_core::recipes;
    let b = std::fs::read(&path).map_err(s)?;
    if b.len() > 2 << 20 {
        return Err("Recipe file is too large.".into());
    }
    let text = String::from_utf8(b).map_err(|_| "Recipe file is not valid UTF-8 text.".to_string())?;
    let book: recipes::RecipeBook = st.store.load("recipes.json", recipes::RECIPE_SCHEMA).value;
    let ids: Vec<String> = book.recipes.iter().map(|r| r.id.clone()).collect();
    let mut r = recipes::parse_export(&text, &ids, &convert::iso_now())?;
    // a name clash never replaces an existing recipe
    let names: Vec<String> = book.recipes.iter().map(|r| r.name.to_lowercase()).chain(recipes::starters().into_iter().map(|r| r.name.to_lowercase())).collect();
    let mut name = r.name.clone();
    let mut n = 1;
    while names.contains(&name.to_lowercase()) {
        n += 1;
        name = format!("{} (imported{})", r.name, if n > 2 { format!(" {n}") } else { String::new() });
    }
    r.name = name;
    // refuse recipes whose options cannot even be parsed into a valid combination
    let saved = save_recipe(st.clone(), r)?;
    recipe_list(&st).recipes.into_iter().find(|v| v.recipe.id == saved.id).ok_or_else(|| "Imported recipe vanished".to_string())
}

// ---- ICC library -------------------------------------------------------

#[tauri::command]
fn icc_list(st: State<AppState>) -> Vec<IccRef> {
    st.store.load::<IccLibrary>("icc.json", 1).value.profiles
}

#[tauri::command]
fn icc_import(st: State<AppState>, path: String, origin: Option<String>) -> Result<IccRef, String> {
    // validated and hashed before registration; identical content is never registered twice
    let r = st.store.import_icc(Path::new(&path))?;
    let mut lib = st.store.load::<IccLibrary>("icc.json", 1).value;
    if let Some(e) = lib.profiles.iter_mut().find(|p| p.sha256 == r.sha256) {
        if e.meta.origin != "bundled" {
            e.meta.origin = if origin.as_deref() == Some("system") { "system".into() } else { "imported".into() };
            e.meta.source = path.clone();
        }
        let out = e.clone();
        st.store.save("icc.json", 1, &lib)?;
        return Ok(out);
    }
    Ok(r)
}

#[tauri::command]
fn icc_remove(st: State<AppState>, sha256: String) -> Result<(), String> {
    let lib = st.store.load::<IccLibrary>("icc.json", 1).value;
    if lib.profiles.iter().any(|p| p.sha256 == sha256 && p.meta.origin == "bundled") {
        return Err("Bundled profiles cannot be removed: they are part of the application and are registered again at every start. Imported profiles can be removed.".into());
    }
    st.store.remove_icc(&sha256)
}

#[tauri::command]
fn icc_inspect(path: String) -> Result<IccInfo, String> {
    icc::parse_file(Path::new(&path))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SystemProfile {
    path: String,
    info: Option<IccInfo>,
    error: Option<String>,
}

/// Lists profiles in the Windows colour folder (read-only; nothing is copied until imported).
#[tauri::command]
async fn icc_scan_system() -> Vec<SystemProfile> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut dirs: Vec<PathBuf> = vec![];
        if let Some(root) = std::env::var_os("SystemRoot") {
            dirs.push(PathBuf::from(root).join("System32").join("spool").join("drivers").join("color"));
        }
        #[cfg(target_os = "macos")]
        dirs.push(PathBuf::from("/Library/ColorSync/Profiles"));
        #[cfg(target_os = "linux")]
        dirs.push(PathBuf::from("/usr/share/color/icc"));
        let mut out = vec![];
        for d in dirs {
            if let Ok(rd) = std::fs::read_dir(d) {
                for f in rd.flatten().take(500) {
                    let p = f.path();
                    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if ext == "icc" || ext == "icm" {
                        match icc::parse_file(&p) {
                            Ok(i) => out.push(SystemProfile { path: p.display().to_string(), info: Some(i), error: None }),
                            Err(e) => out.push(SystemProfile { path: p.display().to_string(), info: None, error: Some(e) }),
                        }
                    }
                }
            }
        }
        out
    })
    .await
    .unwrap_or_default()
}

// ---- queue helpers -----------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileInfo {
    path: String,
    name: String,
    size: u64,
    pages: Option<u32>,
    error: Option<String>,
}

fn quick_info(path: &str) -> FileInfo {
    let p = Path::new(path);
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let size = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    let is_pdf_ext = p.extension().map(|e| e.eq_ignore_ascii_case("pdf")).unwrap_or(false);
    if !p.is_file() {
        return FileInfo { path: path.into(), name, size, pages: None, error: Some("File not found or not a file.".into()) };
    }
    if !is_pdf_ext {
        return FileInfo { path: path.into(), name, size, pages: None, error: Some("Not a PDF file (extension).".into()) };
    }
    match inspect::inspect_pdf(p) {
        Ok(i) => FileInfo { path: path.into(), name, size, pages: Some(i.page_count), error: None },
        Err(e) => FileInfo { path: path.into(), name, size, pages: None, error: Some(e) },
    }
}

#[tauri::command]
async fn inspect_inputs(paths: Vec<String>) -> Result<Vec<FileInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut out = vec![];
        for p in paths {
            let pb = PathBuf::from(&p);
            if pb.is_dir() {
                for f in list_pdfs(&pb, false) {
                    out.push(quick_info(&f));
                }
            } else {
                out.push(quick_info(&p));
            }
        }
        out
    })
    .await
    .map_err(s)
}

fn list_pdfs(dir: &Path, recursive: bool) -> Vec<String> {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut items: Vec<_> = rd.flatten().collect();
        items.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for e in items {
            let p = e.path();
            if p.is_dir() && recursive {
                out.extend(list_pdfs(&p, true));
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")) && p.is_file() {
                out.push(p.display().to_string());
            }
        }
    }
    out
}

#[tauri::command]
async fn add_folder(path: String, recursive: bool) -> Result<Vec<FileInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || list_pdfs(Path::new(&path), recursive).iter().map(|p| quick_info(p)).collect())
        .await
        .map_err(s)
}

// ---- preflight / preview ----------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PreflightResult {
    inspection: PdfInspection,
    checks: Vec<CheckResult>,
    ink: Option<analysis::InkReport>,
    readiness: Readiness,
    remedies: Vec<cindrix_core::remedies::Remedy>,
}

fn find_printer(st: &AppState, id: &str) -> Option<PrinterProfile> {
    let mut v = presets::builtin();
    v.extend(st.store.load::<UserPresets>("presets.json", presets::PRESET_SCHEMA).value.profiles);
    v.into_iter().find(|p| p.id == id)
}

/// `mode`: "source" runs source-only checks; "file" checks one file against the
/// selected standard/profile (e.g. an already converted PDF).
#[tauri::command]
async fn preflight(st: State<'_, AppState>, path: String, options: ConversionOptions, printer_id: Option<String>, mode: String, with_ink: bool) -> Result<PreflightResult, String> {
    let printer = printer_id.as_deref().and_then(|id| find_printer(&st, id));
    let engine = if with_ink { Some(locate_engine(&st)?) } else { None };
    tauri::async_runtime::spawn_blocking(move || {
        let (insp, mut checks) = if mode == "source" {
            convert::preflight_only(Path::new(&path), &options, printer.as_ref())?
        } else {
            let i = inspect::inspect_pdf(Path::new(&path))?;
            let c = checks::standalone_checks(&i, &options, printer.as_ref(), None, options.icc.as_ref().map(|r| r.sha256.as_str()));
            (i, c)
        };
        let mut ink = None;
        if let (Some(e), true) = (engine.as_ref(), options.tac_limit.is_some() || with_ink) {
            let cancel = AtomicBool::new(false);
            let rep = analysis::analyze_ink(e, Path::new(&path), options.tac_limit, &cancel, &mut |_| {})?;
            if mode != "source" {
                checks = checks::standalone_checks(&insp, &options, printer.as_ref(), Some(&rep), options.icc.as_ref().map(|r| r.sha256.as_str()));
            } else if let Some(limit) = options.tac_limit {
                checks.push(
                    CheckResult::new(
                        "src.tac",
                        "Total area coverage of source (estimate)",
                        if rep.pages_over_limit.is_empty() { cindrix_core::types::CheckStatus::Pass } else { cindrix_core::types::CheckStatus::Warning },
                        "estimated before conversion; the converted output is measured again",
                    )
                    .measured(format!("max {:.1}% on page {}", rep.max_tac, rep.max_tac_page))
                    .expected(format!("<= {:.0}%", limit))
                    .optional()
                    .tool("Ghostscript pamcmyk32 render"),
                );
            }
            ink = Some(rep);
        }
        let readiness = checks::readiness(&checks, options.standard);
        let remedies = cindrix_core::remedies::remedies(&checks, &options);
        Ok::<_, String>(PreflightResult { inspection: insp, checks, ink, readiness, remedies })
    })
    .await
    .map_err(s)?
}

#[tauri::command]
async fn page_geometry(st: State<'_, AppState>, path: String) -> Result<Arc<PdfInspection>, String> {
    let key = {
        let m = std::fs::metadata(&path).map_err(s)?;
        format!("{}|{}|{:?}", path, m.len(), m.modified().ok())
    };
    if let Some(c) = st.inspect_cache.lock().unwrap().get(&key) {
        return Ok(c.clone());
    }
    let p = path.clone();
    let i = tauri::async_runtime::spawn_blocking(move || inspect::inspect_pdf(Path::new(&p))).await.map_err(s)??;
    let a = Arc::new(i);
    let mut cache = st.inspect_cache.lock().unwrap();
    if cache.len() > 8 {
        cache.clear();
    }
    cache.insert(key, a.clone());
    Ok(a)
}

/// Screen preview as a PNG data URL. RGB display rendering: not a colour proof.
#[tauri::command]
async fn render_preview(st: State<'_, AppState>, path: String, page: u32, dpi: f64) -> Result<String, String> {
    let engine = locate_engine(&st)?;
    let dpi = if dpi.is_finite() { dpi.clamp(24.0, 400.0) } else { 96.0 };
    tauri::async_runtime::spawn_blocking(move || {
        let cancel = AtomicBool::new(false);
        let png = cindrix_core::raster::render_png_dpi(&engine, Path::new(&path), page.max(1), dpi, &cancel)?;
        Ok::<_, String>(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
    })
    .await
    .map_err(s)?
}

// ---- conversion jobs ---------------------------------------------------

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct JobItem {
    id: String,
    path: String,
    printer_id: Option<String>,
    /// Per-file override of the whole option set (optional).
    options: Option<ConversionOptions>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BatchRequest {
    items: Vec<JobItem>,
    options: ConversionOptions,
    output_dir: String,
    naming: String,
    suffix: String,
    collision: String,
    overwrite_approved: bool,
    concurrency: u32,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct JobDone {
    item_id: String,
    job_id: String,
    status: JobStatus,
    readiness: Readiness,
    message: String,
    output_path: Option<String>,
    output_size: Option<u64>,
    elapsed_ms: u64,
    marked_unverified: bool,
    pass: usize,
    fail: usize,
    warn: usize,
    unknown: usize,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent {
    item_id: String,
    job_id: String,
    phase: String,
    page: u32,
    total: u32,
    message: String,
}

#[tauri::command]
fn start_batch(app: AppHandle, st: State<AppState>, req: BatchRequest) -> Result<(), String> {
    selftest_log(&format!("start_batch items={} out={}", req.items.len(), req.output_dir));
    let mut req = req;
    req.options = refreshed(&st, req.options.clone());
    for it in req.items.iter_mut() {
        if let Some(o) = it.options.take() {
            it.options = Some(refreshed(&st, o));
        }
    }
    let engine = locate_engine(&st)?;
    engine.require_ready()?;
    if req.output_dir.trim().is_empty() {
        return Err("Choose an output folder first.".into());
    }
    let naming = if req.naming == "original" { Naming::Original } else { Naming::Suffix(req.suffix.clone()) };
    let collision = match req.collision.as_str() {
        "fail" => Collision::Fail,
        "overwrite" => Collision::Overwrite,
        _ => Collision::Number,
    };
    let batch_cancel = Arc::new(AtomicBool::new(false));
    *st.batch_cancel.lock().unwrap() = batch_cancel.clone();
    let queue = Arc::new(Mutex::new(req.items.clone().into_iter().collect::<std::collections::VecDeque<_>>()));
    let workers = req.concurrency.clamp(1, 3);
    let temp_root = std::env::temp_dir();
    let app_dir = st.app_dir.clone();
    let store = st.store.clone();
    let printers: Vec<PrinterProfile> = {
        let mut v = presets::builtin();
        v.extend(store.load::<UserPresets>("presets.json", presets::PRESET_SCHEMA).value.profiles);
        v
    };
    let verapdf = {
        let sset: AppSettings = store.load("settings.json", SETTINGS_SCHEMA).value;
        let custom = (!sset.verapdf_path.trim().is_empty()).then(|| PathBuf::from(sset.verapdf_path.trim()));
        cindrix_core::validator::locate(&app_dir, custom.as_deref()).0
    };
    let req = Arc::new(req);
    for _ in 0..workers {
        let (queue, req, engine, app, store, printers, batch_cancel, verapdf, temp_root) =
            (queue.clone(), req.clone(), engine.clone(), app.clone(), store.clone(), printers.clone(), batch_cancel.clone(), verapdf.clone(), temp_root.clone());
        let jobs = app.state::<AppState>().jobs.lock().unwrap().clone();
        let _ = jobs;
        std::thread::spawn(move || loop {
            let item = { queue.lock().unwrap().pop_front() };
            let Some(item) = item else { break };
            let job_id = convert::new_job_id();
            let flag = Arc::new(AtomicBool::new(batch_cancel.load(Ordering::SeqCst)));
            app.state::<AppState>().jobs.lock().unwrap().insert(item.id.clone(), flag.clone());
            let printer = item.printer_id.as_deref().and_then(|id| printers.iter().find(|p| p.id == id).cloned());
            let spec = JobSpec {
                id: job_id.clone(),
                input: PathBuf::from(&item.path),
                output_dir: PathBuf::from(&req.output_dir),
                naming: if req.naming == "original" { Naming::Original } else { Naming::Suffix(req.suffix.clone()) },
                collision: match req.collision.as_str() {
                    "fail" => Collision::Fail,
                    "overwrite" => Collision::Overwrite,
                    _ => Collision::Number,
                },
                overwrite_approved: req.overwrite_approved,
                options: item.options.clone().unwrap_or_else(|| req.options.clone()),
                printer,
                verapdf: verapdf.clone(),
                temp_root: temp_root.clone(),
            };
            let item_id = item.id.clone();
            // a canceled batch skips the remaining items quickly
            let cancel_both = {
                let f = flag.clone();
                let b = batch_cancel.clone();
                let watcher_done = Arc::new(AtomicBool::new(false));
                let wd = watcher_done.clone();
                let f2 = f.clone();
                std::thread::spawn(move || {
                    while !wd.load(Ordering::SeqCst) {
                        if b.load(Ordering::SeqCst) {
                            f2.store(true, Ordering::SeqCst);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                });
                (f, watcher_done)
            };
            let report = {
                let app2 = app.clone();
                let jid = job_id.clone();
                let iid = item_id.clone();
                convert::run_job(&engine, &spec, &cancel_both.0, &mut |p| {
                    selftest_log(&format!("progress {} {} {}/{}", iid, p.phase, p.page, p.total));
                    let _ = app2.emit("job-progress", ProgressEvent { item_id: iid.clone(), job_id: jid.clone(), phase: p.phase, page: p.page, total: p.total, message: p.message });
                })
            };
            cancel_both.1.store(true, Ordering::SeqCst);
            app.state::<AppState>().jobs.lock().unwrap().remove(&item_id);
            let _ = store.save_report(&report);
            let _ = store.add_history(HistoryEntry {
                id: report.job_id.clone(),
                started_at: report.started_at.clone(),
                source_path: report.source_path.clone(),
                output_path: report.output_path.clone(),
                status: report.status,
                readiness: report.readiness,
                standard: report.options.standard.label().into(),
                elapsed_ms: report.elapsed_ms,
                source_size: report.source_size,
                output_size: report.output_size,
                message: report.status_reason.clone(),
            });
            use cindrix_core::types::CheckStatus as C;
            let all: Vec<&CheckResult> = report.source_checks.iter().chain(report.output_checks.iter()).collect();
            let _ = app.emit(
                "job-done",
                JobDone {
                    item_id,
                    job_id: report.job_id.clone(),
                    status: report.status,
                    readiness: report.readiness,
                    message: report.status_reason.clone(),
                    output_path: report.output_path.clone(),
                    output_size: report.output_size,
                    elapsed_ms: report.elapsed_ms,
                    marked_unverified: report.marked_unverified,
                    pass: all.iter().filter(|c| c.status == C::Pass).count(),
                    fail: all.iter().filter(|c| c.status == C::Fail).count(),
                    warn: all.iter().filter(|c| c.status == C::Warning).count(),
                    unknown: all.iter().filter(|c| c.status == C::CannotVerify).count(),
                },
            );
        });
    }
    let _ = (naming, collision);
    Ok(())
}

#[tauri::command]
fn cancel_item(st: State<AppState>, item_id: String) {
    if let Some(f) = st.jobs.lock().unwrap().get(&item_id) {
        f.store(true, Ordering::SeqCst);
    }
}

#[tauri::command]
fn cancel_all(st: State<AppState>) {
    st.batch_cancel.lock().unwrap().store(true, Ordering::SeqCst);
    for f in st.jobs.lock().unwrap().values() {
        f.store(true, Ordering::SeqCst);
    }
}

// ---- reports / history -------------------------------------------------

#[tauri::command]
fn history_list(st: State<AppState>) -> Vec<HistoryEntry> {
    st.store.load::<History>("history.json", 1).value.entries
}

#[tauri::command]
fn history_clear(st: State<AppState>) -> Result<(), String> {
    st.store.clear_history()
}

#[tauri::command]
fn get_report(st: State<AppState>, job_id: String) -> Result<ConversionReport, String> {
    if !job_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Invalid report id".into());
    }
    let p = st.store.path("reports").join(format!("{job_id}.json"));
    serde_json::from_slice(&std::fs::read(&p).map_err(|_| "Report not found (history was cleared?)".to_string())?).map_err(s)
}

#[tauri::command]
fn export_report(st: State<AppState>, job_id: String, format: String, path: String) -> Result<(), String> {
    let r = get_report(st, job_id)?;
    let data = match format.as_str() {
        "md" => r.to_markdown().into_bytes(),
        "pdf" => r.to_pdf(),
        _ => serde_json::to_vec_pretty(&r).map_err(s)?,
    };
    std::fs::write(path, data).map_err(s)
}

/// Export the source preflight report (the same renderer as the conversion report). `format`: md | pdf | json.
#[tauri::command]
fn export_preflight_report(report: cindrix_core::reportdoc::PreflightReport, format: String, path: String) -> Result<(), String> {
    let data = match format.as_str() {
        "md" => report.to_markdown().into_bytes(),
        "pdf" => report.to_pdf(),
        _ => serde_json::to_vec_pretty(&report).map_err(s)?,
    };
    std::fs::write(path, data).map_err(s)
}

/// The preflight report's sections, exactly as exported (shown in the application first).
#[tauri::command]
fn preflight_report_view(report: cindrix_core::reportdoc::PreflightReport) -> Vec<(String, Vec<String>)> {
    report.sections()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReportView {
    verdict: cindrix_core::reportdoc::Verdict,
    sections: Vec<(String, Vec<String>)>,
}

/// The report's verdict and its ten sections, exactly as exported to Markdown and PDF.
#[tauri::command]
fn report_view(st: State<AppState>, job_id: String) -> Result<ReportView, String> {
    let r = get_report(st, job_id)?;
    Ok(ReportView { verdict: r.verdict(), sections: r.sections() })
}

fn spawn_detached(mut c: std::process::Command) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c.spawn().map(|_| ()).map_err(s)
}

/// Open a file with the default application or reveal it in the file manager.
/// Paths come from conversion results or user selections; no shell is involved.
/// Reveal selects the exact file in its own folder (Windows `explorer.exe /select,"<path>"`; the quoted
/// argument must be passed raw, otherwise paths with spaces make Explorer fall back to another folder).
#[tauri::command]
fn open_path(path: String, reveal: bool) -> Result<(), String> {
    let p = PathBuf::from(cindrix_core::naming::windows_display_path(&path));
    let p = if cfg!(windows) { p } else { PathBuf::from(&path) };
    if !p.exists() {
        // moved or deleted: open the nearest existing folder so the user can look, and say what happened
        if reveal {
            let mut anc = p.parent();
            while let Some(a) = anc {
                if a.is_dir() {
                    let _ = open_dir_plain(a);
                    return Err(format!("The file no longer exists at {}. Opened the nearest existing folder instead.", p.display()));
                }
                anc = a.parent();
            }
        }
        return Err("The file or folder no longer exists.".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if reveal && p.is_file() {
            // The shell API selects the exact item; `explorer.exe /select,` was observed (probe workflow on a
            // Windows runner) to open the folder without selecting anything. Fall back to it only if the API fails.
            if reveal_with_shell_api(&p).is_ok() {
                return Ok(());
            }
            let mut c = std::process::Command::new("explorer.exe");
            c.raw_arg(cindrix_core::naming::explorer_select_arg(&p.display().to_string()));
            // explorer returns exit code 1 even on success; do not wait
            return spawn_detached(c);
        }
        let mut c = std::process::Command::new("explorer.exe");
        c.arg(&p);
        spawn_detached(c)
    }
    #[cfg(not(windows))]
    {
        let target = if reveal && p.is_file() { p.parent().map(|x| x.to_path_buf()).unwrap_or(p.clone()) } else { p.clone() };
        open_dir_plain(&target)
    }
}

/// Windows: open the file's folder with the file selected (`SHOpenFolderAndSelectItems`), on a short-lived
/// apartment-threaded thread. Plain FFI to system DLLs; no extra crate.
#[cfg(windows)]
fn reveal_with_shell_api(path: &Path) -> Result<(), String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHParseDisplayName(name: *const u16, bind: *mut c_void, pidl: *mut *mut c_void, attrs: u32, out_attrs: *mut u32) -> i32;
        fn SHOpenFolderAndSelectItems(folder: *const c_void, count: u32, items: *const *const c_void, flags: u32) -> i32;
        fn ILFree(pidl: *mut c_void);
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    // The apartment thread stays alive for a few seconds after the call: Explorer finishes the selection
    // asynchronously and a caller that exits at once can lose it.
    std::thread::spawn(move || {
        // SAFETY: documented shell calls with a NUL-terminated UTF-16 path; the PIDL is freed after use.
        let r = unsafe {
            CoInitializeEx(std::ptr::null_mut(), 2); // COINIT_APARTMENTTHREADED (S_FALSE if already initialised is fine)
            let mut pidl: *mut c_void = std::ptr::null_mut();
            let mut attrs = 0u32;
            let hr = SHParseDisplayName(wide.as_ptr(), std::ptr::null_mut(), &mut pidl, 0, &mut attrs);
            if hr != 0 || pidl.is_null() {
                Err(format!("SHParseDisplayName failed (0x{:08x})", hr as u32))
            } else {
                let hr = SHOpenFolderAndSelectItems(pidl, 0, std::ptr::null(), 0);
                ILFree(pidl);
                if hr != 0 { Err(format!("SHOpenFolderAndSelectItems failed (0x{:08x})", hr as u32)) } else { Ok(()) }
            }
        };
        let _ = tx.send(r);
        std::thread::sleep(std::time::Duration::from_secs(6));
    });
    rx.recv().map_err(|_| "shell thread ended unexpectedly".to_string())?
}

fn open_dir_plain(target: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let mut c = std::process::Command::new("explorer.exe");
        c.arg(target);
        spawn_detached(c)
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        let mut c = std::process::Command::new(opener);
        c.arg(target);
        spawn_detached(c)
    }
}

/// Window state for startup verification (A01).
#[tauri::command]
fn window_info(w: tauri::WebviewWindow) -> Result<serde_json::Value, String> {
    let pos = w.outer_position().map_err(s)?;
    let size = w.outer_size().map_err(s)?;
    let mon = w.current_monitor().map_err(s)?;
    let (mw, mh) = mon.as_ref().map(|m| (m.size().width, m.size().height)).unwrap_or((0, 0));
    Ok(serde_json::json!({
        "maximized": w.is_maximized().map_err(s)?,
        "minimized": w.is_minimized().map_err(s)?,
        "visible": w.is_visible().map_err(s)?,
        "x": pos.x, "y": pos.y, "width": size.width, "height": size.height,
        "monitorWidth": mw, "monitorHeight": mh,
        "scale": w.scale_factor().map_err(s)?,
    }))
}

#[tauri::command]
fn file_sha256(path: String) -> Result<String, String> {
    icc::sha256_file(Path::new(&path))
}

#[tauri::command]
fn write_selftest_result(path: String, contents: String) -> Result<(), String> {
    // Only used by the scripted self-test when CINDRIX_SELFTEST is set.
    if std::env::var_os("CINDRIX_SELFTEST").is_none() {
        return Err("self-test not enabled".into());
    }
    std::fs::write(path, contents).map_err(s)
}

#[tauri::command]
fn validate_options(st: State<AppState>, options: ConversionOptions, printer_id: Option<String>) -> Vec<cindrix_core::options::Conflict> {
    let mut v = options.validate();
    // the profile's own limits are part of the configuration (a standard the profile does not accept can never convert)
    if let Some(p) = printer_id.as_deref().and_then(|id| find_printer(&st, id)) {
        v.extend(p.incompatibilities(&options));
    }
    v
}

/// Options implied by a printer profile (ICC choice, strictness and naming stay with the user).
#[tauri::command]
fn apply_preset(st: State<AppState>, options: ConversionOptions, id: String) -> Result<ConversionOptions, String> {
    let p = find_printer(&st, &id).ok_or("Unknown printer profile")?;
    let mut o = options;
    p.apply_to(&mut o);
    Ok(o)
}

/// Settings that differ from the selected profile (shown as "modified"; restoring re-applies the profile).
#[tauri::command]
fn profile_deviations(st: State<AppState>, options: ConversionOptions, id: String) -> Result<Vec<cindrix_core::presets::Deviation>, String> {
    let p = find_printer(&st, &id).ok_or("Unknown printer profile")?;
    Ok(p.deviations(&options))
}

/// Default save target for a report: `<dir>/<Doc>_<Scope>.<ext>`, numbered (2), (3)... if that name is taken, so an existing
/// report is never the silent default target. `kind`: sourcePreflight | conversionReport | outputPreflight | diagnostics.
#[tauri::command]
fn report_default_path(kind: String, doc: String, ext: String, dir: String) -> Result<String, String> {
    use cindrix_core::naming::{first_free, report_file_name, ReportKind};
    let k = match kind.as_str() {
        "sourcePreflight" => ReportKind::SourcePreflight,
        "conversionReport" => ReportKind::ConversionReport,
        "outputPreflight" => ReportKind::OutputPreflight,
        "diagnostics" => ReportKind::Diagnostics,
        _ => return Err("unknown report kind".into()),
    };
    let name = report_file_name(k, &doc, &ext);
    let d = PathBuf::from(&dir);
    if dir.trim().is_empty() || !d.is_dir() {
        return Ok(name);
    }
    Ok(d.join(first_free(&d, &name)).display().to_string())
}

/// Write text chosen through a native "save as" dialog (reports, exported diagnostics).
#[tauri::command]
fn save_text(path: String, contents: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if p.extension().is_none_or(|e| !["json", "md", "txt", "csv"].contains(&e.to_string_lossy().to_lowercase().as_str())) {
        return Err("Only .json, .md, .txt and .csv files can be written here.".into());
    }
    std::fs::write(p, contents).map_err(s)
}

#[tauri::command]
fn exit_app(app: AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| PathBuf::from("."));
    let data_dir = std::env::var_os("CINDRIX_DATA_DIR").map(PathBuf::from).unwrap_or_else(|| pick_data_dir(&app_dir));
    selftest_log(&format!("run: app_dir={} data_dir={}", app_dir.display(), data_dir.display()));
    let store = Store::open(&data_dir).expect("cannot open data folder");
    // sweep stale temp artefacts from a previous crash (only our own marker names)
    sweep_stale_temp();
    let state = AppState {
        app_dir,
        store,
        data_warnings: Mutex::new(vec![]),
        jobs: Mutex::new(HashMap::new()),
        batch_cancel: Mutex::new(Arc::new(AtomicBool::new(false))),
        inspect_cache: Mutex::new(HashMap::new()),
        icc_sync: Mutex::new(Default::default()),
    };
    resync_icc(&state);
    // validate persisted files early so recovery warnings reach the UI
    {
        let mut w = state.data_warnings.lock().unwrap();
        if let Some(x) = state.store.load::<AppSettings>("settings.json", SETTINGS_SCHEMA).warning {
            w.push(x);
        }
        if let Some(x) = state.store.load::<History>("history.json", 1).warning {
            w.push(x);
        }
        if let Some(x) = state.store.load::<IccLibrary>("icc.json", 1).warning {
            w.push(x);
        }
        if let Some(x) = state.store.load::<UserPresets>("presets.json", presets::PRESET_SCHEMA).warning {
            w.push(x);
        }
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .setup(|app| {
            use tauri::Manager;
            if let Some(w) = app.get_webview_window("main") {
                // always start visible and maximized on the current monitor's work area
                let _ = w.unminimize();
                let _ = w.maximize();
                let _ = w.show();
                let _ = w.set_focus();
            }
            Ok(())
        })
        .on_page_load(|w, payload| {
            selftest_log(&format!("page_load {:?} {}", payload.event(), payload.url()));
            let _ = w;
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            engine_status,
            license_text,
            get_settings,
            save_settings,
            list_presets,
            save_preset,
            delete_preset,
            export_preset,
            import_preset,
            icc_list,
            icc_bundle_report,
            quality_presets,
            diagnostics,
            export_diagnostics,
            backup_data,
            restore_preview,
            restore_data,
            reset_settings,
            portable_check,
            portable_fix,
            validator_status,
            list_recipes,
            save_recipe,
            delete_recipe,
            set_default_recipe,
            export_recipe,
            import_recipe,
            profile_requirements,
            ink_heatmap,
            apply_quality,
            icc_candidates,
            icc_import,
            icc_remove,
            icc_inspect,
            icc_scan_system,
            inspect_inputs,
            add_folder,
            preflight,
            page_geometry,
            render_preview,
            profile_deviations,
            start_batch,
            cancel_item,
            cancel_all,
            history_list,
            history_clear,
            get_report,
            export_report,
            export_preflight_report,
            preflight_report_view,
            report_view,
            open_path,
            file_sha256,
            write_selftest_result,
            validate_options,
            apply_preset,
            save_text,
            report_default_path,
            exit_app,
            window_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Cindrix Converter");
}

/// Diagnostic breadcrumbs for the scripted self-test only (no effect unless CINDRIX_SELFTEST is set).
fn selftest_log(line: &str) {
    use std::io::Write;
    let Ok(spec) = std::env::var("CINDRIX_SELFTEST") else { return };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&spec) else { return };
    let Some(res) = v.get("result").and_then(|r| r.as_str()) else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(format!("{res}.log")) {
        let _ = writeln!(f, "{line}");
    }
}

fn sweep_stale_temp() {
    // job folders are named cindrix-<id> in the system temp dir; remove ones older than a day
    let tmp = std::env::temp_dir();
    if let Ok(rd) = std::fs::read_dir(&tmp) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("cindrix-") && e.path().is_dir() {
                let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 86_400);
                if old {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
    }
}
