import { memo, useEffect, useRef, useState, type RefObject } from "react";
import { Check, Copy, RotateCcw } from "lucide-react";
import { blocks, type Span } from "./markdown.ts";
import "./message.css";

function Spans({ spans }: { spans: Span[] }) {
  return spans.map(({ kind, text }, i) =>
    kind === "strong" ? (
      <strong key={i}>{text}</strong>
    ) : kind === "em" ? (
      <em key={i}>{text}</em>
    ) : kind === "code" ? (
      <code key={i}>{text}</code>
    ) : (
      text
    ),
  );
}
export const Rich = memo(function Rich({ text }: { text: string }) {
  return (
    <section className="rich">
      {blocks(text).map((b, i) => {
        if (b.kind === "code")
          return (
            <pre key={i} tabIndex={0}>
              <code>{b.text}</code>
            </pre>
          );
        if (b.kind === "list") {
          const items = b.items.map((spans, n) => (
            <li key={n}>
              <Spans spans={spans} />
            </li>
          ));
          return b.ordered ? (
            <ol key={i} start={b.start}>
              {items}
            </ol>
          ) : (
            <ul key={i}>{items}</ul>
          );
        }
        return (
          <p key={i} className={b.kind === "h" ? "heading" : undefined}>
            <Spans spans={b.spans} />
          </p>
        );
      })}
    </section>
  );
});
export function CopyReply({ text, tr }: { text: string; tr: boolean }) {
  const [state, set] = useState<"" | "done" | "failed">("");
  useEffect(() => {
    if (!state) return;
    const id = setTimeout(() => set(""), 1600);
    return () => clearTimeout(id);
  }, [state]);
  const label =
    state === "done"
      ? tr
        ? "Kopyalandı"
        : "Copied"
      : state === "failed"
        ? tr
          ? "Kopyalanamadı"
          : "Could not copy"
        : tr
          ? "Yanıtı kopyala"
          : "Copy reply";
  return (
    <button
      className="icon copyReply"
      data-state={state}
      title={label}
      aria-label={label}
      onClick={() =>
        navigator.clipboard.writeText(text).then(
          () => set("done"),
          () => set("failed"),
        )
      }
    >
      {state === "done" ? <Check size={14} /> : <Copy size={14} />}
    </button>
  );
}
export function Retry({ tr, onClick }: { tr: boolean; onClick: () => void }) {
  return (
    <button className="small retry" onClick={onClick}>
      <RotateCcw size={14} />
      {tr ? "Yeniden dene" : "Retry"}
    </button>
  );
}
/** Follow a streaming reply unless the reader has scrolled up. */
export function useFollow(
  box: RefObject<HTMLElement | null>,
  streamed: string,
  state: string,
  thread: string,
) {
  const pinned = useRef(true);
  useEffect(() => {
    pinned.current = true;
  }, [thread]);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    if (state === "thinking" && !streamed) pinned.current = true;
    if (pinned.current) el.scrollTop = el.scrollHeight;
  }, [box, streamed, state, thread]);
  return () => {
    const el = box.current;
    if (el)
      pinned.current = el.scrollHeight - el.scrollTop - el.clientHeight < 48;
  };
}
