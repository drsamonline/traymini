use crate::core::{alpha_to_percent, percent_to_alpha, validate_opacity, WindowInfo, WindowRect};
use crate::state::is_test_mode;
use std::path::PathBuf;
use std::ptr;
use windows_sys::Win32::Foundation::{
    CloseHandle, BOOL, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HWND, LPARAM, RECT, TRUE,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, REG_SZ,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetLayeredWindowAttributes, GetWindowLongPtrW,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindow, IsWindowVisible, IsZoomed, SetLayeredWindowAttributes, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, LWA_ALPHA, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

struct EnumContext {
    include_all: bool,
    windows: Vec<WindowInfo>,
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam as *mut EnumContext);
    let visible = IsWindowVisible(hwnd) != 0;

    if !ctx.include_all && !visible {
        return TRUE;
    }

    let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    let is_tool = (ex_style & WS_EX_TOOLWINDOW) != 0;
    if !ctx.include_all && is_tool {
        return TRUE;
    }

    let title_len = GetWindowTextLengthW(hwnd);
    if !ctx.include_all && title_len <= 0 {
        return TRUE;
    }

    let title = if title_len > 0 {
        let mut buf = vec![0u16; (title_len as usize) + 1];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if copied > 0 {
            from_wide(&buf[..copied as usize])
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    if !ctx.include_all && title.trim().is_empty() {
        return TRUE;
    }

    let mut class_buf = [0u16; 256];
    let class_len = GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32);
    let class_name = if class_len > 0 {
        from_wide(&class_buf[..class_len as usize])
    } else {
        String::new()
    };

    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    let process_name = query_process_name(pid);

    let minimized = IsIconic(hwnd) != 0;
    let maximized = IsZoomed(hwnd) != 0;
    let topmost = (ex_style & WS_EX_TOPMOST) != 0;

    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetWindowRect(hwnd, &mut rect);

    let mut opacity = 100u8;
    if (ex_style & WS_EX_LAYERED) != 0 {
        let mut alpha: u8 = 255;
        let mut flags: u32 = 0;
        if GetLayeredWindowAttributes(hwnd, ptr::null_mut(), &mut alpha, &mut flags) != 0
            && (flags & LWA_ALPHA) != 0
        {
            opacity = alpha_to_percent(alpha);
        }
    }

    ctx.windows.push(WindowInfo {
        hwnd: hwnd as isize,
        pid,
        process_name,
        title,
        class_name,
        visible,
        minimized,
        maximized,
        topmost,
        opacity,
        rect: WindowRect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        },
        hidden_to_tray: false,
    });

    TRUE
}

pub fn enumerate_windows(include_all: bool) -> Vec<WindowInfo> {
    let mut ctx = EnumContext {
        include_all,
        windows: Vec::new(),
    };
    unsafe {
        EnumWindows(Some(enum_windows_proc), &mut ctx as *mut EnumContext as LPARAM);
    }
    ctx.windows
}

unsafe fn query_process_name(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if handle.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 520];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(handle);
    if ok == 0 || len == 0 {
        return String::new();
    }
    let full = from_wide(&buf[..len as usize]);
    std::path::Path::new(&full)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(&full)
        .to_string()
}

pub fn get_foreground_window() -> isize {
    unsafe { GetForegroundWindow() as isize }
}

pub fn is_valid_window(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    unsafe { IsWindow(hwnd as HWND) != 0 }
}

pub fn minimize_window(hwnd: isize) -> Result<(), String> {
    if !is_valid_window(hwnd) {
        return Err(format!("Invalid window handle 0x{:X}", hwnd as usize));
    }
    unsafe {
        ShowWindow(hwnd as HWND, SW_MINIMIZE);
    }
    Ok(())
}

pub fn maximize_window(hwnd: isize) -> Result<(), String> {
    if !is_valid_window(hwnd) {
        return Err(format!("Invalid window handle 0x{:X}", hwnd as usize));
    }
    unsafe {
        ShowWindow(hwnd as HWND, SW_MAXIMIZE);
    }
    Ok(())
}

pub fn restore_window(hwnd: isize) -> Result<(), String> {
    if !is_valid_window(hwnd) {
        return Err(format!("Invalid window handle 0x{:X}", hwnd as usize));
    }
    unsafe {
        ShowWindow(hwnd as HWND, SW_RESTORE);
    }
    Ok(())
}

pub fn hide_window(hwnd: isize) -> Result<(), String> {
    if !is_valid_window(hwnd) {
        return Err(format!("Invalid window handle 0x{:X}", hwnd as usize));
    }
    unsafe {
        ShowWindow(hwnd as HWND, SW_HIDE);
    }
    Ok(())
}

pub fn show_window(hwnd: isize) -> Result<(), String> {
    if !is_valid_window(hwnd) {
        return Err(format!("Invalid window handle 0x{:X}", hwnd as usize));
    }
    unsafe {
        ShowWindow(hwnd as HWND, SW_SHOW);
        if IsIconic(hwnd as HWND) != 0 {
            ShowWindow(hwnd as HWND, SW_RESTORE);
        }
    }
    Ok(())
}

pub fn is_topmost(hwnd: isize) -> bool {
    if !is_valid_window(hwnd) {
        return false;
    }
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd as HWND, GWL_EXSTYLE) as u32;
        (ex_style & WS_EX_TOPMOST) != 0
    }
}

pub fn set_topmost(hwnd: isize, topmost: bool) -> Result<(), String> {
    if !is_valid_window(hwnd) {
        return Err(format!("Invalid window handle 0x{:X}", hwnd as usize));
    }
    let insert_after = if topmost {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    let ok = unsafe {
        SetWindowPos(
            hwnd as HWND,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
    if ok == 0 {
        Err(format!(
            "SetWindowPos failed for 0x{:X}",
            hwnd as usize
        ))
    } else {
        Ok(())
    }
}

pub fn set_opacity(hwnd: isize, percent: u8) -> Result<(), String> {
    let valid = validate_opacity(percent)?;
    if !is_valid_window(hwnd) {
        return Err(format!("Invalid window handle 0x{:X}", hwnd as usize));
    }
    let alpha = percent_to_alpha(valid);
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd as HWND, GWL_EXSTYLE);
        let layered = WS_EX_LAYERED as isize;
        if (ex_style & layered) == 0 {
            SetWindowLongPtrW(hwnd as HWND, GWL_EXSTYLE, ex_style | layered);
        }
        let ok = SetLayeredWindowAttributes(hwnd as HWND, 0, alpha, LWA_ALPHA);
        if ok == 0 {
            return Err(format!(
                "SetLayeredWindowAttributes failed for 0x{:X}",
                hwnd as usize
            ));
        }
    }
    Ok(())
}

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const AUTOSTART_VALUE_NAME: &str = "traymini";

fn resolve_autostart_exe_path() -> Result<PathBuf, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to resolve current executable: {}", e))?;
    if let Some(dir) = exe.parent() {
        let gui_exe = dir.join("traymini-gui.exe");
        if gui_exe.exists() {
            return Ok(gui_exe);
        }
    }
    Ok(exe)
}

pub fn is_autostart_enabled() -> bool {
    let subkey = to_wide(RUN_SUBKEY);
    let val_name = to_wide(AUTOSTART_VALUE_NAME);
    unsafe {
        let mut hkey: HKEY = ptr::null_mut();
        let rc = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        );
        if rc != ERROR_SUCCESS {
            return false;
        }
        let mut data_type: u32 = 0;
        let mut data_len: u32 = 0;
        let qrc = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            ptr::null_mut(),
            &mut data_type,
            ptr::null_mut(),
            &mut data_len,
        );
        RegCloseKey(hkey);
        qrc == ERROR_SUCCESS && data_len > 0
    }
}

pub fn set_autostart(enable: bool) -> Result<(), String> {
    if is_test_mode() {
        return Ok(());
    }
    let subkey = to_wide(RUN_SUBKEY);
    let val_name = to_wide(AUTOSTART_VALUE_NAME);
    unsafe {
        let mut hkey: HKEY = ptr::null_mut();
        let rc = RegCreateKeyW(HKEY_CURRENT_USER, subkey.as_ptr(), &mut hkey);
        if rc != ERROR_SUCCESS {
            return Err(format!("RegCreateKeyW failed with code {}", rc));
        }

        let res = if enable {
            let exe = resolve_autostart_exe_path()?;
            let cmd = format!("\"{}\"", exe.display());
            let wide_cmd = to_wide(&cmd);
            let byte_len = (wide_cmd.len() * 2) as u32;
            let set_rc = RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                wide_cmd.as_ptr() as *const u8,
                byte_len,
            );
            if set_rc != ERROR_SUCCESS {
                Err(format!("RegSetValueExW failed with code {}", set_rc))
            } else {
                Ok(())
            }
        } else {
            let del_rc = RegDeleteValueW(hkey, val_name.as_ptr());
            if del_rc != ERROR_SUCCESS && del_rc != ERROR_FILE_NOT_FOUND {
                Err(format!("RegDeleteValueW failed with code {}", del_rc))
            } else {
                Ok(())
            }
        };

        RegCloseKey(hkey);
        res
    }
}
