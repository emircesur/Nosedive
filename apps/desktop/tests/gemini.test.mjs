import assert from "node:assert/strict";
import test from "node:test";
import { news, operator } from "../src/gemini.ts";

test("server messages are read and damaged parts are left out", () => {
  const empty = news(JSON.stringify({ setupComplete: {} }));
  assert.equal(empty.ready, true);
  assert.deepEqual([empty.heard, empty.audio, empty.requests], ["", [], []]);
  const n = news(
    JSON.stringify({
      serverContent: {
        inputTranscription: { text: "Ara" },
        outputTranscription: { text: "Tamam" },
        interrupted: true,
        turnComplete: true,
        modelTurn: {
          parts: [
            { inlineData: { mimeType: "audio/pcm;rate=24000", data: "AAA=" } },
            { inlineData: { mimeType: "image/png", data: "AAA=" } },
            { text: "x" },
          ],
        },
      },
      toolCall: {
        functionCalls: [
          { id: "1", name: "act", args: { request: "aşağı in" } },
          { id: "2", name: "act" },
          { name: "act", args: {} },
        ],
      },
      toolCallCancellation: { ids: ["1", 2] },
    }),
  );
  assert.deepEqual(
    [n.heard, n.said, n.interrupted, n.over, n.audio, n.dropped],
    ["Ara", "Tamam", true, true, ["AAA="], ["1"]],
  );
  assert.deepEqual(n.requests, [
    { id: "1", name: "act", args: { request: "aşağı in" } },
    { id: "2", name: "act", args: {} },
  ]);
  assert.equal(news('{"goAway":{"timeLeft":"9s"}}').leaving, true);
  assert.throws(() => news('{"error":{"message":"no"}}'));
  assert.throws(() => news("null"));
});
test("the voice has no way to give permission", () => {
  for (const lang of ["tr", "en"]) {
    const { system, tools } = operator(lang);
    assert.deepEqual(
      tools.map((t) => t.name),
      ["act", "cancel"],
    );
    assert.match(system, /cannot give permission/);
  }
});
