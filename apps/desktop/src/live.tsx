import { useState, useRef, useEffect } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import "./live.css";

const eng = {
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
  guide: ["point"],
  bg: ["invoke", "replace"],
  drive: ["click", "down", "up"],
} as const;
type Mode = keyof typeof actions;
type Action = (typeof actions)[Mode][number];
type Phase =
  | "idle"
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
  app?: string;
  label?: string;
  x?: number;
  y?: number;
  token?: string;
  reason?: keyof typeof eng;
};

export function Live({ tr }: { tr: boolean }) {
  const s = tr ? tur : eng;
  const [mode, choose] = useState<Mode>("guide");
  const [action, pick] = useState<Action>("point");
  const [value, edit] = useState("");
  const [consent, accept] = useState(false);
  const [update, show] = useState<Update>({ state: "idle" });
  const [seconds, display] = useState(0);
  const deadline = useRef(0);
  const mounted = useRef(true);
  const active = useRef(false);
  const phase = update.state;
  const busy = ["picking", "review", "verify", "mark"].includes(phase);
  const needText = action === "replace";
  const valid =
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
    if (!busy) return;
    const timer = setInterval(
      () =>
        display(
          Math.max(0, Math.ceil((deadline.current - performance.now()) / 1000)),
        ),
      80,
    );
    return () => clearInterval(timer);
  }, [busy]);
  function reset() {
    active.current = false;
    accept(false);
    edit("");
    show({ state: "idle" });
  }
  function receive(next: Update) {
    if (!mounted.current) return;
    if (next.state === "mark" || next.state === "review") {
      const sec = next.state === "mark" ? 4 : 15;
      deadline.current = performance.now() + sec * 1000;
      display(sec);
    } else {
      active.current = false;
      edit("");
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
        replacement: needText ? value : "",
        driveConsent: mode === "drive" && consent,
        progress: channel,
      });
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
  return (
    <section className="live">
      <nav>
        {(["guide", "bg", "drive"] as const).map((m) => (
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
      {phase === "idle" ? (
        <>
          <div className="row">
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
            {needText && (
              <input
                className="field"
                value={value}
                onChange={(e) => edit(e.target.value)}
                placeholder={s.fill}
                aria-label={s.fill}
                autoComplete="off"
                spellCheck="false"
              />
            )}
          </div>
          <p>
            {needText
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
          <button className="primary" disabled={!valid} onClick={start}>
            {s.pick}
          </button>
        </>
      ) : busy ? (
        <div className="liveStatus" role="status">
          <div className="row">
            <strong>
              {phase === "picking"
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
            <b>{phase === "verify" ? "" : seconds + " s"}</b>
          </div>
          {phase === "picking" ? (
            <p>{s.aim}</p>
          ) : (
            <>
              <p className="target">
                <bdi>{update.app}</bdi> · {update.x}, {update.y} · {s[action]}{" "}
                {update.label && <bdi>“{update.label}”</bdi>}
              </p>
              {needText ? (
                <p className="replacement">
                  <bdi>{value}</bdi>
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
              : phase === "marked"
                ? s.marked
                : phase === "submitted"
                  ? s.submitted
                  : s.input}
          </p>
          <button className="small" onClick={reset}>
            {s.reset}
          </button>
        </div>
      )}
      <div className="liveFoot">{busy ? s.help : s.none}</div>
    </section>
  );
}
