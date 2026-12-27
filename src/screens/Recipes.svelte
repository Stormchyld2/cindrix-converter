<script lang="ts">
  import { api, pickFile, saveAs } from "../lib/api";
  import { app, applyRecipe, effectiveOptions, errText, refreshRecipes, selected, toast } from "../lib/state.svelte";
  import type { Options, Recipe } from "../lib/types";
  import { standardLabel } from "../lib/format";

  let selId = $state<string | null>(null);
  let renaming = $state<string | null>(null);
  let newName = $state("");
  let confirmDelete = $state(false);
  const list = $derived(app.recipes);
  const r = $derived(list.find((x) => x.id === selId) ?? list[0]);
  const it = $derived(selected());
  const ready = $derived(app.queue.filter((q) => !q.error && ["queued", "failed", "canceled"].includes(q.state)));

  const q = (x: Recipe) => x.options.compression.preset;
  const printerName = (id: string | null) => (id ? app.presets.find((p) => p.id === id)?.name ?? id : "whichever profile is selected");

  async function fromCurrent() {
    const name = newName.trim();
    if (!name) { toast("warn", "Name the recipe first."); return; }
    const o = structuredClone($state.snapshot(effectiveOptions(it))) as Options;
    const rec: Recipe = { id: "", name, description: `Saved from the settings of ${it?.name ?? "the global settings"}.`, builtin: false, version: 1, printerId: it?.printerId ?? app.settings!.printerId, iccBundledId: null, options: o, created: "", updated: "" };
    try { const s = await api.saveRecipe(rec); await refreshRecipes(); selId = s.id; newName = ""; toast("info", `Saved recipe ${s.name}.`); } catch (e) { toast("error", errText(e)); }
  }
  async function updateFromCurrent() {
    if (!r || r.builtin) return;
    const next: Recipe = { ...JSON.parse(JSON.stringify(r)), options: structuredClone($state.snapshot(effectiveOptions(it))) as Options, printerId: it?.printerId ?? app.settings!.printerId };
    try { await api.saveRecipe(next); await refreshRecipes(); toast("info", `Recipe ${r.name} updated from ${it?.name ?? "the global settings"}.`); } catch (e) { toast("error", errText(e)); }
  }
  async function rename() {
    if (!r || r.builtin || !renaming) return;
    try { await api.saveRecipe({ ...JSON.parse(JSON.stringify(r)), name: renaming }); await refreshRecipes(); renaming = null; } catch (e) { toast("error", errText(e)); }
  }
  async function duplicate() {
    if (!r) return;
    const copy: Recipe = { ...JSON.parse(JSON.stringify(r)), id: "", name: `${r.name} (copy)`, builtin: false, iccBundledId: null };
    let i = 2;
    while (list.some((x) => x.name.toLowerCase() === copy.name.toLowerCase())) copy.name = `${r.name} (copy ${i++})`;
    try { const s = await api.saveRecipe(copy); await refreshRecipes(); selId = s.id; } catch (e) { toast("error", errText(e)); }
  }
  async function del() {
    if (!r || r.builtin) return;
    try { await api.deleteRecipe(r.id); await refreshRecipes(); selId = null; confirmDelete = false; } catch (e) { toast("error", errText(e)); }
  }
  async function setDefault(on: boolean) {
    if (!r) return;
    try { await api.setDefaultRecipe(on ? r.id : null); await refreshRecipes(); } catch (e) { toast("error", errText(e)); }
  }
  async function exp() { if (!r) return; const f = await saveAs(`${r.id}.json`, "json"); if (f) try { await api.exportRecipe(r.id, f); toast("info", "Exported."); } catch (e) { toast("error", errText(e)); } }
  async function imp() { const f = await pickFile("Recipe", ["json"]); if (f) try { const x = await api.importRecipe(f); await refreshRecipes(); selId = x.id; toast("info", `Imported ${x.name}.`); } catch (e) { toast("error", errText(e)); } }
  function apply(items: typeof ready) {
    if (!r) return;
    const n = applyRecipe(items, r);
    if (n) { toast("info", `${r.name} applied to ${n} file(s). Each keeps its own copy of the settings.`); app.screen = "convert"; }
  }
</script>
<div class="page" style="display:grid;grid-template-columns:320px 1fr;gap:12px">
  <div class="card" style="padding:0;overflow:auto" data-testid="recipe-list">
    <div class="hint" style="padding:8px 10px 2px;font-weight:600">Starter recipes</div>
    {#each list.filter((x) => x.builtin) as x}<button style="display:block;width:100%;text-align:left;border:none;border-radius:0;border-bottom:1px solid var(--line);background:{x.id === r?.id ? '#1b2740' : 'none'}" onclick={() => (selId = x.id)}>{x.name}{#if app.defaultRecipeId === x.id} <span class="chip pass">default</span>{/if}{#if x.problems?.length} <span class="chip fail">unusable</span>{/if}</button>{/each}
    <div class="hint" style="padding:8px 10px 2px;font-weight:600">Your recipes</div>
    {#each list.filter((x) => !x.builtin) as x}<button style="display:block;width:100%;text-align:left;border:none;border-radius:0;border-bottom:1px solid var(--line);background:{x.id === r?.id ? '#1b2740' : 'none'}" onclick={() => (selId = x.id)}>{x.name}{#if app.defaultRecipeId === x.id} <span class="chip pass">default</span>{/if}{#if x.problems?.length} <span class="chip fail">unusable</span>{/if}</button>
    {:else}<div class="hint" style="padding:6px 10px">None yet. Save the current settings below.</div>{/each}
    <div style="padding:10px;border-top:1px solid var(--line)">
      <input type="text" placeholder="Name for a new recipe" bind:value={newName} aria-label="New recipe name" data-testid="recipe-name" />
      <button class="primary" style="margin-top:6px" data-testid="recipe-save-current" onclick={fromCurrent}>Save {it ? `${it.name}'s` : "the current"} settings as a recipe</button>
      <button style="margin-top:6px" onclick={imp}>Import recipe…</button>
    </div>
  </div>
  {#if r}
  <div>
    <div class="card"><h4>{r.name} {#if r.builtin}<span class="chip">starter</span>{/if}{#if app.defaultRecipeId === r.id}<span class="chip pass">default for new files</span>{/if}</h4>
      <p>{r.description}</p>
      {#if r.problems?.length}<div class="note warn" data-testid="recipe-problems">{#each r.problems as pr}<div>{pr}</div>{/each}</div>{/if}
      <div class="tools" style="border:none;padding:0 0 8px;flex-wrap:wrap">
        <button class="primary" data-testid="recipe-apply-selected" disabled={!it || !!it.error || !!r.problems?.length} onclick={() => it && apply([it])}>Apply to {it ? it.name : "the selected file"}</button>
        <button data-testid="recipe-apply-queued" disabled={!ready.length || !!r.problems?.length} onclick={() => apply(ready)}>Apply to all {ready.length} waiting file(s)</button>
        <button onclick={() => setDefault(app.defaultRecipeId !== r.id)}>{app.defaultRecipeId === r.id ? "Clear default" : "Use for new files"}</button>
        <button onclick={duplicate}>{r.builtin ? "Duplicate to edit" : "Duplicate"}</button>
        {#if !r.builtin}
          <button onclick={() => { renaming = r.name; }}>Rename</button>
          <button onclick={updateFromCurrent} title="Replace the recipe's settings with the settings of the selected file (or the global settings)">Update from current settings</button>
        {/if}
        <button onclick={exp}>Export</button>
        {#if !r.builtin}<button class="danger" onclick={() => (confirmDelete = true)}>Delete</button>{/if}
      </div>
      {#if renaming !== null}<div class="row"><input type="text" bind:value={renaming} aria-label="Recipe name" /><button class="primary" onclick={rename}>Save name</button><button onclick={() => (renaming = null)}>Cancel</button></div>{/if}
      {#if confirmDelete}<div class="note warn">Delete “{r.name}”? Files already set up with it keep their own settings. <button class="danger" onclick={del}>Delete</button> <button onclick={() => (confirmDelete = false)}>Keep</button></div>{/if}
      <table><tbody>
        <tr><td>Standard</td><td>{standardLabel[r.options.standard]}</td></tr>
        <tr><td>Colour</td><td>{r.options.colorMode}{r.options.icc ? ` · ${r.options.icc.meta?.name || r.options.icc.description}` : ""}</td></tr>
        <tr><td>Quality</td><td>{q(r)}</td></tr>
        <tr><td>Checks</td><td>{r.options.strict ? "strict" : "advisory"}{r.options.tacLimit ? ` · total ink ≤ ${r.options.tacLimit}%` : ""} · transparency {r.options.preserveTransparency ? "kept where the standard allows" : "flattened"}</td></tr>
        <tr><td>Geometry</td><td>{r.options.geometry?.enabled ? "page boxes set from the recipe" : "source boxes preserved"}</td></tr>
        <tr><td>Printer profile</td><td>{printerName(r.printerId)}</td></tr>
      </tbody></table>
      <p class="hint">Applying a recipe gives each file a frozen copy of these settings. Changing or deleting the recipe afterwards does not alter files already set up or jobs already started. The recipe is stored as a plain JSON file in the data folder.</p>
    </div>
  </div>{/if}
</div>
