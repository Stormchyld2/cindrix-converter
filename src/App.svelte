<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { app, loadAll, dismissToast, toast, errText, type Screen } from "./lib/state.svelte";
  import { selftestRun } from "./lib/selftest";
  import Convert from "./screens/Convert.svelte";
  import Preflight from "./screens/Preflight.svelte";
  import Profiles from "./screens/Profiles.svelte";
  import Recipes from "./screens/Recipes.svelte";
  import Icc from "./screens/Icc.svelte";
  import Settings from "./screens/Settings.svelte";
  import History from "./screens/History.svelte";
  import ReportModal from "./components/ReportModal.svelte";

  const tabs: [Screen, string][] = [["convert", "Convert"], ["preflight", "Preflight"], ["profiles", "Profiles"], ["recipes", "Recipes"], ["icc", "ICC & Color"], ["settings", "Settings"], ["history", "History"]];
  let win: ReturnType<typeof getCurrentWindow> | null = null;
  onMount(async () => {
    try { win = getCurrentWindow(); } catch { win = null; }
    try {
      await loadAll();
      if (app.info?.selftest) selftestRun();
    } catch (e) {
      toast("error", "Startup failed: " + errText(e), 0);
    }
  });
</script>

<div class="app">
  <div class="titlebar">
    <div class="brand" data-tauri-drag-region>
      <svg class="logo" viewBox="0 0 24 24" aria-hidden="true"><polygon points="12,1 22,6.5 22,17.5 12,23 2,17.5 2,6.5" fill="#1f5fd6"/><text x="12" y="16.5" font-size="12" font-weight="700" text-anchor="middle" fill="#fff" font-family="Segoe UI,sans-serif">C</text></svg>
      <span>CINDRIX CONVERTER</span>
    </div>
    <nav class="nav" aria-label="Main">
      {#each tabs as [id, label]}
        <button class:on={app.screen === id} data-nav={id} onclick={() => (app.screen = id)}>{label}</button>
      {/each}
    </nav>
    <div class="drag" data-tauri-drag-region></div>
    <div class="winctl">
      <button aria-label="Minimize" onclick={() => win?.minimize()}>&#8211;</button>
      <button aria-label="Maximize" onclick={() => win?.toggleMaximize()}>&#9633;</button>
      <button class="close" aria-label="Close" onclick={() => win?.close()}>&#10005;</button>
    </div>
  </div>
  <div class="main">
    {#if app.engine && !app.engine.ok}
      <div class="banner" role="alert" data-testid="engine-error">Ghostscript engine unavailable: {app.engine.error} Conversion is disabled. Preflight of existing files still works. See Settings → Engine.</div>
    {:else if app.engine?.engine && !app.engine.engine.tested}
      <div class="banner warn">Bundled Ghostscript {app.engine.engine.version} differs from the tested version {app.info?.testedGs}. Conversions run, but results are less verified.</div>
    {/if}
    {#if !app.ready}
      <div class="page">Loading…</div>
    {:else if app.screen === "convert"}<Convert />
    {:else if app.screen === "preflight"}<Preflight />
    {:else if app.screen === "profiles"}<Profiles />
    {:else if app.screen === "recipes"}<Recipes />
    {:else if app.screen === "icc"}<Icc />
    {:else if app.screen === "settings"}<Settings />
    {:else}<History />{/if}
  </div>
  <div class="toasts" aria-live="polite">
    {#each app.toasts as t (t.id)}
      <div class="toast {t.kind}"><span>{t.text}</span><button aria-label="Dismiss" onclick={() => dismissToast(t.id)}>✕</button></div>
    {/each}
  </div>
  {#if app.reportJobId}<ReportModal />{/if}
</div>
