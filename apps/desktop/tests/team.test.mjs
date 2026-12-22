import test from "node:test";
import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { readFileSync } from "node:fs";
import ts from "typescript";

// Compile the one JSX module under test. Styles have no effect here.
registerHooks({
  resolve: (id, context, next) =>
    id.endsWith(".css")
      ? { url: "data:text/javascript,", shortCircuit: true }
      : next(id, context),
  load: (url, context, next) =>
    url.endsWith(".tsx")
      ? {
          format: "module",
          shortCircuit: true,
          source: ts.transpileModule(readFileSync(new URL(url), "utf8"), {
            compilerOptions: {
              jsx: ts.JsxEmit.ReactJSX,
              module: ts.ModuleKind.ESNext,
              target: ts.ScriptTarget.ES2022,
            },
          }).outputText,
        }
      : next(url, context),
});
class Storage {
  removeItem(key) {
    delete this[key];
  }
}
const good = {
  id: "bot-" + "a".repeat(32),
  name: "Mavi",
  shape: 1,
  color: 2,
  base: "pip",
};
globalThis.localStorage = Object.assign(new Storage(), {
  noseRoster: "dash,pip",
  noseTeam: JSON.stringify([null, { id: "bot-../x" }, 7, good]),
});
const c = await import("../src/characters.tsx");

test("one damaged row does not hide the remaining bots", () => {
  assert.deepEqual(c.team(), ["nose", "dash", "pip", good.id]);
});
test("restyling keeps the identity and removal is limited to one bot", async () => {
  c.restyle(good.id, { name: " Yeşil ", shape: 3, color: 4 });
  assert.equal(c.names[good.id], "Yeşil");
  assert.equal(JSON.parse(localStorage.noseTeam)[0].id, good.id);
  localStorage["recipes-" + good.id] = "[]";
  localStorage["recipes-dash"] = "[]";
  await assert.rejects(
    c.removeBot(good.id, async () => {
      throw Error("disk");
    }),
  );
  assert.ok(c.team().includes(good.id));
  await c.removeBot("dash", async () => assert.fail("built-in"));
  await c.removeBot(good.id, async () => {});
  assert.deepEqual(c.team(), ["nose", "dash", "pip"]);
  assert.equal(localStorage.noseTeam, "[]");
  assert.equal(localStorage["recipes-" + good.id], undefined);
  assert.equal(localStorage["recipes-dash"], "[]");
  c.dismiss("dash");
  assert.deepEqual(c.team(), ["nose", "pip"]);
});
