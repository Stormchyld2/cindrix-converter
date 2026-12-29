<script lang="ts">
  import type { CheckResult } from "../lib/types";
  import { statusText } from "../lib/format";
  let { checks, compact = false }: { checks: CheckResult[]; compact?: boolean } = $props();
  const order: Record<string, number> = { fail: 0, warning: 1, cannotVerify: 2, pass: 3, notApplicable: 4 };
  const sorted = $derived([...checks].sort((a, b) => order[a.status] - order[b.status]));
</script>
<div class="checks" data-testid="checks">
  {#each sorted as c (c.id)}
    <div class="crow" title={c.evidence.join("\n")}>
      <span><span class="chip {c.status}">{statusText[c.status]}</span></span>
      <div>
        <div class="t">{c.title}{#if c.againstConfig} <span class="hint" title="This verdict compares the file with the settings you selected; changing the settings can change it.">· measured against your selected settings</span>{/if}</div>
        <div class="r">{c.reason}{#if !compact && c.measured} — measured: {c.measured}{/if}{#if !compact && c.expected} · expected: {c.expected}{/if}</div>
        {#if c.evidence.length}<details class="ev" data-testid="evidence"><summary>{c.evidence.length} detail(s): pages, images and measurements</summary><ul>{#each c.evidence as e}<li>{e}</li>{/each}</ul></details>{/if}
      </div>
    </div>
  {:else}
    <div class="crow"><span></span><div class="r">No checks yet. Run preflight.</div></div>
  {/each}
</div>
