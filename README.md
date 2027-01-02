# traymini

<!-- visual:start -->
<p align="center">
  <img src="assets/readme/card.svg" alt="traymini: Window manager: hide to tray, always-on-top, opacity, auto-rules and hotkeys" width="100%">
</p>
<!-- visual:end -->

**Tests:** 11 passed — `cargo test`, run in CI.


**Page:** https://drsamonline.github.io/traymini/


[![licence](https://img.shields.io/badge/licence-PolyForm%20Noncommercial%201.0.0-blue)](LICENSE) [![language](https://img.shields.io/badge/language-rust-orange)](#build) [![platform](https://img.shields.io/badge/platform-windows%2010%20%2F%2011-lightgrey)](#build)

`traymini` is a standalone 64-bit Windows utility for managing top-level windows from both the command line (`traymini.exe`) and a native Win32 GUI (`traymini-gui.exe`).

## Features

- **Window Enumeration**: Enumerates visible (or all) top-level windows via Win32 APIs.
- **Window Operations**: Minimize, maximize, restore, hide to tray, show from tray, toggle always-on-top, and set opacity (`20%` to `100%`).
- **Flexible Target Matching**: Match windows by exact HWND (hex or decimal), PID, or case-insensitive title substring.
- **Title-Bar Tray Button**: When enabled, the GUI shows a small overlay button on the top-right of the foreground window's title bar (left of the standard caption buttons). Clicking it hides that window to the tray. Configure with `tray-button <on|off|status>` or toggle it from the tray menu (`Title-Bar Button: ON/OFF`). Disabled automatically in test mode.
- **Auto-Rules**: Saved title/process patterns hide matching windows; GUI watcher runs every 2000 ms. `rule-apply [--dry-run]` previews matching windows without hiding them.
- **Global Hotkeys (GUI)**: `Ctrl+Alt+M` hide foreground to tray, `Ctrl+Alt+R` restore last, `Ctrl+Alt+B` boss key.
- **System Tray**: `Shell_NotifyIconW` icon with restore on double-click, context menu and balloon; hidden windows restored on exit.
- **Persistent State**: `%APPDATA%\traymini\state.json` with atomic temp-file writes, CRC32 integrity, `serde(default)` and `.json.bad` fallback. `tray_button` defaults to `true`, including for older state files without the field.
- **Pure Win32 GUI**: Dark-slate `700x550` interface with flat/owner-drawn buttons, GroupBoxes, ComboBoxes, live list, tooltips, status bar.

## Building

```powershell
cargo test
cargo clippy --all-targets --release -- -D warnings
cargo build --release
```

## CLI Usage

```powershell
traymini --version
traymini --check
traymini --selftest
traymini list [--all] [--json]
traymini hide <target>
traymini show <target>
traymini minimize <target>
traymini maximize <target>
traymini restore <target>
traymini restore-all
traymini topmost <target> <on|off>
traymini opacity <target> <percent>
traymini rule-add <pattern>
traymini rule-remove <pattern>
traymini rule-list
traymini rule-apply [--dry-run]
traymini tray-button <on|off|status>
traymini autostart <on|off|status>
```

## License

PolyForm Noncommercial License 1.0.0. See [LICENSE](LICENSE).

---

## Support

**Sponsor:** [GitHub Sponsors](https://github.com/sponsors/drsamonline) · [Ko-fi](https://ko-fi.com/matneo) · [PayPal](https://paypal.me/drsohilmomin?locale.x=en_GB&country.x=IN) · [books](https://www.amazon.com/stores/author/B08ZT331LY/allbooks) · UPI `drsohilboi@ybl` — free, offline, no account

Nothing is gated behind it: no accounts, no tracking.
