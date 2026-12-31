<script lang="ts">
  import { api, pickFile, pickFolder, saveAs, saveReportAs } from "../lib/api";
  import { app, loadAll, refreshEngine, scheduleSave, toast, errText } from "../lib/state.svelte";
  import type { PortableFinding, RestorePlan, ValidatorStatus } from "../lib/types";
  const s = $derived(app.settings!);
  const e = $derived(app.engine);
  let lic = $state("");
  let validator = $state<ValidatorStatus | null>(null);
  // the validator is probed asynchronously: until the first answer arrives it is "checking", never "not available" (CV-AT-023)
  let validatorChecking = $state(true);
  let findings = $state<PortableFinding[] | null>(null);
  let redact = $state(true);
  let backupDir = $state("");
  let plan = $state<RestorePlan | null>(null);
  let confirmRestore = $state(false);
  let resetWhich = $state<"" | "settings" | "recipes" | "printers" | "history">("");
  async function showLic() { try { lic = await api.licenseText(); } catch (x) { toast("error", errText(x)); } }
  async function gsPath() { const f = await pickFolder(); if (f) { s.gsCustomPath = f; scheduleSave(); setTimeout(refreshEngine, 700); } }
  async function vera() { const f = await pickFile("veraPDF", ["bat", "exe", "sh", ""]); if (f) { s.verapdfPath = f; scheduleSave(); setTimeout(refreshValidator, 700); } }
  async function refreshValidator() { validatorChecking = true; try { validator = await api.validatorStatus(); } catch { validator = null; } validatorChecking = false; }
  async function refreshPortable() { try { findings = await api.portableCheck(); } catch (x) { toast("error", errText(x)); } }
  $effect(() => { refreshValidator(); refreshPortable(); });

  const bundled = $derived(app.icc.filter((p) => p.meta?.origin === "bundled"));
  const imported = $derived(app.icc.filter((p) => p.meta?.origin !== "bundled"));

  async function exportDiag() {
    const f = await saveReportAs("diagnostics", "", "md", app.settings?.outputDir ?? "");
    if (!f) return;
    try { await api.exportDiagnostics(f, redact); toast("info", "Diagnostic report saved. It contains no PDF content or document names."); } catch (x) { toast("error", errText(x)); }
  }
  async function backup() {
    const d = await pickFolder();
    if (!d) return;
    try { const p = await api.backupData(d); toast("info", `Backup written to ${p}`, 12000); } catch (x) { toast("error", errText(x), 12000); }
  }
  async function chooseRestore() {
    const d = await pickFolder();
    if (!d) return;
    try { plan = await api.restorePreview(d); backupDir = d; confirmRestore = false; } catch (x) { plan = null; toast("error", errText(x), 12000); }
  }
  async function doRestore() {
    try {
      const r = await api.restoreData(backupDir, confirmRestore);
      toast("info", `Restored ${r.restored} file(s).${r.previousDataCopy ? ` The replaced data was kept in ${r.previousDataCopy}.` : ""}`, 15000);
      plan = null; confirmRestore = false;
      await loadAll();
    } catch (x) { toast("error", errText(x), 12000); }
  }
  async function doReset() {
    if (!resetWhich) return;
    try { const m = await api.resetSettings(resetWhich); toast("info", m.length ? "Reset. The previous file was kept in the backups folder inside the data folder." : "Nothing to reset.", 10000); resetWhich = ""; await loadAll(); } catch (x) { toast("error", errText(x)); }
  }
  async function fixPortable() {
    try { const d = await api.portableFix(); toast("info", d.length ? `Cleared ${d.length} stale setting(s).` : "Nothing to fix."); await loadAll(); await refreshPortable(); } catch (x) { toast("error", errText(x)); }
  }
</script>
<div class="page">
  <div class="grid2">
    <div class="card" data-testid="engine-card"><h4>Ghostscript engine</h4>
      {#if e?.ok && e.engine}
        <div>Version <b>{e.engine.version}</b> {e.engine.tested ? "(tested version)" : "(untested version)"} · origin: <b>{s.gsCustomPath.trim() ? "custom folder" : e.engine.origin}</b></div>
        <div class="mono">{e.engine.exe}</div>
        <details><summary class="hint">Capabilities: {e.engine.devices.length} required output devices {e.engine.missingDevices.length ? "· MISSING: " + e.engine.missingDevices.join(", ") : "· all present"}</summary>
          <div class="mono hint">{e.engine.devices.join(", ")}</div></details>
      {:else}<div class="err">{e?.error}</div>{/if}
      <p class="hint">Ghostscript is bundled inside the portable app folder (<span class="mono">ghostscript/</span>) and located relative to the executable. No installation, registry entries or PATH settings are used. Ghostscript is licensed under the GNU AGPL.</p>
      <div class="row"><label for="gsp">Custom engine folder</label><input id="gsp" type="text" bind:value={s.gsCustomPath} onchange={() => { scheduleSave(); setTimeout(refreshEngine, 700); }} placeholder="(optional – leave empty to use the bundled engine)" /><button onclick={gsPath}>…</button></div>
      <button onclick={showLic} disabled={!e?.licenseTextAvailable}>View Ghostscript license</button>
      {#if lic}<pre>{lic}</pre>{/if}
    </div>
    <div class="card"><h4>Processing and validation</h4>
      <div class="row"><label for="cc">Parallel files</label><select id="cc" bind:value={s.concurrency} onchange={scheduleSave}><option value={1}>1 (lowest memory)</option><option value={2}>2</option><option value={3}>3</option></select></div>
      <div class="row"><label for="vp">veraPDF override (optional)</label><input id="vp" type="text" bind:value={s.verapdfPath} onchange={() => { scheduleSave(); setTimeout(refreshValidator, 700); }} placeholder="Path to a veraPDF executable, or leave empty to use the bundled veraPDF in the validators folder" /><button onclick={vera}>…</button></div>
      <div data-testid="validator-status">
        {#if validatorChecking}<span class="chip cannotVerify" data-testid="validator-checking">checking…</span> Initialising the bundled validator (Java and veraPDF start-up can take a few seconds).
        {:else if validator?.available}<span class="chip pass">available</span> {validator.version} · {validator.origin === "bundled" ? "bundled with the app" : "your configured path"} · Java: {validator.java}
        {:else}<span class="chip cannotVerify">not available</span> {validator?.error ?? "No validator found in the validators folder or at the path above. PDF/A output is then reported as unverified, with this reason."}{/if}
      </div>
      <p class="hint">veraPDF validates PDF/A only. No free validator for PDF/X exists here: PDF/X output is reported “Unverified” unless you validate it independently (e.g. with Acrobat Preflight or your printer's checker). The portable build bundles veraPDF (MPL-2.0 option, unmodified) and an unmodified Java runtime in its validators folder, so PDF/A validation works offline without setup; the field above is only an override. Settings are saved automatically.</p>
    </div>
  </div>

  <div class="card" data-testid="library-inventory"><h4>Profile inventory</h4>
    <div>ICC profiles: <b>{app.icc.length}</b> ({bundled.length} bundled, {imported.length} imported) · printer profiles: <b>{app.presets.length}</b> ({app.presets.filter((p) => !p.builtin).length} yours) · recipes: <b>{app.recipes.length}</b> ({app.recipes.filter((r) => !r.builtin).length} yours)</div>
    <details><summary class="hint">ICC profiles</summary>
      <table><tbody>{#each app.icc as p}<tr><td>{p.meta?.name || p.description}</td><td>{p.colorSpace} · {p.meta?.class}</td><td>{p.meta?.origin}</td><td class="mono">{p.sha256.slice(0, 12)}…</td></tr>{/each}</tbody></table></details>
    {#if app.iccReport?.notBundled?.length}<details><summary class="hint">Not bundled for licensing reasons ({app.iccReport.notBundled.length})</summary>
      {#each app.iccReport.notBundled as n}<div class="hint">• {n.name}: {n.reason}</div>{/each}</details>{/if}
  </div>

  <div class="card"><h4>About this build</h4>
    <table><tbody>
      <tr><td>Application</td><td>Cindrix Converter {app.info?.version} · personal use only</td></tr>
      <tr><td>Build commit</td><td class="mono" data-testid="build-commit">{app.info?.buildCommit}</td></tr>
      <tr><td>Platform</td><td>{app.info?.platform}</td></tr>
      <tr><td>WebView</td><td>{app.info?.webview}</td></tr>
      <tr><td>Application folder</td><td class="mono">{app.info?.appDir}</td></tr>
      <tr><td>Data folder (JSON files, reports, ICC library)</td><td class="mono">{app.info?.dataDir} {app.info?.portableData ? "(portable: beside the application)" : "(NOT beside the application)"}</td></tr>
      <tr><td>Privacy</td><td>Fully offline. No accounts, telemetry, update checks or cloud services. Source PDFs are never modified.</td></tr>
    </tbody></table>
    <div class="tools" style="border:none;padding:8px 0 0">
      <button onclick={() => app.info && api.openPath(app.info.dataDir, false)}>Open data folder</button>
      <label class="hint"><input type="checkbox" bind:checked={redact} /> hide my user name in the report</label>
      <button data-testid="export-diagnostics" onclick={exportDiag}>Export diagnostic report…</button>
    </div>
  </div>

  <div class="card" data-testid="maintenance"><h4>Backup, restore and reset</h4>
    <p class="hint">A backup is a folder with your settings, recipes, printer profiles, ICC library, history and reports plus a checksum list. Restoring checks the checksums first, shows what it would replace, and replaces nothing until you confirm; the replaced data is kept.</p>
    <div class="tools" style="border:none;padding:0"><button data-testid="backup-now" onclick={backup}>Back up to a folder…</button><button data-testid="restore-choose" onclick={chooseRestore}>Restore from a backup folder…</button></div>
    {#if plan}
      <div class="note warn" data-testid="restore-plan">Backup from {plan.created} (app {plan.appVersion}), {plan.files} file(s).
        {#if plan.willOverwrite.length}<div>This would REPLACE {plan.willOverwrite.length} existing file(s): {plan.willOverwrite.join(", ")}.</div>
          <label><input type="checkbox" bind:checked={confirmRestore} /> Yes, replace them (the current versions are kept in the backups folder)</label>
        {:else}<div>Nothing existing would be replaced.</div>{/if}
        <div class="tools" style="border:none;padding:6px 0 0"><button class="primary" disabled={plan.willOverwrite.length > 0 && !confirmRestore} onclick={doRestore}>Restore</button><button onclick={() => (plan = null)}>Cancel</button></div></div>
    {/if}
    <h4 style="margin-top:12px">Reset to defaults</h4>
    <div class="row"><select aria-label="What to reset" bind:value={resetWhich}><option value="">Choose what to reset…</option><option value="settings">Settings (output folder, naming, conversion options)</option><option value="recipes">My recipes</option><option value="printers">My printer profiles</option><option value="history">History</option></select>
      <button class="danger" disabled={!resetWhich} onclick={doReset}>Reset</button></div>
    <p class="hint">The previous file is copied to the backups folder first. ICC profiles and documents are never touched by a reset.</p>
  </div>

  <div class="card" data-testid="portable-check"><h4>Portable folder check</h4>
    {#if findings === null}<span class="hint">Checking…</span>
    {:else if !findings.length}<span class="chip pass">ok</span> Paths and files match this computer.
    {:else}{#each findings as f}<div>• {f.message}</div>{/each}
      {#if findings.some((f) => f.fixable)}<button onclick={fixPortable}>Clear the stale paths</button>{/if}{/if}
    <button style="margin-top:6px" onclick={refreshPortable}>Check again</button>
  </div>
</div>
