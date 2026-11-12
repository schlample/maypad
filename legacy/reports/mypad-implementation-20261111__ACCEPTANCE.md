# Acceptance checkpoint

Latest (2026-11-12): **NOT ACCEPTED**. See [current A01-A16 audit](FINAL_AUDIT.md), [report](REPORT.md), and [Notepad++ comparison](../../../docs/MyPad-vs-NotepadPlusPlus.md). Final candidate installed SHA646c6c78…, installer2,128,324 bytes. Unit23TS/18Rust and34 browser checks passed. Current native roundtrip27, upgrade4 and offline6 checks passed. Final performance scenario completed9 checks but failed Markdown memory518.543MiB>280 and startupP951925.845ms>1000. No completion email sent.

Sections below retain historical checkpoints and must not override the current audit.

Status: IN PROGRESS; not accepted. No completion email has been sent.

Verified this turn:
- TypeScript production build passes.
- 15 frontend unit tests pass (search, file-format dirty state, delayed-body hydration and retry).
- 10 Rust unit tests pass (Unicode encodings, unrepresentable text, file conflict preservation, SQLite versioning/backups/metadata body preservation/empty cleanup, single-writer mutex, media safety).
- Browser smoke: 9 checks pass, including 30 approximately 51 KiB scratch documents, restart by reload, closed-draft retrieval, single-undo replacement, Markdown table and raw-HTML handling, text-preserving mode changes.
- Browser search: 4 checks pass, including match highlights/navigation, pathological-regex cancellation without blocking editing, cursor-only persistence.
- A release EXE was built (approximately 4.6 MiB at first prototype).
- Real release UIA set Unicode text, the SQLite record was checked exactly, the isolated app was forcibly terminated, and UIA read the exact recovered text after restart.
- Alt+F4 was followed by verified native PID absence.
- MyPad_0.1.0_x64-setup.exe was generated (2,076,942 bytes) and silently installed into this job workspace; installer exit was 0 and installed mypad.exe exists.

Incomplete or weaker evidence:
- Browser reload is not a substitute for every native recovery scenario.
- Native open/save/save-as dialogs, metadata-only format saving and conflict UI flow remain unverified.
- Physical disk-full, SQLite-lock UI behavior, continuous-input interruption and retry need more evidence.
- No current release performance budget is accepted yet. The newest build adds an opt-in startup-ready marker for measurement after actual editor and window hooks initialize.
- Native desktop screenshots timed out and mouse actions lacked geometry. UIA read/set and keyboard had partial success. A later read-only Chrome screenshot probe caused Computer Use to stop for this turn because it could not establish the current browser URL confidently for policy enforcement. Do not route around this stop with another UI automation mechanism this turn.
- OS IME composition, large files, offline core behavior and upgrade persistence remain pending.

Active goal: complete the full design and tests, then notify the connected account. Preserve the goal scope.

Latest release build with the startup marker completed successfully after the first installer test. Its installer has not yet been reinstalled; do not transfer the previous installation result to this updated binary.

## 2026-11-12 00:58 - Lightweight design and performance update

- Current plan supplement: docs/MyPad-lightweight-decision.md.
- The fixed native performance scenario completed, but overall performance acceptance has NOT passed: thirty drafts 149.371 MiB; combined Markdown workflow 369.809 MiB > 280 MiB.
- Historical product warm startup P95 2011.018 ms > 1000 ms. Diagnostic minimal textarea P95 1685.212 ms uses a different executable and ready endpoint.
- See lightweight-plan-review-20261112/PARENT_REVIEW.md for independent source checks and review limitations. Physical IME, OS dialogs, final-build performance and upgrade retention still require closure. No completion email sent.
