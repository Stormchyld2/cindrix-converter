<script lang="ts">
  import NumField from "../components/NumField.svelte";
  import { api, pickFile } from "../lib/api";
  import { app, refreshIcc, scheduleSave, toast, errText } from "../lib/state.svelte";
  import type { IccInfo, IccRef, SystemProfile } from "../lib/types";
  import { bytes } from "../lib/format";
  const o = $derived(app.settings!.options);
  let sys = $state<SystemProfile[] | null>(null);
  let detail = $state<IccInfo | null>(null);
  let detailRef = $state<IccRef | null>(null);
  let filter = $state<"all" | "rgb" | "gray" | "cmyk" | "bundled" | "imported">("all");
  const shown = $derived(app.icc.filter((p) => filter === "all" || (filter === "rgb" && p.components === 3) || (filter === "gray" && p.components === 1) || (filter === "cmyk" && p.components === 4) || (filter === "bundled" && p.meta?.origin === "bundled") || (filter === "imported" && p.meta?.origin !== "bundled")));
  async function imp(path?: string) {
    const f = path ?? (await pickFile("ICC profile", ["icc", "icm"]));
    if (!f) return;
    try { const r = await api.iccImport(f, path ? "system" : undefined); await refreshIcc(); toast("info", `Imported: ${r.description}`); } catch (e) { toast("error", errText(e)); }
  }
  async function rm(sha: string) {
    try { await api.iccRemove(sha); if (o.icc?.sha256 === sha) { o.icc = null; scheduleSave(); } await refreshIcc(); } catch (e) { toast("error", errText(e)); }
  }
  async function show(p: IccRef) { try { detailRef = p; detail = await api.iccInspect(p.path); } catch (e) { toast("error", errText(e)); } }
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
      <div class="row check"><label><input type="checkbox" bind:checked={o.checkBlackText} onchange={scheduleSave} /> Check small black text is K-only (below</label><NumField bind:value={o.smallTextPt} min={1} max={72} step={0.5} integer={false} emptyAs={9} width={70} label="Small text size (pt)" oncommit={scheduleSave} /><span class="hint">pt)</span></div>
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
    <div class="card"><h4>Profile library <span class="hint">{app.icc.length} profiles</span></h4>
      <div class="tools" style="border:none;padding:0 0 8px"><button onclick={() => imp()}>Import profile…</button><button onclick={scan}>Scan system profiles</button>
        <select style="width:auto" bind:value={filter} aria-label="Filter profiles"><option value="all">All</option><option value="rgb">RGB</option><option value="gray">Gray</option><option value="cmyk">CMYK</option><option value="bundled">Bundled</option><option value="imported">Imported / system</option></select></div>
      {#if app.iccReport && (app.iccReport.missing.length || app.iccReport.rejected.length)}
        <div class="note warn">{#each app.iccReport.rejected as r}<div>⚠ {r}</div>{/each}{#each app.iccReport.missing as m}<div>Not available: {m}</div>{/each}</div>{/if}
      <table data-testid="icc-library"><thead><tr><th>Profile</th><th>Space · class</th><th>Origin</th><th>Used for</th><th></th></tr></thead><tbody>
        {#each shown as p (p.sha256)}<tr><td title={p.path}><b>{p.meta?.name || p.description}</b><div class="hint">{p.description}{p.meta?.version ? ` · ICC v${p.meta.version}` : ""}</div></td>
          <td>{p.colorSpace} ({p.components}) · {p.meta?.class || "?"}</td>
          <td><span class="chip {p.meta?.origin === 'bundled' ? 'pass' : 'cannotVerify'}">{p.meta?.origin || "imported"}</span></td>
          <td class="hint">{p.meta?.printingCondition ?? ""}{p.meta?.printingCondition ? " · " : ""}{p.meta?.intendedUse ?? ""}</td>
          <td style="white-space:nowrap"><button class="link" onclick={() => show(p)}>Details</button> <button class="link" onclick={() => use(p.sha256)}>Use</button>
            {#if p.meta?.origin !== "bundled"}<button class="link" onclick={() => rm(p.sha256)}>Remove</button>{:else}<span class="hint" title="Bundled profiles are part of the application and cannot be removed">🔒</span>{/if}</td></tr>
        {:else}<tr><td colspan="5" class="hint">No profiles match.</td></tr>{/each}
      </tbody></table>
    </div>
  </div>
  {#if app.iccReport?.notBundled?.length}<div class="card"><h4>Profiles that are NOT bundled (licence restriction)</h4>
    {#each app.iccReport.notBundled as n}<div style="margin-bottom:8px"><b>{n.name}</b> <span class="hint">{n.printingCondition}</span>
      <div class="hint">{n.reason}</div><div class="hint">Alternative: {n.alternative}</div><div class="hint">Download (your own copy): {n.download} · Licence source: {n.source}</div></div>{/each}</div>{/if}
  {#if sys}<div class="card"><h4>System profiles found (read-only; import to use)</h4>
    <table><tbody>{#each sys as p}<tr><td class="mono">{p.path}</td><td>{p.info ? `${p.info.description} · ${p.info.colorSpace}` : p.error}</td><td>{#if p.info}<button class="link" onclick={() => imp(p.path)}>Import</button>{/if}</td></tr>{:else}<tr><td class="hint">None found.</td></tr>{/each}</tbody></table></div>{/if}
  {#if detail}<div class="card"><h4>{detail.description} <button class="link" onclick={() => (detail = null)}>close</button></h4>
    {#if detailRef?.meta}<div class="hint">Origin: {detailRef.meta.origin} · Source: {detailRef.meta.source || "n/a"} · Licence: {detailRef.meta.license || "n/a"}{detailRef.meta.essential ? " · essential (cannot be removed)" : ""}</div>{/if}
    <div class="mono">v{detail.version} · class {detail.class} · {detail.colorSpace} → PCS {detail.pcs} · {bytes(detail.size)} · {detail.tagCount} tags<br />SHA-256 {detail.sha256}</div>
    {#each detail.warnings as w}<div class="err">⚠ {w}</div>{/each}</div>{/if}
</div>
