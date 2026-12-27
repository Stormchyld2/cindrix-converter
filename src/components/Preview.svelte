<script lang="ts">
  import { untrack } from "svelte";
  import { api } from "../lib/api";
  import type { Inspection } from "../lib/types";
  import { selected, errText, toast, app } from "../lib/state.svelte";
  import { overlayRects, trimText } from "../lib/overlay";
  let view = $state<"original" | "converted" | "side">("original");
  let srcB = $state("");
  let page = $state(1);
  let zoom = $state(1); // multiplier of 72 dpi*… fit is 1
  let src = $state("");
  let err = $state("");
  let geo = $state<Inspection | null>(null);
  let overlay = $state(true);
  let busy = $state(false);
  const it = $derived(selected());
  const path = $derived(view === "converted" ? it?.outputPath ?? null : it?.path ?? null);
  const pathB = $derived(view === "side" ? it?.outputPath ?? null : null);
  const total = $derived(geo?.pageCount ?? it?.pages ?? 0);
  const dpi = $derived(Math.round(72 * zoom));
  let token = 0;

  $effect(() => { const b = app.lightboxBack; if (b) { page = b.page; view = b.view; app.lightboxBack = null; } });
  $effect(() => { it?.id; untrack(() => { page = 1; if ((view === "converted" || view === "side") && !it?.outputPath) view = "original"; }); });
  $effect(() => { if ((view === "converted" || view === "side") && !it?.outputPath) view = "original"; });
  $effect(() => {
    const p = path;
    const pg = page;
    const d = dpi;
    const pb = pathB;
    if (!pb) srcB = "";
    else api.preview(pb, pg, d).then((i) => (srcB = i)).catch((e) => (err = errText(e)));
    if (!p) { src = ""; geo = null; err = ""; return; }
    const my = ++token;
    busy = true;
    Promise.all([api.preview(p, pg, d), api.pageGeometry(p)])
      .then(([img, g]) => { if (my === token) { src = img; geo = g; err = ""; } })
      .catch((e) => { if (my === token) { src = ""; err = errText(e); } })
      .finally(() => { if (my === token) busy = false; });
  });
  const pg = $derived(geo?.pages[page - 1]);
  const rects = $derived(overlayRects(pg));
</script>
<div class="tools">
  <div class="seg">
    <button class:on={view === "original"} onclick={() => (view = "original")}>Original</button>
    <button class:on={view === "converted"} disabled={!it?.outputPath} onclick={() => (view = "converted")}>Converted</button>
    <button class:on={view === "side"} disabled={!it?.outputPath} onclick={() => (view = "side")}>Side by side</button>
  </div>
  <button class="icon" aria-label="Zoom out" onclick={() => (zoom = Math.max(0.25, zoom / 1.25))}>−</button>
  <button class="icon" aria-label="Zoom in" onclick={() => (zoom = Math.min(4, zoom * 1.25))}>+</button>
  <button class="icon" onclick={() => (zoom = 1)}>Fit</button>
  <button class="icon" aria-label="Previous page" disabled={page <= 1} onclick={() => page--}>‹</button>
  <span>{page} of {total || 0}</span>
  <button class="icon" aria-label="Next page" disabled={page >= total} onclick={() => page++}>›</button>
  <label class="hint"><input type="checkbox" bind:checked={overlay} /> Trim/bleed</label>
  <button class="icon" data-testid="expand-compare" disabled={!it} onclick={() => (app.lightbox = { page, view })}>⤢ Expand</button>
</div>
<div class="preview" data-testid="preview">
  {#if !path}<p class="hint" style="margin:auto">Select a file in the queue to preview it.</p>
  {:else if err}<p class="err" style="margin:auto;padding:10px">{err}</p>
  {:else if src}
    <div class="pvwrap">
      <img {src} class:fit={zoom === 1} alt="Page {page} preview" />
      {#if overlay}{#each rects as r}<div class="ov {r.cls}" style={r.s}></div>{/each}{/if}
    </div>
    {#if srcB}<div class="pvwrap" data-testid="preview-b"><img src={srcB} class:fit={zoom === 1} alt="Converted page {page}" /></div>{/if}
  {/if}
</div>
<div class="hint" style="padding:3px 10px" data-testid="trim-text">{trimText(pg)}</div>
<div class="hint" style="padding:3px 10px">Preview is an RGB rendering by Ghostscript, not a colour proof. Cyan = TrimBox, magenta dashed = BleedBox.{#if busy} Rendering…{/if}</div>
