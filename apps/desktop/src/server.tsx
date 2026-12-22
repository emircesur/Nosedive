import { stamp } from "./schedule";
import { names } from "./characters";
import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { type Role, Avatar } from "./wave";

export function Server({
  tr,
  role,
  close,
}: {
  tr: boolean;
  role: Role;
  close: () => void;
}) {
  const [host, alias] = useState(""),
    [action, choose] = useState("status"),
    [confirm, ask] = useState(false),
    [busy, run] = useState(false),
    [response, show] = useState("");
  const [date, when] = useState(stamp(new Date(Date.now() + 3600000))),
    [period, repeat] = useState(0);
  const at = Math.floor(new Date(date).getTime() / 1000);
  const timing = action === "schedule";
  const frequency =
    period === 0
      ? tr
        ? "Bir kez"
        : "Once"
      : period === 86400
        ? tr
          ? "Her gün"
          : "Daily"
        : tr
          ? "Her hafta"
          : "Weekly";
  const operation =
    action === "cancel"
      ? tr
        ? "Rapor zamanlamasını sil"
        : "Remove schedule"
      : action === "inspect"
        ? tr
          ? "Zamanlamayı oku"
          : "Inspect schedule"
        : timing
          ? (tr ? "Disk raporunu zamanla" : "Schedule disk report") +
            " · " +
            frequency +
            " · " +
            date.replace("T", " ")
          : action === "report"
            ? tr
              ? "Disk raporunu VPS’e kaydet"
              : "Save disk report on VPS"
            : tr
              ? "Disk kullanımını oku"
              : "Read disk usage";
  async function start() {
    if (!confirm || busy) return;
    ask(false);
    run(true);
    try {
      const result = await invoke<{
        at: number;
        last: number;
        period: number;
        free: number;
        total: number;
      }>("vps_once", {
        host,
        role,
        action,
        at: timing ? at : null,
        period: timing ? period : null,
      });
      if (timing || action === "inspect" || action === "cancel") {
        const fmt = (time: number) =>
          time ? new Date(time * 1000).toLocaleString(tr ? "tr" : "en") : "—";
        if (
          typeof result.at !== "number" ||
          (timing && (result.at !== at || result.period !== period))
        )
          throw Error();
        show(
          (tr ? "Sonraki rapor · " : "Next report · ") +
            fmt(result.at) +
            (tr ? " · Son kayıt · " : " · Last run · ") +
            fmt(result.last),
        );
        return;
      }
      const size = (n: number) => (n / 1073741824).toFixed(1) + " GiB";
      show(
        (action === "report"
          ? tr
            ? "Rapor kaydedildi. "
            : "Report saved. "
          : "") +
          (tr ? "Boş alan " : "Free space ") +
          size(result.free) +
          " / " +
          size(result.total),
      );
    } catch {
      show(
        tr
          ? "Sonuç doğrulanamadı. Tekrar denemeden önce sunucuyu kontrol et."
          : "Result unknown. Check the server before retrying.",
      );
    } finally {
      run(false);
    }
  }
  return (
    <section className="page" key={role}>
      <div className="noseHeader">
        <Avatar role={role} />
        <h1 style={{ textTransform: "capitalize" }}>{names[role]} · VPS</h1>
        <span className="fill" />
        <button className="small" disabled={busy} onClick={close}>
          Android
        </button>
      </div>
      <p>
        {tr
          ? "Bilinen bir SSH sunucusu ve bu karakter için sunucu izni gerekir. Bot kimliği, işlem ve varsa zamanlama gönderilir."
          : "Requires a known SSH host and a grant for this character. Only the bot ID, action and optional schedule are sent."}
      </p>
      <code>{role}</code>
      <div className="row">
        <input
          className="field"
          placeholder={tr ? "SSH bağlantı adı" : "SSH host alias"}
          aria-label={tr ? "SSH bağlantı adı" : "SSH host alias"}
          autoComplete="off"
          spellCheck="false"
          value={host}
          disabled={confirm || busy}
          onChange={(e) => {
            alias(e.target.value);
            show("");
          }}
        />
      </div>
      <select
        aria-label={tr ? "Sunucu işlemi" : "Server action"}
        disabled={confirm || busy}
        value={action}
        onChange={(e) => {
          choose(e.target.value);
          show("");
        }}
      >
        <option value="status">
          {tr ? "Disk kullanımını oku" : "Read disk usage"}
        </option>
        <option value="report">
          {tr ? "Disk raporunu VPS’e kaydet" : "Save disk report on VPS"}
        </option>
        <option value="schedule">
          {tr ? "Rapor zamanla" : "Schedule report"}
        </option>
        <option value="inspect">
          {tr ? "Zamanlamayı oku" : "Inspect schedule"}
        </option>
        <option value="cancel">
          {tr ? "Zamanlamayı sil" : "Delete schedule"}
        </option>
      </select>
      {timing && (
        <>
          <div className="dateRow serverTiming">
            <input
              type="datetime-local"
              aria-label={tr ? "İlk çalıştırma" : "First run"}
              value={date}
              disabled={busy || confirm}
              onChange={(e) => {
                when(e.target.value);
                show("");
              }}
            />
            <select
              aria-label={tr ? "Tekrar" : "Repeat"}
              disabled={busy || confirm}
              value={period}
              onChange={(e) => {
                repeat(Number(e.target.value));
                show("");
              }}
            >
              <option value={0}>{tr ? "Bir kez" : "Once"}</option>
              <option value={86400}>{tr ? "Her gün" : "Daily"}</option>
              <option value={604800}>{tr ? "Her hafta" : "Weekly"}</option>
            </select>
          </div>
          <p>
            {tr
              ? "İlk çalıştırma yerel saatle. Varsa bu botun önceki rapor zamanlaması değişir. Sunucuda --tick ve report + schedule izinleri gerekir."
              : "Local start time. Replaces this bot’s previous schedule. Requires --tick, report and schedule grants on the server."}
          </p>
        </>
      )}
      {confirm ? (
        <>
          <strong>
            {host} · {operation}
          </strong>
          <div className="row">
            <button className="small" onClick={() => ask(false)}>
              {tr ? "Vazgeç" : "Cancel"}
            </button>
            <button className="primary" onClick={start}>
              {timing
                ? tr
                  ? "Zamanlamayı onayla"
                  : "Approve schedule"
                : tr
                  ? "Bir kez izin ver"
                  : "Allow once"}
            </button>
          </div>
        </>
      ) : (
        <button
          className="primary"
          disabled={
            busy ||
            (timing && !(at > Date.now() / 1000)) ||
            !/^[a-zA-Z0-9][a-zA-Z0-9_.-]{0,63}$/.test(host)
          }
          onClick={() => {
            ask(true);
            show("");
          }}
        >
          {busy
            ? tr
              ? "Bağlanıyor…"
              : "Connecting…"
            : tr
              ? "İşlemi incele"
              : "Review action"}
        </button>
      )}
      <p role="status">{response}</p>
    </section>
  );
}
