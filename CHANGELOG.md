# Changelog

## 0.4.0

Type into the small strip, see answers on a card in the page, and speak without setting anything up.

### New

- **Type while it is small.** The collapsed strip has a text field. Type a command, press Enter, and it stays small while it works. The arrow up brings back your last commands. It opens by itself when something needs your approval.
- **Note card.** Answers and lists appear on a small card on an empty part of the page, such as the books in your basket that are out of stock. Drag it, or close it with the X. It never takes the focus and stays out of the pictures a model gets.
- **Whisper inside the app.** One click downloads a speech model, 190 or 574 MB. No server to start, and it works offline. OpenAI and Google Gemini are optional.
- **Test microphone.** Shows what was heard and how long it took, or what is wrong.
- **Saved keys.** Keep API keys in a `.env` file on your computer, or let Nosedive read them from environment variables. It then connects by itself at the start. The file is plain text, so saving is off until you tick it.
- **Gemini as the model.** Use a Google API key for chat, tasks and live mode.

### Faster

- When the next steps are clear, such as filling in a form, the model gives up to four at once instead of being asked before each one. Your approval settings still apply to every step.
- A command that turns out to be a task starts right away. Before, the model was asked twice before the first click.
- Pressing and typing wait one second instead of two. **Pace** on the start page sets it to three, one or none. If you changed your live settings before, yours stay.
- The connection to the model opens while you are still speaking or typing.
- The open strip shows where the time of each step went: the model, looking at the screen or waiting.

### Better

- If Windows has no voice for your language, Nosedive says so and opens the page where you can add one. Before, reading aloud could fail without a reason.
- Problems with dictation name their cause: no model, no key, an empty balance or no connection.

## 0.3.1

See what Nosedive does while it does it, search inside pages with one sentence and talk through Gemini Live.

### New

- **Green pointer.** A second pointer shows what live mode is doing. It rests beside your mouse, flies to each target, sends out a ring when it clicks and says in a few words what is happening. Rings follow your voice, amber means it waits for you, red says what went wrong and a tick means done. Your own mouse passes through it, and it is kept out of the pictures a model gets. You can turn it off.
- **Search where you are.** Say "search for desk lamps here" and Nosedive finds the search box of the page or app, types and presses Enter. With a model, "show me the books of this author" does the same.
- **Gemini Live, optional.** Let Gemini listen and speak in live mode. You can interrupt it at any time. It passes your requests on and tells you the result. It does not see your screen and cannot approve anything. You need your own Google API key.

### Better

- "Show me ..." is no longer taken for the name of a button when a model is connected. It used to end with "Nothing with that name is visible".
- When a single action finds no target, it is retried as a task that looks again and takes another way.
- Tasks go on as soon as the window stands still after a step. Before, they always waited the same time, even when a page was still loading.
- Search boxes with suggestions, as on many websites, are recognized as text fields.

### DeepSeek, MiMo and choosing models

- Buttons that a model sees in the picture but that have no readable name now get clicked. Before, some answers ended with "Nothing with that name is visible".
- If a model's answer cannot be used, it gets one more try and is told why.
- The API page lists the models your key can use and says which ones see the screen. Changing the model no longer needs the key again.
- When a model cannot see the screen and misses a button, Nosedive says so.

## 0.3.0

Talk to your computer and watch it happen. Windows x64, unsigned preview.

### New

- **Live mode.** Start it on the whole computer or in one window, then say or type things like "scroll down", "press Search", "type Elif" or "open Notepad". English and Turkish. The strip shows what was heard, what comes next and what was done.
- **Tasks.** Say a goal such as "make the title bold and save". It works step by step and you can keep talking to change course.
- **Your model, everywhere.** Live mode, tasks, research, local calls and phone chat use the model you connected: ChatGPT, Claude, DeepSeek, MiMo or Ollama.
- **It looks at the screen.** With a model that takes pictures it sees the window and can click, double-click, right-click, drag and press keys where buttons have no names. Other programs and password fields are left out of the picture. You can turn this off.
- **You choose how it asks.** Scrolling and tab changes run at once. Pressing, typing and opening count down for two seconds. Sending and signing in ask. Each level can be changed, also per app. Deleting and paying always ask, and no setting turns that off.
- **Your hands win.** Moving the mouse or pressing a key drops a waiting action. Turn on "Work together" to keep using the computer while it works.
- **Show me.** "Where is Export?" rings the button.
- **Ask about a button.** Point at it and say "what does this button do?". It looks it up, closes the tab and tells you.
- Open desktop icons, your folders and websites by name.
- **Approve by voice.** Say "allow", or "allow delete" when something is deleted or paid.
- **Hey Nose.** Optional wake phrase that starts live mode in the window in front. Local speech recognition only.
- **Saved commands.** Give a list of steps a name and run it with "run morning routine".
- **Undo.** Say "undo" to reverse the last action where that is possible.
- **Web research.** Give it a topic. With a model it opens links in your browser, reads them and answers with sources, without asking at every step. It never signs in, buys, downloads or types on pages. Say "save to notes" to keep the answer as a text file.
- **Stop from anywhere.** Double Escape works in every window while Nosedive is active and ends the task, microphone, speech and reply together. So does saying "stop" or "dur" in live mode and local calls.
- **Talk key.** Hold Ctrl+Space, Ctrl+Alt+Space or F9 in any window while the microphone is allowed.
- **Interrupt it.** Start talking and a local voice reply stops.
- Local voice calls have no time limit. Paid cloud calls show a timer and end at a limit you choose.
- Optional activity history, stored only on your computer.
- **Updates itself.** When a new version is on GitHub, **Update** appears in the title bar. One click downloads it, checks it, replaces the files and opens the app again.

### Before you start

Live mode can press and type without a click from you. Try it on an empty document first, and read the [risk notice](https://github.com/emircesur/Nosedive/blob/main/DISCLAIMER.md). Speech needs a local Whisper server or an OpenAI key. Free speech, tasks and research answers need a connected model. A cloud model receives your sentences, control names, page text and window pictures, and each step may cost money. This build has no installer or code signature, so Windows SmartScreen may warn. Compare the ZIP with the `.sha256` file, extract the whole folder and run `nosedive-desktop.exe`. WebView2 is required.

## 0.2.0

The first packaged release. Windows x64, unsigned preview.

### New

- **Top dock.** Shrink the window into a strip at the top center of the display and keep a task, its approvals and results in view. Type there, or hold the microphone button to talk.
- **Bots you can manage.** Rename, restyle or delete custom bots. Hide built-in companions and bring them back later.
- **Better replies.** Lists, bold text and code blocks, with copy and retry. Scroll up while a reply is still arriving.
- Unsaved profile notes ask before closing, and a failed Windows step keeps the task you wrote.

### Fixed

- Labels in Turkish capitals such as `SİL`, `KALDIR` and `ŞİFRE` could pass the sensitive target filter.
- The window shifted and names faded after a reply.
- One damaged local setting could leave the whole window blank.
- Dictated commands failed on capitals or closing punctuation.
- Stopping a reply left the model running in the background.
- Background noise ended local voice calls.
- Android dropped the connection on oversized commands and lost unanswered messages.

### Before you start

Read the [risk notice](https://github.com/emircesur/Nosedive/blob/main/DISCLAIMER.md). This build has no installer or code signature, so Windows SmartScreen may warn. Compare the ZIP with the `.sha256` file, extract the whole folder and run `nosedive-desktop.exe`. WebView2 is required. Android, macOS and Linux desktop control are not part of this package.
