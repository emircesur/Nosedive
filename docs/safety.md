# Safety boundary

The CLI runs a local demonstration and previews command lines. No operating system input backend is connected to the preview. Guide denies all control verbs. A confirmation in a preview is an explanation of required review. It cannot be answered through the command stream.

* Unknown, ambiguous, stale or secure element references and out-of-bounds positions are rejected.
* A secure focus blocks inspection and input. Synthetic reference #4 represents a password field and carries no value. Real display previews have no accessibility table and deny every element reference.
* Clicks, drags, typing, open, visit and key events require review, including send, purchase, credentials, delete, close and quit. No model can override the decision.
* Pending review is single-use. An unanswered, rejected or expired review cannot authorize a command. The synthetic benchmark answers its own reviews inside an isolated in-memory fixture.
* Replay parses only event metadata. It has no dispatch path. The CLI refuses to overwrite reports or logs.
* Raw screen capture cannot identify all secure pixels. Only use the explicit local capture flags over non-sensitive content. Window selection is experimental. Private mode with guaranteed masking is unavailable.

Press Ctrl+C to interrupt the CLI. Never rely on this release for unattended work.

Updates come only from this project's GitHub releases over HTTPS and never install without a click. The app refuses older versions and a download whose SHA-256 differs from the one GitHub lists. If a file cannot be replaced, the old ones return. Releases have no separate signature, so anyone who can publish releases in the repository could ship an update. Protect that account with two-factor sign-in.

[Live mode](windows-control.md#live-mode) is the one place where an action can run without a click. The person starts it for one window or for the whole computer, where each command goes to the window in front at that moment, and chooses what runs at once, counts down or asks. The app rates each action from the real control. By default only scrolling and view changes run at once. Deleting and paying always ask, whatever the settings say, and so does a "Yes" or Enter whose surrounding text is about them. This relies on word lists in English and Turkish, so an unusual label can slip past. The app checks consent again right before every call, and moving the mouse or pressing a key drops a waiting action unless **Work together** is on. A spoken approval needs an exact phrase that began after the question appeared, plus the name of the action for deleting and paying. It can be turned off. A model can choose among visible controls, or a place in a picture of the window, but cannot approve anything or lower a level. A picked place is rated by the real name there together with the model's description, and is checked again right before the click. Without a real name, as in games and drawing areas, the rule for deleting and paying depends on the model describing the place correctly. Injected clicks never go to other programs, password fields or spots hidden in the picture. For single commands it can only type words the person said. In a task it may write its own text, which is rated like sending. Research can only follow links on the page. Text on a page or in a picture may still try to mislead the model.

While Nosedive is listening, speaking or acting, it checks the Escape key about 125 times a second, so a double press works from any window. It installs no keyboard hook and reads no other keys apart from modifier and mouse button states. The talk key is a registered Windows shortcut, active only while the microphone is allowed.

The separate [Windows Control panel](windows-control.md) dispatches one reviewed operation per approval. A Nose task can request a new review after observing the window again. It checks for Escape twice during selection and review even outside the bar. It also checks the OS last-input timestamp after approval, compares the accessibility element and window before dispatch, and refuses password elements. The review expires in 15 seconds. Final checks must finish within 1.5 seconds of approval. There is no automatic retry. Actions can have irreversible effects.

The stop button and double Escape end recording, speech, tasks and pending responses. A request that reached a provider can still incur usage. Model replies are displayed as text. In plan mode, the parser validates the entire batch before preview and halts on the first review or denial. The Windows companion draws its own transparent, click-through window. It never moves the system pointer.

Read the [risk notice](../DISCLAIMER.md).
