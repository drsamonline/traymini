# traymini Design

## Architecture Overview

- `src/core.rs`: pure data structures (`WindowInfo`, `WindowRect`), opacity validation/conversion, target resolution, auto-rule matching, digest helpers.
- `src/platform.rs`: safe wrappers over Win32 enumeration and window actions, autostart.
- `src/state.rs`: JSON state at `%APPDATA%\traymini\state.json` with `#[serde(default)]`, `sanitize()`, atomic writes, `.json.bad` recovery, test-mode write suppression. `tray_button` (default `true` via `default_tray_button`, including legacy JSON) controls the GUI title-bar overlay.
- `src/main.rs`: CLI frontend including `tray-button <on|off|status>` and `rule-apply [--dry-run]`; selftest checks default/legacy value and sanitize.
- `src/gui.rs`: Win32 GUI with tray icon/menu, hotkeys, auto-rule timer, and title-bar overlay:
  - `TrayMiniOverlayClass` popup window (`WS_POPUP`, `WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`) owned by the main window, painted with a down-arrow glyph.
  - `TIMER_OVERLAY` (150 ms) calls `update_overlay_position()`, which inspects `GetForegroundWindow()`, requires a visible, non-minimized window with `WS_CAPTION` (skipping shell and own windows), gets visible frame bounds via a once-cached `DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS)` pointer (`OnceLock`) with `GetWindowRect` fallback, and places the 24x22 button left of the standard caption buttons.
  - On click, the overlay hides the tracked foreground window via `platform::hide_window`, records it in state, saves, refreshes the window list and hides itself.
  - Tray menu item `Title-Bar Button: ON/OFF` calls `handle_toggle_tray_button()`, persisting state and enabling/disabling overlay+timer. In test mode the overlay and timer are never created.

## Safety & Invariants

1. **Test Mode Isolation**: state is never created/modified when `TRAYMINI_TEST_MODE=1`, `GUI_TEST_MODE=1`, or `--selftest` is active; the overlay is disabled.
2. **No Orphaned Hidden Windows**: on interactive exit (`WM_DESTROY`), all hidden-to-tray windows are restored.
3. **Bounded Opacity**: opacity is clamped to `20%..=100%`.
