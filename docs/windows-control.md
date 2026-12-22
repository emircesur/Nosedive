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

Open **Assistant → Live**, choose **Pick a window and start** and hold the pointer over a window for three seconds. Then talk or type. One sentence is one action in that window.

| Say | What happens |
|---|---|
| "scroll down", "go to the top" | Moves the view |
| "next tab", "new tab", "go back", "reload" | Browser shortcuts |
| "press Search" | Uses the visible button, link, tab or menu item with that name |
| "type Elif", "type Elif into Search" | Types at the cursor, or into the named field |
| "press enter", "undo", "redo" | Sends that shortcut |
| "open Notepad" | Starts an app from the Start menu and continues in its window |
| "switch to Chrome" | Continues in another open window |
| "research solar panels" | Reads the web and answers with sources |
| "cancel" | Drops the waiting action and keeps listening |
| "stop" | Ends everything, including the microphone |

Turkish works the same way: "aşağı in", "Ara'ya bas", "Arama alanına Elif yaz", "Not Defteri'ni aç", "Chrome'a geç", "araştır: güneş paneli", "vazgeç", "dur".

### What asks and what does not

| Level | Examples | Default |
|---|---|---|
| Low | Scrolling, changing tabs | Runs at once |
| Medium | Press, type, open, Enter, close tab | Runs after a two second countdown |
| High | Labels such as delete, pay, send, sign in or close. Everything typed or pressed in a terminal. Enter in chat and mail apps | Needs a click on **Allow once** |

The level comes from the name of the real control, never from what a model says about it. A web page can still send a form on Enter or behind a harmless label. Change each level under **Approval settings**. High can be set to a countdown, but never to run at once. A countdown pauses while you speak. A new sentence replaces the waiting action. Speech cannot answer **Allow once**.

### Your mouse and keyboard

By default, moving the mouse or pressing a key drops an action that is counting down. With **Work together** on, your input only delays it: Nosedive waits for a short pause, acts, and returns to your window. Double Escape and "stop" always end everything. Windows may hide key presses from Nosedive while a program running as administrator is in front.

### Web research

Research opens a search in your default browser. A selected Ollama model reads the page text and can only open links listed on the page, read on, go back or finish, for at most 14 steps or about six minutes. Links that sign in, buy, download or delete are skipped. While you use that browser window it waits. Pages can be wrong or try to mislead the model, so check the sources. Without a model it only opens the search.

### Free speech

Clear commands work with local rules. For anything else, the selected Ollama model sees your sentence, the last few turns, the app name and the names of up to 60 visible controls. It can pick one action or answer you. It can only type words that you said. Password fields and password managers are refused.

## Dock at the top of the screen

Press the dock icon in the header to shrink Nosedive into a strip at the top center of the current display. Enable **Move to the top of the screen on start** in Control to do this for every task. The strip shows the current step, approvals and results. Switch between chat and control modes, or type in the field.

Hold the microphone button or the talk key to talk. A short tap keeps listening until the next tap. Allow the microphone once in **Voice & motion** first. In a task, speech only fills in the editable steps. With local rules "then" or "sonra" becomes `>`. Starting and every approval stay manual, and dictation is off while a step runs. A selected Ollama model answers spoken chat directly. Cloud chat waits for you to press Send.

Collapse the strip to free more space. It covers the top center of the display, so use the full window for targets underneath it. Double Escape stops the task and keeps the strip open.

## Reviewed tasks

[The Nose task flow](nose.md) adds a separate window-scoped loop. The user starts it manually. Local rules or a selected local model may propose one operation at a time. The app checks each proposal, requests approval and observes the new control tree. No model result can grant permission.

Use `>` between actions and `|` to request a new window selection. A terminal `check Continue` waits for a unique matching button in the selected window on two observations separated by 140 ms. This reads the accessible button name. It cannot prove that a file was saved, confirm a field's contents or inspect a picture of a button. Verify consequential results yourself.

To record the two disposable forms locally, build the frontend, then run the following on an idle Windows desktop.

```sh
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --release --locked record_dive -- --ignored --test-threads=1
```

The test supplies one-use approvals for the test forms and writes their bitmaps and an event log under `apps/desktop/src-tauri/target/dive-fixture`. No full desktop image is recorded.
