# MyPad native candidate - 2026-11-12

Outcome: an installable native 0.2.0 candidate is implemented. Original full acceptance is incomplete; no passed-completion email sent. User authorized the native route at 08:50 Asia/Shanghai.

Candidate: `output/releases/native-0.2.0-candidate/MyPad_0.2.0_x64-native-setup.exe` (2,546,168 bytes), plus portable archive and exact manifest. EXE SHA256 f9fd873559aa1344e484addd22fe90bb88c94b7d3b2a5ff1db42a31ca1f09447. Installer SHA256 099aea486d56f6b4789e7e653a32a26ee7f58c53cc0e06c0c80533ba2c831060.

Implemented: Win32/Scintilla GUI, Rust SQLite/file service, quiet exclusive workspace lease, async serial persistence with version acknowledgement, tabs/sidebar/draft search/trash, file/encoding/save/conflict/watch, actual cancellable private search helper, native RichEdit Markdown views/highlighting/pictures, themes, independent cancellable backup and per-user installer. Retained Tauri implementation/design/installer remain unchanged.

Actual current-candidate evidence:

| Area | Result / raw evidence |
| --- | --- |
| Native GUI integration | 39 checks pass; `app-drafts-20261112T111056/result.json` |
| SQLite/ABI | 8 checks pass; `abi-20261112T105716/result.json`; same core DLL as current candidate |
| Core unit tests | 31 pass in native build tool output; actual image tests and backup/watcher/search/file/store tests included |
| Private helper / RichEdit components | 5 and 8 checks pass; earlier component results support their stated scope only |
| Current installed candidate | 3 upgrade/preservation checks pass; `installer-20261112T111539/result.json` |
| Current crash recovery | Acknowledged body/cursor exact; streaming220 steps/219 committed/1 unconfirmed step lost; exact native reopen; `recovery-20261112T111539/result.json` |
| Full-app current resources | `full-native-benchmark-20261112T111605/result.json` |
| Current latency, 5 groups | `final-latency-summary.json` |

Current resource results: blank/30 visited drafts/30 drafts then200KiB Markdown private working set5.156/11.473/14.059MiB; private commit19.543/29.547/33.820MiB. Windows PDH target-PID coverage verified. Normalized idle CPU0.00650868% over60.016s.20 warm automated control-ready P95750ms, max1953ms. This does not prove physical keyboard readiness or reboot-cold time.

Five groups of100 native API switch and edit+UpdateWindow samples: pooled switchP9543.1486ms, editP9512.5122ms. All five literal first-batch-plus-total queries375/375/359/422/375ms fail the original300ms target. Initial and both targeted optimization rounds remain preserved. A bounded search-process architecture reassessment recommends a persistent helper experiment; no such implementation is included in this candidate.

Original acceptance coverage:

| Gate | Current boundary |
| --- | --- |
| A01/A02 | Native30 bodies, tab order, active document/cursor and normal reopen pass programmatically |
| A03/A04 | Owned termination/SQLite integrity/confirmed prefix/exact native reopen pass at observed pacing; loss of unconfirmed input explicitly reported |
| A05 | Scratch close/trash/restore data and virtual lists pass; physical clicks pending |
| A06/A07/A08 | Actual native captures/selection/one undo/stale/timeout/restart/zero-emoji/cross-document result jump pass; full option and cancel/rebuild matrix still to audit |
| A09 | Unicode paths/text and file encodings proven; physical Chinese IME and OS clipboard/dialog flow pending |
| A10 | Actual native Markdown three views/theme preserve source; geometry/pixels/layout and physical preview interaction pending |
| A11/A12 | Independent disk/SQLite exact checks, real FULL retry and file conflict pass; native modal UX still pending |
| A13 | Editable10MiB long line and51MiB rejection pass |
| A14 | Native dependencies and owned normal exits checked; clean offline environment and complete helper lifecycle matrix pending |
| A15 | Memory/automated startup/idle CPU/scripted switch-edit results recorded; search FAIL, physical input/reboot-cold unverified |
| A16 | Actual isolated NSIS over retained0.1.1bytes and historical6-document data-copy preservation passes; clean-Windows physical installation pending |

Product-detail audit remains required, including Markdown list continuation/format insertion controls, word/selection count and small-window/native-dialog/theme/shortcut usability. Do not infer full original feature completion solely from the39 tests.

CUA selected the actual native window and read menus/search/Markdown table/link accessibility successfully. Screenshot failed twice with FrameArrived/window capture timeout; no input was issued and the isolated window exited normally. No locked-desktop claim made.

Required actual GPT-6.1-Sol/Codex-Flow model/route verification remains incomplete (metadata probe URLError). Limited reasoning-only reviews were applied and are not substituted for that gate. Goal remains active, not complete.
