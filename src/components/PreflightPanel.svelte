<script lang="ts">
  import InkSummary from "./InkSummary.svelte";
  import { app, effectiveOptions, runItemPreflight, preflightStale, settingsKey, scheduleSave, openPreflight, toast, type QueueItem } from "../lib/state.svelte";
  import type { Remedy, RemedyCategory } from "../lib/types";
  import { readinessText, plannedCategoryText } from "../lib/format";
  import ChecksList from "./ChecksList.svelte";
  let { item }: { item: QueueItem | undefined } = $props();
  let busy = $state(false);
  let withInk = $state(false);

  const rep = $derived(item?.report);
  const live = $derived(item?.preflight);
  const stale = $derived(preflightStale(item));
  const settingsChanged = $derived(!!item?.report && item.reportKey !== undefined && item.reportKey !== settingsKey(item));
  const catLabel = plannedCategoryText;
  // planned = what the CURRENT preflight + settings would do; fall back to what the last conversion planned
  const planned = $derived<Remedy[]>(live ? live.remedies : rep?.plannedCorrections ?? []);
  const plannedFrom = $derived(live ? (stale ? "current source check (stale: settings changed since)" : "current source check") : rep ? "last conversion" : "");
  const count = (c: { status: string }[], s: string) => c.filter((x) => x.status === s).length;

  async function run() {
    if (!item) return;
    busy = true;
    await runItemPreflight(item, withInk);
    busy = false;
  }
  function act(r: Remedy) {
    const a = r.action;
    if (!a) return;
    if (a.kind === "setOption") {
      (effectiveOptions(item) as unknown as Record<string, unknown>)[a.field] = a.value;
      scheduleSave();
      toast("info", `${a.label}. Re-run the source check to see the effect.`);
    } else app.screen = a.screen as typeof app.screen;
  }
  const chip = (c: RemedyCategory) => (c === "automatic" ? "pass" : c === "ownerSetting" ? "warn" : c === "sourceFix" ? "fail" : "cannotVerify");
</script>
<div class="pfp" data-testid="convert-checks">
  {#if !item}<p class="hint pad">Select a file in the queue.</p>{:else}
  {#if settingsChanged}<div class="note warn">Settings differ from the ones used for the last conversion of this file. The conversion sections below describe that conversion; run the source check to see the current state.</div>{/if}

  <details open={!!rep}>
    <summary><b>1. Original source findings</b> <span class="hint">{rep ? `as found when this file was converted · ${count(rep.sourceChecks, "fail")} fail · ${count(rep.sourceChecks, "warning")} warning` : "available after a conversion"}</span></summary>
    {#if rep}<ChecksList checks={rep.sourceChecks} compact />{:else}<p class="hint pad">These are recorded when the file is converted and are never overwritten by later settings changes.</p>{/if}
  </details>

  <details open>
    <summary><b>2. Current source findings against the selected settings</b>
      {#if stale}<span class="chip warn">stale</span>{/if}
      <span class="hint">{live ? `${count(live.checks, "fail")} fail · ${count(live.checks, "warning")} warning` : "not run yet"}</span></summary>
    <div class="row pad"><button onclick={run} disabled={busy || !!item.error}>{busy ? "Running…" : live ? "Re-run source check" : "Run source check"}</button>
      <label class="hint"><input type="checkbox" bind:checked={withInk} disabled={!app.engine?.ok} /> measure ink (slower)</label>
      <button class="link" onclick={() => openPreflight(item!.path, "source")}>Open in Preflight ›</button></div>
    {#if live}
      {#if stale}<div class="note warn">Settings changed after this check. The findings may no longer apply: re-run the check.</div>{/if}
      <div class:dim={stale}><ChecksList checks={live.checks} compact /></div>
      {#if live.ink}<details open><summary class="hint">Ink coverage</summary><InkSummary ink={live.ink} path={item.path} gotoPage={(p) => (app.lightboxBack = { page: p, view: "original" })} /></details>{/if}
    {/if}
  </details>

  <details open={planned.length > 0}>
    <summary><b>3. Planned corrections</b> <span class="hint">{planned.length ? `${planned.length} item(s) · from ${plannedFrom}` : "none"}</span></summary>
    {#each planned as r}
      <div class="remedy">
        <span class="chip {chip(r.category)}">{catLabel[r.category] ?? r.category}</span>
        <div><b>{r.title}</b><div class="hint">{r.finding}</div><div class="why">{r.explanation}</div>
          {#if r.action}<button class="primary small" onclick={() => act(r)}>{r.action.label}</button>{/if}
          {#if r.previewable}<span class="hint"> · visible in the preview overlays</span>{/if}</div>
      </div>
    {:else}<p class="hint pad">Run the source check to see which problems can be corrected, which need your decision and which need a fix in the source document.</p>{/each}
  </details>

  <details open={!!rep?.appliedCorrections?.length}>
    <summary><b>4. Applied corrections</b> <span class="hint">{rep ? (rep.appliedCorrections?.length ? `${rep.appliedCorrections.length} group(s)` : "none applied") : "after conversion"}</span></summary>
    {#each rep?.appliedCorrections ?? [] as a}
      <div class="remedy"><span class="chip pass">{a.kind === "trimReconstructed" ? "reconstructed" : a.kind === "boxRestored" ? "restored" : "applied"}</span>
        <div><b>{a.title}</b> <span class="hint">pages {a.pageRanges}</span><div class="why">{a.detail}</div>
          {#if a.perPage.length}<details><summary class="hint">per-page detail ({a.perPage.length})</summary><pre class="mono">{a.perPage.join("\n")}</pre></details>{/if}</div></div>
    {/each}
    {#if rep && !rep.appliedCorrections?.length}<p class="hint pad">The conversion did not need to correct page geometry.</p>{/if}
  </details>

  <details open={!!rep}>
    <summary><b>5. Converted output findings</b> <span class="hint">{rep?.outputPath ? `${count(rep.outputChecks, "fail")} fail · ${count(rep.outputChecks, "warning")} warning · measured on the published file` : rep ? "no output was published" : "not converted yet"}</span></summary>
    {#if rep}<ChecksList checks={rep.outputChecks} compact />{/if}
    {#if rep}<div class="row pad">
      <button onclick={() => (app.reportJobId = rep.jobId)}>Detailed report…</button>
      {#if rep.outputPath}<button onclick={() => openPreflight(rep.outputPath!, "file")}>Open output in Preflight ›</button>{/if}</div>{/if}
  </details>

  <details open={!!rep}>
    <summary><b>6. Independent validation</b> <span class="hint">{rep ? readinessText[rep.readiness] : "not converted yet"}</span></summary>
    {#if rep}
      <div class="pad">{#if rep.validator}<div><span class="chip {rep.validator.compliant ? 'pass' : 'fail'}">{rep.validator.tool} {rep.validator.version} · {rep.validator.flavour}</span> {rep.validator.summary}</div>
        {:else}<div class="hint" data-testid="validation-reason">Independent validation: {rep.validation?.outcome || "not reached"}. {rep.validation?.reason || (rep.options.standard.startsWith("pdfX") ? "PDF/X has no validator in this application, so compliance is unverified: validate in Acrobat Preflight or the printer's checker." : "No validator result.")}</div>{/if}
        <div class="hint">A Ghostscript exit code, a PDF/X label or metadata is not certification.</div></div>
    {:else}<p class="hint pad">Shown after conversion.</p>{/if}
  </details>
  {/if}
</div>
<style>
  .pfp details { border-bottom: 1px solid #1d2535; }
  .pfp summary { cursor: pointer; padding: 7px 10px; display: flex; gap: 6px 8px; align-items: baseline; flex-wrap: wrap; min-width: 0; }
  .pfp summary .hint { min-width: 0; overflow-wrap: anywhere; }
  .pad { padding: 4px 10px 8px; margin: 0; }
  .note { margin: 4px 10px; padding: 6px 8px; border-radius: 5px; border: 1px solid var(--warn); color: #f1d58c; background: #3a311a; font-size: 12px; }
  .remedy { display: grid; grid-template-columns: minmax(120px, 190px) minmax(0, 1fr); gap: 8px; padding: 6px 10px; border-top: 1px solid #1d2535; align-items: start; }
  .remedy > .chip { white-space: normal; text-align: center; line-height: 1.25; padding: 3px 8px; border-radius: 8px; overflow-wrap: anywhere; }
  .remedy > div { min-width: 0; overflow-wrap: anywhere; }
  .why { color: var(--dim); font-size: 12px; margin: 2px 0 4px; }
  .dim { opacity: .55; }
  button.small { padding: 2px 9px; font-size: 12px; }
  .row { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
</style>
