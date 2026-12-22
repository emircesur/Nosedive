import { AddBot, Agenda, ManageBot, useJobs } from "./team";
import { recipeList } from "./store.ts";
import { CopyReply, Retry, Rich, useFollow } from "./message";
import { template } from "./characters";
import { Image as Landscape, CalendarClock } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  ArrowUp,
  AudioLines,
  BookHeart,
  Brain,
  ChevronDown,
  ChevronRight,
  Clock3,
  History,
  Laptop,
  ListChecks,
  MessageCircle,
  Mic,
  PanelRight,
  Phone,
  Plus,
  Settings2,
  Palette,
  ShieldCheck,
  Square,
  Trash2,
  Volume2,
  X,
} from "lucide-react";
import { Faces, Avatar } from "./wave";
import { names, type Role } from "./characters";
import { Habitat, motto } from "./habitat";
import { CallPanel, type Sound } from "./voice";
import type { Mind } from "./mind.ts";
import { Decisions, Editor } from "./profile";

export type Entry = {
  role: Role;
  kind:
    | "review"
    | "observing"
    | "error"
    | "verified"
    | "ended"
    | "chat"
    | "preview"
    | "submitted"
    | "limit"
    | "marked"
    | "input";
  time: number;
};
const events = {
  verified: ["Düğme doğrulandı", "Button verified"],
  review: ["Adım onaya sunuldu", "Step proposed"],
  observing: ["Adım iletildi", "Step submitted"],
  error: ["İşlem durdu", "Action stopped"],
  ended: ["Öneriler bitti", "No more proposals"],
  chat: ["Yanıt alındı", "Reply received"],
  preview: ["Komut önizlendi", "Command previewed"],
  submitted: ["İstek iletildi", "Request submitted"],
  limit: ["Adım sınırına ulaşıldı", "Step limit reached"],
  marked: ["Hedef gösterildi", "Target highlighted"],
  input: ["Girdi iletildi", "Input submitted"],
};
function Sheet({
  close,
  children,
  tr,
}: {
  close: () => void;
  children: ReactNode;
  tr: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current!;
    d.showModal();
    return () => d.close();
  }, []);
  return (
    <dialog
      className="sheet"
      ref={ref}
      onCancel={(e) => {
        // The page decides, so unsaved notes survive a stray Escape.
        if (e.target !== e.currentTarget) return;
        e.preventDefault();
        close();
      }}
      onClose={(e) => {
        // Browsers may still force a dialog shut. Keep unsaved notes on screen.
        if (e.target === e.currentTarget && e.currentTarget.isConnected) {
          e.currentTarget.showModal();
          close();
        }
      }}
    >
      <button
        className="icon dismiss"
        aria-label={tr ? "Kapat" : "Close"}
        onClick={close}
      >
        <X size={18} />
      </button>
      {children}
    </dialog>
  );
}

type Props = {
  halt: () => void;
  autoAgenda: boolean;
  removed: (role: Role) => void;
  audio: Sound;
  reduced: boolean;
  voice: boolean;
  localModel: string;
  mind: Mind | null;
  profileEvents: Entry[];
  history: string[];
  draft: string;
  answer: string;
  pending: boolean;
  state: string;
  model: string;
  destination: string;
  status: string;
  reset: () => void;
  clear: () => void;
  setDraft: (text: string) => void;
  send: () => void;
  mic: () => void;
  go: (tab: number, panel?: number) => void;
  task: (s: string) => void;
};
export function Studio({
  autoAgenda,
  removed,
  audio,
  reduced,
  voice,
  localModel,
  mind,
  profileEvents,
  history,
  draft,
  answer,
  pending,
  state,
  model,
  destination,
  status,
  reset,
  clear,
  setDraft,
  send,
  mic,
  go,
  task,
  halt,
}: Props) {
  const { tr: t, role } = audio;
  const [scene, showScene] = useState(localStorage.hideScene !== "1");
  const [pet, petMode] = useState(localStorage.edgePet === "1");
  const { ready } = useJobs();
  const dueHere = ready.filter((j) => j.role === role).length;
  const [sheet, open] = useState(autoAgenda ? "agenda" : ""),
    [expand, setExpand] = useState(false);
  const scroll = useRef<HTMLDivElement>(null);
  const follow = useFollow(scroll, answer, state, role + ":" + history.length);
  const guard = useRef<(() => boolean) | null>(null);
  const name = names[role];
  const voiceSetup = () => go(3, 3);
  const close = () => {
    if (guard.current?.()) return;
    if (sheet === "voice") audio.stop();
    open("");
  };
  const choose = (id: Role) => {
    if (id !== role) {
      reset();
      setDraft("");
      audio.choose(id);
      setExpand(false);
    }
  };
  const route = localStorage["route-" + role] || "rules";
  const routeName =
    route === "rules"
      ? t
        ? "Yerel kurallar"
        : "Local rules"
      : route
          .replace(/^auto:/, t ? "Kurallar + " : "Rules + ")
          .replace(/connected$/, mind?.model ?? "?");
  const empty = !history.length && !pending && state !== "error";
  const log = profileEvents.filter((e) => e.role === role).slice(0, 5);
  const saved = recipeList(localStorage["recipes-" + role]);
  const modelLabel = model
    ? localModel
      ? "Ollama · " + model
      : destination + " · " + model
    : t
      ? "Model seç"
      : "Choose model";
  const openModel = () => open("model");
  function submit() {
    if (pending) reset();
    else if (!model) openModel();
    else if (draft.trim()) send();
  }
  function controls() {
    return (
      <div className="inspector">
        <h2>{t ? "Tercihler" : "Preferences"}</h2>
        <button className="profileLink" onClick={() => open("edit")}>
          <BookHeart />
          <span>{t ? "Karakter ve hafıza" : "Profile & memory"}</span>
          <ChevronRight />
        </button>
        {role !== "nose" && (
          <button className="manageLink" onClick={() => open("manage")}>
            <Palette />
            <span>
              {role.startsWith("bot-")
                ? t
                  ? "İsim, görünüm ve silme"
                  : "Name, look & delete"
                : t
                  ? "Ekipten çıkar"
                  : "Remove from team"}
            </span>
            <ChevronRight />
          </button>
        )}
        <button className="decisionLink" onClick={() => open("decide")}>
          <Brain />
          <span>
            {t ? "Karar modeli" : "Decision model"}
            <small>{routeName}</small>
          </span>
          <ChevronRight />
        </button>
        <button onClick={voiceSetup}>
          <AudioLines />
          <span>
            {t ? "Ses ayarları" : "Voice settings"}
            <small>
              {audio.cfg.read === "off"
                ? t
                  ? "Seslendirme kapalı"
                  : "Speech off"
                : audio.cfg.engine}
            </small>
          </span>
          <ChevronRight />
        </button>
        <label className="petChoice">
          <input
            type="checkbox"
            checked={pet}
            onChange={(e) => {
              localStorage.edgePet = e.target.checked ? "1" : "0";
              petMode(e.target.checked);
            }}
          />
          {t
            ? "Görevde ekran kenarında göster"
            : "Show at screen edge during tasks"}
        </label>
        <div className="separator" />
        <h2>
          {t ? "Görevler" : "Tasks"}
          <button
            className="icon"
            aria-label={t ? "Görev ekle" : "Add a task"}
            onClick={() => task(" ")}
          >
            <Plus />
          </button>
        </h2>
        <div className="recipes">
          <button className="scheduleLink" onClick={() => open("agenda")}>
            <CalendarClock />
            <span>
              {t ? "Zamanlama" : "Schedule"}
              {dueHere ? " · " + dueHere : ""}
            </span>
            <ChevronRight />
          </button>
          {saved.length ? (
            saved.map((s) => (
              <button key={s} title={s} onClick={() => task(s)}>
                <ListChecks />
                <span>{s}</span>
              </button>
            ))
          ) : (
            <button onClick={() => task(" ")}>
              <Laptop />
              <span>
                {t ? "Windows görevi oluştur" : "Create a Windows task"}
              </span>
              <ChevronRight />
            </button>
          )}
        </div>
        <div className="separator" />
        <h2>{t ? "Bu oturum" : "This session"}</h2>
        {log.length ? (
          log.map(({ kind, time }, i) => (
            <div className="entry" key={time + "-" + i}>
              <Clock3 size={15} />
              <span>{events[kind][t ? 0 : 1]}</span>
              <time>
                {new Date(time).toLocaleTimeString(t ? "tr" : "en", {
                  hour: "2-digit",
                  minute: "2-digit",
                })}
              </time>
            </div>
          ))
        ) : (
          <p className="noEvents">
            <History size={17} />
            {t ? "Henüz etkinlik yok." : "No activity yet."}
          </p>
        )}
      </div>
    );
  }
  return (
    <div
      className={
        "studio theme-" + template(role) + (expand ? " focusMode" : "")
      }
    >
      <div className="people">
        <h2>
          {t ? "Nose ekibim" : "My Nose team"}
          <button
            className="icon addBot"
            aria-label={t ? "Bot ekle" : "Add bot"}
            onClick={() => open("add")}
          >
            <Plus size={18} />
          </button>
        </h2>
        <Faces tr={t} role={role} choose={choose} />
      </div>
      <div className="room">
        <div className="roomBar">
          <button className="identity" onClick={() => open("people")}>
            <Avatar role={role} state={audio.talk ? "talking" : state} />
            {name}
            <ChevronDown size={16} />
          </button>
          <div className="fill" />
          <button
            className="icon toggleScene"
            aria-pressed={scene}
            title={t ? "Manzarayı göster veya gizle" : "Toggle scenery"}
            aria-label={t ? "Manzara" : "Scenery"}
            onClick={() => {
              localStorage.hideScene = scene ? "1" : "0";
              showScene(!scene);
            }}
          >
            <Landscape size={18} />
          </button>
          <button
            className="icon"
            aria-label={t ? "Canlı konuşma" : "Live voice"}
            title={t ? "Canlı konuşma" : "Live voice"}
            onClick={() => open("voice")}
          >
            <Phone size={18} />
          </button>
          <button
            className="icon"
            aria-label={t ? "Görev hazırla" : "Prepare task"}
            title={t ? "Görev hazırla" : "Prepare task"}
            onClick={() => task(draft.trim() || " ")}
          >
            <Laptop size={20} />
          </button>
          <button
            className="icon"
            aria-label={t ? "Ayrıntılar" : "Details"}
            title={t ? "Ayrıntılar" : "Details"}
            onClick={() =>
              matchMedia("(max-width:924px)").matches
                ? open("details")
                : setExpand(!expand)
            }
          >
            <PanelRight size={19} />
          </button>
        </div>
        <div className="transcript" ref={scroll} key={role} onScroll={follow}>
          {empty ? (
            <div className="intro">
              {scene && (
                <Habitat
                  role={role}
                  tr={t}
                  state={audio.talk ? "talking" : "idle"}
                />
              )}
              <h1>
                {t ? "Merhaba, ben " : "Hi, I’m "}
                {name}.
              </h1>
              <p>{motto(role, t)}</p>
              <div className="suggest">
                <button onClick={() => task(" ")}>
                  <ListChecks size={16} />
                  {t ? "Görev hazırla" : "Prepare task"}
                </button>
                <button onClick={() => open("voice")}>
                  <AudioLines size={16} />
                  {t ? "Canlı konuş" : "Live voice"}
                </button>
                <button onClick={() => open("edit")}>
                  <BookHeart size={16} />
                  {t ? "Hafıza" : "Memory"}
                </button>
              </div>
            </div>
          ) : (
            <div className="thread" aria-live="polite">
              {history.map((m, i) => (
                <div key={i} className={i % 2 ? "reply" : "reply user"}>
                  {i % 2 === 1 && <Avatar role={role} />}
                  <div>{i % 2 ? <Rich text={m} /> : m}</div>
                  {i % 2 === 1 && <CopyReply text={m} tr={t} />}
                </div>
              ))}
              {pending && draft && state === "thinking" && (
                <div className="reply user">
                  <div>{draft}</div>
                </div>
              )}
              {(pending || state === "error") && (
                <div
                  className={"reply" + (state === "error" ? " failed" : "")}
                  role={state === "error" ? "alert" : undefined}
                >
                  <Avatar role={role} state={state} />
                  <div>
                    {answer && state === "thinking" ? (
                      <Rich text={answer} />
                    ) : (
                      answer || status
                    )}
                  </div>
                  {state === "error" && !!model && !!draft.trim() && (
                    <Retry tr={t} onClick={send} />
                  )}
                </div>
              )}
            </div>
          )}
        </div>
        <div className="writeBox">
          <textarea
            rows={2}
            maxLength={4096}
            value={draft}
            onChange={(e) => {
              if (state === "error") reset();
              setDraft(e.target.value);
            }}
            aria-label={t ? "Mesaj" : "Message"}
            placeholder={t ? name + " ile yazış…" : "Message " + name + "…"}
            disabled={pending}
            onKeyDown={(e) => {
              if (
                e.key === "Enter" &&
                !e.shiftKey &&
                !e.nativeEvent.isComposing
              ) {
                e.preventDefault();
                submit();
              }
            }}
          />
          <div className="writeActions">
            <button
              className="modelPick"
              title={modelLabel}
              onClick={openModel}
            >
              <Settings2 size={15} />
              <span>{modelLabel}</span>
              <ChevronDown size={14} />
            </button>
            <div className="fill" />
            {!!history.length && (
              <button
                className="icon"
                aria-label={t ? "Sohbeti temizle" : "Clear chat"}
                disabled={pending}
                onClick={clear}
              >
                <Trash2 size={16} />
              </button>
            )}
            <button
              className="icon dictation"
              disabled={pending && state !== "listening"}
              aria-label={t ? "Sesli giriş" : "Dictate"}
              onClick={mic}
            >
              {audio.talk ? (
                <Volume2 size={18} />
              ) : state === "listening" ? (
                <Square size={15} />
              ) : (
                <Mic size={19} />
              )}
            </button>
            <button
              className="submit"
              aria-label={
                pending ? (t ? "İptal" : "Cancel") : t ? "Gönder" : "Send"
              }
              disabled={!pending && !draft.trim()}
              onClick={submit}
            >
              {pending ? <Square size={15} /> : <ArrowUp size={20} />}
            </button>
          </div>
        </div>
        <div className="disclosure">
          <ShieldCheck size={14} />
          {!model
            ? t
              ? "Sohbet için bir model seç."
              : "Choose a model to chat."
            : localModel
              ? t
                ? "Yerel sohbet · Hafıza açık"
                : "Local chat · Memory on"
              : (t
                  ? "Mesajlar ve son konuşma bağlamı paylaşılır · "
                  : "Messages and recent context go to ") + destination}
        </div>
      </div>
      <div className="details">{controls()}</div>
      {sheet && (
        <Sheet tr={t} close={close}>
          {sheet === "add" ? (
            <AddBot
              tr={t}
              add={(id) => {
                choose(id);
                close();
              }}
            />
          ) : sheet === "agenda" ? (
            <Agenda role={role} tr={t} start={task} />
          ) : sheet === "people" ? (
            <div className="peoplePop">
              <h2>
                {t ? "Nose seç" : "Choose a Nose"}
                <button
                  className="icon"
                  aria-label={t ? "Bot ekle" : "Add bot"}
                  onClick={() => open("add")}
                >
                  <Plus size={18} />
                </button>
              </h2>
              <Faces
                role={role}
                tr={t}
                choose={(id) => {
                  choose(id);
                  close();
                }}
              />
            </div>
          ) : sheet === "details" ? (
            controls()
          ) : sheet === "edit" ? (
            <Editor role={role} tr={t} close={close} guard={guard} />
          ) : sheet === "manage" ? (
            <ManageBot role={role} tr={t} close={close} removed={removed} />
          ) : sheet === "decide" ? (
            <Decisions role={role} tr={t} mind={mind} close={close} />
          ) : sheet === "model" ? (
            <div className="inspector">
              <h2>{t ? "Sohbet modeli" : "Chat model"}</h2>
              <p>
                {t
                  ? "Model seçmek mesaj göndermez."
                  : "Choosing a model won’t send a message."}
              </p>
              {[
                "Ollama",
                "ChatGPT",
                t ? "API sağlayıcıları" : "API providers",
              ].map((label, i) => (
                <button key={label} onClick={() => go(3, [4, 0, 1][i])}>
                  <MessageCircle />
                  <span>{label}</span>
                  <ChevronRight />
                </button>
              ))}
            </div>
          ) : (
            <>
              <CallPanel
                audio={audio}
                reduced={reduced}
                mind={mind}
                connect={openModel}
                settings={voiceSetup}
                voice={voice}
                halt={halt}
              />
              {audio.error && <p role="alert">{audio.error}</p>}
            </>
          )}
        </Sheet>
      )}
    </div>
  );
}
