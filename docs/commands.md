# Offline command protocol

Pass one request to `nosedive run`, or use `nosedive run --stdin` for a trusted or untrusted stream of explicit UTF-8 commands. LF and CRLF are supported. The final partial line is committed at clean EOF. Invalid syntax, control characters, oversized lines and dispatch failures terminate parsing. The maximum line size is 4096 bytes. Coordinates are local pixels of the reduced frame. References start at #1.

| Family | Examples |
|---|---|
| Pointer | `move 22 30`, `click #2`, `double 45 60`, `drag #1 90 40` |
| Scroll | `scroll 0 4` (positive vertical scroll is down) |
| Keyboard | `type #1 "hello"`, `type hello`, `press ctrl+tab`, `hold shift`, `release shift` |
| Context | `inspect`, `inspect #1`, `wait 250`, `note use short replies` |
| Messages | `say Ready`, `task review`, `done` |
| Launch | `open Safari`, `visit https://example.org` |
| Annotations | `point #1`, `circle 40 30`, `arrow #1 #2`, `highlight 20 30 60 80`, `clear` |

The default synthetic scene has a search field (#1), search button (#2), delete button (#3) and secure element (#4). Real capture supplies pixel bounds only. All operations are previews, including notes, waits, speech and annotations.

English and Turkish shortcuts include scroll down / aşağı kaydır, scroll up / yukarı kaydır, next tab / sonraki sekme, new tab / yeni sekme, zoom in / yakınlaştır and open Safari / Safari’yi aç. In a shared Session, again / tekrar and a little more / biraz daha reuse a scroll for up to 15 seconds. Each CLI invocation starts a new session.
