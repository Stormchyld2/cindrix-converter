/** Exact printing-condition identification for FOGRA conditions. FOGRA39, FOGRA29, FOGRA51 and FOGRA52 are different
 *  conditions: one is never accepted for another, so a printer that names FOGRA51 is not satisfied by "ISO Coated v2". */
export function fogra(text: string): string | null {
  const t = text.toLowerCase();
  const m = t.match(/fogra\s*-?\s*(\d{2})/);
  if (m) return m[1];
  if (/pso\s*coated\s*v3|psocoated_v3/.test(t)) return "51";
  if (/pso\s*uncoated\s*v3|psouncoated_v3/.test(t)) return "52";
  if (/iso\s*coated\s*v2|isocoated_v2/.test(t)) return "39";
  if (/pso\s*uncoated\s*iso\s*12647|psouncoated_iso12647|pso\s*uncoated\s*\(?iso/.test(t)) return "29";
  return null;
}

/** Returns a warning when the printer documents a FOGRA condition and the selected profile is a different (or unidentified) one. */
export function fograMismatch(hint: string, selected: string): string | null {
  const want = fogra(hint);
  if (!want) return null;
  const have = fogra(selected);
  if (have === want) return null;
  return have
    ? `The printer names FOGRA${want}, but the selected profile is identified as FOGRA${have}. They are different printing conditions and are not interchangeable.`
    : `The printer names FOGRA${want}, but the selected profile cannot be identified as FOGRA${want}.`;
}
