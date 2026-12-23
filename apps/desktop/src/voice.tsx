import { template } from "./characters";
import { Avatar } from "./wave";
import { gemini, localLoop } from "./conversation";
import { clock } from "./listen.ts";
import { onDevice, type Mind } from "./mind.ts";
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { MicTest, SpeechModel } from "./speech";
import type { Ears } from "./stt.ts";
import { measure, Orb, type Level, type Role, roles } from "./wave";
import { Volume2, AudioLines, Mic, Headphones, Keyboard } from "lucide-react";

type Voice = { id: string; name: string; lang: string };
type Setup = {
  read: "off" | "answers" | "steps";
  engine: "windows" | "kokoro" | "reader";
  voice: string;
  stt: Ears;
  call: "live" | "realtime" | "gemini" | "local";
  /** Speaking over a local reply stops it. */
  interrupt: boolean;
  /** Minutes after which a paid cloud voice ends by itself. */
  minutes: number;
};
const MINUTES = [5, 10, 15, 30, 60];
const defaults: Setup = {
  read: "off",
  engine: "windows",
  voice: "",
  stt: "local",
  call: "local",
  interrupt: true,
  minutes: 10,
};
function prefs(id: Role): Setup {
  try {
    const saved = {
      ...defaults,
      ...JSON.parse(localStorage["sound-" + id] || "{}"),
    };
    if (!MINUTES.includes(saved.minutes)) saved.minutes = defaults.minutes;
    return saved;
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
  cap = 120000,
) {
  const pc = new RTCPeerConnection(),
    speaker = new Audio(),
    events = pc.createDataChannel("oai-events");
  let release = () => {},
    stream: MediaStream | undefined;
  return new Promise<void>((resolve, reject) => {
    let done = false;
    const timer = setTimeout(() => finish(true), 20000);
    const limit = setTimeout(() => finish(!!text), cap);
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
        role: template(role),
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
    roles.find((x) => x === localStorage.role) ?? "nose",
  );
  const [cfg, set] = useState<Setup>(() => prefs(role));
  const [connected, key] = useState(false),
    [talk, speaking] = useState(false),
    [call, calling] = useState(""),
    [since, began] = useState(0),
    [error, fail] = useState("");
  /** The Gemini key, for calls, live mode and dictation. Gone when the app closes, unless
   *  the person saved it. */
  const [google, writeGoogle] = useState("");
  const [kept, keep] = useState(false);
  function setGoogle(value: string) {
    writeGoogle(value);
    keep(false);
    void invoke("google_key", { value }).catch(() => {});
  }
  async function keepGoogle() {
    try {
      await invoke("google_key", { value: google, keep: true });
      keep(true);
    } catch {
      fail(tr ? "Gemini anahtarını kontrol et." : "Check your Gemini key.");
    }
  }
  useEffect(() => {
    // Keys from the .env file or from the environment are there from the start.
    void invoke<boolean>("voice_ready")
      .then((ready) => key(!!ready))
      .catch(() => {});
    void invoke<string | null>("google_saved")
      .then((saved) => {
        if (!saved) return;
        writeGoogle((old) => old || saved);
        keep(true);
      })
      .catch(() => {});
  }, []);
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
      for (let i = 0; i < chars.length && !task.signal.aborted; ) {
        let chunk = chars.slice(i, i + 980).join("");
        if (i + 980 < chars.length && chunk.lastIndexOf(" ") > 650)
          chunk = chunk.slice(0, chunk.lastIndexOf(" ") + 1);
        i += Array.from(chunk).length;
        if (chunk.trim())
          await play(task.signal, cfg, chunk, lang, role, level);
      }
    } catch (reason) {
      if (!task.signal.aborted)
        fail(
          reason === "novoice"
            ? tr
              ? "Bu bilgisayarda Türkçe Windows sesi yok. Ses ayarından ekleyebilirsin."
              : "This computer has no English Windows voice. Add one in the voice settings."
            : reason === "kokoro"
              ? tr
                ? "Kokoro çalışmıyor. Windows sesini seç ya da Kokoro'yu başlat."
                : "Kokoro is not running. Choose the Windows voice or start Kokoro."
              : tr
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
  async function start(mind: Mind | null, google: string, halt: () => void) {
    if (call) {
      stop();
      return;
    }
    if (!connected && !["gemini", "local"].includes(cfg.call)) return;
    stop();
    const task = new AbortController();
    job.current = task;
    calling("start");
    began(0);
    let opened = 0;
    const limit = cfg.minutes * 60000;
    const state = (next: string) => {
      if (next === "open" && !opened) {
        opened = Date.now();
        began(opened);
      }
      calling(next);
    };
    try {
      const stream = { signal: task.signal, level, role, lang, state };
      if (cfg.call === "local") {
        if (!mind || cfg.engine === "reader") throw Error("local");
        await localLoop(
          stream,
          mind,
          (text, signal) =>
            play(
              AbortSignal.any([task.signal, signal]),
              cfg,
              text,
              lang,
              role,
              level,
            ),
          cfg.interrupt,
          halt,
          cfg.stt,
        );
      } else if (cfg.call === "gemini") await gemini(stream, google, limit);
      else
        await rtc(
          task.signal,
          level,
          cfg.call,
          role,
          lang,
          () => state("open"),
          undefined,
          limit,
        );
      if (!task.signal.aborted && opened && Date.now() - opened >= limit - 500)
        fail(
          tr
            ? "Belirlediğin süre doldu, konuşma kapandı."
            : "Your time limit was reached and the call ended.",
        );
    } catch {
      if (!task.signal.aborted)
        fail(
          cfg.call === "local"
            ? tr
              ? "Mikrofonu, Whisper, modeli ve yerel sesi kontrol et."
              : "Check the microphone, Whisper, the model and local speech."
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
    google,
    setGoogle,
    kept,
    keepGoogle,
    say,
    talk,
    stop,
    call,
    since,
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
  talk,
}: {
  talk: { key: string; state: string; choose: (key: string) => void };
  audio: Sound;
  voice: boolean;
  enable: (v: boolean) => void;
}) {
  const { cfg, change, connected, key, tr } = audio;
  const [secret, edit] = useState(""),
    [store, keep] = useState(localStorage.keepKeys === "1"),
    [voices, list] = useState<Voice[] | null>(null);
  useEffect(() => {
    const load = () =>
      void invoke<Voice[]>("list_voices")
        .then(list)
        .catch(() => {});
    load();
    // A voice may have been added in Windows meanwhile.
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, []);
  const mute =
    cfg.engine === "windows" &&
    !cfg.voice &&
    !!voices &&
    !voices.some((v) => v.lang.toLowerCase().startsWith(tr ? "tr" : "en"));
  async function unlock() {
    audio.stop();
    try {
      key(
        await invoke<boolean>("voice_key", {
          value: connected ? "" : secret,
          keep: store,
        }),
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
        <Keyboard size={17} />
        {tr ? "Bas konuş tuşu" : "Talk key"}
        <select
          value={talk.key}
          onChange={(e) => talk.choose(e.target.value)}
          title={
            tr
              ? "Mikrofon açıkken her pencerede çalışır. Diğer uygulamalar bu tuşu o sırada kullanamaz."
              : "Works in every window while the microphone is allowed. Other apps cannot use it then."
          }
        >
          <option value="ctrl+space">
            {tr ? "Ctrl + Boşluk" : "Ctrl + Space"}
          </option>
          <option value="ctrl+alt+space">
            {tr ? "Ctrl + Alt + Boşluk" : "Ctrl + Alt + Space"}
          </option>
          <option value="f9">F9</option>
          <option value="off">
            {tr ? "Yalnızca bu pencerede" : "Only in this window"}
          </option>
        </select>
      </label>
      {talk.state === "taken" && (
        <p role="alert">
          {tr
            ? "Bu tuşu başka bir uygulama kullanıyor. Başka birini seç."
            : "Another app already uses this key. Choose a different one."}
        </p>
      )}
      <label className="setting">
        <AudioLines size={17} />
        {tr ? "Konuşmayı yazıya çevir" : "Transcription"}
        <select
          value={cfg.stt}
          onChange={(e) => change({ stt: e.target.value as Setup["stt"] })}
        >
          <option value="local">
            Whisper · {tr ? "bu bilgisayarda" : "on this computer"}
          </option>
          <option value="cloud">OpenAI · gpt-transcribe</option>
          <option value="gemini">Google · Gemini</option>
        </select>
      </label>
      {cfg.stt === "local" && <SpeechModel tr={tr} />}
      {cfg.stt === "gemini" && (
        <div className="row">
          <input
            className="field"
            type="password"
            autoComplete="off"
            placeholder="Gemini API key"
            aria-label="Gemini API key"
            maxLength={1024}
            value={audio.google}
            onChange={(e) => audio.setGoogle(e.target.value)}
          />
          <button
            className="small"
            disabled={!audio.google.trim()}
            onClick={() => void audio.keepGoogle()}
          >
            {audio.kept ? (tr ? "Saklandı" : "Saved") : tr ? "Sakla" : "Save"}
          </button>
        </div>
      )}
      <MicTest tr={tr} ears={cfg.stt} level={audio.level} role={audio.role} />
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
                {(voices ?? []).map((v) => (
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
      {mute && (
        <div className="row" role="alert">
          <span>
            {tr
              ? "Bu bilgisayarda Türkçe ses yok, o yüzden okuyamam. Windows'ta “Ses ekle”den Türkçe'yi seç."
              : "This computer has no English voice, so nothing can be read. Choose “Add voices” in Windows."}
          </span>
          <button
            className="small"
            onClick={() => void invoke("voice_settings").catch(() => {})}
          >
            {tr ? "Windows ses ayarı" : "Windows voices"}
          </button>
        </div>
      )}
      <p>
        {tr
          ? "OpenAI ve Google seçenekleri sesini veya okunacak metni ücretli olabilen bir servise gönderir."
          : "The OpenAI and Google options send audio or text to a service that may cost money."}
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
      {!connected && <KeepKey tr={tr} on={store} set={keep} />}
    </div>
  );
}
/** Whether a new key is also written to the .env file. The last choice is remembered. */
export function KeepKey({
  tr,
  on,
  set,
}: {
  tr: boolean;
  on: boolean;
  set: (on: boolean) => void;
}) {
  return (
    <label className="setting">
      {tr
        ? "Anahtarı bu bilgisayarda sakla (.env, şifresiz metin)"
        : "Keep the key on this computer (.env, plain text)"}
      <input
        type="checkbox"
        checked={on}
        onChange={(e) => {
          set(e.target.checked);
          if (e.target.checked) localStorage.keepKeys = "1";
          else localStorage.removeItem("keepKeys");
        }}
      />
    </label>
  );
}
/** Local calls have no limit. Cloud calls show how much of yours is used. */
function Elapsed({ since, limit }: { since: number; limit: number }) {
  const [, tick] = useState(0);
  useEffect(() => {
    const id = setInterval(() => tick((n) => n + 1), 1000);
    return () => clearInterval(id);
  }, []);
  if (!since) return null;
  return (
    <p className="elapsed" role="timer">
      {clock(Date.now() - since) + (limit ? " / " + clock(limit * 60000) : "")}
    </p>
  );
}
export function CallPanel({
  reduced,
  connect,
  mind,
  audio,
  settings,
  voice,
  halt,
}: {
  halt: () => void;
  reduced: boolean;
  connect: () => void;
  mind: Mind | null;
  audio: Sound;
  settings: () => void;
  voice: boolean;
}) {
  const { role, tr, cfg, call, connected, start, google, setGoogle } = audio;
  const local = cfg.call === "local",
    gem = cfg.call === "gemini";
  const ready =
    voice &&
    (local
      ? !!mind && cfg.engine !== "reader"
      : gem
        ? !!google.trim()
        : connected);
  return (
    <section className="page dotsPage">
      <h1>{tr ? "Canlı konuşma" : "Live conversation"}</h1>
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
              ? "Mikrofon açık · Bitirmek için dokun, “dur” de veya iki kez Esc"
              : "Microphone on · Tap, say “stop” or press Esc twice to end"}
          </p>
          <Elapsed since={audio.since} limit={local ? 0 : cfg.minutes} />
        </>
      ) : (
        <>
          <Avatar role={role} />
          <label className="setting">
            {tr ? "Canlı konuşma" : "Live conversation"}
            <select
              value={cfg.call}
              onChange={(e) =>
                audio.change({ call: e.target.value as Setup["call"] })
              }
            >
              <option value="local">
                {tr ? "Whisper + seçili model" : "Whisper + chosen model"}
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
                aria-label="Gemini API key"
                maxLength={1024}
                className="field"
                value={google}
                onChange={(e) => setGoogle(e.target.value)}
              />
            </div>
          )}
          <p>
            {local
              ? tr
                ? !mind
                  ? "Önce bir model seç. Whisper sesini bu bilgisayarda yazıya çevirir."
                  : cfg.engine === "reader"
                    ? "Ses ayarlarından Windows veya Kokoro seç."
                    : "Whisper · " +
                      mind.name +
                      " · " +
                      mind.model +
                      " · " +
                      (cfg.engine === "windows" ? "Windows" : "Kokoro") +
                      " · Sırayla konuşuruz." +
                      (onDevice(mind)
                        ? ""
                        : " Konuşman yazıya çevrilip bu servise gider, ücreti olabilir.")
                : "Whisper writes down what you say, the chosen model answers, local speech reads it. We take turns." +
                  (mind && !onDevice(mind)
                    ? " Your words go to " +
                      mind.name +
                      " as text and may cost money."
                    : "")
              : gem
                ? tr
                  ? "Mikrofon sesi Google’a gönderilir. API ücreti doğabilir."
                  : "Audio goes to Google. API charges may apply."
                : tr
                  ? "Canlı ses ayrı ücretli API kullanır. Sadece mikrofon paylaşılır. Ekran ve kontrol kapalı."
                  : "Live voice uses a separately billed API. Microphone only, no screen or controls."}
          </p>
          {local ? (
            <label className="setting">
              {tr ? "Konuşunca sözünü kes" : "Interrupt by speaking"}
              <input
                type="checkbox"
                checked={cfg.interrupt}
                onChange={(e) => audio.change({ interrupt: e.target.checked })}
              />
            </label>
          ) : (
            <label className="setting">
              {tr ? "En fazla süre" : "Time limit"}
              <select
                value={cfg.minutes}
                onChange={(e) =>
                  audio.change({ minutes: Number(e.target.value) })
                }
              >
                {MINUTES.map((m) => (
                  <option key={m} value={m}>
                    {m + (tr ? " dakika" : " minutes")}
                  </option>
                ))}
              </select>
            </label>
          )}
          <button
            disabled={gem && !google.trim()}
            className="primary"
            onClick={
              ready
                ? () => start(mind, google.trim(), halt)
                : local && !mind
                  ? connect
                  : settings
            }
          >
            <Mic size={18} />
            {local && !mind
              ? tr
                ? "Model seç"
                : "Choose a model"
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
