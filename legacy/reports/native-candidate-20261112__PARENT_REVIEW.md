# Parent checks

Reviewed the actual C++ lifecycle against Scintilla's document reference contract. Application-owned references survive switching; inactive close drops its own reference; active close drops the app reference then selection change drops the control reference; final close releases app references and destroys the control before unloading the DLL.

Executed x64 MSVC build and hidden component verification. Independently computed Python expected UTF-8 fixture hashes and compared them with actual engine reads. Executed bounded no-activation component measurements; all23 owned processes exited normally, with equal created/released app-owned document-reference counters. Read full PDH PID coverage and private commit separately. Rechecked all23 protected file hashes.

One harness-only syntax correction (`else30` -> `else 30`) was needed before measurement could run; no failed benchmark execution is represented as successful. Final source/binary hash is recorded in REPORT.md. Component verification was rerun after the no-activation/bottom-z-order startup change.

Scope accepted: native-control diagnostic only. Whole MyPad acceptance, physical IME, Markdown resource budget and exact requested review-model identity remain unaccepted. Original candidate and requirements remain intact. No automatic completion email authorized by these scoped results.

Final excerpt-only stage feedback received: diagnostic delivery is supported; keep the initialization endpoint, component workload, app-reference counter scope and periodic foreground-observation boundary. Do not infer whole-product performance or leak freedom. Parent independently checked raw results and preserved hashes; actual review model/provider route still not verified.
