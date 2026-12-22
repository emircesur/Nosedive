# Changelog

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
