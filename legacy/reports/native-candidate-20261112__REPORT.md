# Native text-control candidate diagnostic

Status: **component verified; full MyPad goal NOT complete**.

This job was prepared after the existing Tauri candidate exceeded the original startup and Markdown memory budgets. It validates a small native text-control host; it does not replace the application or relax any product requirement. The user was asked whether to migrate the full interface or first try the existing candidate; no answer is assumed.

## What was built

An x64 C++ Win32 host with official Scintilla5.6.9 DLL, one editor control and up to30 document buffers. EXE270,336 bytes; DLL1,132,392 bytes. No Rust/SQLite service, draft UI, full search UI, file dialogs, Markdown renderer, menus or installer were integrated. This C++ diagnostic does not determine the final application's language split.

Files: `native_probe.cpp`, `build.ps1`, `validate.py`, `benchmark.py`, `bin/native_probe.exe`, `bin/Scintilla.dll`, `SCINTILLA-LICENSE.txt`.

## Actual component verification

`component-validation.json`:10 component checks passed. The parent read Scintilla's actual buffers and independently matched30 SHA256 values against generated50KiB fixtures, plus the UTF-8 Chinese/emoji sample. Tested100 pointer switches, grouped two-operation undo/redo, Unicode literal byte-position search, inactive document closure and active closure followed by correct next buffer.30 application-owned references created and30 released; window/control destroyed before unloading the DLL.

Balanced counters plus source contract review support the exercised lifetime paths; they are not a general heap-leak proof. These are in-process editor API tests, not physical keyboard or IME tests.

## Diagnostic measurements

Source: `runs/20261112T083647/result.json`.

| Component-only metric | Observed |
| --- | ---: |
| Warm initialization P95,20 samples after initial launch | 212.963ms |
| Blank private working set / private commit | 1.809 /2.430MiB |
|30x50KiB buffers, all visited, private working set / commit | 6.863 /7.469MiB |
| Independent native buffer hashes checked in memory cases | 1 blank +30 text buffers |
| Normal process exits verified |23 |

Readiness means native control creation, synchronous paint/message dispatch and a ready report reaching the parent. It excludes full application services and physical input. Windows use `WS_EX_NOACTIVATE`, bottom Z-order and `SWP_NOACTIVATE`; no keyboard/mouse input or foreground restoration APIs were used. Periodic self-check did not observe the prototype acquiring foreground. This does not constitute physical desktop usability acceptance.

Memory uses the same corrected full-process Windows PDH private-working-set sampler as the main comparison,10 seconds after initialization. The no-activation/bottom-window condition and smaller workload differ from the full Tauri product. Do not present these numbers as a predicted final MyPad resource budget or a direct startup speed ratio against Notepad++/Tauri.

## Parent preservation checks

The23 files recorded in `baseline.json` retain their hashes, including the protected original design, app source and existing installer. No original Notepad++ files or user draft profiles were modified. All owned diagnostic processes exited. The existing candidate installer is unchanged.

Prototype EXE SHA256: `835c958d6b10d5916596637dfbd106c9a13dfa76dc42ef6eb4459b2cb83e1c54`.

Scintilla DLL SHA256: `15e48bd363335c63be69cc0709e5275e301e122f44ad18390f4d16047657dbc9`.

Official dependencies: [source](https://www.scintilla.org/scintilla569.zip), [SciTE full x64 package containing Scintilla.dll](https://www.scintilla.org/wscite569.zip), [API contract](https://www.scintilla.org/ScintillaDoc.html), [license](https://www.scintilla.org/License.txt). Download-content hashes are in `TASK.md`; they are not represented as independently verified publisher signatures. Only DLL, headers and license were extracted; SciTE was not executed.

## Decision and remaining work

The small native-control layer is a viable candidate for further integration. It does not prove that full draft persistence, current search semantics, Markdown, failure recovery, Chinese IME, OS dialogs, installation and all original performance gates will pass. The Markdown280MiB and startup1s goals remain unchanged. Full-interface migration requires the route decision requested from the user; it has not begun.

Exact requested GPT-6.1-Sol/Codex-Flow review identity is still unverified. Limited excerpt-only planning feedback was applied, particularly reference lifetime, independent buffer reads and no-activation protection. Parent runtime and file checks are separate from that feedback. No passed-completion email has been sent.
