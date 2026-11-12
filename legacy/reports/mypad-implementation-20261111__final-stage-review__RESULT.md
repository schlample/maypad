# Supplied-excerpt review findings

1. A whole-pass statement would be premature. Match evidence to A01-A16; check counts alone are insufficient.
2. Final installed resource/startup, locked interruption, reboot-cold samples, clean no-WebView2 environment, physical IME and OS pickers remain separate gates. Preserve the original startup budget until the user approves a change.
3. Exact actual-model and route identity are not established; reasoning feedback cannot substitute for that evidence.
4. Two 30-second report timeouts do not alone prove deadlock or executor starvation. Confirm actual process state, use bounded cleanup, and retain raw evidence.
5. A storage spawn_blocking boundary is in scope. Clone Arc first, acquire the Mutex inside the closure, release before await completion, and propagate lock/SQLite/join failures. Preserve frontend submission ordering and stale-version checks.
6. Checkpoint records must avoid the Store lock. Run bounded fault regression before expanding to final installed-package tests; do not continue blind edits if it remains blocked.

These findings were returned by the existing internal worker without direct source or runtime access. They are not independent execution evidence.

## 2026-11-12 comparison stage feedback

Limited comparison can be delivered; whole pass is not established. Preserve Markdown518.543MiB and startup1925.845ms failures. Disclose the sampler correction and do not attribute historical differences to product regression or runtime upgrade without isolation. State x86/x64, unvisited NPP tabs, source-only Markdown and missing equivalent startup endpoint. Hash protection covers three files only. Keep the500-draft strict comparison failure; coincident user input is a hypothesis, not proven origin. A native-control/on-demand-preview prototype is reasonable to validate, not a performance promise or authorization for full rewrite.
