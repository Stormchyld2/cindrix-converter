<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { app, toast, errText } from "../lib/state.svelte";
  import type { HistoryEntry } from "../lib/types";
  import { bytes, ms, jobText, baseName } from "../lib/format";
  let rows = $state<HistoryEntry[]>([]);
  let q = $state("");
  const load = async () => { try { rows = await api.history(); } catch (e) { toast("error", errText(e)); } };
  onMount(load);
  $effect(() => { app.running; if (!app.running) load(); });
  const shown = $derived(rows.filter((r) => !q || (r.sourcePath + r.message).toLowerCase().includes(q.toLowerCase())));
  async function open(p: string | null, reveal: boolean) { if (p) try { await api.openPath(p, reveal); } catch (e) { toast("error", errText(e)); } }
  async function clear() { await api.clearHistory(); rows = []; }
</script>
<div class="page">
  <div class="row"><input type="text" placeholder="Filter…" bind:value={q} style="max-width:320px" /><span style="flex:1"></span><button class="danger" onclick={clear} disabled={!rows.length}>Clear history</button></div>
  <div class="card" style="padding:0"><table data-testid="history">
    <thead><tr><th>When</th><th>Source</th><th>Standard</th><th>Result</th><th>Output</th><th>Time</th><th></th></tr></thead>
    <tbody>
      {#each shown as r (r.id)}<tr data-output={r.outputPath ?? ""}>
        <td>{new Date(r.startedAt).toLocaleString()}</td><td title={r.sourcePath}>{baseName(r.sourcePath)}</td><td>{r.standard}</td>
        <td><span class="chip {r.status === 'failed' || r.status === 'canceled' ? 'failed' : r.readiness}">{jobText[r.status]} · {r.readiness}</span><div class="hint">{r.message}</div></td>
        <td>{r.outputPath ? baseName(r.outputPath) : "–"}<div class="hint">{bytes(r.sourceSize)} → {bytes(r.outputSize)}</div></td><td>{ms(r.elapsedMs)}</td>
        <td style="white-space:nowrap"><button class="link" onclick={() => (app.reportJobId = r.id)}>Report</button>
          {#if r.outputPath}<button class="link" onclick={() => open(r.outputPath, false)}>Open</button><button class="link" onclick={() => open(r.outputPath, true)}>Show</button>{/if}</td></tr>
      {:else}<tr><td colspan="7" class="hint">No conversions yet.</td></tr>{/each}
    </tbody></table></div>
</div>
