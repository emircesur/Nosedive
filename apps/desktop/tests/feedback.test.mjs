import test from "node:test";
import assert from "node:assert/strict";
import { doubleEscape, samples16, speechAllowed, tick } from "../src/logic.ts";

test("two distinct escapes within one second cancel", () => {
  assert.ok(!doubleEscape(-1, 30));
  assert.ok(doubleEscape(15, 1015));
  assert.ok(!doubleEscape(15, 1016));
});
test("native amplitude and duration stay bounded", () => {
  assert.throws(() => samples16(new Float32Array(10)));
  assert.throws(() => samples16(new Float32Array(480001)));
  assert.equal(samples16(new Float32Array(2000).fill(1.5))[0], 32767);
});
test("consent never sends a transcript to the cloud", () => {
  assert.ok(!speechAllowed("chat", true));
  assert.ok(!speechAllowed("dry", false));
  assert.ok(speechAllowed("guide", true));
});
test("feedback starts at rest and settles to a small motion", () => {
  assert.equal(tick(0), 0);
  assert.ok(tick(0.06) > 4);
  assert.ok(Math.abs(tick(2)) <= 1.51);
});
