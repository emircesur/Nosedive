import { useEffect, useState, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { en } from "./i18n";

const presets = {
  deepseek: ["DeepSeek API", "deepseek-flash", "deepseek-v4-pro"],
  anthropic: [
    "Claude API",
    "claude-sonnet-5-5",
    "claude-haiku-5-5",
    "claude-opus-5-5",
  ],
  mimo: ["MiMo API", "mimo-v2.6-flash", "mimo-v2.6-pro", "mimo-v2.5-pro"],
  "mimo-ams": [
    "MiMo Token Plan · AMS",
    "mimo-v2.6-flash",
    "mimo-v2.6-pro",
    "mimo-v2.5-pro",
  ],
  "mimo-sgp": [
    "MiMo Token Plan · SGP",
    "mimo-v2.6-flash",
    "mimo-v2.6-pro",
    "mimo-v2.5-pro",
  ],
  "mimo-cn": [
    "MiMo Token Plan · CN",
    "mimo-v2.6-flash",
    "mimo-v2.6-pro",
    "mimo-v2.5-pro",
  ],
};
type Id = keyof typeof presets;
export type Api = { id: Id; model: string };
export const label = (api: Api) => presets[api.id][0];

export function ApiSettings({
  s,
  tr,
  active,
  onChange,
}: {
  s: typeof en;
  tr: boolean;
  active: Api | null;
  onChange: (api: Api | null) => void;
}) {
  const [id, choose] = useState<Id>(active?.id ?? "deepseek");
  const [model, pick] = useState(active?.model ?? presets[id][1]);
  const [listed, list] = useState<string[]>([]);
  const [sees, see] = useState<Record<string, boolean>>({});
  const [other, write] = useState(false);
  const connected = active?.id === id ? active : null;
  const names = [
    ...new Set([
      ...(listed.length ? listed : presets[id].slice(1)),
      ...(connected ? [connected.model] : []),
    ]),
  ];
  const all = names.join();
  // The service knows best which models this key can use. Without its list the usual ones stay.
  useEffect(() => {
    list([]);
    if (!connected) return;
    let gone = false;
    void invoke<string[]>("key_models", {
      provider: connected.id,
      model: connected.model,
    })
      .then((found) => !gone && list(found ?? []))
      .catch(() => {});
    return () => {
      gone = true;
    };
  }, [connected?.id, connected?.model]);
  useEffect(() => {
    let gone = false;
    const models = all.split(",");
    void invoke<boolean[]>("models_see", { provider: id, models })
      .then(
        (found) =>
          !gone &&
          see(Object.fromEntries(models.map((m, i) => [m, !!found?.[i]]))),
      )
      .catch(() => {});
    return () => {
      gone = true;
    };
  }, [id, all]);
  const field = useRef<HTMLInputElement>(null);
  const [failure, fail] = useState(false);
  const [busy, setBusy] = useState(false);
  const plan = id.startsWith("mimo-");
  async function change(next: string) {
    pick(next.trim());
    if (!connected || !next.trim() || next === connected.model) return;
    setBusy(true);
    fail(false);
    try {
      await invoke("use_model", { provider: id, model: next.trim() });
      write(false);
      onChange({ id, model: next.trim() });
    } catch {
      pick(connected.model);
      fail(true);
    } finally {
      setBusy(false);
    }
  }
  async function save() {
    if (busy || !field.current) return;
    setBusy(true);
    fail(false);
    const key = field.current.value.trim();
    field.current.value = "";
    try {
      await invoke("use_key", { provider: id, model: model.trim(), key });
      onChange({ id, model: model.trim() });
    } catch {
      fail(true);
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="keySettings">
      <div className="row">
        <select
          aria-label={s.provider}
          value={id}
          disabled={busy}
          onChange={(e) => {
            const next = e.target.value as Id;
            choose(next);
            pick(active?.id === next ? active.model : presets[next][1]);
            write(false);
            fail(false);
            if (field.current) field.current.value = "";
          }}
        >
          {Object.entries(presets).map(([key, values]) => (
            <option key={key} value={key}>
              {values[0]}
            </option>
          ))}
        </select>
        <select
          aria-label="Model"
          value={other ? "" : model}
          disabled={busy}
          onChange={(e) => {
            write(!e.target.value);
            if (e.target.value) void change(e.target.value);
          }}
        >
          {names.map((name) => (
            <option key={name} value={name}>
              {name +
                (sees[name]
                  ? tr
                    ? " · ekranı görür"
                    : " · sees the screen"
                  : tr
                    ? " · yalnızca metin"
                    : " · text only")}
            </option>
          ))}
          <option value="">{tr ? "Başka model…" : "Another model…"}</option>
        </select>
        {other && (
          <input
            className="field"
            autoComplete="off"
            autoFocus
            spellCheck="false"
            defaultValue={model}
            aria-label={tr ? "Model adı" : "Model name"}
            onChange={(e) => !connected && pick(e.target.value)}
            onBlur={(e) => void change(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") e.currentTarget.blur();
            }}
          />
        )}
      </div>
      {connected && (
        <p role="status">
          {(tr ? "Bağlı: " : "Connected: ") + connected.model}
          {connected.model in sees && !sees[connected.model]
            ? tr
              ? ". Bu model görüntü alamaz. Canlı modda yalnızca düğme adlarını bilir."
              : ". This model takes no pictures. In live mode it only knows control names."
            : ""}
        </p>
      )}
      <p>
        {plan ? s.regions : s.billing} {s.secret}
      </p>
      <div className="row">
        <input
          className="field"
          type="password"
          autoComplete="off"
          aria-label={s.key}
          ref={field}
          maxLength={1024}
          placeholder={
            plan ? "tp-… / ttp-…" : id === "anthropic" ? "sk-ant-api…" : "sk-…"
          }
          onKeyDown={(e) => {
            if (e.key === "Enter") void save();
          }}
        />
        <button
          className="small"
          onClick={save}
          disabled={busy || !model.trim()}
        >
          {s.use}
        </button>
      </div>
      {failure && <aside role="alert">{s.invalidKey}</aside>}
      {active && (
        <div className="row">
          <button className="small" onClick={() => onChange(active)}>
            {label(active)} · {s.select}
          </button>
          <button
            className="small"
            onClick={async () => {
              try {
                await invoke("forget_key");
                onChange(null);
              } catch {
                fail(true);
              }
            }}
          >
            {s.clear}
          </button>
        </div>
      )}
    </div>
  );
}
