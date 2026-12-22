import { useCallback, useEffect, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { Rich } from "./message";

type Found = { version: string; notes: string; size: number };
type State =
  | { at: "idle" | "looking" | "current" }
  | { at: "loading"; percent: number }
  | { at: "failed"; why: string };

/** Looks for a new version when the app opens and twice a day while it stays open. */
export function useUpdates(ready: boolean) {
  const [version, name] = useState("");
  const [able, allow] = useState(false);
  const [auto, setAuto] = useState(() => localStorage.updates !== "0");
  const [found, find] = useState<Found | null>(null);
  const [state, show] = useState<State>({ at: "idle" });
  const look = useCallback(async (quiet = false) => {
    if (!quiet) show({ at: "looking" });
    try {
      const next = await invoke<Found | null>("update_check");
      find(next);
      if (!quiet) show({ at: next ? "idle" : "current" });
    } catch (e) {
      // Being offline at startup is nothing to report.
      if (!quiet) show({ at: "failed", why: String(e) });
    }
  }, []);
  useEffect(() => {
    if (!ready) return;
    void invoke<{ version: string; updates: boolean } | null>("version")
      .then((v) => {
        name(v?.version ?? "");
        allow(!!v?.updates);
      })
      .catch(() => {});
  }, [ready]);
  useEffect(() => {
    if (!ready || !able || !auto) return;
    void look(true);
    const timer = setInterval(() => void look(true), 12 * 3600 * 1000);
    return () => clearInterval(timer);
  }, [ready, able, auto, look]);
  return {
    version,
    able,
    auto,
    found,
    state,
    look,
    setAuto: (on: boolean) => {
      localStorage.updates = on ? "1" : "0";
      setAuto(on);
    },
    install: async () => {
      if (!found) return;
      const progress = new Channel<number>();
      progress.onmessage = (percent) => show({ at: "loading", percent });
      show({ at: "loading", percent: 0 });
      try {
        // The app closes and opens again when this works.
        await invoke("update_install", { version: found.version, progress });
      } catch (e) {
        show({ at: "failed", why: String(e) });
      }
    },
  };
}

const reasons: Record<string, [string, string]> = {
  offline: [
    "GitHub'a ulaşamadım. İnternetini kontrol edip tekrar dene.",
    "Could not reach GitHub. Check your connection and try again.",
  ],
  busy: [
    "GitHub şu an çok fazla istek aldığını söylüyor. Biraz sonra dene.",
    "GitHub is limiting requests. Try again later.",
  ],
  gone: [
    "Bu sürüm artık en yenisi değil. Yeniden bak.",
    "That version is no longer the newest. Check again.",
  ],
  damaged: [
    "İndirilen dosya GitHub'daki kayıtla uyuşmuyor. Hiçbir şey değişmedi.",
    "The download does not match GitHub's record. Nothing was changed.",
  ],
  place: [
    "Uygulama ZIP'ten çıkan klasörde çalışmıyor. Yeni sürümü GitHub'dan elle indir.",
    "The app is not running from its unpacked folder. Download the new version from GitHub yourself.",
  ],
  write: [
    "Uygulamanın klasörüne yazamadım, eski sürüm yerinde. Klasörü Belgeler gibi yazılabilir bir yere taşı.",
    "Could not write to the app's folder, so the old version stays. Move the folder somewhere writable, such as Documents.",
  ],
  running: ["Güncelleme zaten sürüyor.", "An update is already running."],
  restart: [
    "Yeni sürüm kuruldu ama kendiliğinden açılmadı. Uygulamayı kapatıp aç.",
    "The new version is installed but did not start. Close and open the app.",
  ],
};

export function Updates({
  tr,
  updates: u,
  occupied,
}: {
  tr: boolean;
  updates: ReturnType<typeof useUpdates>;
  /** Something is listening, answering or acting right now. */
  occupied: boolean;
}) {
  const loading = u.state.at === "loading";
  return (
    <div className="updates">
      <strong>Nosedive {u.version}</strong>
      {u.found ? (
        <>
          <p>
            {(tr ? "Yeni sürüm hazır: " : "New version ready: ") +
              u.found.version +
              " · " +
              Math.max(1, Math.round(u.found.size / 1048576)) +
              " MB"}
          </p>
          {loading ? (
            <p role="status">
              <progress
                max={100}
                value={u.state.at === "loading" ? u.state.percent : 0}
              />{" "}
              {u.state.at === "loading" && u.state.percent < 100
                ? (tr ? "İndiriliyor · %" : "Downloading · ") +
                  u.state.percent +
                  (tr ? "" : "%")
                : tr
                  ? "Kuruluyor, uygulama birazdan yeniden açılacak"
                  : "Installing, the app will reopen shortly"}
            </p>
          ) : (
            <button
              className="signin"
              disabled={occupied}
              onClick={() => void u.install()}
            >
              {tr ? "Güncelle ve yeniden aç" : "Update and reopen"}
            </button>
          )}
          <p>
            {occupied
              ? tr
                ? "Önce süren işlemi bitir."
                : "Finish what is running first."
              : tr
                ? "Uygulama kapanıp açılır. Ayarların kalır. Açık sohbetler, API anahtarı ve ChatGPT oturumu bellekte tutulduğu için yeniden girilir."
                : "The app closes and opens again. Settings stay. Open chats, the API key and the ChatGPT sign-in live in memory only, so enter them again."}
          </p>
          {u.found.notes && (
            <details>
              <summary>{tr ? "Yenilikler" : "What is new"}</summary>
              <Rich text={u.found.notes} />
            </details>
          )}
        </>
      ) : (
        <div className="row">
          <button
            className="small"
            disabled={u.state.at === "looking"}
            onClick={() => void u.look()}
          >
            {u.state.at === "looking"
              ? tr
                ? "Bakılıyor"
                : "Checking"
              : tr
                ? "Güncelleme var mı bak"
                : "Check for updates"}
          </button>
          {u.state.at === "current" && (
            <span role="status">
              {tr ? "En yeni sürümdesin" : "You have the newest version"}
            </span>
          )}
        </div>
      )}
      {u.state.at === "failed" && (
        <aside role="alert">
          {(reasons[u.state.why] ?? reasons.offline)[tr ? 0 : 1]}
        </aside>
      )}
      <label>
        <input
          type="checkbox"
          disabled={loading}
          checked={u.auto}
          onChange={(e) => u.setAuto(e.target.checked)}
        />
        {tr
          ? "Açılışta yeni sürüme kendin bak"
          : "Look for new versions by itself"}
      </label>
      <p>
        {tr
          ? "Yalnızca GitHub'a sorar. Sen basmadan hiçbir şey indirmez."
          : "It only asks GitHub. Nothing is downloaded until you click."}
      </p>
    </div>
  );
}
