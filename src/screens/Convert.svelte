<script lang="ts">
  const r1 = (n: number) => Math.round(n * 10) / 10;
  const r3 = (n: number) => Math.round(n * 1000) / 1000;
  import { api, profileDeviations, pickPdfs, pickFolder, pickFile } from "../lib/api";
  import { app, configIssues, configWarnings, openPreflight, addPaths, ingest, removeItem, moveItem, selectItem, duplicateItem, useOwnSettings, useGlobalSettings, applyRecipe, setOptions, opts, clearAll, clearCompleted, pendingItems, startConvert, cancelAll, retry, isBusy, runItemPreflight, selected, setStandard, setColorMode, setPrinter, scheduleSave, toast, errText, refreshIcc, printer } from "../lib/state.svelte";
  import { convertEdit, STANDARD_SIZES, fromInches, toInches as toIn, round } from "../lib/geometry";
  import { bytes, standardLabel, readinessText } from "../lib/format";
  import type { Standard, ColorMode, IccCandidate, QualityInfo, Preset, Options, ImageClass, Units } from "../lib/types";
  import { untrack } from "svelte";
  import NumField from "../components/NumField.svelte";
  import Preview from "../components/Preview.svelte";
  import ChecksList from "../components/ChecksList.svelte";
  import CompressionModal from "../components/CompressionModal.svelte";
  import PreflightPanel from "../components/PreflightPanel.svelte";
  import Comparison from "../components/Comparison.svelte";

  const s = $derived(app.settings!);
  const o = $derived(opts());
  let showAdd = $state(false);
  let showComp = $state(false);
  let deviations = $state<import("../lib/types").Deviation[]>([]);
  let devTok = 0;
  $effect(() => {
    const snap = JSON.stringify($state.snapshot(o));
    const id = prof?.id;
    const my = ++devTok;
    if (!id) { deviations = []; return; }
    profileDeviations(JSON.parse(snap), id).then((d) => { if (my === devTok) deviations = d; }).catch(() => { if (my === devTok) deviations = []; });
  });
  // The section's open/closed state belongs to the user. It opens by itself once, when a setting first differs from the profile,
  // and is never re-applied by later updates (a bound `open` attribute was reset on every settings update: CV-AT-026).
  let ppiOpen = $state(false);
  let prevDev = 0;
  $effect(() => {
    const n = deviations.length;
    untrack(() => { if (n > 0 && prevDev === 0) ppiOpen = true; prevDev = n; });
  });
  let confirmOverwrite = $state(false);
  let preflightBusy = $state(false);
  const it = $derived(selected());
  const prof = $derived(printer(it?.override ? (it.printerId ?? s.printerId) : s.printerId));
  const xa = $derived(o.standard === "pdfX1a" || o.standard === "pdfX3");
  const total = $derived(app.queue.reduce((a, q) => a + q.size, 0));
  const pend = $derived(pendingItems());
  const issues = $derived(configIssues());
  let expanded = $state<Record<string, boolean>>({});
  function fix(i: (typeof issues)[number]) {
    const f = i.fix; if (!f) return;
    if (f.screen) app.screen = f.screen;
    else if (f.focus) document.querySelector<HTMLElement>(`[data-testid="${f.focus}"]`)?.focus();
  }
  const profName = (q: (typeof app.queue)[number]) => printer(q.printerId ?? s.printerId)?.name ?? s.printerId;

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
  let cands = $state<IccCandidate[]>([]);
  $effect(() => { const m = o.colorMode, st = o.standard; app.icc.length; api.iccCandidates(m, st).then((c) => (cands = c)).catch(() => (cands = [])); });
  let intentCands = $state<IccCandidate[]>([]);
  const needsIntent = $derived(o.colorMode === "gray" && o.standard !== "pdf");
  $effect(() => {
    if (!needsIntent) { intentCands = []; return; }
    const st = o.standard; app.icc.length;
    Promise.all([api.iccCandidates("cmyk", st), api.iccCandidates("rgb", st)]).then(([a, b]) => (intentCands = [...a, ...b].filter((c) => !c.incompatible))).catch(() => (intentCands = []));
  });
  function chooseIntent(e: Event) {
    const v = (e.target as HTMLSelectElement).value;
    o.outputIntentIcc = app.icc.find((p) => p.sha256 === v) ?? null;
    scheduleSave();
  }
  const iccChoices = $derived(cands.filter((c) => !c.incompatible || c.profile.sha256 === o.icc?.sha256));
  const hidden = $derived(cands.filter((c) => c.incompatible).length);
  const warns = $derived(configWarnings());
  function chooseIcc(e: Event) {
    const v = (e.target as HTMLSelectElement).value;
    o.icc = app.icc.find((p) => p.sha256 === v) ?? null;
    scheduleSave();
  }
  let quality = $state<QualityInfo | null>(null);
  $effect(() => { if (!quality) api.qualityPresets().then((q) => (quality = q)).catch(() => {}); });
  const qprof = $derived(quality?.profiles.find((p) => p.id === o.compression.preset));
  async function chooseComp(e: Event) {
    const v = (e.target as HTMLSelectElement).value as Preset;
    if (v === "custom") { showComp = true; return; }
    try { setOptions(await api.applyQuality($state.snapshot(o) as Options, v)); scheduleSave(); } catch (x) { toast("error", errText(x)); }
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
  <!-- Left: queue -->
  <section class="panel" aria-label="Conversion queue">
    <h3>Conversion Queue <span class="sp"></span>
      <button data-testid="add-files" onclick={addFiles}>Add Files</button>
      <button onclick={addFolder}>Add Folder</button></h3>
    <div class="queue" data-testid="queue">
      {#each app.queue as q, i (q.id)}
        <div class="qcard" class:sel={q.id === app.selectedId} role="button" tabindex="0" onclick={() => selectItem(q.id)} onkeydown={(e) => e.key === "Enter" && selectItem(q.id)}>
          <div class="qrow">
            <input type="checkbox" aria-label="Include {q.name}" bind:checked={q.checked} disabled={!!q.error || isBusy(q)} onclick={(e) => e.stopPropagation()} />
            <div class="qname" title={q.path}>{q.name}</div>
            <span class="chip {q.state}" data-state={q.state}>{stateLabel(q)}</span>
          </div>
          <div class="qmeta">
            <span>{bytes(q.size)}{q.outputSize ? ` → ${bytes(q.outputSize)}` : ""}</span>
            {#if q.pages}<span>{q.pages} pages</span>{/if}
            <span title="Printer profile">{profName(q)}</span>
            {#if q.override}<span class="chip warn" title="This file uses its own settings">{q.recipeName ? `recipe: ${q.recipeName}` : "own settings"}</span>{/if}
            {#if q.duplicateOf}<span class="hint">duplicate</span>{/if}
            {#if q.elapsedMs}<span>{(q.elapsedMs / 1000).toFixed(1)} s</span>{/if}
          </div>
          {#if isBusy(q) && q.total}<div class="bar"><i style="width:{Math.min(100, (q.page / q.total) * 100)}%"></i></div>{/if}
          {#if q.message && q.state !== "queued"}
            <div class="qmsg" class:open={expanded[q.id]}>{q.message}</div>
            {#if q.message.length > 90}<button class="link" onclick={(e) => { e.stopPropagation(); expanded[q.id] = !expanded[q.id]; }}>{expanded[q.id] ? "Less" : "Full message"}</button>{/if}
          {/if}
          {#if q.report && !isBusy(q)}<div class="qmeta"><span class="chip {q.readiness}">{q.readiness}</span><span>{q.counts?.pass ?? 0} pass · {q.counts?.warn ?? 0} warn · {q.counts?.fail ?? 0} fail</span></div>{/if}
          <div class="qact">
            {#if isBusy(q)}<button onclick={(e) => { e.stopPropagation(); api.cancelItem(q.id); }} aria-label="Cancel {q.name}">⏹ Cancel</button>
            {:else}
              {#if q.jobId && (q.state === "succeeded" || q.state === "warning" || q.state === "failed" || q.state === "canceled")}<button onclick={(e) => { e.stopPropagation(); app.reportJobId = q.jobId!; }}>Report</button>{/if}
              {#if q.outputPath}
                <button onclick={(e) => { e.stopPropagation(); api.openPath(q.outputPath!, false).catch((x) => toast("error", errText(x))); }}>Open</button>
                <button onclick={(e) => { e.stopPropagation(); api.openPath(q.outputPath!, true).catch((x) => toast("error", errText(x))); }}>Show</button>
                <button onclick={(e) => { e.stopPropagation(); openPreflight(q.outputPath!, "file"); }}>Preflight output</button>
              {/if}
              {#if !q.error}<button onclick={(e) => { e.stopPropagation(); openPreflight(q.path, "source"); }}>Preflight source</button>{/if}
              {#if !q.error}<button aria-label="Duplicate {q.name}" title="Queue this file again to convert it with different settings" onclick={(e) => { e.stopPropagation(); duplicateItem(q); }}>⧉ Duplicate</button>{/if}
              {#if q.state === "failed" && !q.error || q.state === "canceled"}<button aria-label="Retry" onclick={(e) => { e.stopPropagation(); retry(q); }}>↻ Retry</button>{/if}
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

  <!-- Centre: settings above preflight -->
  <div class="centre">
    <section class="panel" aria-label="Conversion settings" style="flex:1.15 1 0">
      <h3>Conversion Settings{#if it?.override} <span class="chip warn">for {it.name} only</span>{/if}</h3>
      {#if it && !it.error}
        <div class="row pad" data-testid="settings-scope">
          {#if it.override}<span class="hint">These settings apply to this file only{it.recipeName ? ` (started from the recipe ${it.recipeName})` : ""}.</span><button class="small" data-testid="use-global" disabled={isBusy(it)} onclick={() => useGlobalSettings(it)}>Use the global settings</button>
          {:else}<span class="hint">Editing the global settings (all files without their own).</span><button class="small" data-testid="use-own" disabled={isBusy(it)} onclick={() => useOwnSettings(it)}>Give {it.name} its own settings</button>{/if}
          <select aria-label="Apply a recipe to this file" data-testid="recipe-select" style="width:auto" disabled={isBusy(it)} onchange={(e) => { const sel = e.target as HTMLSelectElement; const rc = app.recipes.find((x) => x.id === sel.value); if (rc) applyRecipe([it], rc); sel.value = ""; }}>
            <option value="">Apply recipe…</option>{#each app.recipes as rc}<option value={rc.id} disabled={!!rc.problems?.length}>{rc.name}</option>{/each}</select>
        </div>
      {/if}
      <div class="body">
      <div class="row"><label for="prn">Printer profile</label>
        <select id="prn" value={s.printerId} onchange={(e) => setPrinter((e.target as HTMLSelectElement).value)}>
          {#each app.presets as p}<option value={p.id}>{p.name}</option>{/each}
        </select></div>
      <div class="row"><label for="std">Output Standard</label>
        <select id="std" data-testid="std" value={o.standard} onchange={(e) => setStandard((e.target as HTMLSelectElement).value as Standard)}>
          {#each Object.entries(standardLabel) as [k, v]}<option value={k}>{v}{k === "pdfX4" ? " (Recommended)" : ""}</option>{/each}
        </select></div>
      <div class="row"><label for="cm">Color Mode</label>
        <select id="cm" value={o.colorMode} onchange={(e) => setColorMode((e.target as HTMLSelectElement).value as ColorMode)}>
          <option value="cmyk">CMYK (Print)</option><option value="rgb">RGB</option><option value="gray">Grayscale</option><option value="preserve">Preserve (no conversion)</option>
        </select></div>
      <div class="row"><label for="icc">ICC Profile</label>
        <select id="icc" value={o.icc?.sha256 ?? ""} onchange={chooseIcc} disabled={o.colorMode === "preserve"}>
          <option value="">{o.colorMode === "preserve" ? "– not used –" : "– none selected –"}</option>
          {#each iccChoices as c}<option value={c.profile.sha256} disabled={!!c.incompatible}>{c.profile.meta?.name || c.profile.description}{c.profile.meta?.origin === "bundled" ? "" : " (imported)"}{c.incompatible ? ` — incompatible: ${c.incompatible}` : ""}</option>{/each}
        </select><button class="icon" aria-label="Import ICC profile" onclick={pickIcc}>📁</button></div>
      {#if needsIntent}
        <div class="row"><label for="oi">Output intent</label>
          <select id="oi" data-testid="intent" value={o.outputIntentIcc?.sha256 ?? ""} onchange={chooseIntent}>
            <option value="">Same as the gray profile{o.standard.startsWith("pdfX") ? " (a gray output intent is unusual for print: choose the printing condition)" : ""}</option>
            {#each intentCands as c}<option value={c.profile.sha256}>{c.profile.meta?.name || c.profile.description}</option>{/each}
          </select></div>
        <div class="hint" style="margin:-4px 0 8px 138px">Grayscale content under a CMYK/RGB printing condition: the content stays DeviceGray, the embedded output intent is the profile chosen here.</div>
      {/if}
      <div class="row"><label for="comp">Quality</label>
        <select id="comp" data-testid="quality" value={o.compression.preset} onchange={chooseComp}>
          {#each quality?.profiles ?? [] as q}<option value={q.id}>{q.name}{q.id === "custom" ? "…" : ""}</option>{/each}
        </select><button class="icon" aria-label="Compression options" onclick={() => (showComp = true)}>⚙</button></div>
      {#if qprof}<details class="qdetail"><summary class="hint">{qprof.summary}</summary>
        <table><thead><tr><th></th><th>Resolution</th><th>Downsample above</th><th>Method</th><th>Compression</th></tr></thead><tbody>
          {#each ([["Colour", o.compression.color], ["Gray", o.compression.gray], ["Monochrome", o.compression.mono]] as [string, ImageClass][]) as [n, k]}
            <tr><td>{n}</td><td>{k.downsample ? `${k.resolution} ppi` : "not downsampled"}</td><td>{k.downsample ? `${Math.round(k.resolution * k.threshold)} ppi` : "–"}</td><td>{k.downsample ? k.method : "–"}</td>
              <td>{n === "Monochrome" ? "Flate" : k.codec === "auto" ? `Auto (JPEG stays JPEG), JPEG QFactor ${k.qfactor}` : k.codec === "jpeg" ? `JPEG QFactor ${k.qfactor}` : "Flate (lossless)"}</td></tr>{/each}
        </tbody></table>
        <div class="hint">Fonts: {o.embedAllFonts ? "all embedded" : "not forced"}{o.subsetFonts ? ", subset" : ", full fonts"} · Transparency flatten resolution {o.flattenDpi} ppi when needed. {qprof.transparency}</div>
        {#each qprof.notes as n}<div class="hint">• {n}</div>{/each}
        {#each quality?.limitations ?? [] as n}<div class="hint">• {n}</div>{/each}</details>{/if}

      <details class="qdetail" data-testid="ppi-limits" bind:open={ppiOpen}>
        <summary class="hint">Effective resolution limits (measured at the placed size){deviations.length ? ` · ${deviations.length} setting(s) differ from the ${prof?.name ?? "profile"} defaults` : ""}</summary>
        <fieldset class="ppiset" data-testid="ppi-min">
          <legend>Minimum effective resolution (ppi)</legend>
          <div class="ppigrid">
            <div class="ppicell"><label for="mincol">Colour</label><NumField id="mincol" bind:value={o.minEffectivePpiWarn} min={0} max={2400} label="Minimum colour ppi" oncommit={scheduleSave} /></div>
            <div class="ppicell"><label for="mingray">Grayscale</label><NumField id="mingray" bind:value={o.minEffectivePpiGray} min={0} max={2400} label="Minimum grayscale ppi" oncommit={scheduleSave} /></div>
            <div class="ppicell"><label for="minmono">Monochrome (1-bit)</label><NumField id="minmono" bind:value={o.minEffectivePpiMono} min={0} max={4800} label="Minimum monochrome ppi" oncommit={scheduleSave} /></div>
            <div class="ppicell"><label for="minmode">When an image is below it</label>
              <select id="minmode" data-testid="min-mode" value={o.minEffectivePpiEnforced ? "required" : "advisory"} onchange={(e) => { o.minEffectivePpiEnforced = (e.currentTarget as HTMLSelectElement).value === "required"; scheduleSave(); }}>
                <option value="advisory">Advisory: warn only</option><option value="required">Required: fail the output</option></select></div>
          </div>
          <div class="hint">0 = not checked. Conversion never raises resolution: a required minimum cannot be met by converting, it identifies the page and image that are below it.</div>
        </fieldset>
        <fieldset class="ppiset" data-testid="ppi-max">
          <legend>Maximum effective resolution (ppi)</legend>
          <div class="ppigrid">
            <div class="ppicell"><label for="maxppi">Any image</label><NumField id="maxppi" bind:value={o.maxEffectivePpiWarn} min={0} max={4800} label="Maximum ppi" oncommit={scheduleSave} /></div>
            <div class="ppicell"><label for="maxmode">When an image is above it</label>
              <select id="maxmode" data-testid="max-mode" value={o.maxEffectivePpiEnforced ? "required" : "advisory"} onchange={(e) => { o.maxEffectivePpiEnforced = (e.currentTarget as HTMLSelectElement).value === "required"; scheduleSave(); }}>
                <option value="advisory">Advisory: warn only</option><option value="required">Required: fail the output</option></select></div>
          </div>
          <div class="hint">0 = not checked.</div>
        </fieldset>
        <div class="hint">Source and output images are measured at the size they are placed on the page. Conversion only downsamples; it never raises resolution, so a low-resolution image is reported, not repaired. Overrides are your own settings: they are not shown as publisher compliance.</div>
        {#if deviations.length}<div class="warnline" role="status" data-testid="profile-modified">Modified from “{prof?.name}”:
          <ul style="margin:2px 0 4px 18px">{#each deviations as d}<li>{d.setting}: {d.basis === "appDefault" ? "application default" : "profile"} {d.profileValue}, now {d.currentValue}</li>{/each}</ul>
          <button data-testid="restore-profile" onclick={() => setPrinter(prof!.id)}>Restore profile defaults</button></div>{/if}
      </details>
      <div class="row check"><label><input type="checkbox" bind:checked={o.embedAllFonts} onchange={scheduleSave} /> Embed All Fonts</label>
        <label><input type="checkbox" bind:checked={o.subsetFonts} onchange={scheduleSave} disabled={!o.embedAllFonts} /> Subset</label></div>
      <div class="row check"><label><input type="checkbox" bind:checked={o.preserveTrimBleed} onchange={scheduleSave} /> Preserve Trim &amp; Bleed boxes</label>
        <NumField bind:value={o.bleedInches} min={0} max={2} step={0.001} integer={false} width={80} label="Bleed (in)" oncommit={scheduleSave} /> <span class="hint">in bleed</span></div>
      <div class="row check"><label title="Without this, a file whose fonts are not embedded and have no known equivalent will not be converted."><input type="checkbox" data-testid="allow-font-subst" bind:checked={o.allowFontSubstitution} onchange={scheduleSave} /> Acknowledge font substitution when fonts are not embedded</label></div>
      <div class="row check"><label><input type="checkbox" bind:checked={o.reconstructMissingTrim} onchange={scheduleSave} /> Reconstruct missing TrimBox from bleed</label></div>
      <details class="geo" data-testid="geometry" open={o.geometry.enabled}>
        <summary>Page geometry {o.geometry.enabled ? "(on)" : "(off: source boxes preserved)"}</summary>
        <div class="row check"><label><input type="checkbox" data-testid="geo-enable" bind:checked={o.geometry.enabled} onchange={scheduleSave} /> Set page boxes</label>
          <select aria-label="Units" value={o.geometry.units} onchange={(e) => { const to = (e.target as HTMLSelectElement).value as Units; convertEdit(o.geometry, o.geometry.units, to); o.geometry.units = to; scheduleSave(); }}>
            <option value="inches">in</option><option value="millimetres">mm</option><option value="points">pt</option></select></div>
        {#if o.geometry.enabled}
          <div class="row"><label for="gpages">Pages</label><input id="gpages" placeholder="all (e.g. 1-3,5,8-)" bind:value={o.geometry.pages} onchange={scheduleSave} /></div>
          <div class="row"><label for="gsize">Trim size</label>
            <select id="gsize" onchange={(e) => { const i = +(e.target as HTMLSelectElement).value; if (i >= 0) { const z = STANDARD_SIZES[i]; o.geometry.trimSize = [round(fromInches(z.w, o.geometry.units), o.geometry.units), round(fromInches(z.h, o.geometry.units), o.geometry.units)]; scheduleSave(); } }}>
              <option value="-1">{o.geometry.trimSize ? "Custom size" : "Keep source TrimBox"}</option>{#each STANDARD_SIZES as z, i}<option value={i}>{z.name}</option>{/each}</select></div>
          <div class="row"><label></label>
            <input type="number" step="any" min="0" style="width:80px" aria-label="Trim width" value={o.geometry.trimSize?.[0] ?? ""} onchange={(e) => { const v = +(e.target as HTMLInputElement).value; o.geometry.trimSize = [v, o.geometry.trimSize?.[1] ?? v]; scheduleSave(); }} /> ×
            <input type="number" step="any" min="0" style="width:80px" aria-label="Trim height" value={o.geometry.trimSize?.[1] ?? ""} onchange={(e) => { const v = +(e.target as HTMLInputElement).value; o.geometry.trimSize = [o.geometry.trimSize?.[0] ?? v, v]; scheduleSave(); }} />
            {#if o.geometry.trimSize}<button class="icon" aria-label="Keep source trim" onclick={() => { o.geometry.trimSize = null; scheduleSave(); }}>✕</button>{/if}</div>
          <div class="row"><label>Bleed</label>
            {#each ["Left", "Bottom", "Right", "Top"] as n, i}
              <input type="number" step="any" min="0" style="width:64px" aria-label={`Bleed ${n}`} placeholder={n} value={o.geometry.bleed?.[i] ?? ""} onchange={(e) => { const b = o.geometry.bleed ?? [0, 0, 0, 0]; b[i] = +(e.target as HTMLInputElement).value; o.geometry.bleed = [b[0], b[1], b[2], b[3]]; scheduleSave(); }} />{/each}
            <button class="icon" title="Same value on all four edges" aria-label="Copy left bleed to all edges" onclick={() => { const v = o.geometry.bleed?.[0] ?? 0; o.geometry.bleed = [v, v, v, v]; scheduleSave(); }}>=</button></div>
          <div class="row"><label for="gcrop">CropBox</label>
            <select id="gcrop" bind:value={o.geometry.crop} onchange={scheduleSave}><option value="keep">Keep source</option><option value="trim">Set to TrimBox (visible change)</option><option value="bleed">Set to BleedBox (visible change)</option></select></div>
          {#if o.geometry.crop !== "keep"}<div class="row check"><label><input type="checkbox" bind:checked={o.geometry.authorizeVisibleChange} onchange={scheduleSave} /> I authorise changing what viewers display (CropBox)</label></div>{/if}
          <div class="row check"><label><input type="checkbox" bind:checked={o.geometry.removeArt} onchange={scheduleSave} /> Remove ArtBox</label></div>
          {#if o.geometry.trimSize}<div class="hint" data-testid="geo-finished">Finished trim: {r3(toIn(o.geometry.trimSize[0], o.geometry.units))} × {r3(toIn(o.geometry.trimSize[1], o.geometry.units))} in · {r1(toIn(o.geometry.trimSize[0], o.geometry.units) * 25.4)} × {r1(toIn(o.geometry.trimSize[1], o.geometry.units) * 25.4)} mm{o.geometry.bleed ? ` · bleed L ${o.geometry.bleed[0]} B ${o.geometry.bleed[1]} R ${o.geometry.bleed[2]} T ${o.geometry.bleed[3]} ${o.geometry.units === "inches" ? "in" : o.geometry.units === "millimetres" ? "mm" : "pt"}` : ""}</div>{/if}
          <div class="hint"><b>What each action does:</b> setting the TrimBox/BleedBox changes boundary metadata only; setting the CropBox changes what viewers show (visible change, needs your authorisation); neither scales content, and neither adds real bleed artwork.</div>
          <div class="hint">Boundary metadata only. Artwork is never scaled, cropped, moved or created, the MediaBox is not changed, and a BleedBox does not create bleed: where the page has less artwork beyond trim than requested the BleedBox is limited to the page and the report says so. Each page is verified against the intended geometry after conversion.</div>
        {/if}
      </details>
      <div class="row check"><label><input type="checkbox" bind:checked={o.preserveTransparency} onchange={scheduleSave} disabled={o.standard === "pdfX1a" || o.standard === "pdfX3" || o.standard === "pdfA1b"} /> Preserve Transparency</label>
        {#if !o.preserveTransparency}<span class="hint">flatten @</span><NumField bind:value={o.flattenDpi} min={72} max={1200} emptyAs={300} width={70} label="Flatten dpi" oncommit={scheduleSave} /><span class="hint">dpi</span>{/if}</div>
      <div class="row check"><label><input type="checkbox" bind:checked={o.convertSpotColors} onchange={scheduleSave} /> Convert Spot Colors</label></div>
      <div class="row check"><label><input type="checkbox" checked={o.tacLimit != null} onchange={(e) => { o.tacLimit = (e.target as HTMLInputElement).checked ? 300 : null; scheduleSave(); }} /> Maximum Ink Coverage (TAC)</label>
        {#if o.tacLimit != null}<NumField bind:value={o.tacLimit} min={100} max={400} emptyAs={300} width={80} label="TAC limit" oncommit={scheduleSave} /><span class="hint">% (checked, not altered)</span>{/if}</div>
      <div class="row check"><label><input type="checkbox" bind:checked={o.strict} onchange={scheduleSave} /> Strict mode (block output on failed checks)</label></div>
      {#if !o.strict}<div class="row check"><label><input type="checkbox" bind:checked={o.allowUnverifiedOutput} onchange={scheduleSave} /> Publish failed output as “-UNVERIFIED”</label></div>{/if}
      {#if hidden}<div class="hint">{hidden} library profile(s) are hidden because they do not fit the colour mode or output standard.</div>{/if}
      {#each app.conflicts as c}<div class="err" role="alert">⚠ {c.message}</div>{/each}
      {#each warns as w}<div class="warnline" role="status">⚠ {w}</div>{/each}
      {#if prof}<details style="margin-top:8px"><summary class="hint">Profile notes {prof.sources.length ? `(${prof.sources.length} printer source(s), last verified ${prof.sources[0].verifiedOn})` : "(generic profile, not tied to a specific printer)"}</summary>
        {#each prof.notes as n}<div class="hint">• {n}</div>{/each}
        {#each prof.unautomatable as n}<div class="hint">• Not machine-checkable: {n}</div>{/each}</details>{/if}
      </div>
    </section>
    <section class="panel" aria-label="Preflight" style="flex:1 1 0">
      <h3>Preflight Checks <span class="sp"></span>
        <button data-testid="view-source-preflight" title="Measure the current source file now against your current settings" onclick={() => it && openPreflight(it.path, "source")} disabled={!it}>Source preflight…</button>
        <button data-testid="view-conversion-report" title="The saved report of the last conversion of this file, with the settings used at that time" onclick={() => it?.jobId && (app.reportJobId = it.jobId)} disabled={!it?.jobId}>Conversion report…</button>
        <button data-testid="view-output-preflight" title="Check the converted output file" onclick={() => it?.outputPath && openPreflight(it.outputPath, "file")} disabled={!it?.outputPath}>Output preflight…</button></h3>
      <div class="body" style="padding:0"><PreflightPanel item={it} /></div>
    </section>
  </div>

  <!-- Right: full-height preview -->
  <section class="panel" aria-label="Preview">
    <h3>Preview / Comparison</h3>
    <div style="display:flex;flex-direction:column;flex:1;min-height:0"><Preview /></div>
  </section>
</div>

<div class="footer">
  <div class="out"><span class="hint">Output Folder</span><input type="text" data-testid="outdir" bind:value={s.outputDir} onchange={scheduleSave} placeholder="Choose where converted files go" /><button onclick={pickOut}>Browse…</button>
    <span class="hint">File Naming</span>
    <select style="width:210px" value={s.naming} onchange={(e) => { s.naming = (e.target as HTMLSelectElement).value as "suffix" | "original"; scheduleSave(); }}>
      <option value="suffix">Add suffix</option><option value="original">Original name (different folder)</option></select>
    {#if s.naming === "suffix"}<input type="text" data-testid="suffix" style="width:120px" bind:value={s.suffix} onchange={scheduleSave} aria-label="Suffix" />{/if}
    <select style="width:150px" value={s.collision} onchange={(e) => { s.collision = (e.target as HTMLSelectElement).value as "number" | "fail" | "overwrite"; scheduleSave(); }} aria-label="If file exists">
      <option value="number">If exists: number it</option><option value="fail">If exists: fail</option><option value="overwrite">If exists: overwrite…</option></select></div>
  <div class="grow hint" data-testid="status">{app.running ? "Converting…" : "Ready"} | {app.queue.length} file(s) in queue | {bytes(total)} source total</div>
  {#if app.running}<button class="danger big" onclick={cancelAll}>Cancel all</button>
  {:else}<button class="primary big" data-testid="convert" disabled={!pend.length || issues.length > 0} title={issues.length ? "Fix the listed problems first" : ""} onclick={convert}>Convert{pend.length ? ` (${pend.length})` : ""}</button>{/if}
</div>
{#if issues.length && !app.running}
  <div class="issues" role="alert" data-testid="config-issues"><b>Conversion is disabled until this is fixed:</b>
    {#each issues as i}<span class="issue">{i.message} {#if i.fix}<button class="link" onclick={() => fix(i)}>{i.fix.label}</button>{/if}</span>{/each}</div>
{/if}
{#if app.lightbox}<Comparison />{/if}

{#if showComp}<CompressionModal value={o.compression} onclose={() => (showComp = false)} onsave={(c) => { o.compression = c; scheduleSave(); showComp = false; }} />{/if}
{#if confirmOverwrite}
  <div class="modal-bg" role="alertdialog" aria-modal="true"><div class="modal" style="width:480px"><header>Overwrite existing output files?</header>
    <div class="content">Existing files in the output folder with the same name will be replaced. Your original source PDFs are never overwritten (same-file output is refused).</div>
    <footer><button onclick={() => (confirmOverwrite = false)}>Cancel</button><button class="danger" onclick={() => { confirmOverwrite = false; startConvert(true); }}>Overwrite</button></footer></div></div>
{/if}
