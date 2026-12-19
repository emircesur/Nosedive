# Safety boundary

The CLI runs a local demonstration and previews command lines. No operating system input backend is connected to the preview. Guide denies all control verbs. A confirmation in a preview is an explanation of required review. It cannot be answered through the command stream.

* Unknown, ambiguous, stale or secure element references and out-of-bounds positions are rejected.
* A secure focus blocks inspection and input. Synthetic reference #4 represents a password field and carries no value. Real display previews have no accessibility table and deny every element reference.
* Clicks, drags, typing, open, visit and key events require review, including send, purchase, credentials, delete, close and quit. No model can override the decision.
* Pending review is single-use. An unanswered, rejected or expired review cannot authorize a command. The synthetic benchmark answers its own reviews inside an isolated in-memory fixture.
* Replay parses only event metadata. It has no dispatch path. The CLI refuses to overwrite reports or logs.
* Raw screen capture cannot identify all secure pixels. Only use the explicit local capture flags over non-sensitive content. Window selection is experimental. Private mode with guaranteed masking is unavailable.

Press Ctrl+C to interrupt the CLI. Never rely on this release for unattended work.

The separate [Windows Control panel](windows-control.md) dispatches one reviewed operation per approval. A Nose task can request a new review after observing the window again. It checks for Escape twice during selection and review even outside the bar. It also checks the OS last-input timestamp after approval, compares the accessibility element and window before dispatch, and refuses password elements. The review expires in 15 seconds. Final checks must finish within 1.5 seconds of approval. There is no automatic retry. Actions can have irreversible effects.

The desktop stop button and double Escape work while the window is focused. They end recording or discard a pending response. A request that reached a provider can still incur usage. Model replies are displayed as text. In plan mode, the parser validates the entire batch before preview and halts on the first review or denial. The Windows companion draws its own transparent, click-through window. It never moves the system pointer.

Read the [risk notice](../DISCLAIMER.md).
