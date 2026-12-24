import { useEffect, useRef, type ReactNode, type RefObject } from "react";
import {
  ArrowUp,
  ChevronDown,
  ChevronUp,
  Maximize2,
  Mic,
  Square,
} from "lucide-react";
import { Avatar, type Level, type Role } from "./wave";
import { CopyReply, Retry, Rich, useFollow } from "./message";
import "./notch.css";

/** Everything the strip needs from the app, whichever view it is showing. */
export type Bar = {
  tr: boolean;
  role: Role;
  level: Level;
  still: boolean;
  open: boolean;
  unfold: (open: boolean) => void;
  /** Opening or recording. Releasing the button ends it. */
  hearing: boolean;
  waiting: boolean;
  /** The microphone still needs permission in settings. */
  askVoice: boolean;
  mic: () => void;
  exit: () => void;
  settings: () => void;
  notice: string;
  /** Replaces the usual button text. */
  talkLabel?: string;
};
/** What the small strip needs to take a typed command. */
export type Quick = {
  text: string;
  set: (text: string) => void;
  send: () => void;
  placeholder: string;
  /** Nothing can be typed until this ends. */
  pending?: boolean;
  /** Something is running that `stop` ends. More words are welcome. */
  running?: boolean;
  stop?: () => void;
};
export type Tab = { label: string; on: boolean; pick: () => void };

/** Hold to talk. A short tap keeps listening until the next tap. */
function Talk({ bar, disabled }: { bar: Bar; disabled: boolean }) {
  const since = useRef(0);
  const release = () => {
    const started = since.current;
    since.current = 0;
    if (started && performance.now() - started > 400 && bar.hearing) bar.mic();
  };
  const label = bar.talkLabel
    ? bar.talkLabel
    : bar.waiting
      ? bar.tr
        ? "Durdur"
        : "Stop"
      : bar.hearing
        ? bar.tr
          ? "Bırakınca yazıya çevrilir"
          : "Release to transcribe"
        : bar.tr
          ? "Bas konuş (Ctrl + Boşluk)"
          : "Hold to talk (Ctrl + Space)";
  return (
    <button
      className="talk"
      data-on={bar.hearing}
      aria-label={label}
      title={label}
      disabled={disabled}
      onPointerDown={(e) => {
        if (e.button) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        since.current = bar.hearing || bar.waiting ? 0 : performance.now();
        bar.mic();
      }}
      onPointerUp={release}
      onPointerCancel={release}
      onClick={(e) => {
        // Keyboard activation has no pointer.
        if (!e.detail) bar.mic();
      }}
    >
      {bar.waiting ? (
        <Square size={13} fill="currentColor" />
      ) : bar.hearing ? (
        <Meter level={bar.level} still={bar.still} />
      ) : (
        <Mic size={17} />
      )}
    </button>
  );
}
function Meter({ level, still }: { level: Level; still: boolean }) {
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (still) return;
    const id = setInterval(() => {
      [...(ref.current?.children ?? [])].forEach((bar, i) => {
        const reach = [0.55, 1, 0.7, 0.9][i];
        (bar as HTMLElement).style.height =
          4 + 13 * Math.min(1, level.current * 1.6 * reach) + "px";
      });
    }, 60);
    return () => clearInterval(id);
  }, [level, still]);
  return (
    <span className="meter" ref={ref} aria-hidden="true">
      <i />
      <i />
      <i />
      <i />
    </span>
  );
}
/** Typing without opening the strip. The arrow up brings the last commands back. */
function QuickInput({ quick, tr }: { quick: Quick; tr: boolean }) {
  const past = useRef<string[]>([]);
  const at = useRef(0);
  const { text, set, pending } = quick;
  function send() {
    if (!text.trim() || pending) return;
    past.current = [text, ...past.current.filter((old) => old !== text)].slice(
      0,
      20,
    );
    at.current = 0;
    quick.send();
  }
  function recall(step: number) {
    const next = Math.max(0, Math.min(past.current.length, at.current + step));
    if (next === at.current) return;
    at.current = next;
    set(next ? past.current[next - 1] : "");
  }
  return (
    <form
      className="quick"
      onSubmit={(e) => {
        e.preventDefault();
        send();
      }}
    >
      <input
        autoFocus
        autoComplete="off"
        spellCheck="false"
        maxLength={500}
        value={text}
        disabled={pending}
        aria-label={tr ? "Komut yaz" : "Type a command"}
        placeholder={quick.placeholder}
        onChange={(e) => {
          at.current = 0;
          set(e.target.value);
        }}
        onKeyDown={(e) => {
          if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
          e.preventDefault();
          recall(e.key === "ArrowUp" ? 1 : -1);
        }}
      />
      {pending || (quick.running && !text.trim()) ? (
        <button
          type="button"
          className="submit"
          aria-label={tr ? "Durdur" : "Stop"}
          onClick={quick.stop}
        >
          <Square size={12} fill="currentColor" />
        </button>
      ) : (
        !!text.trim() && (
          <button className="submit" aria-label={tr ? "Gönder" : "Send"}>
            <ArrowUp size={16} />
          </button>
        )
      )}
    </form>
  );
}
export function Notch({
  bar,
  state,
  title,
  busy = false,
  force = false,
  quick,
  tabs,
  children,
}: {
  bar: Bar;
  /** Lets the small strip take text. */
  quick?: Quick;
  state: string;
  title: string;
  /** A desktop step is running, so dictation waits. */
  busy?: boolean;
  /** An approval or result must stay visible. */
  force?: boolean;
  tabs: Tab[];
  children: ReactNode;
}) {
  const { tr } = bar;
  const open = bar.open || force || !!bar.notice;
  const fold = open
    ? tr
      ? "Paneli daralt"
      : "Collapse"
    : tr
      ? "Paneli aç"
      : "Expand";
  const small = !open && quick;
  return (
    <section className="notch" data-open={open} data-quick={!!small}>
      <div className="notchBar">
        <button
          className="notchTitle"
          aria-expanded={open}
          title={small ? title : undefined}
          onClick={() => bar.unfold(!open)}
        >
          <Avatar role={bar.role} state={state} />
          <span role="status">{title}</span>
        </button>
        {small && <QuickInput quick={small} tr={tr} />}
        <Talk bar={bar} disabled={busy} />
        <button
          className="icon"
          title={fold}
          aria-label={fold}
          disabled={force}
          onClick={() => bar.unfold(!open)}
        >
          {open ? <ChevronUp size={17} /> : <ChevronDown size={17} />}
        </button>
        {!small && (
          <button
            className="icon exitNotch"
            title={tr ? "Tam pencereye dön" : "Back to full window"}
            aria-label={tr ? "Tam pencereye dön" : "Back to full window"}
            onClick={bar.exit}
          >
            <Maximize2 size={15} />
          </button>
        )}
      </div>
      {open && (
        <div className="notchBody">
          {!busy && tabs.length > 1 && (
            <nav>
              {tabs.map(({ label, on, pick }) => (
                <button
                  key={label}
                  aria-pressed={on}
                  onClick={() => {
                    if (!on) pick();
                  }}
                >
                  {label}
                </button>
              ))}
            </nav>
          )}
          {bar.notice && (
            <div className="notchNotice" role="alert">
              {bar.notice}
              {bar.askVoice && (
                <button className="small" onClick={bar.settings}>
                  {tr ? "Ses ayarlarını aç" : "Open voice settings"}
                </button>
              )}
            </div>
          )}
          {children}
        </div>
      )}
    </section>
  );
}
export function NotchChat({
  bar,
  tabs,
  state,
  status,
  field,
  text,
  setText,
  send,
  stop,
  pending,
  chat,
  destination,
  question,
  answer,
  placeholder,
}: {
  bar: Bar;
  tabs: Tab[];
  state: string;
  status: string;
  field: RefObject<HTMLTextAreaElement | null>;
  text: string;
  setText: (text: string) => void;
  send: () => void;
  stop: () => void;
  pending: boolean;
  chat: boolean;
  destination: string;
  question: string;
  answer: string;
  placeholder: string;
}) {
  const { tr } = bar;
  const box = useRef<HTMLDivElement>(null);
  const follow = useFollow(box, answer, state, question);
  const failed = state === "error";
  return (
    <Notch
      bar={bar}
      state={state}
      title={status}
      tabs={tabs}
      quick={{
        text,
        set: setText,
        // The answer needs the room of the open strip.
        send: () => {
          bar.unfold(true);
          send();
        },
        placeholder: pending ? status : placeholder,
        pending,
        stop,
      }}
    >
      {(question || answer) && !bar.notice && (
        <div
          className="notchText"
          ref={box}
          onScroll={follow}
          aria-live="polite"
        >
          {question && <p className="asked">{question}</p>}
          {answer &&
            (chat && !failed ? (
              <Rich text={answer} />
            ) : (
              <p role={failed ? "alert" : undefined}>{answer}</p>
            ))}
          {answer && chat && state !== "thinking" && !failed && (
            <CopyReply text={answer} tr={tr} />
          )}
          {failed && !!text.trim() && <Retry tr={tr} onClick={send} />}
        </div>
      )}
      <div className="notchInput">
        <textarea
          ref={field}
          autoFocus
          rows={1}
          maxLength={4096}
          value={text}
          disabled={pending}
          aria-label={placeholder}
          placeholder={placeholder}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (
              e.key === "Enter" &&
              !e.shiftKey &&
              !e.nativeEvent.isComposing
            ) {
              e.preventDefault();
              send();
            }
          }}
        />
        <button
          className="submit"
          disabled={!pending && !text.trim()}
          aria-label={
            pending ? (tr ? "Durdur" : "Stop") : tr ? "Gönder" : "Send"
          }
          onClick={pending ? stop : send}
        >
          {pending ? <Square size={14} /> : <ArrowUp size={18} />}
        </button>
      </div>
      <small className="notchFoot">
        {chat
          ? destination
          : tr
            ? "Yalnızca önizleme · İşlem yapılmaz"
            : "Preview only · Nothing is executed"}
      </small>
    </Notch>
  );
}
