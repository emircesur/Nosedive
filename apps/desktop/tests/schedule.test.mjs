import test from "node:test";
import assert from "node:assert/strict";
import { slots, due, advance, stamp } from "../src/schedule.ts";
test("due tasks keep bot identities and require explicit resolution", () => {
  const at = Date.parse("2026-12-10T10:00:00");
  const one = {
    role: "echo",
    title: "demo",
    id: "1",
    detail: "notes",
    action: "test",
    at,
    repeat: "once",
  };
  const two = { ...one, at: at + 60000, role: "poppy", id: "2" };
  const jobs = slots(JSON.stringify([two, one, {}]));
  assert.deepEqual(due(jobs, at), [one]);
  assert.deepEqual(due([advance(one, at), two], at), []);
  assert.deepEqual(due(jobs, two.at), [one, two]);
  assert.deepEqual(slots("bad"), []);
  for (const [repeat, expected] of [
    ["daily", "2026-12-13T10:00"],
    ["weekly", "2026-12-17T10:00"],
  ]) {
    const next = advance({ ...one, repeat }, Date.parse("2026-12-12T15:01:00"));
    assert.equal(stamp(new Date(next.at)), expected);
  }
});
