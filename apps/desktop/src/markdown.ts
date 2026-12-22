/** A small, inert subset for model replies. No HTML, images or clickable links. */
export type Span = { kind: "text" | "strong" | "em" | "code"; text: string };
export type Block =
  | { kind: "p" | "h"; spans: Span[] }
  | { kind: "code"; text: string }
  | { kind: "list"; ordered: boolean; start: number; items: Span[][] };

export function inline(text: string): Span[] {
  const out: Span[] = [];
  const mark =
    /`([^`\n]+)`|\*\*(?=\S)([^\n]*?\S)\*\*|(?<![\p{L}\p{N}*])\*(?=[^\s*])([^*\n]*?[^\s*])\*(?![\p{L}\p{N}*])/gu;
  let last = 0;
  for (const m of text.matchAll(mark)) {
    if (m.index > last)
      out.push({ kind: "text", text: text.slice(last, m.index) });
    out.push(
      m[1] !== undefined
        ? { kind: "code", text: m[1] }
        : m[2] !== undefined
          ? { kind: "strong", text: m[2] }
          : { kind: "em", text: m[3] },
    );
    last = m.index + m[0].length;
  }
  if (last < text.length) out.push({ kind: "text", text: text.slice(last) });
  return out;
}

export function blocks(source: string): Block[] {
  const out: Block[] = [];
  let lines: string[] = [];
  const flush = () => {
    if (lines.length)
      out.push({ kind: "p", spans: inline(lines.join("\n").trim()) });
    lines = [];
  };
  const rows = source.replace(/\r\n?/g, "\n").split("\n");
  for (let i = 0; i < rows.length; i++) {
    const row = rows[i];
    const fence = /^\s{0,3}(`{3,}|~{3,})[^`]*$/.exec(row);
    if (fence) {
      flush();
      const body: string[] = [];
      // An open fence is normal while a reply is still streaming.
      for (i++; i < rows.length; i++) {
        const end = rows[i].trim();
        if (end.startsWith(fence[1]) && !end.replaceAll(fence[1][0], "").length)
          break;
        body.push(rows[i]);
      }
      out.push({ kind: "code", text: body.join("\n") });
      continue;
    }
    const head = /^#{1,6}\s+(.+?)\s*#*$/.exec(row);
    if (head) {
      flush();
      out.push({ kind: "h", spans: inline(head[1]) });
      continue;
    }
    const item = /^\s*(?:[-*+]|(\d{1,4})[.)])\s+(.+)$/.exec(row);
    if (item) {
      flush();
      const ordered = item[1] !== undefined;
      const previous = out.at(-1);
      if (previous?.kind === "list" && previous.ordered === ordered)
        previous.items.push(inline(item[2]));
      else
        out.push({
          kind: "list",
          ordered,
          start: ordered ? Number(item[1]) : 1,
          items: [inline(item[2])],
        });
      continue;
    }
    if (!row.trim()) flush();
    else lines.push(row);
  }
  flush();
  return out;
}
