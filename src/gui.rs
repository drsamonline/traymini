#![windows_subsystem = "windows"]

use std::cell::{Cell, RefCell};
use std::ptr;
use std::sync::OnceLock;
use traymini::core::{find_matching_windows, matches_auto_rule, validate_opacity, WindowInfo};
use traymini::platform::{self, from_wide, to_wide};
use traymini::state::{is_test_mode, load_state, save_state, AppState};
use windows_sys::Win32::Foundation::{BOOL, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, InvalidateRect, RoundRect, SelectObject, SetBkColor, SetBkMode, SetTextColor,
    UpdateWindow, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DT_CENTER, DT_SINGLELINE, DT_VCENTER, FF_SWISS, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HBRUSH,
    HFONT, HPEN, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, DRAWITEMSTRUCT, INITCOMMONCONTROLSEX, ICC_BAR_CLASSES,
    ICC_WIN95_CLASSES, ODS_DISABLED, ODS_SELECTED, TOOLTIPS_CLASSW, TTF_IDISHWND, TTF_SUBCLASS,
    TTM_ADDTOOLW, TTTOOLINFOW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIIF_INFO, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetClassNameW, GetClientRect, GetCursorPos, GetForegroundWindow,
    GetMessageW, GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    IsIconic, IsWindowVisible, KillTimer, LoadCursorW, LoadIconW, PeekMessageW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SendMessageW, SetForegroundWindow, SetTimer,
    SetWindowPos, SetWindowTextW, ShowWindow, TrackPopupMenu, TranslateMessage, BS_OWNERDRAW,
    CBS_AUTOHSCROLL, CBS_DROPDOWN, CBS_DROPDOWNLIST, CW_USEDEFAULT, ES_AUTOHSCROLL, GWL_STYLE,
    HWND_TOPMOST, IDC_ARROW, IDI_APPLICATION, LBS_NOTIFY, MA_NOACTIVATE, MF_SEPARATOR,
    MF_STRING, MSG, PM_REMOVE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_RESTORE, SW_SHOW,
    TPM_BOTTOMALIGN, TPM_RIGHTALIGN, WM_APP, WM_CLOSE, WM_COMMAND, WM_CREATE,
    WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM, WM_HOTKEY,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_MOUSEACTIVATE, WM_PAINT, WM_RBUTTONUP, WM_SETFONT,
    WM_TIMER, WNDCLASSEXW, WS_BORDER, WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_OVERLAPPED, WS_POPUP, WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const ID_COMBO_TARGET: u16 = 101;
const ID_COMBO_OPACITY: u16 = 102;
const ID_BTN_REFRESH: u16 = 103;
const ID_BTN_HIDE: u16 = 104;
const ID_BTN_RESTORE: u16 = 105;
const ID_BTN_TOPMOST: u16 = 106;
const ID_BTN_OPACITY: u16 = 107;
const ID_BTN_RESTORE_ALL: u16 = 108;
const ID_LIST_WINDOWS: u16 = 109;
const ID_EDIT_RULE: u16 = 111;
const ID_BTN_ADD_RULE: u16 = 112;
const ID_BTN_APPLY_RULES: u16 = 113;
const ID_BTN_AUTOSTART: u16 = 114;

const ID_TRAY_SHOW: u16 = 201;
const ID_TRAY_RESTORE_ALL: u16 = 202;
const ID_TRAY_APPLY_RULES: u16 = 203;
const ID_TRAY_EXIT: u16 = 204;
const ID_TRAY_TOGGLE_BUTTON: u16 = 205;

const WM_TRAYICON: u32 = WM_APP + 20;
const TRAY_ICON_ID: u32 = 1;

const HOTKEY_HIDE: i32 = 1;
const HOTKEY_RESTORE: i32 = 2;
const HOTKEY_BOSS: i32 = 3;
const TIMER_WATCHER: usize = 1;
const TIMER_OVERLAY: usize = 2;

const CB_ADDSTRING: u32 = 0x0143;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETCURSEL: u32 = 0x0147;
const CB_GETLBTEXT: u32 = 0x0148;
const CB_GETLBTEXTLEN: u32 = 0x0149;

const LB_ADDSTRING: u32 = 0x0180;
const LB_RESETCONTENT: u32 = 0x0184;
const LB_GETCURSEL: u32 = 0x0188;
const LB_GETTEXT: u32 = 0x0189;
const LB_GETTEXTLEN: u32 = 0x018A;
const LBN_SELCHANGE: u16 = 1;

// Dark-Slate Palette (Win32 COLORREF = 0x00BBGGRR)
const COL_BG: COLORREF = 0x0020140F; // #0F1420
const COL_CARD: COLORREF = 0x002E1E17; // #171E2E
const COL_BORDER: COLORREF = 0x004E3428; // #28344E
const COL_SURFACE: COLORREF = 0x001B100B; // #0B101B
const COL_TEXT: COLORREF = 0x00F9F5F1; // #F1F5F9
const COL_MUTED: COLORREF = 0x00B8A394; // #94A3B8

const COL_INDIGO: COLORREF = 0x00FF6C5B; // #5B6CFF
const COL_EMERALD: COLORREF = 0x0081B910; // #10B981
const COL_AMBER: COLORREF = 0x000B9EF5; // #F59E0B
const COL_SLATE: COLORREF = 0x003B291E; // #1E293B

struct GdiResources {
    brush_bg: HBRUSH,
    brush_card: HBRUSH,
    brush_surface: HBRUSH,
    pen_border: HPEN,
    font_title: HFONT,
    font_sub: HFONT,
    font_ui: HFONT,
    font_bold: HFONT,
}

impl Default for GdiResources {
    fn default() -> Self {
        Self {
            brush_bg: ptr::null_mut(),
            brush_card: ptr::null_mut(),
            brush_surface: ptr::null_mut(),
            pen_border: ptr::null_mut(),
            font_title: ptr::null_mut(),
            font_sub: ptr::null_mut(),
            font_ui: ptr::null_mut(),
            font_bold: ptr::null_mut(),
        }
    }
}

impl GdiResources {
    unsafe fn init(&mut self) {
        self.brush_bg = CreateSolidBrush(COL_BG);
        self.brush_card = CreateSolidBrush(COL_CARD);
        self.brush_surface = CreateSolidBrush(COL_SURFACE);
        self.pen_border = CreatePen(PS_SOLID, 1, COL_BORDER);
        let face = to_wide("Segoe UI");
        self.font_title = CreateFontW(
            -20,
            0,
            0,
            0,
            FW_BOLD as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_SWISS) as u32,
            face.as_ptr(),
        );
        self.font_sub = CreateFontW(
            -12,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_SWISS) as u32,
            face.as_ptr(),
        );
        self.font_ui = CreateFontW(
            -13,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_SWISS) as u32,
            face.as_ptr(),
        );
        self.font_bold = CreateFontW(
            -13,
            0,
            0,
            0,
            FW_SEMIBOLD as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_SWISS) as u32,
            face.as_ptr(),
        );
    }

    unsafe fn cleanup(&mut self) {
        for h in [
            self.brush_bg as isize,
            self.brush_card as isize,
            self.brush_surface as isize,
            self.pen_border as isize,
            self.font_title as isize,
            self.font_sub as isize,
            self.font_ui as isize,
            self.font_bold as isize,
        ] {
            if h != 0 {
                DeleteObject(h as _);
            }
        }
        *self = Self::default();
    }
}

struct GuiState {
    hwnd_main: HWND,
    combo_target: HWND,
    combo_opacity: HWND,
    edit_rule: HWND,
    btn_autostart: HWND,
    list_windows: HWND,
    tooltips: HWND,
    app_state: AppState,
    cached_windows: Vec<WindowInfo>,
    status_text: String,
    tray_added: bool,
    hotkeys_registered: bool,
    timer_active: bool,
    overlay_hwnd: HWND,
    overlay_timer_active: bool,
    test_mode: bool,
    gdi: GdiResources,
}

impl Default for GuiState {
    fn default() -> Self {
        Self {
            hwnd_main: ptr::null_mut(),
            combo_target: ptr::null_mut(),
            combo_opacity: ptr::null_mut(),
            edit_rule: ptr::null_mut(),
            btn_autostart: ptr::null_mut(),
            list_windows: ptr::null_mut(),
            tooltips: ptr::null_mut(),
            app_state: AppState::default(),
            cached_windows: Vec::new(),
            status_text: "Ready".to_string(),
            tray_added: false,
            hotkeys_registered: false,
            timer_active: false,
            overlay_hwnd: ptr::null_mut(),
            overlay_timer_active: false,
            test_mode: false,
            gdi: GdiResources::default(),
        }
    }
}

thread_local! {
    static GUI: RefCell<GuiState> = RefCell::new(GuiState::default());
    static OVERLAY_TARGET: Cell<isize> = const { Cell::new(0) };
}

fn enable_dark_titlebar(hwnd: HWND) {
    unsafe {
        let dll_name = to_wide("dwmapi.dll");
        let hmod = LoadLibraryW(dll_name.as_ptr());
        if hmod.is_null() {
            return;
        }
        let proc = GetProcAddress(hmod, c"DwmSetWindowAttribute".as_ptr() as *const u8);
        if let Some(func) = proc {
            type DwmSetWindowAttributeFn =
                unsafe extern "system" fn(HWND, u32, *const BOOL, u32) -> i32;
            let dwm_set: DwmSetWindowAttributeFn = std::mem::transmute(func);
            let dark: BOOL = 1;
            let hr = dwm_set(hwnd, 20, &dark, std::mem::size_of::<BOOL>() as u32);
            if hr != 0 {
                let _ = dwm_set(hwnd, 19, &dark, std::mem::size_of::<BOOL>() as u32);
            }
        }
    }
}

fn set_status_msg(text: &str) {
    GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        st.status_text = text.to_string();
        if !st.hwnd_main.is_null() {
            unsafe {
                InvalidateRect(st.hwnd_main, ptr::null(), 0);
            }
        }
    });
}

fn add_tooltip(tooltips: HWND, parent: HWND, control: HWND, text: &str) {
    if tooltips.is_null() || control.is_null() {
        return;
    }
    let mut wide = to_wide(text);
    unsafe {
        let mut ti: TTTOOLINFOW = std::mem::zeroed();
        ti.cbSize = std::mem::size_of::<TTTOOLINFOW>() as u32;
        ti.uFlags = TTF_IDISHWND | TTF_SUBCLASS;
        ti.hwnd = parent;
        ti.uId = control as usize;
        ti.lpszText = wide.as_mut_ptr();
        SendMessageW(tooltips, TTM_ADDTOOLW, 0, &ti as *const TTTOOLINFOW as LPARAM);
    }
}

fn get_control_text(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if copied > 0 {
            from_wide(&buf[..copied as usize])
        } else {
            String::new()
        }
    }
}

fn get_combo_selected_text(combo: HWND) -> String {
    unsafe {
        let idx = SendMessageW(combo, CB_GETCURSEL, 0, 0) as isize;
        if idx < 0 {
            return get_control_text(combo);
        }
        let len = SendMessageW(combo, CB_GETLBTEXTLEN, idx as WPARAM, 0) as isize;
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        SendMessageW(
            combo,
            CB_GETLBTEXT,
            idx as WPARAM,
            buf.as_mut_ptr() as LPARAM,
        );
        from_wide(&buf)
    }
}

fn populate_windows() {
    GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        let current_text = get_control_text(st.combo_target);

        let mut wins = platform::enumerate_windows(false);
        for tracked in &st.app_state.hidden_windows {
            if !wins.iter().any(|w| w.hwnd == tracked.hwnd)
                && platform::is_valid_window(tracked.hwnd)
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
                    rect: traymini::core::WindowRect::default(),
                    hidden_to_tray: true,
                });
            }
        }

        unsafe {
            SendMessageW(st.combo_target, CB_RESETCONTENT, 0, 0);
            SendMessageW(st.list_windows, LB_RESETCONTENT, 0, 0);
        }

        for w in &wins {
            let label = w.display_label();
            let proc_tag = if w.process_name.is_empty() {
                String::new()
            } else {
                format!("[{}] ", w.process_name)
            };
            let list_label = format!(
                "{} | [{} OP:{}%{}] {}{}",
                w.hwnd_hex(),
                if w.hidden_to_tray { "TRAY" } else { "VIS" },
                w.opacity,
                if w.topmost { " TOP" } else { "" },
                proc_tag,
                w.title
            );
            let w_combo = to_wide(&label);
            let w_list = to_wide(&list_label);
            unsafe {
                SendMessageW(
                    st.combo_target,
                    CB_ADDSTRING,
                    0,
                    w_combo.as_ptr() as LPARAM,
                );
                SendMessageW(
                    st.list_windows,
                    LB_ADDSTRING,
                    0,
                    w_list.as_ptr() as LPARAM,
                );
            }
        }

        if !current_text.is_empty() {
            let w_cur = to_wide(&current_text);
            unsafe {
                SetWindowTextW(st.combo_target, w_cur.as_ptr());
            }
        } else if !wins.is_empty() {
            unsafe {
                SendMessageW(st.combo_target, CB_SETCURSEL, 0, 0);
            }
        }

        let count = wins.len();
        let hidden_count = st.app_state.hidden_windows.len();
        let rules_count = st.app_state.auto_rules.len();
        st.cached_windows = wins;
        st.status_text = format!(
            "{} window(s) listed  |  {} in tray  |  {} auto-rule(s)  |  Hotkeys: Ctrl+Alt+M/R/B",
            count, hidden_count, rules_count
        );
        if !st.hwnd_main.is_null() {
            unsafe {
                InvalidateRect(st.hwnd_main, ptr::null(), 0);
            }
        }
    });
}

fn resolve_gui_target(st: &GuiState) -> Result<Vec<WindowInfo>, String> {
    let query = get_control_text(st.combo_target);
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err("Enter or select a target window first".to_string());
    }
    let matched: Vec<WindowInfo> = find_matching_windows(&st.cached_windows, trimmed)
        .into_iter()
        .cloned()
        .collect();
    if matched.is_empty() {
        Err(format!("No window matched '{}'", trimmed))
    } else {
        Ok(matched)
    }
}

fn handle_hide_to_tray() {
    let status = GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        match resolve_gui_target(&st) {
            Ok(matched) => {
                let mut count = 0usize;
                for w in matched {
                    if w.hwnd == st.hwnd_main as isize {
                        continue;
                    }
                    if platform::hide_window(w.hwnd).is_ok() {
                        st.app_state
                            .record_hidden(w.hwnd, w.pid, w.title.clone(), w.topmost);
                        count += 1;
                    }
                }
                let _ = save_state(&st.app_state, st.test_mode);
                format!("Hid {} window(s) to tray", count)
            }
            Err(e) => e,
        }
    });
    populate_windows();
    set_status_msg(&status);
}

fn handle_restore_target() {
    let status = GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        match resolve_gui_target(&st) {
            Ok(matched) => {
                let mut count = 0usize;
                for w in matched {
                    let _ = platform::show_window(w.hwnd);
                    let _ = platform::restore_window(w.hwnd);
                    st.app_state.remove_hidden(w.hwnd);
                    count += 1;
                }
                let _ = save_state(&st.app_state, st.test_mode);
                format!("Restored {} window(s)", count)
            }
            Err(e) => e,
        }
    });
    populate_windows();
    set_status_msg(&status);
}

fn handle_toggle_topmost() {
    let status = GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        match resolve_gui_target(&st) {
            Ok(matched) => {
                let mut last_state = false;
                let mut count = 0usize;
                for w in matched {
                    let next = !platform::is_topmost(w.hwnd);
                    if platform::set_topmost(w.hwnd, next).is_ok() {
                        st.app_state.set_topmost_tracked(w.hwnd, next);
                        last_state = next;
                        count += 1;
                    }
                }
                let _ = save_state(&st.app_state, st.test_mode);
                format!(
                    "Set topmost={} on {} window(s)",
                    if last_state { "ON" } else { "OFF" },
                    count
                )
            }
            Err(e) => e,
        }
    });
    populate_windows();
    set_status_msg(&status);
}

fn handle_set_opacity() {
    let status = GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        let op_text = get_combo_selected_text(st.combo_opacity);
        let pct_str = op_text.trim().trim_end_matches('%');
        let pct: u8 = match pct_str.parse() {
            Ok(v) => v,
            Err(_) => return format!("Invalid opacity '{}'", op_text),
        };
        if let Err(e) = validate_opacity(pct) {
            return e;
        }
        match resolve_gui_target(&st) {
            Ok(matched) => {
                let mut count = 0usize;
                for w in matched {
                    if platform::set_opacity(w.hwnd, pct).is_ok() {
                        st.app_state.set_opacity_tracked(w.hwnd, pct);
                        count += 1;
                    }
                }
                let _ = save_state(&st.app_state, st.test_mode);
                format!("Set opacity={}% on {} window(s)", pct, count)
            }
            Err(e) => e,
        }
    });
    populate_windows();
    set_status_msg(&status);
}

fn restore_all_hidden_internal(st: &mut GuiState) -> usize {
    let hidden = st.app_state.hidden_windows.clone();
    let mut count = 0usize;
    for w in hidden {
        if platform::is_valid_window(w.hwnd) {
            let _ = platform::show_window(w.hwnd);
            let _ = platform::restore_window(w.hwnd);
            count += 1;
        }
        st.app_state.remove_hidden(w.hwnd);
    }
    let _ = save_state(&st.app_state, st.test_mode);
    count
}

fn handle_restore_all() {
    let count = GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        restore_all_hidden_internal(&mut st)
    });
    populate_windows();
    set_status_msg(&format!("Restored {} hidden window(s)", count));
}

fn handle_add_rule() {
    let status = GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        let pattern = get_control_text(st.edit_rule);
        if st.app_state.add_rule(&pattern) {
            let _ = save_state(&st.app_state, st.test_mode);
            unsafe {
                let empty = to_wide("");
                SetWindowTextW(st.edit_rule, empty.as_ptr());
            }
            format!(
                "Added auto-rule '{}' ({} total)",
                pattern.trim(),
                st.app_state.auto_rules.len()
            )
        } else {
            "Enter a new, non-empty rule pattern".to_string()
        }
    });
    populate_windows();
    set_status_msg(&status);
}

fn apply_auto_rules_internal(silent_if_zero: bool) {
    let hidden_now = GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        if st.app_state.auto_rules.is_empty() {
            return 0usize;
        }
        let rules = st.app_state.auto_rules.clone();
        let wins = platform::enumerate_windows(false);
        let mut count = 0usize;
        for w in wins {
            if w.hwnd == st.hwnd_main as isize {
                continue;
            }
            if rules.iter().any(|r| matches_auto_rule(&w, r))
                && platform::hide_window(w.hwnd).is_ok()
            {
                st.app_state
                    .record_hidden(w.hwnd, w.pid, w.title.clone(), w.topmost);
                count += 1;
            }
        }
        if count > 0 {
            let _ = save_state(&st.app_state, st.test_mode);
        }
        count
    });
    if hidden_now > 0 || !silent_if_zero {
        populate_windows();
        set_status_msg(&format!(
            "Applied auto-rules: hid {} window(s)",
            hidden_now
        ));
    }
}

fn handle_toggle_autostart() {
    let test_mode = GUI.with(|c| c.borrow().test_mode);
    if test_mode {
        set_status_msg("Auto-start toggle skipped in test mode");
        return;
    }
    let next = !platform::is_autostart_enabled();
    match platform::set_autostart(next) {
        Ok(()) => {
            GUI.with(|cell| {
                let st = cell.borrow();
                let label = if next { "Auto-Start: ON" } else { "Auto-Start: OFF" };
                let w = to_wide(label);
                unsafe {
                    SetWindowTextW(st.btn_autostart, w.as_ptr());
                    InvalidateRect(st.btn_autostart, ptr::null(), 0);
                }
            });
            set_status_msg(&format!(
                "Windows startup entry {}",
                if next { "enabled" } else { "disabled" }
            ));
        }
        Err(e) => set_status_msg(&format!("Auto-start error: {}", e)),
    }
}

fn handle_hotkey(id: i32) {
    match id {
        HOTKEY_HIDE => {
            let fg = platform::get_foreground_window();
            let hid = GUI.with(|cell| {
                let mut st = cell.borrow_mut();
                if fg == 0 || fg == st.hwnd_main as isize || !platform::is_valid_window(fg) {
                    return None;
                }
                let wins = platform::enumerate_windows(false);
                if let Some(w) = wins.into_iter().find(|w| w.hwnd == fg) {
                    if platform::hide_window(w.hwnd).is_ok() {
                        st.app_state
                            .record_hidden(w.hwnd, w.pid, w.title.clone(), w.topmost);
                        let _ = save_state(&st.app_state, st.test_mode);
                        return Some(w.title);
                    }
                }
                None
            });
            if let Some(title) = hid {
                populate_windows();
                set_status_msg(&format!("Hotkey hid '{}'", title));
            }
        }
        HOTKEY_RESTORE => {
            let restored = GUI.with(|cell| {
                let mut st = cell.borrow_mut();
                if let Some(last) = st.app_state.hidden_windows.pop() {
                    if platform::is_valid_window(last.hwnd) {
                        let _ = platform::show_window(last.hwnd);
                        let _ = platform::restore_window(last.hwnd);
                    }
                    let _ = save_state(&st.app_state, st.test_mode);
                    Some(last.title)
                } else {
                    None
                }
            });
            if let Some(title) = restored {
                populate_windows();
                set_status_msg(&format!("Hotkey restored '{}'", title));
            }
        }
        HOTKEY_BOSS => {
            let has_hidden = GUI.with(|c| !c.borrow().app_state.hidden_windows.is_empty());
            if has_hidden {
                handle_restore_all();
                set_status_msg("Boss Key: Restored all hidden windows");
            } else {
                let count = GUI.with(|cell| {
                    let mut st = cell.borrow_mut();
                    let wins = platform::enumerate_windows(false);
                    let mut n = 0usize;
                    for w in wins {
                        if w.hwnd == st.hwnd_main as isize
                            || w.class_name == "Progman"
                            || w.class_name == "Shell_TrayWnd"
                        {
                            continue;
                        }
                        if platform::hide_window(w.hwnd).is_ok() {
                            st.app_state
                                .record_hidden(w.hwnd, w.pid, w.title.clone(), w.topmost);
                            n += 1;
                        }
                    }
                    let _ = save_state(&st.app_state, st.test_mode);
                    n
                });
                populate_windows();
                set_status_msg(&format!("Boss Key: Hid {} window(s)", count));
            }
        }
        _ => {}
    }
}

fn is_overlay_eligible(fg: HWND) -> bool {
    if fg.is_null() {
        return false;
    }
    let (main, overlay) = GUI.with(|c| {
        let st = c.borrow();
        (st.hwnd_main as isize, st.overlay_hwnd as isize)
    });
    if fg as isize == main || fg as isize == overlay {
        return false;
    }
    unsafe {
        if IsWindowVisible(fg) == 0 || IsIconic(fg) != 0 {
            return false;
        }
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        if style & WS_CAPTION != WS_CAPTION {
            return false;
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(fg, buf.as_mut_ptr(), buf.len() as i32);
        if n <= 0 {
            return false;
        }
        let cls = from_wide(&buf[..n as usize]);
        !matches!(
            cls.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "TrayMiniMainWindowClass"
                | "TrayMiniOverlayClass"
                | "Windows.UI.Core.CoreWindow"
        )
    }
}

type DwmGetWindowAttributeFn = unsafe extern "system" fn(HWND, u32, *mut RECT, u32) -> i32;

fn dwm_get_window_attribute_fn() -> Option<DwmGetWindowAttributeFn> {
    static FN: OnceLock<Option<DwmGetWindowAttributeFn>> = OnceLock::new();
    *FN.get_or_init(|| unsafe {
        let dll = to_wide("dwmapi.dll");
        let hmod = LoadLibraryW(dll.as_ptr());
        if hmod.is_null() {
            return None;
        }
        let proc = GetProcAddress(hmod, c"DwmGetWindowAttribute".as_ptr() as *const u8)?;
        let f: DwmGetWindowAttributeFn = std::mem::transmute(proc);
        Some(f)
    })
}

fn window_visible_frame(hwnd: HWND) -> Option<RECT> {
    unsafe {
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if let Some(dwm_get) = dwm_get_window_attribute_fn() {
            if dwm_get(hwnd, 9, &mut rc, std::mem::size_of::<RECT>() as u32) == 0
                && rc.right > rc.left
                && rc.bottom > rc.top
            {
                return Some(rc);
            }
        }
        if GetWindowRect(hwnd, &mut rc) != 0 && rc.right > rc.left && rc.bottom > rc.top {
            Some(rc)
        } else {
            None
        }
    }
}

fn update_overlay_position() {
    let overlay = GUI.with(|c| c.borrow().overlay_hwnd);
    if overlay.is_null() {
        return;
    }
    unsafe {
        let fg = GetForegroundWindow();
        if !is_overlay_eligible(fg) {
            OVERLAY_TARGET.with(|t| t.set(0));
            ShowWindow(overlay, SW_HIDE);
            return;
        }
        let Some(rc) = window_visible_frame(fg) else {
            OVERLAY_TARGET.with(|t| t.set(0));
            ShowWindow(overlay, SW_HIDE);
            return;
        };
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        let reserved = if style & WS_SYSMENU != 0 && style & WS_MINIMIZEBOX != 0 {
            138
        } else if style & WS_SYSMENU != 0 && style & WS_MAXIMIZEBOX != 0 {
            92
        } else {
            46
        };
        let w = 24;
        let h = 22;
        let x = (rc.right - reserved - 28).max(rc.left + 4);
        let y = (rc.top + 4).max(rc.top);
        OVERLAY_TARGET.with(|t| t.set(fg as isize));
        SetWindowPos(
            overlay,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

fn handle_overlay_hide(target: isize) {
    let status = GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        if target == 0 || target == st.hwnd_main as isize || !platform::is_valid_window(target) {
            return "Title-bar button: no target window".to_string();
        }
        let info = platform::enumerate_windows(true)
            .into_iter()
            .find(|w| w.hwnd == target);
        match platform::hide_window(target) {
            Ok(()) => {
                if let Some(w) = info {
                    st.app_state
                        .record_hidden(w.hwnd, w.pid, w.title.clone(), w.topmost);
                } else {
                    st.app_state.record_hidden(target, 0, String::new(), false);
                }
                let _ = save_state(&st.app_state, st.test_mode);
                "Title-bar button: window hidden to tray".to_string()
            }
            Err(e) => format!("Title-bar button: {}", e),
        }
    });
    populate_windows();
    set_status_msg(&status);
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => {
            let target = OVERLAY_TARGET.with(|t| t.get());
            ShowWindow(hwnd, SW_HIDE);
            OVERLAY_TARGET.with(|t| t.set(0));
            handle_overlay_hide(target);
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            let brush = CreateSolidBrush(COL_INDIGO);
            FillRect(hdc, &rc, brush);
            DeleteObject(brush as _);
            let font = GUI.with(|c| c.borrow().gdi.font_bold);
            let old_font = SelectObject(hdc, font as _);
            let old_mode = SetBkMode(hdc, TRANSPARENT as i32);
            SetTextColor(hdc, COL_TEXT);
            let txt = to_wide("\u{25BC}");
            DrawTextW(hdc, txt.as_ptr(), -1, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            SetBkMode(hdc, old_mode);
            SelectObject(hdc, old_font);
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn ensure_overlay() -> HWND {
    let existing = GUI.with(|c| c.borrow().overlay_hwnd);
    if !existing.is_null() {
        return existing;
    }
    unsafe {
        let hinst = GetModuleHandleW(ptr::null());
        let cls = to_wide("TrayMiniOverlayClass");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(overlay_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: LoadIconW(ptr::null_mut(), IDI_APPLICATION),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: LoadIconW(ptr::null_mut(), IDI_APPLICATION),
        };
        RegisterClassExW(&wc);
        let main = GUI.with(|c| c.borrow().hwnd_main);
        let empty = to_wide("");
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            cls.as_ptr(),
            empty.as_ptr(),
            WS_POPUP,
            0,
            0,
            24,
            22,
            main,
            ptr::null_mut(),
            hinst,
            ptr::null(),
        )
    }
}

fn apply_tray_button_setting(enable: bool) {
    let test_mode = GUI.with(|c| c.borrow().test_mode);
    if test_mode {
        return;
    }
    if enable {
        let main = GUI.with(|c| c.borrow().hwnd_main);
        let overlay = ensure_overlay();
        if main.is_null() || overlay.is_null() {
            return;
        }
        let timer_ok = GUI.with(|c| {
            let mut st = c.borrow_mut();
            st.overlay_hwnd = overlay;
            if !st.overlay_timer_active {
                st.overlay_timer_active = unsafe { SetTimer(main, TIMER_OVERLAY, 150, None) != 0 };
            }
            st.overlay_timer_active
        });
        if timer_ok {
            update_overlay_position();
        }
    } else {
        let overlay = GUI.with(|c| {
            let mut st = c.borrow_mut();
            if st.overlay_timer_active && !st.hwnd_main.is_null() {
                unsafe {
                    KillTimer(st.hwnd_main, TIMER_OVERLAY);
                }
            }
            st.overlay_timer_active = false;
            let old = st.overlay_hwnd;
            st.overlay_hwnd = ptr::null_mut();
            old
        });
        if !overlay.is_null() {
            unsafe {
                DestroyWindow(overlay);
            }
        }
        OVERLAY_TARGET.with(|t| t.set(0));
    }
}

fn handle_toggle_tray_button() {
    let (next, persisted) = GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        st.app_state.tray_button = !st.app_state.tray_button;
        let res = save_state(&st.app_state, st.test_mode);
        (st.app_state.tray_button, res)
    });
    apply_tray_button_setting(next);
    set_status_msg(&match persisted {
        Ok(()) => format!(
            "Title-bar tray button {}",
            if next { "enabled" } else { "disabled" }
        ),
        Err(e) => format!("Title-bar button {} but state save failed: {}", if next { "enabled" } else { "disabled" }, e),
    });
}

fn add_tray_icon(hwnd: HWND) -> bool {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_ICON_ID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_INFO;
        nid.uCallbackMessage = WM_TRAYICON;
        nid.hIcon = LoadIconW(ptr::null_mut(), IDI_APPLICATION);
        nid.dwInfoFlags = NIIF_INFO;

        let tip = to_wide("traymini - Window & Tray Manager");
        let len = tip.len().min(nid.szTip.len() - 1);
        nid.szTip[..len].copy_from_slice(&tip[..len]);

        let info_title = to_wide("traymini active");
        let t_len = info_title.len().min(nid.szInfoTitle.len() - 1);
        nid.szInfoTitle[..t_len].copy_from_slice(&info_title[..t_len]);

        let info_body = to_wide("Hotkeys: Ctrl+Alt+M (Hide), Ctrl+Alt+R (Restore), Ctrl+Alt+B (Boss)");
        let b_len = info_body.len().min(nid.szInfo.len() - 1);
        nid.szInfo[..b_len].copy_from_slice(&info_body[..b_len]);

        Shell_NotifyIconW(NIM_ADD, &nid) != 0
    }
}

fn remove_tray_icon(hwnd: HWND) {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_ICON_ID;
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_tray_context_menu(hwnd: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let s_show = to_wide("Show Manager");
        let s_restore = to_wide("Restore All Windows");
        let s_rules = to_wide("Apply Auto-Rules");
        let tray_btn_on = GUI.with(|c| c.borrow().app_state.tray_button);
        let s_toggle = to_wide(if tray_btn_on {
            "Title-Bar Button: ON"
        } else {
            "Title-Bar Button: OFF"
        });
        let s_exit = to_wide("Exit & Restore All");
        AppendMenuW(menu, MF_STRING, ID_TRAY_SHOW as usize, s_show.as_ptr());
        AppendMenuW(
            menu,
            MF_STRING,
            ID_TRAY_RESTORE_ALL as usize,
            s_restore.as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING,
            ID_TRAY_APPLY_RULES as usize,
            s_rules.as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING,
            ID_TRAY_TOGGLE_BUTTON as usize,
            s_toggle.as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(menu, MF_STRING, ID_TRAY_EXIT as usize, s_exit.as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_RIGHTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            ptr::null(),
        );
        DestroyMenu(menu);
    }
}

fn button_colors(id: u16) -> (COLORREF, COLORREF) {
    match id {
        ID_BTN_REFRESH | ID_BTN_HIDE => (COL_INDIGO, COL_TEXT),
        ID_BTN_RESTORE | ID_BTN_RESTORE_ALL => (COL_EMERALD, COL_BG),
        ID_BTN_TOPMOST | ID_BTN_OPACITY => (COL_AMBER, COL_BG),
        _ => (COL_SLATE, COL_TEXT),
    }
}

unsafe fn draw_owner_button(dis: &DRAWITEMSTRUCT) {
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let id = dis.CtlID as u16;
    let (base_bg, fg) = button_colors(id);

    let bg = if (dis.itemState & ODS_DISABLED) != 0 {
        COL_CARD
    } else if (dis.itemState & ODS_SELECTED) != 0 {
        COL_BORDER
    } else {
        base_bg
    };

    let card_brush = CreateSolidBrush(COL_CARD);
    FillRect(hdc, &rc, card_brush);
    DeleteObject(card_brush as _);

    let pen = CreatePen(PS_SOLID, 1, bg);
    let brush = CreateSolidBrush(bg);
    let old_pen = SelectObject(hdc, pen as _);
    let old_brush = SelectObject(hdc, brush as _);
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, 8, 8);
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    DeleteObject(pen as _);
    DeleteObject(brush as _);

    let text = get_control_text(dis.hwndItem);
    let mut wide = to_wide(&text);
    let old_mode = SetBkMode(hdc, TRANSPARENT as i32);
    let old_fg = SetTextColor(hdc, fg);
    GUI.with(|cell| {
        let font = cell.borrow().gdi.font_bold;
        if !font.is_null() {
            SelectObject(hdc, font as _);
        }
    });
    let mut text_rc = rc;
    DrawTextW(
        hdc,
        wide.as_mut_ptr(),
        text.encode_utf16().count() as i32,
        &mut text_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    SetTextColor(hdc, old_fg);
    SetBkMode(hdc, old_mode);
}

unsafe fn paint_main_window(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut client);

    GUI.with(|cell| {
        let st = cell.borrow();
        let gdi = &st.gdi;

        FillRect(hdc, &client, gdi.brush_bg);

        // Header banner
        let old_mode = SetBkMode(hdc, TRANSPARENT as i32);
        SelectObject(hdc, gdi.font_title as _);
        SetTextColor(hdc, COL_TEXT);
        let mut r_title = RECT {
            left: 18,
            top: 12,
            right: 320,
            bottom: 38,
        };
        let mut t_title = to_wide("traymini");
        DrawTextW(hdc, t_title.as_mut_ptr(), -1, &mut r_title, DT_SINGLELINE);

        SelectObject(hdc, gdi.font_sub as _);
        SetTextColor(hdc, COL_MUTED);
        let mut r_sub = RECT {
            left: 18,
            top: 38,
            right: 480,
            bottom: 58,
        };
        let mut t_sub = to_wide("Window-to-Tray Minimizer & Geometry Manager");
        DrawTextW(hdc, t_sub.as_mut_ptr(), -1, &mut r_sub, DT_SINGLELINE);

        // Live status pill
        let in_tray = st.app_state.hidden_windows.len();
        let (pill_text, pill_col) = if in_tray == 0 {
            ("READY".to_string(), COL_EMERALD)
        } else {
            (format!("{} IN TRAY", in_tray), COL_INDIGO)
        };
        let pill_pen = CreatePen(PS_SOLID, 1, pill_col);
        let old_pen = SelectObject(hdc, pill_pen as _);
        let old_brush = SelectObject(hdc, gdi.brush_card as _);
        let mut r_pill = RECT {
            left: client.right - 134,
            top: 18,
            right: client.right - 18,
            bottom: 46,
        };
        RoundRect(
            hdc,
            r_pill.left,
            r_pill.top,
            r_pill.right,
            r_pill.bottom,
            14,
            14,
        );
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        DeleteObject(pill_pen as _);

        SelectObject(hdc, gdi.font_bold as _);
        SetTextColor(hdc, pill_col);
        let mut t_pill = to_wide(&pill_text);
        DrawTextW(
            hdc,
            t_pill.as_mut_ptr(),
            -1,
            &mut r_pill,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // Elevated cards
        let old_p = SelectObject(hdc, gdi.pen_border as _);
        let old_b = SelectObject(hdc, gdi.brush_card as _);
        RoundRect(hdc, 16, 66, client.right - 16, 174, 10, 10);
        RoundRect(hdc, 16, 184, client.right - 16, 294, 10, 10);
        RoundRect(hdc, 16, 304, client.right - 16, client.bottom - 34, 10, 10);
        SelectObject(hdc, old_p);
        SelectObject(hdc, old_b);

        // Card titles
        SelectObject(hdc, gdi.font_bold as _);
        SetTextColor(hdc, COL_TEXT);
        let mut r_c1 = RECT { left: 28, top: 74, right: 400, bottom: 94 };
        let mut t_c1 = to_wide("TARGET WINDOW & TRAY ACTIONS");
        DrawTextW(hdc, t_c1.as_mut_ptr(), -1, &mut r_c1, DT_SINGLELINE);

        let mut r_c2 = RECT { left: 28, top: 192, right: 460, bottom: 212 };
        let mut t_c2 = to_wide("GEOMETRY, OPACITY & AUTO-MINIMIZE RULES");
        DrawTextW(hdc, t_c2.as_mut_ptr(), -1, &mut r_c2, DT_SINGLELINE);

        let mut r_c3 = RECT { left: 28, top: 312, right: 460, bottom: 332 };
        let mut t_c3 = to_wide("ACTIVE & TRAY-HIDDEN WINDOWS");
        DrawTextW(hdc, t_c3.as_mut_ptr(), -1, &mut r_c3, DT_SINGLELINE);

        // Bottom status strip
        SelectObject(hdc, gdi.font_sub as _);
        SetTextColor(hdc, COL_MUTED);
        let mut r_status = RECT {
            left: 18,
            top: client.bottom - 26,
            right: client.right - 18,
            bottom: client.bottom - 6,
        };
        let mut t_status = to_wide(&st.status_text);
        DrawTextW(hdc, t_status.as_mut_ptr(), -1, &mut r_status, DT_SINGLELINE);

        SetBkMode(hdc, old_mode);
    });

    EndPaint(hwnd, &ps);
}

unsafe fn create_child_controls(hwnd: HWND) {
    let hinst = GetModuleHandleW(ptr::null());
    let font_ui = GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        st.gdi.init();
        st.gdi.font_ui as usize
    });

    let cls_button = to_wide("BUTTON");
    let cls_combo = to_wide("COMBOBOX");
    let cls_edit = to_wide("EDIT");
    let cls_listbox = to_wide("LISTBOX");
    let cls_static = to_wide("STATIC");

    let make_ctrl = |cls: &[u16],
                     text: &str,
                     style: u32,
                     ex_style: u32,
                     x: i32,
                     y: i32,
                     w: i32,
                     h: i32,
                     id: u16|
     -> HWND {
        let w_text = to_wide(text);
        let ctrl = CreateWindowExW(
            ex_style,
            cls.as_ptr(),
            w_text.as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            x,
            y,
            w,
            h,
            hwnd,
            id as usize as _,
            hinst,
            ptr::null(),
        );
        if !ctrl.is_null() {
            SendMessageW(ctrl, WM_SETFONT, font_ui, 1);
        }
        ctrl
    };

    // Card 1 controls
    make_ctrl(&cls_static, "Target:", 0, 0, 28, 102, 54, 20, 0);
    let combo_target = make_ctrl(
        &cls_combo,
        "",
        (CBS_DROPDOWN | CBS_AUTOHSCROLL) as u32 | WS_VSCROLL | WS_TABSTOP,
        0,
        86,
        98,
        482,
        220,
        ID_COMBO_TARGET,
    );
    let btn_refresh = make_ctrl(
        &cls_button,
        "Refresh",
        BS_OWNERDRAW as u32 | WS_TABSTOP,
        0,
        580,
        97,
        112,
        26,
        ID_BTN_REFRESH,
    );
    let btn_hide = make_ctrl(
        &cls_button,
        "Hide to Tray",
        BS_OWNERDRAW as u32 | WS_TABSTOP,
        0,
        28,
        134,
        156,
        28,
        ID_BTN_HIDE,
    );
    let btn_restore = make_ctrl(
        &cls_button,
        "Restore",
        BS_OWNERDRAW as u32 | WS_TABSTOP,
        0,
        196,
        134,
        156,
        28,
        ID_BTN_RESTORE,
    );
    let btn_restore_all = make_ctrl(
        &cls_button,
        "Restore All",
        BS_OWNERDRAW as u32 | WS_TABSTOP,
        0,
        364,
        134,
        156,
        28,
        ID_BTN_RESTORE_ALL,
    );

    // Card 2 controls
    make_ctrl(&cls_static, "Opacity:", 0, 0, 28, 222, 56, 20, 0);
    let combo_opacity = make_ctrl(
        &cls_combo,
        "",
        CBS_DROPDOWNLIST as u32 | WS_VSCROLL | WS_TABSTOP,
        0,
        86,
        218,
        90,
        180,
        ID_COMBO_OPACITY,
    );
    for pct in ["100%", "90%", "80%", "70%", "60%", "50%", "40%", "30%", "20%"] {
        let wp = to_wide(pct);
        SendMessageW(combo_opacity, CB_ADDSTRING, 0, wp.as_ptr() as LPARAM);
    }
    SendMessageW(combo_opacity, CB_SETCURSEL, 0, 0);

    let btn_opacity = make_ctrl(
        &cls_button,
        "Set Opacity",
        BS_OWNERDRAW as u32 | WS_TABSTOP,
        0,
        188,
        216,
        130,
        28,
        ID_BTN_OPACITY,
    );
    let btn_topmost = make_ctrl(
        &cls_button,
        "Toggle Topmost",
        BS_OWNERDRAW as u32 | WS_TABSTOP,
        0,
        330,
        216,
        148,
        28,
        ID_BTN_TOPMOST,
    );
    let autostart_label = if platform::is_autostart_enabled() {
        "Auto-Start: ON"
    } else {
        "Auto-Start: OFF"
    };
    let btn_autostart = make_ctrl(
        &cls_button,
        autostart_label,
        BS_OWNERDRAW as u32 | WS_TABSTOP,
        0,
        490,
        216,
        202,
        28,
        ID_BTN_AUTOSTART,
    );

    make_ctrl(&cls_static, "Rule:", 0, 0, 28, 258, 44, 20, 0);
    let edit_rule = make_ctrl(
        &cls_edit,
        "",
        ES_AUTOHSCROLL as u32 | WS_BORDER | WS_TABSTOP,
        0,
        86,
        254,
        310,
        24,
        ID_EDIT_RULE,
    );
    let btn_add_rule = make_ctrl(
        &cls_button,
        "Add Rule",
        BS_OWNERDRAW as u32 | WS_TABSTOP,
        0,
        408,
        252,
        136,
        28,
        ID_BTN_ADD_RULE,
    );
    let btn_apply_rules = make_ctrl(
        &cls_button,
        "Apply Rules",
        BS_OWNERDRAW as u32 | WS_TABSTOP,
        0,
        556,
        252,
        136,
        28,
        ID_BTN_APPLY_RULES,
    );

    // Card 3 controls
    let list_windows = make_ctrl(
        &cls_listbox,
        "",
        LBS_NOTIFY as u32 | WS_BORDER | WS_VSCROLL | WS_TABSTOP,
        0,
        28,
        336,
        664,
        210,
        ID_LIST_WINDOWS,
    );

    // Tooltips
    let tooltips = CreateWindowExW(
        WS_EX_TOPMOST,
        TOOLTIPS_CLASSW,
        ptr::null(),
        0x01, // TTS_ALWAYSTIP
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        hwnd,
        ptr::null_mut(),
        hinst,
        ptr::null(),
    );

    add_tooltip(tooltips, hwnd, combo_target, "Select window or enter HWND / PID / title / exe");
    add_tooltip(tooltips, hwnd, btn_refresh, "Refresh active window list");
    add_tooltip(tooltips, hwnd, btn_hide, "Hide selected window to system tray (Ctrl+Alt+M for active)");
    add_tooltip(tooltips, hwnd, btn_restore, "Restore selected window from tray");
    add_tooltip(tooltips, hwnd, btn_restore_all, "Restore all tray-hidden windows");
    add_tooltip(tooltips, hwnd, btn_opacity, "Apply opacity (20%-100%) to target window");
    add_tooltip(tooltips, hwnd, btn_topmost, "Toggle Always-On-Top for target window");
    add_tooltip(tooltips, hwnd, btn_autostart, "Toggle Windows startup entry in HKCU\\...\\Run");
    add_tooltip(tooltips, hwnd, edit_rule, "Title or process pattern (e.g. notepad.exe)");
    add_tooltip(tooltips, hwnd, btn_add_rule, "Save auto-minimize rule to state.json");
    add_tooltip(tooltips, hwnd, btn_apply_rules, "Hide all windows matching saved auto-rules");

    GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        st.hwnd_main = hwnd;
        st.combo_target = combo_target;
        st.combo_opacity = combo_opacity;
        st.edit_rule = edit_rule;
        st.btn_autostart = btn_autostart;
        st.list_windows = list_windows;
        st.tooltips = tooltips;
        if !st.test_mode {
            st.tray_added = add_tray_icon(hwnd);
            let mods = MOD_CONTROL | MOD_ALT;
            let h1 = RegisterHotKey(hwnd, HOTKEY_HIDE, mods, b'M' as u32) != 0;
            let h2 = RegisterHotKey(hwnd, HOTKEY_RESTORE, mods, b'R' as u32) != 0;
            let h3 = RegisterHotKey(hwnd, HOTKEY_BOSS, mods, b'B' as u32) != 0;
            st.hotkeys_registered = h1 || h2 || h3;
            st.timer_active = SetTimer(hwnd, TIMER_WATCHER, 2000, None) != 0;
        }
    });
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            enable_dark_titlebar(hwnd);
            create_child_controls(hwnd);
            populate_windows();
            let enable_overlay = GUI.with(|c| {
                let st = c.borrow();
                st.app_state.tray_button && !st.test_mode
            });
            if enable_overlay {
                apply_tray_button_setting(true);
            }
            0
        }
        WM_PAINT => {
            paint_main_window(hwnd);
            0
        }
        WM_DRAWITEM => {
            if lparam != 0 {
                let dis = &*(lparam as *const DRAWITEMSTRUCT);
                draw_owner_button(dis);
                return 1;
            }
            0
        }
        WM_CTLCOLORSTATIC => {
            let hdc = wparam as _;
            SetTextColor(hdc, COL_TEXT);
            SetBkColor(hdc, COL_CARD);
            GUI.with(|c| c.borrow().gdi.brush_card as LRESULT)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let hdc = wparam as _;
            SetTextColor(hdc, COL_TEXT);
            SetBkColor(hdc, COL_SURFACE);
            GUI.with(|c| c.borrow().gdi.brush_surface as LRESULT)
        }
        WM_TIMER => {
            if wparam == TIMER_WATCHER {
                apply_auto_rules_internal(true);
            } else if wparam == TIMER_OVERLAY {
                update_overlay_position();
            }
            0
        }
        WM_HOTKEY => {
            handle_hotkey(wparam as i32);
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as u16;
            let code = ((wparam >> 16) & 0xFFFF) as u16;
            match id {
                ID_BTN_REFRESH => populate_windows(),
                ID_BTN_HIDE => handle_hide_to_tray(),
                ID_BTN_RESTORE => handle_restore_target(),
                ID_BTN_TOPMOST => handle_toggle_topmost(),
                ID_BTN_OPACITY => handle_set_opacity(),
                ID_BTN_RESTORE_ALL => handle_restore_all(),
                ID_BTN_ADD_RULE => handle_add_rule(),
                ID_BTN_APPLY_RULES => apply_auto_rules_internal(false),
                ID_BTN_AUTOSTART => handle_toggle_autostart(),
                ID_LIST_WINDOWS if code == LBN_SELCHANGE => {
                    GUI.with(|cell| {
                        let st = cell.borrow();
                        let sel = SendMessageW(st.list_windows, LB_GETCURSEL, 0, 0) as isize;
                        if sel >= 0 {
                            let len =
                                SendMessageW(st.list_windows, LB_GETTEXTLEN, sel as WPARAM, 0)
                                    as isize;
                            if len > 0 {
                                let mut buf = vec![0u16; (len as usize) + 1];
                                SendMessageW(
                                    st.list_windows,
                                    LB_GETTEXT,
                                    sel as WPARAM,
                                    buf.as_mut_ptr() as LPARAM,
                                );
                                let text = from_wide(&buf);
                                if let Some((hwnd_part, _)) = text.split_once(" | ") {
                                    let w_part = to_wide(hwnd_part.trim());
                                    SetWindowTextW(st.combo_target, w_part.as_ptr());
                                }
                            }
                        }
                    });
                }
                ID_TRAY_SHOW => {
                    ShowWindow(hwnd, SW_SHOW);
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
                ID_TRAY_RESTORE_ALL => handle_restore_all(),
                ID_TRAY_APPLY_RULES => apply_auto_rules_internal(false),
                ID_TRAY_TOGGLE_BUTTON => handle_toggle_tray_button(),
                ID_TRAY_EXIT => {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
                _ => {}
            }
            0
        }
        WM_TRAYICON => {
            let event = (lparam & 0xFFFF) as u32;
            if event == WM_LBUTTONDBLCLK {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            } else if event == WM_RBUTTONUP {
                show_tray_context_menu(hwnd);
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let overlay_to_destroy = GUI.with(|cell| {
                let mut st = cell.borrow_mut();
                if st.timer_active {
                    KillTimer(hwnd, TIMER_WATCHER);
                    st.timer_active = false;
                }
                if st.overlay_timer_active {
                    KillTimer(hwnd, TIMER_OVERLAY);
                    st.overlay_timer_active = false;
                }
                let overlay = st.overlay_hwnd;
                st.overlay_hwnd = ptr::null_mut();
                if st.hotkeys_registered {
                    UnregisterHotKey(hwnd, HOTKEY_HIDE);
                    UnregisterHotKey(hwnd, HOTKEY_RESTORE);
                    UnregisterHotKey(hwnd, HOTKEY_BOSS);
                    st.hotkeys_registered = false;
                }
                if !st.test_mode {
                    restore_all_hidden_internal(&mut st);
                }
                if st.tray_added {
                    remove_tray_icon(hwnd);
                    st.tray_added = false;
                }
                st.gdi.cleanup();
                overlay
            });
            if !overlay_to_destroy.is_null() {
                unsafe {
                    DestroyWindow(overlay_to_destroy);
                }
            }
            OVERLAY_TARGET.with(|t| t.set(0));
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let test_mode = is_test_mode();
    let initial_state = if test_mode {
        AppState::default()
    } else {
        load_state()
    };

    GUI.with(|cell| {
        let mut st = cell.borrow_mut();
        st.test_mode = test_mode;
        st.app_state = initial_state;
    });

    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_WIN95_CLASSES | ICC_BAR_CLASSES,
        };
        InitCommonControlsEx(&icc);

        let hinst = GetModuleHandleW(ptr::null());
        let class_name = to_wide("TrayMiniMainWindowClass");
        let title = to_wide("traymini - Window & Tray Manager");

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: LoadIconW(ptr::null_mut(), IDI_APPLICATION),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: CreateSolidBrush(COL_BG),
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: LoadIconW(ptr::null_mut(), IDI_APPLICATION),
        };

        if RegisterClassExW(&wc) == 0 {
            std::process::exit(1);
        }

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            736,
            626,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null(),
        );

        if hwnd.is_null() {
            std::process::exit(1);
        }

        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetClientRect(hwnd, &mut rc);

        if test_mode {
            ShowWindow(hwnd, SW_HIDE);
            UpdateWindow(hwnd);
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        } else {
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
