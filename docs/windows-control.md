# Windows control

[Live mode](#live-mode) takes spoken or typed commands and follows its own approval settings. Everything else on this page asks before every operation.

**Use at your own risk. Only control windows you are authorized to use.** Read the [notice](../DISCLAIMER.md) before continuing. A single click can send, buy or delete something. Test on an empty disposable document, avoid credentials and check every result.

The main composer continues to preview commands. To work with an actual window, open **Control** from Dry-run or Guide. Keep both the target and Nosedive visible. Move the command bar by its title if needed.

| Mode | Supported actions | Effect |
|---|---|---|
| Guide | Highlight | A click-through ring marks a control for four seconds. |
| Background | Press a button, replace a field | Uses Windows UI Automation Invoke or Value. The target application might change focus. Nosedive sends no mouse input in this mode. |
| Drive | Click a button, scroll up or down | With per-action opt-in, activates the target window and sends real mouse input. A scroll request sends three wheel detents. The app and OS decide how far to scroll. |

1. Choose the operation. For text, enter the entire replacement, up to 512 UTF-8 bytes on one line. This overwrites the existing value. For Drive, check the real mouse input box.
2. Select **Pick in 3 seconds**, then hover over the intended control in the other app. There is no need to click it. Keep the pointer still until the target ring appears.
3. Review the ring, executable, position, operation, available button label and any replacement text. Keep the window uncovered. If the target is ambiguous, cancel. Return the pointer to **Allow once** and release it. Stay still during the final check. Approval expires after 15 seconds.
4. Check the outcome in the other application. An accepted input only means Windows or the accessibility provider accepted the request. The application can ignore it or take more time. A partial result must be checked before any new attempt.

Use **Cancel**, go back or press **Escape twice within one second** to abandon pending work. Escape is sampled only while a control operation is pending. A newly detected input between approval and dispatch cancels the pending action. A completed input cannot be undone this way. Activating a Drive window can itself change focus before the final check.

## What can be selected

The selected window must expose a visible, enabled element owned by the same process as its top-level window. For buttons, a readable name is required. Replacement requires a writable, identified Edit control with a Value pattern. Password flags are checked before reading accessible names. Field values are never fetched. Controls, applications or protected desktops that cannot be identified are rejected. Some browsers and complex multi-process applications will be unsupported. Accessibility properties depend on the target app and cannot identify every secret.

The final check compares the process, root window, control identity, role, bounds, identifier and available button label. Changed, covered and disabled controls stop the operation. There is a short race between checking a window and OS input dispatch. Do not use sensitive targets or leave this operation unattended. No model, voice transcript or MCP tool can approve or start this path. Live mode is separate. Outside live mode there is no keyboard injection. There is no drag, macro replay or automatic retry anywhere.

## Development verification

Build the frontend first. These tests never send global mouse or keyboard events.

```sh
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --release --locked -- --ignored --skip local_roundtrip --skip usb_roundtrip --test-threads=1
```

The WebView2 test checks language, provider selection, the control switch and Drive consent reset. The native Win32 test opens a small non-activating fixture with two fields and a button. It verifies a Turkish replacement and a button invocation, password rejection, cancellation, one-use approval, the ring and a changed label. Its test build refuses to select a window outside the test process. Keep input idle briefly while it runs. Mouse batch construction and virtual desktop coordinate mapping are tested separately. Actual global mouse dispatch requires a supervised manual test.

The implementation follows Microsoft's [UI Automation threading guidance](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading) and checks the result of [SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput). It does not elevate privileges or bypass Windows integrity restrictions.

## Live mode

Open **Assistant → Live** and choose where it works:

- **Start on the whole computer** uses whichever window is in front when you give a command. Switch windows and it follows. The strip shows the current one.
- **Pick one window** stays in the window you hold the pointer over for three seconds, until you say "switch to" or "open".

Then talk or type. One sentence is one action. The desktop itself and password managers are left out.

| Say | What happens |
|---|---|
| "scroll down", "go to the top" | Moves the view |
| "next tab", "new tab", "go back", "reload" | Browser shortcuts |
| "press Search" | Uses the visible button, link, tab or menu item with that name |
| "type Elif", "type Elif into Search" | Types at the cursor, or into the named field |
| "press enter", "redo", "ctrl z" | Sends that shortcut |
| "undo" | Reverses the last action: scrolls back, reopens the tab, unticks the box, returns to the previous window or sends Ctrl+Z |
| "open Notepad" | Starts an app from the Start menu and continues in its window |
| "open Downloads", "open youtube.com" | Opens one of your folders or a website |
| "open Photos on my desktop" | Opens a desktop icon. Programs and scripts ask first |
| "switch to Chrome" | Continues in another open window |
| "search for desk lamps here" | Finds the search box of the page or app in front, replaces what is in it and presses Enter |
| "research solar panels" | Reads the web and answers with sources |
| "save to notes" | Writes the last answer to a text file in `Documents\Nosedive` |
| "run morning routine" | Runs a [saved command](#saved-commands) |
| "allow" | Answers the question on screen |
| "task: make the title bold and save" | Works through [several steps](#tasks) |
| "where is Export?" | Points at the button without pressing it |
| "what does this button do?" | Looks up the button under your pointer, closes the tab and tells you. Or name it: "what does the razor tool do?" |
| "press Ctrl+S" | With a model: presses keys. Games and editors often need this |
| "cancel" | Drops the waiting action and keeps listening |
| "stop" | Ends everything, including the microphone |

Turkish works the same way: "aşağı in", "Ara'ya bas", "Arama alanına Elif yaz", "Not Defteri'ni aç", "masaüstündeki Oyun'a tıkla", "bu tuş ne işe yarıyor?", "Chrome'a geç", "burada masa lambası ara", "araştır: güneş paneli", "geri al", "notlara kaydet", "sabah rutinini aç", "izin ver", "vazgeç", "dur".

### The green pointer

<p align="center"><img src="media/pointer-en.png" alt="The pointer while idle, listening, thinking, working, waiting, after an error and when done" width="820"></p>

A second pointer shows what live mode is doing. It rests beside your mouse, flies to the control it is about to use and sends out a ring when it clicks. The words under it are the same as in the strip. It never takes the focus and your mouse passes through it, so it has no stop button of its own: press **Escape twice** or say "stop". Windows 10 version 2004 and later leave it out of screenshots, recordings and the pictures a model gets. On older versions it hides for a moment while a picture is taken. With reduced motion it does not fly, shake or shimmer. Turn it off with **Green pointer** under **Approval settings**.

### The small strip

While live mode runs, the strip at the top stays small: a text field, the microphone and an arrow. Click into it and type a command, or press the arrow up for the last ones. The empty field shows what is happening, and the square stops the current step. When something needs your approval, the strip opens by itself.

### Note card

Answers and lists appear on a small dark card on the screen, for example "out of stock: ..." while you look at your basket. It picks an empty part of the page, never takes the focus, and moves aside for a moment when Nosedive has to click something under it. Drag it anywhere or close it with the X. Ask for one with "note down the ones that are out of stock". Turn it off with **Note card** under **Approval settings**, then the strip opens for answers instead. Windows 10 version 2004 and later leave it out of the pictures a model gets.

### What asks and what does not

| Level | Examples | Default |
|---|---|---|
| Low | Scrolling, changing tabs | Runs at once |
| Medium | Press, type, search, open, Enter, close tab | Runs after a one second countdown |
| High | Labels such as send, sign in or close. Text typed into a terminal. Enter in chat and mail apps | Asks |
| Delete and pay | Labels such as delete, remove, buy, order or pay. Card fields. Enter in a terminal. "Yes", "OK" or Enter when the window title or the text next to the button is about deleting or paying | **Always asks. No setting changes this** |

The level comes from the name of the real control. What a model says about it can only raise the level, never lower it. A web page can still send a form on Enter or behind a harmless label. A page that hides what a button does can get past these words, so watch the strip. **Pace** on the start page changes the medium level: Calm waits three seconds, Normal one, Fast none. Change the first three levels under **Approval settings**, or give one app its own rule under **Approval per app**. A countdown pauses while you speak. A new sentence replaces the waiting action. 

### Approve by voice

Click **Allow once** or say "allow". For deleting and paying, name the action too: "allow delete". The answer counts only if you started speaking after the question appeared, and only for that one action. A plain "yes" or "OK" is not enough, because it is easy to say by accident. Someone else in the room, or a loud video, could still say it. Turn off **Spoken approval** to accept clicks and typing only.

### Your mouse and keyboard

By default, moving the mouse or pressing a key drops an action that is counting down. With **Work together** on, your input only delays it: Nosedive waits for a short pause, acts, and returns to your window. Double Escape and "stop" always end everything. Windows may hide key presses from Nosedive while a program running as administrator is in front.

### Tasks

Say what you want done instead of each step: "make the title bold and save the file". With a [connected model](connections.md), Nosedive looks at the window, does one step, looks again and goes on, for up to 15 minutes and 30 steps, or 60 when it works from pictures. When the next steps are already clear, such as filling in several fields, the model gives up to four at once. Each still follows your approval settings, and Nosedive looks again as soon as the window changes. Start with "task:" to skip the guess whether one step is enough.

Keep talking while it works. "No, the other one", "undo that" or "also add a date" changes the plan without starting over. It may ask you a question. "Cancel" ends the task and moving the mouse during a countdown takes over.

Every step follows your approval settings. Text the model wrote by itself is treated like sending and asks by default. Deleting and paying always ask.

Speed, quality and cost depend on your model. Under each finished step the open strip shows where its time went: the model, looking at the screen or waiting. Small ones lose track of long tasks.

### Looking at the screen

Nosedive reads the names that apps give their controls. Many editors, drawing areas and games have none. If your model takes pictures, it also gets one of the window in front for each step or free sentence, and can click, double-click, right-click, drag and press keys at places it sees. The strip says **Sees the screen** or **No screen view**. All Claude models take pictures. For ChatGPT, DeepSeek, MiMo and Ollama it depends on the model you pick.

- Only the window you work in is captured. Programs in front of it and password fields are painted gray, and those places cannot be clicked. Everything else in that window is visible to the model, including messages and names. So are overlays that let the mouse through, such as a performance counter.
- Pictures stay in memory. A cloud model's service receives them under its own terms. Turn off **Look at the screen** under **Approval settings** to work with names only.
- Before each click the app looks again. If that place changed, it stops and tells you.
- If the place has a readable name, the approval level uses that name and the model's description. In games and drawing areas only the description is left, so a model that misreads a Delete button can get past the rule that always asks. Set such an app to ask every time under **Approval per app** when a mistake would hurt.
- Each step takes as long as the model needs to answer. Turn-based games may work, fast ones will not. Some full-screen games and protected videos give no picture.

### Ask about a button

While you work in an app, hold the pointer over a button and ask "what does this button do?". Nosedive reads the button's name, searches for it together with the app's name, reads a few pages with your model, closes the tab it opened and answers. The window title is never searched, since it can contain a file name. Some editors draw buttons without readable names. A model that takes pictures then recognizes the icon. Otherwise say the name: "what does the razor tool do?". Without a model, the search results stay open for you to read.

### Talk through Gemini Live

By default, live mode hears you through [your dictation choice](connections.md#voice) and speaks with a Windows or Kokoro voice. Under **Listening and speaking** you can choose Gemini Live instead. Enter a Google API key and pick a model. Google decides which keys can use which model, and the names change, so try another one if the connection does not open.

Gemini hears you, talks back and passes requests on. The model you connected still looks at the window and does the work, so choose one of those too. Your [approval settings](#what-asks-and-what-does-not) stay the same. Only your own words can answer a question. Something Gemini says or passes on cannot.

- Google receives the microphone audio from the start of the session until you mute or end it, including other voices in the room, and the short results it reads to you. It does not get pictures or the names of controls.
- The microphone turns off at the time limit from **Voice & motion**, ten minutes by default. After you mute it, the connection stays open for one more minute so that the talk key answers at once.
- The key stays in memory until you close the app, unless you [save it](connections.md#saved-keys).
- "Hey Nose" can still start a session, but Gemini then hears everything until the session ends.

### Hey Nose

Turn on **Wake up on "Hey Nose"** to start without touching anything. Say "Hey Nose, scroll down" and live mode starts in the window in front. After that you can talk freely for 20 seconds after each command, then it waits for the phrase again. "Stop" always works without it. The microphone stays on while Nosedive runs, also after a restart. Sentences go to Whisper on this computer only, and anything without the phrase is dropped. It does not work with cloud transcription.

### Saved commands

Under **Saved commands**, choose a name and write one command per line, up to ten. Each step waits for its window and follows its own approval rule, so a step that deletes still asks. The first step that fails or is cancelled ends the rest. Only clear commands are accepted, never free speech.

### Web research

Research opens a search in your default browser. Your model reads the page text and can only open links listed on the page, read on, go back or finish, for at most 14 steps or about six minutes. Links that sign in, buy, download or delete are skipped. While you use that browser window it waits. Pages can be wrong or try to mislead the model, so check the sources. Without a model it only opens the search. Say "save to notes" to keep an answer, or turn on saving for every answer. Existing files are never overwritten.

### Free speech

Clear commands work with local rules. For anything else, the model you connected gets your sentence, the last few turns, the app name, the names of up to 60 visible controls and, if it takes pictures, [one of the window](#looking-at-the-screen). It can pick one action or answer you. It can only type words that you said. Password fields and password managers are refused.

## Dock at the top of the screen

Press the dock icon in the header to shrink Nosedive into a strip at the top center of the current display. Enable **Move to the top of the screen on start** in Control to do this for every task. The strip shows the current step, approvals and results. Switch between chat and control modes, or type in the field.

Hold the microphone button or the talk key to talk. A short tap keeps listening until the next tap. Allow the microphone once in **Voice & motion** first. In a task, speech only fills in the editable steps. With local rules "then" or "sonra" becomes `>`. Starting and every approval stay manual, and dictation is off while a step runs. A selected Ollama model answers spoken chat directly. Cloud chat waits for you to press Send.

Collapse the strip to free more space. It covers the top center of the display, so use the full window for targets underneath it. Double Escape stops the task and keeps the strip open.

## Reviewed tasks

[The Nose task flow](nose.md) adds a separate window-scoped loop. The user starts it manually. Local rules or a selected model may propose one operation at a time. The app checks each proposal, requests approval and observes the new control tree. No model result can grant permission.

Use `>` between actions and `|` to request a new window selection. A terminal `check Continue` waits for a unique matching button in the selected window on two observations separated by 140 ms. This reads the accessible button name. It cannot prove that a file was saved, confirm a field's contents or inspect a picture of a button. Verify consequential results yourself.

To record the two disposable forms locally, build the frontend, then run the following on an idle Windows desktop.

```sh
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --release --locked record_dive -- --ignored --test-threads=1
```

The test supplies one-use approvals for the test forms and writes their bitmaps and an event log under `apps/desktop/src-tauri/target/dive-fixture`. No full desktop image is recorded.
