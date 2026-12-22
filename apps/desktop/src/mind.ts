import { Channel, invoke } from "@tauri-apps/api/core";

/** The model that chat, live mode, calls, tasks and the phone share. */
export type Mind = {
  /** "ollama", "account" for ChatGPT, or the service of an API key. */
  provider: string;
  model: string;
  /** Shown to the person. */
  name: string;
};
export const onDevice = (mind: Mind | null) => mind?.provider === "ollama";

/** One text reply from the chosen model. */
export function reply<T = { answer: string }>(
  mind: Mind,
  text: string,
  plan = false,
  progress = new Channel<string>(),
) {
  const { provider, model } = mind;
  const command =
    provider === "ollama"
      ? "ollama_ask"
      : provider === "account"
        ? "ask"
        : "api_ask";
  return invoke<T>(command, { model, provider, text, plan, progress });
}
