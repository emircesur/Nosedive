# Connections and preview plans

Read the [risk notice](../DISCLAIMER.md) first. Use an account you control and check your plan, region, processing terms and budget. Preview mode prevents desktop input. Cloud requests can still cost money. The default local mode requires no account.

## Desktop model access

Open **Connections** in the title bar. Choose an account or enter one API key. A key replaces the previous API key in memory. To keep it, see [saved keys](#saved-keys). The format check is local. The first submitted request tests actual access. **Forget key** clears it. Cloud text chat can include up to four recent messages for the selected character, route and model. The composer is cleared when crossing between local and cloud modes. The selected service and model appear on the command bar.

Live mode, tasks, research, local calls and phone chat use the same choice. In live mode the service receives what you say, control names, the text of researched pages and, for models that take pictures, [the window in front](windows-control.md#looking-at-the-screen). Every step is one request, so a long task costs more than a chat message. If the service refuses or fails, Nosedive says so and does not switch to another one.

| Choice | How to connect | Where requests go |
|---|---|---|
| ChatGPT | Continue in the system browser with an eligible account. Select a model from the returned list. | [Open-source client sign-in](https://developers.openai.com/siwc/token-sharing-open-source/sign-in) and the [Responses API](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference) |
| Claude API | Enter your own Anthropic Console API key and a supported model. | [Messages API](https://platform.claude.com/docs/en/build-with-claude/working-with-messages) at api.anthropic.com |
| DeepSeek API | Enter a DeepSeek key. The default is `deepseek-flash` with thinking disabled. | [Chat completions](https://api-docs.deepseek.com/) at api.deepseek.com |
| Gemini API | Enter a Google API key. The default is `gemini-flash-latest`, a name Google points at its current Flash model. | [OpenAI-compatible endpoint](https://ai.google.dev/gemini-api/docs/openai) at generativelanguage.googleapis.com |
| MiMo API | Use an `sk-` pay-as-you-go key. | [Standard endpoint](https://mimo.mi.com/docs/tokenplan/integration) at api.xiaomimimo.com |
| MiMo Token Plan | Match your [plan page](https://mimo.mi.com/docs/en-US/tokenplan/Token%20Plan/quick-access) with AMS (Europe), SGP (Singapore) or CN (China). Use an individual `tp-` or team `ttp-` key. | token-plan-ams, token-plan-sgp or token-plan-cn under xiaomimimo.com |

After you connect a key, Nosedive asks the service which models it offers. The list says which ones take pictures. You can also type another name, and change the model without entering the key again. Availability depends on the account. A Token Plan request never falls back to metered billing. No account is bundled. Sign-in tokens expire and are dropped on quit. To switch ChatGPT identities, sign out and select **Use another account**. Sign-out clears the local session only. Revoke access separately at the provider.

### Saved keys

Keys are gone when you close the app, unless you tick **Keep the key on this computer**. Nosedive then writes them to a file named `.env` in its data folder, `%LOCALAPPDATA%\dev.nosedive.desktop`, and connects by itself at the next start. **Open the .env file** shows it, so you can also paste keys there yourself, one per line:

```ini
GEMINI_API_KEY=your-key
OPENAI_API_KEY=your-key
```

| Name | Used for |
|---|---|
| `ANTHROPIC_API_KEY` | Claude |
| `DEEPSEEK_API_KEY` | DeepSeek |
| `GEMINI_API_KEY` or `GOOGLE_API_KEY` | Gemini, Gemini Live and Gemini dictation |
| `MIMO_API_KEY`, `MIMO_PLAN_AMS_KEY`, `MIMO_PLAN_SGP_KEY`, `MIMO_PLAN_CN_KEY` | MiMo and its Token Plan regions |
| `OPENAI_API_KEY` | OpenAI dictation, reading aloud and calls |

Environment variables with these names work too. The file wins when both exist. **The file is plain text.** Every program you run can read it, as with any `.env` file, so do not share or sync it and use keys with a spending limit.

The optional **Preview plan** switch adds a synthetic scene and command syntax to the text request. The model proposes up to eight commands. The local parser and review gate return a redacted list of verbs and decisions. This path shares the compact MCP plan evaluator and does not connect to an external MCP server. Free-form replies stay plain text. Stop discards pending results. A request already sent may complete and be billed.

## Local Ollama

Configure a trusted Ollama server on 127.0.0.1:11434 with a local model already installed. For offline use, set [OLLAMA_NO_CLOUD=1](https://docs.ollama.com/faq) on the server before starting it. Open **Connections → Ollama → Find installed models**, choose one and click **Use model**. Nosedive checks the installed list and model details before sending text. It excludes known remote models, requests streaming replies and validates optional preview plans locally. No auto-download, API key or cloud fallback is used. Only run local services you trust. A third-party process could impersonate the local service.

Selecting **Use model** starts an empty local chat request to [preload the model](https://docs.ollama.com/faq) while you type. This uses memory and may use the GPU. Server settings determine how long the model stays loaded. Listing models alone does not preload them.

For the optional integration test, provide an isolated local server on port 17856 with `qwen3-vl:2b-instruct` and cloud disabled. Run `cargo test --release --locked --manifest-path apps/desktop/src-tauri/Cargo.toml ollama::tests::local_roundtrip -- --ignored --nocapture`. The test checks preloading, a streamed arithmetic response and a one-command plan with no execution.

## Claude Code with a subscription

[Anthropic's credential policy](https://code.claude.com/docs/en/legal-and-compliance) reserves subscription login for its own clients. Use **Connections → Claude Code** to copy the two commands. Run each in your terminal. [Sign-in](https://code.claude.com/docs/en/cli-reference) takes place in the official Claude Code client. Nosedive never reads its tokens. Install the CLI on PATH or keep the two Nosedive executables in one folder so the copy button can supply the absolute path. Use PowerShell on Windows.

```sh
claude auth login
claude mcp add --transport stdio nosedive -- nosedive mcp --compact
```

Use `/mcp` in Claude Code to check the connection. To detach it, run `claude mcp remove nosedive`. See [Claude Code MCP](https://code.claude.com/docs/en/mcp). Other stdio clients can run the same binary with arguments `["mcp", "--compact"]`.

## Two local MCP profiles

| Profile | Tools | When to use |
|---|---|---|
| `nosedive mcp` | observe, decide, act, set_mode, stop | Stateful single previews, switching between guide and dry-run |
| `nosedive mcp --compact` | search, execute | Discover only relevant syntax, preview a batch in one round trip |

The compact profile uses discovery followed by an operation, as in [Cloudflare Code Mode](https://developers.cloudflare.com/agents/tools/codemode/how-it-works/) and [progressive tool discovery](https://www.anthropic.com/engineering/code-execution-with-mcp). Cloudflare isolates generated JavaScript. For a desktop preview with a small vocabulary, Nosedive accepts a bounded command language. There is no JavaScript, shell, file, network or device execution in these tools. The tradeoff is that compact plans have no loops or arbitrary data processing.

1. Call `search` with `{"q":"fixture"}` or `{"q":"keyboard"}`. Use `*` for all command families.
2. Call `execute` with `{"plan":"inspect #1\npoint #1\ntype #1 hello\nclick #2"}`. The type command needs review, so the click is omitted.
3. Only valid plans of 1–8 lines and up to 4096 bytes are accepted. Each batch starts fresh. Invalid syntax rejects the entire batch. A denial, review or done ends the preview. There is no approval tool.

Both profiles use stdin and stdout only. The client can relay tool output to its own model. Check its settings. An HTTP listener and general external MCP client are outside this preview.

## Voice

Open **Settings → Voice & motion** and choose who writes down what you say.

| Choice | What it needs | Where your voice goes |
|---|---|---|
| Whisper on this computer | One click on **Download speech model**. Fast is 190 MB, More accurate is 574 MB. A processor from about 2013 or later | Nowhere |
| OpenAI | An OpenAI API key | api.openai.com |
| Google Gemini | A Google API key | generativelanguage.googleapis.com |

Whisper runs inside Nosedive. There is no server to start, and it works offline after the download. The models come from [the whisper.cpp collection](https://huggingface.co/ggerganov/whisper.cpp) and are checked against a known checksum. **Test microphone** shows what was heard, how long it took and what is wrong if nothing arrives. If you already run a whisper.cpp server at `http://127.0.0.1:8178/inference`, it is used as long as no model is downloaded.

Hold the talk key, Ctrl+Space by default, in any window or toggle the microphone. A recording lasts up to 30 seconds. Set the UI language to match the speech. Model dictation creates a draft. Review it before sending. A failed transcription never falls back to another service.

Replies are read by the Windows voices. If Windows has none for your language, Nosedive says so and opens the page where you can add one. See [Nose](nose.md) for read-aloud settings and live calls.
