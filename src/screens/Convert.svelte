<script lang="ts">
  import { api, pickPdfs, pickFolder, pickFile } from "../lib/api";
  import { app, addPaths, ingest, removeItem, moveItem, clearAll, clearCompleted, pendingItems, startConvert, cancelAll, retry, isBusy, runItemPreflight, selected, setStandard, setColorMode, setPrinter, scheduleSave, toast, errText, refreshIcc, printer } from "../lib/state.svelte";
  import { bytes, standardLabel, compressionFor, readinessText } from "../lib/format";
  import type { Standard, ColorMode } from "../lib/types";
  import Preview from "../components/Preview.svelte";
  import ChecksList from "../components/ChecksList.svelte";
  import CompressionModal from "../components/CompressionModal.svelte";

  const s = $derived(app.settings!);
  const o = $derived(app.settings!.options);
  let showAdd = $state(false);
  let showComp = $state(false);
  let confirmOverwrite = $state(false);
  let preflightBusy = $state(false);
  const it = $derived(selected());
  const prof = $derived(printer(s.printerId));
  const xa = $derived(o.standard === "pdfX1a" || o.standard === "pdfX3");
  const total = $derived(app.queue.reduce((a, q) => a + q.size, 0));
  const pend = $derived(pendingItems());

  async function addFiles() { showAdd = false; const p = await pickPdfs(); if (p.length) await addPaths(p); }
  async function addFolder() {
    showAdd = false;
    const d = await pickFolder();
    if (!d) return;
    try { ingest(await api.addFolder(d, true)); } catch (e) { toast("error", errText(e)); }
  }
  async function pickOut() { const d = await pickFolder(); if (d) { s.outputDir = d; scheduleSave(); } }
  async function pickIcc() {
    const f = await pickFile("ICC profile", ["icc", "icm"]);
    if (!f) return;
    try { const r = await api.iccImport(f); await refreshIcc(); o.icc = r; scheduleSave(); toast("info", `Imported ${r.description}`); } catch (e) { toast("error", errText(e)); }
  }
  const iccChoices = $derived(app.icc.filter((p) => (o.colorMode === "cmyk" ? p.components === 4 : o.colorMode === "rgb" ? p.components === 3 : o.colorMode === "gray" ? p.components === 1 : true)));
  function chooseIcc(e: Event) {
    const v = (e.target as HTMLSelectElement).value;
    o.icc = app.icc.find((p) => p.sha256 === v) ?? null;
    scheduleSave();
  }
  function chooseComp(e: Event) {
    const v = (e.target as HTMLSelectElement).value as "lossless" | "balanced" | "small" | "custom";
    if (v === "custom") { showComp = true; return; }
    o.compression = compressionFor(v); scheduleSave();
  }
  async function convert() {
    if (s.collision === "overwrite") { confirmOverwrite = true; return; }
    await startConvert(false);
  }
  async function preflightSel() {
    if (!it) return;
    preflightBusy = true;
    await runItemPreflight(it, false);
    preflightBusy = false;
  }
  function viewReport() { if (it?.jobId) app.reportJobId = it.jobId; else app.screen = "preflight", (app.preflightTarget = it ? { path: it.path, mode: "source" } : null); }
  const stateLabel = (q: (typeof app.queue)[number]) =>
    q.error ? "Not readable" : q.state === "queued" ? "Queued" : q.state === "succeeded" ? "Done" : q.state === "warning" ? "Done – see checks" : q.state === "failed" ? "Failed" : q.state === "canceled" ? "Canceled" : q.page && q.total ? `${q.state} ${q.page}/${q.total}` : q.state;
</script>

<div class="panels">
  <!-- Queue -->
  <section class="panel" aria-label="Conversion queue">
    <h3>Conversion Queue <span class="sp"></span>
      <span style="position:relative">
        <button data-testid="add-files" onclick={addFiles}>Add Files</button>
        <button onclick={addFolder}>Add Folder</button>
      </span></h3>
    <div class="queue" data-testid="queue">
      {#each app.queue as q, i (q.id)}
        <div class="qrow" class:sel={q.id === app.selectedId} role="button" tabindex="0" onclick={() => (app.selectedId = q.id)} onkeydown={(e) => e.key === "Enter" && (app.selectedId = q.id)}>
          <input type="checkbox" aria-label="Include {q.name}" bind:checked={q.checked} disabled={!!q.error || isBusy(q)} onclick={(e) => e.stopPropagation()} />
          <div style="min-width:0">
            <div class="nm" title={q.path}>{q.name}</div>
            <div class="sub">{bytes(q.size)}{q.pages ? ` · ${q.pages} pp` : ""}{q.message && q.state !== "queued" ? ` · ${q.message}` : ""}</div>
            {#if isBusy(q) && q.total}<div class="bar"><i style="width:{Math.min(100, (q.page / q.total) * 100)}%"></i></div>{/if}
          </div>
          <div style="display:flex;gap:4px;align-items:center">
            <span class="chip {q.state}" data-state={q.state}>{stateLabel(q)}</span>
            {#if isBusy(q)}<button class="icon" aria-label="Cancel {q.name}" onclick={(e) => { e.stopPropagation(); api.cancelItem(q.id); }}>⏹</button>
            {:else}
              {#if q.state === "failed" && !q.error || q.state === "canceled"}<button class="icon" aria-label="Retry" onclick={(e) => { e.stopPropagation(); retry(q); }}>↻</button>{/if}
              <button class="icon" aria-label="Move up" disabled={i === 0} onclick={(e) => { e.stopPropagation(); moveItem(q.id, -1); }}>↑</button>
              <button class="icon" aria-label="Move down" disabled={i === app.queue.length - 1} onclick={(e) => { e.stopPropagation(); moveItem(q.id, 1); }}>↓</button>
              <button class="icon" aria-label="Remove {q.name}" onclick={(e) => { e.stopPropagation(); removeItem(q.id); }}>✕</button>
            {/if}
          </div>
        </div>
      {/each}
      <div class="drop" class:over={app.dragOver} data-testid="dropzone">Drag and drop PDF files or folders here<br /><span class="hint">Originals are never modified.</span></div>
    </div>
    <div class="tools"><button onclick={clearAll} disabled={!app.queue.length}>Clear All</button><button onclick={clearCompleted}>Clear completed</button>
      {#if it && !it.error}
        <select aria-label="Printer profile for this file" style="width:auto" value={it.printerId ?? ""} onchange={(e) => { it.printerId = (e.target as HTMLSelectElement).value || null; }}>
          <option value="">Default printer profile</option>
          {#each app.presets as p}<option value={p.id}>{p.name}</option>{/each}
        </select>
      {/if}
    </div>
  </section>

  <!-- Settings -->
  <section class="panel" aria-label="Conversion settings">
    <h3>Conversion Settings</h3>
    <div class="body">
      <div class="row"><label for="prn">Printer profile</label>
        <select id="prn" value={s.printerId} onchange={(e) => setPrinter((e.target as HTMLSelectElement).value)}>
          {#each app.presets as p}<option value={p.id}>{p.name}</option>{/each}
        </select></div>
      <div class="row"><label for="std">Output Standard</label>
        <select id="std" value={o.standard} onchange={(e) => setStandard((e.target as HTMLSelectElement).value as Standard)}>
          {#each Object.entries(standardLabel) as [k, v]}<option value={k}>{v}{k === "pdfX4" ? " (Recommended)" : ""}</option>{/each}
        </select></div>
      <div class="row"><label for="cm">Color Mode</label>
        <select id="cm" value={o.colorMode} onchange={(e) => setColorMode((e.target as HTMLSelectElement).value as ColorMode)}>
          <option value="cmyk">CMYK (Print)</option><option value="rgb">RGB</option><option value="gray">Grayscale</option><option value="preserve">Preserve (no conversion)</option>
        </select></div>
      <div class="row"><label for="icc">ICC Profile</label>
        <select id="icc" value={o.icc?.sha256 ?? ""} onchange={chooseIcc} disabled={o.colorMode === "preserve"}>
          <option value="">{o.colorMode === "preserve" ? "– not used –" : "– none selected –"}</option>
          {#each iccChoices as p}<option value={p.sha256}>{p.description}</option>{/each}
        </select><button class="icon" aria-label="Import ICC profile" onclick={pickIcc}>📁</button></div>
      <div class="row"><label for="comp">Compression</label>
        <select id="comp" value={o.compression.preset} onchange={chooseComp}>
          <option value="lossless">Lossless (no downsampling)</option><option value="balanced">Balanced (Print Quality)</option><option value="small">Small file</option><option value="custom">Custom…</option>
        </select><button class="icon" aria-label="Compression options" onclick={() => (showComp = true)}>⚙</button></div>
      <div class="row check"><label><input type="checkbox" bind:checked={o.embedAllFonts} onchange={scheduleSave} /> Embed All Fonts</label>
        <label><input type="checkbox" bind:checked={o.subsetFonts} onchange={scheduleSave} disabled={!o.embedAllFonts} /> Subset</label></div>
      <div class="row check"><label><input type="checkbox" bind:checked={o.preserveTrimBleed} onchange={scheduleSave} /> Preserve Trim &amp; Bleed boxes</label>
        <input type="number" step="0.001" min="0" max="2" style="width:80px" bind:value={o.bleedInches} onchange={scheduleSave} aria-label="Bleed (in)" /> <span class="hint">in bleed</span></div>
      <div class="row check"><label><input type="checkbox" bind:checked={o.reconstructMissingTrim} onchange={scheduleSave} /> Reconstruct missing TrimBox from bleed</label></div>
      <div class="row check"><label><input type="checkbox" bind:checked={o.preserveTransparency} onchange={scheduleSave} disabled={o.standard === "pdfX1a" || o.standard === "pdfX3" || o.standard === "pdfA1b"} /> Preserve Transparency</label>
        {#if !o.preserveTransparency}<span class="hint">flatten @</span><input type="number" style="width:70px" min="72" max="1200" bind:value={o.flattenDpi} onchange={scheduleSave} aria-label="Flatten dpi" /><span class="hint">dpi</span>{/if}</div>
      <div class="row check"><label><input type="checkbox" bind:checked={o.convertSpotColors} onchange={scheduleSave} /> Convert Spot Colors</label></div>
      <div class="row check"><label><input type="checkbox" checked={o.tacLimit != null} onchange={(e) => { o.tacLimit = (e.target as HTMLInputElement).checked ? 300 : null; scheduleSave(); }} /> Maximum Ink Coverage (TAC)</label>
        {#if o.tacLimit != null}<input type="number" style="width:80px" min="100" max="400" bind:value={o.tacLimit} onchange={scheduleSave} aria-label="TAC limit" /><span class="hint">% (checked, not altered)</span>{/if}</div>
      <div class="row check"><label><input type="checkbox" bind:checked={o.strict} onchange={scheduleSave} /> Strict mode (block output on failed checks)</label></div>
      {#if !o.strict}<div class="row check"><label><input type="checkbox" bind:checked={o.allowUnverifiedOutput} onchange={scheduleSave} /> Publish failed output as “-UNVERIFIED”</label></div>{/if}
      {#each app.conflicts as c}<div class="err" role="alert">⚠ {c.message}</div>{/each}
      {#if prof}<details style="margin-top:8px"><summary class="hint">Profile notes {prof.sources.length ? `(${prof.sources.length} printer source(s), last verified ${prof.sources[0].verifiedOn})` : "(generic profile, not tied to a specific printer)"}</summary>
        {#each prof.notes as n}<div class="hint">• {n}</div>{/each}
        {#each prof.unautomatable as n}<div class="hint">• Not machine-checkable: {n}</div>{/each}</details>{/if}
    </div>
  </section>

  <!-- Preview + checks -->
  <section class="panel" aria-label="Preview and preflight">
    <h3>Preview / Comparison</h3>
    <div style="display:flex;flex-direction:column;flex:1.4;min-height:0"><Preview /></div>
    <h3 style="border-top:1px solid var(--line)">Preflight Checks <span class="sp"></span>
      <button onclick={preflightSel} disabled={!it || !!it.error || preflightBusy}>{preflightBusy ? "Running…" : "Run Preflight"}</button>
      <button onclick={viewReport} disabled={!it}>View Report…</button></h3>
    <div style="flex:1;min-height:90px;overflow:auto" data-testid="convert-checks">
      {#if it?.readiness}<div class="crow"><span class="chip {it.readiness}">{it.readiness}</span><div class="r">{readinessText[it.readiness]}</div></div>{/if}
      {#if it?.preflight}<ChecksList checks={it.preflight.checks} compact />{:else if it?.counts}<div class="crow"><span></span><div class="r">{it.counts.pass} pass · {it.counts.warn} warning · {it.counts.fail} fail · {it.counts.unknown} cannot verify — open the report for details.</div></div>{:else}<div class="crow"><span></span><div class="r">Run Preflight on the selected file, or convert to get the full report.</div></div>{/if}
    </div>
  </section>
</div>

<div class="footer">
  <div class="out"><span class="hint">Output Folder</span><input type="text" data-testid="outdir" bind:value={s.outputDir} onchange={scheduleSave} placeholder="Choose where converted files go" /><button onclick={pickOut}>Browse…</button>
    <span class="hint">File Naming</span>
    <select style="width:210px" value={s.naming} onchange={(e) => { s.naming = (e.target as HTMLSelectElement).value as "suffix" | "original"; scheduleSave(); }}>
      <option value="suffix">Add suffix</option><option value="original">Original name (different folder)</option></select>
    {#if s.naming === "suffix"}<input type="text" style="width:120px" bind:value={s.suffix} onchange={scheduleSave} aria-label="Suffix" />{/if}
    <select style="width:150px" value={s.collision} onchange={(e) => { s.collision = (e.target as HTMLSelectElement).value as "number" | "fail" | "overwrite"; scheduleSave(); }} aria-label="If file exists">
      <option value="number">If exists: number it</option><option value="fail">If exists: fail</option><option value="overwrite">If exists: overwrite…</option></select></div>
  <div class="grow hint" data-testid="status">{app.running ? "Converting…" : "Ready"} | {app.queue.length} file(s) in queue | {bytes(total)} source total</div>
  {#if app.running}<button class="danger big" onclick={cancelAll}>Cancel all</button>
  {:else}<button class="primary big" data-testid="convert" disabled={!pend.length || !app.engine?.ok} onclick={convert}>Convert{pend.length ? ` (${pend.length})` : ""}</button>{/if}
</div>

{#if showComp}<CompressionModal value={o.compression} onclose={() => (showComp = false)} onsave={(c) => { o.compression = c; scheduleSave(); showComp = false; }} />{/if}
{#if confirmOverwrite}
  <div class="modal-bg" role="alertdialog" aria-modal="true"><div class="modal" style="width:480px"><header>Overwrite existing output files?</header>
    <div class="content">Existing files in the output folder with the same name will be replaced. Your original source PDFs are never overwritten (same-file output is refused).</div>
    <footer><button onclick={() => (confirmOverwrite = false)}>Cancel</button><button class="danger" onclick={() => { confirmOverwrite = false; startConvert(true); }}>Overwrite</button></footer></div></div>
{/if}
