# MyPad

A Windows text and Markdown scratchpad. Drafts are stored locally and restored without requiring a filename. Run commands, macros, terminal integration, plugins, accounts and sync are outside the product scope.

## Development

```powershell
npm ci
npm run dev
npm test
npm run build
```

The browser development view uses IndexedDB. The desktop application uses Rust, SQLite and native file dialogs. Browser tests do not establish desktop file-save or performance acceptance.

With an ordinary complete Windows MSVC toolchain and SDK installed, build using `npm run desktop:build`. This workspace has an incomplete system SDK; its local build route is:

```powershell
& 'C:\Users\Administrator\AppData\Local\Programs\Python\Python312\python.exe' scripts/acquire-sdk.py
# The MSVC headers are under output/toolchain/xwin-sdk/crt/include.
& .\scripts\desktop.ps1 test --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --lib
& .\scripts\desktop.ps1 tauri build --target x86_64-pc-windows-msvc
```

The local toolchain acquisition uses official Microsoft SDK packages and the xwin utility to extract Microsoft compiler headers without modifying system permissions. `scripts/desktop.ps1` configures its environment only for the current build process.

## Validation artifacts

- Product and acceptance requirements: `docs/MyPad-design-v1.md`.
- Browser interaction scripts: `scripts/browser-smoke.js`, `scripts/browser-search-check.js` (Playwright CLI `run-code --filename`).
- Frontend unit tests: `tests/`.
- Rust persistence, file, media and single-instance tests: `src-tauri/src/`.
- Runtime evidence and progress: `output/jobs/mypad-implementation-20261111/`.

The application is under active implementation. Passing unit tests or producing an EXE does not imply all design acceptance cases have passed.

## Current candidate

Version 0.1.1 candidate installer: [MyPad x64 setup](output/releases/0.1.1-646c6c78/MyPad_0.1.1_x64-setup.exe).

- [User guide](docs/MyPad-user-guide.md).
- [Requirement-by-requirement acceptance audit](output/jobs/mypad-implementation-20261111/FINAL_AUDIT.md).
- [Lightweight design and historical measurements](docs/MyPad-lightweight-decision.md).
- [Local Notepad++ resource and workflow comparison](docs/MyPad-vs-NotepadPlusPlus.md).

This candidate is not fully accepted. Native desktop input/OS dialogs, startup and other resource gates remain open; no passed-completion email has been sent. An existing WebView2 runtime is required for offline installation; this small installer does not include the full runtime.
