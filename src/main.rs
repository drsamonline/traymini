use serde::Serialize;
use std::process;
use traymini::core::{
    alpha_to_percent, compute_integrity_digest, find_matching_windows, matches_auto_rule,
    percent_to_alpha, validate_opacity, WindowInfo, WindowRect,
};
use traymini::platform;
use traymini::state::{
    is_test_mode, load_state, load_state_from_path, save_state, save_state_to_path,
    state_file_path, AppState,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Serialize)]
struct CliResult {
    ok: bool,
    command: String,
    message: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    windows: Vec<WindowInfo>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    rules: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    autostart: Option<bool>,
}

impl CliResult {
    fn msg(ok: bool, command: &str, message: impl Into<String>) -> Self {
        Self {
            ok,
            command: command.to_string(),
            message: message.into(),
            windows: Vec::new(),
            rules: Vec::new(),
            autostart: None,
        }
    }

    fn with_windows(
        ok: bool,
        command: &str,
        message: impl Into<String>,
        windows: Vec<WindowInfo>,
    ) -> Self {
        Self {
            ok,
            command: command.to_string(),
            message: message.into(),
            windows,
            rules: Vec::new(),
            autostart: None,
        }
    }
}

fn print_usage() {
    println!(
        "traymini {} - Windows tray minimizer, topmost, and opacity utility\n\n\
         USAGE:\n  \
           traymini [OPTIONS] <SUBCOMMAND>\n\n\
         OPTIONS:\n  \
           --version          Print version information\n  \
           --check            Verify Win32 enumeration and configuration\n  \
           --selftest         Run built-in self-tests without modifying user state\n  \
           --json             Emit JSON output\n  \
           -h, --help         Print this help message\n\n\
         SUBCOMMANDS:\n  \
           list [--all]                 List visible top-level windows (or all)\n  \
           hide <target>                Hide matching window(s) to tray state\n  \
           show <target>                Show/restore hidden window(s)\n  \
           minimize <target>            Minimize matching window(s)\n  \
           maximize <target>            Maximize matching window(s)\n  \
           restore <target>             Restore matching window(s)\n  \
           restore-all                  Restore all windows hidden to tray\n  \
           topmost <target> <on|off>    Set always-on-top state\n  \
           opacity <target> <percent>   Set window opacity (20..100)\n  \
           rule-add <pattern>           Add auto-minimize rule (title/process)\n  \
           rule-remove <pattern>        Remove auto-minimize rule\n  \
           rule-list                    List configured auto-minimize rules\n  \
           rule-apply [--dry-run]       Apply auto-minimize rules to live windows (or preview)\n  \
           tray-button <on|off|status>  Configure extra title-bar tray button in GUI\n  \
           autostart <on|off|status>    Manage Windows startup entry",
        VERSION
    );
}

fn emit_output(json_mode: bool, result: &CliResult) {
    if json_mode {
        match serde_json::to_string_pretty(result) {
            Ok(s) => println!("{}", s),
            Err(e) => eprintln!("{{\"ok\":false,\"error\":\"{}\"}}", e),
        }
    } else if !result.windows.is_empty() {
        println!(
            "{:<12} {:<7} {:<20} {:<20} {:<5} {:<4} {:<7} TITLE",
            "HWND", "PID", "PROCESS", "BOUNDS", "TOP", "OP%", "STATE"
        );
        for w in &result.windows {
            let st = if w.hidden_to_tray || !w.visible {
                "hidden"
            } else if w.minimized {
                "min"
            } else if w.maximized {
                "max"
            } else {
                "normal"
            };
            let top = if w.topmost { "yes" } else { "no" };
            let proc_name = if w.process_name.is_empty() {
                "-".to_string()
            } else if w.process_name.len() > 19 {
                format!("{}...", &w.process_name[..16])
            } else {
                w.process_name.clone()
            };
            let bounds = format!(
                "{}x{}@{},{}",
                w.rect.width(),
                w.rect.height(),
                w.rect.left,
                w.rect.top
            );
            println!(
                "{:<12} {:<7} {:<20} {:<20} {:<5} {:<4} {:<7} {}",
                w.hwnd_hex(),
                w.pid,
                proc_name,
                bounds,
                top,
                w.opacity,
                st,
                w.title
            );
        }
        println!("\n{}", result.message);
    } else if !result.rules.is_empty() {
        for (idx, r) in result.rules.iter().enumerate() {
            println!("  {}. {}", idx + 1, r);
        }
        println!("\n{}", result.message);
    } else {
        println!("{}", result.message);
    }
}

fn run_check(json_mode: bool) -> i32 {
    let wins = platform::enumerate_windows(false);
    let state_path = state_file_path()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "<unset>".to_string());
    let res = CliResult {
        ok: true,
        command: "check".to_string(),
        message: format!(
            "traymini {} check OK: {} visible windows enumerated, autostart: {}, state path: {}",
            VERSION,
            wins.len(),
            if platform::is_autostart_enabled() {
                "on"
            } else {
                "off"
            },
            state_path
        ),
        windows: Vec::new(),
        rules: Vec::new(),
        autostart: Some(platform::is_autostart_enabled()),
    };
    emit_output(json_mode, &res);
    0
}

fn run_selftest(json_mode: bool) -> i32 {
    let mut errors = Vec::new();

    if validate_opacity(19).is_ok() || validate_opacity(101).is_ok() {
        errors.push("opacity bounds validation failed".to_string());
    }
    if percent_to_alpha(20) != 51 || percent_to_alpha(100) != 255 {
        errors.push("percent_to_alpha mapping failed".to_string());
    }
    if alpha_to_percent(255) != 100 || alpha_to_percent(51) != 20 {
        errors.push("alpha_to_percent mapping failed".to_string());
    }

    let sample = vec![WindowInfo {
        hwnd: 0xABCD,
        pid: 1234,
        process_name: "selftest.exe".to_string(),
        title: "SelfTest Window".to_string(),
        class_name: "TestClass".to_string(),
        visible: true,
        minimized: false,
        maximized: false,
        topmost: false,
        opacity: 100,
        rect: WindowRect::default(),
        hidden_to_tray: false,
    }];
    if find_matching_windows(&sample, "0xABCD").len() != 1
        || find_matching_windows(&sample, "1234").len() != 1
        || find_matching_windows(&sample, "selftest").len() != 1
        || !matches_auto_rule(&sample[0], "selftest.exe")
    {
        errors.push("window matching selftest failed".to_string());
    }

    let (crc, sha) = compute_integrity_digest(b"traymini-selftest");
    if crc == 0 || sha.len() != 64 {
        errors.push("integrity digest selftest failed".to_string());
    }
    let default_state = AppState::default();
    let legacy_state: AppState = serde_json::from_str("{}")
        .unwrap_or_else(|_| AppState::default());
    if !default_state.tray_button || !legacy_state.tray_button {
        errors.push("tray-button state default failed".to_string());
    }
    let mut toggled = AppState {
        tray_button: false,
        ..Default::default()
    };
    toggled.sanitize();
    if toggled.tray_button {
        errors.push("tray-button state sanitize failed".to_string());
    }

    let tmp_dir = std::env::temp_dir().join(format!("traymini_selftest_{}", process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let tmp_state = tmp_dir.join("state.json");
    let mut st = AppState::default();
    st.record_hidden(0x1111, 42, "Temp".to_string(), false);
    if let Err(e) = save_state_to_path(&tmp_state, &st, false) {
        if !is_test_mode() {
            errors.push(format!("temp state save failed: {}", e));
        }
    } else if !is_test_mode() {
        let loaded = load_state_from_path(&tmp_state);
        if loaded.hidden_windows.len() != 1 {
            errors.push("temp state reload mismatch".to_string());
        }
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let live_count = platform::enumerate_windows(false).len();

    if errors.is_empty() {
        let res = CliResult {
            ok: true,
            command: "selftest".to_string(),
            message: format!(
                "selftest PASSED (0 failures, {} live visible windows)",
                live_count
            ),
            windows: Vec::new(),
            rules: Vec::new(),
            autostart: None,
        };
        emit_output(json_mode, &res);
        0
    } else {
        let res = CliResult {
            ok: false,
            command: "selftest".to_string(),
            message: format!("selftest FAILED: {}", errors.join("; ")),
            windows: Vec::new(),
            rules: Vec::new(),
            autostart: None,
        };
        emit_output(json_mode, &res);
        1
    }
}

fn build_combined_window_list(include_all: bool, state: &AppState) -> Vec<WindowInfo> {
    let mut wins = platform::enumerate_windows(include_all);
    let hidden_set: std::collections::HashSet<isize> =
        state.hidden_windows.iter().map(|w| w.hwnd).collect();

    for w in &mut wins {
        if hidden_set.contains(&w.hwnd) {
            w.hidden_to_tray = true;
        }
    }

    for tracked in &state.hidden_windows {
        if !wins.iter().any(|w| w.hwnd == tracked.hwnd) && platform::is_valid_window(tracked.hwnd)
        {
            wins.push(WindowInfo {
                hwnd: tracked.hwnd,
                pid: tracked.pid,
                process_name: String::new(),
                title: tracked.title.clone(),
                class_name: String::new(),
                visible: false,
                minimized: false,
                maximized: false,
                topmost: tracked.was_topmost,
                opacity: tracked.opacity,
                rect: WindowRect::default(),
                hidden_to_tray: true,
            });
        }
    }

    wins
}

fn resolve_targets(target: &str, include_hidden: bool, state: &AppState) -> Result<Vec<WindowInfo>, String> {
    let wins = build_combined_window_list(include_hidden, state);
    let matched: Vec<WindowInfo> = find_matching_windows(&wins, target)
        .into_iter()
        .cloned()
        .collect();
    if matched.is_empty() {
        Err(format!("No window matched target '{}'", target))
    } else {
        Ok(matched)
    }
}

fn run() -> i32 {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let mut json_mode = false;
    let mut args = Vec::new();

    for a in raw_args {
        if a == "--json" {
            json_mode = true;
        } else {
            args.push(a);
        }
    }

    if args.is_empty() {
        print_usage();
        return 0;
    }

    let cmd = args[0].as_str();
    match cmd {
        "--version" | "-V" => {
            if json_mode {
                emit_output(true, &CliResult::msg(true, "version", format!("traymini {}", VERSION)));
            } else {
                println!("traymini {}", VERSION);
            }
            0
        }
        "--help" | "-h" => {
            print_usage();
            0
        }
        "--check" => run_check(json_mode),
        "--selftest" => run_selftest(json_mode),
        "list" => {
            let include_all = args.iter().skip(1).any(|a| a == "--all");
            let state = load_state();
            let wins = build_combined_window_list(include_all, &state);
            let count = wins.len();
            emit_output(
                json_mode,
                &CliResult::with_windows(true, "list", format!("Listed {} window(s)", count), wins),
            );
            0
        }
        "hide" => {
            let Some(target) = args.get(1) else {
                eprintln!("Usage: traymini hide <target>");
                return 2;
            };
            let mut state = load_state();
            match resolve_targets(target, false, &state) {
                Ok(matched) => {
                    for w in &matched {
                        if let Err(e) = platform::hide_window(w.hwnd) {
                            eprintln!("Error: {}", e);
                            return 1;
                        }
                        state.record_hidden(w.hwnd, w.pid, w.title.clone(), w.topmost);
                    }
                    state.last_target = target.clone();
                    let _ = save_state(&state, false);
                    emit_output(
                        json_mode,
                        &CliResult::with_windows(
                            true,
                            "hide",
                            format!("Hid {} window(s)", matched.len()),
                            matched,
                        ),
                    );
                    0
                }
                Err(e) => {
                    emit_output(json_mode, &CliResult::msg(false, "hide", e));
                    1
                }
            }
        }
        "show" => {
            let Some(target) = args.get(1) else {
                eprintln!("Usage: traymini show <target>");
                return 2;
            };
            let mut state = load_state();
            match resolve_targets(target, true, &state) {
                Ok(matched) => {
                    for w in &matched {
                        if let Err(e) = platform::show_window(w.hwnd) {
                            eprintln!("Error: {}", e);
                            return 1;
                        }
                        state.remove_hidden(w.hwnd);
                    }
                    state.last_target = target.clone();
                    let _ = save_state(&state, false);
                    emit_output(
                        json_mode,
                        &CliResult::with_windows(
                            true,
                            "show",
                            format!("Showed {} window(s)", matched.len()),
                            matched,
                        ),
                    );
                    0
                }
                Err(e) => {
                    emit_output(json_mode, &CliResult::msg(false, "show", e));
                    1
                }
            }
        }
        "minimize" => {
            let Some(target) = args.get(1) else {
                eprintln!("Usage: traymini minimize <target>");
                return 2;
            };
            let state = load_state();
            match resolve_targets(target, false, &state) {
                Ok(matched) => {
                    for w in &matched {
                        if let Err(e) = platform::minimize_window(w.hwnd) {
                            eprintln!("Error: {}", e);
                            return 1;
                        }
                    }
                    emit_output(
                        json_mode,
                        &CliResult::with_windows(
                            true,
                            "minimize",
                            format!("Minimized {} window(s)", matched.len()),
                            matched,
                        ),
                    );
                    0
                }
                Err(e) => {
                    emit_output(json_mode, &CliResult::msg(false, "minimize", e));
                    1
                }
            }
        }
        "maximize" => {
            let Some(target) = args.get(1) else {
                eprintln!("Usage: traymini maximize <target>");
                return 2;
            };
            let state = load_state();
            match resolve_targets(target, false, &state) {
                Ok(matched) => {
                    for w in &matched {
                        if let Err(e) = platform::maximize_window(w.hwnd) {
                            eprintln!("Error: {}", e);
                            return 1;
                        }
                    }
                    emit_output(
                        json_mode,
                        &CliResult::with_windows(
                            true,
                            "maximize",
                            format!("Maximized {} window(s)", matched.len()),
                            matched,
                        ),
                    );
                    0
                }
                Err(e) => {
                    emit_output(json_mode, &CliResult::msg(false, "maximize", e));
                    1
                }
            }
        }
        "restore" => {
            let Some(target) = args.get(1) else {
                eprintln!("Usage: traymini restore <target>");
                return 2;
            };
            let mut state = load_state();
            match resolve_targets(target, true, &state) {
                Ok(matched) => {
                    for w in &matched {
                        if !w.visible {
                            let _ = platform::show_window(w.hwnd);
                        }
                        if let Err(e) = platform::restore_window(w.hwnd) {
                            eprintln!("Error: {}", e);
                            return 1;
                        }
                        state.remove_hidden(w.hwnd);
                    }
                    let _ = save_state(&state, false);
                    emit_output(
                        json_mode,
                        &CliResult::with_windows(
                            true,
                            "restore",
                            format!("Restored {} window(s)", matched.len()),
                            matched,
                        ),
                    );
                    0
                }
                Err(e) => {
                    emit_output(json_mode, &CliResult::msg(false, "restore", e));
                    1
                }
            }
        }
        "restore-all" => {
            let mut state = load_state();
            let hidden = state.hidden_windows.clone();
            let mut count = 0usize;
            for w in hidden {
                if platform::is_valid_window(w.hwnd) {
                    let _ = platform::show_window(w.hwnd);
                    let _ = platform::restore_window(w.hwnd);
                    count += 1;
                }
                state.remove_hidden(w.hwnd);
            }
            let _ = save_state(&state, false);
            emit_output(
                json_mode,
                &CliResult::msg(
                    true,
                    "restore-all",
                    format!("Restored {} hidden window(s)", count),
                ),
            );
            0
        }
        "topmost" => {
            let (Some(target), Some(mode)) = (args.get(1), args.get(2)) else {
                eprintln!("Usage: traymini topmost <target> <on|off>");
                return 2;
            };
            let enable = match mode.to_lowercase().as_str() {
                "on" | "true" | "1" => true,
                "off" | "false" | "0" => false,
                _ => {
                    eprintln!("Invalid topmost mode '{}'; expected on|off", mode);
                    return 2;
                }
            };
            let mut state = load_state();
            match resolve_targets(target, false, &state) {
                Ok(matched) => {
                    for w in &matched {
                        if let Err(e) = platform::set_topmost(w.hwnd, enable) {
                            eprintln!("Error: {}", e);
                            return 1;
                        }
                        state.set_topmost_tracked(w.hwnd, enable);
                    }
                    let _ = save_state(&state, false);
                    emit_output(
                        json_mode,
                        &CliResult::with_windows(
                            true,
                            "topmost",
                            format!(
                                "Set topmost={} on {} window(s)",
                                if enable { "on" } else { "off" },
                                matched.len()
                            ),
                            matched,
                        ),
                    );
                    0
                }
                Err(e) => {
                    emit_output(json_mode, &CliResult::msg(false, "topmost", e));
                    1
                }
            }
        }
        "opacity" => {
            let (Some(target), Some(pct_str)) = (args.get(1), args.get(2)) else {
                eprintln!("Usage: traymini opacity <target> <percent>");
                return 2;
            };
            let pct_clean = pct_str.trim_end_matches('%');
            let pct: u8 = match pct_clean.parse() {
                Ok(v) => v,
                Err(_) => {
                    eprintln!("Invalid opacity percent '{}'", pct_str);
                    return 2;
                }
            };
            if let Err(e) = validate_opacity(pct) {
                eprintln!("{}", e);
                return 2;
            }
            let mut state = load_state();
            match resolve_targets(target, false, &state) {
                Ok(matched) => {
                    for w in &matched {
                        if let Err(e) = platform::set_opacity(w.hwnd, pct) {
                            eprintln!("Error: {}", e);
                            return 1;
                        }
                        state.set_opacity_tracked(w.hwnd, pct);
                    }
                    let _ = save_state(&state, false);
                    emit_output(
                        json_mode,
                        &CliResult::with_windows(
                            true,
                            "opacity",
                            format!("Set opacity={}% on {} window(s)", pct, matched.len()),
                            matched,
                        ),
                    );
                    0
                }
                Err(e) => {
                    emit_output(json_mode, &CliResult::msg(false, "opacity", e));
                    1
                }
            }
        }
        "rule-add" => {
            let Some(pattern) = args.get(1) else {
                eprintln!("Usage: traymini rule-add <pattern>");
                return 2;
            };
            let mut state = load_state();
            let added = state.add_rule(pattern);
            let _ = save_state(&state, false);
            let msg = if added {
                format!("Added auto-minimize rule '{}'", pattern.trim())
            } else {
                format!("Rule '{}' is empty or already exists", pattern.trim())
            };
            emit_output(
                json_mode,
                &CliResult {
                    ok: added,
                    command: "rule-add".to_string(),
                    message: msg,
                    windows: Vec::new(),
                    rules: state.auto_rules,
                    autostart: None,
                },
            );
            if added { 0 } else { 1 }
        }
        "rule-remove" => {
            let Some(pattern) = args.get(1) else {
                eprintln!("Usage: traymini rule-remove <pattern>");
                return 2;
            };
            let mut state = load_state();
            let removed = state.remove_rule(pattern);
            let _ = save_state(&state, false);
            let msg = if removed {
                format!("Removed auto-minimize rule '{}'", pattern.trim())
            } else {
                format!("No rule matched '{}'", pattern.trim())
            };
            emit_output(
                json_mode,
                &CliResult {
                    ok: removed,
                    command: "rule-remove".to_string(),
                    message: msg,
                    windows: Vec::new(),
                    rules: state.auto_rules,
                    autostart: None,
                },
            );
            if removed { 0 } else { 1 }
        }
        "rule-list" => {
            let state = load_state();
            let count = state.auto_rules.len();
            emit_output(
                json_mode,
                &CliResult {
                    ok: true,
                    command: "rule-list".to_string(),
                    message: format!("{} auto-minimize rule(s) configured", count),
                    windows: Vec::new(),
                    rules: state.auto_rules,
                    autostart: None,
                },
            );
            0
        }
        "rule-apply" => {
            let dry_run = args.iter().any(|a| a == "--dry-run");
            let mut state = load_state();
            let rules = state.auto_rules.clone();
            let wins = platform::enumerate_windows(false);
            let mut matched = Vec::new();
            for w in wins {
                if !rules.iter().any(|r| matches_auto_rule(&w, r)) {
                    continue;
                }
                if dry_run {
                    matched.push(w);
                    continue;
                }
                if platform::hide_window(w.hwnd).is_ok() {
                    state.record_hidden(w.hwnd, w.pid, w.title.clone(), w.topmost);
                    matched.push(w);
                }
            }
            if !dry_run {
                let _ = save_state(&state, false);
            }
            let message = if dry_run {
                format!("Dry run: {} window(s) match auto-rules", matched.len())
            } else {
                format!("Auto-minimized {} window(s) matching rules", matched.len())
            };
            emit_output(
                json_mode,
                &CliResult::with_windows(true, "rule-apply", message, matched),
            );
            0
        }
        "tray-button" => {
            let mode = args.get(1).map(|s| s.to_lowercase());
            match mode.as_deref() {
                Some("on") | Some("true") | Some("1") => {
                    let mut state = load_state();
                    state.tray_button = true;
                    match save_state(&state, false) {
                        Ok(()) => {
                            emit_output(
                                json_mode,
                                &CliResult::msg(
                                    true,
                                    "tray-button",
                                    "Title-bar tray button enabled (restart GUI to apply)",
                                ),
                            );
                            0
                        }
                        Err(e) => {
                            emit_output(json_mode, &CliResult::msg(false, "tray-button", e));
                            1
                        }
                    }
                }
                Some("off") | Some("false") | Some("0") => {
                    let mut state = load_state();
                    state.tray_button = false;
                    match save_state(&state, false) {
                        Ok(()) => {
                            emit_output(
                                json_mode,
                                &CliResult::msg(
                                    true,
                                    "tray-button",
                                    "Title-bar tray button disabled (restart GUI to apply)",
                                ),
                            );
                            0
                        }
                        Err(e) => {
                            emit_output(json_mode, &CliResult::msg(false, "tray-button", e));
                            1
                        }
                    }
                }
                Some("status") | None => {
                    let state = load_state();
                    emit_output(
                        json_mode,
                        &CliResult::msg(
                            true,
                            "tray-button",
                            format!(
                                "Title-bar tray button is {}",
                                if state.tray_button { "on" } else { "off" }
                            ),
                        ),
                    );
                    0
                }
                _ => {
                    eprintln!("Usage: traymini tray-button <on|off|status>");
                    2
                }
            }
        }
        "autostart" => {
            let mode = args.get(1).map(|s| s.to_lowercase());
            match mode.as_deref() {
                Some("on") | Some("true") | Some("1") => match platform::set_autostart(true) {
                    Ok(()) => {
                        emit_output(
                            json_mode,
                            &CliResult {
                                ok: true,
                                command: "autostart".to_string(),
                                message: "Windows startup entry enabled".to_string(),
                                windows: Vec::new(),
                                rules: Vec::new(),
                                autostart: Some(true),
                            },
                        );
                        0
                    }
                    Err(e) => {
                        emit_output(json_mode, &CliResult::msg(false, "autostart", e));
                        1
                    }
                },
                Some("off") | Some("false") | Some("0") => match platform::set_autostart(false) {
                    Ok(()) => {
                        emit_output(
                            json_mode,
                            &CliResult {
                                ok: true,
                                command: "autostart".to_string(),
                                message: "Windows startup entry disabled".to_string(),
                                windows: Vec::new(),
                                rules: Vec::new(),
                                autostart: Some(false),
                            },
                        );
                        0
                    }
                    Err(e) => {
                        emit_output(json_mode, &CliResult::msg(false, "autostart", e));
                        1
                    }
                },
                Some("status") | None => {
                    let enabled = platform::is_autostart_enabled();
                    emit_output(
                        json_mode,
                        &CliResult {
                            ok: true,
                            command: "autostart".to_string(),
                            message: format!(
                                "Windows startup entry is {}",
                                if enabled { "on" } else { "off" }
                            ),
                            windows: Vec::new(),
                            rules: Vec::new(),
                            autostart: Some(enabled),
                        },
                    );
                    0
                }
                _ => {
                    eprintln!("Usage: traymini autostart <on|off|status>");
                    2
                }
            }
        }
        other => {
            eprintln!("Unknown command '{}'. Run 'traymini --help' for usage.", other);
            2
        }
    }
}

fn main() {
    let code = run();
    process::exit(code);
}
