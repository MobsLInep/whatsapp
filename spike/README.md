# Spike rules (phase 1)

- No script injection into web.whatsapp.com in any build. No `ExecuteJavaScript`/`runJavaScript`/`evaluate_script` calls.
- Builds log only:
  - permission requests (kind, origin)
  - title changes, reduced to the unread count (`(n) WhatsApp`); any other title is logged as `<other title, len=N>`
  - notification events, as **lengths only** (title and body text are never logged)
  - load errors
  - renderer crashes
- Browser profiles live outside the repo, under `$SPIKE_PROFILE_ROOT` (default: a temp dir), and are deleted at the end of the spike. Remove the "Linked device" entries on your phone afterwards.
- No screenshots of WhatsApp content are committed. Evidence is redacted logs and measurements.
- Net-logs are captured in the default (non-sensitive) mode, reduced to a hostname list, and then the raw file is deleted.
