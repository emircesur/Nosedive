import { useEffect, useRef, useState, type RefObject } from "react";
import { ArrowUp, Eye, EyeOff, Square } from "lucide-react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { capture } from "./conversation";
import { GEMINI_MODELS, connect, operator, type Voice } from "./gemini.ts";
import { spoken } from "./logic.ts";
import { parsed } from "./store.ts";
import {
  MAX_HISTORY,
  Listener,
  clock,
  pace,
  paces,
  deeds,
  echoed,
  liveSetup,
  phantom,
  routines,
  stopWord,
  wakes,
  type Deed,
  type LiveSetup,
  type Pace,
  type Routine,
  type Rule,
} from "./listen.ts";
import { onDevice, type Mind } from "./mind.ts";
import { CopyReply, Rich } from "./message";
import { Routines } from "./routines";
import { Notch, type Bar, type Tab } from "./notch";
import { sttProblem, warmEars, writeDown } from "./stt.ts";
import type { Sound } from "./voice";
import { Avatar } from "./wave";
import "./flow.css";

type Event = {
  state:
    | "picking"
    | "window"
    | "thinking"
    | "pending"
    | "done"
    | "failed"
    | "reply"
    | "note"
    | "reading"
    | "yielding"
    | "routine"
    | "task"
    | "answer"
    | "sight"
    | "stopped";
  app?: string;
  title?: string;
  action?: string;
  label?: string;
  text?: string;
  token?: string;
  risk?: "medium" | "high" | "critical";
  ms?: number | null;
  reason?: string;
  step?: number;
  limit?: number;
  sources?: { title: string; url: string }[];
  able?: boolean;
  on?: boolean;
  /** Milliseconds for looking at the window, for the model and for waiting. */
  spent?: { look: number; model: number; wait: number };
};
type Line = {
  id: number;
  kind: "done" | "failed" | "reply" | "answer";
  text: string;
  sources?: Event["sources"];
  spent?: string;
};

const deed: Record<string, [string, string]> = {
  down: ["Aşağı kaydır", "Scroll down"],
  up: ["Yukarı kaydır", "Scroll up"],
  press: ["Bas", "Press"],
  type: ["Yaz", "Type"],
  search: ["Ara", "Search"],
  click: ["Tıkla", "Click"],
  double_click: ["Çift tıkla", "Double-click"],
  right_click: ["Sağ tıkla", "Right-click"],
  drag: ["Sürükle", "Drag"],
  key: ["Tuşa bas", "Press key"],
  open: ["Aç", "Open"],
  switch: ["Pencereye geç", "Switch to"],
  research: ["Araştır", "Research"],
  routine: ["Kayıtlı komut bitti", "Saved command finished"],
  task: ["Görev bitti", "Task finished"],
  show: ["Gösterildi", "Shown"],
  explain: ["Ne işe yaradığına bak", "Look up"],
  note: ["Notlara kaydedildi", "Saved to Documents\\Nosedive"],
  next_tab: ["Sonraki sekme", "Next tab"],
  previous_tab: ["Önceki sekme", "Previous tab"],
  new_tab: ["Yeni sekme", "New tab"],
  close_tab: ["Sekmeyi kapat", "Close tab"],
  reopen_tab: ["Kapanan sekmeyi aç", "Reopen tab"],
  back: ["Geri git", "Go back"],
  forward: ["İleri git", "Go forward"],
  reload: ["Sayfayı yenile", "Reload"],
  find: ["Sayfada bul", "Find on page"],
  top: ["En üste git", "Go to the top"],
  bottom: ["En alta git", "Go to the bottom"],
  zoom_in: ["Yakınlaştır", "Zoom in"],
  zoom_out: ["Uzaklaştır", "Zoom out"],
  enter: ["Enter'a bas", "Press Enter"],
  undo: ["Geri al", "Undo"],
  redo: ["Yinele", "Redo"],
};
const reasons: Record<string, [string, string]> = {
  notfound: [
    "Bu adda bir şey göremedim.",
    "Nothing with that name is visible.",
  ],
  ambiguous: [
    "Birden fazla eşleşme var. Tam adını söyle.",
    "More than one match. Say the full name.",
  ],
  nofield: ["Yazacak bir alan bulamadım.", "No text field found."],
  whichfield: [
    "Birden fazla alan var. “Arama alanına Elif yaz” gibi söyle.",
    "Several fields. Say “type Elif into Search”.",
  ],
  gemini: [
    "Gemini Live bağlantısı kapandı. Mikrofona dokunup yeniden bağlan.",
    "The Gemini Live connection ended. Tap the microphone to reconnect.",
  ],
  geminiNone: [
    "Gemini Live için önce API anahtarını yaz. Şimdilik yazarak kullanabilirsin.",
    "Enter an API key for Gemini Live first. You can type for now.",
  ],
  geminiKey: [
    "Gemini Live açılmadı. Anahtarı ve modeli kontrol et.",
    "Gemini Live did not open. Check the key and the model.",
  ],
  unknown: [
    "Bunu anlamadım. “Ara'ya bas” ya da “aşağı in” gibi söyle.",
    "Not understood. Try “press Search” or “scroll down”.",
  ],
  takeover: [
    "Kontrolü sen aldın, işlem yapılmadı.",
    "You took over. Nothing was done.",
  ],
  cancelled: ["Vazgeçildi.", "Cancelled."],
  noask: ["Bekleyen bir onay yok.", "Nothing is waiting for approval."],
  early: [
    "Soruyu gördükten sonra tekrar söyle.",
    "Say it again now that you see the question.",
  ],
  byhand: [
    "Sesle onay kapalı. Düğmeye bas.",
    "Spoken approval is off. Use the button.",
  ],
  sayname: [
    "Silme ve ödemede işlemin adını da söyle.",
    "Name the action too when it deletes or pays.",
  ],
  noundo: ["Bu işlem geri alınamıyor.", "This action cannot be undone."],
  nomodel: [
    "Görevler için bir model gerekir. Bağlantılar bölümünden seç.",
    "Tasks need a model. Choose one in Connections.",
  ],
  stuck: [
    "Aynı adımda takıldım. Nasıl yapacağımı söylersen devam edeyim.",
    "I got stuck on one step. Tell me how and I will try again.",
  ],
  tasklimit: [
    "Görev çok uzun sürdü, burada durdum. Kalanını ayrıca söyle.",
    "The task took too long, so I stopped here. Ask for the rest separately.",
  ],
  noanswerback: [
    "Yanıt gelmeyince görevi bıraktım.",
    "I ended the task because there was no answer.",
  ],
  pointat: [
    "Fareyi sorduğun düğmenin üstünde tutup tekrar sor.",
    "Hold the pointer over the button and ask again.",
  ],
  noname: [
    "Bu düğmenin adını okuyamadım. Adını söyle: “bıçak aracı ne işe yarıyor?”",
    "Could not read that button's name. Say it: “what does the razor tool do?”",
  ],
  noanswer: [
    "Kaydedilecek bir yanıt yok. Önce bir araştırma yap.",
    "There is no answer to save. Research something first.",
  ],
  note: [
    "Not dosyası Belgeler klasörüne yazılamadı.",
    "Could not write the note to Documents.",
  ],
  expired: ["Onay süresi doldu.", "The approval expired."],
  protected: [
    "Bu alan korumalı. Şifreleri kendin yaz.",
    "Protected. Type passwords yourself.",
  ],
  changed: [
    "Ekran değişti, işlem yapılmadı. Tekrar söyle.",
    "The screen changed. Nothing was done. Say it again.",
  ],
  closed: [
    "Pencere kapanmış. Başka bir pencereye geç.",
    "The window is closed. Switch to another one.",
  ],
  covered: [
    "Pencerenin üstü kapalı, kaydıramadım.",
    "The window is covered. Could not scroll.",
  ],
  focus: [
    "Pencere öne gelmedi. Bir kez tıklayıp tekrar dene.",
    "The window did not come forward. Click it once and retry.",
  ],
  partial: [
    "İşlem yarım kalmış olabilir. Uygulamaya bak.",
    "The action may be incomplete. Check the app.",
  ],
  unsupported: [
    "Bu uygulama bu işleme izin vermiyor.",
    "This app does not allow that action.",
  ],
  browser: ["Tarayıcı açılmadı.", "The browser did not open."],
  limit: [
    "Araştırma sınırına ulaştım, yanıt çıkmadı.",
    "Reached the research limit without an answer.",
  ],
  ollama: [
    "Yerel modele ulaşamadım. Ollama'yı kontrol et.",
    "The local model did not answer. Check Ollama.",
  ],
  access: [
    "API anahtarı kabul edilmedi. Bağlantılar bölümünden yenile.",
    "The API key was refused. Renew it in Connections.",
  ],
  key: [
    "API anahtarı artık kayıtlı değil. Bağlantılar bölümünden ekle.",
    "The API key is gone. Add it again in Connections.",
  ],
  login: [
    "ChatGPT oturumu kapandı. Bağlantılar bölümünden yeniden gir.",
    "The ChatGPT sign-in ended. Sign in again in Connections.",
  ],
  quota: [
    "Model kotası doldu ya da bakiye bitti.",
    "The model's quota or balance is used up.",
  ],
  model: [
    "Servis bu modeli ya da isteği kabul etmedi. Başka bir model dene.",
    "The service refused this model or request. Try another model.",
  ],
  request: [
    "Model servisine ulaşamadım. İnternetini kontrol et.",
    "Could not reach the model. Check your connection.",
  ],
  stream: [
    "Modelin yanıtı yarıda kesildi. Tekrar söyle.",
    "The model's answer broke off. Say it again.",
  ],
  incomplete: [
    "Modelin yanıtı yarıda kesildi. Tekrar söyle.",
    "The model's answer broke off. Say it again.",
  ],
  invalid: [
    "Modelin yanıtı anlaşılmadı. Tekrar söyle.",
    "The model's answer made no sense. Say it again.",
  ],
  refused: [
    "Model bu isteği yapmayı reddetti.",
    "The model declined this request.",
  ],
  reading: [
    "Bir iş sürüyor. Bırakmak için “vazgeç” de.",
    "Still working. Say “cancel” to end it.",
  ],
  self: ["Nosedive dışında bir pencere seç.", "Pick a window of another app."],
  desktop: [
    "Önde bir pencere yok. Önce bir uygulama aç.",
    "No window is in front. Open an app first.",
  ],
  mic: ["Mikrofon açılamadı.", "Could not open the microphone."],
  budget: [
    "Bulut sesi için belirlediğin süre doldu. Mikrofon kapandı.",
    "Your time limit for cloud speech was reached. The microphone is off.",
  ],
};

/** After "Hey Nose" or a command, the next sentence needs no phrase for this long. */
const AWAKE = 20000;
/** A paused Gemini connection stays open this long, so the talk key answers at once. */
const LINGER = 60000;
/** Programs used in live mode since the app started. Kept when this view closes. */
const met = { programs: new Set<string>(), last: "" };

export function Flow({
  tr,
  audio,
  mind,
  voice,
  allow,
  bar,
  tabs,
  still,
  halt,
  talk,
  halted,
  wake,
  woken,
  onActive,
  onDock,
}: {
  tr: boolean;
  audio: Sound;
  /** The connected model, or null for rules only. */
  mind: Mind | null;
  voice: boolean;
  allow: () => void;
  /** Set while docked at the top of the screen. */
  bar?: Bar;
  tabs: Tab[];
  still: boolean;
  /** Stops everything in the app, not only this view. */
  halt: () => void;
  /** Receives the talk key from any window. */
  talk: RefObject<((down: boolean) => void) | null>;
  /** Changes whenever everything was stopped. */
  halted: number;
  /** "Hey Nose": whether it is on, possible, and how to change it. */
  wake: {
    on: boolean;
    ready: boolean;
    set: (on: boolean) => void;
    done: () => void;
  };
  /** Set when the phrase was heard outside a session. */
  woken: { id: number; rest: string } | null;
  onActive: (active: boolean) => void;
  /** Whether the strip opens or stays small. */
  onDock: (open: boolean) => void;
}) {
  const say = (pair?: [string, string]) => pair?.[tr ? 0 : 1] ?? "";
  const [setup, configure] = useState(() =>
    liveSetup(parsed<unknown>(localStorage.liveSetup, null)),
  );
  const [stage, enter] = useState<"off" | "picking" | "on">("off");
  /** What the running session can see. Null until it says so. */
  const blindModel = useRef(false);
  const [sight, look] = useState<{ able: boolean; on: boolean } | null>(null);
  const [place, locate] = useState({ app: "", title: "" });
  const [previous, remember] = useState(met.last);
  const [now, show] = useState<Event | null>(null);
  const [heard, hear] = useState("");
  const [lines, write] = useState<Line[]>([]);
  const [muted, mute] = useState(false);
  const [speaking, detect] = useState(false);
  const [busy, transcribe] = useState(false);
  const [note, notify] = useState("");
  const [text, type] = useState("");
  const [past, archive] = useState<Deed[]>(() =>
    deeds(parsed<unknown>(localStorage.liveHistory, [])),
  );
  const [since, began] = useState(0);
  const [whole, spread] = useState(false);
  const [saved, store] = useState<Routine[]>(() =>
    routines(parsed<unknown>(localStorage.liveRoutines, [])),
  );
  /** With the wake phrase on, free speech counts until this time. */
  const awake = useRef(0);
  const asking = useRef(false);
  asking.current = now?.state === "pending" && now.ms == null;
  /** The command that came right after the wake phrase. */
  const first = useRef("");
  const live = useRef(false);
  const run = useRef(0);
  const serial = useRef(0);
  const last = useRef("");
  const lastSpoken = useRef({ text: "", until: 0 });
  const keep = useRef(setup.history);
  keep.current = setup.history;

  function change(next: Partial<LiveSetup>) {
    const value = liveSetup({ ...setup, ...next });
    configure(value);
    localStorage.liveSetup = JSON.stringify(value);
  }
  function add(
    kind: Line["kind"],
    text: string,
    sources?: Line["sources"],
    spent?: string,
  ) {
    write((old) =>
      [{ id: ++serial.current, kind, text, sources, spent }, ...old].slice(
        0,
        4,
      ),
    );
  }
  /** Where the time of one action went, so slowness has a name. */
  function took(t: Event["spent"]) {
    if (!t || t.look + t.model + t.wait < 300) return undefined;
    const part = (ms: number, tr1: string, en: string) =>
      ms < 100
        ? ""
        : (ms / 1000).toFixed(1).replace(".", tr ? "," : ".") +
          (tr ? " sn " + tr1 : " s " + en);
    return [
      part(t.model, "model", "model"),
      part(t.look, "ekrana bakma", "looking"),
      part(t.wait, "bekleme", "waiting"),
    ]
      .filter(Boolean)
      .join(" · ");
  }
  const docked = useRef(bar);
  docked.current = bar;
  const carded = useRef(setup.card);
  carded.current = setup.card;
  /** Shows a text on the screen when this view has no room for it. */
  function pin(text: string, always = false) {
    const small = !!docked.current && !docked.current.open;
    if (!text.trim() || (!always && !small)) return;
    if (!carded.current) {
      if (small) docked.current?.unfold(true);
      return;
    }
    void invoke("note_show", { text, tr }).catch(() => {
      docked.current?.unfold(true);
    });
  }
  function log(did: string, result: string) {
    if (!keep.current) return;
    archive((old) => {
      const next = [
        { time: Date.now(), heard: last.current, did, result },
        ...old,
      ].slice(0, MAX_HISTORY);
      localStorage.liveHistory = JSON.stringify(next);
      return next;
    });
  }
  function read(line: string, kind: "answers" | "steps" = "answers") {
    lastSpoken.current = { text: line, until: Date.now() + 60000 };
    void audio.say(line, kind).finally(() => {
      lastSpoken.current.until = Date.now() + 2500;
    });
  }
  /** The last result, shown beside the pointer for a moment. */
  const [mark, stamp] = useState<{ mood: string; text: string } | null>(null);
  const fade = useRef(0);
  function flash(mood: "done" | "error", text: string) {
    clearTimeout(fade.current);
    stamp({ mood, text });
    fade.current = window.setTimeout(
      () => stamp(null),
      mood === "done" ? 1800 : 3500,
    );
  }
  const named = (e: Event) =>
    say(deed[e.action ?? ""]) +
    (e.action === "type" || e.action === "search"
      ? ": “" + e.text + "”" + (e.label ? " → " + e.label : "")
      : e.label
        ? ": " + e.label
        : "");

  /** Requests from the voice that still wait for a result. Only the newest one gets it. */
  const line = useRef<Voice | null>(null);
  const open = useRef<{ id: string; name: string } | null>(null);
  const several = useRef(false);
  function tell(response: object) {
    if (!open.current) return false;
    line.current?.answer(open.current.id, open.current.name, response);
    open.current = null;
    return true;
  }
  function receive(e: Event) {
    if (e.state === "task" || e.state === "routine") several.current = true;
    if (e.state === "window") {
      enter("on");
      const app = (e.app ?? "").replace(/\.exe$/i, "");
      locate({ app, title: e.title ?? "" });
      if (app) remember((met.last = app));
      if (e.app) met.programs.add(e.app.toLowerCase());
      if (first.current) {
        const line = first.current;
        first.current = "";
        submitted.current(line, true);
      }
      return;
    }
    if (e.state === "sight") {
      look({ able: !!e.able, on: !!e.on });
      blindModel.current = !e.able;
      return;
    }
    if (e.state === "stopped") {
      end();
      if (e.reason && e.reason !== "stopped")
        notify(say(reasons[e.reason] ?? reasons.unsupported));
      return;
    }
    if (e.state === "done") {
      add("done", named(e), undefined, took(e.spent));
      log(named(e), "ok");
      show(null);
      flash("done", named(e));
      // Steps of a longer task are not its result.
      if (["task", "routine"].includes(e.action ?? "")) several.current = false;
      if (!several.current) tell({ result: "Done. " + named(e) });
    } else if (e.state === "failed") {
      const blind =
        mind &&
        blindModel.current &&
        ["notfound", "noname"].includes(e.reason ?? "");
      const why =
        say(reasons[e.reason ?? ""] ?? reasons.unsupported) +
        (blind
          ? tr
            ? ` ${mind.model} ekranı göremiyor. Bağlantılar bölümünden görebilen bir model seç.`
            : ` ${mind.model} cannot see the screen. Choose one that can in Connections.`
          : "");
      add("failed", why);
      log("", why);
      show(null);
      several.current = false;
      if (e.reason !== "cancelled") flash("error", why);
      tell({ error: why });
    } else if (e.state === "note") {
      // The task goes on, so nothing else changes.
      add("reply", e.text ?? "");
      pin(e.text ?? "", true);
    } else if (e.state === "reply" || e.state === "answer") {
      add(e.state, e.text ?? "", e.sources);
      pin(e.text ?? "");
      if (e.state === "answer") log(say(deed.research), "ok");
      if (!tell({ result: e.text ?? "" })) read(e.text ?? "");
      show(null);
    } else {
      show(e);
      if (e.state === "pending" && e.ms == null)
        read(
          tr ? "Onayını bekliyorum." : "Waiting for your approval.",
          "steps",
        );
    }
  }
  function end() {
    live.current = false;
    several.current = false;
    open.current = null;
    run.current++;
    enter("off");
    show(null);
    detect(false);
    transcribe(false);
    onActive(false);
  }
  /** "front" works on the whole computer, the others stay in one window. */
  async function start(from: "pick" | "resume" | "front", say = "") {
    if (live.current) return;
    live.current = true;
    const mine = ++run.current;
    audio.stop();
    notify("");
    write([]);
    look(null);
    blindModel.current = false;
    hear("");
    mute(false);
    began(Date.now());
    void invoke("note_close").catch(() => {});
    first.current = say;
    awake.current = Date.now() + AWAKE;
    if (from === "pick") enter("picking");
    else enter("on");
    spread(from === "front");
    if (from === "front") locate({ app: "", title: "" });
    onActive(true);
    const progress = new Channel<Event>();
    progress.onmessage = (e) => {
      if (run.current === mine) receive(e);
    };
    try {
      await invoke("session_start", {
        policy: {
          low: setup.low,
          medium: setup.medium,
          high: setup.high,
          research: setup.research,
          seconds: setup.seconds,
          engine: setup.engine,
          together: setup.together,
          everywhere: from === "front",
          voice: setup.voice,
          notes: setup.notes,
          look: setup.look,
          apps: setup.apps,
        },
        provider: mind?.provider ?? "",
        model: mind?.model ?? "",
        routines: saved,
        from,
        progress,
      });
      if (setup.dock) onDock(!setup.card);
    } catch (reason) {
      if (run.current === mine)
        receive({ state: "stopped", reason: String(reason) });
    }
  }
  /** Ends this session. The emergency stop also ends everything else. */
  function stop() {
    void invoke("session_stop").catch(() => {});
    audio.stop();
    end();
  }
  useEffect(() => {
    if (halted && live.current) {
      end();
      notify(tr ? "Her şey durduruldu." : "Everything was stopped.");
    }
  }, [halted]);
  useEffect(
    () => () => {
      if (live.current) void invoke("session_stop").catch(() => {});
      live.current = false;
      run.current++;
      onActive(false);
    },
    [],
  );
  useEffect(() => {
    if (!woken) return;
    wake.done();
    if (!live.current) void start("front", woken.rest);
  }, [woken]);
  function submit(raw: string, spoken = false) {
    const line = raw.trim();
    if (!line || !live.current) return;
    if (stopWord(line)) {
      halt();
      return;
    }
    notify("");
    hear(line);
    last.current = line;
    void invoke("session_say", { text: line.slice(0, 500), spoken }).catch(
      (reason) => notify(say(reasons[String(reason)] ?? reasons.unsupported)),
    );
  }

  /** The first letter opens the connection to the model. */
  function enterText(value: string) {
    if (value && !text) void invoke("session_warm").catch(() => {});
    type(value);
  }
  const listening = stage === "on" && voice && !muted;
  const live1 = setup.ear === "gemini";
  const cloud = live1 || audio.cfg.stt !== "local";
  const sound = useRef(audio);
  sound.current = audio;
  const submitted = useRef(submit);
  submitted.current = submit;
  const hearWords = useRef((_words: string) => {});
  hearWords.current = (words) => {
    const drop = () =>
      void invoke("session_hold", { talking: false }).catch(() => {});
    const { hit, rest } = wakes(words);
    if (stopWord(words) || stopWord(rest)) {
      halt();
      return;
    }
    const open = !wake.on || asking.current || Date.now() < awake.current;
    if (!hit && !open) {
      drop();
      return;
    }
    awake.current = Date.now() + AWAKE;
    if (rest) submit(rest, true);
    else {
      drop();
      notify(tr ? "Seni dinliyorum." : "I am listening.");
    }
  };
  /** Words as Gemini wrote them down. They may answer a question or end something. */
  const heardLive = useRef((_words: string) => {});
  heardLive.current = (words) => {
    hear(words);
    last.current = words;
    if (stopWord(words)) {
      halt();
      return;
    }
    void invoke("session_answer", { text: words.slice(0, 500) }).catch(
      (reason) => {
        if (["early", "byhand", "sayname"].includes(String(reason)))
          notify(say(reasons[String(reason)]));
      },
    );
  };
  const [geminiTalks, talks] = useState(false);
  const [lingers, linger] = useState(false);
  useEffect(() => {
    if (listening) {
      linger(true);
      return;
    }
    const id = setTimeout(() => linger(false), LINGER);
    return () => clearTimeout(id);
  }, [listening]);
  const google = audio.google.trim();
  const connected =
    live1 && !!google && stage === "on" && voice && (listening || lingers);
  useEffect(() => {
    if (!listening || !live1 || google) return;
    mute(true);
    notify(say(reasons.geminiNone));
  }, [listening, live1, google]);
  const [attempt, again] = useState(0);
  useEffect(() => {
    if (!connected) return;
    const opened = Date.now();
    let words = "",
      reply = "",
      timer = 0;
    const flush = () => {
      clearTimeout(timer);
      const text = words.trim();
      words = "";
      if (spoken(text) && !phantom(text)) heardLive.current(text);
    };
    const voice = connect(
      {
        key: sound.current.google.trim(),
        model: setup.gemini,
        transcribe: true,
        ...operator(tr ? "tr" : "en"),
      },
      {
        talking: talks,
        news(n) {
          if (n.heard) {
            words += n.heard;
            clearTimeout(timer);
            timer = window.setTimeout(flush, 450);
          }
          if (n.requests.length || n.audio.length) flush();
          for (const r of n.requests) {
            if (r.name === "cancel") {
              void invoke("session_cancel").catch(() => {});
              voice.answer(r.id, r.name, { result: "Ended." });
              continue;
            }
            const text = String(r.args.request ?? "").trim();
            if (r.name !== "act" || !text) {
              voice.answer(r.id, r.name, { error: "Unknown request." });
              continue;
            }
            tell({ result: "Replaced by a newer request." });
            open.current = { id: r.id, name: r.name };
            notify("");
            void invoke("session_say", {
              text: text.slice(0, 500),
              spoken: true,
              relayed: true,
            }).catch((reason) =>
              tell(
                ["noask", "byhand", "early", "sayname"].includes(String(reason))
                  ? {
                      result: "The app handles permission itself. Say nothing.",
                    }
                  : {
                      error: say(
                        reasons[String(reason)] ?? reasons.unsupported,
                      ),
                    },
              ),
            );
          }
          if (n.dropped.includes(open.current?.id ?? "")) open.current = null;
          reply += n.said;
          if (n.over || n.interrupted) {
            if (reply.trim()) add("reply", reply.trim());
            reply = "";
            void invoke("session_hold", { talking: false }).catch(() => {});
          }
        },
        closed(refused) {
          line.current = null;
          open.current = null;
          talks(false);
          // Long sessions are closed by the service now and then. Open the next one.
          if (!refused && Date.now() - opened > 20000) again((n) => n + 1);
          else {
            mute(true);
            linger(false);
            notify(say(refused ? reasons.geminiKey : reasons.gemini));
          }
        },
      },
    );
    line.current = voice;
    return () => {
      clearTimeout(timer);
      voice.close();
      if (line.current === voice) line.current = null;
      talks(false);
    };
  }, [connected, setup.gemini, tr, attempt]);

  useEffect(() => {
    if (!listening) return;
    if (!live1) warmEars(sound.current.cfg.stt);
    const task = new AbortController();
    const ear = new Listener();
    let queue = Promise.resolve();
    let release = 0;
    const hold = (talking: boolean) =>
      void invoke("session_hold", { talking }).catch(() => {});
    void capture(
      {
        signal: task.signal,
        level: audio.level,
        role: audio.role,
        lang: tr ? "tr" : "en",
        state: () => {},
      },
      (pcm, loudness) => {
        const gemini = line.current;
        // The buffer is reused for the next frame.
        if (live1) gemini?.hear(pcm.slice());
        const event = ear.push(
          pcm,
          loudness,
          sound.current.talk || !!gemini?.talking,
        );
        if (!event) return;
        if (event.kind === "start") {
          clearTimeout(release);
          detect(true);
          // Speaking pauses a countdown and ends a spoken reply.
          hold(true);
          void invoke("session_warm").catch(() => {});
          if (!live1) warmEars(sound.current.cfg.stt);
          gemini?.hush();
          if (sound.current.talk) sound.current.stop();
          return;
        }
        detect(false);
        if (live1) {
          // Its answer or request follows shortly. Nothing runs out until then.
          release = window.setTimeout(() => hold(false), 2500);
          return;
        }
        if (event.kind === "noise") {
          hold(false);
          return;
        }
        const samples = event.samples;
        transcribe(true);
        queue = queue.then(async () => {
          try {
            const words = await writeDown(
              samples,
              tr ? "tr" : "en",
              sound.current.cfg.stt,
            ).catch((reason) => {
              if (reason === "empty") return "";
              throw reason;
            });
            if (task.signal.aborted) return;
            const own = lastSpoken.current;
            if (
              !spoken(words) ||
              phantom(words) ||
              (Date.now() < own.until && echoed(words, own.text))
            )
              hold(false);
            else hearWords.current(words);
          } catch (reason) {
            if (task.signal.aborted) return;
            hold(false);
            notify(sttProblem(reason, tr));
          } finally {
            transcribe(false);
          }
        });
      },
    ).catch(() => {
      if (task.signal.aborted) return;
      mute(true);
      notify(say(reasons.mic));
    });
    // Cloud transcription is billed, so the same limit as cloud calls applies.
    const cap = cloud
      ? setTimeout(() => {
          mute(true);
          notify(say(reasons.budget));
        }, audio.cfg.minutes * 60000)
      : 0;
    return () => {
      task.abort();
      clearTimeout(cap);
      clearTimeout(release);
      line.current?.pause();
      detect(false);
      hold(false);
    };
  }, [listening, cloud, live1, tr]);

  function toggle(on = muted) {
    if (!voice) {
      if (on) allow();
      mute(false);
    } else mute(!on);
  }
  const pressed = useRef(false);
  talk.current = (down) => {
    if (stage !== "on") return;
    if (down && !listening) {
      pressed.current = true;
      toggle(true);
    } else if (!down && pressed.current) {
      pressed.current = false;
      // Let the last word end before the microphone closes.
      setTimeout(() => mute(true), 700);
    }
  };
  useEffect(
    () => () => {
      talk.current = null;
    },
    [],
  );

  const [, beat] = useState(0);
  useEffect(() => {
    if (stage !== "on" || !cloud) return;
    const id = setInterval(() => beat((n) => n + 1), 1000);
    return () => clearInterval(id);
  }, [stage, cloud]);

  const title =
    stage === "off"
      ? tr
        ? "Canlı mod"
        : "Live mode"
      : stage === "picking"
        ? tr
          ? "İmleci pencerenin üstünde tut"
          : "Hold the pointer over a window"
        : now?.state === "pending"
          ? now.ms == null
            ? tr
              ? "Onayını bekliyor"
              : "Needs your approval"
            : speaking
              ? tr
                ? "Seni dinliyorum, bekliyor"
                : "Listening, on hold"
              : tr
                ? "Birazdan yapacak"
                : "About to act"
          : now?.state === "task"
            ? (tr ? "Üzerinde çalışıyorum · " : "Working on it · ") + now.step
            : now?.state === "reading"
              ? (tr ? "Araştırıyor · " : "Researching · ") +
                now.step +
                "/" +
                now.limit
              : now?.state === "yielding"
                ? tr
                  ? "Sen kullanıyorsun, bekliyorum"
                  : "You are using it, waiting"
                : now?.state === "thinking" || busy
                  ? tr
                    ? "Anlamaya çalışıyorum"
                    : "Working it out"
                  : listening
                    ? wake.on && !live1
                      ? tr
                        ? "“Hey Nose” de"
                        : "Say “Hey Nose”"
                      : tr
                        ? "Dinliyorum"
                        : "Listening"
                    : tr
                      ? "Yazarak kullan"
                      : "Type a command";
  const face =
    stage === "picking"
      ? "picking"
      : now?.state === "pending"
        ? "review"
        : now
          ? "thinking"
          : audio.talk || geminiTalks
            ? "talking"
            : listening
              ? "listening"
              : "idle";

  // The pointer on the screen tells the same as this view, in a few words.
  const quit = tr ? " · Esc Esc durdurur" : " · Esc Esc stops";
  const dash: [string, string] =
    stage === "off" || !setup.pointer
      ? ["", ""]
      : now?.state === "pending"
        ? now.ms == null
          ? ["paused", title + ": " + (now.label || named(now))]
          : [speaking ? "listening" : "working", named(now)]
        : mark && !now
          ? [mark.mood, mark.text]
          : speaking
            ? ["listening", title]
            : now?.state === "yielding"
              ? ["paused", title]
              : now?.state === "task" || now?.state === "reading"
                ? ["thinking", title + quit]
                : now || busy
                  ? ["thinking", title]
                  : ["idle", ""];
  const [mood, words] = dash;
  useEffect(() => {
    const show = () =>
      void invoke("dash", { mood, text: words, calm: still }).catch(() => {});
    show();
    if (!mood) return;
    // It hides by itself when this view stops asking for it.
    const id = setInterval(show, 30000);
    return () => clearInterval(id);
  }, [mood, words, still]);
  useEffect(
    () => () =>
      void invoke("dash", { mood: "", text: "", calm: true }).catch(() => {}),
    [],
  );
  useEffect(() => {
    if (!speaking || !setup.pointer) return;
    const id = setInterval(
      () =>
        void invoke("dash_level", { value: audio.level.current }).catch(
          () => {},
        ),
      70,
    );
    return () => clearInterval(id);
  }, [speaking, setup.pointer]);

  const pick = <K extends keyof LiveSetup>(
    key: K,
    label: string,
    options: [LiveSetup[K], string][],
  ) => (
    <label className="setting" key={key}>
      {label}
      <select
        value={String(setup[key])}
        onChange={(e) =>
          change({
            [key]: options.find(([v]) => String(v) === e.target.value)?.[0],
          } as Partial<LiveSetup>)
        }
      >
        {options.map(([value, text]) => (
          <option key={String(value)} value={String(value)}>
            {text}
          </option>
        ))}
      </select>
    </label>
  );
  const check = (
    key:
      | "together"
      | "history"
      | "dock"
      | "voice"
      | "notes"
      | "look"
      | "pointer"
      | "card",
    label: string,
  ) => (
    <label className="setting" key={key}>
      {label}
      <input
        type="checkbox"
        checked={setup[key]}
        onChange={(e) => change({ [key]: e.target.checked })}
      />
    </label>
  );
  const at = tr ? "Hemen yap" : "Right away";
  const wait = tr ? "Geri sayımla" : "After a countdown";
  const ask = tr ? "Bana sor" : "Ask me";

  const programs = [
    ...new Set([...setup.apps.map((a) => a.app), ...met.programs]),
  ];

  const settings = (
    <>
      <details>
        <summary>{tr ? "Onay ayarları" : "Approval settings"}</summary>
        {pick("low", tr ? "Kaydırma ve sekmeler" : "Scrolling and tabs", [
          ["now", at],
          ["countdown", wait],
          ["ask", ask],
        ])}
        {pick("medium", tr ? "Basma, yazma, açma" : "Press, type and open", [
          ["countdown", wait],
          ["now", at],
          ["ask", ask],
        ])}
        {pick(
          "high",
          tr ? "Gönderme, giriş, kapatma" : "Send, sign in and close",
          [
            ["ask", ask],
            ["countdown", wait],
            ["now", at],
          ],
        )}
        <p className="setting fixed">
          {tr ? "Silme ve ödeme" : "Delete and pay"}
          <b>{tr ? "Her zaman sorar" : "Always asks"}</b>
        </p>
        {pick("research", tr ? "İnternette araştırma" : "Web research", [
          ["now", tr ? "Sormadan yap" : "Without asking"],
          ["ask", tr ? "Başlarken sor" : "Ask at the start"],
        ])}
        {pick(
          "seconds",
          tr ? "Geri sayım" : "Countdown",
          [1, 2, 3, 5, 10].map((n) => [n, n + (tr ? " saniye" : " s")]),
        )}
        {check(
          "voice",
          tr
            ? "Sesle onay: “izin ver” diyebileyim"
            : "Spoken approval: let me say “allow”",
        )}
        {check(
          "look",
          tr
            ? "Ekrana bak: model pencerenin görüntüsünü görsün"
            : "Look at the screen: the model sees a picture of the window",
        )}
        {pick("engine", tr ? "Arama motoru" : "Search engine", [
          ["duckduckgo", "DuckDuckGo"],
          ["google", "Google"],
          ["bing", "Bing"],
        ])}
        {check(
          "together",
          tr
            ? "Birlikte çalış: farem ve klavyem işi iptal etmesin"
            : "Work together: my mouse and keyboard do not cancel",
        )}
        {check(
          "notes",
          tr
            ? "Araştırma sonuçlarını Belgeler\\Nosedive içine kaydet"
            : "Save research answers to Documents\\Nosedive",
        )}
        {check(
          "pointer",
          tr
            ? "Yeşil imleç: ne yaptığını ekranda göster"
            : "Green pointer: show on the screen what it does",
        )}
        {check(
          "card",
          tr
            ? "Not kartı: yanıtları sayfanın boş bir yerinde göster"
            : "Note card: show answers on an empty part of the page",
        )}
        {check(
          "dock",
          tr ? "Başlayınca üste sabitle" : "Dock to the top on start",
        )}
        {setup.high !== "ask" && (
          <p role="alert">
            {tr
              ? "Mesaj gönderme gibi işlemler onayın olmadan yapılabilir."
              : "Actions such as sending a message can run without your approval."}
          </p>
        )}
      </details>
      <details>
        <summary>
          {tr ? "Uygulamaya özel onay" : "Approval per app"}
          {setup.apps.length > 0 && " · " + setup.apps.length}
        </summary>
        <p>
          {tr
            ? "Basma, yazma ve gönderme için geçerli. Silme ve ödeme burada da her zaman sorar."
            : "Applies to pressing, typing and sending. Delete and pay always ask here too."}
        </p>
        {programs.length === 0 && (
          <p>
            {tr
              ? "Bir uygulamada canlı modu kullanınca burada görünür."
              : "An app appears here after you use live mode in it."}
          </p>
        )}
        {programs.map((app) => (
          <label className="setting" key={app}>
            {app.replace(/\.exe$/, "")}
            <select
              value={setup.apps.find((a) => a.app === app)?.rule ?? ""}
              onChange={(e) => {
                const rest = setup.apps.filter((a) => a.app !== app);
                const rule = e.target.value as Rule | "";
                change({ apps: rule ? [...rest, { app, rule }] : rest });
              }}
            >
              <option value="">{tr ? "Genel ayar" : "General setting"}</option>
              <option value="ask">{ask}</option>
              <option value="countdown">{wait}</option>
              <option value="now">{at}</option>
            </select>
          </label>
        ))}
      </details>
      <details>
        <summary>
          {tr ? "Kayıtlı komutlar" : "Saved commands"}
          {saved.length > 0 && " · " + saved.length}
        </summary>
        <Routines
          tr={tr}
          list={saved}
          save={(list) => {
            store(list);
            localStorage.liveRoutines = JSON.stringify(list);
          }}
        />
      </details>
      <details>
        <summary>
          {(tr ? "İşlem geçmişi" : "Activity history") +
            (past.length ? " · " + past.length : "")}
        </summary>
        {check(
          "history",
          tr ? "Geçmişi bu bilgisayarda tut" : "Keep history on this computer",
        )}
        <p>
          {tr
            ? "Söylediklerin ve yazdırdığın metin düz metin olarak saklanır."
            : "What you say and the text you dictate are stored as plain text."}
        </p>
        {past.length > 0 && (
          <>
            <ul className="deeds">
              {past.slice(0, 60).map((d, i) => (
                <li key={i}>
                  <time>
                    {new Date(d.time).toLocaleString(tr ? "tr" : "en", {
                      dateStyle: "short",
                      timeStyle: "short",
                    })}
                  </time>
                  <span>“{d.heard}”</span>
                  <b>{d.result === "ok" ? d.did : d.result}</b>
                </li>
              ))}
            </ul>
            <button
              className="small"
              onClick={() => {
                archive([]);
                localStorage.removeItem("liveHistory");
              }}
            >
              {tr ? "Geçmişi sil" : "Clear history"}
            </button>
          </>
        )}
      </details>
    </>
  );

  const intro = (
    <>
      <p>
        {tr
          ? "Başlat, sonra konuş ya da yaz. Önde hangi pencere varsa orada çalışır. İstersen tek bir pencereyle sınırla."
          : "Start, then talk or type. It works in whichever window is in front. You can also limit it to one window."}
      </p>
      <p className="samples">
        {(tr
          ? [
              "Aşağı in",
              "Ara'ya bas",
              "Elif yaz",
              "Araştır: güneş paneli",
              "Bu tuş ne işe yarıyor?",
              "Görev: yazıyı kalın yap ve kaydet",
            ]
          : [
              "Scroll down",
              "Press Search",
              "Type Elif",
              "Research solar panels",
              "What does this button do?",
              "Task: make the text bold and save",
            ]
        ).map((s) => (
          <span key={s}>“{s}”</span>
        ))}
      </p>
      <label className="setting">
        {tr ? "Mikrofonla konuş" : "Talk with the microphone"}
        <input
          type="checkbox"
          checked={voice}
          onChange={(e) => e.target.checked && allow()}
          disabled={voice}
        />
      </label>
      <label className="setting">
        {tr ? "“Hey Nose” deyince uyansın" : "Wake up on “Hey Nose”"}
        <input
          type="checkbox"
          checked={wake.on}
          disabled={!wake.on && !wake.ready}
          onChange={(e) => wake.set(e.target.checked)}
        />
      </label>
      <label className="setting">
        {tr ? "Hız" : "Pace"}
        <select
          value={pace(setup)}
          onChange={(e) => {
            const next = e.target.value as Pace;
            if (next !== "own") change(paces[next]);
          }}
        >
          <option value="calm">
            {tr ? "Sakin · 3 saniye bekler" : "Calm · waits 3 s"}
          </option>
          <option value="normal">
            {tr ? "Normal · 1 saniye bekler" : "Normal · waits 1 s"}
          </option>
          <option value="fast">
            {tr ? "Hızlı · beklemeden yapar" : "Fast · does not wait"}
          </option>
          {pace(setup) === "own" && (
            <option value="own">
              {tr ? "Kendi ayarım" : "My own setting"}
            </option>
          )}
        </select>
      </label>
      <p>
        {tr
          ? "Basma, yazma ve açma için geçerli. Silme ve ödeme her hızda sorar."
          : "For pressing, typing and opening. Deleting and paying ask at any pace."}
      </p>
      {pick("ear", tr ? "Dinleme ve konuşma" : "Listening and speaking", [
        ["app", tr ? "Ses ayarımdaki gibi" : "As in my voice settings"],
        ["gemini", "Gemini Live (Google)"],
      ])}
      {live1 && (
        <>
          {pick(
            "gemini",
            tr ? "Gemini modeli" : "Gemini model",
            GEMINI_MODELS.map((m) => [m, m]),
          )}
          <div className="row">
            <input
              type="password"
              autoComplete="off"
              placeholder="Gemini API key"
              aria-label="Gemini API key"
              maxLength={1024}
              className="field"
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
          <p>
            {tr
              ? "Mikrofon sesi Google'a gider ve ücreti olabilir. Ekranın gitmez. Gemini duyar ve konuşur, işi alttaki model yapar. Saklamazsan anahtar uygulama kapanınca silinir. Süre sınırı: " +
                audio.cfg.minutes +
                " dakika."
              : "Microphone audio goes to Google and may cost money. Your screen does not. Gemini hears and speaks, the model below does the work. Unless you save it, the key is gone when the app closes. Time limit: " +
                audio.cfg.minutes +
                " minutes."}
          </p>
        </>
      )}
      {(wake.on || !wake.ready) && (
        <p>
          {!wake.ready
            ? tr
              ? "Bunun için Ses ve hareket ayarında yerel Whisper'ı seç."
              : "This needs local Whisper in Voice & motion."
            : tr
              ? "Mikrofon, uygulama açık olduğu sürece dinler. Ses bu bilgisayardan çıkmaz. Öndeki pencerede başlar."
              : "The microphone listens while the app is open. Audio stays on this computer. It starts in the window in front."}
        </p>
      )}
      <p className="flowMind">
        {!mind
          ? tr
            ? "Serbest konuşma, görevler ve araştırma özeti için Bağlantılar bölümünden bir model seç: ChatGPT, Claude, DeepSeek, MiMo ya da Ollama. Şu an yalnızca açık komutları anlar."
            : "For free speech, tasks and research answers choose a model in Connections: ChatGPT, Claude, DeepSeek, MiMo or Ollama. Without one, only explicit commands work."
          : onDevice(mind)
            ? "Model: " +
              mind.model +
              (tr
                ? " · Model bu bilgisayarda çalışır."
                : " · Runs on this computer.")
            : "Model: " +
              mind.name +
              " · " +
              mind.model +
              (tr
                ? ". Söylediklerin, düğme adları ve araştırılan sayfaların metni" +
                  (setup.look ? ", ayrıca öndeki pencerenin görüntüsü" : "") +
                  " bu servise gider. Ücreti olabilir."
                : ". What you say, control names and the text of researched pages" +
                  (setup.look
                    ? ", plus a picture of the window in front,"
                    : "") +
                  " go to this service. It may cost money.")}
      </p>
      <button className="primary" onClick={() => void start("front")}>
        {tr ? "Bütün bilgisayarda başla" : "Start on the whole computer"}
      </button>
      <button className="small" onClick={() => void start("pick")}>
        {tr ? "Tek pencere seç" : "Pick one window"}
      </button>
      {previous && (
        <button className="small" onClick={() => void start("resume")}>
          {(tr ? "Devam et · " : "Continue · ") + previous}
        </button>
      )}
    </>
  );

  const active = (
    <>
      <div className="flowPlace">
        <span className="chip" title={place.title}>
          {stage === "picking"
            ? tr
              ? "3 saniye"
              : "3 seconds"
            : [
                whole && (tr ? "Bütün bilgisayar" : "Whole computer"),
                place.app,
                place.title,
              ]
                .filter(Boolean)
                .join(" · ") || "…"}
        </span>
        {mind && sight && (
          <span
            className="chip"
            title={
              sight.on
                ? tr
                  ? "Model pencerenin görüntüsünü görüyor"
                  : "The model sees a picture of the window"
                : sight.able
                  ? tr
                    ? "Ekrana bakma ayarlardan kapalı"
                    : "Looking at the screen is turned off"
                  : tr
                    ? "Bu model görüntü alamıyor, düğme adlarıyla çalışıyor"
                    : "This model takes no pictures and works with control names"
            }
          >
            {sight.on ? <Eye size={12} /> : <EyeOff size={12} />}
            {sight.on
              ? tr
                ? "Ekranı görüyor"
                : "Sees the screen"
              : tr
                ? "Ekranı görmüyor"
                : "No screen view"}
          </span>
        )}
        {cloud && listening && (
          <span className="elapsed">{clock(Date.now() - since)}</span>
        )}
        <button className="small stopLive" onClick={stop}>
          <Square size={11} fill="currentColor" />
          {tr ? "Bitir" : "End"}
        </button>
      </div>
      {heard && <p className="flowHeard">“{heard}”</p>}
      {now?.state === "pending" && (
        <div className="flowPending" data-risk={now.risk} role="alert">
          <strong>{named(now)}</strong>
          {now.ms == null && setup.voice && listening && (
            <small>
              {(tr ? "Ya da söyle: “izin ver" : "Or say: “allow") +
                (now.risk === "critical"
                  ? " " +
                    (now.label || now.action || "")
                      .split(" ")
                      .slice(0, 3)
                      .join(" ")
                  : "") +
                "”"}
            </small>
          )}
          {now.ms != null && (
            <i
              key={now.token}
              className="countdown"
              data-hold={speaking}
              style={{ animationDuration: now.ms + "ms" }}
            />
          )}
          <div className="row">
            <button
              className="small"
              onClick={() => void invoke("session_cancel").catch(() => {})}
            >
              {tr ? "Vazgeç" : "Cancel"}
            </button>
            {now.ms == null && (
              <button
                className="primary"
                onClick={() =>
                  void invoke("session_approve", { token: now.token }).catch(
                    () => {},
                  )
                }
              >
                {tr ? "Bir kez izin ver" : "Allow once"}
              </button>
            )}
          </div>
        </div>
      )}
      {now?.state === "routine" && (
        <p className="flowReading">
          {now.title} · {now.step}/{now.limit}
        </p>
      )}
      {now?.state === "task" && (
        <p className="flowReading">
          {now.title}
          <br />
          {tr
            ? "Araya girip düzeltebilirsin."
            : "You can talk to change course."}
        </p>
      )}
      {now?.state === "reading" && <p className="flowReading">{now.title}</p>}
      {lines.length > 0 && (
        <div className="flowLines" aria-live="polite">
          {lines.map((line) => (
            <div key={line.id} data-kind={line.kind}>
              {line.kind === "answer" || line.kind === "reply" ? (
                <>
                  <Rich text={line.text} />
                  {!!line.sources?.length && (
                    <ul className="sources">
                      {line.sources.map((s) => (
                        <li key={s.url}>
                          {s.title}
                          <small>{s.url}</small>
                        </li>
                      ))}
                    </ul>
                  )}
                  {stage === "on" && (
                    <button
                      className="small"
                      onClick={() =>
                        submitted.current(
                          tr ? "notlara kaydet" : "save to notes",
                        )
                      }
                    >
                      {tr ? "Notlara kaydet" : "Save to notes"}
                    </button>
                  )}
                  <CopyReply
                    tr={tr}
                    text={[
                      line.text,
                      ...(line.sources ?? []).map(
                        (s) => s.title + "\n" + s.url,
                      ),
                    ].join("\n\n")}
                  />
                </>
              ) : (
                (line.kind === "done" ? "✓ " : "") + line.text
              )}
              {line.spent && <small className="spent">{line.spent}</small>}
            </div>
          ))}
        </div>
      )}
      {stage === "on" && (
        <form
          className="notchInput"
          onSubmit={(e) => {
            e.preventDefault();
            submit(text);
            type("");
          }}
        >
          <input
            aria-label={tr ? "Komut yaz" : "Type a command"}
            placeholder={tr ? "Komut yaz" : "Type a command"}
            autoComplete="off"
            spellCheck="false"
            maxLength={500}
            value={text}
            onChange={(e) => enterText(e.target.value)}
          />
          <button
            className="submit"
            disabled={!text.trim()}
            aria-label={tr ? "Gönder" : "Send"}
          >
            <ArrowUp size={18} />
          </button>
        </form>
      )}
      <small className="notchFoot">
        {setup.together
          ? tr
            ? "Birlikte çalışma · “Dur” veya iki kez Esc her şeyi durdurur"
            : "Working together · “Stop” or double Esc ends everything"
          : tr
            ? "Fareyi oynatman bekleyen işlemi bırakır · “Dur” veya iki kez Esc"
            : "Moving the mouse drops a waiting action · “Stop” or double Esc"}
      </small>
    </>
  );
  const body = (
    <div className="flow" data-stage={stage} data-still={still}>
      {note && (
        <p className="flowNote" role="alert">
          {note}
        </p>
      )}
      {stage === "off" ? (
        <>
          {intro}
          {settings}
        </>
      ) : (
        active
      )}
    </div>
  );
  if (bar)
    return (
      <Notch
        bar={{
          ...bar,
          hearing: listening,
          waiting: false,
          mic: () => toggle(!listening),
          notice: "",
          askVoice: false,
          talkLabel: listening
            ? tr
              ? "Mikrofonu kapat"
              : "Mute"
            : tr
              ? "Mikrofonu aç"
              : "Unmute",
        }}
        state={face}
        title={title}
        busy={false}
        quick={
          stage === "on"
            ? {
                text,
                set: enterText,
                send: () => {
                  submit(text);
                  type("");
                },
                running: !!now,
                stop: () => void invoke("session_cancel").catch(() => {}),
                placeholder:
                  now || busy || speaking
                    ? title
                    : listening
                      ? tr
                        ? "Söyle ya da yaz"
                        : "Say or type it"
                      : tr
                        ? "Komut yaz"
                        : "Type a command",
              }
            : undefined
        }
        force={now?.state === "pending" || stage === "picking" || !!note}
        tabs={stage === "off" ? tabs : []}
      >
        {body}
      </Notch>
    );
  return (
    <section className="live flowView">
      <div className="noseHeader">
        <Avatar role={audio.role} state={face} />
        <strong role="status">{title}</strong>
        <span className="fill" />
        {stage === "on" && (
          <button className="small" onClick={() => toggle(!listening)}>
            {listening
              ? tr
                ? "Mikrofonu kapat"
                : "Mute"
              : tr
                ? "Mikrofonu aç"
                : "Unmute"}
          </button>
        )}
      </div>
      {body}
    </section>
  );
}
