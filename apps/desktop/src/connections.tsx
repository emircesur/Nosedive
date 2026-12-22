import { useState, useRef } from "react";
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
  active,
  onChange,
}: {
  s: typeof en;
  active: Api | null;
  onChange: (api: Api | null) => void;
}) {
  const [id, choose] = useState<Id>(active?.id ?? "deepseek");
  const [model, pick] = useState(active?.model ?? presets[id][1]);
  const field = useRef<HTMLInputElement>(null);
  const [failure, fail] = useState(false);
  const [busy, setBusy] = useState(false);
  const plan = id.startsWith("mimo-");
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
            pick(presets[next][1]);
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
        <input
          className="field"
          list="models"
          autoComplete="off"
          spellCheck="false"
          value={model}
          aria-label="Model"
          onChange={(e) => pick(e.target.value)}
        />
        <datalist id="models">
          {presets[id].slice(1).map((value) => (
            <option key={value} value={value} />
          ))}
        </datalist>
      </div>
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
