import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { MAX_ROUTINES, MAX_STEPS, type Routine } from "./listen.ts";

/** Saved commands: a name and one explicit command per line. */
export function Routines({
  tr,
  list,
  save,
}: {
  tr: boolean;
  list: Routine[];
  save: (list: Routine[]) => void;
}) {
  const [name, rename] = useState("");
  const [text, edit] = useState("");
  const [was, open] = useState<string | null>(null);
  const [error, fail] = useState("");
  const steps = text
    .split("\n")
    .map((s) => s.trim())
    .filter(Boolean);
  async function store() {
    fail("");
    const title = name.trim();
    if (steps.length > MAX_STEPS) {
      fail(
        tr
          ? "En fazla " + MAX_STEPS + " adım olabilir."
          : "Use at most " + MAX_STEPS + " steps.",
      );
      return;
    }
    const others = list.filter((r) => r.name !== was);
    if (others.some((r) => r.name.toLowerCase() === title.toLowerCase())) {
      fail(tr ? "Bu ad kullanılıyor." : "This name is in use.");
      return;
    }
    const bad = await invoke<number[]>("routine_check", {
      name: title,
      steps,
    }).catch(() => [0]);
    if (bad.length) {
      fail(
        bad[0] === 0
          ? tr
            ? "Bu ad olmaz. “Sabah rutini” gibi, komut olmayan bir ad seç."
            : "Choose a name that is not a command, such as “Morning routine”."
          : (tr ? "Bu adımı anlamadım: “" : "Not a known command: “") +
              steps[bad[0] - 1] +
              "”",
      );
      return;
    }
    save([...others, { name: title, steps }]);
    rename("");
    edit("");
    open(null);
  }
  return (
    <>
      <p>
        {tr
          ? "Bir ad ver, her satıra bir komut yaz. Sonra “sabah rutinini aç” de. Her adım kendi onay kuralına uyar."
          : "Pick a name and write one command per line. Then say “run morning routine”. Each step follows its own approval rule."}
      </p>
      {list.map((r) => (
        <div className="routine" key={r.name}>
          <span>
            <b>{r.name}</b>
            <small>{r.steps.join(" → ")}</small>
          </span>
          <button
            className="small"
            onClick={() => {
              open(r.name);
              rename(r.name);
              edit(r.steps.join("\n"));
            }}
          >
            {tr ? "Düzenle" : "Edit"}
          </button>
          <button
            className="small"
            aria-label={(tr ? "Sil: " : "Delete: ") + r.name}
            onClick={() => save(list.filter((x) => x !== r))}
          >
            {tr ? "Sil" : "Delete"}
          </button>
        </div>
      ))}
      {(list.length < MAX_ROUTINES || was !== null) && (
        <form
          className="routineForm"
          onSubmit={(e) => {
            e.preventDefault();
            void store();
          }}
        >
          <input
            aria-label={tr ? "Komutun adı" : "Command name"}
            placeholder={tr ? "Sabah rutini" : "Morning routine"}
            maxLength={40}
            value={name}
            onChange={(e) => rename(e.target.value)}
          />
          <textarea
            aria-label={tr ? "Adımlar" : "Steps"}
            placeholder={
              tr
                ? "Outlook'u aç\nChrome'u aç\naraştır: bugünkü haberler"
                : "open Outlook\nopen Chrome\nresearch today's news"
            }
            rows={3}
            maxLength={2000}
            value={text}
            onChange={(e) => edit(e.target.value)}
          />
          {error && <p role="alert">{error}</p>}
          <button className="small" disabled={!name.trim() || !steps.length}>
            {tr ? "Komutu kaydet" : "Save command"}
          </button>
        </form>
      )}
    </>
  );
}
