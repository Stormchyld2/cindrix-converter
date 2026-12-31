<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { app, selected, errText } from "../lib/state.svelte";
  import type { Inspection } from "../lib/types";
  import { overlayRects, visualSize } from "../lib/overlay";

  type View = "original" | "converted" | "side";
  const it = $derived(selected());
  let view = $state<View>(app.lightbox?.view ?? "side");
  let page = $state(app.lightbox?.page ?? 1);
  let mode = $state<"fitPage" | "fitWidth" | "actual" | "custom">("fitPage");
  let customDpi = $state(96);
  let showTrim = $state(true), showBleed = $state(true), showSafe = $state(false);
  let safeIn = $state(0.25);
  let srcA = $state(""), srcB = $state("");
  let geoA = $state<Inspection | null>(null), geoB = $state<Inspection | null>(null);
  let err = $state("");
  let busy = $state(false);
  let root: HTMLDivElement;
  let paneA = $state<HTMLDivElement | null>(null), paneB = $state<HTMLDivElement | null>(null);
  let paneW = $state(800), paneH = $state(600);
  let cross = $state<{ fx: number; fy: number } | null>(null);
  let syncing = false;

  const hasOut = $derived(!!it?.outputPath);
  const pathA = $derived(view === "converted" ? it?.outputPath ?? null : it?.path ?? null);
  const pathB = $derived(view === "side" ? it?.outputPath ?? null : null);
  const total = $derived(geoA?.pageCount ?? it?.pages ?? 0);
  const pgA = $derived(geoA?.pages[page - 1]);
  const pgB = $derived(geoB?.pages[page - 1]);
  const sizeA = $derived(visualSize(pgA));
  const cssDpi = $derived.by(() => {
    const pad = 24;
    if (mode === "actual") return 96;
    if (mode === "custom") return customDpi;
    if (mode === "fitWidth") return Math.max(24, ((paneW - pad) / sizeA.w) * 72);
    return Math.max(24, Math.min(((paneW - pad) / sizeA.w) * 72, ((paneH - pad) / sizeA.h) * 72));
  });
  let dpr = $state(window.devicePixelRatio || 1);
  // render at exactly the device pixels the page occupies and show 1:1 (no browser resampling); see previewscale.ts
  const devW = $derived(Math.max(1, Math.round((sizeA.w / 72) * cssDpi * dpr)));
  const cssW = $derived(devW / dpr);
  const renderDpi = $derived(Math.max(24, Math.min(400, (devW / sizeA.w) * 72)));
  const widthB = $derived(Math.round((visualSize(pgB ?? pgA).w / 72) * cssDpi * dpr) / dpr);
  const zoomPct = $derived(Math.round((cssDpi / 96) * 100));
  const label = (v: View) => (v === "original" ? "Original" : "Converted");

  let token = 0;
  $effect(() => {
    const a = pathA, b = pathB, pg = page, d = renderDpi;
    const my = ++token;
    busy = true;
    ((window as any).__cindrixCompareStats ??= { renders: 0 }).renders++;
    err = "";
    const jobs: Promise<unknown>[] = [];
    if (a) jobs.push(Promise.all([api.preview(a, pg, d), api.pageGeometry(a)]).then(([i, g]) => { if (my === token) { srcA = i; geoA = g; } }));
    else { srcA = ""; geoA = null; }
    if (b) jobs.push(Promise.all([api.preview(b, pg, d), api.pageGeometry(b)]).then(([i, g]) => { if (my === token) { srcB = i; geoB = g; } }));
    else { srcB = ""; geoB = null; }
    Promise.all(jobs).catch((e) => { if (my === token) err = errText(e); }).finally(() => { if (my === token) busy = false; });
  });

  function measure() {
    const p = paneA;
    if (p) { paneW = p.clientWidth; paneH = p.clientHeight; }
  }
  onMount(() => {
    root.focus();
    measure();
    const ro = new ResizeObserver(measure);
    if (paneA) ro.observe(paneA);
    const m = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
    const f = () => (dpr = window.devicePixelRatio || 1);
    m.addEventListener("change", f);
    return () => { ro.disconnect(); m.removeEventListener("change", f); };
  });

  function close() { app.lightboxBack = { page, view }; app.lightbox = null; }
  const go = (d: number) => { page = Math.min(Math.max(1, page + d), Math.max(1, total)); };
  const setView = (v: View) => { if (v !== "original" && !hasOut) return; view = v; };
  function zoomBy(f: number) { customDpi = Math.max(24, Math.min(400, Math.round(cssDpi * f))); mode = "custom"; }
  function key(e: KeyboardEvent) {
    const k = e.key;
    if (k === "Escape") { e.preventDefault(); close(); }
    else if (k === "ArrowRight" || k === "PageDown") { e.preventDefault(); go(1); }
    else if (k === "ArrowLeft" || k === "PageUp") { e.preventDefault(); go(-1); }
    else if (k === "Home") go(-9999);
    else if (k === "End") go(9999);
    else if (k === "+" || k === "=") zoomBy(1.25);
    else if (k === "-") zoomBy(0.8);
    else if (k === "0") mode = "fitPage";
    else if (k === "1") mode = "actual";
    else if (k === "w" || k === "W") mode = "fitWidth";
    else if (k === "o" || k === "O") setView("original");
    else if (k === "c" || k === "C") setView("converted");
    else if (k === "s" || k === "S") setView("side");
    else if (k === "t" || k === "T") showTrim = !showTrim;
    else if (k === "b" || k === "B") showBleed = !showBleed;
  }

  // synchronized pan: scroll position is mirrored as a fraction of the scrollable range
  function onScroll(from: HTMLDivElement | null, to: HTMLDivElement | null) {
    if (syncing || !from || !to) return;
    syncing = true;
    const fx = from.scrollWidth > from.clientWidth ? from.scrollLeft / (from.scrollWidth - from.clientWidth) : 0;
    const fy = from.scrollHeight > from.clientHeight ? from.scrollTop / (from.scrollHeight - from.clientHeight) : 0;
    to.scrollLeft = fx * Math.max(0, to.scrollWidth - to.clientWidth);
    to.scrollTop = fy * Math.max(0, to.scrollHeight - to.clientHeight);
    requestAnimationFrame(() => (syncing = false));
  }
  // same region of both documents: the pointer position is shown on both pages
  function move(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    cross = { fx: (e.clientX - r.left) / r.width, fy: (e.clientY - r.top) / r.height };
  }
  const rectsA = $derived(overlayRects(pgA, showSafe ? safeIn : 0).filter((r) => (r.cls === "trim" && showTrim) || (r.cls === "bleed" && showBleed) || (r.cls === "safe" && showSafe)));
  const rectsB = $derived(overlayRects(pgB, showSafe ? safeIn : 0).filter((r) => (r.cls === "trim" && showTrim) || (r.cls === "bleed" && showBleed) || (r.cls === "safe" && showSafe)));
</script>
<svelte:window onkeydown={key} />
<div class="lightbox" role="dialog" aria-modal="true" aria-label="Comparison" tabindex="-1" bind:this={root} data-testid="lightbox">
  <header>
    <div class="seg">
      <button class:on={view === "original"} onclick={() => setView("original")}>Original</button>
      <button class:on={view === "converted"} disabled={!hasOut} onclick={() => setView("converted")}>Converted</button>
      <button class:on={view === "side"} disabled={!hasOut} onclick={() => setView("side")}>Side by side</button>
    </div>
    <button class="icon" aria-label="First page" onclick={() => go(-9999)} disabled={page <= 1}>⏮</button>
    <button class="icon" aria-label="Previous page" onclick={() => go(-1)} disabled={page <= 1}>‹</button>
    <span data-testid="lb-page">Page {page} of {total || 0}</span>
    <button class="icon" aria-label="Next page" onclick={() => go(1)} disabled={page >= total}>›</button>
    <button class="icon" aria-label="Last page" onclick={() => go(9999)} disabled={page >= total}>⏭</button>
    <span class="sep"></span>
    <button class="icon" aria-label="Zoom out" onclick={() => zoomBy(0.8)}>−</button>
    <span data-testid="lb-zoom" style="min-width:48px;text-align:center">{zoomPct}%</span>
    <button class="icon" aria-label="Zoom in" onclick={() => zoomBy(1.25)}>+</button>
    <button class:primary={mode === "fitPage"} onclick={() => (mode = "fitPage")}>Fit page</button>
    <button class:primary={mode === "fitWidth"} onclick={() => (mode = "fitWidth")}>Fit width</button>
    <button class:primary={mode === "actual"} onclick={() => (mode = "actual")}>100%</button>
    <span class="sep"></span>
    <label class="hint"><input type="checkbox" bind:checked={showTrim} /> Trim</label>
    <label class="hint"><input type="checkbox" bind:checked={showBleed} /> Bleed</label>
    <label class="hint"><input type="checkbox" bind:checked={showSafe} /> Safe area</label>
    {#if showSafe}<input type="number" step="0.0625" min="0.0625" max="1" style="width:70px" bind:value={safeIn} aria-label="Safe area inches" /><span class="hint">in</span>{/if}
    <span style="flex:1"></span>
    <span class="hint renderstate" data-testid="lb-render-state" aria-live="polite">{busy ? "Rendering…" : ""}</span>
    <button onclick={close} data-testid="lb-close">Close (Esc)</button>
  </header>
  <div class="panes" class:two={view === "side"}>
    {#if err}<p class="err" style="margin:auto;padding:12px">{err}</p>{:else}
    <div class="pane-wrap">
      <div class="plabel">{view === "converted" ? "Converted" : "Original"}{pgA ? ` · ${(visualSize(pgA).w / 72).toFixed(3)} × ${(visualSize(pgA).h / 72).toFixed(3)} in` : ""}</div>
      <div class="pane" bind:this={paneA} onscroll={() => onScroll(paneA, paneB)}>
        {#if srcA}
          <div class="pg" style="width:{cssW}px" onmousemove={move} onmouseleave={() => (cross = null)} role="presentation">
            <img src={srcA} alt="{label(view === 'converted' ? 'converted' : 'original')} page {page}" draggable="false" />
            {#each rectsA as r}<div class="ov {r.cls}" style={r.s}></div>{/each}
            {#if cross}<div class="cross" style="left:{cross.fx * 100}%;top:{cross.fy * 100}%"></div>{/if}
          </div>
        {/if}
      </div>
    </div>
    {#if view === "side"}
      <div class="pane-wrap">
        <div class="plabel">Converted{pgB ? ` · ${(visualSize(pgB).w / 72).toFixed(3)} × ${(visualSize(pgB).h / 72).toFixed(3)} in` : ""}</div>
        <div class="pane" bind:this={paneB} onscroll={() => onScroll(paneB, paneA)}>
          {#if srcB}
            <div class="pg" style="width:{widthB}px" onmousemove={move} onmouseleave={() => (cross = null)} role="presentation" data-testid="lb-b">
              <img src={srcB} alt="Converted page {page}" draggable="false" />
              {#each rectsB as r}<div class="ov {r.cls}" style={r.s}></div>{/each}
              {#if cross}<div class="cross" style="left:{cross.fx * 100}%;top:{cross.fy * 100}%"></div>{/if}
            </div>
          {/if}
        </div>
      </div>
    {/if}
    {/if}
  </div>
  <footer class="hint">RGB rendering by Ghostscript for visual comparison; not a colour proof or soft proof. Cyan = TrimBox, magenta dashed = BleedBox, green dotted = safe-area guide. Keys: ←/→ page, +/− zoom, 0 fit page, W fit width, 1 100%, O/C/S view, T/B overlays, Esc close.</footer>
</div>
<style>
  .lightbox { position: fixed; inset: 0; z-index: 60; background: #05070bf2; display: flex; flex-direction: column; outline: none; }
  header { flex: none; display: flex; flex-wrap: wrap; gap: 6px; align-items: center; padding: 8px 12px; border-bottom: 1px solid var(--line); background: #0a0d13; }
  .renderstate { display: inline-block; min-width: 6.5em; white-space: nowrap; }
  .sep { width: 1px; align-self: stretch; background: var(--line); margin: 0 4px; }
  .panes { flex: 1 1 0; min-height: 0; overflow: hidden; display: grid; grid-template-rows: minmax(0, 1fr); grid-template-columns: minmax(0, 1fr); gap: 8px; padding: 8px; }
  .panes.two { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); }
  .pane-wrap { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .plabel { font-weight: 600; padding: 2px 4px 4px; color: var(--dim); }
  .pane { flex: 1; min-height: 0; overflow: auto; background: #090c12; border: 1px solid var(--line); border-radius: 6px; padding: 8px; }
  .pg { position: relative; margin: 0 auto; }
  .pg img { width: 100%; display: block; background: #fff; }
  .ov { position: absolute; pointer-events: none; border: 1px solid; }
  .ov.trim { border-color: #2fd0ff; } .ov.bleed { border-color: #ff5ac8; border-style: dashed; } .ov.safe { border-color: #3bd16f; border-style: dotted; }
  .cross { position: absolute; width: 18px; height: 18px; margin: -9px 0 0 -9px; border: 2px solid #ffd23b; border-radius: 50%; pointer-events: none; }
  footer { flex: none; max-height: 20vh; overflow: auto; padding: 4px 12px 10px; overflow-wrap: anywhere; line-height: 1.35; }
</style>
