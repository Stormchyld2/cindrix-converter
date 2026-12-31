<script lang="ts">
  // A numeric setting edited locally and committed once (CV-AT-026). Typing, selection replacement, paste and the spinner
  // never write the half-typed text into the shared settings, so nothing reactive (profile deviations, validation, the
  // settings list) re-runs per keystroke and focus/caret are untouched. The value is validated and committed on Enter, on
  // leaving the field, or when the spinner changes it.
  let {
    value = $bindable<number | null>(0),
    min = 0,
    max = 1_000_000,
    step = 1,
    integer = true,
    emptyAs = 0 as number | null,
    label,
    width = 76,
    id,
    testid,
    disabled = false,
    oncommit,
  }: {
    value: number | null;
    min?: number;
    max?: number;
    step?: number | "any";
    integer?: boolean;
    /** what an emptied field means: a number (e.g. 0 = not checked) or null (no value) */
    emptyAs?: number | null;
    label: string;
    width?: number;
    id?: string;
    testid?: string;
    disabled?: boolean;
    oncommit?: () => void;
  } = $props();
  let text = $state(value == null ? "" : String(value));
  let focused = $state(false);
  let err = $state("");
  // follow external changes (profile restore, another file selected) unless the user is mid-edit
  $effect(() => {
    const v = value;
    if (!focused) { text = v == null ? "" : String(v); err = ""; }
  });
  function validate(t: string): { ok: true; v: number | null } | { ok: false; why: string } {
    const s = t.trim();
    if (s === "") return { ok: true, v: emptyAs };
    const n = Number(s);
    if (!Number.isFinite(n)) return { ok: false, why: "Enter a number" };
    if (integer && !Number.isInteger(n)) return { ok: false, why: "Enter a whole number" };
    if (n < min) return { ok: false, why: `Minimum is ${min}` };
    if (n > max) return { ok: false, why: `Maximum is ${max}` };
    return { ok: true, v: n };
  }
  function commit() {
    const r = validate(text);
    if (!r.ok) { err = r.why; return; }
    err = "";
    if (r.v !== value) { value = r.v; oncommit?.(); }
    text = r.v == null ? "" : String(r.v);
  }
  function revert() { text = value == null ? "" : String(value); err = ""; }
</script>
<input
  {id}
  type="number"
  inputmode="decimal"
  {min}
  {max}
  {step}
  {disabled}
  style="width:{width}px"
  class:invalid={!!err}
  aria-label={label}
  aria-invalid={err ? "true" : undefined}
  data-testid={testid}
  value={text}
  oninput={(e) => (text = (e.currentTarget as HTMLInputElement).value)}
  onfocus={() => (focused = true)}
  onblur={() => { focused = false; commit(); if (err) revert(); }}
  onchange={commit}
  onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); commit(); } else if (e.key === "Escape") { revert(); } }}
/>
{#if err}<span class="err" role="alert" style="font-size:12px">{err}</span>{/if}
<style>
  input.invalid { outline: 1px solid var(--bad, #ff6b6b); }
</style>
