<script lang="ts">
  import type { FontOutcome } from "../lib/types";
  let { fonts }: { fonts: FontOutcome[] } = $props();
  const label: Record<FontOutcome["outcome"], string> = {
    retained: "Embedded in the source, retained",
    embeddedByEngine: "Embedded by the engine",
    substituted: "Substituted",
    couldNotEmbed: "Could not be embedded",
    prohibited: "Licence flags prohibit embedding",
    missingInOutput: "Not found in the output",
  };
  const cls = (o: FontOutcome["outcome"]) => (o === "retained" ? "pass" : o === "embeddedByEngine" ? "pass" : o === "substituted" ? "warn" : "fail");
</script>
<table data-testid="font-table"><thead><tr><th>Font</th><th>Type</th><th>Source</th><th>Result</th><th>Output font</th><th>Embedding permission</th><th>Pages</th></tr></thead><tbody>
  {#each fonts as f}
    <tr><td>{f.name}</td><td>{f.subtype}{f.fontFile ? ` · ${f.fontFile}` : ""}</td>
      <td>{f.sourceEmbedded ? (f.sourceSubset ? "embedded subset" : "embedded") : "not embedded"}</td>
      <td><span class="chip {cls(f.outcome)}">{label[f.outcome]}</span><div class="hint">{f.note}</div></td>
      <td>{f.substitutedWith ? `replaced by ${f.substitutedWith}` : f.outputName ? `${f.outputName}${f.outputSubset ? " (subset)" : ""}` : "–"}</td>
      <td>{f.embedPermission ?? "not recorded in this font format"}</td>
      <td>{f.pages.slice(0, 12).join(", ")}{f.pages.length > 12 ? "…" : ""}</td></tr>
  {/each}
</tbody></table>
