//! Native, modal-to-owner settings panel and portable shortcut preferences.
use super::*;

static mut REGISTERED: bool = false;
static mut FIELDS: [H; 3] = [0; 3];
static mut SETTINGS_NOTE: H = 0;
static mut SAVE_RECORDING: H = 0;
static mut TOPMOST: H = 0;
static mut STARTUP_BOX: H = 0;
static mut APPLIED: bool = false;
pub(super) static mut SETTINGS_ERROR: bool = false;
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
    assert_eq!(
        decode_config([CONFIG_MAGIC, 0x77, 0x78, 0x77, 0]),
        Some(([0x77, 0x78, 0x77], false))
    );
    assert!(decode_config([CONFIG_MAGIC, 0x77, 0x78, 0x79, 2]).is_none());
    assert!(decode_config([CONFIG_MAGIC, 0x10077, 0x78, 0x79, 0]).is_none());
    assert!(decode_config([0, 0x77, 0x78, 0x79, 0]).is_none());
}

unsafe fn config_path(path: &mut [u16; 1024]) -> bool {
    config_path_with(path, b"MacroTask.settings\0")
}
pub(super) unsafe fn config_path_with(path: &mut [u16; 1024], suffix: &[u8]) -> bool {
    let n = GetModuleFileNameW(0, path.as_mut_ptr(), path.len() as u32) as usize;
    if n == 0 || n >= path.len() {
        return false;
    }
    let Some(at) = path[..n].iter().rposition(|&c| c == 92 || c == 47) else {
        return false;
    };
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
    if let Some((keys, pin)) = read_config(&path) {
        BINDINGS = keys;
        PINNED = pin;
    }
}

unsafe fn read_config(path: &[u16; 1024]) -> Option<([u16; 3], bool)> {
    let mut data = [0u32; 5];
    if read_words(path, &mut data) {
        decode_config(data)
    } else {
        None
    }
}
pub(super) unsafe fn read_words(path: &[u16; 1024], data: &mut [u32]) -> bool {
    let h = CreateFileW(path.as_ptr(), 0x80000000, 1, null_mut(), 3, 0x80, 0);
    if h == -1 {
        return false;
    }
    let mut n = 0;
    let mut tail = 0;
    let ok = read_exact(h, data.as_mut_ptr().cast(), (data.len() * 4) as u32)
        && ReadFile(h, &mut tail, 1, &mut n, null_mut()) != 0
        && n == 0;
    CloseHandle(h);
    ok
}

unsafe fn save_settings(keys: [u16; 3], pin: bool) -> bool {
    let mut path = [0u16; 1024];
    config_path(&mut path) && save_config(&path, keys, pin)
}

// Save through a new temporary file; failed writes leave prior preferences intact.
unsafe fn save_config(path: &[u16; 1024], keys: [u16; 3], pin: bool) -> bool {
    save_words(
        path,
        &[
            CONFIG_MAGIC,
            keys[0] as u32,
            keys[1] as u32,
            keys[2] as u32,
            pin as u32,
        ],
    )
}
pub(super) unsafe fn save_words(path: &[u16; 1024], data: &[u32]) -> bool {
    let Some(n) = path.iter().position(|&c| c == 0) else {
        return false;
    };
    if n + 5 > path.len() {
        return false;
    }
    let mut tmp = *path;
    tmp[n..n + 5].copy_from_slice(&[46, 116, 109, 112, 0]);
    let h = CreateFileW(tmp.as_ptr(), 0x40000000, 0, null_mut(), 1, 0x80, 0);
    if h == -1 {
        return false;
    }
    let ok =
        write_exact(h, data.as_ptr().cast(), (data.len() * 4) as u32) && FlushFileBuffers(h) != 0;
    let closed = CloseHandle(h) != 0;
    if ok && closed && MoveFileExW(tmp.as_ptr(), path.as_ptr(), 9) != 0 {
        true
    } else {
        DeleteFileW(tmp.as_ptr());
        false
    }
}

unsafe fn note(text: *const u16, error: bool) {
    SETTINGS_ERROR = error;
    SetWindowTextW(SETTINGS_NOTE, text);
    InvalidateRect(SETTINGS_NOTE, null(), 1);
}

static mut RECENT_LIST: H = 0;
static mut REOPEN: H = 0;
unsafe fn refresh_recent() {
    fill_recent(RECENT_LIST);
    EnableWindow(REOPEN, (SendMessageW(RECENT_LIST, 0x147, 0, 0) >= 0) as i32);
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
            icon: LoadIconW(INST, 101usize as *const u16),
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
    SETTINGS = owned_panel(w!("MacroTaskSettings"), w!("MacroTask Settings"), 312, 407);
    if SETTINGS == 0 {
        status(w!("Could not open Settings"));
        return;
    }
    APPLIED = false;
    SETTINGS_ERROR = false;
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
        w!("F-keys or Ctrl/Alt + key. Stop may share Record or Play."),
        206,
        16,
        123,
        280,
        48,
        0,
    );
    SendMessageW(SETTINGS_NOTE, 0x30, font_for(SETTINGS_NOTE, 1) as W, 1);
    TOPMOST = control_on(
        SETTINGS,
        w!("BUTTON"),
        w!("Always on top"),
        205,
        16,
        180,
        280,
        24,
        0x10003,
    );
    SendMessageW(TOPMOST, 0xf1, PINNED as W, 0);
    STARTUP_BOX = control_on(
        SETTINGS,
        w!("BUTTON"),
        w!("Run on Windows startup"),
        207,
        16,
        211,
        280,
        24,
        0x10003,
    );
    label(w!("Applies now. Minimize to tray; X exits."), 16, 237, 280);
    refresh_startup_checkbox();
    let open = button(w!("Open recording"), 201, 16, 275, 136);
    SAVE_RECORDING = button(w!("Save recording"), 202, 160, 275, 136);
    RECENT_LIST = control_on(
        SETTINGS,
        w!("COMBOBOX"),
        w!(""),
        209,
        16,
        322,
        188,
        130,
        0x210003,
    );
    REOPEN = button(w!("Reopen"), 208, 210, 318, 86);
    let apply = button(w!("Save settings"), 203, 16, 361, 136);
    let cancel = button(w!("Close"), 204, 160, 361, 136);
    if FIELDS[0] == 0
        || FIELDS[1] == 0
        || FIELDS[2] == 0
        || SETTINGS_NOTE == 0
        || TOPMOST == 0
        || STARTUP_BOX == 0
        || RECENT_LIST == 0
        || REOPEN == 0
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
    SendMessageW(RECENT_LIST, 0x160, scale(520, window_dpi(SETTINGS)) as W, 0);
    refresh_recent();
    // Suspend global hotkeys while editing, so the user's existing keys can
    // be entered into the native fields rather than activating the recorder.
    DIALOG = true;
    unregister_shortcuts();
    EnableWindow(MAIN, 0);
    ShowWindow(SETTINGS, 5);
    SetFocus(FIELDS[0]);
}

unsafe fn refresh_startup_checkbox() {
    let state = startup_state();
    SendMessageW(
        STARTUP_BOX,
        0xf1,
        matches!(state, StartupState::Current | StartupState::Other) as W,
        0,
    );
    EnableWindow(STARTUP_BOX, (state != StartupState::Error) as i32);
    match state {
        StartupState::Other => note(
            w!("Startup points to another copy. Turn off, then on to update."),
            true,
        ),
        StartupState::Error => note(w!("Cannot read Windows startup registration."), true),
        _ => {}
    }
}
unsafe fn toggle_startup() {
    let enable = SendMessageW(STARTUP_BOX, 0xf0, 0, 0) == 1;
    let ok = set_startup(enable);
    refresh_startup_checkbox();
    if ok {
        note(
            if enable {
                w!("Startup enabled. Next sign-in opens in tray.")
            } else {
                w!("Windows startup disabled.")
            },
            false,
        );
    } else {
        note(
            w!("Could not change startup. Check path length or registry access."),
            true,
        );
    }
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
    if let Some(i) = keys.iter().position(|&key| !valid_binding(key)) {
        note(
            [
                w!("Invalid Record shortcut. Use F-keys or Ctrl/Alt + key."),
                w!("Invalid Play shortcut. Use F-keys or Ctrl/Alt + key."),
                w!("Invalid Stop shortcut. Use F-keys or Ctrl/Alt + key."),
            ][i],
            true,
        );
        SetFocus(FIELDS[i]);
        return;
    }
    if keys[0] == keys[1] {
        note(w!("Record and Play must use different shortcuts."), true);
        SetFocus(FIELDS[1]);
        return;
    }
    if !register_shortcuts(keys) {
        let i = shortcut_failure();
        unregister_shortcuts();
        note(
            [
                w!("Record shortcut unavailable. Choose another."),
                w!("Play shortcut unavailable. Choose another."),
                w!("Stop shortcut unavailable. Choose another."),
            ][i],
            true,
        );
        SetFocus(FIELDS[i]);
        return;
    }
    let pin = SendMessageW(TOPMOST, 0xf0, 0, 0) == 1;
    if pin != PINNED && SetWindowPos(MAIN, if pin { -1 } else { -2 }, 0, 0, 0, 0, 0x13) == 0 {
        unregister_shortcuts();
        note(
            w!("Could not change Always on top. Settings not saved."),
            true,
        );
        return;
    }
    if !save_settings(keys, pin) {
        unregister_shortcuts();
        if pin != PINNED && SetWindowPos(MAIN, if PINNED { -1 } else { -2 }, 0, 0, 0, 0, 0x13) == 0
        {
            PINNED = pin;
        }
        note(
            w!("Could not save settings. Check folder permissions and try again."),
            true,
        );
        return;
    }
    BINDINGS = keys;
    PINNED = pin;
    APPLIED = true;
    close_settings();
    status(w!("Settings saved"));
}

unsafe extern "system" fn settings_wnd(h: H, m: u32, wparam: W, l: L) -> L {
    match m {
        0x02e0 => {
            dpi_changed(h, wparam, l);
            0
        }
        0x2b if l != 0 => {
            draw_button(&*(l as *const DrawItem));
            1
        }
        0x138 | 0x135 => control_colors(wparam as H, l, false),
        0x133 => control_colors(wparam as H, l, true),
        0x111 if wparam >> 16 == 0 => {
            match wparam & 0xffff {
                201 | 202 | 208 => {
                    status(w!(""));
                    if wparam & 0xffff == 208 {
                        reopen_recent(RECENT_LIST);
                    } else {
                        file_dialog(wparam & 0xffff == 202);
                    }
                    refresh_recent();
                    let mut text = [0u16; 64];
                    GetWindowTextW(STATUS, text.as_mut_ptr(), 64);
                    if text[0] != 0 {
                        let success = text.starts_with(&wide::<12>(b"Macro saved"))
                            || text.starts_with(&wide::<17>(b"Recording opened"));
                        note(text.as_ptr(), !success);
                    }
                    EnableWindow(SAVE_RECORDING, (COUNT > 0) as i32);
                }
                203 => apply(),
                207 => toggle_startup(),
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

#[cfg(test)]
#[test]
fn settings_file_restart_roundtrip() {
    use std::os::windows::ffi::OsStrExt;
    let folder =
        std::env::temp_dir().join(format!("macrotask-settings-test-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let file = folder.join("MacroTask.settings");
    let tmp = folder.join("MacroTask.settings.tmp");
    let mut path = [0u16; 1024];
    for (i, c) in file.as_os_str().encode_wide().enumerate() {
        path[i] = c;
    }
    unsafe {
        assert!(save_config(&path, [0x77, 0x78, 0x77], false));
        assert_eq!(read_config(&path), Some(([0x77, 0x78, 0x77], false)));
        std::fs::write(&tmp, b"occupied").unwrap();
        assert!(!save_config(&path, [0x77, 0x78, 0x78], true));
        assert_eq!(read_config(&path), Some(([0x77, 0x78, 0x77], false)));
        std::fs::remove_file(&tmp).unwrap();
        assert!(save_config(&path, [0x77, 0x78, 0x78], true));
        assert_eq!(read_config(&path), Some(([0x77, 0x78, 0x78], true)));
    }
    assert!(!tmp.exists());
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(folder).unwrap();
}
