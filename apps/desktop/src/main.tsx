import { createRoot } from "react-dom/client";
import { useEffect, useRef, useState } from "react";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { ApiSettings, label, type Api } from "./connections";
import { Live } from "./live";
import { Local } from "./local";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { doubleEscape, samples16, speechAllowed, tick } from "./logic.ts";
import { en, tr } from "./i18n";
import dash from "./dash.svg";
import "./style.css";

const icons = {
  settings: "M3 7h10m4 0h4M3 17h4m4 0h10M13 5h4v4h-4zM7 15h4v4H7z",
  close: "m6 6 12 12M6 18 18 6",
  min: "M5 12h14",
  back: "m14 6-6 6 6 6",
  mic: "M9 6a3 3 0 1 1 6 0v6a3 3 0 1 1-6 0zM5 11v1a7 7 0 0 0 14 0v-1M12 19v3",
  enter: "M12 20V4m-7 7 7-7 7 7",
  stop: "M6 6h12v12H6z",
  arrow: "M4 12h16m-7-7 7 7-7 7",
  shield: "M12 2 4 6v6q0 6 8 10 8-4 8-10V6zM9 12l2 2 4-5",
  cursor: "M4 3l16 9-7 2-3 7z",
  dots: "M5 12h1m6 0h1m6 0h1",
};
function Icon({ name }: { name: keyof typeof icons }) {
  return (
    <svg
      width="18"
      height="18"
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
    >
      <path
        d={icons[name]}
        stroke="currentColor"
        strokeWidth="1.75"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
function control(
  name: keyof typeof icons,
  label: string,
  action: () => void,
  style = "icon",
) {
  return (
    <button className={style} title={label} aria-label={label} onClick={action}>
      <Icon name={name} />
    </button>
  );
}
type Phase =
  | "idle"
  | "opening"
  | "listening"
  | "transcribing"
  | "thinking"
  | "login"
  | "error"
  | "result";
type Mode = "dry" | "guide" | "chat";
type Model = { slug: string; name: string };
type Preview = {
  decision: "confirm" | "deny" | "allow";
  verb: string;
  elapsed: number;
  detail: string;
};
async function downsample(blob: Blob) {
  const audio = new AudioContext();
  try {
    const decoded = await audio.decodeAudioData(await blob.arrayBuffer());
    const render = new OfflineAudioContext(
      1,
      Math.ceil(decoded.duration * 16000),
      16000,
    );
    const clip = render.createBufferSource();
    clip.buffer = decoded;
    clip.connect(render.destination);
    clip.start();
    return samples16((await render.startRendering()).getChannelData(0));
  } finally {
    await audio.close();
  }
}

function App() {
  const [lang, setLang] = useState(
    () =>
      localStorage.locale ||
      (navigator.language.startsWith("tr") ? "tr" : "en"),
  );
  const s = lang === "tr" ? tr : en;
  const [accepted, accept] = useState(localStorage.notice === "1");
  const [check, setCheck] = useState(false);
  const [settings, configure] = useState(false);
  const [live, setLive] = useState(false);
  const [available, setAvailable] = useState(false);
  const [voice, enable] = useState(false);
  const [reduced, reduce] = useState(
    matchMedia("(prefers-reduced-motion: reduce)").matches,
  );
  const [text, setText] = useState("");
  const [phase, setPhase] = useState<Phase>("idle");
  const [response, setResponse] = useState("");
  const [models, setModels] = useState<Model[]>([]);
  const [model, pick] = useState("");
  const [mode, setMode] = useState<Mode>("dry");
  const [copy, setCopy] = useState("");
  const [panel, showPanel] = useState(0);
  const [api, setApi] = useState<Api | null>(null);
  const [viaKey, setViaKey] = useState(false);
  const [localModel, setLocalModel] = useState("");
  const [loadingModel, setLoadingModel] = useState(false);
  const [loadFailed, setLoadFailed] = useState(false);
  const loadingSerial = useRef(0);
  const [plan, setPlan] = useState(false);
  const [compact, setCompact] = useState(true);
  const active = viaKey ? api : null;
  const destination = localModel
    ? "Ollama"
    : active
      ? label(active)
      : "ChatGPT";
  const localError =
    lang === "tr"
      ? "Ollama ve seçilen yerel modeli kontrol et."
      : "Check Ollama and the selected local model.";
  const rec = useRef<MediaRecorder | null>(null);
  const previous = useRef(-1),
    serial = useRef(0),
    wantsAudio = useRef(false);
  const input = useRef<HTMLTextAreaElement>(null);
  const pointer = useRef<HTMLSpanElement>(null);
  const pending = [
    "opening",
    "listening",
    "transcribing",
    "thinking",
    "login",
  ].includes(phase);
  const native = isTauri();
  useEffect(() => {
    if (native)
      void invoke<boolean>("supports_live")
        .then(setAvailable)
        .catch(() => setAvailable(false));
  }, [native]);
  const moving =
    native &&
    !reduced &&
    ["listening", "transcribing", "thinking"].includes(phase);
  useEffect(() => {
    if (!moving) return;
    void invoke("feedback", { active: true }).catch(() => {});
    return () => {
      void invoke("feedback", { active: false }).catch(() => {});
    };
  }, [moving]);
  useEffect(() => {
    document.documentElement.lang = lang;
    localStorage.locale = lang;
  }, [lang]);
  useEffect(() => {
    if (!pending || reduced) return;
    const start = performance.now();
    let frame = 0;
    function paint(now: number) {
      if (pointer.current)
        pointer.current.style.transform =
          "rotate(" + tick((now - start) / 1000) + "deg)";
      frame = requestAnimationFrame(paint);
    }
    frame = requestAnimationFrame(paint);
    return () => {
      cancelAnimationFrame(frame);
      if (pointer.current) pointer.current.style.transform = "";
    };
  }, [pending, reduced, phase]);
  function reset() {
    serial.current++;
    wantsAudio.current = false;
    const active = rec.current;
    if (active?.state === "recording") active.stop();
    if (phase === "login") void invoke("sign_out").catch(() => {});
    setPhase("idle");
    setResponse("");
  }
  function select(next: Mode) {
    reset();
    if ((next === "chat") !== (mode === "chat")) setText("");
    setMode(next);
    input.current?.focus();
  }
  function activate(key: boolean, local = "") {
    const request = ++loadingSerial.current;
    setLoadFailed(false);
    setLoadingModel(!!local);
    if (local) {
      void invoke("ollama_prepare", { model: local })
        .catch(() => {
          if (request === loadingSerial.current) setLoadFailed(true);
        })
        .finally(() => {
          if (request === loadingSerial.current) setLoadingModel(false);
        });
    }
    setLocalModel(local);
    setViaKey(key);
    setText("");
    configure(false);
    select("chat");
  }
  function summary(reply: Preview) {
    return [
      reply.verb,
      reply.detail,
      reply.decision === "deny"
        ? s.denied
        : reply.decision === "confirm"
          ? s.confirm
          : s.allow,
    ]
      .filter(Boolean)
      .join("  ·  ");
  }
  async function send(raw: string) {
    const value = raw.trim();
    if (!value || !accepted) return;
    const attempt = ++serial.current;
    setResponse("");
    setText(value);
    setPhase("thinking");
    try {
      let output: string;
      if (mode === "chat") {
        const progress = new Channel<string>();
        let finished = false;
        progress.onmessage = (chunk) => {
          if (!finished && !plan && serial.current === attempt)
            setResponse((previous) => previous + chunk);
        };
        const reply = await invoke<{ answer?: string; steps?: Preview[] }>(
          localModel ? "ollama_ask" : active ? "api_ask" : "ask",
          {
            model: localModel || active?.model || model,
            provider: active?.id,
            text: value,
            plan,
            progress,
          },
        ).finally(() => {
          finished = true;
        });
        output =
          reply.steps
            ?.map((step, i) => i + 1 + ". " + summary(step))
            .join("\n") ??
          reply.answer ??
          "";
      } else
        output = summary(
          await invoke<Preview>("preview", {
            text: value,
            guide: mode === "guide",
          }),
        );
      if (serial.current !== attempt) return;
      setResponse(output);
      setPhase("result");
    } catch (error) {
      const reasons: Record<string, string> = {
        quota: s.quota,
        model: s.modelFail,
        plan: s.invalidPlan,
        access: s.access,
      };
      if (serial.current === attempt) {
        setResponse(
          mode === "chat"
            ? (reasons[String(error)] ??
                (localModel ? localError : active ? s.apiFail : s.chatFail))
            : s.unknown,
        );
        setPhase("error");
      }
    }
  }
  async function connect(newAccount = false) {
    const current = ++serial.current;
    setPhase("login");
    setResponse("");
    try {
      const list = await invoke<Model[]>("sign_in", { newAccount });
      if (serial.current !== current) return;
      setModels(list);
      pick(list[0].slug);
      setLocalModel("");
      setViaKey(false);
      setMode("chat");
      setText("");
      configure(false);
      setPhase("idle");
    } catch {
      if (serial.current === current) {
        setResponse(s.connectError);
        setPhase("error");
      }
    }
  }
  async function mic() {
    if (wantsAudio.current) {
      wantsAudio.current = false;
      if (rec.current?.state === "recording") {
        setPhase("transcribing");
        rec.current.stop();
      } else reset();
      return;
    }
    if (pending || !accepted || settings || live) return;
    if (!speechAllowed(mode, voice)) {
      showPanel(3);
      configure(true);
      setResponse(s.voiceNeeded);
      return;
    }
    const current = ++serial.current;
    setResponse("");
    wantsAudio.current = true;
    let stream: MediaStream | undefined;
    const release = () => stream?.getTracks().forEach((track) => track.stop());
    try {
      setPhase("opening");
      stream = await navigator.mediaDevices.getUserMedia({
        audio: { channelCount: 1 },
        video: false,
      });
      if (serial.current !== current || !wantsAudio.current) {
        release();
        return;
      }
      const recorder = new MediaRecorder(stream);
      rec.current = recorder;
      const chunks: Blob[] = [];
      recorder.ondataavailable = (event) => chunks.push(event.data);
      const deadline = setTimeout(() => {
        if (recorder.state === "recording") recorder.stop();
      }, 29000);
      recorder.onstop = async () => {
        clearTimeout(deadline);
        release();
        if (serial.current !== current) return;
        wantsAudio.current = false;
        rec.current = null;
        setPhase("transcribing");
        try {
          const samples = await downsample(
            new Blob(chunks, { type: recorder.mimeType }),
          );
          if (serial.current !== current) return;
          const transcript = await invoke<string>("transcribe", {
            samples,
            language: lang,
          });
          if (serial.current === current) {
            setText(transcript);
            await send(transcript);
          }
        } catch {
          if (serial.current === current) {
            setPhase("error");
            setResponse(s.voiceError);
          }
        }
      };
      recorder.start();
      setPhase("listening");
    } catch {
      release();
      if (serial.current === current) {
        wantsAudio.current = false;
        setPhase("error");
        setResponse(s.voiceError);
      }
    }
  }
  useEffect(() => {
    const keydown = (e: KeyboardEvent) => {
      if (e.repeat) return;
      if (e.key === "Escape") {
        if (doubleEscape(previous.current, performance.now())) {
          reset();
          configure(false);
          setLive(false);
          previous.current = -1;
        } else previous.current = performance.now();
      }
      if (e.code === "Space" && e.ctrlKey) {
        e.preventDefault();
        if (!wantsAudio.current) void mic();
      }
    };
    const keyup = (e: KeyboardEvent) => {
      if (e.code === "Space" && wantsAudio.current) void mic();
    };
    const blur = () => {
      if (wantsAudio.current) reset();
    };
    window.addEventListener("keydown", keydown);
    window.addEventListener("keyup", keyup);
    window.addEventListener("blur", blur);
    return () => {
      window.removeEventListener("keydown", keydown);
      window.removeEventListener("keyup", keyup);
      window.removeEventListener("blur", blur);
    };
  });
  const command = async (login = false) => {
    const exe = await invoke<string>("mcp_path").catch(() => "nosedive");
    const line = login
      ? "claude auth login"
      : "claude mcp add --transport stdio nosedive -- '" +
        exe.replaceAll("'", "''") +
        "' mcp" +
        (compact ? " --compact" : "");
    try {
      await navigator.clipboard.writeText(line);
      setCopy(s.copied);
    } catch {
      setCopy(line);
    }
  };
  const status = {
    idle:
      mode === "chat" && localModel && loadingModel
        ? lang === "tr"
          ? "Yerel model yükleniyor"
          : "Loading local model"
        : s.ready,
    opening: s.opening,
    listening: s.listen,
    transcribing: s.transcribe,
    thinking: response ? s.streaming : s.think,
    login: s.waiting,
    error: s.fail,
    result: mode === "chat" && !plan ? s.response : s.done,
  }[phase];
  return (
    <main data-reduce={reduced} className={phase}>
      <header data-tauri-drag-region>
        <img className="dash" src={dash} alt="" draggable={false} />
        <b>Nosedive</b>
        <span className="fill" data-tauri-drag-region />
        <button
          className="lang"
          onClick={() => {
            setLang(lang === "tr" ? "en" : "tr");
            setResponse("");
          }}
        >
          {s.lang}
        </button>
        {accepted &&
          control(
            settings || live ? "back" : "settings",
            settings || live ? s.back : s.settings,
            () => {
              reset();
              if (live) setLive(false);
              else configure(!settings);
            },
          )}
        {control("min", s.min, () => {
          if (live) setLive(false);
          if (native) void getCurrentWindow().minimize();
        })}
        {control("close", s.exit, () => {
          if (native) void getCurrentWindow().close();
        })}
      </header>
      {!accepted ? (
        <section className="notice">
          <h1>
            <Icon name="shield" />
            {s.before}
          </h1>
          <p>{s.notice}</p>
          <label>
            <input
              type="checkbox"
              checked={check}
              onChange={(e) => setCheck(e.target.checked)}
            />
            {s.opt}
          </label>
          <button
            className="primary"
            disabled={!check}
            onClick={() => {
              localStorage.notice = "1";
              accept(true);
            }}
          >
            {s.start}
            <Icon name="arrow" />
          </button>
        </section>
      ) : live ? (
        <Live tr={lang === "tr"} />
      ) : settings ? (
        <section className="prefs">
          <div className="tabs">
            {["ChatGPT", "API", "Claude Code", s.audio, "Ollama"].map(
              (name, i) => (
                <button
                  key={name}
                  disabled={phase === "login"}
                  aria-pressed={i === panel}
                  onClick={() => {
                    showPanel(i);
                    setCopy("");
                    setResponse("");
                  }}
                >
                  {name}
                </button>
              ),
            )}
          </div>
          {response && <aside role="alert">{response}</aside>}
          {panel === 0 ? (
            <div>
              <strong>{s.connect}</strong>
              <p>{s.account}</p>
              {model ? (
                <>
                  <select
                    aria-label="Model"
                    value={model}
                    onChange={(e) => pick(e.target.value)}
                  >
                    {models.map((m) => (
                      <option key={m.slug} value={m.slug}>
                        {m.name || m.slug}
                      </option>
                    ))}
                  </select>
                  <button className="small" onClick={() => activate(false)}>
                    {s.select}
                  </button>
                  <button
                    className="small"
                    onClick={() => {
                      void invoke("sign_out");
                      pick("");
                      setModels([]);
                      select("dry");
                    }}
                  >
                    {s.out}
                  </button>
                </>
              ) : phase === "login" ? (
                <button className="small" onClick={reset}>
                  {s.waiting} · {s.cancel}
                </button>
              ) : (
                <>
                  <button onClick={() => connect()} className="signin">
                    {s.signin}
                  </button>
                  <button className="small" onClick={() => connect(true)}>
                    {s.other}
                  </button>
                </>
              )}
            </div>
          ) : panel === 1 ? (
            <ApiSettings
              s={s}
              active={api}
              onChange={(next) => {
                setApi(next);
                if (next) activate(true);
                else {
                  setViaKey(false);
                  select("dry");
                }
              }}
            />
          ) : panel === 2 ? (
            <div>
              <strong>Claude Code · MCP</strong>
              <p>{s.claude}</p>
              <label>
                <input
                  type="checkbox"
                  checked={compact}
                  onChange={(e) => {
                    setCompact(e.target.checked);
                    setCopy("");
                  }}
                />
                {s.compact}
              </label>
              <div className="row">
                <button className="small" onClick={() => command(true)}>
                  {s.loginCommand}
                </button>
                <button className="small" onClick={() => command()}>
                  {s.copy}
                </button>
              </div>
              <code>{copy}</code>
            </div>
          ) : panel === 4 ? (
            <Local tr={lang === "tr"} onUse={(name) => activate(false, name)} />
          ) : (
            <>
              <div>
                <label>
                  <input
                    type="checkbox"
                    checked={voice}
                    onChange={(e) => enable(e.target.checked)}
                  />
                  {s.mic}
                </label>
                <p>{s.voiceInfo}</p>
              </div>
              <label>
                <input
                  type="checkbox"
                  checked={reduced}
                  onChange={(e) => reduce(e.target.checked)}
                />
                {s.motion}
              </label>
            </>
          )}
        </section>
      ) : (
        <>
          <section className="modes">
            {(["dry", "guide", "chat"] as const).map((m) => (
              <button
                key={m}
                aria-pressed={mode === m}
                onClick={() => {
                  if (m === "chat" && !model && !active && !localModel) {
                    reset();
                    showPanel(0);
                    configure(true);
                  } else select(m);
                }}
              >
                {m === "chat" ? s.ai : s[m]}
              </button>
            ))}
            {available && mode !== "chat" && (
              <button
                className="liveButton"
                disabled={pending}
                onClick={() => {
                  reset();
                  setLive(true);
                }}
              >
                {lang === "tr" ? "Kontrol" : "Control"}
              </button>
            )}
            <span className="fill" />
            <span className="route">
              <i />
              {mode === "chat" ? destination : s.local}
            </span>
          </section>
          <div className="composer">
            <textarea
              aria-label={s.input}
              ref={input}
              rows={1}
              autoFocus
              value={text}
              maxLength={4096}
              placeholder={s.type}
              disabled={pending}
              onKeyDown={(e) => {
                if (
                  e.key === "Enter" &&
                  !e.shiftKey &&
                  !e.nativeEvent.isComposing
                ) {
                  e.preventDefault();
                  void send(text);
                }
              }}
              onChange={(e) => {
                setText(e.target.value);
                if (!pending) reset();
              }}
            />
            {mode !== "chat" &&
              (!pending || phase === "listening") &&
              control("mic", s.mic, mic, "icon mic")}
            {pending ? (
              control("stop", s.cancel, reset, "submit")
            ) : (
              <button
                className="submit"
                disabled={!text.trim()}
                onClick={() => send(text)}
                aria-label={s.send}
              >
                <Icon name="enter" />
              </button>
            )}
          </div>
          <section className="result" aria-live="polite">
            <strong>
              <span className="pointer" ref={pointer}>
                <Icon name="cursor" />
              </span>
              {status}
            </strong>
            <p>
              {response ||
                (mode === "chat" && localModel && loadFailed && !pending
                  ? localError
                  : "") ||
                (pending
                  ? s.processing
                  : mode === "chat"
                    ? plan
                      ? s.planHint
                      : localModel
                        ? lang === "tr"
                          ? "Metin bu bilgisayardaki Ollama sunucusuna gider."
                          : "Text goes to Ollama on this computer."
                        : s.cloudHint
                    : mode === "guide"
                      ? s.guideHelp
                      : s.idle)}
            </p>
            {!pending && !response && mode !== "chat" && (
              <div className="examples">
                {(mode === "guide"
                  ? [s.example, "Circle #1", "Inspect #2"]
                  : s.samples
                ).map((item) => (
                  <button
                    key={item}
                    onClick={() => send(item[0].toLowerCase() + item.slice(1))}
                  >
                    {item}
                  </button>
                ))}
              </div>
            )}
          </section>
          <footer>
            <span>
              {mode === "chat"
                ? localModel ||
                  active?.model ||
                  models.find((m) => m.slug === model)?.name ||
                  model
                : s.noAction}
            </span>
            <span className="fill" />
            {mode === "chat" ? (
              <label>
                <input
                  type="checkbox"
                  disabled={pending}
                  checked={plan}
                  onChange={(e) => {
                    reset();
                    setPlan(e.target.checked);
                  }}
                />
                {s.plan}
              </label>
            ) : (
              s.help
            )}
          </footer>
        </>
      )}
    </main>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
