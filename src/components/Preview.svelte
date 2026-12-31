<script lang="ts">
  import { untrack } from "svelte";
  import { api } from "../lib/api";
  import type { Inspection } from "../lib/types";
  import { selected, errText, app } from "../lib/state.svelte";
  import { overlayRects, trimText, visualSize } from "../lib/overlay";
  import { previewScale } from "../lib/previewscale";
  let view = $state<"original" | "converted" | "side">("original");
  let srcB = $state("");
  let page = $state(1);
  let zoom = $state(1); // relative to fit-page: 1 = the whole page fits the pane
  let src = $state("");
  let err = $state("");
  let geo = $state<Inspection | null>(null);
  let overlay = $state(true);
  let busy = $state(false);
  // measured on the HOST element (never on the scrolling element), so scrollbars appearing or disappearing, and any change of
  // the page inside the pane, cannot change the measurement (CV-AT-024: size/zoom oscillation)
  let hostW = $state(0);
  let hostH = $state(0);
  const SNAP = 4; // ignore sub-4 px jitter of the pane
  const boxW = $derived(Math.floor(hostW / SNAP) * SNAP);
  const boxH = $derived(Math.floor(hostH / SNAP) * SNAP);
  let dpr = $state(typeof window === "undefined" ? 1 : window.devicePixelRatio || 1);
  let natA = $state(0);
  let natB = $state(0);
  const it = $derived(selected());
  const path = $derived(view === "converted" ? it?.outputPath ?? null : it?.path ?? null);
  const pathB = $derived(view === "side" ? it?.outputPath ?? null : null);
  const total = $derived(geo?.pageCount ?? it?.pages ?? 0);
  const pg = $derived(geo?.pages[page - 1]);
  const rects = $derived(overlayRects(pg));
  // the bitmap is rendered at the size it is shown in device pixels (see previewscale.ts)
  const scale = $derived.by(() => {
    const v = visualSize(pg);
    const w = view === "side" ? Math.max(boxW / 2 - 8, 100) : boxW;
    return previewScale(v.w, v.h, w, boxH, zoom, dpr, 24);
  });
  const shownW = (nat: number) => (nat > 0 && Math.abs(nat - scale.cssWidth * dpr) <= 2 ? nat / dpr : scale.cssWidth);
  let token = 0;
  let gtoken = 0;
  // instrumentation read by the idle-stability self-test
  const stats = () => ((window as any).__cindrixPreviewStats ??= { renders: 0, scaleChanges: 0 });
  let lastKey = "";
  $effect(() => {
    const k = `${scale.renderDpi.toFixed(3)}|${scale.cssWidth.toFixed(2)}`;
    untrack(() => { if (lastKey && k !== lastKey) stats().scaleChanges++; lastKey = k; });
  });

  $effect(() => { const b = app.lightboxBack; if (b) { page = b.page; view = b.view; app.lightboxBack = null; } });
  $effect(() => { it?.id; untrack(() => { page = 1; if ((view === "converted" || view === "side") && !it?.outputPath) view = "original"; }); });
  $effect(() => { if ((view === "converted" || view === "side") && !it?.outputPath) view = "original"; });
  $effect(() => {
    const m = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
    const f = () => (dpr = window.devicePixelRatio || 1);
    m.addEventListener("change", f);
    return () => m.removeEventListener("change", f);
  });
  // page geometry first, so the first render is already at the right size
  $effect(() => {
    const p = path;
    const my = ++gtoken;
    if (!p) { geo = null; return; }
    api.pageGeometry(p).then((g) => { if (my === gtoken) geo = g; }).catch((e) => { if (my === gtoken) { geo = null; err = errText(e); } });
  });
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const p = path, pb = pathB, pn = page, d = scale.renderDpi, ready = !!geo && boxW > 0;
    clearTimeout(timer);
    if (!pb) srcB = "";
    if (!p) { src = ""; err = ""; return; }
    if (!ready) return;
    const my = ++token;
    // short debounce so dragging the window edge or repeated zoom clicks do not queue a render per step
    timer = setTimeout(() => {
      busy = true;
      stats().renders++;
      Promise.all([api.preview(p, pn, d), pb ? api.preview(pb, pn, d) : Promise.resolve("")])
        .then(([a, b]) => { if (my === token) { src = a; srcB = b; err = ""; } })
        .catch((e) => { if (my === token) { src = ""; err = errText(e); } })
        .finally(() => { if (my === token) busy = false; });
    }, 120);
    return () => clearTimeout(timer);
  });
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
  <span class="hint renderstate" data-testid="render-state" aria-live="polite">{busy ? "Rendering…" : ""}</span>
</div>
<div class="previewhost" bind:clientWidth={hostW} bind:clientHeight={hostH}>
<div class="preview" data-testid="preview">
  {#if !path}<p class="hint" style="margin:auto">Select a file in the queue to preview it.</p>
  {:else if err}<p class="err" style="margin:auto;padding:10px">{err}</p>
  {:else if src}
    <div class="pvwrap" style="width:{shownW(natA)}px">
      <img {src} style="width:100%" alt="Page {page} preview" onload={(e) => (natA = (e.currentTarget as HTMLImageElement).naturalWidth)} />
      {#if overlay}{#each rects as r}<div class="ov {r.cls}" style={r.s}></div>{/each}{/if}
    </div>
    {#if srcB}<div class="pvwrap" data-testid="preview-b" style="width:{shownW(natB)}px"><img src={srcB} style="width:100%" alt="Converted page {page}" onload={(e) => (natB = (e.currentTarget as HTMLImageElement).naturalWidth)} /></div>{/if}
  {/if}
</div>
</div>
<div class="hint" style="padding:3px 10px" data-testid="trim-text">{trimText(pg)}</div>
<div class="hint" style="padding:3px 10px">Preview is an RGB rendering by Ghostscript, not a colour proof. Cyan = TrimBox, magenta dashed = BleedBox.</div>
