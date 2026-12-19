// Run with Electron from the pinned OpenDive checkout. Only synthetic pixels reach Ollama.
// Usage: electron open.cjs <opendive directory> <fixture_bridge> <port> <agent> [limit]
const { app } = require("electron");
process.on("uncaughtException", (error) => {
  console.error(error.stack);
  app.exit(1);
});
const { spawn } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const { createInterface } = require("node:readline");
const [root, binary, port, agent, count = "10"] = process.argv.slice(2);
const model = process.env.NOSEDIVE_BENCH_MODEL || "qwen3-vl:4b";
if (!["nosedive", "opendive"].includes(agent) || !/^\d+$/.test(port))
  throw Error("Invalid settings");
process.env.OPENDIVE_OLLAMA_PORT = port;
process.env.OPENDIVE_BENCH_LABELS = "0";
app.setPath(
  "userData",
  fs.mkdtempSync(path.join(require("node:os").tmpdir(), "nosedive-fixture-")),
);
const get = (f) => require(path.resolve(root, f));
let child;
let read;
if (agent === "nosedive") {
  child = spawn(path.resolve(binary), [model, port], {
    stdio: ["pipe", "pipe", "inherit"],
    windowsHide: true,
  });
  const lines = createInterface({ input: child.stdout, crlfDelay: Infinity })[
    Symbol.asyncIterator
  ]();
  read = async () => {
    const { value, done } = await lines.next();
    if (done) throw Error("Planner exited");
    return JSON.parse(value);
  };
  // Substitute the agent, leaving the renderer, validation and scoring unchanged.
  get("app/agent.js").createAgent = (_, __, ui) => {
    let closed = false;
    return {
      close() {
        closed = true;
      },
      async ask(goal) {
        try {
          let progress = "";
          ui.arm();
          ui.status("Thinking locally");
          for (let i = 0; i < 20 && !closed; i++) {
            const frame = await ui.frame();
            const jpeg = frame.split(",")[1];
            const hint = await ui.observe(frame);
            if (closed) return;
            child.stdin.write(
              JSON.stringify({ goal, progress: progress + "\n" + hint, jpeg }) +
                "\n",
            );
            const [next] = await read();
            if (closed) return;
            if (next.error) throw Error(next.error);
            if ("answer" in next) return ui.done(next.answer);
            const [x, y] = next.click;
            const result = await ui.act([{ action: "click", x, y }]);
            if (result.startsWith("No visible effect"))
              throw Error("Unconfirmed click");
            if (result.startsWith("List moved")) continue;
            progress +=
              "Completed action " + (i + 1) + " at " + x + "," + y + ".\n";
          }
          if (!closed) ui.error();
        } catch (err) {
          console.error(err.message);
          ui.error();
        }
      },
    };
  };
}
const { benchmark } = get("scripts/bench.js");
app
  .whenReady()
  .then(async () => {
    if (child && !(await read()).ready) throw Error("Adapter unavailable");
    const summary = await benchmark("ollama", model, null, Number(count));
    console.log(
      JSON.stringify({
        agent,
        model,
        passed: summary.passed,
        tasks: summary.total,
      }),
    );
  })
  .then(
    () => {
      child?.kill();
      app.exit(0);
    },
    (e) => {
      console.error(e.message);
      child?.kill();
      app.exit(1);
    },
  );
