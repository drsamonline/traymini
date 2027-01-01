# traymini Implementation Plan

## Milestones

1. **Project Scaffolding & Core Domain**: release profile, core types/matching/opacity/digests with tests.
2. **State Persistence**: atomic state, `.json.bad` fallback, test-mode write suppression with tests.
3. **Win32 Platform Layer**: enumeration, window actions, autostart.
4. **CLI Binary**: flags and window management subcommands.
5. **Win32 GUI Binary**: tray icon, hotkeys, auto-rules, test-mode exit.
6. **Gap Implementation (1.0.0)**:
   - Title-bar tray button overlay on the foreground window, with a positioning timer and click-to-hide.
   - `tray-button <on|off|status>` CLI and tray-menu toggle; `tray_button` state field (default on) and selftest coverage.
   - Overlay disabled in test mode; version bumped to `1.0.0`.
7. **Review & Enhancement Pass (2026-12-25)**:
   - Cache the `DwmGetWindowAttribute` function pointer with `OnceLock` to avoid a `LoadLibraryW` reference leak on every overlay timer tick.
   - Add `rule-apply [--dry-run]` preview (lists matching windows without hiding or saving state).
8. **Verification & Documentation**: tests, clippy, release build, CLI checks, GUI test-mode guard, clean-room scan, docs update.
