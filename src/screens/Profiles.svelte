<script lang="ts">
  import { api, pickFile, saveAs } from "../lib/api";
  import { app, refreshPresets, scheduleSave, setPrinter, toast, errText } from "../lib/state.svelte";
  import type { PrinterProfile, Requirement, Standard } from "../lib/types";
  import { standardLabel } from "../lib/format";
  let selId = $state(app.settings!.printerId);
  const p = $derived(app.presets.find((x) => x.id === selId) ?? app.presets[0]);
  let draft = $state<PrinterProfile | null>(null);
  let reqs = $state<Requirement[]>([]);
  $effect(() => { const x = p; if (x) api.profileRequirements($state.snapshot(x) as PrinterProfile).then((r) => (reqs = r)).catch(() => (reqs = [])); });
  const levelText = { enforced: "Enforced: a violation fails the check", advisory: "Advisory: shown, never decides", manual: "Manual: confirm with the printer" } as const;
  const groups = $derived.by(() => {
    const m = new Map<string, PrinterProfile[]>();
    for (const x of app.presets) { const k = x.printer; (m.get(k) ?? m.set(k, []).get(k)!).push(x); }
    return [...m.entries()];
  });
  const allStd: Standard[] = ["pdf", "pdfX1a", "pdfX3", "pdfX4", "pdfA1b", "pdfA2b", "pdfA3b"];
  const toggleStd = (d: PrinterProfile, st: Standard) => { d.allowedStandards = d.allowedStandards.includes(st) ? d.allowedStandards.filter((x) => x !== st) : [...d.allowedStandards, st]; if (!d.allowedStandards.includes(d.recommendedStandard)) d.recommendedStandard = d.allowedStandards[0] ?? "pdf"; };
  const numOrNull = (e: Event) => { const v = (e.target as HTMLInputElement).value; return v === "" ? null : +v; };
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
    {#each groups as [printerName, list]}
      <div class="hint" style="padding:8px 10px 2px;font-weight:600">{printerName}</div>
      {#each list as x}<button style="display:block;width:100%;text-align:left;border:none;border-radius:0;border-bottom:1px solid var(--line);background:{x.id === selId ? '#1b2740' : 'none'}" onclick={() => { selId = x.id; draft = null; }}>
        {x.name}<div class="hint">{x.builtin ? "built-in" : "yours"} · {x.product === "any" ? "interior or cover" : x.product}{x.sources[0] ? ` · verified ${x.sources[0].verifiedOn}` : ""}</div></button>{/each}
    {/each}
  </div>
  {#if p}
  <div>
    <div class="card"><h4>{p.name} {#if app.settings?.printerId === p.id}<span class="chip pass">active</span>{/if}</h4>
      <div class="tools" style="border:none;padding:0 0 8px"><button class="primary" onclick={use}>Use this profile</button><button onclick={dup} title={p.builtin ? 'Built-in profiles are read-only: copy it to change values' : 'Copy this profile'}>{p.builtin ? 'Duplicate to edit' : 'Duplicate'}</button><button onclick={exp}>Export</button><button onclick={imp}>Import…</button><button class="danger" onclick={del} disabled={p.builtin}>Delete</button></div>
      {#if draft && draft.id === p.id}
        <div class="row"><span class="lbl">Name</span><input type="text" bind:value={draft.name} /></div>
        <div class="row"><span class="lbl">Allowed standards</span>{#each allStd as st}<label class="hint"><input type="checkbox" checked={draft.allowedStandards.includes(st)} onchange={() => toggleStd(draft!, st)} /> {standardLabel[st]}</label> {/each}</div>
        <div class="row"><span class="lbl">Recommended</span><select bind:value={draft.recommendedStandard}>{#each draft.allowedStandards as st}<option value={st}>{standardLabel[st]}</option>{/each}</select></div>
        <div class="row"><span class="lbl">Printing condition / ICC hint</span><input type="text" value={draft.iccHint ?? ""} oninput={(e) => (draft!.iccHint = (e.target as HTMLInputElement).value || null)} /></div>
        <div class="row"><span class="lbl">Bleed outer (in)</span><input type="number" step="0.001" value={draft.bleedOuterIn ?? ""} oninput={(e) => (draft!.bleedOuterIn = numOrNull(e))} /></div>
        <div class="row"><span class="lbl">Bleed binding (in)</span><input type="number" step="0.001" value={draft.bleedBindingIn ?? ""} oninput={(e) => (draft!.bleedBindingIn = numOrNull(e))} /></div>
        <div class="row"><span class="lbl">Trim size (in)</span><input type="number" step="0.001" style="width:90px" value={draft.trimSizeIn?.[0] ?? ""} oninput={(e) => { const v = numOrNull(e); draft!.trimSizeIn = v == null ? null : [v, draft!.trimSizeIn?.[1] ?? v]; }} /> ×
          <input type="number" step="0.001" style="width:90px" value={draft.trimSizeIn?.[1] ?? ""} oninput={(e) => { const v = numOrNull(e); draft!.trimSizeIn = v == null ? null : [draft!.trimSizeIn?.[0] ?? v, v]; }} /></div>
        <div class="row"><span class="lbl">Min ppi colour / gray / mono</span>
          <input type="number" style="width:80px" value={draft.minPpiColor ?? ""} oninput={(e) => (draft!.minPpiColor = numOrNull(e))} />
          <input type="number" style="width:80px" value={draft.minPpiGray ?? ""} oninput={(e) => (draft!.minPpiGray = numOrNull(e))} />
          <input type="number" style="width:80px" value={draft.minPpiMono ?? ""} oninput={(e) => (draft!.minPpiMono = numOrNull(e))} /></div>
        <div class="row"><span class="lbl">Max ppi</span><input type="number" value={draft.maxPpi ?? ""} oninput={(e) => (draft!.maxPpi = numOrNull(e))} /></div>
        <div class="row"><span class="lbl">Max TAC (%)</span><input type="number" value={draft.tacLimit ?? ""} oninput={(e) => (draft!.tacLimit = numOrNull(e))} /></div>
        <div class="row"><span class="lbl">K-only text up to (pt)</span><input type="number" value={draft.smallTextKOnlyPt ?? ""} oninput={(e) => (draft!.smallTextKOnlyPt = numOrNull(e))} /></div>
        <div class="row"><span class="lbl">Rules</span>
          <label class="hint"><input type="checkbox" bind:checked={draft.embedFonts} /> embed fonts</label>
          <label class="hint"><input type="checkbox" bind:checked={draft.flattenTransparency} /> flatten transparency</label>
          <label class="hint"><input type="checkbox" bind:checked={draft.forbidEncryption} /> no encryption</label>
          <label class="hint"><input type="checkbox" bind:checked={draft.forbidSpotColors} /> no spot colours</label>
          <label class="hint"><input type="checkbox" bind:checked={draft.forbidMarks} /> no printer marks</label></div>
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
    <div class="card" data-testid="requirements"><h4>Requirements</h4>
      <div class="hint">{levelText.enforced} · {levelText.advisory} · {levelText.manual}.</div>
      <table><tbody>
        {#each reqs as r}<tr><td>{r.label}</td><td>{r.value}</td><td><span class="chip {r.level === 'enforced' ? 'pass' : r.level === 'advisory' ? 'warn' : 'cannotVerify'}">{r.level}</span></td></tr>{/each}
      </tbody></table>
      <div class="hint">{p.builtin ? `Source: ${p.sources[0] ? `${p.sources[0].title}, read ${p.sources[0].verifiedOn}` : "generic profile (no printer document)"}.` : "Source: your own definition."} Printers change their requirements; built-in values are snapshots of the published guides, not approvals.</div></div>
    <div class="card"><h4>Sources</h4>{#each p.sources as s}<div>• {s.title} <span class="mono">{s.url}</span> — verified {s.verifiedOn}<div class="hint">{s.coverage}</div></div>{/each}
      {#each p.notes as n}<div class="hint">• {n}</div>{/each}
      {#if p.unautomatable.length}<h4 style="margin-top:10px">Cannot be checked automatically</h4>{#each p.unautomatable as n}<div class="hint">• {n}</div>{/each}{/if}
      <p class="hint">Printer requirements change. Confirm against your printer's current template before ordering.</p></div>
  </div>{/if}
</div>
