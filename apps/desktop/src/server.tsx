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
  const operation =
    action === "report"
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
      const result = await invoke<{ free: number; total: number }>("vps_once", {
        host,
        role,
        action,
      });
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
        <h1 style={{ textTransform: "capitalize" }}>{role} · VPS</h1>
        <span className="fill" />
        <button className="small" disabled={busy} onClick={close}>
          Android
        </button>
      </div>
      <p>
        {tr
          ? "Bilinen bir SSH sunucusu ve bu karakter için sunucu izni gerekir. Yalnızca profil adı ve seçilen işlem gönderilir."
          : "Requires a known SSH host and a grant for this character. Only the profile name and selected action are sent."}
      </p>
      <div className="row">
        <input
          className="field"
          placeholder={tr ? "SSH bağlantı adı" : "SSH host alias"}
          value={host}
          disabled={confirm || busy}
          onChange={(e) => {
            alias(e.target.value);
            show("");
          }}
        />
      </div>
      <select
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
      </select>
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
              {tr ? "Bir kez izin ver" : "Allow once"}
            </button>
          </div>
        </>
      ) : (
        <button
          className="primary"
          disabled={busy || !/^[a-zA-Z0-9][a-zA-Z0-9_.-]{0,63}$/.test(host)}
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
