import test from "node:test";
import assert from "node:assert/strict";
import {
  Listener,
  clock,
  deeds,
  echoed,
  liveDefaults,
  liveSetup,
  phantom,
  stopWord,
} from "../src/listen.ts";

const frame = new Int16Array(512).fill(7);
function feed(ear, levels, over = false) {
  return levels.flatMap((level) => ear.push(frame, level, over) ?? []);
}
const many = (n, level) => Array(n).fill(level);

test("a sentence starts early and ends after a short pause", () => {
  const ear = new Listener();
  assert.deepEqual(feed(ear, many(40, 0.01)), []);
  const events = feed(ear, [...many(20, 0.4), ...many(16, 0.01)]);
  assert.deepEqual(
    events.map((e) => e.kind),
    ["start", "sentence"],
  );
  // Speech, the pause and a short lead-in, so the first syllable is not cut.
  const frames = events[1].samples.length / 512;
  assert.ok(frames >= 36 && frames <= 46, String(frames));
  assert.ok(!ear.talking);
});
test("clicks do not start a sentence and long speech is split", () => {
  const ear = new Listener();
  assert.deepEqual(feed(ear, [0.5, 0.5, ...many(10, 0.01), 0.5, 0.01]), []);
  ear.reset();
  const kinds = feed(ear, many(1700, 0.4)).map((e) => e.kind);
  assert.deepEqual(kinds, ["start", "sentence", "start", "sentence", "start"]);
});
test("its own voice needs to be louder to interrupt", () => {
  const ear = new Listener();
  assert.deepEqual(feed(ear, many(30, 0.15), true), []);
  assert.equal(feed(ear, many(8, 0.4), true)[0].kind, "start");
});
test("stop words are whole sentences in any case", () => {
  for (const s of ["Dur!", "DUR", "dur, dur", "Stop.", "Dinlemeyi bırak"])
    assert.ok(stopWord(s), s);
  for (const s of ["durum", "dur yaz", "don't stop", ""])
    assert.ok(!stopWord(s), s);
});
test("subtitles for silence and its own echo are dropped", () => {
  assert.ok(phantom("Altyazı M.K."));
  assert.ok(phantom("Thanks for watching!"));
  assert.ok(!phantom("Altyazıyı aç"));
  assert.ok(echoed("Kaydet düğmesine bas", "İstersen kaydet düğmesine bas."));
  assert.ok(!echoed("Kaydet", "Kaydetmek ister misin?"));
  assert.ok(!echoed("in", "aşağı in"));
});
test("live settings start careful and never run risky steps unasked", () => {
  assert.deepEqual(liveSetup(null), liveDefaults);
  assert.deepEqual(liveSetup([1]), liveDefaults);
  const s = liveSetup({
    high: "now",
    low: "sudo",
    seconds: 0,
    together: "yes",
    medium: "now",
    history: true,
  });
  assert.equal(s.high, "ask");
  assert.equal(s.low, "now");
  assert.equal(s.seconds, 2);
  assert.equal(s.together, false);
  assert.equal(s.medium, "now");
  assert.equal(s.history, true);
});
test("history survives damaged entries and stays short", () => {
  const ok = { time: 1, heard: "a", did: "b", result: "c" };
  assert.deepEqual(deeds([ok, null, { time: "x" }, 4]), [ok]);
  assert.deepEqual(deeds("no"), []);
  assert.equal(deeds(Array(900).fill(ok)).length, 300);
  assert.equal(clock(65000), "1:05");
  assert.equal(clock(3725000), "1:02:05");
});
