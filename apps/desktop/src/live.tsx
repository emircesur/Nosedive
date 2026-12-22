import type { Mind } from "./mind.ts";
import { usePet } from "./pet";
import type { Entry } from "./studio";
import { Avatar, type Role } from "./wave";
import { Notch, type Bar } from "./notch";
import { dictatedSteps } from "./logic.ts";
import { useState, useRef, useEffect } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { MAX_RECIPES, recipeList } from "./store.ts";
import "./live.css";

const eng = {
  ambiguous: "More than one target matches. Select a single control instead.",
  assist: "Task",
  task: "Task",
  notfound: "Expected button was not visible. Stopped.",
  verified: "Expected button visible on two readings.",
  planning: "Choosing the next step",
  observing: "Reading the window again",
  repeat: "Repeated proposal blocked.",
  unchanged: "No change visible. Check the app before continuing.",
  ended: "No more proposals. Check the result in the app.",
  limit: "Six steps reached. Check your app.",
  ollama: "No model is available. Check Connections.",
  taskHint:
    "Hover over the app. The model sees button names and field positions in this window. Approve each action separately. Up to six steps.",
  point: "Highlight",
  invoke: "Press a button",
  replace: "Replace text",
  click: "Click a button",
  down: "Scroll down",
  up: "Scroll up",
  guide: "Guide",
  bg: "Background",
  drive: "Drive",
  local: "On device",
  aim: "Move your pointer over a control in another window. Keep it there until the ring appears.",
  pick: "Pick in 3 seconds",
  picking: "Hover over the target",
  waiting: "Checking the target",
  blocked: "Action stopped",
  never: "Highlight one control for four seconds. No clicks or typing.",
  bgInfo:
    "Use Windows accessibility. Your pointer stays in place. Approve each action separately.",
  driveInfo:
    "After approval, Drive activates the window and moves the real pointer. Keep the target visible.",
  replaceInfo:
    "This replaces the entire field. Do not enter passwords or secrets.",
  opt: "Allow real mouse input for this action",
  ask: "Review this action",
  cancel: "Cancel",
  allow: "Allow once",
  help: "Double Esc to stop",
  fill: "New field contents",
  goal: "Task steps",
  again: "Back to this task",
  finished: "Check the result",
  retry: "Try again",
  verify: "Rechecking target",
  reset: "Choose another",
  submitted: "The app accepted the request. Check the result.",
  input: "Windows accepted the input. Check the result.",
  marked: "Highlight finished",
  mark: "Highlighting target",
  busy: "A previous operation is still ending. Try again shortly.",
  unsupported: "This control does not support that action.",
  self: "Choose a target outside Nosedive.",
  protected: "A protected or unverified control was blocked.",
  changed: "The window or target changed. Pick again.",
  invalid: "Check your text. Use one line up to 512 bytes.",
  takeover: "New input detected. Control returned to you.",
  focus: "Could not verify the active window. Pick again.",
  expired: "Approval expired. Pick again.",
  cancelled: "Cancelled",
  partial:
    "The request may have partially completed. Check the app before retrying.",
  unavailable: "Windows could not inspect that control. Try another target.",
  none: "No screenshots or cloud requests",
  reviewNote: "Check the highlighted control and the app before you approve.",
};
const tur: typeof eng = {
  ambiguous: "Birden fazla hedef eşleşiyor. Tek hedef seç.",
  assist: "Görev",
  task: "Görev",
  notfound: "Beklenen düğme görünmedi. Görev durdu.",
  verified: "Beklenen düğme iki okumada da görünüyordu.",
  planning: "Sıradaki adım seçiliyor",
  observing: "Pencere tekrar okunuyor",
  repeat: "Aynı öneri tekrarlandığı için durdu.",
  unchanged: "Değişiklik gözlenmedi. Uygulamayı kontrol et.",
  ended: "Öneriler bitti. Sonucu uygulamada kontrol et.",
  limit: "Altı adım sınırına ulaşıldı. Sonucu kontrol et.",
  ollama: "Model kullanılamıyor. Bağlantılar bölümünden kontrol et.",
  taskHint:
    "İmleci hedef pencereye getir. Model bu penceredeki düğme adlarını ve alan konumlarını görür. Her adımda onay gerekir. En fazla altı adım.",
  point: "İşaretle",
  invoke: "Düğmeye bas",
  replace: "Metni değiştir",
  click: "Düğmeye tıkla",
  down: "Aşağı kaydır",
  up: "Yukarı kaydır",
  guide: "Rehber",
  bg: "Arka plan",
  drive: "Doğrudan",
  local: "Cihazda",
  aim: "İmleci başka bir pencerede hedefin üzerine getir. Halka görünene kadar orada tut.",
  pick: "3 saniye sonra seç",
  picking: "İmleci hedefte tut",
  waiting: "Hedef denetleniyor",
  blocked: "İşlem durdu",
  never: "Bir alanı dört saniye işaretler. Tıklama ve yazma yapmaz.",
  bgInfo:
    "Windows erişilebilirliğini kullanır. İmleci hareket ettirmez. Her adım için onay ister.",
  driveInfo:
    "Onaydan sonra pencereyi etkinleştirir ve gerçek imleci taşır. Hedefi görünür tut.",
  replaceInfo: "Alanın tamamı değişir. Parola veya gizli bilgi girme.",
  opt: "Bu işlem için gerçek fare kontrolüne izin ver",
  ask: "İşlemi kontrol et",
  cancel: "İptal",
  allow: "Bir kez izin ver",
  help: "Durdurmak için iki kez Esc",
  fill: "Alanın yeni içeriği",
  goal: "Görev adımları",
  again: "Bu göreve dön",
  finished: "Sonucu kontrol et",
  retry: "Yeniden dene",
  verify: "Hedef tekrar denetleniyor",
  reset: "Yeni hedef seç",
  submitted: "Uygulama isteği kabul etti. Sonucu kontrol et.",
  input: "Windows girdiyi kabul etti. Sonucu kontrol et.",
  marked: "İşaretleme sona erdi",
  mark: "Hedef işaretleniyor",
  busy: "Önceki işlem sonlanıyor. Birazdan tekrar dene.",
  unsupported: "Bu hedef seçilen işlemi desteklemiyor.",
  self: "Nosedive dışında bir hedef seç.",
  protected: "Korumalı veya doğrulanamayan alan engellendi.",
  changed: "Pencere veya hedef değişti. Tekrar seç.",
  invalid: "Metin tek satır ve en fazla 512 bayt olabilir.",
  takeover: "Yeni girdi algılandı. Kontrol sende.",
  focus: "Etkin pencere doğrulanamadı. Tekrar seç.",
  expired: "Onay süresi doldu. Tekrar seç.",
  cancelled: "İptal edildi",
  partial: "İşlem kısmen gerçekleşmiş olabilir. Tekrarlamadan önce kontrol et.",
  unavailable: "Windows bu alanı denetleyemedi. Başka bir hedef dene.",
  none: "Ekran görüntüsü ve bulut isteği yok",
  reviewNote: "Onaylamadan önce uygulamayı ve işaretlenen alanı kontrol et.",
};
const actions = {
  task: ["assist"],
  guide: ["point"],
  bg: ["invoke", "replace"],
  drive: ["click", "down", "up"],
} as const;
type Mode = keyof typeof actions;
type Action = (typeof actions)[Mode][number];
type Phase =
  | "idle"
  | "planning"
  | "observing"
  | "verified"
  | "ended"
  | "limit"
  | "picking"
  | "review"
  | "verify"
  | "error"
  | "mark"
  | "input"
  | "submitted"
  | "marked";
type Update = {
  state: Phase;
  step?: number;
  action?: Action;
  replacement?: string;
  app?: string;
  label?: string;
  x?: number;
  y?: number;
  token?: string;
  reason?: keyof typeof eng;
};

export function Live({
  tr,
  model,
  mind,
  say,
  draft,
  role,
  log,
  bar,
  chat,
  heard,
  onBusy,
  onStart,
}: {
  /** Set while the window is docked at the top of the screen. */
  bar?: Bar;
  chat: () => void;
  heard: { text: string } | null;
  onBusy: (busy: boolean) => void;
  onStart: () => void;
  tr: boolean;
  /** "rules", or the model that decides, with "auto:" for rules first. */
  model: string;
  mind: Mind | null;
  say: (msg: string) => void;
  draft: string;
  role: Role;
  log: (kind: Entry["kind"]) => void;
}) {
  const s = tr ? tur : eng;
  const [mode, choose] = useState<Mode>(draft ? "task" : "guide");
  const [action, pick] = useState<Action>(draft ? "assist" : "point");
  const [value, edit] = useState(draft.trim());
  const [saved, save] = useState<string[]>(() =>
    recipeList(localStorage["recipes-" + role]),
  );
  function storeRecipes(next: string[]) {
    save(next);
    localStorage["recipes-" + role] = JSON.stringify(next);
  }
  const [consent, accept] = useState(false);
  const [update, show] = useState<Update>({ state: "idle" });
  const [seconds, display] = useState(0);
  const deadline = useRef(0);
  const mounted = useRef(true);
  const active = useRef(false);
  const phase = update.state;
  const petFailed = usePet(role, phase, tr);
  const busy = [
    "picking",
    "review",
    "verify",
    "mark",
    "planning",
    "observing",
  ].includes(phase);
  const task = mode === "task";
  const [dock, setDock] = useState(localStorage.autoNotch === "1");
  useEffect(() => {
    onBusy(busy);
    return () => onBusy(false);
  }, [busy]);
  useEffect(() => {
    // Dictation only fills the form. Starting and approving stay manual.
    if (!heard || busy) return;
    show({ state: "idle" });
    const replacing = action === "replace";
    if (!task && !replacing) change("task");
    stageAt(0);
    edit(
      !replacing && model === "rules" ? dictatedSteps(heard.text) : heard.text,
    );
  }, [heard]);
  const [stage, stageAt] = useState(0);
  const windows = value.split("|").map((s) => s.trim());
  const scripted =
    task &&
    (windows.length > 1 || /(^|>)\s*(check|doğrula|dogrula)\s/i.test(value));
  const more =
    task &&
    stage + 1 < windows.length &&
    (phase === "verified" || phase === "ended");
  const needText = action === "replace" || task;
  const valid =
    (!task ||
      (!!model &&
        windows.length <= 6 &&
        windows.every((v) => v && v.split(">").every((p) => !!p.trim())))) &&
    (!needText ||
      (value.trim() && new TextEncoder().encode(value).length <= 512)) &&
    (mode !== "drive" || consent);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      if (active.current) void invoke("live_cancel");
    };
  }, []);
  useEffect(() => {
    if (!busy || phase === "planning" || phase === "observing") return;
    const timer = setInterval(
      () =>
        display(
          Math.max(0, Math.ceil((deadline.current - performance.now()) / 1000)),
        ),
      80,
    );
    return () => clearInterval(timer);
  }, [busy, phase]);
  function reset() {
    active.current = false;
    stageAt(0);
    accept(false);
    edit("");
    show({ state: "idle" });
  }
  function receive(next: Update) {
    if (!mounted.current) return;
    if (
      next.state === "observing" ||
      next.state === "review" ||
      next.state === "verified" ||
      next.state === "ended" ||
      next.state === "error" ||
      next.state === "submitted" ||
      next.state === "marked" ||
      next.state === "input" ||
      next.state === "limit"
    )
      log(next.state);
    if (next.state === "planning" || next.state === "observing") {
      show(next);
      say(s[next.state]);
      return;
    }
    if (next.state === "mark" || next.state === "review") {
      const sec = next.state === "mark" ? 4 : 15;
      deadline.current = performance.now() + sec * 1000;
      display(sec);
      say(next.state === "review" ? s.ask : s.mark);
    } else {
      active.current = false;
      say(
        next.state === "error"
          ? s.blocked
          : next.state === "submitted" ||
              next.state === "ended" ||
              next.state === "verified" ||
              next.state === "limit" ||
              next.state === "marked" ||
              next.state === "input"
            ? s[next.state]
            : s.reset,
      );
      if (!task) edit("");
      accept(false);
    }
    show(next);
  }
  async function start() {
    if (active.current || !valid) return;
    active.current = true;
    const channel = new Channel<Update>();
    channel.onmessage = receive;
    deadline.current = performance.now() + 3000;
    display(3);
    show({ state: "picking" });
    try {
      await invoke("live_start", {
        action,
        replacement: task
          ? JSON.stringify({
              model: scripted ? "rules" : model,
              goal: windows[stage],
            })
          : needText
            ? value
            : "",
        provider: task && !scripted ? (mind?.provider ?? "") : "",
        model: task && !scripted ? (mind?.model ?? "") : "",
        driveConsent: mode === "drive" && consent,
        progress: channel,
      });
      onStart();
    } catch (err) {
      receive({ state: "error", reason: String(err) as keyof typeof s });
    }
  }
  async function approve() {
    if (phase !== "review" || !update.token || seconds <= 0) return;
    show({ ...update, state: "verify" });
    try {
      await invoke("live_approve", { token: update.token });
    } catch {
      await invoke("live_cancel");
    }
  }
  function change(m: Mode) {
    reset();
    choose(m);
    pick(actions[m][0]);
  }
  const heading = busy
    ? (update.step ? update.step + "/6 · " : "") +
      (phase === "planning" || phase === "observing"
        ? s[phase]
        : phase === "picking"
          ? seconds
            ? s.picking + " · " + seconds
            : s.waiting
          : phase === "review"
            ? s.ask
            : phase === "mark"
              ? s.mark
              : s.verify)
    : phase === "error"
      ? s.blocked
      : phase === "idle"
        ? s[mode]
        : s.finished;
  const petNote = petFailed && (
    <small role="status">
      {tr ? "Kenar görünümü açılamadı." : "Could not show the companion."}
    </small>
  );
  const panel = (
    <>
      {phase === "idle" ? (
        <>
          <div className="row">
            {!task && (
              <select
                aria-label={s.ask}
                value={action}
                onChange={(e) => {
                  reset();
                  pick(e.target.value as Action);
                }}
              >
                {actions[mode].map((a) => (
                  <option key={a} value={a}>
                    {s[a]}
                  </option>
                ))}
              </select>
            )}
            {needText && (
              <input
                className="field"
                value={value}
                onChange={(e) => {
                  stageAt(0);
                  edit(e.target.value);
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.nativeEvent.isComposing)
                    void start();
                }}
                placeholder={
                  task
                    ? tr
                      ? "yaz Elif > bas Ara"
                      : "type Elif > press Search"
                    : s.fill
                }
                aria-label={task ? s.goal : s.fill}
                autoComplete="off"
                spellCheck="false"
              />
            )}
          </div>
          <p className="hint">
            {task
              ? model
                ? scripted || model === "rules"
                  ? tr
                    ? "Adım için >, yeni pencere için | kullan. Son adımda “doğrula Ara” görünür Ara düğmesini arar. Her pencereyi sen seçersin."
                    : "Separate steps with > and windows with |. End with “check Search” to verify a visible Search button. Pick each window yourself."
                  : s.taskHint
                : s.ollama
              : needText
                ? s.replaceInfo
                : mode === "drive"
                  ? s.driveInfo
                  : mode === "bg"
                    ? s.bgInfo
                    : s.never}
          </p>
          {mode === "drive" && (
            <label>
              <input
                type="checkbox"
                checked={consent}
                onChange={(e) => accept(e.target.checked)}
              />
              {s.opt}
            </label>
          )}
          {task && (
            <div className="row">
              <select
                aria-label={tr ? "Kayıtlı görevler" : "Saved tasks"}
                value={saved.includes(value) ? value : ""}
                onChange={(e) => {
                  stageAt(0);
                  edit(e.target.value);
                }}
              >
                <option value="">
                  {tr ? "Kayıtlı görevler" : "Saved tasks"}
                </option>
                {saved.map((recipe) => (
                  <option key={recipe}>{recipe}</option>
                ))}
              </select>
              <button
                className="small"
                disabled={
                  !valid ||
                  (!saved.includes(value) && saved.length >= MAX_RECIPES)
                }
                onClick={() =>
                  storeRecipes(
                    saved.includes(value)
                      ? saved.filter((v) => v !== value)
                      : [value, ...saved],
                  )
                }
              >
                {saved.includes(value)
                  ? tr
                    ? "Sil"
                    : "Remove"
                  : tr
                    ? "Bu cihazda kaydet"
                    : "Save on device"}
              </button>
            </div>
          )}
          {task && model && (
            <p className="hint">
              {scripted || model === "rules"
                ? tr
                  ? "Yerel kurallar"
                  : "Local rules"
                : model.startsWith("auto:")
                  ? (tr ? "Yerel kurallar + " : "Local rules + ") +
                    mind?.name +
                    " · " +
                    mind?.model
                  : mind?.name + " · " + mind?.model}
            </p>
          )}
          {task && windows.length > 1 && (
            <div className="stageDetail">{windows[stage]}</div>
          )}
          {!bar && (
            <label>
              <input
                type="checkbox"
                checked={dock}
                onChange={(e) => {
                  localStorage.autoNotch = e.target.checked ? "1" : "0";
                  setDock(e.target.checked);
                }}
              />
              {tr
                ? "Başlayınca ekranın üstüne geç"
                : "Move to the top of the screen on start"}
            </label>
          )}
          <button className="primary" disabled={!valid} onClick={start}>
            {s.pick}
          </button>
        </>
      ) : busy ? (
        <div className="liveStatus" role="status">
          {phase === "review" && <div key={update.token} className="timeout" />}
          <div className="row">
            <strong>
              {update.step && update.step + " / 6 · "}
              {phase === "planning" || phase === "observing"
                ? s[phase]
                : phase === "picking"
                  ? seconds
                    ? s.picking
                    : s.waiting
                  : phase === "review"
                    ? s.ask
                    : phase === "mark"
                      ? s.mark
                      : s.verify}
            </strong>
            <span className="fill" />
            <b>
              {["verify", "planning", "observing"].includes(phase)
                ? ""
                : seconds + " s"}
            </b>
          </div>
          {phase === "planning" || phase === "observing" ? (
            <p>{update.app}</p>
          ) : phase === "picking" ? (
            <p>{s.aim}</p>
          ) : (
            <>
              <p className="target">
                <bdi>{update.app}</bdi> · {update.x}, {update.y} ·{" "}
                {s[update.action ?? action]}{" "}
                {update.label && <bdi>“{update.label}”</bdi>}
              </p>
              {(task ? update.action === "replace" : needText) ? (
                <p className="replacement">
                  <bdi>{task ? update.replacement : value}</bdi>
                </p>
              ) : (
                phase === "review" && <p>{s.reviewNote}</p>
              )}
            </>
          )}
          <div className="row">
            <button className="small" onClick={() => invoke("live_cancel")}>
              {s.cancel}
            </button>
            {phase === "review" && (
              <button
                className="primary"
                disabled={seconds <= 0}
                onClick={approve}
              >
                {s.allow}
              </button>
            )}
          </div>
        </div>
      ) : (
        <div className="liveStatus" role="status">
          <strong>{phase === "error" ? s.blocked : s[action]}</strong>
          <p>
            {phase === "error"
              ? s[update.reason ?? "unavailable"] || s.unavailable
              : phase === "verified" || phase === "ended" || phase === "limit"
                ? s[phase]
                : phase === "marked"
                  ? s.marked
                  : phase === "submitted"
                    ? s.submitted
                    : s.input}
          </p>
          {task && <div className="stageDetail">{windows[stage]}</div>}
          {more && (
            <button
              className="primary"
              onClick={() => {
                stageAt(stage + 1);
                show({ state: "idle" });
              }}
            >
              {tr ? "Sonraki pencereyi incele" : "Review next window"}
            </button>
          )}
          {phase === "error" && (
            <button
              className="primary"
              onClick={() => {
                accept(false);
                show({ state: "idle" });
              }}
            >
              {task ? s.again : s.retry}
            </button>
          )}
          <button className="small" onClick={reset}>
            {s.reset}
          </button>
        </div>
      )}
      <div className="liveFoot">{busy ? s.help : s.none}</div>
    </>
  );
  if (bar)
    return (
      <Notch
        bar={bar}
        state={bar.hearing ? "listening" : phase}
        title={
          bar.hearing
            ? tr
              ? "Dinliyorum"
              : "Listening"
            : bar.waiting
              ? tr
                ? "Yazıya çevriliyor"
                : "Transcribing"
              : heading
        }
        busy={busy}
        force={phase !== "idle"}
        tabs={[
          { label: tr ? "Sohbet" : "Chat", on: false, pick: chat },
          ...(["task", "bg", "drive", "guide"] as const).map((m) => ({
            label: s[m],
            on: mode === m,
            pick: () => change(m),
          })),
        ]}
      >
        <div className="live">
          {petNote}
          {panel}
        </div>
      </Notch>
    );
  return (
    <section className="live">
      {petNote}
      <nav>
        {(["guide", "bg", "drive", "task"] as const).map((m) => (
          <button
            key={m}
            className="small"
            disabled={busy}
            aria-pressed={mode === m}
            onClick={() => change(m)}
          >
            {s[m]}
          </button>
        ))}
        <span className="fill" />
        <span className="route">
          <i />
          {s.local}
        </span>
      </nav>
      <div className="noseHeader">
        <Avatar role={role} state={phase} />
        <strong>
          {task
            ? s.task +
              (windows.length > 1
                ? " · " + (stage + 1) + "/" + windows.length
                : "")
            : s[mode]}
        </strong>
      </div>
      {panel}
    </section>
  );
}
