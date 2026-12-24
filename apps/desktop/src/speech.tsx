import { useEffect, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { capture } from "./conversation";
import { Listener, phantom } from "./listen.ts";
import { sttProblem, writeDown, type Ears } from "./stt.ts";
import type { Level, Role } from "./wave";

type State = { able: boolean; model: string | null; loading: boolean };

/** Downloads the speech model that runs inside the app. */
export function SpeechModel({ tr }: { tr: boolean }) {
  const [state, set] = useState<State | null>(null);
  const [share, move] = useState<number | null>(null);
  const [problem, fail] = useState("");
  const [choice, choose] = useState("small");
  const refresh = () =>
    invoke<State>("ear_state")
      .then(set)
      .catch(() => {});
  useEffect(() => void refresh(), []);
  async function install() {
    fail("");
    move(0);
    const progress = new Channel<number>();
    progress.onmessage = (n) => move((old) => (old === null ? old : n));
    try {
      await invoke("ear_install", { model: choice, progress });
      void invoke("ear_warm").catch(() => {});
    } catch (reason) {
      const why: Record<string, [string, string]> = {
        cancelled: ["", ""],
        busy: ["Bir indirme zaten sürüyor.", "A download is already running."],
        disk: ["Diskte yer kalmadı.", "The disk is full."],
        checksum: [
          "İnen dosya beklenenle aynı değil, silindi.",
          "The file did not match what was expected and was deleted.",
        ],
      };
      fail(
        (why[String(reason)] ?? [
          "İndirilemedi. İnternetini kontrol edip tekrar dene.",
          "The download failed. Check your connection and try again.",
        ])[tr ? 0 : 1],
      );
    } finally {
      move(null);
      void refresh();
    }
  }
  if (!state) return null;
  if (!state.able)
    return (
      <p>
        {tr
          ? "Bu işlemci yerleşik ses modelini çalıştıramıyor. OpenAI ya da Gemini'yi seç, veya 127.0.0.1:8178 adresinde kendi Whisper sunucunu çalıştır."
          : "This processor cannot run the built-in speech model. Choose OpenAI or Gemini, or run your own Whisper server at 127.0.0.1:8178."}
      </p>
    );
  if (share !== null)
    return (
      <div className="speechModel">
        <progress value={share} max={1} />
        <div className="row">
          <span>
            {(tr ? "İndiriliyor · %" : "Downloading · ") +
              Math.floor(share * 100) +
              (tr ? "" : "%")}
          </span>
          <button className="small" onClick={() => void invoke("ear_cancel")}>
            {tr ? "Vazgeç" : "Cancel"}
          </button>
        </div>
      </div>
    );
  return (
    <div className="speechModel">
      {state.model ? (
        <div className="row">
          <span role="status">
            {(tr ? "Hazır · Whisper " : "Ready · Whisper ") + state.model}
          </span>
          <button
            className="small"
            onClick={() =>
              void invoke("ear_remove")
                .catch(() => {})
                .then(refresh)
            }
          >
            {tr ? "Modeli sil" : "Delete model"}
          </button>
        </div>
      ) : (
        <>
          <p>
            {tr
              ? "Bir kez indir, sonra internetsiz çalışır. Sesin bu bilgisayardan çıkmaz."
              : "Download it once, then it works offline. Your voice stays on this computer."}
          </p>
          <div className="row">
            <select
              aria-label={tr ? "Ses modeli" : "Speech model"}
              value={choice}
              onChange={(e) => choose(e.target.value)}
            >
              <option value="small">
                {tr ? "Hızlı · 190 MB" : "Fast · 190 MB"}
              </option>
              <option value="turbo">
                {tr ? "Daha doğru · 574 MB" : "More accurate · 574 MB"}
              </option>
            </select>
            <button className="small" onClick={() => void install()}>
              {tr ? "Ses modelini indir" : "Download speech model"}
            </button>
          </div>
        </>
      )}
      {problem && <p role="alert">{problem}</p>}
    </div>
  );
}

/** Says a sentence into the microphone and shows what arrived, or what is wrong. */
export function MicTest({
  tr,
  ears,
  level,
  role,
}: {
  tr: boolean;
  ears: Ears;
  level: Level;
  role: Role;
}) {
  const [step, go] = useState<"idle" | "speak" | "write">("idle");
  const [result, show] = useState<{ good: boolean; text: string } | null>(null);
  const job = useRef<AbortController | null>(null);
  useEffect(() => () => job.current?.abort(), []);
  function end(good: boolean, text: string) {
    job.current?.abort();
    job.current = null;
    go("idle");
    if (text) show({ good, text });
  }
  function start() {
    if (job.current) {
      end(false, "");
      return;
    }
    show(null);
    go("speak");
    const task = (job.current = new AbortController());
    const ear = new Listener();
    let loudest = 0,
      heard = false;
    const limit = setTimeout(
      () =>
        !heard &&
        end(
          false,
          loudest < 0.02
            ? tr
              ? "Mikrofondan hiç ses gelmiyor. Windows ses ayarında doğru mikrofonun seçili ve açık olduğuna bak."
              : "No sound arrives from the microphone. Check that the right one is chosen and not muted in Windows."
            : tr
              ? "Ses çok kısık geliyor. Mikrofona yaklaş ya da Windows'ta düzeyini yükselt."
              : "The sound is too quiet. Move closer or raise the level in Windows.",
        ),
      9000,
    );
    task.signal.addEventListener("abort", () => clearTimeout(limit));
    void capture(
      {
        signal: task.signal,
        level,
        role,
        lang: tr ? "tr" : "en",
        state: () => {},
      },
      (pcm, loudness) => {
        loudest = Math.max(loudest, loudness);
        const event = heard ? null : ear.push(pcm, loudness);
        if (event?.kind !== "sentence") return;
        heard = true;
        go("write");
        const from = performance.now();
        void writeDown(event.samples, tr ? "tr" : "en", ears)
          .then((text) => {
            if (task.signal.aborted) return;
            const seconds = ((performance.now() - from) / 1000).toFixed(1);
            if (phantom(text)) end(false, sttProblem("empty", tr));
            else
              end(
                true,
                "“" +
                  text +
                  "” · " +
                  (tr ? seconds.replace(".", ",") + " sn" : seconds + " s"),
              );
          })
          .catch((reason) => {
            if (!task.signal.aborted) end(false, sttProblem(reason, tr));
          });
      },
    ).catch(() => {
      if (!task.signal.aborted)
        end(
          false,
          tr
            ? "Mikrofon açılamadı. Windows Ayarları → Gizlilik → Mikrofon bölümünde masaüstü uygulamalarına izin ver."
            : "Could not open the microphone. Allow desktop apps under Windows Settings → Privacy → Microphone.",
        );
    });
  }
  return (
    <div className="micTest">
      <button className="small" onClick={start}>
        {step === "speak"
          ? tr
            ? "Dinliyorum, bir cümle söyle…"
            : "Listening, say a sentence…"
          : step === "write"
            ? tr
              ? "Yazıya çeviriyorum…"
              : "Writing it down…"
            : tr
              ? "Mikrofonu dene"
              : "Test microphone"}
      </button>
      {result && (
        <p role={result.good ? "status" : "alert"}>
          {(result.good ? (tr ? "Duyduğum: " : "I heard: ") : "") + result.text}
        </p>
      )}
    </div>
  );
}
