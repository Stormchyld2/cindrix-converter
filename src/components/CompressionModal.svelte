<script lang="ts">
  import type { Compression, ImageClass } from "../lib/types";
  let { value, onsave, onclose }: { value: Compression; onsave: (c: Compression) => void; onclose: () => void } = $props();
  let c = $state<Compression>(JSON.parse(JSON.stringify(value)));
  const classes: ["color" | "gray" | "mono", string][] = [["color", "Colour images"], ["gray", "Grayscale images"], ["mono", "Monochrome images"]];
  function save() { c.preset = "custom"; onsave($state.snapshot(c) as Compression); }
</script>
<div class="modal-bg" role="dialog" aria-modal="true" aria-label="Custom compression">
  <div class="modal" style="width:min(760px,94vw)">
    <header>Custom compression <span class="hint">Images are only ever downsampled, never upsampled. An image is downsampled to the target ppi only when it is above target × trigger factor.</span></header>
    <div class="content">
      <table>
        <thead><tr><th>Class</th><th>Downsample</th><th>Target ppi</th><th title="An image is only downsampled when its resolution is above target ppi × this factor (1.5 = 50% above the target)">Trigger factor (×)</th><th title="Calculated: target ppi × trigger factor">Downsampled above</th><th>Method</th><th>Codec</th><th>JPEG Q</th></tr></thead>
        <tbody>
          {#each classes as [k, label]}
            {@const ic = c[k] as ImageClass}
            <tr>
              <td>{label}</td>
              <td><input type="checkbox" bind:checked={ic.downsample} /></td>
              <td><input type="number" min="30" max="2400" bind:value={ic.resolution} /></td>
              <td><input type="number" min="1" max="4" step="0.05" bind:value={ic.threshold} aria-label="{label} trigger factor" /></td>
              <td data-testid="trigger-{k}">{Math.round((ic.resolution || 0) * (ic.threshold || 0))} ppi <span class="hint">({ic.resolution || 0} × {ic.threshold || 0})</span></td>
              <td><select bind:value={ic.method}><option value="bicubic">Bicubic</option><option value="average">Average</option><option value="subsample">Subsample</option></select></td>
              <td>{#if k === "mono"}Flate{:else}<select bind:value={ic.codec}><option value="auto">Auto</option><option value="flate">Lossless (Flate)</option><option value="jpeg">JPEG</option></select>{/if}</td>
              <td>{#if ic.codec === "jpeg" && k !== "mono"}<input type="number" min="0.05" max="2" step="0.05" bind:value={ic.qfactor} />{:else}–{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <footer><button onclick={onclose}>Cancel</button><button class="primary" onclick={save}>Apply</button></footer>
  </div>
</div>
