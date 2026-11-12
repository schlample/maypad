# MyPad current delivery report

Status: **candidate produced; whole acceptance incomplete; email not sent**.

Goal preserved: complete MyPad and all required testing, then notify the user by email only after acceptance passes.

## Candidate

- Installer: `output/releases/0.1.1-646c6c78/MyPad_0.1.1_x64-setup.exe`,2,128,324 bytes.
- Installer SHA256: `0a04438ba82e0bba3dc9372a452708833bb331db6048cb86abee30df11e84a43`.
- Installed EXE SHA256: `646c6c78d87479edc10834e732bb03311c24a96940435d7f59b00fa624ae5590`.
- Product requirements remain `docs/MyPad-design-v1.md`; original protected SHA unchanged.

## Verified and incomplete

Frontend23 and Rust18 tests passed;34 browser interaction checks passed. Actual0.1.0->0.1.1 upgrade preserved6 documents, settings, active document and cursor. Current installed native file/failure pipeline27 checks and offline proxy-scoped6 checks passed. Confirmed Unicode SHA restored after normal and storage-locked interruption at the observed script pacing.

Final full performance fixture executed9 integration checks: blank private working set88.141MiB,30drafts161.387MiB, cached switchP9517.5ms, programmatic edit-to-frameP9517ms, searchmax85.4ms. **MixedMarkdown518.543MiB exceeds280MiB; warm startupP951925.845ms exceeds1000ms.** These failures are not waived. Physical IME/OS pickers, reboot-cold samples and a no-WebView2 clean environment remain unverified. The latest500-draft stress body comparison was contaminated by additional live input and remains failed/inconclusive; it is not reported as a successful stress test.

## User-requested Notepad++ comparison

InstalledNotepad++8.8.5 x86, no plugins, isolated settings: blank16.184MiB;30 generated50KiB file arguments21.602MiB. MyPad is x64, with actual visited drafts. NPP Markdown-source17.059MiB is not a rendered-preview equivalent. No comparable NPP editor-ready startup timing was obtained. Protected existing NPP configuration/session hashes were unchanged; own test processes exited.

Current MyPad is materially heavier in tested pure-text scenarios. Recommend a measured native text-control candidate with reusable Rust/SQLite draft storage and on-demand Markdown preview. No full rewrite or budget relaxation has been authorized by the comparison request.

## Reading order

1. `docs/MyPad-vs-NotepadPlusPlus.md`: comparison, methods and primary-source references.
2. `FINAL_AUDIT.md`: A01-A16 mapping, exact raw reports, failed runs and remaining gates.
3. `docs/MyPad-user-guide.md`: candidate operation and limits.
4. `final-stage-review/`: excerpt-only review and parent acceptance boundaries; exact requested response-model/route gate remains incomplete.
