import { styleFor, template } from "./characters";
import { Channel, invoke } from "@tauri-apps/api/core";
import type { Role, Level } from "./wave";
import { context } from "./profile";
import { spoken } from "./logic.ts";
type Stream = {
  signal: AbortSignal;
  level: Level;
  role: Role;
  lang: string;
  state: (v: string) => void;
};
async function capture(
  { signal, level }: Stream,
  onData: (pcm: Int16Array) => void,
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
      level.current = Math.min(
        1,
        Math.sqrt(data.reduce((n, x) => n + x * x, 0) / data.length) / 5000,
      );
      onData(data);
    };
    await ctx.resume();
    return end;
  } catch (e) {
    end();
    throw e;
  }
}
export async function localLoop(
  s: Stream,
  model: string,
  read: (v: string) => Promise<void>,
) {
  const { signal, state, level, lang, role } = s;
  let frames: Int16Array[] = [],
    quiet = 0,
    loud = 0,
    busy = false,
    history: string[] = [];
  await new Promise<void>((resolve, reject) => {
    let close = () => {},
      finished = false;
    const timer = setTimeout(() => finish(), 600000);
    function finish(failed = false) {
      if (finished) return;
      finished = true;
      close();
      clearTimeout(timer);
      if (busy) void invoke("stop_replies").catch(() => {});
      if (failed) reject(Error("voice"));
      else resolve();
    }
    signal.addEventListener("abort", () => finish(), { once: true });
    async function answer(samples: number[]) {
      state("thinking");
      const question = await invoke<string>("transcribe", {
        samples,
        language: lang,
      }).catch((reason) => {
        if (reason === "empty") return "";
        throw reason;
      });
      if (finished) return;
      if (!spoken(question)) {
        // A cough or background noise should not end the call.
        busy = false;
        state("open");
        return;
      }
      const text = await context(role, true, question, history);
      if (finished) return;
      const reply = await invoke<{ answer: string }>("ollama_ask", {
        model,
        text,
        plan: false,
        progress: new Channel<string>(),
      });
      if (finished) return;
      history = [...history.slice(-2), question, reply.answer];
      state("talking");
      await read(Array.from(reply.answer).slice(0, 950).join(""));
      if (!finished) {
        busy = false;
        state("open");
      }
    }
    void capture(s, (pcm) => {
      if (busy || finished) return;
      frames.push(pcm);
      if (level.current > 0.095) {
        loud++;
        quiet = 0;
      } else quiet++;
      if (loud < 4 && quiet > 5) {
        frames = frames.slice(-5);
        loud = 0;
      }
      if ((loud >= 4 && quiet >= 16) || frames.length >= 800) {
        busy = true;
        const samples = frames.flatMap((f) => Array.from(f));
        frames = [];
        loud = 0;
        quiet = 0;
        void answer(samples).catch(() => finish(true));
      }
    })
      .then((end) => {
        if (finished) end();
        else {
          close = end;
          state("open");
        }
      })
      .catch(() => finish(true));
  });
}
export function gemini(s: Stream, key: string) {
  const { signal, role, lang, state } = s;
  return new Promise<void>((resolve, reject) => {
    const ws = new WebSocket(
      "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent?key=" +
        encodeURIComponent(key),
    );
    ws.binaryType = "arraybuffer";
    const ctx = new AudioContext(),
      queue = new Set<AudioBufferSourceNode>();
    let close = () => {},
      time = 0,
      done = false;
    const timeout = setTimeout(() => finish(true), 20000),
      limit = setTimeout(() => finish(), 600000);
    function finish(failed = false) {
      if (done) return;
      done = true;
      clearTimeout(timeout);
      clearTimeout(limit);
      close();
      ws.close();
      void ctx.close();
      if (failed) reject(Error("gemini"));
      else resolve();
    }
    signal.addEventListener("abort", () => finish(), { once: true });
    ws.onclose = () => finish(true);
    ws.onerror = () => finish(true);
    ws.onopen = () =>
      ws.send(
        JSON.stringify({
          setup: {
            model: "models/gemini-live-1",
            generationConfig: { responseModalities: ["AUDIO"] },
            systemInstruction: {
              parts: [
                {
                  text:
                    "You are " +
                    template(role) +
                    ", a Nose assistant. " +
                    styleFor[role] +
                    " " +
                    "Respond in " +
                    lang +
                    ". Only audio is available. Never claim to operate a device.",
                },
              ],
            },
          },
        }),
      );
    ws.onmessage = (e) => {
      if (done) return;
      try {
        const msg = JSON.parse(
          typeof e.data === "string"
            ? e.data
            : new TextDecoder().decode(e.data),
        );
        if (msg.error || msg.goAway) return finish(true);
        if (msg.setupComplete) {
          clearTimeout(timeout);
          void capture(s, (pcm) => {
            if (ws.readyState !== 1 || ws.bufferedAmount > 262144) {
              finish(true);
              return;
            }
            const data = btoa(
              String.fromCharCode(...new Uint8Array(pcm.buffer)),
            );
            ws.send(
              JSON.stringify({
                realtimeInput: {
                  audio: { mimeType: "audio/pcm;rate=16000", data },
                },
              }),
            );
          })
            .then((end) => {
              if (done) end();
              else {
                close = end;
                state("open");
              }
            })
            .catch(() => finish(true));
        }
        const content = msg.serverContent;
        if (content?.interrupted) {
          queue.forEach((src) => src.stop());
          queue.clear();
          time = 0;
        }
        for (const part of content?.modelTurn?.parts ?? []) {
          const audio = part.inlineData;
          if (!audio?.mimeType?.startsWith("audio/pcm") || !audio.data)
            continue;
          const data = new Int16Array(
            Uint8Array.from(atob(audio.data), (x) => x.charCodeAt(0)).buffer,
          );
          const buffer = ctx.createBuffer(1, data.length, 24000);
          buffer.copyToChannel(
            Float32Array.from(data, (x) => x / 32768),
            0,
          );
          const src = ctx.createBufferSource();
          src.buffer = buffer;
          src.connect(ctx.destination);
          time = Math.max(time, ctx.currentTime + 0.015);
          src.start(time);
          time += buffer.duration;
          queue.add(src);
          src.onended = () => queue.delete(src);
        }
      } catch {
        finish(true);
      }
    };
  });
}
