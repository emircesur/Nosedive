/** Finds sentences in a stream of 32 ms microphone frames. No audio is kept after a sentence. */
import { GEMINI_MODELS, type GeminiModel } from "./gemini.ts";

const LOUD = 0.095;
/** While Nosedive speaks, only a clearly louder voice counts, so it does not hear itself. */
const LOUD_OVER_SPEECH = 0.2;
const LEAD = 8;
const PAUSE = 16;
const MAX = 800;
export type Heard =
  | { kind: "start" }
  | { kind: "noise" }
  | { kind: "sentence"; samples: number[] };

export class Listener {
  private frames: Int16Array[] = [];
  private loud = 0;
  private quiet = 0;
  private started = false;
  /** `over` is set while a reply is being spoken. */
  push(pcm: Int16Array, level: number, over = false): Heard | null {
    this.frames.push(pcm);
    if (level > (over ? LOUD_OVER_SPEECH : LOUD)) {
      this.loud++;
      this.quiet = 0;
    } else this.quiet++;
    if (!this.started) {
      if (this.loud >= (over ? 6 : 4)) {
        this.started = true;
        return { kind: "start" };
      }
      if (this.quiet > 5) {
        this.frames = this.frames.slice(-LEAD);
        this.loud = 0;
      }
      return null;
    }
    if (this.quiet < PAUSE && this.frames.length < MAX) return null;
    const frames = this.frames;
    this.reset();
    const samples = frames.flatMap((f) => Array.from(f));
    return samples.length < 1600
      ? { kind: "noise" }
      : { kind: "sentence", samples };
  }
  reset() {
    this.frames = [];
    this.loud = 0;
    this.quiet = 0;
    this.started = false;
  }
  get talking() {
    return this.started;
  }
}

function plain(text: string) {
  return text
    .toLocaleLowerCase("tr")
    .replace(/i̇/g, "i")
    .replace(/ı/g, "i")
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
}
const STOP = new Set([
  "dur",
  "dur dur",
  "dur dur dur",
  "durdur",
  "hemen dur",
  "acil dur",
  "stop",
  "stop stop",
  "stop it",
  "stop now",
  "emergency stop",
  "canli modu kapat",
  "dinlemeyi birak",
  "stop listening",
]);
/** Only a whole sentence counts, so "durum yaz" is never a stop. */
export const stopWord = (text: string) => STOP.has(plain(text));

const PHANTOMS = [
  "altyazi m k",
  "altyazi",
  "izlediğiniz için teşekkür ederim",
  "izlediğiniz için teşekkürler",
  "abone olmayi unutmayin",
  "thanks for watching",
  "thank you for watching",
  "thank you",
  "you",
  "bye",
];
/** Whisper writes these subtitles when it hears only noise. */
export const phantom = (text: string) => PHANTOMS.includes(plain(text));

/** How speech recognition usually spells "Hey Nose", in Turkish and English. */
const WAKE =
  /^(?:(?:hey|hei|hay|ey) ?(?:nose|noz|nos|nouz|nous|noze|nows|knows|no s|nosedive|nozdayv)|heynoz|heynose)(?: |$)/;
/** `rest` keeps the original spelling of whatever follows the phrase. */
export function wakes(text: string): { hit: boolean; rest: string } {
  const words = text.trim().split(/\s+/);
  for (let n = 1; n <= Math.min(3, words.length); n++) {
    const head = plain(words.slice(0, n).join(" "));
    if (head && WAKE.test(head) && head.match(WAKE)?.[0].length === head.length)
      return {
        hit: true,
        rest: words
          .slice(n)
          .join(" ")
          .replace(/^[\s,.:;!?-]+/, ""),
      };
  }
  return { hit: false, rest: text };
}

/** The microphone picked up the end of a spoken reply. */
export function echoed(heard: string, spoken: string) {
  const a = plain(heard);
  return a.length > 3 && ` ${plain(spoken)} `.includes(` ${a} `);
}
export function clock(ms: number) {
  const s = Math.max(0, Math.floor(ms / 1000));
  const pad = (n: number) => String(n).padStart(2, "0");
  const h = Math.floor(s / 3600);
  return (
    (h ? h + ":" + pad(Math.floor(s / 60) % 60) : Math.floor(s / 60)) +
    ":" +
    pad(s % 60)
  );
}

export type Rule = "now" | "countdown" | "ask";
export type LiveSetup = {
  low: Rule;
  medium: Rule;
  high: Rule;
  research: "now" | "ask";
  seconds: number;
  engine: "duckduckgo" | "google" | "bing";
  together: boolean;
  history: boolean;
  dock: boolean;
  /** Spoken words may answer a question. */
  voice: boolean;
  /** Save every research answer as a file. */
  notes: boolean;
  /** The model may look at the window. */
  look: boolean;
  /** The green pointer that shows what happens on the screen. */
  pointer: boolean;
  /** Answers and lists on a small card on the screen. */
  card: boolean;
  /** Who listens and speaks: this app's own speech settings or Gemini Live. */
  ear: "app" | "gemini";
  gemini: GeminiModel;
  /** Programs with their own rule. Deleting and paying always ask. */
  apps: { app: string; rule: Rule }[];
};
export const liveDefaults: LiveSetup = {
  low: "now",
  medium: "countdown",
  high: "ask",
  research: "now",
  seconds: 1,
  engine: "duckduckgo",
  together: false,
  history: false,
  dock: true,
  voice: true,
  notes: false,
  look: true,
  pointer: true,
  card: true,
  ear: "app",
  gemini: GEMINI_MODELS[0],
  apps: [],
};
/** Damaged or unknown values return to the careful default. */
export function liveSetup(raw: unknown): LiveSetup {
  const saved = (raw && typeof raw === "object" ? raw : {}) as Record<
    string,
    unknown
  >;
  const one = <T>(value: unknown, allowed: readonly T[], fallback: T) =>
    allowed.includes(value as T) ? (value as T) : fallback;
  const d = liveDefaults;
  const rules = ["now", "countdown", "ask"] as const;
  return {
    low: one(saved.low, rules, d.low),
    medium: one(saved.medium, rules, d.medium),
    high: one(saved.high, rules, d.high),
    research: one(saved.research, ["now", "ask"] as const, d.research),
    seconds: one(saved.seconds, [1, 2, 3, 5, 10], d.seconds),
    engine: one(
      saved.engine,
      ["duckduckgo", "google", "bing"] as const,
      d.engine,
    ),
    together: saved.together === true,
    history: saved.history === true,
    dock: saved.dock !== false,
    voice: saved.voice !== false,
    notes: saved.notes === true,
    look: saved.look !== false,
    pointer: saved.pointer !== false,
    card: saved.card !== false,
    ear: one(saved.ear, ["app", "gemini"] as const, d.ear),
    gemini: one(saved.gemini, GEMINI_MODELS, d.gemini),
    apps: (Array.isArray(saved.apps) ? saved.apps : [])
      .filter(
        (a): a is LiveSetup["apps"][number] =>
          !!a && typeof a.app === "string" && !!a.app && rules.includes(a.rule),
      )
      .map(({ app, rule }) => ({ app, rule }))
      .slice(0, 50),
  };
}

/** The one choice most people need: how long to wait before ordinary actions. */
export type Pace = "calm" | "normal" | "fast" | "own";
export const paces: Record<
  Exclude<Pace, "own">,
  Pick<LiveSetup, "medium" | "seconds">
> = {
  calm: { medium: "countdown", seconds: 3 },
  normal: { medium: "countdown", seconds: 1 },
  fast: { medium: "now", seconds: 1 },
};
export const pace = (setup: LiveSetup): Pace =>
  setup.medium === "now"
    ? "fast"
    : setup.medium === "countdown" && setup.seconds === 1
      ? "normal"
      : setup.medium === "countdown" && setup.seconds === 3
        ? "calm"
        : "own";

export type Routine = { name: string; steps: string[] };
export const MAX_ROUTINES = 20;
export const MAX_STEPS = 10;
export function routines(raw: unknown): Routine[] {
  if (!Array.isArray(raw)) return [];
  return raw
    .filter(
      (r): r is Routine =>
        !!r &&
        typeof r.name === "string" &&
        Array.isArray(r.steps) &&
        r.steps.length > 0 &&
        r.steps.length <= MAX_STEPS &&
        r.steps.every((s: unknown) => typeof s === "string"),
    )
    .map(({ name, steps }) => ({ name, steps }))
    .slice(0, MAX_ROUTINES);
}

export type Deed = {
  time: number;
  heard: string;
  did: string;
  result: string;
};
export const MAX_HISTORY = 300;
export function deeds(raw: unknown): Deed[] {
  if (!Array.isArray(raw)) return [];
  return raw
    .filter(
      (d): d is Deed =>
        !!d &&
        Number.isFinite(d.time) &&
        [d.heard, d.did, d.result].every((v) => typeof v === "string"),
    )
    .slice(0, MAX_HISTORY);
}
