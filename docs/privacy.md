# What leaves your computer

| Operation | Local data | Network |
|---|---|---|
| Doctor | OS, architecture, tool presence and optional JSON file | None |
| Default run | Synthetic window, request in process memory | None |
| Display or window capture | Temporary pixel buffers and at most three reduced JPEGs | None |
| Optional log | Step index, verb, gate result and relative nanosecond clocks | None |
| Bench and replay | Local fixtures and timing records | None |
| Standard or compact MCP | Synthetic elements and redacted decisions via stdio | No Nosedive listener. The host may share tool output with its provider |
| Desktop voice | In-memory audio on release | Whisper on this computer by default or opt-in OpenAI or Google Gemini transcription |
| Speech model download, optional | The model file in the local app data folder | huggingface.co, after a click. It sees your IP address and which model you chose |
| Saved API keys, optional | A plain text `.env` file in the local app data folder. Every program running as you can read it | Each key goes to its own service only |
| Note card | The text of an answer, in memory. One picture of the screen in front to find an empty place, dropped at once | None |
| Read aloud and calls | Text for speech or microphone audio while connected | Windows, local Kokoro, local Whisper with the chat model you connected as text, or the selected OpenAI or Gemini service |
| Nose | Profile files, custom bot settings, saved commands and schedules are plain text. Chat history is held in memory | Local profiles go to local chat. Cloud chat receives the current message and recent turns |
| Android actions | Selected operation and any entered details | A confirmed intent can pass a search, map query, event title or shared text to the receiving app |
| USB | Short-lived pairing secrets, submitted text | Android reverse forwarding to loopback and optional authorized chat with the model you connected on the PC |
| VPS | Selected character, operation and host alias | SSH after confirmation. The server stores the bot ID, schedule times and disk reports. A configured timer can keep writing reports while the client is offline |
| Green pointer | Mouse position and the text shown beside it, in memory | None |
| Windows Control | Selected position, executable basename, UI Automation metadata and any replacement in memory. Escape and modifier state plus last-input time for cancellation | Local OS and chosen target app only. That app may send data itself |
| Live mode | Spoken audio of each sentence, names of visible controls, window titles and the focused field's name in memory. For buttons such as "Yes", the static text next to them. Optional activity history in plain text, up to 300 entries | Whisper on this computer or opt-in OpenAI or Google Gemini transcription. Names and sentences go to the model you connected: Ollama on this computer, or the cloud service shown before you start |
| Pictures of a window | One picture of the window in front per step or free sentence, or a small area around the pointer for a button without a name. Memory only. Other programs and password fields are painted gray, everything else in that window is visible | The same model, if it takes pictures and **Look at the screen** is on |
| Gemini Live in live mode, optional | Microphone audio while the session runs and is not muted, your words as text and short results such as "Done. Press: Search" or the answer of a research | Google, with your key. No pictures and no names of controls apart from those in results |
| Hey Nose, optional | Every sentence near the microphone while the app runs, in memory. Dropped unless it starts with the phrase | Whisper on this computer only |
| Web research | Text, title, address and link names of the pages it opens, in memory | Your topic goes to DuckDuckGo, Google or Bing in your own browser. A question about a button sends its name and the app's name. Page text goes to the model you connected. Saved answers are text files in `Documents\Nosedive` |
| Local text model | Submitted prompt and optional synthetic command examples | Ollama on 127.0.0.1:11434, with redirects and proxy use disabled |
| ChatGPT sign-in | Random app host ID, registered client ID and account subject hash on disk, access token in memory | Browser authorization, loopback callback, token exchange, public keys and model list |
| Model prompt | Submitted text, system instructions, model ID and optional synthetic plan examples | Selected service only, using its session token or API key |
| Update check, on by default | Nothing about you or your use. GitHub sees your IP address and the name Nosedive | GitHub, when the app opens and every 12 hours. The download starts only after a click. Turn it off in **Settings → Version** |
| Optional vision benchmark | Synthetic images and goals | Local Ollama server on the explicitly supplied port |

There is no telemetry. Build tooling can download dependencies and advisory databases. Do not put secrets in shell arguments or terminal history. Screen capture is disabled by default. Capture does not run OCR, read accessibility field values or save images. Visible sensitive information can still appear in raw pixels. Close it before capture. A display selection is explicit permission for that local preview alone. There is no implied provider consent.

The desktop saves language, notice acceptance, selected character, speech preferences, decision model, last selected Ollama model name and explicitly saved task text, the docking preference, live mode settings, saved commands, wake phrase choice, talk key and optional activity history in the webview. Stopping a chat reply closes its provider stream at the next received line. Text already sent stays with that provider. Signing out clears the ChatGPT token in memory. The non-secret client registration, account binding and host ID remain in the local app data directory for dev.nosedive.desktop. Close the application and remove that directory and the app's webview profile to reset local settings. Remove reports and logs you created separately. The system browser and providers have their own retention policies.

API keys are entered in masked fields. The Gemini voice key is used by the WebSocket client in the webview. Other API keys are passed to Rust. Nosedive writes them to disk only if you tick the box for it, in a plain text [`.env` file](connections.md#saved-keys). It never stores them in the webview. Clearing the field or removing a key does not erase clipboard history or revoke a request already sent. Use only local services you trust. A process listening on the configured loopback port can read submitted audio or synthetic test images.
