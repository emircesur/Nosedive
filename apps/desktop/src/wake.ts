import { useEffect, useRef, type RefObject } from "react";
import { invoke } from "@tauri-apps/api/core";
import { capture } from "./conversation";
import { Listener, wakes } from "./listen.ts";
import type { Role } from "./wave";

/** Waits for "Hey Nose" while nothing else uses the microphone. Every sentence goes to
 * the local Whisper server only, and anything without the phrase is dropped. */
export function useWake(
  on: boolean,
  tr: boolean,
  role: Role,
  onWake: (rest: string) => void,
  onFail: () => void,
) {
  const call = useRef({ onWake, onFail });
  call.current = { onWake, onFail };
  // The avatar shows its own state, so the level is not shared.
  const level: RefObject<number> = useRef(0);
  useEffect(() => {
    if (!on) return;
    const task = new AbortController();
    const ear = new Listener();
    let queue = Promise.resolve();
    let waiting = 0;
    void capture(
      {
        signal: task.signal,
        level,
        role,
        lang: tr ? "tr" : "en",
        state: () => {},
      },
      (pcm, loudness) => {
        const event = ear.push(pcm, loudness);
        // Constant noise must not pile up work for the speech server.
        if (event?.kind !== "sentence" || waiting > 1) return;
        waiting++;
        queue = queue.then(async () => {
          const text = await invoke<string>("transcribe", {
            samples: event.samples,
            language: tr ? "tr" : "en",
          }).catch(() => "");
          waiting--;
          if (task.signal.aborted) return;
          const { hit, rest } = wakes(text);
          if (hit) call.current.onWake(rest);
        });
      },
    ).catch(() => {
      if (!task.signal.aborted) call.current.onFail();
    });
    return () => task.abort();
  }, [on, tr, role]);
}
