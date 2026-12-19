import { Editor, Decisions } from "./profile";
import { Avatar } from "./wave";
import { gemini, localLoop } from "./conversation";
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { measure, Orb, Faces, type Level, type Role, roles } from "./wave";
import { Volume2, AudioLines, Mic, Headphones } from "lucide-react";

type Voice = { id: string; name: string; lang: string };
type Setup = {
  read: "off" | "answers" | "steps";
  engine: "windows" | "kokoro" | "reader";
  voice: string;
  stt: "local" | "cloud";
  call: "live" | "realtime" | "gemini" | "local";
};
const defaults: Setup = {
  read: "off",
  engine: "windows",
  voice: "",
  stt: "local",
  call: "local",
};
function prefs(id: Role): Setup {
  try {
    return { ...defaults, ...JSON.parse(localStorage["sound-" + id] || "{}") };
  } catch {
    return defaults;
  }
}
async function rtc(
  signal: AbortSignal,
  level: Level,
  mode: string,
  role: Role,
  lang: string,
  ready: () => void,
  text?: string,
) {
  const pc = new RTCPeerConnection(),
    speaker = new Audio(),
    events = pc.createDataChannel("oai-events");
  let release = () => {},
    stream: MediaStream | undefined;
  return new Promise<void>((resolve, reject) => {
    let done = false;
    const timer = setTimeout(() => finish(true), 20000);
    const limit = setTimeout(() => finish(true), text ? 120000 : 600000);
    function finish(failed = false) {
      if (done) return;
      done = true;
      clearTimeout(timer);
      clearTimeout(limit);
      release();
      speaker.pause();
      speaker.srcObject = null;
      stream?.getTracks().forEach((t) => t.stop());
      pc.close();
      signal.removeEventListener("abort", cancel);
      if (failed) reject(Error("call"));
      else resolve();
    }
    const cancel = () => finish();
    if (signal.aborted) {
      cancel();
      return;
    }
    signal.addEventListener("abort", cancel);
    pc.onconnectionstatechange = () => {
      if (["failed", "disconnected", "closed"].includes(pc.connectionState))
        finish(true);
    };
    pc.ontrack = (e) => {
      if (done) return;
      speaker.srcObject = new MediaStream([e.track]);
      void speaker.play().catch(() => finish(true));
    };
    events.onclose = () => finish(true);
    events.onmessage = (e) => {
      try {
        const m = JSON.parse(e.data);
        if (
          m.type === "error" ||
          (m.type === "response.done" && m.response?.status === "failed")
        )
          return finish(true);
        if (
          m.type === (mode === "live" ? "session.started" : "session.created")
        ) {
          clearTimeout(timer);
          ready();
          if (text)
            events.send(
              JSON.stringify({
                type: "response.create",
                response: {
                  output_modalities: ["audio"],
                  input: [
                    {
                      type: "message",
                      role: "user",
                      content: [{ type: "input_text", text }],
                    },
                  ],
                },
              }),
            );
        }
        if (text && m.type === "output_audio_buffer.stopped")
          setTimeout(cancel, 250);
      } catch {
        finish(true);
      }
    };
    async function begin() {
      if (text) pc.addTransceiver("audio", { direction: "recvonly" });
      else {
        stream = await navigator.mediaDevices.getUserMedia({
          audio: { echoCancellation: true },
          video: false,
        });
        if (done) {
          stream.getTracks().forEach((t) => t.stop());
          return;
        }
        release = measure(stream, level);
        pc.addTrack(stream.getAudioTracks()[0], stream);
      }
      const offer = await pc.createOffer();
      if (done) return;
      await pc.setLocalDescription(offer);
      if (done) return;
      const sdp = await invoke<string>("voice_offer", {
        role,
        lang,
        mode,
        sdp: offer.sdp,
      });
      if (!done) await pc.setRemoteDescription({ type: "answer", sdp });
    }
    void begin().catch(() => finish(true));
  });
}
async function play(
  signal: AbortSignal,
  config: Setup,
  text: string,
  lang: string,
  role: Role,
  level: Level,
) {
  if (config.engine === "reader")
    return rtc(signal, level, "reader", role, lang, () => {}, text);
  const data = await invoke<ArrayBuffer>("speech", {
    engine: config.engine,
    voice: config.voice,
    lang,
    text,
  });
  if (signal.aborted) return;
  const ctx = new AudioContext();
  try {
    const clip = ctx.createBufferSource();
    clip.buffer = await ctx.decodeAudioData(data);
    if (signal.aborted) return;
    const meter = ctx.createAnalyser();
    clip.connect(meter);
    meter.connect(ctx.destination);
    const arr = new Float32Array(meter.fftSize);
    await new Promise<void>((resolve) => {
      const timer = setInterval(() => {
        meter.getFloatTimeDomainData(arr);
        level.current = Math.min(
          1,
          Math.sqrt(arr.reduce((sum, x) => sum + x * x, 0) / arr.length) * 6,
        );
      }, 35);
      const cancel = () => clip.stop();
      clip.onended = () => {
        signal.removeEventListener("abort", cancel);
        clearInterval(timer);
        level.current = 0;
        resolve();
      };
      signal.addEventListener("abort", cancel);
      clip.start();
    });
  } finally {
    void ctx.close();
  }
}
export function useSound(lang: string) {
  const tr = lang === "tr";
  const [role, setRole] = useState<Role>(
    roles.find((x) => x === localStorage.role) ?? "dash",
  );
  const [cfg, set] = useState<Setup>(() => prefs(role));
  const [connected, key] = useState(false),
    [talk, speaking] = useState(false),
    [call, calling] = useState(""),
    [error, fail] = useState("");
  const job = useRef<AbortController | null>(null);
  const level = useRef(0);
  function stop() {
    job.current?.abort();
    job.current = null;
    level.current = 0;
    calling("");
    speaking(false);
    fail("");
  }
  useEffect(() => () => job.current?.abort(), []);
  function choose(id: Role) {
    stop();
    setRole(id);
    localStorage.role = id;
    set(prefs(id));
  }
  function change(next: Partial<Setup>) {
    stop();
    const updated = { ...cfg, ...next };
    set(updated);
    localStorage["sound-" + role] = JSON.stringify(updated);
  }
  async function say(
    line: string,
    kind: "test" | "steps" | "answers" = "answers",
  ) {
    if (
      !line.trim() ||
      call ||
      (kind !== "test" &&
        (cfg.read === "off" || (kind === "steps" && cfg.read !== "steps")))
    )
      return;
    stop();
    if (cfg.engine === "reader" && !connected) {
      fail(tr ? "Ses API anahtarı gerekli." : "Voice API key required.");
      return;
    }
    const task = new AbortController();
    job.current = task;
    speaking(true);
    try {
      const chars = Array.from(line.trim());
      for (let i = 0; i < chars.length && !task.signal.aborted;) {
        let chunk = chars.slice(i, i + 980).join("");
        if (i + 980 < chars.length && chunk.lastIndexOf(" ") > 650)
          chunk = chunk.slice(0, chunk.lastIndexOf(" ") + 1);
        i += Array.from(chunk).length;
        if (chunk.trim())
          await play(task.signal, cfg, chunk, lang, role, level);
      }
    } catch {
      if (!task.signal.aborted)
        fail(
          tr
            ? "Ses üretilemedi. Seçili motoru kontrol et."
            : "Check your speech engine.",
        );
    } finally {
      if (job.current === task) {
        job.current = null;
        speaking(false);
      }
    }
  }
  async function start(model: string, google: string) {
    if (call) {
      stop();
      return;
    }
    if (!connected && !["gemini", "local"].includes(cfg.call)) return;
    stop();
    const task = new AbortController();
    job.current = task;
    calling("start");
    try {
      const stream = { signal: task.signal, level, role, lang, state: calling };
      if (cfg.call === "local") {
        if (!model || cfg.engine === "reader") throw Error("local");
        await localLoop(stream, model, (text) =>
          play(task.signal, cfg, text, lang, role, level),
        );
      } else if (cfg.call === "gemini") await gemini(stream, google);
      else
        await rtc(task.signal, level, cfg.call, role, lang, () =>
          calling("open"),
        );
    } catch {
      if (!task.signal.aborted)
        fail(
          cfg.call === "local"
            ? tr
              ? "Mikrofonu, Whisper, Ollama ve yerel sesi kontrol et."
              : "Check the microphone, Whisper, Ollama and local speech."
            : tr
              ? "Ses oturumu kapandı. Mikrofonu ve API erişimini kontrol et."
              : "Voice session ended. Check microphone and API access.",
        );
    } finally {
      if (job.current === task) {
        task.abort();
        job.current = null;
        calling("");
      }
    }
  }
  return {
    level,
    cfg,
    role,
    choose,
    change,
    key,
    connected,
    say,
    talk,
    stop,
    call,
    start,
    error,
    fail,
    tr,
  };
}
export type Sound = ReturnType<typeof useSound>;
export function ReadChoice({ audio }: { audio: Sound }) {
  const { cfg, change, tr } = audio;
  return (
    <label className="setting">
      <Volume2 size={17} />
      {tr ? "Sesli yanıt" : "Speak aloud"}
      <select
        value={cfg.read}
        onChange={(e) => change({ read: e.target.value as Setup["read"] })}
      >
        <option value="off">{tr ? "Kapalı" : "Off"}</option>
        <option value="answers">{tr ? "Yanıtlar" : "Answers"}</option>
        <option value="steps">
          {tr ? "Yanıtlar ve adımlar" : "Answers & actions"}
        </option>
      </select>
    </label>
  );
}
export function VoiceSettings({
  audio,
  voice,
  enable,
}: {
  audio: Sound;
  voice: boolean;
  enable: (v: boolean) => void;
}) {
  const { cfg, change, connected, key, tr } = audio;
  const [secret, edit] = useState(""),
    [voices, list] = useState<Voice[]>([]);
  useEffect(() => {
    void invoke<Voice[]>("list_voices")
      .then(list)
      .catch(() => {});
  }, []);
  async function unlock() {
    audio.stop();
    try {
      key(
        await invoke<boolean>("voice_key", { value: connected ? "" : secret }),
      );
      edit("");
    } catch {
      audio.fail(tr ? "Ses anahtarını kontrol et." : "Check your voice key.");
    }
  }
  return (
    <div className="soundSettings">
      <label className="setting">
        <Mic size={17} />
        {tr ? "Mikrofona izin ver" : "Allow microphone"}
        <input
          type="checkbox"
          checked={voice}
          onChange={(e) => enable(e.target.checked)}
        />
      </label>
      <label className="setting">
        <AudioLines size={17} />
        {tr ? "Konuşmayı yazıya çevir" : "Transcription"}
        <select
          value={cfg.stt}
          onChange={(e) => change({ stt: e.target.value as Setup["stt"] })}
        >
          <option value="local">Whisper · {tr ? "yerel" : "local"}</option>
          <option value="cloud">OpenAI · gpt-transcribe</option>
        </select>
      </label>
      <ReadChoice audio={audio} />
      <label className="setting">
        <Headphones size={17} />
        {tr ? "Ses motoru" : "Speech engine"}
        <select
          value={cfg.engine}
          onChange={(e) =>
            change({
              engine: e.target.value as Setup["engine"],
              voice: e.target.value === "kokoro" ? "af_heart" : "",
            })
          }
        >
          <option value="windows">Windows · {tr ? "yerel" : "local"}</option>
          <option value="kokoro">Kokoro · localhost:8880</option>
          <option value="reader">OpenAI · Realtime mini</option>
        </select>
      </label>
      <div className="row">
        {cfg.engine !== "reader" && (
          <select
            aria-label="Voice"
            value={cfg.voice}
            onChange={(e) => change({ voice: e.target.value })}
          >
            {cfg.engine === "windows" ? (
              <>
                <option value="">{tr ? "Sistem sesi" : "System voice"}</option>
                {voices.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.name} · {v.lang}
                  </option>
                ))}
              </>
            ) : (
              ["af_heart", "am_michael", "bf_emma"].map((x) => (
                <option key={x}>{x}</option>
              ))
            )}
          </select>
        )}
        <button
          className="small"
          onClick={() =>
            audio.talk
              ? audio.stop()
              : audio.say(
                  tr
                    ? "Merhaba, sesimi duyabiliyor musun?"
                    : "Hello, can you hear me?",
                  "test",
                )
          }
        >
          {audio.talk
            ? tr
              ? "Durdur"
              : "Stop"
            : tr
              ? "Sesi dene"
              : "Test voice"}
        </button>
      </div>
      <p>
        {cfg.stt === "local" ? "Whisper · 127.0.0.1:8178. " : ""}
        {tr
          ? "OpenAI seçenekleri sesini veya okunacak metni ücretli API’ye gönderir. Anahtar yalnızca bu oturumda tutulur."
          : "OpenAI options send audio or text to the paid API. Keys stay in memory for this session."}
      </p>
      <div className="row">
        {!connected && (
          <input
            className="field"
            placeholder="OpenAI API key"
            aria-label="OpenAI API key"
            type="password"
            autoComplete="off"
            value={secret}
            onChange={(e) => edit(e.target.value)}
          />
        )}
        <button
          className="small"
          disabled={!connected && !secret}
          onClick={unlock}
        >
          {connected
            ? tr
              ? "Anahtarı sil"
              : "Forget key"
            : tr
              ? "Bağla"
              : "Connect"}
        </button>
      </div>
    </div>
  );
}
export function Nose({
  reduced,
  ollama,
  task,
  localModel,
  audio,
  settings,
  chat,
  voice,
}: {
  reduced: boolean;
  ollama: () => void;
  task: () => void;
  localModel: string;
  audio: Sound;
  settings: () => void;
  chat: () => void;
  voice: boolean;
}) {
  const { role, choose, tr, cfg, call, connected, start } = audio;
  const [panel, open] = useState(""),
    [google, setGoogle] = useState("");
  const local = cfg.call === "local",
    gem = cfg.call === "gemini";
  const ready =
    voice &&
    (local
      ? !!localModel && cfg.engine !== "reader"
      : gem
        ? !!google.trim()
        : connected);
  if (panel === "edit")
    return (
      <section className="page">
        <Editor role={role} tr={tr} close={() => open("")} />
      </section>
    );
  if (panel === "decide")
    return (
      <section className="page">
        <Decisions role={role} tr={tr} close={() => open("")} />
      </section>
    );
  return (
    <section className="page dotsPage">
      <div className="noseHeader">
        <h1>Nose</h1>
        <span className="fill" />
        {!call && (
          <>
            <button className="small" onClick={() => open("edit")}>
              {tr ? "Karakter ve hafıza" : "Profile & memory"}
            </button>
            <button className="small" onClick={() => open("decide")}>
              {tr ? "Karar modeli" : "Decision model"}
            </button>
          </>
        )}
      </div>
      {call ? (
        <>
          <Avatar role={role} state={call === "open" ? "listening" : call} />
          <Orb
            label={tr ? "Bitir" : "End call"}
            level={audio.level}
            still={reduced}
            listen
            onClick={audio.stop}
          />
          <h1>
            {call === "talking"
              ? tr
                ? "Konuşuyorum"
                : "Speaking"
              : call === "thinking"
                ? tr
                  ? "Düşünüyorum"
                  : "Thinking"
                : call === "start"
                  ? tr
                    ? "Bağlanıyor…"
                    : "Connecting…"
                  : tr
                    ? "Dinliyorum"
                    : "Listening"}
          </h1>
          <p>
            {tr
              ? "Mikrofon açık · Bitirmek için dokun"
              : "Microphone on · Tap to end"}
          </p>
        </>
      ) : (
        <>
          <Faces tr={tr} role={role} choose={choose} />
          <div className="row">
            <button className="primary" onClick={chat}>
              {tr ? "Yazış" : "Chat"}
            </button>
            <button className="small" onClick={task}>
              {tr ? "Görev" : "Task"}
            </button>
            <button className="small" onClick={settings}>
              {tr ? "Ses ayarları" : "Voice settings"}
            </button>
          </div>
          <label className="setting">
            {tr ? "Canlı konuşma" : "Live conversation"}
            <select
              value={cfg.call}
              onChange={(e) =>
                audio.change({ call: e.target.value as Setup["call"] })
              }
            >
              <option value="local">
                {tr ? "Yerel · Anahtarsız" : "Local · No API key"}
              </option>
              <option value="gemini">Gemini Live 1</option>
              <option value="live">OpenAI · gpt-live-1.2</option>
              <option value="realtime">OpenAI · gpt-realtime-2.1-mini</option>
            </select>
          </label>
          {gem && (
            <div className="row">
              <input
                type="password"
                autoComplete="off"
                placeholder="Gemini API key"
                className="field"
                value={google}
                onChange={(e) => setGoogle(e.target.value)}
              />
            </div>
          )}
          <p>
            {local
              ? tr
                ? !localModel
                  ? "Önce bir Ollama modeli seç. Whisper sesini bu bilgisayarda yazıya çevirir."
                  : cfg.engine === "reader"
                    ? "Ses ayarlarından Windows veya Kokoro seç."
                    : "Whisper · " +
                      localModel +
                      " · " +
                      (cfg.engine === "windows" ? "Windows" : "Kokoro") +
                      " · Sırayla konuşuruz."
                : "Select Ollama, local Whisper and local speech. We take turns."
              : gem
                ? tr
                  ? "Mikrofon sesi Google’a gönderilir. API ücreti doğabilir."
                  : "Audio goes to Google. API charges may apply."
                : tr
                  ? "Canlı ses ayrı ücretli API kullanır. Sadece mikrofon paylaşılır. Ekran ve kontrol kapalı."
                  : "Live voice uses a separately billed API. Microphone only, no screen or controls."}
          </p>
          <button
            disabled={gem && !google.trim()}
            className="primary"
            onClick={
              ready
                ? () => start(localModel, google.trim())
                : local && !localModel
                  ? ollama
                  : settings
            }
          >
            <Mic size={18} />
            {local && !localModel
              ? tr
                ? "Ollama modeli seç"
                : "Select Ollama model"
              : ready
                ? tr
                  ? "Canlı konuşmayı başlat"
                  : "Start live voice"
                : tr
                  ? "Canlı sesi ayarla"
                  : "Set up live voice"}
          </button>
        </>
      )}
    </section>
  );
}
