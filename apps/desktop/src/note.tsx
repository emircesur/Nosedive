import { useEffect, useRef, useState } from "react";
import { X } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Rich } from "./message";
import "./note.css";

/** The page of the small card on the screen. It asks for its text and reports its height. */
export function NoteCard() {
  const [note, set] = useState<{ text: string; tr: boolean } | null>(null);
  const card = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const load = () =>
      void invoke<{ text: string; tr: boolean }>("note_text")
        .then((n) => n?.text && set(n))
        .catch(() => {});
    (window as { __note?: () => void }).__note = load;
    load();
  }, []);
  useEffect(() => {
    const el = card.current;
    if (!el || !note) return;
    el.scrollTop = 0;
    // The margin leaves room for the round button and the shadow.
    void invoke("note_fit", { height: el.scrollHeight + 28 }).catch(() => {});
  }, [note]);
  if (!note) return null;
  return (
    <div className="notePage">
      <div className="noteCard" ref={card} data-tauri-drag-region>
        <Rich text={note.text} />
      </div>
      <button
        className="noteClose"
        aria-label={note.tr ? "Notu kapat" : "Close note"}
        title={note.tr ? "Kapat" : "Close"}
        onClick={() => void invoke("note_close").catch(() => {})}
      >
        <X size={15} strokeWidth={2.5} />
      </button>
    </div>
  );
}
