<script lang="ts">
  import { api, pickFile, saveAs, saveReportAs, exportPreflightReport, preflightReportView } from "../lib/api";
  import { app, toast, errText, printer } from "../lib/state.svelte";
  import type { PreflightResult } from "../lib/types";
  import { bytes, fmtBox, readinessText, standardLabel } from "../lib/format";
  import ChecksList from "../components/ChecksList.svelte";
  import InkSummary from "../components/InkSummary.svelte";
  let path = $state(app.preflightTarget?.path ?? "");
  let mode = $state<"source" | "file">(app.preflightTarget?.mode ?? "source");
  let withInk = $state(!!app.engine?.ok);
  let res = $state<PreflightResult | null>(null);
  let busy = $state(false);
  let ran = $state<{ options: unknown; printerName: string | null; mode: string; path: string } | null>(null);
  let view = $state<[string, string[]][] | null>(null);
  let showReport = $state(false);
  let tab = $state<"checks" | "pages" | "fonts" | "images" | "color" | "ink">("checks");
  const s = $derived(app.settings!);

  async function pick() { const f = await pickFile("PDF", ["pdf"]); if (f) { path = f; } }
  async function run() {
    if (!path) return;
    busy = true; res = null; view = null; showReport = false;
    try {
      const o = $state.snapshot(s.options);
      res = await api.preflight(path, o as never, s.printerId, mode, withInk);
      ran = { options: o, printerName: printer(s.printerId)?.name ?? null, mode, path };
    }
    catch (e) { toast("error", errText(e)); }
    busy = false;
  }
  const reportObj = () => (res && ran ? { generatedAt: new Date().toISOString(), path: ran.path, mode: ran.mode, options: ran.options, printerName: ran.printerName, inspection: res.inspection, checks: res.checks, ink: res.ink, remedies: res.remedies } : null);
  async function openReport() {
    const r = reportObj();
    if (!r) return;
    try { view = await preflightReportView(r); showReport = true; } catch (e) { toast("error", errText(e)); }
  }
  async function exportReport(fmt: "md" | "pdf" | "json") {
    const r = reportObj();
    if (!r) return;
    const p = await saveReportAs(r.mode === "source" ? "sourcePreflight" : "outputPreflight", r.path, fmt, app.settings?.outputDir ?? "");
    if (p) { try { await exportPreflightReport(r, fmt, p); toast("info", "Saved."); } catch (e) { toast("error", errText(e)); } }
  }
  async function exportJson() {
    if (!res) return;
    const p = await saveAs("preflight.json", "json");
    if (p) { try { await api.saveText(p, JSON.stringify(res, null, 2)); toast("info", "Saved."); } catch (e) { toast("error", errText(e)); } }
  }
  $effect(() => { if (app.preflightTarget) { path = app.preflightTarget.path; mode = app.preflightTarget.mode; app.preflightTarget = null; run(); } });
  const i = $derived(res?.inspection);
</script>
<div class="page">
  <div class="card">
    <div class="row"><span class="lbl" style="width:60px">PDF</span><input type="text" data-testid="pf-path" bind:value={path} placeholder="Path to a PDF" /><button onclick={pick}>Browse…</button></div>
    <div class="row"><span class="lbl" style="width:60px">Mode</span>
      <select bind:value={mode} style="width:420px"><option value="source">Check as a source file (against current settings)</option><option value="file">Check as a converted/final file (verify against the target)</option></select>
      <label class="hint" style="width:auto"><input type="checkbox" bind:checked={withInk} disabled={!app.engine?.ok} /> Measure ink coverage (needs the engine; slower)</label>
      <button class="primary" data-testid="pf-run" onclick={run} disabled={!path || busy}>{busy ? "Analyzing…" : "Run Preflight"}</button>
      <button onclick={exportJson} disabled={!res}>Export raw JSON</button>
      <button data-testid="pf-report" onclick={openReport} disabled={!res}>{mode === "source" ? "Source preflight report…" : "Output preflight report…"}</button></div>
    <div class="hint">Target: {standardLabel[s.options.standard]} · printer profile {s.printerId}. Standalone preflight never modifies the file.</div>
  </div>
  {#if showReport && view}
    <div class="card" data-testid="pf-report-view">
      <div class="row"><b data-testid="pf-report-title">{ran?.mode === "source" ? "Source preflight report" : "Output preflight report"}</b><span class="hint">{ran?.mode === "source" ? "current source file, measured now against your current settings (not a conversion result)" : "the file below, measured now against the selected standard and profile"}</span><span style="flex:1"></span>
        <button data-testid="pf-export-md" onclick={() => exportReport("md")}>Export Markdown</button>
        <button data-testid="pf-export-pdf" onclick={() => exportReport("pdf")}>Export PDF</button>
        <button data-testid="pf-export-json" onclick={() => exportReport("json")}>Export JSON</button>
        <button onclick={() => (showReport = false)}>Close</button></div>
      {#each view as [title, lines]}
        <details open><summary><b>{title}</b></summary>
          {#each lines as l}<div class="mono" style="white-space:pre-wrap;overflow-wrap:anywhere">{l}</div>{/each}</details>
      {/each}
    </div>
  {/if}
  {#if res && i}
    <div class="card"><b data-testid="pf-readiness">{readinessText[res.readiness]}</b>
      <div class="hint">{i.pageCount} pages · {bytes(i.sizeBytes)} · PDF {i.headerVersion}{i.gtsPdfxVersion ? ` · declares ${i.gtsPdfxVersion}` : ""}{i.xmpPdfaPart ? ` · declares PDF/A part ${i.xmpPdfaPart}` : ""}. Declared labels are not proof of compliance.</div></div>
    <div class="tools" style="border:none;padding:0 0 8px">
      {#each ["checks", "pages", "fonts", "images", "color", "ink"] as t}<button class:primary={tab === t} onclick={() => (tab = t as typeof tab)}>{t[0].toUpperCase() + t.slice(1)}</button>{/each}
    </div>
    <div class="card" style="padding:0">
    {#if tab === "checks"}<ChecksList checks={res.checks} />
    {:else if tab === "pages"}
      <table><thead><tr><th>Page</th><th>MediaBox</th><th>TrimBox</th><th>BleedBox</th><th>Rot</th><th>Notes</th></tr></thead><tbody>
        {#each i.pages as p}<tr><td>{p.index}</td><td class="mono">{fmtBox(p.media)}</td><td class="mono">{fmtBox(p.trim)}</td><td class="mono">{fmtBox(p.bleed)}</td><td>{p.rotate}</td><td>{[...p.transparencyReasons, ...p.annotSubtypes.map((a) => "annot:" + a), ...p.unscanned].join(", ")}</td></tr>{/each}
      </tbody></table>
    {:else if tab === "fonts"}
      <table><thead><tr><th>Font</th><th>Type</th><th>Embedded</th><th>Subset</th><th>Program / permission</th><th>Pages</th></tr></thead><tbody>
        {#each i.fonts as f}<tr><td>{f.name}</td><td>{f.subtype}</td><td class={f.embedded ? "" : "err"}>{f.embedded ? "yes" : f.standard14 ? "no (standard 14)" : "NO"}</td><td>{f.subset ? "yes" : "no"}</td><td>{f.fontFile ?? "–"}{f.embedFlags != null ? ` · flags ${f.embedFlags}` : ""}</td><td>{f.pages.slice(0, 12).join(", ")}{f.pages.length > 12 ? "…" : ""}</td></tr>{/each}
      </tbody></table>
    {:else if tab === "images"}
      <table><thead><tr><th>Page</th><th>Image</th><th>Pixels</th><th>Colour space</th><th>Filter</th><th>Effective ppi</th></tr></thead><tbody>
        {#each i.images as m}<tr><td>{m.page}</td><td>{m.name}{m.isMask ? " (mask)" : ""}</td><td>{m.width}×{m.height} @{m.bpc}</td><td>{m.colorSpace}</td><td>{m.filters.join("+")}</td><td class="num">{m.ppiX ? Math.round(m.ppiX) : "?"}{m.ppiY && m.ppiX && Math.abs(m.ppiX - m.ppiY) > 1 ? ` / ${Math.round(m.ppiY)}` : ""}</td></tr>{/each}
      </tbody></table>
    {:else if tab === "color"}
      <table><thead><tr><th>Page</th><th>Colour spaces</th><th>Spot colours</th></tr></thead><tbody>
        {#each i.pages as p}<tr><td>{p.index}</td><td>{p.colorSpaces.join(", ")}</td><td>{p.spotNames.join(", ")}</td></tr>{/each}</tbody></table>
      <h4 style="padding:8px">Output intents</h4>
      {#each i.outputIntents as oi}<div class="mono" style="padding:0 8px 8px">{oi.subtype}: {oi.conditionIdentifier} {oi.profile ? `— ${oi.profile.description} (${oi.profile.colorSpace})` : oi.hasProfile ? "(profile unreadable)" : "(no embedded profile)"}</div>{:else}<div class="hint" style="padding:0 8px 8px">None</div>{/each}
    {:else}
      {#if res.ink}<InkSummary ink={res.ink} path={path} />
      {:else}<div style="padding:8px" class="hint">Ink coverage was not measured.</div>{/if}
    {/if}
    </div>
  {/if}
</div>
