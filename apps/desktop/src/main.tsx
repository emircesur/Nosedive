import { Pet } from "./pet";
import { Boundary } from "./crash";
import { CopyReply, Retry, Rich, useFollow } from "./message";
import { bytes } from "./store.ts";
import { useJobs } from "./team";
import { type Role } from "./characters";
import { names, useTeam } from "./characters";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { Studio, type Entry } from "./studio";
import { context } from "./profile";
import { Avatar } from "./wave";
import { createRoot } from "react-dom/client";
import { useEffect, useRef, useState } from "react";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { ApiSettings, label, reconnect, type Api } from "./connections";
import { NoteCard } from "./note";
import { sttProblem, warmEars, writeDown } from "./stt.ts";
import { Live } from "./live";
import { Flow } from "./flow";
import { reply, type Mind } from "./mind.ts";
import { Updates, useUpdates } from "./update";
import { useWake } from "./wake";
import { stopWord } from "./listen.ts";
import { Local } from "./local";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { doubleEscape, samples16, speechAllowed, tick } from "./logic.ts";
import { en, tr } from "./i18n";
import mark from "./mark.svg";
import { Brand, Dock, Orb, measure } from "./wave";
import { NotchChat, type Bar, type Tab } from "./notch";
import { useSound, VoiceSettings, ReadChoice } from "./voice";
import { Devices, Mobile } from "./mobile";
import {
  AudioLines,
  Volume2,
  VolumeX,
  ArrowUp,
  ArrowDown,
  MousePointer2,
  PanelTop,
  ShieldCheck,
  Square,
} from "lucide-react";
import "./style.css";
import "./material.css";
import "./studio.css";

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
  notch: "M3 4h18M7 4v5q0 3 3 3h4q3 0 3-3V4M12 16v5m-3-3 3-3 3 3",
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
  const t = lang === "tr",
    audio = useSound(lang);
  const [tab, setTab] = useState(0),
    [task, setTask] = useState("");
  const s = lang === "tr" ? tr : en;
  const [accepted, accept] = useState(localStorage.notice === "1");
  const [check, setCheck] = useState(false);
  const [settings, configure] = useState(false);
  const [live, setLive] = useState(false);
  const [available, setAvailable] = useState(false);
  // Off at startup, unless the person asked for the wake phrase.
  const [voice, enable] = useState(() => localStorage.wake === "1");
  const [wake, setWake] = useState(() => localStorage.wake === "1");
  const [woken, rouse] = useState<{ id: number; rest: string } | null>(null);
  const [reduced, reduce] = useState(
    localStorage.reduced === "1" ||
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
  const mind: Mind | null = localModel
    ? { provider: "ollama", model: localModel, name: "Ollama" }
    : active
      ? { provider: active.id, model: active.model, name: label(active) }
      : model
        ? { provider: "account", model, name: "ChatGPT" }
        : null;
  const localError =
    lang === "tr"
      ? "Ollama ve seçilen yerel modeli kontrol et."
      : "Check Ollama and the selected local model.";
  useTeam();
  const { ready: due } = useJobs();
  const [autoAgenda, reviewAgenda] = useState(0);
  const [journal, record] = useState<Entry[]>([]);
  function log(kind: Entry["kind"]) {
    const entry = { role: audio.role, kind, time: Date.now() };
    record((entries) => [entry, ...entries].slice(0, 100));
  }
  const [noseDraft, compose] = useState("");
  const [threads, remember] = useState<Record<string, string[]>>({});
  const threadKey = JSON.stringify([
    audio.role,
    destination,
    localModel || active?.model || model,
  ]);
  const history = threads[threadKey] ?? [];
  const box = useRef<HTMLDivElement>(null);
  const follow = useFollow(
    box,
    response,
    phase,
    threadKey + ":" + history.length + ":" + tab,
  );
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
  const updates = useUpdates(native && accepted);
  useEffect(() => {
    if (!native) return;
    void reconnect()
      .then((found) => {
        if (!found) return;
        setApi((now) => now ?? found);
        setViaKey(true);
      })
      .catch(() => {});
  }, [native]);
  useEffect(() => {
    if (native)
      void invoke<boolean>("supports_live")
        .then(setAvailable)
        .catch(() => setAvailable(false));
  }, [native]);
  const studio = accepted && tab === 1 && !settings && !live;
  const fromStudio = useRef(false);
  const [notch, setNotch] = useState(false);
  const [notchOpen, unfold] = useState(true);
  const [diving, dive] = useState(false);
  const [askVoice, needVoice] = useState(false);
  const [flow, setFlow] = useState(false);
  const [flowing, setFlowing] = useState(false);
  const [halted, haltedAt] = useState(0);
  const flowTalk = useRef<((down: boolean) => void) | null>(null);
  const [talkKey, setTalkKey] = useState(
    () => localStorage.talkKey || "ctrl+space",
  );
  const [talkState, setTalkState] = useState("off");
  const fromKey = useRef(false);
  const [heard, hear] = useState<{ text: string } | null>(null);
  const frame = useRef<HTMLElement>(null);
  const shape = notch ? "notch" : studio ? "studio" : "small";
  const shaped = useRef("small");
  useEffect(() => {
    if (!native || shape !== "notch" || !frame.current) return;
    // The window hugs the panel, so it never covers more of the app below.
    const el = frame.current;
    const watch = new ResizeObserver(() => {
      if (el.offsetHeight)
        void invoke("notch", {
          width: el.offsetWidth,
          height: Math.min(440, el.offsetHeight),
        }).catch(() => setNotch(false));
    });
    watch.observe(el);
    return () => watch.disconnect();
  }, [shape, native]);
  useEffect(() => {
    if (!native || shape === shaped.current) return;
    shaped.current = shape;
    if (shape === "notch") return;
    const w = getCurrentWindow();
    const width = studio ? Math.min(1100, screen.availWidth - 12) : 544;
    const height = studio ? Math.min(730, screen.availHeight - 12) : 558;
    void w
      .setSize(new LogicalSize(width, height))
      .then(() => w.center())
      .catch(() => {});
  }, [studio, shape, native]);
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
    audio.stop();
    serial.current++;
    wantsAudio.current = false;
    const active = rec.current;
    if (active?.state === "recording") active.stop();
    if (phase === "thinking") void invoke("stop_replies").catch(() => {});
    if (phase === "login") void invoke("sign_out").catch(() => {});
    setPhase("idle");
    setResponse("");
    needVoice(false);
  }
  /** Emergency stop: speech, microphone, reply, task and live mode, from any window. */
  function halt() {
    void invoke("stop_everything").catch(() => {});
    reset();
    haltedAt(Date.now());
  }
  const atOnce = useRef({ halt, talk: (_down: boolean) => {} });
  atOnce.current = {
    halt,
    talk: (down) => {
      if (flowing) flowTalk.current?.(down);
      else if (down && !wantsAudio.current) {
        fromKey.current = true;
        void mic();
      } else if (!down && wantsAudio.current && fromKey.current) void mic();
      if (!down) fromKey.current = false;
    },
  };
  useEffect(() => {
    if (!native) return;
    const events = new Channel<string>();
    events.onmessage = (event) => {
      if (event === "stop") atOnce.current.halt();
      else atOnce.current.talk(event === "talk");
    };
    void invoke("keys_listen", { events }).catch(() => {});
  }, [native]);
  const armed = pending || audio.talk || !!audio.call || diving || flowing;
  useEffect(() => {
    if (native) void invoke("keys_arm", { active: armed }).catch(() => {});
  }, [armed, native]);
  useEffect(() => {
    if (!native) return;
    // The shortcut is only taken from other apps while the microphone is allowed.
    let current = true;
    void invoke<boolean>("talk_key", { choice: voice ? talkKey : "off" })
      .then((on) => current && setTalkState(on ? "on" : "off"))
      .catch((reason) => current && setTalkState(String(reason)));
    return () => {
      current = false;
    };
  }, [voice, talkKey, native]);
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
    setTab(fromStudio.current ? 1 : 0);
    fromStudio.current = false;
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
  async function send(raw: string, inStudio = false) {
    const value = raw.trim();
    if (!value || !accepted) return;
    const isChat = inStudio || mode === "chat";
    const previewPlan = plan && !inStudio;
    if (inStudio && ((!localModel && !active && !model) || pending)) return;
    audio.stop();
    const attempt = ++serial.current;
    setResponse("");
    if (!inStudio) setText(value);
    if (isChat && bytes(value) > 4096) {
      setResponse(s.tooLong);
      setPhase("error");
      return;
    }
    setPhase("thinking");
    try {
      let output: string;
      if (isChat) {
        const progress = new Channel<string>();
        let finished = false;
        progress.onmessage = (chunk) => {
          if (!finished && !previewPlan && serial.current === attempt)
            setResponse((previous) => previous + chunk);
        };
        const prompt = previewPlan
          ? value
          : await context(audio.role, !!localModel, value, history);
        if (serial.current !== attempt) return;
        const given = await reply<{ answer?: string; steps?: Preview[] }>(
          mind!,
          prompt,
          previewPlan,
          progress,
        ).finally(() => {
          finished = true;
        });
        output =
          given.steps
            ?.map((step, i) => i + 1 + ". " + summary(step))
            .join("\n") ??
          given.answer ??
          "";
      } else
        output = summary(
          await invoke<Preview>("preview", {
            text: value,
            guide: mode === "guide",
          }),
        );
      if (serial.current !== attempt) return;
      if (isChat && !previewPlan) {
        remember((old) => ({
          ...old,
          [threadKey]: [...history.slice(-18), value, output],
        }));
        if (inStudio) compose("");
        else setText("");
        log("chat");
      }
      if (!isChat) log("preview");
      setResponse(output);
      void audio.say(output);
      setPhase("result");
    } catch (error) {
      const reasons: Record<string, string> = {
        quota: s.quota,
        model: s.modelFail,
        plan: s.invalidPlan,
        access: s.access,
        size: s.tooLong,
        incomplete: s.cutOff,
        login: s.chatFail,
      };
      if (serial.current === attempt) {
        setResponse(
          isChat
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
      remember({});
      setTab(fromStudio.current ? 1 : 0);
      fromStudio.current = false;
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
  const micReady =
    voice &&
    (audio.cfg.stt === "local" ||
      (audio.cfg.stt === "cloud" ? audio.connected : !!audio.google.trim()));
  function chooseWake(on: boolean) {
    setWake(on);
    if (on) {
      localStorage.wake = "1";
      enable(true);
    } else localStorage.removeItem("wake");
  }
  const waitingForName =
    wake &&
    voice &&
    accepted &&
    available &&
    audio.cfg.stt === "local" &&
    !pending &&
    !audio.call &&
    !audio.talk &&
    !diving &&
    !flowing;
  useWake(
    waitingForName,
    t,
    audio.role,
    (rest) => {
      if (stopWord(rest)) return;
      openFlow();
      rouse({ id: Date.now(), rest });
    },
    () => {
      chooseWake(false);
      audio.fail(t ? "Mikrofon açılamadı." : "Could not open the microphone.");
    },
  );
  async function mic() {
    if (wantsAudio.current) {
      wantsAudio.current = false;
      if (rec.current?.state === "recording") {
        setPhase("transcribing");
        rec.current.stop();
      } else reset();
      return;
    }
    if (
      pending ||
      !accepted ||
      settings ||
      flow ||
      (live && (!notch || diving)) ||
      (tab !== 0 && !studio) ||
      audio.call ||
      document.querySelector("dialog[open]")
    )
      return;
    audio.stop();
    if (!micReady) {
      if (notch) {
        needVoice(true);
        return;
      }
      go(3, 3);
      setResponse(
        t
          ? "Mikrofonu etkinleştir ve ses kaynağını seç."
          : "Allow the microphone and select transcription.",
      );
      return;
    }
    const current = ++serial.current;
    setResponse("");
    wantsAudio.current = true;
    let stream: MediaStream | undefined;
    let disconnect = () => {};
    const release = () => {
      disconnect();
      stream?.getTracks().forEach((track) => track.stop());
    };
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
      disconnect = measure(stream, audio.level);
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
          const transcript = await writeDown(samples, lang, audio.cfg.stt);
          if (serial.current === current) {
            if (live) {
              hear({ text: transcript });
              setPhase("idle");
              return;
            }
            if (studio) compose(transcript);
            else setText(transcript);
            // Cloud chat always waits for Send. On-device chat can answer directly.
            if (
              !studio &&
              (speechAllowed(mode, voice) || (notch && !!localModel))
            )
              await send(transcript);
            else {
              setPhase("idle");
              setTimeout(() => input.current?.focus());
            }
          }
        } catch (reason) {
          if (serial.current === current) {
            setPhase("error");
            setResponse(sttProblem(reason, t));
          }
        }
      };
      recorder.start();
      warmEars(audio.cfg.stt);
      setPhase("listening");
    } catch {
      release();
      if (serial.current === current) {
        wantsAudio.current = false;
        setPhase("error");
        setResponse(
          audio.cfg.stt === "local"
            ? s.voiceError
            : t
              ? "Mikrofonu ve OpenAI ses erişimini kontrol et."
              : "Check microphone and OpenAI audio access.",
        );
      }
    }
  }
  useEffect(() => {
    const keydown = (e: KeyboardEvent) => {
      if (e.repeat) return;
      if (e.key === "Escape") {
        if (doubleEscape(previous.current, performance.now())) {
          halt();
          previous.current = -1;
          // Stop the work but keep the strip or live mode where it is.
          if (notch || flow) return;
          configure(false);
          setLive(false);
          setTab(0);
        } else previous.current = performance.now();
      }
      if (e.code === "Space" && e.ctrlKey) {
        e.preventDefault();
        if (flowing) flowTalk.current?.(true);
        else if (!wantsAudio.current) void mic();
      }
    };
    const keyup = (e: KeyboardEvent) => {
      if (e.code !== "Space") return;
      if (flowing) flowTalk.current?.(false);
      else if (wantsAudio.current && !fromKey.current) void mic();
    };
    const blur = () => {
      // The talk key keeps working while another window has the focus.
      if (wantsAudio.current && !fromKey.current) reset();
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
    transcribing:
      audio.cfg.stt === "local"
        ? s.transcribe
        : t
          ? "Yazıya çevriliyor"
          : "Transcribing",
    thinking: response ? s.streaming : s.think,
    login: s.waiting,
    error: s.fail,
    result: mode === "chat" && !plan ? s.response : s.done,
  }[phase];

  function go(i: number, p = 0) {
    reset();
    setNotch(false);
    reviewAgenda(0);
    fromStudio.current = studio && i === 3;
    setTab(i);
    configure(i === 3);
    setLive(false);
    setFlow(false);
    setTask("");
    showPanel(p);
    setCopy("");
  }
  function enterChat() {
    if (!model && !active && !localModel) {
      go(3);
      return;
    }
    go(0);
    select("chat");
  }
  function openControl(goal = "") {
    go(0);
    hear(null);
    setTask(goal);
    setLive(true);
  }
  function openFlow() {
    go(0);
    setFlow(true);
  }
  const hasModel = !!(model || active || localModel);
  const deciding = (localStorage["route-" + audio.role] || "rules").replace(
    /^auto:/,
    "",
  );
  // A task can use its own Ollama model or the connected one.
  const decider: Mind | null =
    deciding === "rules"
      ? null
      : deciding === "connected"
        ? mind
        : { provider: "ollama", model: deciding, name: "Ollama" };
  function enterNotch() {
    if (wantsAudio.current || phase === "error") reset();
    if (!live && !flow) {
      if (studio) {
        setText(noseDraft);
        compose("");
      }
      if (hasModel) {
        setMode("chat");
        setPlan(false);
      } else if (mode === "chat") setMode("dry");
    }
    reviewAgenda(0);
    configure(false);
    setTab(0);
    unfold(true);
    setNotch(true);
  }
  const hearing = phase === "opening" || phase === "listening";
  const bar: Bar = {
    tr: t,
    role: audio.role,
    level: audio.level,
    still: reduced,
    open: notchOpen,
    unfold: (open) => {
      if (!open && (askVoice || (live && phase === "error"))) reset();
      unfold(open);
    },
    hearing,
    waiting: pending && !hearing,
    mic: () => void (pending && !hearing ? reset() : mic()),
    exit: () => {
      if (wantsAudio.current) reset();
      setNotch(false);
    },
    settings: () => go(3, 3),
    askVoice,
    notice: askVoice
      ? t
        ? "Mikrofon kapalı. Bir kez izin ver, sonra buradan konuş."
        : "The microphone is off. Allow it once, then talk from here."
      : live && phase === "error"
        ? response
        : "",
  };
  const occupied =
    pending || live || flowing || diving || phase === "login" || !!audio.call;
  const notchTabs: Tab[] = [
    {
      label: hasModel ? (t ? "Sohbet" : "Chat") : t ? "Deneme" : "Dry-run",
      on: true,
      pick: () => {},
    },
    ...(available
      ? [
          {
            label: t ? "Canlı" : "Live",
            on: false,
            pick: () => {
              reset();
              setFlow(true);
            },
          },
          {
            label: t ? "Görev" : "Task",
            on: false,
            pick: () => {
              reset();
              hear(null);
              setTask(text.trim() || " ");
              setText("");
              setLive(true);
            },
          },
        ]
      : []),
  ];
  const back = live || flow || settings || tab !== 0;
  const listening = phase === "listening",
    isBusy = pending && !listening;
  const showText = !!response || !!(mode === "chat" && loadFailed);
  const onMic = audio.talk ? audio.stop : isBusy ? reset : mic;
  return (
    <main
      ref={frame}
      className={phase}
      data-studio={studio}
      data-notch={notch}
      data-reduce={reduced}
    >
      {!notch && (
        <header data-tauri-drag-region>
          <Brand />
          <span className="fill" data-tauri-drag-region />
          {accepted && due.length > 0 && !pending && !live && !flow && (
            <button
              className="dueNow"
              onClick={() => {
                go(1);
                compose("");
                audio.choose(due[0].role as Role);
                reviewAgenda(Date.now());
              }}
            >
              {due.length + (t ? " görev zamanı geldi" : " due")}
            </button>
          )}
          <button
            className="lang"
            onClick={() => {
              reset();
              setLang(t ? "en" : "tr");
            }}
          >
            {s.lang}
          </button>
          {accepted && updates.found && !occupied && !settings && (
            <button className="dueNow" onClick={() => go(3, 5)}>
              {t ? "Yeni sürüm" : "Update"}
            </button>
          )}
          {accepted &&
            control(
              back ? "back" : "settings",
              back ? s.back : s.settings,
              () => go(settings && fromStudio.current ? 1 : back ? 0 : 3),
            )}
          {accepted &&
            native &&
            !settings &&
            control(
              "notch",
              t ? "Ekranın üstüne sabitle" : "Dock to the top of the screen",
              enterNotch,
            )}
          {control("min", s.min, () => {
            // Never leave a microphone or desktop task running out of sight.
            if (
              live ||
              flowing ||
              audio.call ||
              ["opening", "listening"].includes(phase)
            )
              go(0);
            if (native) void getCurrentWindow().minimize();
          })}
          {control("close", s.exit, () => {
            reset();
            if (native) void getCurrentWindow().close();
          })}
        </header>
      )}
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
          <ReadChoice audio={audio} />
          <p>
            {t
              ? "İlk açılışta Windows sesi kullanılır. Mikrofon kapalı."
              : "Windows voice on first use. Microphone is off."}
          </p>
          <button
            className="primary"
            disabled={!check}
            onClick={() => {
              localStorage.notice = "1";
              accept(true);
              go(1);
            }}
          >
            {s.start}
            <Icon name="arrow" />
          </button>
        </section>
      ) : flow ? (
        <Flow
          tr={t}
          audio={audio}
          mind={mind ?? decider}
          voice={micReady}
          allow={() => {
            if (voice && !micReady) go(3, 3);
            else enable(true);
          }}
          bar={notch ? bar : undefined}
          tabs={[
            {
              label: hasModel
                ? t
                  ? "Sohbet"
                  : "Chat"
                : t
                  ? "Deneme"
                  : "Dry-run",
              on: false,
              pick: () => setFlow(false),
            },
            { label: t ? "Canlı" : "Live", on: true, pick: () => {} },
          ]}
          still={reduced}
          halt={halt}
          halted={halted}
          wake={{
            on: wake,
            ready: audio.cfg.stt === "local",
            set: chooseWake,
            done: () => rouse(null),
          }}
          woken={woken}
          talk={flowTalk}
          onActive={setFlowing}
          onDock={(open) => {
            if (!native) return;
            unfold(open);
            setNotch(true);
          }}
        />
      ) : live ? (
        <Live
          tr={t}
          model={
            deciding === "connected" && !mind
              ? ""
              : localStorage["route-" + audio.role] || "rules"
          }
          mind={decider}
          role={audio.role}
          draft={task}
          log={log}
          say={(msg) => void audio.say(msg, "steps")}
          bar={notch ? bar : undefined}
          heard={heard}
          onBusy={dive}
          onStart={() => {
            if (native && localStorage.autoNotch === "1") {
              unfold(true);
              setNotch(true);
            }
          }}
          chat={() => {
            reset();
            setLive(false);
            if (hasModel) setMode("chat");
            else setMode("dry");
          }}
        />
      ) : notch ? (
        <NotchChat
          bar={bar}
          tabs={notchTabs}
          state={audio.talk ? "talking" : phase}
          status={status}
          field={input}
          text={text}
          setText={(value) => {
            setText(value);
            if (phase === "error" || askVoice) reset();
          }}
          send={() => void send(text)}
          stop={reset}
          pending={pending}
          chat={mode === "chat"}
          destination={
            destination + " · " + (localModel || active?.model || model)
          }
          question={
            phase === "thinking" || phase === "error" || mode !== "chat"
              ? phase === "idle"
                ? ""
                : text
              : (history.at(-2) ?? "")
          }
          answer={
            response ||
            (mode === "chat" && !pending ? (history.at(-1) ?? "") : "")
          }
          placeholder={mode === "chat" ? s.input : s.type}
        />
      ) : settings ? (
        <section className="prefs">
          <div className="tabs">
            {[
              "ChatGPT",
              "API",
              "Claude Code",
              s.audio,
              "Ollama",
              ...(updates.able ? [t ? "Sürüm" : "Version"] : []),
            ].map((name, i) => (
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
            ))}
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
                      remember({});
                      void invoke("sign_out").catch(() => {});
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
              tr={t}
              active={api}
              onChange={(next) => {
                remember({});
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
          ) : panel === 5 ? (
            <Updates tr={t} updates={updates} occupied={occupied} />
          ) : panel === 4 ? (
            <Local tr={lang === "tr"} onUse={(name) => activate(false, name)} />
          ) : (
            <>
              <VoiceSettings
                audio={audio}
                voice={voice}
                enable={enable}
                talk={{
                  key: talkKey,
                  state: talkState,
                  choose: (key) => {
                    localStorage.talkKey = key;
                    setTalkKey(key);
                  },
                }}
              />
              <label>
                <input
                  type="checkbox"
                  checked={reduced}
                  onChange={(e) => {
                    reduce(e.target.checked);
                    localStorage.reduced = e.target.checked ? "1" : "0";
                  }}
                />
                {s.motion}
              </label>
            </>
          )}
        </section>
      ) : tab === 2 ? (
        <Devices tr={t} role={audio.role} mind={mind} />
      ) : tab === 1 ? (
        <Studio
          key={audio.role + String(autoAgenda)}
          autoAgenda={!!autoAgenda}
          removed={(id) => {
            reset();
            compose("");
            remember((old) =>
              id.startsWith("bot-")
                ? Object.fromEntries(
                    Object.entries(old).filter(
                      ([key]) => JSON.parse(key)[0] !== id,
                    ),
                  )
                : old,
            );
            audio.choose("nose");
          }}
          halt={halt}
          audio={audio}
          reduced={reduced}
          voice={voice}
          localModel={localModel}
          mind={mind}
          profileEvents={journal}
          history={history}
          draft={noseDraft}
          answer={response}
          state={phase}
          status={status}
          pending={pending}
          model={localModel || active?.model || model}
          destination={destination}
          clear={() => {
            reset();
            remember((prev) => ({ ...prev, [threadKey]: [] }));
          }}
          reset={reset}
          setDraft={compose}
          send={() => void send(noseDraft, true)}
          mic={onMic}
          go={go}
          task={openControl}
        />
      ) : (
        <>
          <section className="modes">
            {(["dry", "guide", "chat"] as const).map((m) => (
              <button
                key={m}
                aria-pressed={mode === m}
                onClick={() => (m === "chat" ? enterChat() : select(m))}
              >
                {m === "chat" ? s.ai : s[m]}
              </button>
            ))}
            {available && (
              <button
                className="flowButton"
                disabled={pending}
                onClick={openFlow}
              >
                {t ? "Canlı" : "Live"}
              </button>
            )}
            {available && (
              <button
                className="liveButton"
                disabled={pending}
                onClick={() => openControl()}
              >
                {t ? "Kontrol" : "Control"}
              </button>
            )}
            <span className="fill" />
            <span className="route">
              <i />
              {mode === "chat"
                ? destination
                : audio.cfg.stt !== "local" && voice
                  ? audio.cfg.stt === "cloud"
                    ? "OpenAI STT"
                    : "Gemini STT"
                  : s.local}
            </span>
          </section>
          {mode === "chat" && !plan ? (
            <>
              <div className="noseHeader chatHead">
                <Avatar
                  role={audio.role}
                  state={audio.talk ? "talking" : phase}
                />
                <strong>{names[audio.role]}</strong>
                <span className="fill" />
                <button className="small" onClick={onMic}>
                  {pending ? s.cancel : audio.talk ? s.cancel : s.mic}
                </button>
                <button
                  className="small"
                  disabled={pending}
                  onClick={() => {
                    reset();
                    remember((prev) => ({ ...prev, [threadKey]: [] }));
                  }}
                >
                  {t ? "Temizle" : "Clear"}
                </button>
              </div>
              <div
                className="messages"
                aria-live="polite"
                ref={box}
                onScroll={follow}
              >
                {!history.length && !pending && (
                  <div className="bubble">
                    {loadFailed
                      ? localError
                      : localModel
                        ? t
                          ? "Yerel sohbet · Profil ve hafıza açık."
                          : "Local chat · Profile and memory on."
                        : (t
                            ? "Mesajlar ve son konuşma bağlamı şu sağlayıcıya gönderilir · "
                            : "Messages and recent context go to ") +
                          destination}
                  </div>
                )}
                {history.map((m, i) =>
                  i % 2 ? (
                    <div className="answer" key={i}>
                      <div className="bubble">
                        <Rich text={m} />
                      </div>
                      <CopyReply text={m} tr={t} />
                    </div>
                  ) : (
                    <div className="bubble mine" key={i}>
                      {m}
                    </div>
                  ),
                )}
                {pending && text && <div className="bubble mine">{text}</div>}
                {(pending || phase === "error") && (
                  <div className="bubble">
                    {response && phase === "thinking" ? (
                      <Rich text={response} />
                    ) : (
                      response || status
                    )}
                  </div>
                )}
                {phase === "error" && !!text.trim() && (
                  <Retry tr={t} onClick={() => void send(text)} />
                )}
              </div>
            </>
          ) : (
            <section
              className={"result stage" + (showText ? " hasText" : "")}
              aria-live="polite"
            >
              <Orb
                level={audio.level}
                still={reduced}
                listen={listening}
                waiting={isBusy}
                talk={audio.talk}
                onClick={onMic}
                label={pending || audio.talk ? s.cancel : s.mic}
              />
              <strong>
                <span ref={pointer} className="pointer">
                  <img src={mark} alt="" />
                </span>
                {audio.talk
                  ? t
                    ? "Seslendiriyorum"
                    : "Speaking"
                  : phase === "idle" && mode !== "chat"
                    ? t
                      ? "Seni dinlemeye hazırım"
                      : "Ready when you are"
                    : status}
              </strong>
              <p>
                {response ||
                  (mode === "chat" && loadFailed && !pending
                    ? localError
                    : "") ||
                  (pending
                    ? listening
                      ? t
                        ? "Bitirmek için dokun"
                        : "Tap to finish"
                      : s.processing
                    : mode === "chat"
                      ? plan
                        ? s.planHint
                        : (t
                            ? "Sesli giriş taslak oluşturur. Gönderince "
                            : "Voice creates a draft. Send to ") +
                          destination +
                          (t ? " ile paylaşılır." : ".")
                      : mode === "guide"
                        ? s.guideHelp
                        : t
                          ? "Mikrofona dokun ya da Ctrl + Boşluk tuşlarını basılı tut."
                          : "Tap the mic or hold Ctrl + Space.")}
              </p>
              {!pending && !response && mode !== "chat" && (
                <div className="examples">
                  {(mode === "guide"
                    ? [s.example, "Circle #1", "Inspect #2"]
                    : [
                        s.samples[0],
                        s.samples[1],
                        t ? "Yukarı kaydır" : "Scroll up",
                      ]
                  ).map((item, i) => {
                    const I = [ArrowDown, PanelTop, ArrowUp][i];
                    return (
                      <button
                        key={item}
                        onClick={() =>
                          send(item[0].toLowerCase() + item.slice(1))
                        }
                      >
                        {mode === "guide" ? (
                          <MousePointer2 size={14} />
                        ) : (
                          <I size={14} />
                        )}
                        {item}
                      </button>
                    );
                  })}
                </div>
              )}
            </section>
          )}
          <div className="composer">
            <textarea
              aria-label={s.input}
              ref={input}
              rows={1}
              value={text}
              maxLength={4096}
              disabled={pending}
              placeholder={mode === "chat" ? s.input : s.type}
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
            <button
              className="icon"
              onClick={() => (audio.talk ? audio.stop() : go(3, 3))}
              title={s.audio}
              aria-label={s.audio}
            >
              {audio.cfg.read === "off" ? (
                <VolumeX size={19} />
              ) : (
                <Volume2 size={19} />
              )}
            </button>
            <button
              className="submit"
              disabled={!pending && !text.trim()}
              aria-label={pending ? s.cancel : s.send}
              onClick={() => (pending ? reset() : send(text))}
            >
              {pending ? <Square size={16} /> : <ArrowUp size={20} />}
            </button>
          </div>
          <footer>
            <ShieldCheck size={14} />
            <span>
              {mode === "chat"
                ? localModel || active?.model || model
                : s.noAction}
            </span>
            <span className="fill" />
            {mode === "chat" ? (
              <>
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
                {available && (
                  <button
                    className="small"
                    disabled={pending}
                    onClick={() => openControl(text || " ")}
                  >
                    {t ? "Görevi incele" : "Review task"}
                  </button>
                )}
              </>
            ) : (
              s.help
            )}
          </footer>
        </>
      )}
      {audio.error && <aside role="alert">{audio.error}</aside>}
      {accepted && !notch && <Dock tr={t} tab={settings ? 3 : tab} go={go} />}
    </main>
  );
}
createRoot(document.getElementById("root")!).render(
  <Boundary>
    {"__NOSE_NOTE__" in window ? (
      <NoteCard />
    ) : "__NOSE_PET__" in window ? (
      <Pet />
    ) : window.NosediveAndroid ? (
      <Mobile />
    ) : (
      <App />
    )}
  </Boundary>,
);
