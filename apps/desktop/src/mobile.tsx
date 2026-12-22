import { AddBot, Agenda, ManageBot, commands, actions, useJobs } from "./team";
import { names, roles, template, useTeam } from "./characters";
import { CopyReply, Rich, useFollow } from "./message";
import { bytes } from "./store.ts";
import { onDevice, type Mind } from "./mind.ts";
import { Habitat } from "./habitat";
import {
  CalendarClock,
  Plus,
  Image as Landscape,
  ChevronLeft,
} from "lucide-react";
import { Server } from "./server";
import { invoke } from "@tauri-apps/api/core";
import { useState, useEffect, useRef } from "react";
import { Brand, Dock, Orb, Faces, type Role } from "./wave";
import { ArrowUp, MonitorSmartphone, Cable, ShieldCheck } from "lucide-react";
import { tr, en } from "./i18n";
import { Editor, context } from "./profile";
type Host = {
  profile: (role: string, name: string, save: string | null) => string | null;
  request: (action: string, body: string) => void;
  remove: (role: string) => boolean;
};
declare global {
  interface Window {
    NosediveAndroid?: Host;
  }
}
function post(action: string, body = {}) {
  window.NosediveAndroid?.request(action, JSON.stringify(body));
}
export function Devices({
  tr: t,
  role,
  mind,
}: {
  tr: boolean;
  role: Role;
  mind: Mind | null;
}) {
  const [share, setShare] = useState(false);
  const [server, setServer] = useState(false);
  const [code, display] = useState(""),
    [paired, pair] = useState(false),
    [failed, fail] = useState(false);
  function close() {
    void invoke("bridge_close").catch(() => {});
    display("");
    pair(false);
  }
  useEffect(() => {
    const id = setInterval(() => {
      void invoke<string>("bridge_status")
        .then((s) => {
          pair(s === "paired");
          if (s === "closed") display("");
          if (s === "waiting")
            void invoke<string>("bridge_code")
              .then(display)
              .catch(() => {});
        })
        .catch(() => {});
    }, 1000);
    return () => clearInterval(id);
  }, []);
  if (server)
    return <Server tr={t} role={role} close={() => setServer(false)} />;
  return (
    <section className="page">
      <h1>
        <MonitorSmartphone />
        Android
        <span className="fill" />
        <button className="small" onClick={() => setServer(true)}>
          VPS · SSH
        </button>
      </h1>
      <p>
        {t
          ? "Telefonu USB ile bağla ve bu bilgisayarda USB hata ayıklamasına izin ver. Android SDK terminalinde şu komutu çalıştır."
          : "Connect over USB and authorize debugging on this computer. Run this with Android platform tools."}
      </p>
      <code>adb reverse tcp:17846 tcp:17846</code>
      <p>
        {t
          ? "Telefondan yalnızca komut metni gelir. Bilgisayar önizleme döndürür. Bağlantı en fazla 20 dakika sürer."
          : "Only command text crosses the bridge. Your PC returns a preview. Pairing lasts up to 20 minutes."}
      </p>
      {!paired && !code && mind && (
        <label className="setting">
          {(t ? "Telefondan sohbete izin ver" : "Allow phone chat") +
            " · " +
            mind.model +
            (onDevice(mind)
              ? ""
              : t
                ? " (mesajlar " + mind.name + " servisine gider)"
                : " (messages go to " + mind.name + ")")}
          <input
            type="checkbox"
            checked={share}
            onChange={(e) => setShare(e.target.checked)}
          />
        </label>
      )}
      {paired ? (
        <strong>{t ? "Telefon bağlı" : "Phone connected"}</strong>
      ) : code ? (
        <>
          <strong className="pairCode">{code}</strong>
          <p>
            {t
              ? "Kodu iki dakika içinde telefona gir."
              : "Enter this code on the phone within two minutes."}
          </p>
        </>
      ) : null}
      {failed && (
        <aside>
          {t ? "Yerel bağlantı açılamadı." : "Local connection unavailable."}
        </aside>
      )}
      <button
        className="primary"
        onClick={() => {
          if (paired || code) {
            close();
            return;
          }
          fail(false);
          void invoke<string>("bridge_open", {
            provider: share && mind ? mind.provider : "",
            model: share && mind ? mind.model : "",
          })
            .then(display)
            .catch(() => fail(true));
        }}
      >
        {paired || code
          ? t
            ? "Bağlantıyı kapat"
            : "Close bridge"
          : t
            ? "Eşleştirme kodu al"
            : "Get pairing code"}
      </button>
    </section>
  );
}
export function Mobile() {
  useTeam();
  const [tab, go] = useState(0),
    [ok, accept] = useState(localStorage.notice === "1"),
    [check, agree] = useState(false);
  const [t, turkish] = useState(
    (localStorage.locale ?? navigator.language).startsWith("tr"),
  );
  const [text, edit] = useState(""),
    [code, enter] = useState(""),
    [paired, pair] = useState(false),
    [listen, mic] = useState(false),
    [message, show] = useState(""),
    [role, choose] = useState<Role>(
      roles.find((id) => id === localStorage.role) ?? "nose",
    );
  const [panel, open] = useState("");
  const [scene, display] = useState(localStorage.hideScene !== "1");
  const [detail, describe] = useState("");
  const { ready } = useJobs();
  function pick(id: Role) {
    if (busy) return;
    if (id !== role) {
      remember([]);
      attach(false);
      edit("");
      describe("");
      localStorage.role = id;
      choose(id);
    }
    open("");
  }
  function device(op: string, body: string) {
    post("device", { op, body, lang });
  }
  const [chatAllowed, permit] = useState(false),
    [chat, toggle] = useState(false),
    [busy, wait] = useState(false),
    [files, attach] = useState(false);
  const [history, remember] = useState<string[]>([]);
  const thread = useRef<HTMLDivElement>(null);
  const follow = useFollow(
    thread,
    "",
    busy ? "thinking" : "idle",
    role + ":" + tab + ":" + history.length,
  );
  const guard = useRef<(() => boolean) | null>(null);
  async function send() {
    if (!paired) {
      navigate(2);
      return;
    }
    if (!chat) {
      // The bridge closes on oversized lines, so stop them here.
      if (bytes(text) > 512)
        show(
          t
            ? "Komut çok uzun. En fazla 512 bayt gönder."
            : "Command too long. Send up to 512 bytes.",
        );
      else post("preview", { text });
      return;
    }
    if (!chatAllowed || busy) return;
    wait(true);
    show("");
    try {
      const prompt = await context(role, files, text, history);
      if (bytes(JSON.stringify({ text: prompt })) > 2950) throw Error();
      remember((h) => [...h.slice(-10), text]);
      post("chat", { text: prompt });
      edit("");
    } catch {
      wait(false);
      show(
        t
          ? "Mesajı kısalt veya profil dosyalarını kontrol et."
          : "Shorten the message or check profile files.",
      );
    }
  }
  const [editing, editor] = useState(false),
    [still, reduce] = useState(localStorage.reduced === "1");
  const [read, enable] = useState(localStorage.read === "1"),
    [online, allow] = useState(false),
    level = useRef(0);
  const s = t ? tr : en,
    lang = t ? "tr" : "en";
  function speak(value: string) {
    post("say", { text: value, lang, online, role });
  }
  function choice() {
    return (
      <label className="setting">
        {t ? "Sesli yanıt" : "Speak replies"}
        <input
          type="checkbox"
          checked={read}
          onChange={(e) => {
            enable(e.target.checked);
            localStorage.read = e.target.checked ? "1" : "0";
          }}
        />
      </label>
    );
  }
  useEffect(() => {
    document.documentElement.lang = lang;
    localStorage.locale = lang;
    const receive = (e: Event) => {
      const d = (e as CustomEvent).detail;
      if (d.type === "level") {
        level.current = d.value;
        return;
      }
      if (d.type === "mic") {
        mic(d.value);
        return;
      }
      if (d.type === "text") {
        edit(d.value);
        show("");
        return;
      }
      if (d.type === "answer") {
        remember((h) => [...h, d.value]);
        wait(false);
        if (read && tab === 0 && chat) speak(d.value);
        return;
      }
      if (d.type === "model") {
        wait(false);
        show(t ? "Yerel modele erişilemedi." : "Local model unavailable.");
        // Hand the unanswered message back for another try.
        if (history.length % 2) edit(history.at(-1) ?? "");
        remember((h) => h.slice(0, h.length - (h.length % 2)));
        return;
      }
      if (d.type === "chatAllowed") {
        permit(d.value);
        return;
      }
      if (d.type === "paired") {
        remember([]);
        wait(false);
        permit(false);
        toggle(false);
        attach(false);
        pair(d.value);
        enter("");
        show("");
        return;
      }
      if (d.type === "preview") {
        const msg =
          d.value.verb +
          " · " +
          (d.value.decision === "deny"
            ? s.denied
            : d.value.decision === "confirm"
              ? s.confirm
              : s.allow);
        show(msg);
        if (read) speak(msg);
        return;
      }
      show(
        d.type === "deviceError"
          ? t
            ? "Uygulama bulunamadı."
            : "App unavailable."
          : d.type === "invalid"
            ? s.unknown
            : d.type === "network"
              ? t
                ? "PC bağlantısını ve kodu kontrol et."
                : "Check the PC connection and code."
              : t
                ? "Dil paketini, ses hizmetini ve izinleri kontrol et."
                : "Check language pack, speech service and permission.",
      );
    };
    window.addEventListener("nose", receive);
    return () => window.removeEventListener("nose", receive);
  });
  function navigate(i: number) {
    if (guard.current?.()) return;
    post("stop");
    mic(false);
    show("");
    editor(false);
    open("");
    go(i);
  }
  return (
    <main className="mobile" data-reduce={still}>
      <header>
        <Brand />
        <span className="fill" />
        {ok && !!ready.length && (
          <button
            className="dueNow"
            disabled={busy}
            onClick={() => {
              navigate(1);
              pick(ready[0].role as Role);
              open("agenda");
            }}
          >
            {ready.length} · {t ? "Zamanı geldi" : "Due"}
          </button>
        )}
        <button className="lang" onClick={() => turkish(!t)}>
          {s.lang}
        </button>
      </header>
      {!ok ? (
        <section className="notice">
          <h1>{s.before}</h1>
          <p>{s.notice}</p>
          <label>
            <input
              type="checkbox"
              checked={check}
              onChange={(e) => agree(e.target.checked)}
            />
            {s.opt}
          </label>
          {choice()}
          <button
            className="primary"
            disabled={!check}
            onClick={() => {
              localStorage.notice = "1";
              accept(true);
              navigate(1);
            }}
          >
            {s.start}
          </button>
        </section>
      ) : (
        <>
          {tab === 0 ? (
            <>
              <button className="deviceLink" onClick={() => navigate(2)}>
                <MonitorSmartphone size={17} />
                {paired
                  ? t
                    ? "Windows bağlı"
                    : "Windows connected"
                  : t
                    ? "Windows’a bağlan"
                    : "Connect Windows"}
              </button>
              {paired && chatAllowed && (
                <div className="row phoneTabs">
                  <button
                    className="small"
                    disabled={busy}
                    onClick={() => {
                      toggle(!chat);
                      show("");
                      edit("");
                    }}
                  >
                    {chat
                      ? t
                        ? "Önizlemeye dön"
                        : "Preview"
                      : t
                        ? "Nose ile yazış"
                        : "Chat with Nose"}
                  </button>
                  {chat && (
                    <label>
                      <input
                        type="checkbox"
                        checked={files}
                        onChange={(e) => attach(e.target.checked)}
                      />
                      {t ? "Profili PC ile paylaş" : "Share profile with PC"}
                    </label>
                  )}
                </div>
              )}
              {chat ? (
                <div
                  className="messages"
                  aria-live="polite"
                  ref={thread}
                  onScroll={follow}
                >
                  <div className="mobileName">{names[role]}</div>
                  <div className="bubble">
                    {t
                      ? "Bu oturumda mesajların PC'de seçili modele gider."
                      : "Messages go to the model chosen on your PC."}
                  </div>
                  {history.map((m, i) =>
                    i % 2 ? (
                      <div key={i} className="answer">
                        <div className="bubble">
                          <Rich text={m} />
                        </div>
                        <CopyReply text={m} tr={t} />
                      </div>
                    ) : (
                      <div key={i} className="bubble mine">
                        {m}
                      </div>
                    ),
                  )}
                  {busy && <div className="bubble">{s.think}</div>}
                </div>
              ) : (
                <section className="stage result">
                  <Orb
                    still={still}
                    level={level}
                    label={s.mic}
                    listen={listen}
                    onClick={() => {
                      show("");
                      post(listen ? "finish" : "listen", { lang, online });
                    }}
                  />
                  <strong>
                    {listen
                      ? s.listen
                      : t
                        ? "Seni dinlemeye hazırım"
                        : "Ready when you are"}
                  </strong>
                  <p>
                    {listen
                      ? t
                        ? "Bitirmek için dokun."
                        : "Tap to finish."
                      : t
                        ? "Konuşmak için mikrofona dokun."
                        : "Tap the mic to speak."}
                  </p>
                  <div className="examples">
                    {[s.samples[0], s.samples[1]].map((a) => (
                      <button key={a} onClick={() => edit(a)}>
                        {a}
                      </button>
                    ))}
                  </div>
                </section>
              )}
              <div className="composer">
                {chat && (
                  <button
                    className="small"
                    disabled={busy}
                    onClick={() =>
                      post(listen ? "finish" : "listen", { lang, online })
                    }
                  >
                    {listen ? s.cancel : s.mic}
                  </button>
                )}
                <textarea
                  rows={1}
                  placeholder={s.type}
                  aria-label={s.type}
                  maxLength={2500}
                  value={text}
                  onChange={(e) => edit(e.target.value)}
                />
                <button
                  className="submit"
                  disabled={!text.trim() || listen || busy}
                  onClick={send}
                  aria-label={s.send}
                >
                  <ArrowUp />
                </button>
              </div>
              <footer>
                <ShieldCheck size={15} />
                {chat
                  ? "Nose · " + names[role]
                  : t
                    ? "Yalnızca önizleme"
                    : "Preview only"}
                <span className="fill" />
                {online ? (t ? "Sistem sesi" : "System voice") : s.local}
              </footer>
            </>
          ) : tab === 1 ? (
            <section className={"page mobileNose theme-" + template(role)}>
              {editing ? (
                <Editor
                  role={role}
                  tr={t}
                  close={() => editor(false)}
                  guard={guard}
                />
              ) : panel ? (
                <>
                  <button className="small backTeam" onClick={() => open("")}>
                    <ChevronLeft size={16} />
                    {t ? "Geri" : "Back"}
                  </button>
                  {panel === "add" ? (
                    <AddBot tr={t} add={pick} />
                  ) : panel === "manage" ? (
                    <ManageBot
                      role={role}
                      tr={t}
                      close={() => open("")}
                      removed={() => pick("nose")}
                    />
                  ) : (
                    <Agenda role={role} tr={t} phone start={device} />
                  )}
                </>
              ) : (
                <>
                  <div className="noseHeader">
                    <h1>{names[role]}</h1>
                    <span className="fill" />
                    <button
                      className="icon toggleScene"
                      aria-label={t ? "Manzara" : "Scenery"}
                      aria-pressed={scene}
                      onClick={() => {
                        display(!scene);
                        localStorage.hideScene = scene ? "1" : "0";
                      }}
                    >
                      <Landscape size={19} />
                    </button>
                    <button
                      className="icon"
                      disabled={busy}
                      aria-label={t ? "Bot ekle" : "Add bot"}
                      onClick={() => open("add")}
                    >
                      <Plus size={22} />
                    </button>
                  </div>
                  {scene && (
                    <Habitat
                      role={role}
                      tr={t}
                      state={busy ? "thinking" : "idle"}
                    />
                  )}
                  <Faces tr={t} role={role} choose={pick} />
                  <div className="row">
                    <button className="small" onClick={() => editor(true)}>
                      {t ? "Karakter ve hafıza" : "Profile & memory"}
                    </button>
                    <button className="small" onClick={() => open("agenda")}>
                      <CalendarClock size={16} />
                      {t ? "Zamanla" : "Schedule"}
                    </button>
                    {role !== "nose" && (
                      <button
                        className="small"
                        disabled={busy}
                        onClick={() => open("manage")}
                      >
                        {t ? "Botu yönet" : "Manage bot"}
                      </button>
                    )}
                  </div>
                  {paired && chatAllowed && (
                    <button
                      className="primary"
                      disabled={busy}
                      onClick={() => {
                        navigate(0);
                        toggle(true);
                        edit("");
                      }}
                    >
                      {t ? "Mesaj yaz" : "Send message"}
                    </button>
                  )}
                  <div className="row">
                    {choice()}
                    <span className="fill" />
                    <button
                      className="small"
                      onClick={() =>
                        speak(
                          (t ? "Merhaba, benim adım " : "Hi, my name is ") +
                            names[role] +
                            ".",
                        )
                      }
                    >
                      {t ? "Sesi dene" : "Test voice"}
                    </button>
                  </div>
                  <strong>
                    {t ? "Bu telefonda aç" : "Open on this phone"}
                  </strong>
                  <input
                    className="field"
                    value={detail}
                    aria-label={t ? "Ayrıntı" : "Details"}
                    maxLength={512}
                    onChange={(e) => describe(e.target.value)}
                    placeholder={
                      t
                        ? "Yer, arama, metin veya etkinlik adı"
                        : "Place, query, text or event title"
                    }
                  />
                  <div className="commandList">
                    {commands.map((op, i) => (
                      <button
                        className="small"
                        key={op}
                        disabled={i >= 3 && !detail.trim()}
                        onClick={() => device(op, detail)}
                      >
                        {actions(t)[i]}
                      </button>
                    ))}
                  </div>
                </>
              )}
            </section>
          ) : tab === 2 ? (
            <section className="page">
              <h1>
                <Cable />
                Windows
              </h1>
              <p>
                {t
                  ? "USB ile bağlan. Bilgisayarda Nosedive’ın Cihazlar bölümünden kod al. Sadece gönderdiğin metin paylaşılır."
                  : "Connect via USB. Get your code in Devices on the PC. Only the text you submit is shared."}
              </p>
              {!paired && (
                <input
                  inputMode="numeric"
                  type="text"
                  className="field"
                  placeholder={t ? "8 haneli kod" : "8 digit code"}
                  aria-label={t ? "8 haneli kod" : "8 digit code"}
                  maxLength={8}
                  value={code}
                  onChange={(e) => enter(e.target.value)}
                />
              )}
              <button
                className="primary"
                disabled={!paired && !/^\d{8}$/.test(code)}
                onClick={() => post(paired ? "disconnect" : "pair", { code })}
              >
                {paired
                  ? t
                    ? "Bağlantıyı kes"
                    : "Disconnect"
                  : t
                    ? "Eşleştir"
                    : "Pair"}
              </button>
            </section>
          ) : (
            <section className="page">
              <h1>{t ? "Ses ayarları" : "Voice settings"}</h1>
              <label className="setting">
                {s.motion}
                <input
                  type="checkbox"
                  checked={still}
                  onChange={(e) => {
                    localStorage.reduced = e.target.checked ? "1" : "0";
                    reduce(e.target.checked);
                  }}
                />
              </label>
              {choice()}
              <label className="setting">
                {t
                  ? "Çevrimiçi sistem sesine izin ver"
                  : "Allow online system speech"}
                <input
                  type="checkbox"
                  checked={online}
                  onChange={(e) => allow(e.target.checked)}
                />
              </label>
              <p>
                {t
                  ? "Varsayılan olarak cihazdaki dil paketlerini kullanır. Çevrimiçi modda ses ve metin sistem sağlayıcısına gidebilir."
                  : "Uses device language packs by default. Online mode may send speech and text to the system provider."}
              </p>
            </section>
          )}
          {message && (
            <div className="mobileMessage" role="status">
              {message}
            </div>
          )}
          <Dock tr={t} phone tab={tab} go={navigate} />
        </>
      )}
    </main>
  );
}
