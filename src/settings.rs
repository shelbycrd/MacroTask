//! Native, modal-to-owner settings panel and portable shortcut preferences.
use super::*;

static mut REGISTERED: bool = false;
static mut FIELDS: [H; 3] = [0; 3];
static mut SETTINGS_NOTE: H = 0;
static mut SAVE_RECORDING: H = 0;
static mut TOPMOST: H = 0;
static mut APPLIED: bool = false;
const CONFIG_MAGIC: u32 = 0x3153544d; // MTS1

fn decode_config(data: [u32; 5]) -> Option<([u16; 3], bool)> {
    if data[0] != CONFIG_MAGIC || data[4] > 1 || data[1..4].iter().any(|&v| v > 0xffff) {
        return None;
    }
    let keys = [data[1] as u16, data[2] as u16, data[3] as u16];
    if valid_bindings(keys) {
        Some((keys, data[4] != 0))
    } else {
        None
    }
}
#[cfg(test)]
#[test]
fn preference_validation() {
    assert_eq!(
        decode_config([CONFIG_MAGIC, 0x77, 0x78, 0x79, 1]),
        Some((DEFAULT_BINDINGS, true))
    );
    assert!(decode_config([CONFIG_MAGIC, 0x77, 0x77, 0x79, 0]).is_none());
    assert!(decode_config([CONFIG_MAGIC, 0x77, 0x78, 0x79, 2]).is_none());
    assert!(decode_config([CONFIG_MAGIC, 0x10077, 0x78, 0x79, 0]).is_none());
    assert!(decode_config([0, 0x77, 0x78, 0x79, 0]).is_none());
}

unsafe fn config_path(path: &mut [u16; 1024]) -> bool {
    let n = GetModuleFileNameW(0, path.as_mut_ptr(), path.len() as u32) as usize;
    if n == 0 || n >= path.len() {
        return false;
    }
    let Some(at) = path[..n].iter().rposition(|&c| c == 92 || c == 47) else {
        return false;
    };
    let suffix = b"MacroTask.settings\0";
    if at + 1 + suffix.len() > path.len() {
        return false;
    }
    for (i, &c) in suffix.iter().enumerate() {
        path[at + 1 + i] = c as u16;
    }
    true
}

pub(super) unsafe fn load_settings() {
    let mut path = [0u16; 1024];
    if !config_path(&mut path) {
        return;
    }
    let h = CreateFileW(path.as_ptr(), 0x80000000, 1, null_mut(), 3, 0x80, 0);
    if h == -1 {
        return;
    }
    let mut data = [0u32; 5];
    let mut n = 0;
    let mut tail = 0;
    let ok = read_exact(h, data.as_mut_ptr().cast(), 20)
        && ReadFile(h, &mut tail, 1, &mut n, null_mut()) != 0
        && n == 0;
    CloseHandle(h);
    if ok {
        if let Some((keys, pin)) = decode_config(data) {
            BINDINGS = keys;
            PINNED = pin;
        }
    }
}

unsafe fn save_settings() -> bool {
    let mut path = [0u16; 1024];
    if !config_path(&mut path) {
        return false;
    }
    let h = CreateFileW(path.as_ptr(), 0x40000000, 0, null_mut(), 2, 0x80, 0);
    if h == -1 {
        return false;
    }
    let data = [
        CONFIG_MAGIC,
        BINDINGS[0] as u32,
        BINDINGS[1] as u32,
        BINDINGS[2] as u32,
        PINNED as u32,
    ];
    let ok = write_exact(h, data.as_ptr().cast(), 20);
    CloseHandle(h);
    ok
}

unsafe fn note(text: *const u16) {
    SetWindowTextW(SETTINGS_NOTE, text);
}

pub(super) unsafe fn open_settings() {
    if MODE != 0 || DIALOG || SETTINGS != 0 {
        return;
    }
    if !REGISTERED {
        if InitCommonControlsEx(&CommonControls {
            size: 8,
            classes: 0x40,
        }) == 0
        {
            status(w!("Could not open Settings"));
            return;
        }
        let c = WndClass {
            style: 0,
            proc: Some(settings_wnd),
            cls_extra: 0,
            wnd_extra: 0,
            inst: INST,
            icon: 0,
            cursor: LoadCursorW(0, 32512usize as *const u16),
            bg: PANEL_BRUSH,
            menu: null(),
            class: w!("MacroTaskSettings"),
        };
        if RegisterClassW(&c) == 0 {
            status(w!("Could not open Settings"));
            return;
        }
        REGISTERED = true;
    }
    let mut outer = Rect {
        left: 0,
        top: 0,
        right: 312,
        bottom: 272,
    };
    let mut main = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let style = 0x80c80000;
    let ex = 0x80 | if PINNED { 8 } else { 0 };
    AdjustWindowRectEx(&mut outer, style, 0, ex);
    GetWindowRect(MAIN, &mut main);
    let width = outer.right - outer.left;
    let height = outer.bottom - outer.top;
    let mut monitor: MonitorInfo = core::mem::zeroed();
    monitor.size = size_of::<MonitorInfo>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(MAIN, 2), &mut monitor) != 0 {
        main.left = main
            .left
            .min(monitor.work.right - width)
            .max(monitor.work.left);
        main.top = main
            .top
            .min(monitor.work.bottom - height)
            .max(monitor.work.top);
    }
    SETTINGS = CreateWindowExW(
        ex,
        w!("MacroTaskSettings"),
        w!("MacroTask Settings"),
        style,
        main.left,
        main.top,
        width,
        height,
        MAIN,
        0,
        INST,
        null_mut(),
    );
    if SETTINGS == 0 {
        status(w!("Could not open Settings"));
        return;
    }
    style_window(SETTINGS);
    APPLIED = false;
    let label =
        |title, x, y, width| control_on(SETTINGS, w!("STATIC"), title, 0, x, y, width, 28, 0x200);
    let button = |title, id, x, y, width| {
        control_on(SETTINGS, w!("BUTTON"), title, id, x, y, width, 38, 0x1000b)
    };
    for (i, name) in [w!("Record"), w!("Play"), w!("Stop")]
        .into_iter()
        .enumerate()
    {
        let y = 15 + i as i32 * 37;
        label(name, 16, y, 92);
        FIELDS[i] = control_on(
            SETTINGS,
            w!("msctls_hotkey32"),
            w!(""),
            211 + i as i32,
            110,
            y,
            186,
            29,
            0x810000,
        );
        SendMessageW(FIELDS[i], 0x401, BINDINGS[i] as W, 0);
    }
    SETTINGS_NOTE = control_on(
        SETTINGS,
        w!("STATIC"),
        w!("F-keys or Ctrl/Alt + key"),
        206,
        16,
        123,
        280,
        20,
        0x200,
    );
    SendMessageW(SETTINGS_NOTE, 0x30, STATUS_FONT as W, 1);
    TOPMOST = control_on(
        SETTINGS,
        w!("BUTTON"),
        w!("Always on top"),
        205,
        16,
        150,
        280,
        24,
        0x10003,
    );
    SendMessageW(TOPMOST, 0xf1, PINNED as W, 0);
    let open = button(w!("Open recording"), 201, 16, 183, 136);
    SAVE_RECORDING = button(w!("Save recording"), 202, 160, 183, 136);
    let apply = button(w!("Apply"), 203, 16, 226, 136);
    let cancel = button(w!("Close"), 204, 160, 226, 136);
    if FIELDS[0] == 0
        || FIELDS[1] == 0
        || FIELDS[2] == 0
        || SETTINGS_NOTE == 0
        || TOPMOST == 0
        || open == 0
        || SAVE_RECORDING == 0
        || apply == 0
        || cancel == 0
    {
        DestroyWindow(SETTINGS);
        status(w!("Could not open Settings"));
        return;
    }
    EnableWindow(SAVE_RECORDING, (COUNT > 0) as i32);
    // Suspend global hotkeys while editing, so the user's existing keys can
    // be entered into the native fields rather than activating the recorder.
    DIALOG = true;
    unregister_shortcuts();
    EnableWindow(MAIN, 0);
    ShowWindow(SETTINGS, 5);
    SetFocus(FIELDS[0]);
}

pub(super) unsafe fn close_settings() {
    if SETTINGS != 0 {
        DestroyWindow(SETTINGS);
    }
}

unsafe fn apply() {
    let mut keys = [0u16; 3];
    for i in 0..3 {
        keys[i] = SendMessageW(FIELDS[i], 0x402, 0, 0) as u16 & 0x07ff;
    }
    if !valid_bindings(keys) {
        note(w!("Choose distinct valid shortcuts"));
        return;
    }
    if !register_shortcuts(keys) {
        unregister_shortcuts();
        note(w!("Shortcut busy; choose another"));
        return;
    }
    BINDINGS = keys;
    let pin = SendMessageW(TOPMOST, 0xf0, 0, 0) == 1;
    let pin_ok =
        pin == PINNED || SetWindowPos(MAIN, if pin { -1 } else { -2 }, 0, 0, 0, 0, 0x13) != 0;
    if pin_ok {
        PINNED = pin;
    }
    let saved = save_settings();
    APPLIED = true;
    close_settings();
    if !saved {
        status(w!("Applied; settings could not be saved"));
    } else if !pin_ok {
        status(w!("Shortcuts applied; pin unchanged"));
    }
}

unsafe extern "system" fn settings_wnd(h: H, m: u32, wparam: W, l: L) -> L {
    match m {
        0x2b if l != 0 => {
            draw_button(&*(l as *const DrawItem));
            1
        }
        0x138 | 0x135 => control_colors(wparam as H, l, false),
        0x133 => control_colors(wparam as H, l, true),
        0x111 if wparam >> 16 == 0 => {
            match wparam & 0xffff {
                201 | 202 => {
                    file_dialog(wparam & 0xffff == 202);
                    let mut text = [0u16; 64];
                    GetWindowTextW(STATUS, text.as_mut_ptr(), 64);
                    note(text.as_ptr());
                    EnableWindow(SAVE_RECORDING, (COUNT > 0) as i32);
                }
                203 => apply(),
                204 => close_settings(),
                _ => {}
            }
            0
        }
        0x10 => {
            DestroyWindow(h);
            0
        }
        2 => {
            if SETTINGS == h {
                SETTINGS = 0;
                if DIALOG {
                    if !APPLIED {
                        register_shortcuts(BINDINGS);
                    }
                    EnableWindow(MAIN, 1);
                    SetForegroundWindow(MAIN);
                    DIALOG = false;
                    refresh();
                    ready();
                }
            }
            0
        }
        _ => DefWindowProcW(h, m, wparam, l),
    }
}
