import { erase, note } from "./profile";
import { bytes } from "./store.ts";
import { useState, useEffect } from "react";
import {
  CalendarClock,
  Check,
  UserMinus,
  ChevronLeft,
  Pencil,
  Play,
  Trash2,
} from "lucide-react";
import {
  Avatar,
  enlist,
  createBot,
  CustomFace,
  swatches,
  shapes,
  specialty,
  names,
  roles,
  lookOf,
  restyle,
  removeBot,
  dismiss,
  type Role,
} from "./characters";
import {
  slots,
  advance,
  due,
  stamp,
  type Job,
  type Repeat,
} from "./schedule.ts";
import "./team.css";

export function AddBot({
  tr: t,
  add,
}: {
  tr: boolean;
  add: (role: Role) => void;
}) {
  const [custom, show] = useState(false);
  function finish(id: Role) {
    enlist(id);
    add(id);
  }
  return (
    <>
      <div className="tabs createTabs">
        <button aria-pressed={!custom} onClick={() => show(false)}>
          {t ? "Hazır botlar" : "Built-in"}
        </button>
        <button aria-pressed={custom} onClick={() => show(true)}>
          {t ? "Kendin tasarla" : "Design your own"}
        </button>
      </div>
      {custom ? (
        <NewBot tr={t} add={finish} />
      ) : (
        <div className="pickTeam">
          {roles.slice(1, 6).map((id) => (
            <button key={id} onClick={() => finish(id)}>
              <Avatar role={id} />
              <strong>{names[id]}</strong>
              <small>{specialty(id, t)}</small>
            </button>
          ))}
        </div>
      )}
    </>
  );
}
/** Rename, restyle or remove the selected companion. Nose itself always stays. */
export function ManageBot({
  role,
  tr: t,
  close,
  removed,
}: {
  role: Role;
  tr: boolean;
  close: () => void;
  removed: (role: Role) => void;
}) {
  const custom = !!lookOf(role);
  const [ask, confirm] = useState(false),
    [busy, work] = useState(false),
    [fail, error] = useState(false);
  async function remove() {
    if (!custom) {
      removed(role);
      dismiss(role);
      return;
    }
    work(true);
    error(false);
    try {
      await removeBot(role, async (id) => {
        await erase(id);
        removed(id);
      });
      const rest = read().filter((j) => j.role !== role);
      localStorage.noseJobs = JSON.stringify(rest);
      window.dispatchEvent(new Event("jobs"));
    } catch {
      work(false);
      error(true);
    }
  }
  return (
    <div className="manage">
      {custom ? (
        <NewBot tr={t} edit={role} add={close} />
      ) : (
        <div className="noseHeader">
          <Avatar role={role} />
          <h1>{names[role]}</h1>
        </div>
      )}
      {fail && (
        <p role="alert">
          {t
            ? "Profil dosyaları silinemedi. Bot yerinde duruyor."
            : "Could not delete the profile files. The bot was kept."}
        </p>
      )}
      {ask ? (
        <div className="confirmBar" role="alert">
          <span>
            {custom
              ? t
                ? "Karakter, hafıza, kayıtlı görevler ve bu cihazdaki zamanlamalar kalıcı olarak silinir. VPS zamanlamaları kalır."
                : "Permanently deletes its profile, memory, saved tasks and schedules on this device. VPS schedules remain."
              : t
                ? "Listeden kalkar. Hafızası ve görevleri saklanır, + ile geri ekleyebilirsin."
                : "Hides it from your team. Memory and tasks are kept. Add it back with +."}
          </span>
          <button
            className="small"
            disabled={busy}
            onClick={() => confirm(false)}
          >
            {t ? "Vazgeç" : "Cancel"}
          </button>
          <button className="small danger" disabled={busy} onClick={remove}>
            {custom
              ? t
                ? "Kalıcı sil"
                : "Delete bot"
              : t
                ? "Ekipten çıkar"
                : "Remove from team"}
          </button>
        </div>
      ) : (
        <button className="small" onClick={() => confirm(true)}>
          {custom ? <Trash2 size={15} /> : <UserMinus size={15} />}
          {custom
            ? t
              ? "Botu sil…"
              : "Delete bot…"
            : t
              ? "Ekipten çıkar…"
              : "Remove from team…"}
        </button>
      )}
    </div>
  );
}
function NewBot({
  tr: t,
  add,
  edit,
}: {
  tr: boolean;
  add: (role: Role) => void;
  edit?: Role;
}) {
  const look = edit && lookOf(edit);
  const [name, rename] = useState(look?.name ?? ""),
    [shape, setShape] = useState(look?.shape ?? 6),
    [color, paint] = useState(look?.color ?? 6),
    [purpose, describe] = useState(""),
    [busy, saving] = useState(false),
    [fail, error] = useState(false);
  const size = bytes(purpose);
  const valid =
    !!name.trim() && (!!edit || !!purpose.trim()) && size <= 4096 && !busy;
  return (
    <form
      className="teamForm"
      onSubmit={async (e) => {
        e.preventDefault();
        if (!valid) return;
        saving(true);
        try {
          if (edit) {
            restyle(edit, { name, shape, color });
            add(edit);
            return;
          }
          add(
            await createBot(name, shape, color, async (id) => {
              await note(id, "heart.md", purpose.trim());
              await note(id, "memory.md");
            }),
          );
        } catch {
          saving(false);
          error(true);
        }
      }}
    >
      <h2>
        {edit
          ? t
            ? "İsim ve görünüm"
            : "Name and look"
          : t
            ? "Yeni Nose"
            : "New Nose"}
      </h2>
      <div className="mascot prototype" key={shape + "-" + color}>
        <CustomFace color={color} shape={shape} />
      </div>
      <div className="picks">
        {swatches.map((c, i) => (
          <button
            key={c}
            type="button"
            aria-label={(t ? "Renk " : "Color ") + (i + 1)}
            aria-pressed={color === i}
            onClick={() => paint(i)}
            style={{ backgroundColor: c }}
          />
        ))}
      </div>
      <div className="picks shapes">
        {shapes.map((d, i) => (
          <button
            key={d}
            type="button"
            aria-label={(t ? "Şekil " : "Shape ") + (i + 1)}
            aria-pressed={shape === i}
            onClick={() => setShape(i)}
          >
            <CustomFace shape={i} color={color} />
          </button>
        ))}
      </div>
      <label>
        {t ? "İsim" : "Name"}
        <input
          autoFocus={!edit}
          placeholder={t ? "Örn. Mavi" : "e.g. Blue"}
          maxLength={24}
          required
          value={name}
          onChange={(e) => rename(e.target.value)}
        />
      </label>
      {!edit && (
        <label>
          {t ? "Bu bot ne yapsın?" : "What should this bot do?"}
          <textarea
            required
            rows={3}
            value={purpose}
            onChange={(e) => describe(e.target.value)}
            placeholder={
              t
                ? "Örn. Her pazartesi toplantı notlarımı özetle. Önce kararları, sonra yapılacakları listele."
                : "Summarize meeting notes. List decisions first, then action items."
            }
          />
          {size > 4096 && <small role="alert">{size} / 4096 B</small>}
        </label>
      )}
      <p>
        {edit
          ? t
            ? "Bot kimliği, hafızası ve görevleri değişmez."
            : "The bot keeps its ID, memory and tasks."
          : t
            ? "Tanım bu cihazda heart.md’ye kaydedilir. Çalışma saatini Zamanlama’dan ayarla."
            : "Saved to heart.md on this device. Set run times separately in Schedule."}
      </p>
      {fail && (
        <p role="alert">
          {t ? "Bu cihaza kaydedilemedi." : "Could not save to this device."}
        </p>
      )}
      <button type="submit" disabled={!valid} className="primary">
        {edit
          ? t
            ? "Görünümü kaydet"
            : "Save look"
          : t
            ? "Botu oluştur"
            : "Create bot"}
      </button>
    </form>
  );
}
function read() {
  return slots(localStorage.noseJobs || "[]");
}
export function useJobs() {
  const [rows, load] = useState(read);
  const [now, time] = useState(Date.now);
  useEffect(() => {
    const tick = () => time(Date.now()),
      reload = () => load(read());
    const clock = setInterval(tick, 10000);
    window.addEventListener("focus", tick);
    window.addEventListener("jobs", reload);
    return () => {
      clearInterval(clock);
      window.removeEventListener("focus", tick);
      window.removeEventListener("jobs", reload);
    };
  }, []);
  return {
    rows,
    now,
    ready: due(rows, now).filter((x) => roles.includes(x.role as Role)),
  };
}
export const commands = [
  "wifi",
  "sound",
  "calendar",
  "maps",
  "web",
  "share",
  "event",
] as const;
export function actions(t: boolean) {
  return t
    ? [
        "Wi-Fi ayarları",
        "Ses ayarları",
        "Bugünün takvimi",
        "Haritada ara",
        "Web’de ara",
        "Metni paylaş",
        "Takvim etkinliği oluştur",
      ]
    : [
        "Wi-Fi settings",
        "Sound settings",
        "Today's calendar",
        "Search maps",
        "Search web",
        "Share text",
        "Create calendar event",
      ];
}
export function Agenda({
  role,
  tr: t,
  start,
  phone = false,
}: {
  role: Role;
  tr: boolean;
  start: (cmd: string, detail: string) => void;
  phone?: boolean;
}) {
  const { rows, now } = useJobs();
  const mine = rows
    .filter((j) => j.role === role)
    .sort((a, b) => Number(!!a.done) - Number(!!b.done) || a.at - b.at);
  const [editing, edit] = useState<Job | null>(null),
    [ask, remove] = useState(""),
    [fail, error] = useState(false);
  const [date, schedule] = useState("");
  const intervals: Record<Repeat, string> = t
    ? { once: "Bir kez", daily: "Her gün", weekly: "Her hafta" }
    : { once: "Once", daily: "Daily", weekly: "Weekly" };
  function begin(j?: Job) {
    const job = j ?? {
      id: crypto.randomUUID(),
      role,
      title: "",
      detail: "",
      action: phone ? "calendar" : "",
      at: Date.now() + 3600000,
      repeat: "once" as const,
    };
    edit({ ...job, done: false });
    schedule(stamp(new Date(job.at)));
    remove("");
  }
  function save(id: string, j?: Job) {
    const next = read().filter((x) => x.id !== id || x.role !== role);
    if (j) next.push(j);
    try {
      localStorage.noseJobs = JSON.stringify(next);
      window.dispatchEvent(new Event("jobs"));
      edit(null);
      remove("");
      error(false);
    } catch {
      error(true);
    }
  }
  return (
    <div className="agenda">
      <h2>
        {editing && (
          <button
            className="icon"
            aria-label={t ? "Geri" : "Back"}
            onClick={() => edit(null)}
          >
            <ChevronLeft />
          </button>
        )}
        {names[role]} · {t ? "Zamanlama" : "Schedule"}
      </h2>
      {fail && <p role="alert">{t ? "Kaydedilemedi" : "Could not save"}</p>}
      {editing ? (
        <form
          className="teamForm"
          onSubmit={(e) => {
            e.preventDefault();
            const at = new Date(date).getTime();
            if (Number.isFinite(at)) save(editing.id, { ...editing, at });
          }}
        >
          <label>
            {t ? "Görev adı" : "Task name"}
            <input
              maxLength={60}
              required
              value={editing.title}
              placeholder={t ? "Haftalık kontrol" : "Weekly review"}
              onChange={(e) => edit({ ...editing, title: e.target.value })}
            />
          </label>
          <label>
            {t ? "Ayrıntılar" : "Details"}
            <textarea
              maxLength={2000}
              rows={3}
              placeholder={
                t
                  ? "Amaç, koşullar ve beklenen sonuç"
                  : "Goal, conditions and expected outcome"
              }
              value={editing.detail}
              onChange={(e) => edit({ ...editing, detail: e.target.value })}
            />
          </label>
          <label>
            {phone ? "Android" : t ? "Windows adımları" : "Windows steps"}
            {phone ? (
              <select
                value={editing.action}
                onChange={(e) => edit({ ...editing, action: e.target.value })}
              >
                {commands.map((c, i) => (
                  <option key={c} value={c}>
                    {actions(t)[i]}
                  </option>
                ))}
              </select>
            ) : (
              <textarea
                rows={2}
                value={editing.action}
                required
                maxLength={512}
                placeholder={
                  t
                    ? "bas Ara > doğrula Sonuçlar | bas Yeni"
                    : "press Search > check Results | press New"
                }
                onChange={(e) => edit({ ...editing, action: e.target.value })}
              />
            )}
          </label>
          <div className="dateRow">
            <label>
              {t ? "Yerel saat" : "Local time"}
              <input
                type="datetime-local"
                required
                max="2099-12-31T23:59"
                value={date}
                onChange={(e) => schedule(e.target.value)}
              />
            </label>
            <label>
              {t ? "Tekrar" : "Repeat"}
              <select
                value={editing.repeat}
                onChange={(e) =>
                  edit({ ...editing, repeat: e.target.value as Repeat })
                }
              >
                {Object.entries(intervals).map(([v, k]) => (
                  <option key={v} value={v}>
                    {k}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <p>
            {t
              ? "Bu cihazda düz metin olarak kaydedilir. Süresi gelince uygulamada görünür. Çalıştırmak için onay gerekir."
              : "Saved locally as plain text. Appears in the app when due and requires review to run."}
          </p>
          <button
            className="primary"
            disabled={
              !editing.title.trim() ||
              !editing.action.trim() ||
              (!phone && bytes(editing.action) > 512)
            }
          >
            {t ? "Zamanlamayı kaydet" : "Save schedule"}
          </button>
        </form>
      ) : (
        <>
          <button className="primary newJob" onClick={() => begin()}>
            <CalendarClock size={17} />
            {t ? "Görev zamanla" : "Schedule a task"}
          </button>
          {!mine.length && (
            <p>
              {t
                ? "Bu cihazda planlanmış görevin yok."
                : "No tasks scheduled on this device."}
            </p>
          )}
          {mine.map((j) => (
            <article key={j.id}>
              <h3>{j.title}</h3>
              <small>
                {j.done
                  ? t
                    ? "Tamamlandı"
                    : "Done"
                  : j.at <= now
                    ? (t ? "Zamanı geldi · " : "Due · ") + intervals[j.repeat]
                    : intervals[j.repeat]}{" "}
                ·{" "}
                {new Date(j.at).toLocaleString(t ? "tr" : "en", {
                  dateStyle: "short",
                  timeStyle: "short",
                })}
              </small>
              <p>{j.detail}</p>
              <code>
                {phone
                  ? actions(t)[
                      commands.indexOf(j.action as (typeof commands)[number])
                    ]
                  : j.action}
              </code>
              <div className="jobButtons">
                {ask === j.id ? (
                  <>
                    <button className="small" onClick={() => remove("")}>
                      {t ? "Vazgeç" : "Cancel"}
                    </button>
                    <button className="small" onClick={() => save(j.id)}>
                      {t ? "Kalıcı sil" : "Delete task"}
                    </button>
                  </>
                ) : (
                  <>
                    {!j.done && (
                      <>
                        <button
                          className="small"
                          onClick={() => start(j.action, j.detail)}
                        >
                          <Play size={14} />
                          {t ? "İncele" : "Review"}
                        </button>
                        <button
                          className="small"
                          onClick={() => save(j.id, advance(j, now))}
                        >
                          <Check size={15} />
                          {j.repeat === "once"
                            ? t
                              ? "Bitti"
                              : "Done"
                            : t
                              ? "Sonraki"
                              : "Next"}
                        </button>
                      </>
                    )}
                    <button
                      className="icon"
                      aria-label={t ? "Düzenle" : "Edit"}
                      onClick={() => begin(j)}
                    >
                      <Pencil size={15} />
                    </button>
                    <button
                      className="icon"
                      aria-label={t ? "Sil" : "Delete"}
                      onClick={() => remove(j.id)}
                    >
                      <Trash2 size={15} />
                    </button>
                  </>
                )}
              </div>
            </article>
          ))}
        </>
      )}
    </div>
  );
}
