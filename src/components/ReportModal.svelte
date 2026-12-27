<script lang="ts">
  import FontTable from "./FontTable.svelte";
  import { api, saveAs } from "../lib/api";
  import { app, toast, errText } from "../lib/state.svelte";
  import type { Report } from "../lib/types";
  import { bytes, ms, jobText, readinessText, fmtBox } from "../lib/format";
  import ChecksList from "./ChecksList.svelte";
  let report = $state<Report | null>(null);
  let err = $state("");
  $effect(() => {
    const id = app.reportJobId;
    if (id) api.report(id).then((r) => (report = r)).catch((e) => (err = errText(e)));
  });
  async function exp(fmt: "json" | "md") {
    if (!report) return;
    const p = await saveAs(`report-${report.jobId}.${fmt}`, fmt);
    if (!p) return;
    try { await api.exportReport(report.jobId, fmt, p); toast("info", "Report saved."); } catch (e) { toast("error", errText(e)); }
  }
</script>
<div class="modal-bg" role="dialog" aria-modal="true" aria-label="Conversion report">
  <div class="modal">
    <header>Conversion report <span style="flex:1"></span>
      <button onclick={() => exp("md")} disabled={!report}>Export Markdown</button>
      <button onclick={() => exp("json")} disabled={!report}>Export JSON</button>
      <button onclick={() => (app.reportJobId = null)}>Close</button></header>
    <div class="content" data-testid="report">
      {#if err}<p class="err">{err}</p>
      {:else if !report}Loading…
      {:else}
        <div class="card">
          <h4>{jobText[report.status]}</h4>
          <p>{report.statusReason}</p>
          <p><b>{readinessText[report.readiness]}</b>{#if report.markedUnverified} · output file is marked -UNVERIFIED{/if}</p>
          <p class="hint">A Ghostscript exit code or a PDF/X label is not standards compliance. “Verified” requires an independent validator.</p>
        </div>
        <div class="grid2">
          <div class="card mono">Source: {report.sourcePath}<br />{bytes(report.sourceSize)} · SHA-256 {report.sourceSha256Before.slice(0, 16)}… · unchanged after job: <b>{report.sourceUnchanged ? "yes" : "NO"}</b></div>
          <div class="card mono">Output: {report.outputPath ?? "(none)"}<br />{bytes(report.outputSize)} · {report.outputSha256?.slice(0, 16) ?? ""}…<br />Time {ms(report.elapsedMs)} · Ghostscript {report.tool.ghostscript} ({report.tool.ghostscriptOrigin}) · exit {report.gsExitCode ?? "–"}</div>
        </div>
        {#if report.geometryRepairs.length}<div class="card"><h4>Trim/bleed box restoration</h4><ul>{#each report.geometryRepairs as r}<li class="mono">{r}</li>{/each}</ul></div>{/if}
        {#if report.geometryRemaining.length}<div class="card"><h4 class="err">Remaining box differences</h4>
          <table><tbody>{#each report.geometryRemaining as d}<tr><td>p{d.page}</td><td>{d.name}</td><td class="mono">{fmtBox(d.expected)} → {fmtBox(d.actual)}</td></tr>{/each}</tbody></table></div>{/if}
        {#if report.fonts?.length}<div class="card"><h4>Fonts</h4><FontTable fonts={report.fonts} /></div>{/if}
        <div class="card"><h4>Source checks</h4><ChecksList checks={report.sourceChecks} /></div>
        <div class="card"><h4>Output checks</h4><ChecksList checks={report.outputChecks} /></div>
        {#if report.ink}<div class="card"><h4>Ink coverage ({report.ink.method})</h4>Max {report.ink.maxTac.toFixed(0)}% on page {report.ink.maxTacPage}{#if report.ink.limit} · limit {report.ink.limit}% · pages over: {report.ink.pagesOverLimit.join(", ") || "none"}{/if}</div>{/if}
        <div class="card"><h4>Ghostscript command (arguments)</h4><pre>{report.gsArgs.join("\n")}</pre>{#if report.gsStderrTail}<pre>{report.gsStderrTail}</pre>{/if}</div>
      {/if}
    </div>
  </div>
</div>
