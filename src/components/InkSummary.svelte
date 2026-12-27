<script lang="ts">
  import { api } from "../lib/api";
  import { app, errText } from "../lib/state.svelte";
  import type { InkReport } from "../lib/types";
  let { ink, path, gotoPage }: { ink: InkReport; path: string; gotoPage?: (page: number) => void } = $props();
  let shown = $state<{ page: number; base: string; heat: string; note: string } | null>(null);
  let busy = $state(0);
  let err = $state("");
  const worst = $derived([...ink.pages].sort((a, b) => b.maxTac - a.maxTac).slice(0, 5));
  const peakAvg = $derived(ink.pages.reduce((m, p) => (p.avgTotal > m.avgTotal ? p : m), ink.pages[0]));
  const nOver = $derived(ink.pagesOverLimit.length);
  async function heat(page: number) {
    busy = page; err = "";
    try {
      const [base, h] = await Promise.all([api.preview(path, page, 72), api.inkHeatmap(path, page, ink.limit)]);
      shown = { page, base, heat: h.image, note: `${h.pctOver.toFixed(3)}% of the page area is above ${h.reference}%${h.configured ? "" : " (no limit is configured: 300% is used only to draw the map)"}; maximum ${h.maxTac.toFixed(0)}%.` };
    } catch (e) { err = errText(e); } finally { busy = 0; }
  }
</script>
<div class="ink" data-testid="ink-summary">
  <div class="pad">
    <b>Configured limit:</b> {ink.limit != null ? `${ink.limit}%` : "none (nothing is judged)"} ·
    <b>Measured local maximum:</b> {ink.maxTac.toFixed(0)}% on page {ink.maxTacPage} ·
    <b>Highest page average:</b> {peakAvg ? `${peakAvg.avgTotal.toFixed(1)}% (page ${peakAvg.page})` : "–"} ·
    <b>Pages over the limit:</b> {ink.limit != null ? (nOver ? nOver : "none") : "–"}
    <div class="hint">{ink.method} This is a check of the colour values in the file. It does not reduce ink: a file over the limit must be re-separated or its colours changed in the source application.</div>
  </div>
  {#if nOver}<div class="pad">Over the limit: {#each ink.pagesOverLimit.slice(0, 40) as p}<button class="link" onclick={() => gotoPage ? gotoPage(p) : heat(p)}>p{p}</button> {/each}{ink.pagesOverLimit.length > 40 ? "…" : ""}</div>{/if}
  <h4 class="pad">Worst pages</h4>
  <table><thead><tr><th>Page</th><th>Max TAC</th><th>At (pt from lower-left)</th><th>Page average</th><th>Area over limit</th><th></th></tr></thead><tbody>
    {#each worst as p}<tr><td>{p.page}</td><td class="num">{p.maxTac.toFixed(0)}%</td><td class="num">{p.maxAtPt[0].toFixed(0)}, {p.maxAtPt[1].toFixed(0)}</td><td class="num">{p.avgTotal.toFixed(1)}%</td><td class="num">{p.overLimitPct != null ? p.overLimitPct.toFixed(3) + "%" : "–"}</td>
      <td><button class="small" data-testid="ink-heat" disabled={busy === p.page} onclick={() => heat(p.page)}>{busy === p.page ? "…" : "Heatmap"}</button>{#if gotoPage} <button class="small" onclick={() => gotoPage(p.page)}>Go to page</button>{/if}</td></tr>{/each}</tbody></table>
  {#if err}<p class="err pad">{err}</p>{/if}
  {#if shown}
    <div class="pad" data-testid="ink-heatmap">
      <div class="hint">Page {shown.page}: yellow = within 20% below the limit, red = above it, dark red = 30 points or more above. {shown.note}</div>
      <div class="pvwrap"><img src={shown.base} alt="Page {shown.page}" class="fit" /><img src={shown.heat} alt="Total area coverage heatmap, page {shown.page}" class="fit" style="position:absolute;left:0;top:0;width:100%;height:100%;image-rendering:pixelated" /></div>
    </div>
  {/if}
  <details><summary class="hint pad">All pages</summary>
    <table><thead><tr><th>Page</th><th>Avg C</th><th>M</th><th>Y</th><th>K</th><th>Avg total</th><th>Max TAC</th><th>Over limit</th><th></th></tr></thead><tbody>
      {#each ink.pages as p}<tr><td>{p.page}</td><td class="num">{p.avgC.toFixed(1)}</td><td class="num">{p.avgM.toFixed(1)}</td><td class="num">{p.avgY.toFixed(1)}</td><td class="num">{p.avgK.toFixed(1)}</td><td class="num">{p.avgTotal.toFixed(1)}</td><td class="num">{p.maxTac.toFixed(0)}%</td><td class="num">{p.overLimitPct != null ? p.overLimitPct.toFixed(2) + "%" : "–"}</td><td><button class="small" onclick={() => heat(p.page)}>Heatmap</button></td></tr>{/each}</tbody></table></details>
</div>
