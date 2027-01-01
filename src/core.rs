use crc32fast::Hasher as Crc32Hasher;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct WindowRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl WindowRect {
    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub pid: u32,
    #[serde(default)]
    pub process_name: String,
    pub title: String,
    pub class_name: String,
    pub visible: bool,
    pub minimized: bool,
    pub maximized: bool,
    pub topmost: bool,
    pub opacity: u8,
    pub rect: WindowRect,
    #[serde(default)]
    pub hidden_to_tray: bool,
}

impl WindowInfo {
    pub fn hwnd_hex(&self) -> String {
        format!("0x{:X}", self.hwnd as usize)
    }

    pub fn display_label(&self) -> String {
        let title = if self.title.len() > 48 {
            let mut end = 48;
            while !self.title.is_char_boundary(end) {
                end -= 1;
            }
            format!("{}...", &self.title[..end])
        } else {
            self.title.clone()
        };
        format!("{} | {} (PID {})", self.hwnd_hex(), title, self.pid)
    }
}

pub fn validate_opacity(percent: u8) -> Result<u8, String> {
    if (20..=100).contains(&percent) {
        Ok(percent)
    } else {
        Err(format!(
            "Opacity {}% is out of range; must be between 20 and 100",
            percent
        ))
    }
}

pub fn percent_to_alpha(percent: u8) -> u8 {
    let clamped = percent.clamp(20, 100) as u16;
    ((clamped * 255 + 50) / 100).clamp(51, 255) as u8
}

pub fn alpha_to_percent(alpha: u8) -> u8 {
    let pct = (alpha as u16 * 100 + 127) / 255;
    pct.clamp(20, 100) as u8
}

pub fn parse_hex_hwnd(input: &str) -> Option<isize> {
    let trimmed = input.trim();
    let hex_part = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))?;
    if hex_part.is_empty() {
        return None;
    }
    usize::from_str_radix(hex_part, 16)
        .ok()
        .map(|v| v as isize)
}

pub fn extract_target_token(input: &str) -> &str {
    let trimmed = input.trim();
    if let Some((head, _)) = trimmed.split_once(" | ") {
        let head_trimmed = head.trim();
        if parse_hex_hwnd(head_trimmed).is_some() {
            return head_trimmed;
        }
    }
    trimmed
}

pub fn find_matching_windows<'a>(windows: &'a [WindowInfo], query: &str) -> Vec<&'a WindowInfo> {
    let target = extract_target_token(query);
    if target.is_empty() {
        return Vec::new();
    }

    if let Some(hwnd) = parse_hex_hwnd(target) {
        return windows.iter().filter(|w| w.hwnd == hwnd).collect();
    }

    if let Ok(num) = target.parse::<u64>() {
        let as_hwnd = num as isize;
        let hwnd_matches: Vec<&WindowInfo> =
            windows.iter().filter(|w| w.hwnd == as_hwnd).collect();
        if !hwnd_matches.is_empty() {
            return hwnd_matches;
        }

        if let Ok(pid) = u32::try_from(num) {
            let pid_matches: Vec<&WindowInfo> =
                windows.iter().filter(|w| w.pid == pid).collect();
            if !pid_matches.is_empty() {
                return pid_matches;
            }
        }
    }

    let needle = target.to_lowercase();
    windows
        .iter()
        .filter(|w| {
            w.title.to_lowercase().contains(&needle)
                || (!w.process_name.is_empty() && w.process_name.to_lowercase().contains(&needle))
        })
        .collect()
}

pub fn matches_auto_rule(win: &WindowInfo, pattern: &str) -> bool {
    let trimmed = pattern.trim();
    if trimmed.is_empty() {
        return false;
    }
    let needle = trimmed.to_lowercase();
    win.title.to_lowercase().contains(&needle)
        || (!win.process_name.is_empty() && win.process_name.to_lowercase().contains(&needle))
}

pub fn compute_integrity_digest(data: &[u8]) -> (u32, String) {
    let mut crc = Crc32Hasher::new();
    crc.update(data);
    let crc_val = crc.finalize();

    let mut sha = Sha256::new();
    sha.update(data);
    let digest = sha.finalize();
    let hex: String = digest.iter().map(|b| format!("{:02x}", b)).collect();
    (crc_val, hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_windows() -> Vec<WindowInfo> {
        vec![
            WindowInfo {
                hwnd: 0x102030,
                pid: 4242,
                process_name: "notepad.exe".to_string(),
                title: "Untitled - Notepad".to_string(),
                class_name: "Notepad".to_string(),
                visible: true,
                minimized: false,
                maximized: false,
                topmost: false,
                opacity: 100,
                rect: WindowRect {
                    left: 10,
                    top: 20,
                    right: 810,
                    bottom: 620,
                },
                hidden_to_tray: false,
            },
            WindowInfo {
                hwnd: 98765,
                pid: 8080,
                process_name: "powershell.exe".to_string(),
                title: "Windows PowerShell".to_string(),
                class_name: "ConsoleWindowClass".to_string(),
                visible: true,
                minimized: false,
                maximized: false,
                topmost: true,
                opacity: 85,
                rect: WindowRect {
                    left: 0,
                    top: 0,
                    right: 1000,
                    bottom: 700,
                },
                hidden_to_tray: false,
            },
        ]
    }

    #[test]
    fn match_by_hex_hwnd() {
        let wins = sample_windows();
        let found = find_matching_windows(&wins, "0x102030");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].pid, 4242);
    }

    #[test]
    fn match_by_decimal_hwnd_and_pid() {
        let wins = sample_windows();
        let by_hwnd = find_matching_windows(&wins, "98765");
        assert_eq!(by_hwnd.len(), 1);
        assert_eq!(by_hwnd[0].pid, 8080);

        let by_pid = find_matching_windows(&wins, "4242");
        assert_eq!(by_pid.len(), 1);
        assert_eq!(by_pid[0].hwnd, 0x102030);
    }

    #[test]
    fn match_by_case_insensitive_title() {
        let wins = sample_windows();
        let found = find_matching_windows(&wins, "notepad");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].hwnd, 0x102030);
    }

    #[test]
    fn match_from_dropdown_label() {
        let wins = sample_windows();
        let label = wins[0].display_label();
        let found = find_matching_windows(&wins, &label);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].hwnd, 0x102030);
    }

    #[test]
    fn opacity_validation_and_alpha_conversion() {
        assert!(validate_opacity(19).is_err());
        assert!(validate_opacity(101).is_err());
        assert_eq!(validate_opacity(20).unwrap(), 20);
        assert_eq!(validate_opacity(100).unwrap(), 100);
        assert_eq!(percent_to_alpha(20), 51);
        assert_eq!(percent_to_alpha(100), 255);
        assert_eq!(alpha_to_percent(255), 100);
        assert_eq!(alpha_to_percent(51), 20);
    }

    #[test]
    fn integrity_digest_is_deterministic() {
        let (crc1, sha1) = compute_integrity_digest(b"traymini");
        let (crc2, sha2) = compute_integrity_digest(b"traymini");
        assert_eq!(crc1, crc2);
        assert_eq!(sha1, sha2);
        assert_eq!(sha1.len(), 64);
    }

    #[test]
    fn match_by_process_name_and_auto_rule() {
        let wins = sample_windows();
        let found = find_matching_windows(&wins, "powershell.exe");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].hwnd, 98765);
        assert!(matches_auto_rule(&wins[0], "notepad.exe"));
        assert!(matches_auto_rule(&wins[0], "Untitled"));
        assert!(!matches_auto_rule(&wins[0], "   "));
    }
}
