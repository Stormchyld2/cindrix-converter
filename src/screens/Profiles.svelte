<script lang="ts">
  import { api, pickFile, saveAs } from "../lib/api";
  import { app, refreshPresets, scheduleSave, setPrinter, toast, errText } from "../lib/state.svelte";
  import type { PrinterProfile } from "../lib/types";
  import { standardLabel } from "../lib/format";
  let selId = $state(app.settings!.printerId);
  const p = $derived(app.presets.find((x) => x.id === selId) ?? app.presets[0]);
  let draft = $state<PrinterProfile | null>(null);
  const num = (v: number | null) => (v == null ? "none" : String(v));
  async function dup() {
    if (!p) return;
    const c: PrinterProfile = { ...JSON.parse(JSON.stringify(p)), id: `user-${Date.now()}`, name: `${p.name} (copy)`, builtin: false };
    try { await api.savePreset(c); await refreshPresets(); selId = c.id; draft = c; } catch (e) { toast("error", errText(e)); }
  }
  async function saveDraft() {
    if (!draft) return;
    try { await api.savePreset($state.snapshot(draft) as PrinterProfile); await refreshPresets(); draft = null; toast("info", "Profile saved."); } catch (e) { toast("error", errText(e)); }
  }
  async function del() { if (p && !p.builtin) { try { await api.deletePreset(p.id); await refreshPresets(); selId = app.presets[0].id; } catch (e) { toast("error", errText(e)); } } }
  async function exp() { if (!p) return; const f = await saveAs(`${p.id}.json`, "json"); if (f) try { await api.exportPreset(p.id, f); toast("info", "Exported."); } catch (e) { toast("error", errText(e)); } }
  async function imp() { const f = await pickFile("Profile", ["json"]); if (f) try { const r = await api.importPreset(f); await refreshPresets(); selId = r.id; } catch (e) { toast("error", errText(e)); } }
  async function use() { if (p) { await setPrinter(p.id); toast("info", `Using ${p.name}`); } }
</script>
<div class="page" style="display:grid;grid-template-columns:320px 1fr;gap:12px">
  <div class="card" style="padding:0;overflow:auto">
    {#each app.presets as x}<button style="display:block;width:100%;text-align:left;border:none;border-radius:0;border-bottom:1px solid var(--line);background:{x.id === selId ? '#1b2740' : 'none'}" onclick={() => { selId = x.id; draft = null; }}>
      {x.name}<div class="hint">{x.builtin ? "built-in" : "yours"} · {x.printer}</div></button>{/each}
  </div>
  {#if p}
  <div>
    <div class="card"><h4>{p.name} {#if app.settings?.printerId === p.id}<span class="chip pass">active</span>{/if}</h4>
      <div class="tools" style="border:none;padding:0 0 8px"><button class="primary" onclick={use}>Use this profile</button><button onclick={dup}>Duplicate</button><button onclick={exp}>Export</button><button onclick={imp}>Import…</button><button class="danger" onclick={del} disabled={p.builtin}>Delete</button></div>
      {#if draft && draft.id === p.id}
        <div class="row"><span class="lbl">Name</span><input type="text" bind:value={draft.name} /></div>
        <div class="row"><span class="lbl">Bleed outer (in)</span><input type="number" step="0.001" bind:value={draft.bleedOuterIn} /></div>
        <div class="row"><span class="lbl">Min ppi colour</span><input type="number" bind:value={draft.minPpiColor} /></div>
        <div class="row"><span class="lbl">Max TAC (%)</span><input type="number" bind:value={draft.tacLimit} /></div>
        <div class="row"><span class="lbl">K-only text below (pt)</span><input type="number" bind:value={draft.smallTextKOnlyPt} /></div>
        <div class="row"><button class="primary" onclick={saveDraft}>Save</button><button onclick={() => (draft = null)}>Cancel</button></div>
      {:else}
        {#if !p.builtin}<button onclick={() => (draft = JSON.parse(JSON.stringify(p)))}>Edit</button>{/if}
        <table><tbody>
          <tr><td>Printer / product</td><td>{p.printer} · {p.product} · {p.colorKind}</td></tr>
          <tr><td>Standards</td><td>{p.allowedStandards.map((s) => standardLabel[s]).join(", ")} (recommended {standardLabel[p.recommendedStandard]})</td></tr>
          <tr><td>Colour modes</td><td>{p.allowedColorModes.join(", ")}{p.iccHint ? ` · profile: ${p.iccHint}` : ""}</td></tr>
          <tr><td>Bleed</td><td>outer {num(p.bleedOuterIn)} in · binding {num(p.bleedBindingIn)} in</td></tr>
          <tr><td>Image ppi</td><td>colour ≥{num(p.minPpiColor)} · gray ≥{num(p.minPpiGray)} · mono ≥{num(p.minPpiMono)} · max {num(p.maxPpi)}</td></tr>
          <tr><td>Ink / text</td><td>TAC {num(p.tacLimit)}% · K-only text ≤{num(p.smallTextKOnlyPt)} pt</td></tr>
          <tr><td>Rules</td><td>{[p.embedFonts && "embed fonts", p.flattenTransparency && "flatten transparency", p.forbidMarks && "no printer marks", p.forbidEncryption && "no encryption", p.forbidSpotColors && "no spot colours"].filter(Boolean).join(", ")}</td></tr>
        </tbody></table>
      {/if}
    </div>
    <div class="card"><h4>Sources</h4>{#each p.sources as s}<div>• {s.title} <span class="mono">{s.url}</span> — verified {s.verifiedOn}<div class="hint">{s.coverage}</div></div>{/each}
      {#each p.notes as n}<div class="hint">• {n}</div>{/each}
      {#if p.unautomatable.length}<h4 style="margin-top:10px">Cannot be checked automatically</h4>{#each p.unautomatable as n}<div class="hint">• {n}</div>{/each}{/if}
      <p class="hint">Printer requirements change. Confirm against your printer's current template before ordering.</p></div>
  </div>{/if}
</div>
