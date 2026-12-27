<script lang="ts">
  import { api, pickFile } from "../lib/api";
  import { app, refreshIcc, scheduleSave, toast, errText } from "../lib/state.svelte";
  import type { IccInfo, SystemProfile } from "../lib/types";
  import { bytes } from "../lib/format";
  const o = $derived(app.settings!.options);
  let sys = $state<SystemProfile[] | null>(null);
  let detail = $state<IccInfo | null>(null);
  async function imp(path?: string) {
    const f = path ?? (await pickFile("ICC profile", ["icc", "icm"]));
    if (!f) return;
    try { const r = await api.iccImport(f); await refreshIcc(); toast("info", `Imported: ${r.description}`); } catch (e) { toast("error", errText(e)); }
  }
  async function rm(sha: string) {
    try { await api.iccRemove(sha); if (o.icc?.sha256 === sha) { o.icc = null; scheduleSave(); } await refreshIcc(); } catch (e) { toast("error", errText(e)); }
  }
  async function show(p: string) { try { detail = await api.iccInspect(p); } catch (e) { toast("error", errText(e)); } }
  async function scan() { try { sys = await api.iccScanSystem(); } catch (e) { toast("error", errText(e)); } }
  function use(sha: string) { const r = app.icc.find((x) => x.sha256 === sha); if (r) { o.icc = r; scheduleSave(); toast("info", `Using ${r.description}`); } }
</script>
<div class="page">
  <div class="grid2">
    <div class="card"><h4>Colour conversion</h4>
      <div class="row"><label for="ri">Rendering intent</label><select id="ri" bind:value={o.renderingIntent} onchange={scheduleSave}>
        <option value="perceptual">Perceptual</option><option value="relativeColorimetric">Relative colorimetric</option><option value="saturation">Saturation</option><option value="absoluteColorimetric">Absolute colorimetric</option></select></div>
      <div class="row check"><label><input type="checkbox" bind:checked={o.blackPointCompensation} onchange={scheduleSave} /> Black point compensation</label></div>
      <div class="row"><label for="bp">Black preservation</label><select id="bp" bind:value={o.blackPreservation} onchange={scheduleSave}>
        <option value="off">Off</option><option value="kOnly">Keep K-only black as K</option><option value="kPlane">Preserve K plane</option></select></div>
      <div class="row check"><label><input type="checkbox" bind:checked={o.checkBlackText} onchange={scheduleSave} /> Check small black text is K-only (below</label><input type="number" style="width:70px" bind:value={o.smallTextPt} onchange={scheduleSave} /><span class="hint">pt)</span></div>
      <h4 style="margin-top:12px">Assumed source profiles for untagged content</h4>
      {#each [["sourceRgbIcc", "RGB", 3], ["sourceGrayIcc", "Gray", 1], ["sourceCmykIcc", "CMYK", 4]] as [key, label, n]}
        <div class="row"><label for={key as string}>{label} (untagged)</label>
          <select id={key as string} value={(o as any)[key as string]?.sha256 ?? ""} onchange={(e) => { (o as any)[key as string] = app.icc.find((p) => p.sha256 === (e.target as HTMLSelectElement).value) ?? null; scheduleSave(); }}>
            <option value="">Engine default</option>
            {#each app.icc.filter((p) => p.components === n) as p}<option value={p.sha256}>{p.description}</option>{/each}
          </select></div>
      {/each}
      <p class="hint">Selected target profile: <b>{o.icc?.description ?? "none"}</b>. It is embedded as the output intent for PDF/X and PDF/A. Profiles are copied into the local library and identified by SHA-256; nothing is downloaded. Preview renders are RGB approximations, not colour proofs.</p>
    </div>
    <div class="card"><h4>Profile library</h4>
      <div class="tools" style="border:none;padding:0 0 8px"><button onclick={() => imp()}>Import profile…</button><button onclick={scan}>Scan system profiles</button></div>
      <table><thead><tr><th>Profile</th><th>Space</th><th></th></tr></thead><tbody>
        {#each app.icc as p (p.sha256)}<tr><td title={p.path}>{p.description}</td><td>{p.colorSpace} ({p.components})</td>
          <td style="white-space:nowrap"><button class="link" onclick={() => show(p.path)}>Details</button> <button class="link" onclick={() => use(p.sha256)}>Use</button> <button class="link" onclick={() => rm(p.sha256)}>Remove</button></td></tr>
        {:else}<tr><td colspan="3" class="hint">No profiles yet. Import a printer-supplied CMYK profile (e.g. the one named by your printer's template).</td></tr>{/each}
      </tbody></table>
    </div>
  </div>
  {#if sys}<div class="card"><h4>System profiles found (read-only; import to use)</h4>
    <table><tbody>{#each sys as p}<tr><td class="mono">{p.path}</td><td>{p.info ? `${p.info.description} · ${p.info.colorSpace}` : p.error}</td><td>{#if p.info}<button class="link" onclick={() => imp(p.path)}>Import</button>{/if}</td></tr>{:else}<tr><td class="hint">None found.</td></tr>{/each}</tbody></table></div>{/if}
  {#if detail}<div class="card"><h4>{detail.description} <button class="link" onclick={() => (detail = null)}>close</button></h4>
    <div class="mono">v{detail.version} · class {detail.class} · {detail.colorSpace} → PCS {detail.pcs} · {bytes(detail.size)} · {detail.tagCount} tags<br />SHA-256 {detail.sha256}</div>
    {#each detail.warnings as w}<div class="err">⚠ {w}</div>{/each}</div>{/if}
</div>
