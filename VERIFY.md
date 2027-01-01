# Verification Report (`traymini`)

## Build & Quality Gates

- `cargo test`: **11 passed, 0 failed**
- `cargo clippy --all-targets --release -- -D warnings`: **0 warnings**, exit code `0`
- `cargo build --release`: **0 warnings**, exit code `0`

## Runtime & Binary Verification

- `target\release\traymini.exe`: **287,232 bytes**
- `target\release\traymini-gui.exe`: **278,528 bytes**
- `traymini.exe --version`: `traymini 1.0.0`
- `traymini.exe --check`: `traymini 1.0.0 check OK` (4 visible windows, autostart off)
- `traymini.exe --selftest`: `selftest PASSED (0 failures, 4 live visible windows)` (includes tray-button default/legacy/sanitize checks)
- `tray-button` checks with a temp APPDATA:
  - default `status`: `Title-bar tray button is on`
  - `off`: disabled message; `status`: `off`
  - `on`: enabled message
  - `bogus`: usage error, exit 2
- `rule-add notepad.exe` then `rule-apply --dry-run --json`: `{"ok": true, "command": "rule-apply", "message": "Dry run: 0 window(s) match auto-rules"}` (exit 0); `rule-list` showed 1 rule; dry-run did not hide windows or save state.
- `TRAYMINI_TEST_MODE=1 GUI_TEST_MODE=1 traymini-gui.exe`:
  - Exit code `0`; temp APPDATA absent; real `%APPDATA%\traymini` absent
- Clean-room keyword scan across `src/`, `docs/`, `*.md`, `Cargo.toml`: **0 hits**.

## Not Verified

- GUI visual test (isolated temp APPDATA, temp Notepad window): Refresh listed 7 windows including Notepad; Apply Rules with 0 rules showed `Applied auto-rules: hid 0 window(s)`; selecting Notepad (`0x8C0390`) and clicking Hide to Tray hid it (pill `1 IN TRAY`, status `Hid 1 window(s) to tray`, state.json had 1 hidden window, Notepad had no visible window); Restore brought it back (`Restored 1 window(s)`, Notepad on-screen, state.json hidden_windows empty). The title-bar overlay button, tray icon menu, hotkeys, opacity/topmost/auto-start and real rule add/apply were not exercised; overlay is intentionally not created in test mode.
