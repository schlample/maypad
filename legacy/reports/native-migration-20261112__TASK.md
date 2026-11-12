# Authorized native migration

User decision: Continue implementing the full native route (2026-11-12 08:50 Asia/Shanghai).

Objective: Complete MyPad and its original acceptance tests; send the requested email only after the whole objective passes. No email has been sent.

Protected requirements: docs/MyPad-design-v1.md, SHA256 723864873252624a67cbffabd4088659b225c0dba8108700e75d6163cf028d08. Original A01-A16 scope and resource budgets remain in force. The previous Tauri implementation/installer remains retained.

Stages:

1. Native data/file/search/Markdown services and component evidence.
2. Complete native interface and actual integration workflows.
3. Installer/upgrade, original acceptance scenarios, full-app resources and independent parent review.

Route: C++17 Win32/Scintilla interface; Rust/SQLite private JSON ABI; fixed application search code in a private QuickJS helper; system RichEdit with inert generated RTF and bounded raster pictures. No WebView requirement, user macro/script/run interface, cloud/account or resident service.

Tests use exact marked disposable profiles and WS_EX_NOACTIVATE/bottom-Z-order windows. They do not inject keyboard/mouse input or claim physical IME/display readiness. Owned crash tests intentionally terminate only their own process.

Required GPT-6.1-Sol/Codex-Flow route/model verification remains incomplete. Existing reasoning-only reviews are useful limited feedback, not that required verified review.
