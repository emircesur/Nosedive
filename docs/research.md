# Source review · 2026-12-18

The links pin the code inspected. This is a design comparison, not a performance ranking.

| Capability | Freefall [67d3757](https://github.com/walidboulanouar/freefall/tree/67d3757) | OpenDive [da283ed](https://github.com/elreco/opendive/tree/da283ed) | Nosedive decision |
|---|---|---|---|
| Input | English and Spanish shortcuts before planning, recent scroll context | Bar with transcript preview, voice and simulation | Start with English and Turkish. Expire repeats. |
| Planning | Newline commands, element table and normalized coordinate grid | Step review and streamed responses | Use typed commands. Never treat incomplete bytes as an action. |
| Capture | Change gate and screen frames | Native bridge with explicit buffer ownership | Bound the frame queue and keep pixels out of logs. |
| Control | Background, Drive, Guide, dry-run | Local and background windows, review | A missing background backend must fail closed. |
| Risk | Hard rules before model scoring, target-name floor | Action review and simulated runs | Explicit consent independent of the model. No timeout approval. |
| Continuity | Notes, tasks and Live tools | Activity, workflows, cost | Log timing and categories separately from content. |
| Measurement | Synthetic speech path, seeded delays and six clocks | Synthetic workspaces and fresh result codes | Compare equal timing boundaries. Require verified final state. |

[Freefall parser](https://github.com/walidboulanouar/freefall/blob/67d3757/src/freefall/commands.py) buffers until LF and flushes its tail. Its [shortcut matcher](https://github.com/walidboulanouar/freefall/blob/67d3757/src/freefall/instant.py) limits repeat to scrolling and separates browser shortcuts. The [gate](https://github.com/walidboulanouar/freefall/blob/67d3757/src/freefall/safety/gate.py) checks the real target even after model scoring. Never infer authorization from a planner's words.

The [OpenDive bridge](https://github.com/elreco/opendive/blob/da283ed/app/screen-capture.js) frees native buffers after copying them for Electron. In Rust ownership can move with a bounded frame. Its [benchmark](https://github.com/elreco/opendive/blob/da283ed/scripts/bench.js) checks a fresh code, validates clicks and also supports delayed or moving controls. [OpenSky headless review](https://github.com/saadkamal/opensky/blob/4c1b65e/app/headless/approve.js) isolates approval from stdin. A piped prompt must never approve itself.

The [Skydive announcement](https://openai.com/index/meet-skydive/) and [launch notes](https://community.openai.com/t/meet-skydive-use-your-computer-at-the-speed-of-thought/1431315) describe voice/text switching, annotation and mouse or double-Escape takeover on macOS. Treat handover as an execution invariant.

## Nodes and mobile

| Source | Interface and consequence |
|---|---|
| [Hermes](https://github.com/NousResearch/hermes-agent/blob/2263993/gateway/platforms/api_server.py) | POST /v1/chat/completions and X-Hermes-Session-Id. Keep session IDs isolated per agent. |
| [pi](https://github.com/earendil-works/pi/blob/ae91c7e/packages/coding-agent/src/modes/rpc/rpc-mode.ts) | RPC uses JSON lines. Prompt acceptance is separate from completion. Correlate events and support abort. |
| [OpenDots](https://github.com/CopilotKit/OpenDots/tree/2f2884d) and [OpenBot](https://github.com/CopilotKit/OpenBot/tree/70794a9) | OpenDots moved into OpenBot. Separate the desktop UI from privileged computer lifecycle and audit ownership transfers. |
| [Hermes Android](https://github.com/raulvidis/hermes-android/tree/455eea5) | SensitiveText checks isPassword. Classify before accessing node values. |
| [mobile-use](https://github.com/minitap-ai/mobile-use/blob/2a5d3fd/minitap/mobile_use/clients/ui_automator_client.py) | XML dumps provide a fallback tree. Refresh just before input to avoid stale bounds. |
| [DroidPath](https://github.com/V0val0x/DroidPath/tree/63b5c36) | UiAutomationHost keeps a persistent connection with bounded retries and idempotent disconnect. |
| [scrcpy](https://github.com/Genymobile/scrcpy/blob/3d624f8/app/src/control_msg.c) | Touch messages carry display dimensions and big-endian coordinates. Pin client and server together. No server bundled. |

## Benchmark boundary

[Freefall's offline harness](https://github.com/walidboulanouar/freefall/blob/67d3757/scripts/bench_speed.py) measures from the last voiced PCM chunk, and the [published release run](https://github.com/walidboulanouar/freefall/blob/67d3757/BENCHMARKS.md) includes negative endpoints. Compare action minus endpoint per sample. A serial 20 ms application acknowledgement precludes a 6 ms release-to-ack median. Report framework work and elapsed time independently. Model tests require the same model and device, successful outcomes and raw samples.
