# Native control candidate - bounded diagnostic

Objective: validate whether a native text-control host is a viable candidate for the original lightweight MyPad goal. This is not the full product, a stack rewrite, or acceptance of the full goal.

Allowed changes: this job directory only, plus parent status/change summaries. Protect the23 existing app/design/installer files in baseline.json. No original Notepad++ configuration, user drafts, OS settings or services may be changed.

Deliver: x64 Win32/Scintilla source and binary, official dependency origin/hash/license, component tests reading native buffers, optional no-activation initialization/memory diagnostic, independent parent verification and explicit limits. Test Unicode UTF-8,30x50KiB documents, repeated switching, literal search, grouped undo/redo, active/inactive close, balanced document references and normal process exit.

No keyboard capture or input injection. Test windows use WS_EX_NOACTIVATE plus SW_SHOWNOACTIVATE; no SetFocus/SetForegroundWindow, activation dialogs, commands or macros. Readiness means a created/pumping native control, not physical keyboard/IME readiness. Do not compare it as the full application or promise Markdown resource budgets.

Reviews: existing internal reasoning-only stage review received; exact requested GPT-6.1-Sol/Codex-Flow identity remains unverified. Do not claim the specified review gate passed. Maximum2 bounded correction rounds; preserve failed evidence.

Dependencies: Scintilla5.6.9 official HTTPS downloads. Source ZIP SHA256 fddc637afa6e3a9205a5ad67c777d711a921ed2797d792f3034010c1be1539d6; SciTE full x64 ZIP SHA25668dabc521837f548298d584831c81b0fa5cddc7c21c2ef253f5b3cc56289a747. Extract only headers, license and Scintilla.dll; do not execute SciTE. Hashes record downloaded content, not a separately verified publisher signature.
