import { writeDown, type Ears } from "./stt.ts";
import { styleFor, template } from "./characters";
import { invoke } from "@tauri-apps/api/core";
import type { Role, Level } from "./wave";
import { onDevice, reply as answerFrom, type Mind } from "./mind.ts";
import { context } from "./profile";
import { spoken } from "./logic.ts";
import { Listener, phantom, stopWord } from "./listen.ts";
import { GEMINI_MODELS, connect } from "./gemini.ts";
export type Stream = {
  signal: AbortSignal;
  level: Level;
  role: Role;
  lang: string;
  state: (v: string) => void;
};
export async function capture(
  { signal, level }: Stream,
  onData: (pcm: Int16Array, loudness: number) => void,
) {
  const ctx = new AudioContext({ sampleRate: 16000 });
  let tracks: MediaStream | undefined;
  const end = () => {
    tracks?.getTracks().forEach((t) => t.stop());
    level.current = 0;
    if (ctx.state !== "closed") void ctx.close();
  };
  signal.addEventListener("abort", end, { once: true });
  try {
    await ctx.audioWorklet.addModule("/pcm.js");
    if (signal.aborted) return end;
    tracks = await navigator.mediaDevices.getUserMedia({
      audio: { channelCount: 1, echoCancellation: true },
      video: false,
    });
    if (signal.aborted) {
      end();
      return end;
    }
    const node = new AudioWorkletNode(ctx, "nose-pcm");
    ctx.createMediaStreamSource(tracks).connect(node);
    node.connect(ctx.destination);
    node.port.onmessage = (e) => {
      if (signal.aborted || ctx.state === "closed") return;
      const data = e.data as Int16Array;
      const loudness = Math.min(
        1,
        Math.sqrt(data.reduce((n, x) => n + x * x, 0) / data.length) / 5000,
      );
      level.current = loudness;
      onData(data, loudness);
    };
    await ctx.resume();
    return end;
  } catch (e) {
    end();
    throw e;
  }
}
/** The chosen speech service hears, the chosen model answers in text, no time limit. Speaking over a reply ends that reply. */
export async function localLoop(
  s: Stream,
  mind: Mind,
  read: (text: string, signal: AbortSignal) => Promise<void>,
  interrupt: boolean,
  halt: () => void,
  ears: Ears = "local",
) {
  const { signal, state, lang, role } = s;
  const ear = new Listener();
  let history: string[] = [],
    unanswered = "",
    turn = 0,
    phase: "open" | "thinking" | "talking" = "open",
    reply = new AbortController();
  await new Promise<void>((resolve, reject) => {
    let close = () => {},
      finished = false;
    function enter(next: typeof phase) {
      phase = next;
      state(next);
    }
    function silence() {
      turn++;
      reply.abort();
      if (phase === "thinking") void invoke("stop_replies").catch(() => {});
    }
    function finish(failed = false) {
      if (finished) return;
      finished = true;
      silence();
      close();
      if (failed) reject(Error("voice"));
      else resolve();
    }
    signal.addEventListener("abort", () => finish(), { once: true });
    async function answer(samples: number[], mine: number) {
      enter("thinking");
      const text = await writeDown(samples, lang, ears).catch((reason) => {
        if (reason === "empty") return "";
        throw reason;
      });
      if (finished) return;
      if (stopWord(text)) {
        halt();
        return;
      }
      // A cough or background noise should not end the call.
      const words = spoken(text) && !phantom(text) ? text : "";
      // A pause in the middle of a sentence must not lose its first half.
      unanswered = (unanswered + " " + words).trim().slice(-2000);
      if (mine !== turn) return;
      if (!unanswered) {
        enter("open");
        return;
      }
      const question = unanswered;
      const prompt = await context(role, onDevice(mind), question, history);
      if (finished || mine !== turn) return;
      const result = await answerFrom(mind, prompt).catch((reason) => {
        if (mine !== turn) return null;
        throw reason;
      });
      if (!result || finished || mine !== turn) return;
      unanswered = "";
      history = [...history.slice(-2), question, result.answer];
      reply = new AbortController();
      enter("talking");
      await read(
        Array.from(result.answer).slice(0, 950).join(""),
        reply.signal,
      );
      if (!finished && mine === turn) enter("open");
    }
    void capture(s, (pcm, loudness) => {
      if (finished) return;
      if (phase !== "open" && !interrupt) {
        ear.reset();
        return;
      }
      const event = ear.push(pcm, loudness, phase === "talking");
      if (event?.kind === "start" && phase !== "open") {
        silence();
        enter("open");
      }
      if (event?.kind === "sentence")
        void answer(event.samples, ++turn).catch(() => finish(true));
    })
      .then((end) => {
        if (finished) end();
        else {
          close = end;
          enter("open");
        }
      })
      .catch(() => finish(true));
  });
}
/** Talk only. Live mode connects with tools instead, see `flow.tsx`. */
export function gemini(s: Stream, key: string, limit: number) {
  const { signal, role, lang, state } = s;
  return new Promise<void>((resolve, reject) => {
    let close = () => {},
      done = false;
    const cap = setTimeout(() => finish(), limit);
    function finish(failed = false) {
      if (done) return;
      done = true;
      clearTimeout(cap);
      close();
      voice.close();
      if (failed) reject(Error("gemini"));
      else resolve();
    }
    const voice = connect(
      {
        key,
        model: GEMINI_MODELS[0],
        system:
          "You are " +
          template(role) +
          ", a Nose assistant. " +
          styleFor[role] +
          " Respond in " +
          lang +
          ". Only audio is available. Never claim to operate a device.",
      },
      {
        ready: () =>
          void capture(s, voice.hear)
            .then((end) => {
              if (done) end();
              else {
                close = end;
                state("open");
              }
            })
            .catch(() => finish(true)),
        closed: () => finish(true),
      },
    );
    signal.addEventListener("abort", () => finish(), { once: true });
  });
}
