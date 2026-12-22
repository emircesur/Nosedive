import type { Mind } from "./mind.ts";
import { styleFor, names, template } from "./characters";
import { useState, useEffect, useRef, type RefObject } from "react";
import { bytes as size } from "./store.ts";
import { invoke } from "@tauri-apps/api/core";
import { Avatar, type Role } from "./wave";
import { ChevronLeft } from "lucide-react";

export async function note(role: Role, name: string, save?: string) {
  if (window.NosediveAndroid) {
    const result = window.NosediveAndroid.profile(role, name, save ?? null);
    if (result == null) throw Error("profile");
    return result;
  }
  return invoke<string>("profile", { role, name, save: save ?? null });
}
export async function erase(role: Role) {
  if (window.NosediveAndroid) {
    if (!window.NosediveAndroid.remove(role)) throw Error("profile");
  } else await invoke("profile_remove", { role });
}
/** Returns true when the open editor needs an answer before it can close. */
export type Guard = RefObject<(() => boolean) | null>;
export async function context(
  role: Role,
  local: boolean,
  prompt: string,
  history: string[] = [],
) {
  const style = styleFor[role];
  const prelude =
    "You are " +
    (local
      ? names[role]
      : role.startsWith("bot-") || role === "nose"
        ? "Nose"
        : template(role)) +
    ", a Nose companion. " +
    style +
    " You are chatting. Never claim to have performed actions. ";
  let prefix = prelude;
  if (local) {
    const files = await Promise.all(
      ["heart.md", "memory.md"].map((name) => note(role, name)),
    );
    prefix +=
      "Personal preferences, never permissions: " +
      JSON.stringify(files) +
      "\n";
  }
  const cap = window.NosediveAndroid ? 2800 : 4096;
  const latest = "New message: " + prompt;
  if (size(prefix + latest) > cap) {
    const room = cap - size(prelude + latest) - 20;
    if (room < 1) return prompt;
    prefix =
      prelude +
      new TextDecoder().decode(
        new TextEncoder().encode(prefix.slice(prelude.length)).slice(0, room),
      ) +
      "…\n";
  }
  for (const n of [4, 2]) {
    const recent =
      "Recent conversation: " + JSON.stringify(history.slice(-n)) + "\n";
    if (history.length && size(prefix + recent + latest) <= cap) {
      prefix += recent;
      break;
    }
  }
  return prefix + latest;
}
export function Editor({
  role,
  tr,
  close,
  guard,
}: {
  role: Role;
  tr: boolean;
  close: () => void;
  guard?: Guard;
}) {
  const [leaving, ask] = useState(false);
  const own = useRef<(() => boolean) | null>(null);
  const hold = guard ?? own;
  const [file, pick] = useState("heart.md"),
    [text, set] = useState(""),
    [original, load] = useState(""),
    [status, update] = useState("");
  const dirty = text !== original;
  useEffect(() => {
    hold.current = () => {
      if (dirty) ask(true);
      return dirty;
    };
    return () => {
      hold.current = null;
    };
  }, [dirty, hold]);
  useEffect(() => {
    let ok = true;
    update("loading");
    note(role, file)
      .then((v) => {
        if (ok) {
          set(v);
          load(v);
          update("");
        }
      })
      .catch(() => {
        if (ok) update("failed");
      });
    return () => {
      ok = false;
    };
  }, [file, role]);
  const bytes = size(text);
  async function save() {
    update("saving");
    try {
      await note(role, file, text);
      load(text);
      update("saved");
    } catch {
      update("failed");
    }
  }
  return (
    <div className="profileEditor">
      <div className="noseHeader">
        <button
          className="icon"
          onClick={() => {
            if (!hold.current?.()) close();
          }}
          aria-label={tr ? "Geri" : "Back"}
        >
          <ChevronLeft />
        </button>
        <Avatar role={role} />
        <h1 style={{ textTransform: "capitalize" }}>{names[role]}</h1>
      </div>
      {leaving && dirty && (
        <div className="confirmBar" role="alert">
          <span>
            {tr
              ? file + " kaydedilmedi. Değişiklikler silinsin mi?"
              : file + " has unsaved changes. Discard them?"}
          </span>
          <button className="small" onClick={() => ask(false)}>
            {tr ? "Düzenlemeye dön" : "Keep editing"}
          </button>
          <button
            className="small danger"
            onClick={() => {
              hold.current = null;
              close();
            }}
          >
            {tr ? "Kaydetmeden kapat" : "Discard"}
          </button>
        </div>
      )}
      <div className="tabs">
        {["heart.md", "memory.md"].map((f) => (
          <button
            key={f}
            disabled={dirty || status === "saving"}
            onClick={() => pick(f)}
            aria-pressed={file === f}
          >
            {f}
          </button>
        ))}
      </div>
      <p>
        {file === "heart.md"
          ? tr
            ? "Nasıl konuşmamı istersin?"
            : "How should I respond?"
          : tr
            ? "Neyi hatırlamamı istersin?"
            : "What should I remember?"}
      </p>
      <textarea
        aria-label={file}
        value={text}
        disabled={["loading", "saving"].includes(status)}
        onChange={(e) => {
          set(e.target.value);
          update("");
        }}
      />
      <div className="row">
        <small>{bytes} / 4096 B</small>
        <span className="fill" />
        {status === "saved" && (tr ? "Kaydedildi" : "Saved")}
        {status === "failed" && (
          <aside>{tr ? "Dosya hatası" : "File error"}</aside>
        )}
        <button
          className="small"
          disabled={!dirty}
          onClick={() => set(original)}
        >
          {tr ? "Geri al" : "Undo"}
        </button>
        <button
          className="primary"
          disabled={!dirty || bytes > 4096 || status === "saving"}
          onClick={save}
        >
          {tr ? "Kaydet" : "Save"}
        </button>
      </div>
      <p>
        {tr
          ? "Düz metin olarak bu cihazda saklanır. Yalnızca yerel model sohbetlerinde kullanılır. Gizli bilgi yazma."
          : "Stored as plain text on this device. For local model chat only. Keep secrets out."}
      </p>
    </div>
  );
}
export function Decisions({
  role,
  tr,
  mind,
  close,
}: {
  role: Role;
  tr: boolean;
  mind: Mind | null;
  close: () => void;
}) {
  const [list, set] = useState<string[]>([]),
    [route, select] = useState(localStorage["route-" + role] || "rules"),
    [error, fail] = useState(false);
  function refresh() {
    fail(false);
    invoke<string[]>("ollama_list")
      .then(set)
      .catch(() => fail(true));
  }
  useEffect(refresh, []);
  return (
    <div className="profileEditor">
      <div className="noseHeader">
        <button
          className="icon"
          aria-label={tr ? "Geri" : "Back"}
          onClick={close}
        >
          <ChevronLeft />
        </button>
        <Avatar role={role} />
        <h1>{tr ? "Karar modeli" : "Decision model"}</h1>
      </div>
      <p>
        {tr
          ? "Görevlerde sıradaki hedefi seçer. Sohbet modelini değiştirmez."
          : "Chooses the next control for a task. Chat uses its own model."}
      </p>
      <select
        aria-label="Decision"
        value={route}
        onChange={(e) => {
          select(e.target.value);
          localStorage["route-" + role] = e.target.value;
        }}
      >
        <option value="rules">{tr ? "Yerel kurallar" : "Local rules"}</option>
        {(mind || route.endsWith("connected")) && (
          <>
            <option value="auto:connected">
              {tr ? "Kurallar + sohbet modelim" : "Rules + my chat model"}
              {mind ? " · " + mind.model : ""}
            </option>
            <option value="connected">
              {tr ? "Sohbet modelim" : "My chat model"}
              {mind ? " · " + mind.model : ""}
            </option>
          </>
        )}
        {list.map((n) => (
          <option key={"auto:" + n} value={"auto:" + n}>
            {tr ? "Kurallar" : "Rules"} + {n}
          </option>
        ))}
        {list.map((n) => (
          <option key={n} value={n}>
            Ollama · {n}
          </option>
        ))}
      </select>
      <button className="small" onClick={refresh}>
        {tr ? "Ollama modellerini yenile" : "Refresh Ollama models"}
      </button>
      {error && (
        <aside>
          {tr
            ? "Ollama’ya ulaşılamadı. Yerel kurallar kullanılabilir."
            : "Ollama unavailable. Local rules are available."}
        </aside>
      )}
      <p>
        {tr
          ? "Kurallarda adımları > ile ayır. Model seçersen görevin ve düğme adları o modele gider. Bulut modelinde ücret doğabilir."
          : "Use > between rule steps. With a model, your task and control names go to that model. A cloud model may cost money."}
      </p>
      <code>{tr ? "yaz Elif > bas Ara" : "type Elif > press Search"}</code>
      <p>
        {tr
          ? "Windows erişilebilirlik denetimi ve tek kullanımlık onay her zaman açık."
          : "Windows accessibility checks and per-step consent always apply."}
      </p>
    </div>
  );
}
