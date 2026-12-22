import { Component, type ReactNode } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./message.css";

/** The window has no system frame, so a blank page would also hide its close button. */
export class Boundary extends Component<
  { children: ReactNode },
  { reason: string }
> {
  state = { reason: "" };
  static getDerivedStateFromError(error: unknown) {
    return { reason: String(error).slice(0, 200) || "error" };
  }
  render() {
    if (!this.state.reason) return this.props.children;
    const tr = document.documentElement.lang === "tr";
    return (
      <div className="crash" role="alert">
        <h1>{tr ? "Ekran gösterilemedi" : "This screen stopped working"}</h1>
        <p>
          {tr
            ? "Kayıtlı ayarların ve hafıza dosyaların yerinde. Yeniden yükle ve kaldığın yerden devam et. Açık sohbetler silinir."
            : "Your saved settings and memory files are untouched. Reload to continue. Open chats will be cleared."}
        </p>
        <code>{this.state.reason}</code>
        <button className="primary" onClick={() => location.reload()}>
          {tr ? "Yeniden yükle" : "Reload"}
        </button>
        {isTauri() && (
          <button
            className="small"
            onClick={() => void getCurrentWindow().close()}
          >
            {tr ? "Kapat" : "Close"}
          </button>
        )}
      </div>
    );
  }
}
