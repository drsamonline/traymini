use crate::core::compute_integrity_digest;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TrackedWindow {
    pub hwnd: isize,
    pub pid: u32,
    pub title: String,
    pub was_topmost: bool,
    pub opacity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    pub version: u32,
    pub hidden_windows: Vec<TrackedWindow>,
    pub topmost_hwnds: Vec<isize>,
    pub opacity_overrides: Vec<(isize, u8)>,
    pub auto_rules: Vec<String>,
    pub last_target: String,
    pub last_opacity: u8,
    #[serde(default = "default_tray_button")]
    pub tray_button: bool,
    pub crc32: u32,
}

fn default_tray_button() -> bool {
    true
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            version: 1,
            hidden_windows: Vec::new(),
            topmost_hwnds: Vec::new(),
            opacity_overrides: Vec::new(),
            auto_rules: Vec::new(),
            last_target: String::new(),
            last_opacity: 100,
            tray_button: true,
            crc32: 0,
        }
    }
}

impl AppState {
    pub fn sanitize(&mut self) {
        if self.version == 0 {
            self.version = 1;
        }

        let mut seen_hidden = HashSet::new();
        let mut clean_hidden = Vec::new();
        for mut item in self.hidden_windows.drain(..) {
            if item.hwnd == 0 || !seen_hidden.insert(item.hwnd) {
                continue;
            }
            item.title = item.title.trim().to_string();
            item.opacity = if item.opacity == 0 {
                100
            } else {
                item.opacity.clamp(20, 100)
            };
            clean_hidden.push(item);
        }
        self.hidden_windows = clean_hidden;

        let mut seen_top = HashSet::new();
        self.topmost_hwnds
            .retain(|&h| h != 0 && seen_top.insert(h));

        let mut seen_op = HashSet::new();
        let mut clean_op = Vec::new();
        for (h, pct) in self.opacity_overrides.drain(..).rev() {
            if h == 0 || !seen_op.insert(h) {
                continue;
            }
            let clamped = if pct == 0 { 100 } else { pct.clamp(20, 100) };
            clean_op.push((h, clamped));
        }
        self.opacity_overrides = clean_op.into_iter().rev().collect();

        let mut seen_rules = HashSet::new();
        let mut clean_rules = Vec::new();
        for rule in self.auto_rules.drain(..) {
            let trimmed = rule.trim().to_string();
            if trimmed.is_empty() {
                continue;
            }
            let key = trimmed.to_lowercase();
            if seen_rules.insert(key) {
                clean_rules.push(trimmed);
            }
        }
        self.auto_rules = clean_rules;

        self.last_target = self.last_target.trim().to_string();
        self.last_opacity = if self.last_opacity == 0 {
            100
        } else {
            self.last_opacity.clamp(20, 100)
        };
    }

    pub fn record_hidden(&mut self, hwnd: isize, pid: u32, title: String, was_topmost: bool) {
        let existing_opacity = self
            .opacity_overrides
            .iter()
            .find(|(h, _)| *h == hwnd)
            .map(|(_, p)| *p)
            .unwrap_or(100);
        self.hidden_windows.retain(|w| w.hwnd != hwnd);
        self.hidden_windows.push(TrackedWindow {
            hwnd,
            pid,
            title,
            was_topmost,
            opacity: existing_opacity,
        });
        self.sanitize();
    }

    pub fn remove_hidden(&mut self, hwnd: isize) -> Option<TrackedWindow> {
        let pos = self.hidden_windows.iter().position(|w| w.hwnd == hwnd)?;
        Some(self.hidden_windows.remove(pos))
    }

    pub fn set_topmost_tracked(&mut self, hwnd: isize, on: bool) {
        self.topmost_hwnds.retain(|&h| h != hwnd);
        if on {
            self.topmost_hwnds.push(hwnd);
        }
        self.sanitize();
    }

    pub fn set_opacity_tracked(&mut self, hwnd: isize, percent: u8) {
        self.opacity_overrides.retain(|(h, _)| *h != hwnd);
        self.opacity_overrides.push((hwnd, percent.clamp(20, 100)));
        self.last_opacity = percent.clamp(20, 100);
        self.sanitize();
    }

    pub fn add_rule(&mut self, pattern: &str) -> bool {
        let trimmed = pattern.trim();
        if trimmed.is_empty() {
            return false;
        }
        let lower = trimmed.to_lowercase();
        if self.auto_rules.iter().any(|r| r.to_lowercase() == lower) {
            return false;
        }
        self.auto_rules.push(trimmed.to_string());
        self.sanitize();
        true
    }

    pub fn remove_rule(&mut self, pattern: &str) -> bool {
        let lower = pattern.trim().to_lowercase();
        let before = self.auto_rules.len();
        self.auto_rules.retain(|r| r.to_lowercase() != lower);
        self.auto_rules.len() < before
    }
}

pub fn is_test_mode() -> bool {
    std::env::var("TRAYMINI_TEST_MODE").ok().as_deref() == Some("1")
        || std::env::var("GUI_TEST_MODE").ok().as_deref() == Some("1")
}

pub fn state_file_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("traymini").join("state.json"))
}

pub fn load_state() -> AppState {
    match state_file_path() {
        Some(path) => load_state_from_path(&path),
        None => AppState::default(),
    }
}

pub fn save_state(state: &AppState, dry_run: bool) -> Result<(), String> {
    if dry_run || is_test_mode() {
        return Ok(());
    }
    let Some(path) = state_file_path() else {
        return Err("APPDATA environment variable is not set".to_string());
    };
    save_state_to_path(&path, state, dry_run)
}

pub fn load_state_from_path(path: &Path) -> AppState {
    if !path.exists() {
        return AppState::default();
    }
    let raw = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => return AppState::default(),
    };
    match serde_json::from_str::<AppState>(&raw) {
        Ok(mut state) => {
            state.sanitize();
            state
        }
        Err(_) => {
            if !is_test_mode() {
                let bad_path = path.with_extension("json.bad");
                let _ = fs::rename(path, bad_path);
            }
            AppState::default()
        }
    }
}

pub fn save_state_to_path(path: &Path, state: &AppState, dry_run: bool) -> Result<(), String> {
    if dry_run || is_test_mode() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create state dir: {}", e))?;
    }
    let mut clean = state.clone();
    clean.sanitize();
    clean.crc32 = 0;
    let payload_for_crc = serde_json::to_vec(&clean)
        .map_err(|e| format!("Failed to serialize state: {}", e))?;
    let (crc, _) = compute_integrity_digest(&payload_for_crc);
    clean.crc32 = crc;

    let json = serde_json::to_string_pretty(&clean)
        .map_err(|e| format!("Failed to serialize state: {}", e))?;

    let tmp_path = path.with_extension("json.tmp");
    {
        let mut file = fs::File::create(&tmp_path)
            .map_err(|e| format!("Failed to create temp state file: {}", e))?;
        file.write_all(json.as_bytes())
            .map_err(|e| format!("Failed to write temp state file: {}", e))?;
        file.sync_all()
            .map_err(|e| format!("Failed to flush temp state file: {}", e))?;
    }
    fs::rename(&tmp_path, path).map_err(|e| format!("Failed to rename temp state file: {}", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "traymini_test_{}_{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sanitize_clamps_and_deduplicates() {
        let mut state = AppState {
            version: 0,
            hidden_windows: vec![
                TrackedWindow {
                    hwnd: 0,
                    pid: 1,
                    title: "zero".into(),
                    was_topmost: false,
                    opacity: 50,
                },
                TrackedWindow {
                    hwnd: 100,
                    pid: 2,
                    title: "  My App  ".into(),
                    was_topmost: true,
                    opacity: 5,
                },
                TrackedWindow {
                    hwnd: 100,
                    pid: 2,
                    title: "Duplicate".into(),
                    was_topmost: false,
                    opacity: 90,
                },
            ],
            topmost_hwnds: vec![0, 55, 55, 66],
            opacity_overrides: vec![(0, 50), (10, 150), (10, 40)],
            auto_rules: vec!["  notepad.exe ".into(), "NOTEPAD.EXE".into(), "".into()],
            last_target: "  notepad ".into(),
            last_opacity: 10,
            tray_button: true,
            crc32: 0,
        };
        state.sanitize();
        assert_eq!(state.version, 1);
        assert_eq!(state.hidden_windows.len(), 1);
        assert_eq!(state.hidden_windows[0].title, "My App");
        assert_eq!(state.hidden_windows[0].opacity, 20);
        assert_eq!(state.topmost_hwnds, vec![55, 66]);
        assert_eq!(state.opacity_overrides, vec![(10, 40)]);
        assert_eq!(state.auto_rules, vec!["notepad.exe".to_string()]);
        assert_eq!(state.last_target, "notepad");
        assert_eq!(state.last_opacity, 20);
    }

    #[test]
    fn atomic_save_and_corrupt_fallback() {
        let dir = temp_dir("state_io");
        let path = dir.join("state.json");

        let mut state = AppState::default();
        state.record_hidden(1234, 99, "Test Window".into(), true);
        state.set_opacity_tracked(1234, 75);

        save_state_to_path(&path, &state, false).unwrap();
        assert!(path.exists());
        assert!(!path.with_extension("json.tmp").exists());

        let loaded = load_state_from_path(&path);
        assert_eq!(loaded.hidden_windows.len(), 1);
        assert_eq!(loaded.hidden_windows[0].hwnd, 1234);
        assert_eq!(loaded.last_opacity, 75);
        assert_ne!(loaded.crc32, 0);

        fs::write(&path, "{ invalid json !!!").unwrap();
        let fallback = load_state_from_path(&path);
        assert!(fallback.hidden_windows.is_empty());
        assert!(path.with_extension("json.bad").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dry_run_never_writes() {
        let dir = temp_dir("dry_run");
        let path = dir.join("state.json");
        let state = AppState::default();
        save_state_to_path(&path, &state, true).unwrap();
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn auto_rule_add_and_remove() {
        let mut state = AppState::default();
        assert!(state.add_rule("discord.exe"));
        assert!(!state.add_rule("DISCORD.EXE"));
        assert!(!state.add_rule("   "));
        assert_eq!(state.auto_rules.len(), 1);
        assert!(state.remove_rule("Discord.exe"));
        assert!(state.auto_rules.is_empty());
        assert!(!state.remove_rule("missing"));
    }
}
