# Parent review - native migration

Status: Work in progress; not overall accepted; no email sent.

Parent checked actual release DLL calls, independent SQLite body/identity reads, actual Scintilla buffer reads, actual RichEdit formatting/table/link/picture objects, helper process termination/restart, normal process exit and release hashes. Component assertions do not replace full product acceptance.

Protected baseline: 23 original design/source/installer files independently hashed unchanged at 2026-11-12 10:39 Asia/Shanghai. The original requirement hash is recorded in TASK.md.

Applied review findings:

- Handles are never reused; each in-flight operation holds its context; close disables watcher HWND notification and cancels backup.
- Save completion is bound to document ID and the captured body/format/path/fingerprint; later edits remain dirty.
- Search replies are guarded by request generation, document identity/content generation/current document. Query/options/tab changes cancel old requests. Only owned private helpers are terminated.
- Cache eviction is restricted to acknowledged inactive buffers; old acknowledgements do not confirm new versions. Eviction clears owned native pointers and reloads persisted body.
- Backup uses a separate read-only connection/thread and a cancellable native copy loop. Writer commits do not wait on the backup queue.
- RichEdit picture callback permits StaticDib only, with in-memory IStorage and closed COM ownership. Object count is necessary but not visual/pixel proof.

Evidence at 11:10 Asia/Shanghai:

- 31 Rust unit tests; 8 actual ABI integration checks; 5 private search-worker checks; 8 native RichEdit component checks.
- 31 full native integration checks on the previous test build, including exact 30-body/restart, file recovery/save, native search replacement/undo/stale/timeout, cross-document results, zero-length emoji navigation, cache reload and trash. Additional storage/conflict/large-file tests are running; do not claim their outcome yet.
- Recovery tests: acknowledged exact body/cursor and a 220-step streaming sample survived owned termination; actual native reopen matched SQLite. Zero observed unconfirmed steps in that one sample is not a zero-loss guarantee.
- Isolated actual NSIS upgrade over retained 0.1.1 executable bytes, using a copied historical real-app-produced 6-document profile, passed installed hashes, source bodies/settings/cursor and registry/unknown-file preservation. This is not a clean-Windows physical installation proof.

Performance:

- Full native GUI build 2021ff1b...: blank/30-draft/mixed-200KiB-Markdown private working set 5.051/11.273/14.922 MiB; private commit 19.434/29.223/31.184 MiB; idle normalized CPU 0.0176435% over 60.094s; 20 warm automated-control-ready samples P95 594ms. These measurements belong to that hash; the final candidate must be remeasured.
- Initial actual-control latency: switch P95 80.0165ms, scripted edit+UpdateWindow P95 72.3506ms, literal query 375ms.
- Targeted round 1: switch 58.3018ms, input 49.9623ms, search 359ms.
- Targeted round 2: switch 45.122ms, input 5.6271ms, search 343ms. Search still fails the original 300ms target. Two rounds are retained; return to search-process architecture review rather than relabeling or silently relaxing the budget.

Unfinished gates: search latency, final package resource retest, physical native dialogs/keyboard/Chinese IME, screenshot/layout/picture geometry QA, OS-reboot cold start, clean-environment installation and verified required review model/route. Remaining product details must be audited against the entire original scope before completion.

11:13 update: actual native integration suite now passes 39 checks, including real SQLite FULL -> preserved unacknowledged 2MiB buffer -> restored capacity -> exact retry; actual save-conflict callback preserving external disk bytes/local SQLite recovery; editable 10MiB long-line control with wrapping disabled; explicit rejection of 51MiB file. Raw run: app-drafts-20261112T111056/result.json. A test-only lambda closure compile typo was corrected before this run; that build failure was not counted as a passed check.

The bounded reasoning-only architecture reassessment recommends a long-lived private helper before replacing the search engine. This is a new execution-architecture selection experiment after the two retained optimization rounds, not a third micro-optimization or a pass. Preserve the exact search bundle, per-process/request generations, cancellable timeout, atomic replacement and UI/version checks. Measure initial helper readiness in startup and all helper memory; explicitly test cold rebuild after cancel/timeout, repeated queries, stale A-B-A results and quit. A faster warm result alone is insufficient. No persistent-helper implementation has been made yet.

CUA: first observation selected an already expired timed test window. A fresh 120-second native visual case then returned accessibility menus/search/table/link correctly; screenshot returned FrameArrived timed out, refreshed retry returned window capture timed out. No app input was issued; the owned window closed normally through its test finish marker. Do not infer a locked desktop from this evidence.

Final candidate evidence (11:20): 39-check run and installed/benchmark EXE all match f9fd8735...; package 2,546,168 bytes. Current full-app private WS 5.156/11.473/14.059 MiB, commit19.543/29.547/33.820 MiB; CPU0.00650868%60.016s;20warm automated-readyP95750ms,max1953ms. Five current-package literal searches375/375/359/422/375ms all fail300ms. Latest streaming crash observed220inputsteps,219committed,1unconfirmedstep lost; confirmedprefix and exact native reopen passed. No whole acceptance/email.
