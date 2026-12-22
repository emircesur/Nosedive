import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
export function Local({
  tr,
  onUse,
}: {
  tr: boolean;
  onUse: (name: string) => void;
}) {
  const [status, set] = useState<
    "idle" | "finding" | "ready" | "empty" | "error"
  >("idle");
  const [models, list] = useState<string[]>([]);
  const [chosen, select] = useState("");
  async function find() {
    set("finding");
    list([]);
    select("");
    try {
      const choices = await invoke<string[]>("ollama_list");
      list(choices);
      select(
        choices.find((name) => name === localStorage.ollamaModel) ??
          choices[0] ??
          "",
      );
      set(choices.length ? "ready" : "empty");
    } catch {
      set("error");
    }
  }
  const note = tr
    ? "Yalnızca bu bilgisayardaki Ollama sunucusu kullanılır. Çevrimdışı kullanım için sunucuda OLLAMA_NO_CLOUD=1 ayarla."
    : "Use the Ollama service on this computer. Set OLLAMA_NO_CLOUD=1 on the server for offline use.";
  return (
    <div>
      <strong>Ollama · 127.0.0.1:11434</strong>
      <p>{note}</p>
      {status === "ready" ? (
        <div className="row">
          <select
            aria-label="Model"
            value={chosen}
            onChange={(e) => select(e.target.value)}
          >
            {models.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
          <button
            className="small"
            onClick={() => {
              localStorage.ollamaModel = chosen;
              onUse(chosen);
            }}
          >
            {tr ? "Kullan" : "Use model"}
          </button>
        </div>
      ) : null}
      {status === "error" && (
        <aside role="alert">
          {tr
            ? "Yerel sunucuya ulaşılamadı. Ollama’yı başlat ve tekrar dene."
            : "Could not reach the local service. Start Ollama and retry."}
        </aside>
      )}
      {status === "empty" && (
        <p>{tr ? "Yüklü yerel model yok." : "No local models installed."}</p>
      )}
      <div className="row" style={{ marginTop: 10 }}>
        <button
          className="small"
          disabled={status === "finding"}
          onClick={find}
        >
          {status === "finding"
            ? "…"
            : tr
              ? "Yüklü modelleri bul"
              : "Find installed models"}
        </button>
      </div>
    </div>
  );
}
