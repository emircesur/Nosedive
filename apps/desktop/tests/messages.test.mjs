import test from "node:test";
import assert from "node:assert/strict";
import { blocks, inline } from "../src/markdown.ts";
import { bytes, parsed, recipeList } from "../src/store.ts";
import { dictatedSteps, spoken } from "../src/logic.ts";

test("replies keep their text and never become markup", () => {
  assert.deepEqual(inline("a **b** `c*d*` *e* 2*3*4 snake_case"), [
    { kind: "text", text: "a " },
    { kind: "strong", text: "b" },
    { kind: "text", text: " " },
    { kind: "code", text: "c*d*" },
    { kind: "text", text: " " },
    { kind: "em", text: "e" },
    { kind: "text", text: " 2*3*4 snake_case" },
  ]);
  const html = "<img src=x onerror=alert(1)> [x](javascript:alert(1))";
  assert.deepEqual(blocks(html), [
    { kind: "p", spans: [{ kind: "text", text: html }] },
  ]);
});
test("lists, headings and code survive a partial stream", () => {
  const text = "## Plan\n1. One\n2. Two\n\n- Three\n```js\nif (a) {\n\n  b();";
  assert.deepEqual(
    blocks(text).map((b) => b.kind),
    ["h", "list", "list", "code"],
  );
  const [, first, second, code] = blocks(text);
  assert.ok(first.ordered && first.items.length === 2 && !second.ordered);
  assert.equal(code.text, "if (a) {\n\n  b();");
  assert.equal(blocks(text + "\n```\nEnd").at(-1).kind, "p");
  assert.equal(blocks("4. Four")[0].start, 4);
  assert.deepEqual(blocks(""), []);
  // Every prefix of a stream has to render.
  for (let i = 0; i <= text.length; i++) blocks(text.slice(0, i));
});
test("long unmatched markers finish quickly", () => {
  const start = performance.now();
  for (const mark of ["*", "**a ", "`", "```", "- "])
    blocks(mark.repeat(16384 / mark.length));
  assert.ok(performance.now() - start < 1500);
});
test("damaged settings fall back instead of throwing", () => {
  assert.deepEqual(recipeList("{bad"), []);
  assert.deepEqual(recipeList(undefined), []);
  assert.deepEqual(recipeList('{"a":1}'), []);
  assert.deepEqual(recipeList('["a",1,"a"," ","b"]'), ["a", "b"]);
  assert.equal(recipeList(JSON.stringify([..."abcdefghijkl"])).length, 10);
  assert.equal(parsed("null", 3), 3);
  assert.equal(bytes("şey"), 4);
});
test("noise is not treated as speech", () => {
  for (const s of ["", " ... ", "[BLANK_AUDIO]", "(müzik)", "*cough*"])
    assert.ok(!spoken(s), s);
  for (const s of ["Merhaba.", "42", "[noise] evet"]) assert.ok(spoken(s), s);
});
test("dictated steps become editable rule steps", () => {
  for (const [said, steps] of [
    ["Press Search, then press New.", "Press Search > press New"],
    ["Yaz Elif, sonra bas Ara.", "Yaz Elif > bas Ara"],
    ["yaz Elif ve sonra bas Kaydet", "yaz Elif > bas Kaydet"],
    ["bas Sonraki", "bas Sonraki"],
    ["type Athena", "type Athena"],
    ["", ""],
  ])
    assert.equal(dictatedSteps(said), steps);
});
