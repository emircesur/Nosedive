export function samples16(input: Float32Array): number[] {
  if (input.length < 1600 || input.length > 480000) throw Error("duration");
  return Array.from(input, (f) =>
    Math.round(Math.min(1, Math.max(-1, f)) * 32767),
  );
}
export function doubleEscape(previous: number, now: number) {
  return previous >= 0 && now - previous >= 0 && now - previous <= 1000;
}
export function speechAllowed(source: string, consent: boolean) {
  return consent && source !== "chat";
}
export function tick(t: number) {
  return 7 * Math.exp(-4 * t) * Math.sin(20 * t) + 1.5 * Math.sin(t * 7);
}
/** Whisper reports silence as blank text or a bracketed label such as [BLANK_AUDIO]. */
export function spoken(transcript: string) {
  return !!transcript
    .replace(/\[[^\]]*\]|\([^)]*\)|\*[^*]*\*/g, "")
    .replace(/[^\p{L}\p{N}]+/gu, "");
}
/** Turn dictated steps into the rule syntax. "press Search, then press New." → "press Search > press New" */
export function dictatedSteps(transcript: string) {
  return transcript
    .trim()
    .replace(/[.!?…]+$/u, "")
    .split(/[\s,.;]+(?:ve\s+sonra|ardından|sonra|and\s+then|then)[\s,]+/iu)
    .map((step) => step.trim())
    .filter(Boolean)
    .join(" > ");
}
