# MyPad native candidate

This is the authorized native migration of the complete MyPad workflow. The retained Tauri source is in `../src` and `../src-tauri`; the original design and budgets remain authoritative.

The candidate uses a C++17 Win32/Scintilla interface, a Rust/SQLite private JSON ABI, the exact bundled application search code in a private QuickJS helper, and system RichEdit for generated inert Markdown RTF. It exposes no macro, terminal or arbitrary script/run UI. It does not require WebView2.

Build on this Windows development machine:

```powershell
.\native\build-core.ps1 -Action test
.\native\build-core.ps1 -Action build -Release
.\native\build-ui.ps1 -Target app
.\native\package.ps1
```

Build scripts point at the verified local MSVC/SDK locations. Those development tools are not end-user dependencies. The candidate installer and portable zip are placed in `output/releases/native-0.2.0-candidate`; `manifest.json` binds their exact hashes. Do not describe the candidate as overall accepted.

The normal app stores its library in `%APPDATA%\local.mypad.editor`, sharing the retained app's SQLite schema and exclusive workspace lease. Installation/uninstallation retains this data. Use the portable archive in its own folder; do not mix binaries from different manifests.

Tests in `tests/` operate on disposable marked profiles. Native app cases require explicit `MYPAD_DATA_DIR`, exact `.mypad-test-profile` content and a report path; they use a no-activation window. They are internal control tests, not physical keyboard/Chinese IME or screenshot proof.

Current evidence and outstanding gates: `../output/jobs/native-migration-20261112/PARENT_REVIEW.md` and `../docs/MyPad-native-progress.md`.

Search architecture follow-up: the per-query helper route still misses the 300ms literal-search budget after two targeted rounds. A bounded reassessment recommends a persistent private helper experiment with startup/memory/cancel/rebuild validation. That experiment is not implemented in this candidate.
