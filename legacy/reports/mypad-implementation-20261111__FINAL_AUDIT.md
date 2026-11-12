# MyPad 0.1.1 acceptance audit

Overall status: **INCOMPLETE. No passed-completion email sent.**

The original requirements remain `docs/MyPad-design-v1.md`, SHA-256 `723864873252624a67cbffabd4088659b225c0dba8108700e75d6163cf028d08`. Performance budgets have not been relaxed. A successful integration scenario does not imply that its performance budgets, physical UI, or the whole application passed.

## Candidate and evidence boundaries

Current installed executable SHA-256: `646c6c78d87479edc10834e732bb03311c24a96940435d7f59b00fa624ae5590`. This candidate moves all Store IPC operations to a blocking thread pool, retaining a single writer Mutex, the frontend submission queue, version checks and acknowledgement after commit.

The previous candidate `75e0e16e870953cbe9f92396fe982b1baa6e1e791b172deacb2a84c5e823a4db` passed roundtrip27, 500-draft6 plus restart3, large-file16 and process-proxy-offline6 checks. Those reports remain historical evidence and are not automatically transferred to the current candidate. Current-candidate native function and resource results will be recorded below after execution.

Browser regression: 34 checks in seven `output/playwright/*-final.log` files passed. An earlier acceptance batch timed out without a located condition; after adding condition/state diagnostics it passed twice. The timeout is not asserted to have a proven product cause. Separate 500-row virtual-list browser test passed4 checks. These tests exercise browser storage; native file and SQLite acceptance use separate installed-app tests.

Frontend unit tests23 passed; Rust tests18 passed after the storage thread-boundary correction. Release frontend and x64 NSIS builds passed. Test output and installed hashes are checked by the parent; excerpt-only review does not replace them.

## Requirements mapping

| ID | Current conclusion | Evidence and remaining boundary |
| --- | --- | --- |
| A01 | Current automated30-draft flow passed | `native-acceptance-performance-20261112T081224/result.json`:30 real50KiB drafts created and visited,100 cached switches.500-draft stress remains separately incomplete. |
| A02 | Current upgrade passed; bulk restart blocked | `native-upgrade-20261112T034103/result.json`: actual old-app data,6 documents, nondefault settings and active cursor preserved.500-draft restart has previous-candidate evidence only. |
| A03 | Current scoped check passed | `native-recovery-20261112T034607/result.json`: exact acknowledged body in SQLite and restarted native editor,75 complete records. Actual script pacing was~1s/step. |
| A04 | Partial; consistency passed at observed pacing | Normal and locked current runs restored exact confirmed SHA without half records.75 steps took74.141s normal /74.454s locked; these are not high-rate continuous-input latency tests. Earlier30s timeouts retained. |
| A05 | Partial | Current native trash/restore passed; current evicted-close500-draft check was blocked by a preceding frame timeout. Browser cache-close test passed. |
| A06 | Automated checks passed | Search unit cases plus browser replacement/selection/undo and escaped/regex contracts. OS keyboard/IME is separate. |
| A07 | Automated checks passed | Worker timeout, stale results, zero-length emoji navigation/replacement, delayed persistence/cache races; no half replacement on operation failure. |
| A08 | Browser checks passed | Searches current unsaved buffers, result navigation and pagination beyond1000. |
| A09 | Partial; physical IME blocked | Unicode paths/emoji/formats have native evidence on previous candidate and unit coverage. Physical Chinese IME input has not been established. |
| A10 | Browser checks passed | Plain text / Markdown views preserve original text, table rendering, raw HTML filtering, delayed lazy-load cursor race and preview-only new-tab race. |
| A11 | Current automated pipeline passed | Current native original-file fingerprint stayed unchanged until explicit save; recovery body independently read from SQLite. OS picker interaction is separate. |
| A12 | Automated fault pipelines passed; physical UI partial | Current native external-replacement race, read-only failure and real SQLite capacity limit/retry passed. Locked kill preserved acknowledged baseline. Injected capacity is not a physically full filesystem. |
| A13 | Current frame-dependent test blocked | Current run failed at its first animation-frame wait. Previous native10MiB short/long lines,12MiB Chinese, cache reload/undo and >50MiB rejection passed with original hashes preserved; not transferred as a current pass. |
| A14 | Current scoped automated check passed | `native-acceptance-offline-20261112T034603/result.json`: core local file/edit/Worker/lazy preview/SQLite test used a verified unusable process-only proxy, then normal close with no owned children. Not a physical adapter-disconnect test. |
| A15 | Failed budgets; partial measurements passed | Final installed warm P951925.845ms>1000ms and mixedMarkdown518.543MiB>280MiB. Blank88.141MiB,30drafts161.387MiB,switchP9517.5ms,scriptededitP9517ms,searchmax85.4ms passed scoped budgets. No5 OS-reboot cold samples or physical IME responsiveness proof. |
| A16 | Partial | Current actual0.1.0->0.1.1 upgrade passed. Existing-WebView2 machine tested; clean missing-WebView2 machine not tested. Download-bootstrapper configuration and offline prerequisite path documented. |

## Outstanding external and workflow gates

- Native Computer Use read the app accessibility tree, but two refreshed attempts to activate the installed app for Ctrl+O failed. Inputs stopped after the failed recovery. Physical IME and OS file pickers remain unverified; no alternate UI route was used after that stop.
- Startup budget choice (keep<=1s and investigate a native candidate, or accept about2s) was asked and has no user answer. Do not infer permission to change the budget or undertake a full rewrite.
- Five fresh user-data directories are not five OS reboots. No workstation reboot was performed.
- Exact GPT-6.1-Sol response model and Codex-Flow route were not verified. `final-stage-review/` records limited reasoning feedback and parent review, not a verified-model pass.
- Local UNC canonical spelling has unit coverage; no live SMB/UNC file IO was tested.

## Storage and operation limits

Formal daily snapshots: at most7, total512MiB. A new staging snapshot may temporarily add another512MiB. Existing draft data and unknown files are protected; oversized or failed backups return an error. This is local recovery, not off-host disaster recovery.

Replace output is limited to50Mi UTF-16 code units to bound allocation; this differs from the50MiB UTF-8 file loading boundary. Inputs and original text remain unchanged when the limit is exceeded.

## Final installed results

- `native-upgrade-20261112T034103/result.json`: passed4 upgrade checks,6 documents/settings and active cursor preserved.
- `native-acceptance-roundtrip-20261112T034417/result.json`: passed27 checks, parent verified native file bytes, protected original and SQLite recovery bodies.
- `native-recovery-20261112T034227/result.json`: locked case passed consistency checks;75 input steps took74.454 seconds, acknowledged baseline only. This does not establish normal sustained-input autosave latency.
- `native-acceptance-bulk-drafts-20261112T034432/result.json`: FAILED after1 initial check, `No animation frame within 2 seconds`. Previous-candidate bulk result cannot be treated as a current pass. No window activation or runtime flags were used to bypass the native UI blocker.
- `native-acceptance-large-files-20261112T034557/result.json`: FAILED after1 initial check with the same animation-frame timeout.
- `native-acceptance-offline-20261112T034603/result.json`: passed6 checks, independently verified blocked process proxy, exact local file and SQLite body, normal close and owned child exit.
- `native-recovery-20261112T034607/result.json` and `input-locked-false.json`: normal case exact acknowledged SHA restored,75/75 complete records, zero observed lost records. Actual input74.141 seconds; no fast-input claim.
- `native-acceptance-performance-20261112T034726/result.json`: failed at the frame wait after the30-draft checkpoint. Its memory JSON has private working set null; USS108.223MiB is not a substitute. No memory budget pass is inferred.
- `benchmark-memory-blank-20261112T034759/result.json`: actual full process-group private working set71.359MiB, private commit118.797MiB, idle CPU0.102728% machine-normalized over60.297s. Private WS source is the full-coverage CIM counter fallback.
- `benchmark-startup-blank-20261112T034916/result.json`:20 warm launches, P951925.845ms (FAIL versus1000ms). Five fresh-profile launches1661.205-1765.982ms are not OS-reboot cold launches. WebView2 in these measurements was157.0.4341.42.
- `benchmark-memory-blank-20261112T080912/ui-complete.json`: refreshed desktop recheck. Ctrl+O input returned without observed picker; screenshot then failed with `FrameArrived timed out`, and refreshed selection/retry failed with `window capture timed out`. Inputs stopped. Runtime had updated to157.0.4341.46; no physical IME or picker pass claimed.
- `memory-counter-regression.json`: sampling helper fixed same-name wildcard-array entries being overwritten. Four owned same-named Python processes all counted after correction; before correction only one was found. Product binary unchanged. Earlier successful CIM fallback values remain distinct from failed PDH/null samples.

- `native-acceptance-performance-20261112T081224/result.json`: full scenario completed9 checks. All seven owned PIDs covered by corrected PDH sampler.30drafts161.387MiB passed220; mixedMarkdown518.543MiB FAILED280. Independent USS518.285MiB corroborates the scale without substituting for private working set. SwitchP9517.5ms, scripted edit-to-frameP9517ms, searchmax85.4ms passed their scoped budgets. Runtime157.0.4341.46. Earlier frame timeout retained; its root cause is not proven.
- `benchmark-memory-blank-20261112T081256/result.json`: blank full-group private working set88.141MiB, private commit138.664MiB, corrected PDH source. No CPU interval in this run; the60-second CPU value above is from the earlier scoped run.
- `native-acceptance-bulk-drafts-20261112T081402/result.json`: FAILED independent strict-body comparison after6 frontend assertions. Parent read all501 SQLite records: three generated documents had additional `h`, `he`, `和` prefixes while the user was replying. This is consistent with live-input interference, not proof of the source of every byte or a validated data-loss defect. Retain this run as contaminated/inconclusive, not passed. Following large/recovery cases in that batch did not execute after the failure. No further GUI test launches during active user typing.
- `notepadpp-comparison-20261112T081627/result.json`: installed8.8.5 x86, no plugins, isolated settings. Blank16.184MiB,30 generated file arguments21.602MiB,200KiB Markdown SOURCE17.059MiB. Do not equate source-only with MyPad preview or claim equivalent tab visitation/architecture. Protected existing configuration/session hashes unchanged; all own test processes exited. See `docs/MyPad-vs-NotepadPlusPlus.md`.

Current pass gate remains false. No background tests remain running; no passed-completion email sent. Startup/Markdown route choice and working native desktop verification are unresolved. The user requested comparison before choosing a route; no budget change or full rewrite is inferred from that request.
