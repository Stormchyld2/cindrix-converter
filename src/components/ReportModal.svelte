<script lang="ts">
  import FontTable from "./FontTable.svelte";
  import { api, saveReportAs } from "../lib/api";
  import { app, toast, errText } from "../lib/state.svelte";
  import type { Report, ReportView } from "../lib/types";
  import { jobText, readinessText, fmtBox, plannedCategoryText } from "../lib/format";
  import ChecksList from "./ChecksList.svelte";
  import InkSummary from "./InkSummary.svelte";
  let report = $state<Report | null>(null);
  let view = $state<ReportView | null>(null);
  let err = $state("");
  $effect(() => {
    const id = app.reportJobId;
    if (id) {
      report = null; view = null; err = "";
      api.report(id).then((r) => (report = r)).catch((e) => (err = errText(e)));
      api.reportView(id).then((v) => (view = v)).catch(() => {});
    }
  });
  async function exp(fmt: "json" | "md" | "pdf") {
    if (!report) return;
    const p = await saveReportAs("conversionReport", report.sourcePath, fmt, app.settings?.outputDir ?? "");
    if (!p) return;
    try { await api.exportReport(report.jobId, fmt, p); toast("info", "Report saved."); } catch (e) { toast("error", errText(e)); }
  }
  const v = $derived(view?.verdict);
  const lines = (n: number) => view?.sections[n - 1]?.[1] ?? [];
  const kindLabel: Record<string, string> = { trimReconstructed: "reconstructed", boxRestored: "restored", geometrySet: "set from your geometry", artBoxRemoved: "removed", colorConverted: "converted" };
</script>
<div class="modal-bg" role="dialog" aria-modal="true" aria-label="Conversion report">
  <div class="modal">
    <header>Conversion report <span class="hint" data-testid="report-scope">{report ? `historical: settings and results of the conversion started ${report.startedAt}` : ""}</span><span style="flex:1"></span>
      <button onclick={() => exp("pdf")} disabled={!report} data-testid="report-pdf">Save as PDF</button>
      <button onclick={() => exp("md")} disabled={!report}>Export Markdown</button>
      <button onclick={() => exp("json")} disabled={!report}>Export JSON</button>
      <button onclick={() => (app.reportJobId = null)}>Close</button></header>
    <div class="content" data-testid="report">
      {#if err}<p class="err">{err}</p>
      {:else if !report}Loading…
      {:else}
        <details open data-testid="report-sec-1"><summary><b>1. Outcome</b> <span class="hint">{jobText[report.status]} · {v ? v.stateLabel : readinessText[report.readiness]}</span></summary>
          <div class="card">
            <p>{report.statusReason}</p>
            {#if v}<p><b>{v.statement}</b></p>
              <div class="row" data-testid="verdict">
                <span class="chip {v.state === 'configurationRejected' ? 'fail' : 'cannotVerify'}" data-testid="state-chip">{v.stateLabel}</span>
                <span class="chip {v.conversionCompleted ? 'pass' : 'fail'}">conversion {v.conversionCompleted ? "completed" : "not completed"}</span>
                {#if v.state === "configurationRejected"}<span class="chip cannotVerify">no checks were run</span>
                {:else}<span class="chip {v.measuredChecksPassed ? 'pass' : 'fail'}">measured checks {v.measuredChecksPassed ? "passed" : "not all passed"}</span>{/if}
                <span class="chip {v.validation === 'passed' ? 'pass' : v.validation === 'failed' ? 'fail' : 'cannotVerify'}" title={v.validationReason}>validation {v.validation === "" ? "not reached" : v.validation === "notPerformed" ? "not performed" : v.validation}</span>
                <span class="chip {v.unverifiedCompliance ? 'warn' : 'pass'}">compliance {v.unverifiedCompliance ? "unverified" : "n/a or verified"}</span>
                <span class="chip {v.independentlyVerified ? 'pass' : 'cannotVerify'}">{v.independentlyVerified ? "independently verified" : "not independently verified"}</span>
                {#if v.requiredChecksFailed}<span class="chip fail">{v.requiredChecksFailed} required check(s) failed</span>{/if}
              </div>{/if}
            {#if report.markedUnverified}<p class="err">The published file is marked -UNVERIFIED: it is a diagnostic output, not print-ready.</p>{/if}
            <p class="hint">A Ghostscript exit code or a PDF/X label is not standards compliance. “Verified” requires an independent validator.</p>
          </div></details>
        <details open data-testid="report-sec-2"><summary><b>2. Source and output</b></summary>
          <div class="card mono">{#each lines(2) as l}<div>{l}</div>{/each}</div></details>
        <details data-testid="report-sec-3"><summary><b>3. Settings used</b></summary>
          <div class="card">{#each lines(3) as l}<div>{l}</div>{/each}</div></details>
        <details open data-testid="report-sec-4"><summary><b>4. Original source findings</b></summary>
          <div class="card"><p class="hint">These findings describe the original file. Items marked “measured against your selected settings” compare it with the standard and correction settings chosen for this job; planned corrections (section 5) may change them in the output.</p><ChecksList checks={report.sourceChecks} /></div></details>
        <details data-testid="report-sec-5"><summary><b>5. Planned corrections</b> <span class="hint">{report.plannedCorrections?.length ?? 0} item(s)</span></summary>
          <div class="card">{#each report.plannedCorrections ?? [] as r}<div><span class="chip" style="white-space:normal">{plannedCategoryText[r.category] ?? r.category}</span> <b>{r.title}</b><div class="hint">{r.finding}</div></div>{:else}<div class="hint">None planned.</div>{/each}</div></details>
        <details open data-testid="report-sec-6"><summary><b>6. Applied corrections</b></summary>
          <div class="card">
            {#each report.appliedCorrections ?? [] as a}<div class="remedy"><span class="chip pass">{kindLabel[a.kind] ?? "applied"}</span><div><b>{a.title}</b> <span class="hint">pages {a.pageRanges}</span><div class="why">{a.detail}</div></div></div>{/each}
            {#each report.geometryRepairs as r}<div class="mono hint">{r}</div>{/each}
            {#if report.geometryRemaining.length}<h4 class="err">Remaining box differences</h4>
              <table><tbody>{#each report.geometryRemaining as d}<tr><td>p{d.page}</td><td>{d.name}</td><td class="mono">{fmtBox(d.expected)} → {fmtBox(d.actual)}</td></tr>{/each}</tbody></table>{/if}
            {#if !(report.appliedCorrections?.length || report.geometryRepairs.length || report.geometryRemaining.length)}<div class="hint">No corrections were applied.</div>{/if}
          </div></details>
        <details open data-testid="report-sec-7"><summary><b>7. Output findings</b></summary>
          <div class="card"><ChecksList checks={report.outputChecks} /></div></details>
        <details data-testid="report-sec-8"><summary><b>8. Independent validation</b></summary>
          <div class="card">{#each lines(8) as l}<div>{l}</div>{/each}</div></details>
        <details data-testid="report-sec-9"><summary><b>9. Fonts, colour and ink</b></summary>
          <div class="card">
            {#if report.fonts?.length}<FontTable fonts={report.fonts} />{:else}<div class="hint">No fonts recorded.</div>{/if}
            {#if report.ink}<InkSummary ink={report.ink} path={report.outputPath ?? report.sourcePath} />{:else}<div class="hint">Ink coverage was not measured.</div>{/if}
          </div></details>
        <details data-testid="report-sec-10"><summary><b>10. Engine log and warnings</b> <span class="hint">{report.engineMessages?.length ?? 0} distinct message(s), {(report.engineMessages ?? []).reduce((a, m) => a + m.count, 0)} line(s) · exit {report.gsExitCode ?? "–"}</span></summary>
          <div class="card">
            {#each report.engineMessages ?? [] as m}<div class={m.level === "error" ? "err" : "mono"}>[{m.level}] {m.text}{m.count > 1 ? ` (×${m.count})` : ""}</div>{:else}<div class="hint">The engine printed no warnings or errors.</div>{/each}
            <h4>Arguments</h4><pre>{report.gsArgs.join("\n")}</pre>{#if report.gsStderrTail}<pre>{report.gsStderrTail}</pre>{/if}
          </div></details>
      {/if}
    </div>
  </div>
</div>
