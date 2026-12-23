import { invoke } from "@tauri-apps/api/core";

/** Who writes down what was said: this computer, OpenAI or Google. */
export type Ears = "local" | "cloud" | "gemini";

export const writeDown = (samples: number[], language: string, ears: Ears) =>
  ears === "local"
    ? invoke<string>("transcribe", { samples, language })
    : invoke<string>("cloud_transcribe", { samples, language, engine: ears });

/** Loads the model or opens the connection while the person is still speaking. */
export const warmEars = (ears: Ears) =>
  void (
    ears === "local"
      ? invoke("ear_warm")
      : invoke("cloud_warm", { engine: ears })
  ).catch(() => {});

const reasons: Record<string, [string, string]> = {
  nowhisper: [
    "Konuşmayı yazıya çevirecek ses modeli yok. Ayarlar → Ses bölümünden tek tıkla indir.",
    "There is no speech model yet. Download one with a click under Settings → Voice.",
  ],
  unsupported: [
    "Bu işlemci yerel ses modelini çalıştıramıyor. Ses ayarından OpenAI ya da Gemini'yi seç.",
    "This processor cannot run the local speech model. Choose OpenAI or Gemini in the voice settings.",
  ],
  key: [
    "Ses servisinin anahtarı yok. Ses ayarından ekle.",
    "The speech service has no key. Add one in the voice settings.",
  ],
  sttkey: [
    "Ses servisi anahtarı ya da isteği kabul etmedi.",
    "The speech service refused the key or the request.",
  ],
  quota: [
    "Ses servisinin kotası doldu ya da bakiye bitti.",
    "The speech service's quota or balance is used up.",
  ],
  stt: [
    "Ses servisine ulaşamadım. İnternetini kontrol et.",
    "Could not reach the speech service. Check your connection.",
  ],
  empty: ["Bir söz duymadım.", "I did not hear any words."],
  duration: [
    "Kayıt çok kısa ya da çok uzun. 30 saniyeye kadar konuş.",
    "Too short or too long. Speak for up to 30 seconds.",
  ],
  memory: [
    "Ses modeli için yeterli bellek yok.",
    "There is not enough memory for the speech model.",
  ],
};
export const sttProblem = (reason: unknown, tr: boolean) =>
  (reasons[String(reason)] ?? [
    "Sesi yazıya çeviremedim. Yazarak sürdürebilirsin.",
    "Could not transcribe. You can keep typing.",
  ])[tr ? 0 : 1];
