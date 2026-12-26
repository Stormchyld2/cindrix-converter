<script lang="ts">
  import { api, pickFile, pickFolder } from "../lib/api";
  import { app, refreshEngine, scheduleSave, toast, errText } from "../lib/state.svelte";
  const s = $derived(app.settings!);
  const e = $derived(app.engine);
  let lic = $state("");
  async function showLic() { try { lic = await api.licenseText(); } catch (x) { toast("error", errText(x)); } }
  async function gsPath() { const f = await pickFolder(); if (f) { s.gsCustomPath = f; scheduleSave(); setTimeout(refreshEngine, 700); } }
  async function vera() { const f = await pickFile("veraPDF", ["bat", "exe", "sh", ""]); if (f) { s.verapdfPath = f; scheduleSave(); } }
</script>
<div class="page">
  <div class="grid2">
    <div class="card" data-testid="engine-card"><h4>Ghostscript engine</h4>
      {#if e?.ok && e.engine}
        <div>Version <b>{e.engine.version}</b> {e.engine.tested ? "(tested version)" : "(untested version)"} · origin: {e.engine.origin}</div>
        <div class="mono">{e.engine.exe}</div>
        <div class="hint">Required devices: {e.engine.devices.join(", ")} {e.engine.missingDevices.length ? "· MISSING: " + e.engine.missingDevices.join(", ") : "· all present"}</div>
      {:else}<div class="err">{e?.error}</div>{/if}
      <p class="hint">Ghostscript is bundled inside the portable app folder (<span class="mono">ghostscript/</span>) and located relative to the executable. No installation, registry entries or PATH settings are used. Ghostscript is licensed under the GNU AGPL v3 by Artifex Software.</p>
      <div class="row"><label for="gsp">Custom engine folder</label><input id="gsp" type="text" bind:value={s.gsCustomPath} onchange={() => { scheduleSave(); setTimeout(refreshEngine, 700); }} placeholder="(optional – leave empty to use the bundled engine)" /><button onclick={gsPath}>…</button></div>
      <button onclick={showLic} disabled={!e?.licenseTextAvailable}>View Ghostscript license</button>
      {#if lic}<pre>{lic}</pre>{/if}
    </div>
    <div class="card"><h4>Processing</h4>
      <div class="row"><label for="cc">Parallel files</label><select id="cc" bind:value={s.concurrency} onchange={scheduleSave}><option value={1}>1 (lowest memory)</option><option value={2}>2</option><option value={3}>3</option></select></div>
      <div class="row"><label for="vp">veraPDF (optional)</label><input id="vp" type="text" bind:value={s.verapdfPath} onchange={scheduleSave} placeholder="Path to a veraPDF executable for independent PDF/A validation" /><button onclick={vera}>…</button></div>
      <p class="hint">No free validator for PDF/X is bundled; PDF/X output is reported “Unverified” unless you validate it independently (e.g. with Acrobat Preflight or your printer's checker). Settings are saved automatically.</p>
    </div>
  </div>
  <div class="card"><h4>About</h4>
    <table><tbody>
      <tr><td>Application</td><td>Cindrix Converter {app.info?.version} · personal use only</td></tr>
      <tr><td>Platform</td><td>{app.info?.platform}</td></tr>
      <tr><td>WebView</td><td>{app.info?.webview}</td></tr>
      <tr><td>Application folder</td><td class="mono">{app.info?.appDir}</td></tr>
      <tr><td>Data folder (JSON files, reports, ICC library)</td><td class="mono">{app.info?.dataDir}</td></tr>
      <tr><td>Privacy</td><td>Fully offline. No accounts, telemetry, updates checks or cloud services. Source PDFs are never modified.</td></tr>
    </tbody></table>
    <div class="tools" style="border:none;padding:8px 0 0"><button onclick={() => app.info && api.openPath(app.info.dataDir, false)}>Open data folder</button></div>
  </div>
</div>
