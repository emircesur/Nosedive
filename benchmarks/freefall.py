"""Drive the unmodified Freefall client against the Nosedive Rust parser and gate."""
import argparse
import asyncio
import json
import random
import sys
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("checkout", type=Path)
parser.add_argument("bridge", type=Path)
parser.add_argument("out", type=Path)
parser.add_argument("--runs", type=int, default=20)
parser.add_argument("--scenario",action="append",default=[])
parser.add_argument("--no-resolution",action="store_true")
args = parser.parse_args()
sys.path[:0] = [str(args.checkout / folder) for folder in ("src", "scripts")]
from websockets.asyncio.server import serve
from freefall.providers.fake import FakeProvider
import bench_speed as bench

# Exactly the client-side timing configuration used by the release:0 reference.
args.endpoint = "release:0"
args.exec_ms, args.ax_ms, args.render_ms = 20, 100, 150
args.busy_screen, args.timeout = False, 30


async def compare():
    rng = random.Random(1)
    process = await asyncio.create_subprocess_exec(
        str(args.bridge.resolve()), stdin=asyncio.subprocess.PIPE,
        stdout=asyncio.subprocess.PIPE)
    assert json.loads(await process.stdout.readline())["ready"]

    async def rust(**request):
        process.stdin.write(json.dumps(request).encode() + b"\n")
        await process.stdin.drain()
        return json.loads(await process.stdout.readline())

    async def endpoint(ws):
        # The transport is local to the harness. It has no OS input connection.
        pcm = bytearray()
        frame, elements = None, None

        async def send(kind, **body):
            await ws.send(json.dumps(dict(type=kind, data=body)))

        async def until(wanted):
            nonlocal frame, elements
            while True:
                raw = await ws.recv()
                if isinstance(raw, bytes):
                    media, _, seq = bench.HEADER.unpack_from(raw)
                    payload = raw[bench.HEADER.size:]
                    if media == 2:
                        pcm.extend(payload)
                    elif media == 1:
                        frame = (seq, payload)
                    continue
                message = json.loads(raw)
                kind, data = message["type"], message["data"]
                if kind == "ax.elements" and "elements" in data:
                    elements = data["elements"]
                if kind == wanted:
                    return data

        create = await until("session.create")
        if create.get("input_backend") != "sim" or create.get("target_app") != "FixtureSim":
            return
        await send("session.created")
        await until("input.audio.end")
        if not pcm or not frame or not elements:
            await send("error", code="audio_empty")
            return
        await send("computer.label.updated", label="Thinking")
        transcript = await bench.BenchSTT(scenario.transcript, 0).transcribe(bytes(pcm), bench.RATE)
        confirmed = 0
        changed = 0

        async def dispatch(step):
            nonlocal confirmed, changed
            if "say" in step:
                await send("say", text=step["say"])
            if "line" not in step:
                return
            cmd = step["line"]
            if "#" in cmd and not any(f'#{e["n"]}' in cmd for e in elements):
                raise ValueError("stale reference")
            confirmed += 1
            if step["confirm"]:
                await send("confirm.request", confirm_id=confirmed)
                answer = await until("confirm.reply")
                if answer["confirm_id"] != confirmed or answer["approved"] is not True:
                    raise ValueError("not approved")
            entry = {"cmd_id":confirmed, "line":cmd}
            if cmd.startswith(("scroll ", "click ", "type #", "press #")):
                entry["target"] = cmd.split(" ")[1:3]
            await send("computer.commands", cmds=[entry])
            result = (await until("computer.command.results"))["results"][0]
            if not result["ok"] or result["cmd_id"] != confirmed:
                raise ValueError("missing acknowledgement")
            changed += 1

        async def fresh():
            nonlocal changed
            while changed:
                meta = await until("media.frame.meta")
                if meta["changed_rect"] and meta["seq"] == frame[0]:
                    changed -= 1

        # Send accessibility metadata only, never input field values.
        snapshot = [{k: v for k, v in el.items() if k in ("role", "n", "placeholder", "title", "secure")}
                    for el in elements]
        steps = await rust(start=transcript, elements=[] if args.no_resolution else snapshot)
        if steps:
            for step in steps:
                await dispatch(step)
        else:
            # Preserve the upstream provider's 7-character chunks and 10 ms cadence.
            turns = [s.strip("\n") + "\n" for s in scenario.script.split("\n---\n")]
            provider = FakeProvider(script=turns, delay_s=.010)
            for _ in turns:
                await fresh()
                async for delta in provider.stream([]):
                    for step in await rust(delta=str(delta)):
                        await dispatch(step)
        await fresh()
        await send("task.updated", title=transcript, state="done")

    try:
        with args.out.open("x", encoding="utf-8") as out:
            async with serve(endpoint, "127.0.0.1", 0, max_size=8<<20, origins=[None]) as server:
                port = server.sockets[0].getsockname()[1]
                for name, scenario in bench.SCENARIOS.items():
                    if args.scenario and name not in args.scenario:
                        continue
                    signal = bench.load_pcm(name)
                    end = bench.last_voiced_s(signal)
                    for i in range(1, args.runs+1):
                        rng.uniform(1, 1)
                        rng.uniform(1, 1)
                        row = await bench.one_run(port, scenario, bench.mix_noise(signal, rng), end, args, rng)
                        sample = {k:v for k,v in row.items() if k.endswith("_ms") or k == "ok"}
                        sample.update(scenario=name,run=i)
                        print(json.dumps(sample), file=out, flush=True)
                        print(name, i, row["ok"], row["action_ms"], flush=True)
                        await asyncio.sleep(.2)
    finally:
        process.stdin.close()
        await process.wait()


if __name__ == "__main__":
    asyncio.run(compare())
